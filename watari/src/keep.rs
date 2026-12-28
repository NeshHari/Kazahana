//! `watari keep`: what runs in a terminal goes on running through a crossing.
//!
//! Ghostty starts this instead of the shell. It forks at once. One process stays in the window and
//! only reports when the window changes its size or closes. The other, the keeper, runs the shell in
//! a pseudoterminal of its own and passes on what is typed and shown (holder.rs). It also keeps track
//! of what is on the screen (screen.rs).
//!
//! When the window closes, by hand, at logout or because the terminal crashed, the shell ends too.
//! Only if Watari has announced a crossing shortly before does the keeper wait for a new window, and
//! draws there what the last one showed (again.rs). If the keeper itself dies, the kernel sends the
//! shell a SIGHUP. So no shell is left running without a window.
//!
//! Taking the pseudoterminal over from Ghostty would save the process in between. But that needs
//! ptrace, which Arch allows only for a process's own children, and Ghostty ends its shell with a
//! signal before it closes.

mod again;
mod cells;
pub mod crossing;
mod follower;
mod holder;
mod pictures;
mod screen;
#[cfg(test)]
mod tests;

use crate::util::*;
use serde_json::{Value, json};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, exit};

/// The folder with the socket of each kept terminal, for this user alone.
pub fn place() -> PathBuf {
    own().join("keep")
}

/// Ghostty puts its options for bash and nu right after the program, as if this were the shell:
/// `watari --posix keep bash`. This moves them behind the shell.
pub fn in_order(args: &mut Vec<String>) {
    if args.first().is_some_and(|a| a.starts_with("--"))
        && let Some(i) = args.iter().position(|a| a == "keep")
        && i + 1 < args.len()
    {
        let for_shell: Vec<String> = args.drain(..i).collect();
        args.splice(2..2, for_shell);
    }
}

pub fn run(args: &[&str]) -> Result<(), String> {
    match args {
        ["--take", id] => take(id),
        ["--able"] => able(),
        ["--list"] => {
            crossing::all().iter().for_each(|s| println!("{s}"));
            Ok(())
        }
        [first, ..] if first.starts_with("--") => Err(crate::commands::misused()),
        _ => begin(args),
    }
}

fn is_terminal(fd: RawFd) -> bool {
    unsafe { libc::isatty(fd) == 1 }
}
pub fn size_of(fd: RawFd) -> libc::winsize {
    let mut size: libc::winsize = unsafe { std::mem::zeroed() };
    unsafe { libc::ioctl(fd, libc::TIOCGWINSZ, &mut size) };
    size
}

/// What the process in the window tells the keeper: its terminal, and the variables with which a
/// shell reaches the desktop.
fn about_me() -> Value {
    let names = crate::wm::ENV.iter().copied().chain(["GHOSTTY_SURFACE_ID"]);
    let env: serde_json::Map<String, Value> =
        names.map(|n| (n.to_string(), var(n).map_or(Value::Null, Value::from))).collect();
    json!({"terminal": unsafe { libc::getppid() }, "live": var("WATARI_LIVE"), "env": env})
}

/// Whether a terminal that opens now can be kept, or why not. scripts/keep.sh asks this before it
/// starts `watari keep`, so everything that can fail on a machine is tried here.
fn able() -> Result<(), String> {
    if !is_terminal(0) {
        return Err("this is no terminal".into());
    }
    holder::Holder::new(0, Value::Null).map(|h| h.away()).map_err(|e| e.to_string())
}

/// Runs the program without a keeper, and prints why if there is a reason.
fn plain(mut command: Command, why: &str) -> Result<(), String> {
    if !why.is_empty() {
        eprintln!("watari keep: this terminal ends when you go to another desktop: {why}");
    }
    let e = command.exec();
    Err(format!("{}: {e}", command.get_program().to_string_lossy()))
}

