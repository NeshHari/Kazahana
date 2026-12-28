//! X11 programs. Minato opens the X display and waits. xwayland-satellite, which turns their windows
//! into ordinary Wayland ones, is started when the first program connects.

use crate::Minato;
use calloop::{Interest, Mode as Poll, PostAction, RegistrationToken, generic::Generic};
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::{
    fs::{DirBuilderExt, OpenOptionsExt},
    net::UnixListener,
    process::CommandExt,
};
use std::path::PathBuf;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

const PROGRAM: &str = "xwayland-satellite";

pub struct X11 {
    number: u32,
    lock: PathBuf,
    socket: PathBuf,
    knock: RegistrationToken,
    running: Option<(Child, Instant)>,
    /// It could not be started just now, and a program is still waiting to connect.
    failed: bool,
}

impl Drop for X11 {
    fn drop(&mut self) {
        if let Some((c, _)) = &mut self.running {
            // SAFETY: a plain call; the child was not waited for yet, so the pid is still its own.
            unsafe { libc::kill(c.id() as i32, libc::SIGTERM) };
        }
        let _ = std::fs::remove_file(&self.socket);
        let _ = std::fs::remove_file(&self.lock);
    }
}

/// Creates the lock file of a display, also in place of one whose owner is gone.
fn take(lock: &PathBuf) -> bool {
    for _ in 0..2 {
        let new = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o444).open(lock);
        if let Ok(mut f) = new {
            return writeln!(f, "{:>10}", std::process::id()).is_ok();
        }
        let mut pid = String::new();
        let read = std::fs::File::open(lock).and_then(|mut f| f.read_to_string(&mut pid));
        let Some(pid) = read.ok().and_then(|_| pid.trim().parse::<i32>().ok()).filter(|p| *p > 0) else { return false };
        // SAFETY: signal 0 only asks whether the process is there.
        let gone =
            unsafe { libc::kill(pid, 0) } != 0 && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH);
        if !gone || std::fs::remove_file(lock).is_err() {
            return false;
        }
    }
    false
}

/// Opens a display and returns its number, if the program for it is installed.
pub fn start(q: &mut Minato) -> Option<u32> {
    let path = std::env::var_os("PATH")?;
    if !std::env::split_paths(&path).any(|d| d.join(PROGRAM).is_file()) {
        println!("minato: no X11 programs, because {PROGRAM} is not installed");
        return None;
    }
    let dir = std::path::Path::new("/tmp/.X11-unix");
    let _ = std::fs::DirBuilder::new().mode(0o1777).create(dir);
    let (number, lock, socket, listener) = (0..64).find_map(|n| {
        let (lock, socket) = (PathBuf::from(format!("/tmp/.X{n}-lock")), dir.join(format!("X{n}")));
        if !take(&lock) {
            return None;
        }
        let _ = std::fs::remove_file(&socket);
        match UnixListener::bind(&socket) {
            Ok(l) => Some((n, lock, socket, l)),
            Err(_) => {
                let _ = std::fs::remove_file(&lock);
                None
            }
        }
    })?;
    let fd = OwnedFd::from(listener);
    let ours = fd.as_raw_fd();
    let knock = q
        .handle
        .insert_source(Generic::new(fd, Interest::READ, Poll::Level), move |_, _, q| {
            let Some(x) = &mut q.x11 else { return Ok(PostAction::Remove) };
            let mut c = Command::new(PROGRAM);
            crate::hears_signals(&mut c);
            c.arg(format!(":{}", x.number)).arg("-listenfd").arg(ours.to_string());
            // SAFETY: only a call that is allowed between fork and exec.
            unsafe {
                c.pre_exec(move || {
                    if libc::fcntl(ours, libc::F_SETFD, 0) == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }
                });
            }
            match c.spawn() {
                Ok(c) => {
                    crate::memory::goes_first(&c);
                    println!("minato: an X11 program came, starting {PROGRAM}");
                    x.running = Some((c, Instant::now()));
                }
                Err(e) => {
                    eprintln!("minato: {PROGRAM}: {e}");
                    x.failed = true;
                    if e.kind() == std::io::ErrorKind::NotFound {
                        // It was uninstalled. Without the socket nobody waits there for ever.
                        q.x11 = None;
                        return Ok(PostAction::Remove);
                    }
                }
            }
            // It accepts the connections from here on.
            Ok(PostAction::Disable)
        })
        .ok()?;
    q.x11 = Some(X11 { number, lock, socket, knock, running: None, failed: false });
    println!("minato: DISPLAY=:{number}");
    Some(number)
}

/// Once a second: if it ended or did not start, Minato waits for connections again.
pub fn look_after(q: &mut Minato) {
    let Some(x) = &mut q.x11 else { return };
    if std::mem::take(&mut x.failed) {
        let _ = q.handle.enable(&x.knock);
        return;
    }
    let Some((c, since)) = &mut x.running else { return };
    if let Ok(Some(end)) = c.try_wait() {
        eprintln!("minato: {PROGRAM} ended: {end}");
        let quick = since.elapsed() < Duration::from_secs(3);
        x.running = None;
        if quick && !end.success() {
            // It cannot run here, and would be started again and again. Closing the socket
            // tells whoever still waits.
            let knock = x.knock;
            q.x11 = None;
            q.handle.remove(knock);
        } else {
            let _ = q.handle.enable(&x.knock);
        }
    }
}
