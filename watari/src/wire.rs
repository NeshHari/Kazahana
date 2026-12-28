//! As much of the Wayland protocol as it takes to put a still picture on the
//! screen: requests out, events in, over the socket itself. That is some two
//! hundred lines, so there is no library for it.

use std::io::{self, Read};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

pub enum Arg<'a> {
    U(u32),
    I(i32),
    /// A number with a fraction, in 256ths.
    F(f64),
    S(&'a str),
}
use Arg::*;

/// An event: from which object, its opcode, and its arguments.
pub struct Said {
    pub who: u32,
    pub what: u16,
    body: Vec<u8>,
}
impl Said {
    pub fn u(&self, word: usize) -> u32 {
        self.body.get(word * 4..word * 4 + 4).map_or(0, |b| u32::from_ne_bytes([b[0], b[1], b[2], b[3]]))
    }
    pub fn i(&self, word: usize) -> i32 {
        self.u(word) as i32
    }
    /// The text that begins at a word, and the word after it.
    pub fn s(&self, word: usize) -> (String, usize) {
        let n = self.u(word) as usize;
        let from = word * 4 + 4;
        let text = self.body.get(from..(from + n).saturating_sub(1)).unwrap_or_default();
        (String::from_utf8_lossy(text).into_owned(), word + 1 + n.div_ceil(4))
    }
}

pub struct Wire {
    socket: UnixStream,
    last: u32,
    heard: Vec<u8>,
}

/// wl_display, which is always object 1.
pub const DISPLAY: u32 = 1;

impl Wire {
    pub fn connect(path: &Path) -> io::Result<Wire> {
        let socket = UnixStream::connect(path)?;
        // A desktop that hangs reads nothing. Once the socket is full, a write would block for ever.
        socket.set_write_timeout(Some(Duration::from_secs(2)))?;
        Ok(Wire { socket, last: DISPLAY, heard: vec![] })
    }
    pub fn fd(&self) -> RawFd {
        self.socket.as_raw_fd()
    }
    pub fn new_id(&mut self) -> u32 {
        self.last += 1;
        self.last
    }
    pub fn send(&mut self, who: u32, what: u16, with: &[Arg]) -> io::Result<()> {
        self.send_with(who, what, with, None)
    }
    pub fn send_with(&mut self, who: u32, what: u16, with: &[Arg], file: Option<RawFd>) -> io::Result<()> {
        let bytes = request(who, what, with);
        let mut part = libc::iovec { iov_base: bytes.as_ptr() as *mut _, iov_len: bytes.len() };
        // Room for one file descriptor, aligned as the kernel wants it.
        let mut room = [0u64; 4];
        let mut m: libc::msghdr = unsafe { std::mem::zeroed() };
        m.msg_iov = &mut part;
        m.msg_iovlen = 1;
        if let Some(file) = file {
            m.msg_control = room.as_mut_ptr() as *mut _;
            unsafe {
                m.msg_controllen = libc::CMSG_SPACE(4) as _;
                let c = libc::CMSG_FIRSTHDR(&m);
                (*c).cmsg_level = libc::SOL_SOCKET;
                (*c).cmsg_type = libc::SCM_RIGHTS;
                (*c).cmsg_len = libc::CMSG_LEN(4) as _;
                std::ptr::write_unaligned(libc::CMSG_DATA(c) as *mut RawFd, file);
            }
        }
        // A request is far smaller than the socket's buffer, so it is sent whole or not at all.
        let n = unsafe { libc::sendmsg(self.fd(), &m, libc::MSG_NOSIGNAL) };
        if n == bytes.len() as isize { Ok(()) } else { Err(io::Error::last_os_error()) }
    }
    /// The events that have come, waiting up to `wait` for the first.
    pub fn hear(&mut self, wait: Duration) -> io::Result<Vec<Said>> {
        self.socket.set_read_timeout(Some(wait.max(Duration::from_millis(1))))?;
        let mut part = [0u8; 8192];
        match self.socket.read(&mut part) {
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(n) => self.heard.extend_from_slice(&part[..n]),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut | io::ErrorKind::Interrupted
                ) => {}
            Err(e) => return Err(e),
        }
        let all = events(&mut self.heard);
        // wl_display.error; the desktop closes the connection after it.
        if let Some(e) = all.iter().find(|e| e.who == DISPLAY && e.what == 0) {
            return Err(io::Error::other(e.s(2).0));
        }
        Ok(all)
    }
    /// Waits until the desktop has handled every request so far (wl_display.sync).
    pub fn settle(&mut self) -> io::Result<Vec<Said>> {
        self.settle_in(Duration::from_secs(2))
    }
    pub fn settle_in(&mut self, patience: Duration) -> io::Result<Vec<Said>> {
        let done = self.new_id();
        self.send(DISPLAY, 0, &[U(done)])?;
        let mut all = vec![];
        let end = std::time::Instant::now() + patience;
        while std::time::Instant::now() < end {
            all.extend(self.hear(Duration::from_millis(500))?);
            if all.iter().any(|e: &Said| e.who == done) {
                return Ok(all);
            }
        }
        Err(io::ErrorKind::TimedOut.into())
    }
}

fn request(who: u32, what: u16, with: &[Arg]) -> Vec<u8> {
    let mut b = Vec::with_capacity(64);
    b.extend(who.to_ne_bytes());
    b.extend([0; 4]);
    for a in with {
        match a {
            U(n) => b.extend(n.to_ne_bytes()),
            I(n) => b.extend(n.to_ne_bytes()),
            F(n) => b.extend(((n * 256.0).round() as i32).to_ne_bytes()),
            S(s) => {
                b.extend((s.len() as u32 + 1).to_ne_bytes());
                b.extend(s.as_bytes());
                b.resize((b.len() + 1).next_multiple_of(4), 0);
            }
        }
    }
    let head = (b.len() as u32) << 16 | what as u32;
    b[4..8].copy_from_slice(&head.to_ne_bytes());
    b
}
/// Takes out the complete events; half of one stays for the next time.
fn events(heard: &mut Vec<u8>) -> Vec<Said> {
    let (mut all, mut at) = (vec![], 0);
    while let Some(head) = heard.get(at..at + 8) {
        let word = |i: usize| u32::from_ne_bytes([head[i], head[i + 1], head[i + 2], head[i + 3]]);
        let (who, size) = (word(0), (word(4) >> 16) as usize);
        let Some(body) = (size >= 8).then(|| heard.get(at + 8..at + size)).flatten() else { break };
        all.push(Said { who, what: word(4) as u16, body: body.to_vec() });
        at += size;
    }
    heard.drain(..at);
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_is_said_is_what_is_heard() {
        let mut b = request(7, 3, &[U(5), S("wl_shm"), I(-2), F(1.5)]);
        b.extend(request(8, 1, &[]));
        b.extend([1, 2, 3]);
        let all = events(&mut b);
        assert_eq!(b, [1, 2, 3], "half of one waits");
        assert_eq!((all.len(), all[0].who, all[0].what, all[0].u(0)), (2, 7, 3, 5));
        let (text, next) = all[0].s(1);
        assert_eq!((text.as_str(), all[0].i(next), all[0].i(next + 1)), ("wl_shm", -2, 384));
        assert_eq!((all[1].who, all[1].what), (8, 1));
    }
    #[test]
    fn nonsense_is_no_crash() {
        for n in 0..40 {
            let mut b = vec![0xffu8; n];
            events(&mut b);
            let e = Said { who: 0, what: 0, body: vec![0xff; n] };
            let _ = (e.u(9), e.s(0), e.s(3));
        }
    }
}
