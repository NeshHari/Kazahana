//! Which process is on the other end. It is known by its pidfd, not by its pid alone, which may
//! belong to another process a moment later.

use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::net::UnixStream;

pub fn open(pid: i32) -> io::Result<OwnedFd> {
    match unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) } as i32 {
        fd if fd >= 0 => Ok(unsafe { OwnedFd::from_raw_fd(fd) }),
        _ => Err(io::Error::last_os_error()),
    }
}
/// The process that connected.
pub fn of(line: &UnixStream) -> io::Result<OwnedFd> {
    const SO_PEERPIDFD: i32 = 77;
    let mut fd: RawFd = -1;
    if option(line, SO_PEERPIDFD, &mut fd) && fd >= 0 {
        return Ok(unsafe { OwnedFd::from_raw_fd(fd) });
    }
    // Before Linux 6.5 there is only the pid.
    let mut who = libc::ucred { pid: 0, uid: 0, gid: 0 };
    if !option(line, libc::SO_PEERCRED, &mut who) {
        return Err(io::Error::last_os_error());
    }
    open(who.pid)
}
fn option<T>(line: &UnixStream, what: i32, to: &mut T) -> bool {
    let mut n = size_of::<T>() as libc::socklen_t;
    unsafe { libc::getsockopt(line.as_raw_fd(), libc::SOL_SOCKET, what, to as *mut T as *mut _, &mut n) == 0 }
}
/// Its pid, while it runs.
pub fn number(process: &OwnedFd) -> Option<i32> {
    let about = std::fs::read_to_string(format!("/proc/self/fdinfo/{}", process.as_raw_fd())).ok()?;
    about.lines().find_map(|l| l.strip_prefix("Pid:"))?.trim().parse().ok().filter(|n| *n > 0)
}
/// Whether it still runs. A pidfd can be read once its process has ended.
fn runs(process: &OwnedFd) -> bool {
    let mut one = libc::pollfd { fd: process.as_raw_fd(), events: libc::POLLIN, revents: 0 };
    unsafe { libc::poll(&mut one, 1, 0) == 0 }
}
/// The first is looked up again after the second, so both had that pid at the same time.
pub fn same(a: &OwnedFd, b: &OwnedFd) -> bool {
    let n = number(a);
    n.is_some() && n == number(b) && n == number(a)
}

/// A process that may have the seat.
pub struct May {
    pub process: OwnedFd,
    /// It is Minato's guard: Minato itself is its child, started again after a crash.
    guard: bool,
    /// It draws nothing until it is woken (`Holder::wake`). Once only.
    pub dozes: bool,
}
impl May {
    #[cfg(test)]
    pub fn new(pid: i32, guard: bool) -> io::Result<May> {
        Ok(May { process: open(pid)?, guard, dozes: false })
    }
    pub fn from(process: OwnedFd, guard: bool, dozes: bool) -> May {
        May { process, guard, dozes }
    }
    pub fn runs(&self) -> bool {
        runs(&self.process)
    }
    pub fn is(&self, other: &OwnedFd) -> bool {
        if !self.runs() || !runs(other) {
            return false;
        }
        // Or it is a child of the guard. Both still run after the lookup, so no pid was reused in it.
        same(&self.process, other)
            || self.guard
                && number(other).and_then(crate::resume::parent).is_some_and(|p| Some(p) == number(&self.process))
                && runs(other)
                && self.runs()
    }
}

/// Sends all of it, or returns an error. It never waits.
pub fn send(to: RawFd, bytes: &[u8], file: Option<RawFd>) -> io::Result<()> {
    let mut part = libc::iovec { iov_base: bytes.as_ptr() as *mut _, iov_len: bytes.len() };
    // Room for one file, as aligned as the kernel wants it.
    let mut room = [0u64; 4];
    let mut m: libc::msghdr = unsafe { std::mem::zeroed() };
    (m.msg_iov, m.msg_iovlen) = (&mut part, 1);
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
    let n = unsafe { libc::sendmsg(to, &m, libc::MSG_NOSIGNAL | libc::MSG_DONTWAIT) };
    if n == bytes.len() as isize {
        Ok(())
    } else if n < 0 {
        Err(io::Error::last_os_error())
    } else {
        Err(io::ErrorKind::WriteZero.into())
    }
}
/// One message, with the file that came with it. None when the other end has closed.
pub fn hear(from: RawFd) -> io::Result<Option<(String, Option<OwnedFd>)>> {
    let mut bytes = [0u8; 1 << 14];
    // Room for exactly one file: a second one would be received and never closed.
    let mut room = [0u64; 4];
    let mut part = libc::iovec { iov_base: bytes.as_mut_ptr() as *mut _, iov_len: bytes.len() };
    let mut m: libc::msghdr = unsafe { std::mem::zeroed() };
    (m.msg_iov, m.msg_iovlen, m.msg_control, m.msg_controllen) =
        (&mut part, 1, room.as_mut_ptr() as *mut _, unsafe { libc::CMSG_LEN(4) } as _);
    let n = unsafe { libc::recvmsg(from, &mut m, libc::MSG_CMSG_CLOEXEC) };
    if n < 0 {
        return Err(io::Error::last_os_error());
    }
    // Safe: there is room for one file only, and the kernel closes what does not fit.
    let file = unsafe {
        let c = libc::CMSG_FIRSTHDR(&m);
        (!c.is_null()
            && (*c).cmsg_level == libc::SOL_SOCKET
            && (*c).cmsg_type == libc::SCM_RIGHTS
            && (*c).cmsg_len as usize >= libc::CMSG_LEN(4) as usize)
            .then(|| OwnedFd::from_raw_fd(std::ptr::read_unaligned(libc::CMSG_DATA(c) as *const RawFd)))
    };
    Ok((n > 0).then(|| (String::from_utf8_lossy(&bytes[..n as usize]).into_owned(), file)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_process_is_known_by_more_than_its_number() {
        let me = std::process::id() as i32;
        let (a, b) = (open(me).unwrap(), open(me).unwrap());
        assert!(same(&a, &b) && number(&a) == Some(me));
        let mut child = std::process::Command::new("sleep").arg("5").spawn().unwrap();
        let its = open(child.id() as i32).unwrap();
        assert!(!same(&a, &its));
        // A child of the guard's may come; the same without a guard may not.
        assert!(May::new(me, true).unwrap().is(&its) && !May::new(me, false).unwrap().is(&its));
        let was = May::new(child.id() as i32, false).unwrap();
        assert!(was.is(&its));
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(!was.is(&its) && !was.runs() && !May::new(me, true).unwrap().is(&its), "whoever has ended is nobody");
    }
    #[test]
    fn the_other_end_is_known_and_a_file_goes_over() {
        let (a, b) = UnixStream::pair().unwrap();
        let me = open(std::process::id() as i32).unwrap();
        assert!(same(&of(&a).unwrap(), &me));
        send(a.as_raw_fd(), b"expect self", Some(me.as_raw_fd())).unwrap();
        let (word, file) = hear(b.as_raw_fd()).unwrap().unwrap();
        assert!(word == "expect self" && same(&file.unwrap(), &me));
        send(a.as_raw_fd(), b"hold", None).unwrap();
        assert!(hear(b.as_raw_fd()).unwrap().unwrap().1.is_none());
        drop(a);
        assert!(hear(b.as_raw_fd()).unwrap().is_none());
    }
}