fn begin(args: &[&str]) -> Result<(), String> {
    let shell = var("SHELL").unwrap_or_else(|| "sh".into());
    let words: Vec<&str> = if args.is_empty() { vec![&shell] } else { args.to_vec() };
    let mut command = Command::new(words[0]);
    command.args(&words[1..]);
    // Inside a kept terminal, that one's keeper keeps this program too.
    if var("WATARI_KEEP").is_some() || !is_terminal(0) || !is_terminal(1) {
        return plain(command, "");
    }
    // If only a shell is asked for, first take a kept terminal that a crossing left without a window.
    // If it has ended, or another window was quicker, start a new shell.
    if asks_for_a_shell(args) {
        for id in crossing::offered() {
            if let Ok((door, calm)) = reach(&id) {
                stay(door, calm, true);
            }
        }
    }
    let holder = match holder::Holder::new(0, about_me()) {
        Ok(holder) => holder,
        Err(e) => return plain(command, &e.to_string()),
    };
    let (mine, its, calm) = match UnixStream::pair().and_then(|(mine, its)| Ok((mine, its, Calm::new()?))) {
        Ok(all) => all,
        Err(e) => {
            holder.away();
            return plain(command, &e.to_string());
        }
    };
    // Safe: this process has a single thread, so the child may do anything.
    match unsafe { libc::fork() } {
        -1 => {
            let e = io::Error::last_os_error();
            holder.away();
            drop(calm);
            plain(command, &e.to_string())
        }
        0 => {
            drop(mine);
            calm.forget();
            exit(holder.run(command, its))
        }
        _ => {
            drop(its);
            drop(holder);
            // The window may have changed its size after the holder read it and before Calm listened.
            let _ = (&mine).write_all(b"size\n");
            stay(mine, calm, false);
            // The keeper ended before it could start the program.
            plain(command, "")
        }
    }
}

/// True for `fish`, and for `bash --posix` as Ghostty starts it, but not for `htop` or `fish -c something`.
fn asks_for_a_shell(args: &[&str]) -> bool {
    let shell = |word: &str| word.rsplit('/').next().is_some_and(|name| crate::wallpaper::SHELLS.contains(&name));
    args.is_empty() || shell(args[0]) && args[1..].iter().all(|a| a.starts_with('-'))
}

fn take(id: &str) -> Result<(), String> {
    if id.is_empty() || !id.bytes().all(|c| c.is_ascii_alphanumeric()) {
        return Err(crate::commands::misused());
    }
    match reach(id) {
        Ok((door, calm)) => {
            stay(door, calm, true);
            Ok(())
        }
        Err(why) => {
            eprintln!("watari keep: {why}");
            // Ghostty takes a program that ends sooner for one that failed, and leaves its window open.
            std::thread::sleep(std::time::Duration::from_millis(300));
            exit(0)
        }
    }
}
/// Connects this window to a kept terminal, or says why that is not possible.
fn reach(id: &str) -> Result<(UnixStream, Calm), String> {
    let ended = || Err("what ran in this window has ended".to_string());
    let door = match UnixStream::connect(place().join(format!("{id}.sock"))) {
        Ok(door) if peer(&door).1 == unsafe { libc::getuid() } => door,
        _ => return ended(),
    };
    let calm = Calm::new().map_err(|e| e.to_string())?;
    let mut word = about_me();
    word["ask"] = "take".into();
    send_with(&door, format!("{word}\n").as_bytes(), 0).map_err(|e| e.to_string())?;
    let mut said = String::new();
    // Read this line and not a byte more: what follows is for `stay`.
    let _ = BufReader::with_capacity(1, &door).read_line(&mut said);
    match said.trim() {
        "ok" => Ok((door, calm)),
        "" => ended(),
        why => Err(why.to_string()),
    }
}

/// Puts the window's terminal into raw mode, and restores it when dropped.
struct Calm {
    before: libc::termios,
    sizes: OwnedFd,
}
impl Calm {
    fn new() -> io::Result<Calm> {
        unsafe {
            let mut now: libc::termios = std::mem::zeroed();
            if libc::tcgetattr(0, &mut now) != 0 {
                return Err(io::Error::last_os_error());
            }
            let before = now;
            libc::cfmakeraw(&mut now);
            libc::tcsetattr(0, libc::TCSANOW, &now);
            let mut one: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut one);
            libc::sigaddset(&mut one, libc::SIGWINCH);
            libc::sigprocmask(libc::SIG_BLOCK, &one, std::ptr::null_mut());
            let fd = libc::signalfd(-1, &one, libc::SFD_CLOEXEC);
            if fd < 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(Calm { before, sizes: OwnedFd::from_raw_fd(fd) })
        }
    }
    /// For the keeper after the fork: it does not listen for new sizes, and must not restore the terminal.
    fn forget(self) {
        unsafe {
            let mut one: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut one);
            libc::sigprocmask(libc::SIG_SETMASK, &one, std::ptr::null_mut());
            libc::close(self.sizes.as_raw_fd());
        }
        std::mem::forget(self);
    }
}
impl Drop for Calm {
    fn drop(&mut self) {
        unsafe {
            libc::tcsetattr(0, libc::TCSANOW, &self.before);
            // If `plain` starts the program after this, it has to get SIGWINCH.
            let mut one: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut one);
            libc::sigaddset(&mut one, libc::SIGWINCH);
            libc::sigprocmask(libc::SIG_UNBLOCK, &one, std::ptr::null_mut());
        }
    }
}

/// Runs the process in the window, which ends with the window; the keeper notices that by its socket.
/// This returns only if the keeper ended before it had `begun` the program, so that the caller can
/// start it.
fn stay(mut keeper: UnixStream, calm: Calm, mut begun: bool) {
    let mut said = vec![];
    loop {
        let mut both = [poll(calm.sizes.as_raw_fd(), libc::POLLIN), poll(keeper.as_raw_fd(), libc::POLLIN)];
        if unsafe { libc::poll(both.as_mut_ptr(), 2, -1) } < 0 {
            continue;
        }
        if both[0].revents != 0 {
            let mut one = [0u8; 128];
            unsafe { libc::read(calm.sizes.as_raw_fd(), one.as_mut_ptr() as *mut _, one.len()) };
            let _ = keeper.write_all(b"size\n");
        }
        if both[1].revents != 0 {
            let mut part = [0u8; 64];
            let n = match keeper.read(&mut part) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                n => n.unwrap_or(0),
            };
            said.extend_from_slice(&part[..n]);
            while let Some(i) = said.iter().position(|c| *c == b'\n') {
                let line: Vec<u8> = said.drain(..=i).collect();
                if line == b"began\n" {
                    begun = true;
                    continue;
                }
                let end = std::str::from_utf8(&line).ok().and_then(|l| l.trim_end().strip_prefix("end ")?.parse().ok());
                drop(calm);
                exit(end.unwrap_or(1));
            }
            if n == 0 {
                drop(calm);
                if begun {
                    exit(1);
                }
                return;
            }
        }
    }
}

pub fn poll(fd: RawFd, events: i16) -> libc::pollfd {
    libc::pollfd { fd, events, revents: 0 }
}

/// The process and the user at the other end.
pub fn peer(s: &UnixStream) -> (i32, u32) {
    let mut c = libc::ucred { pid: 0, uid: u32::MAX, gid: 0 };
    let mut n = size_of_val(&c) as libc::socklen_t;
    unsafe { libc::getsockopt(s.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PEERCRED, &mut c as *mut _ as *mut _, &mut n) };
    (c.pid, c.uid)
}

/// Sends these bytes, and an open file with them.
fn send_with(s: &UnixStream, words: &[u8], file: RawFd) -> io::Result<()> {
    let mut part = libc::iovec { iov_base: words.as_ptr() as *mut _, iov_len: words.len() };
    let mut room = [0u64; 4];
    unsafe {
        let mut m: libc::msghdr = std::mem::zeroed();
        (m.msg_iov, m.msg_iovlen) = (&mut part, 1);
        m.msg_control = room.as_mut_ptr() as *mut _;
        m.msg_controllen = libc::CMSG_SPACE(4) as _;
        let c = libc::CMSG_FIRSTHDR(&m);
        ((*c).cmsg_level, (*c).cmsg_type, (*c).cmsg_len) = (libc::SOL_SOCKET, libc::SCM_RIGHTS, libc::CMSG_LEN(4) as _);
        std::ptr::write_unaligned(libc::CMSG_DATA(c) as *mut RawFd, file);
        if libc::sendmsg(s.as_raw_fd(), &m, libc::MSG_NOSIGNAL) != words.len() as isize {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}
/// Reads what has come, and the open file that came with it. Of several the last is kept and the
/// others are closed.
fn hear_with(s: &UnixStream, to: &mut [u8]) -> io::Result<(usize, Option<OwnedFd>)> {
    let mut part = libc::iovec { iov_base: to.as_mut_ptr() as *mut _, iov_len: to.len() };
    let mut room = [0u64; 16];
    unsafe {
        let mut m: libc::msghdr = std::mem::zeroed();
        (m.msg_iov, m.msg_iovlen) = (&mut part, 1);
        m.msg_control = room.as_mut_ptr() as *mut _;
        m.msg_controllen = size_of_val(&room) as _;
        let n = libc::recvmsg(s.as_raw_fd(), &mut m, libc::MSG_CMSG_CLOEXEC);
        if n < 0 {
            return Err(io::Error::last_os_error());
        }
        let mut file = None;
        let mut c = libc::CMSG_FIRSTHDR(&m);
        while !c.is_null() {
            if (*c).cmsg_level == libc::SOL_SOCKET && (*c).cmsg_type == libc::SCM_RIGHTS {
                let count = ((*c).cmsg_len as usize - libc::CMSG_LEN(0) as usize) / 4;
                for i in 0..count {
                    let fd = std::ptr::read_unaligned((libc::CMSG_DATA(c) as *const RawFd).add(i));
                    file = Some(OwnedFd::from_raw_fd(fd));
                }
            }
            c = libc::CMSG_NXTHDR(&m, c);
        }
        Ok((n as usize, file))
    }
}
