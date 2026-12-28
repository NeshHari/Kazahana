//! How programs connect. Each costs Minato at least one file descriptor, and one that uses them all
//! up must not end Minato or keep the others out for good.
//!
//! There is a second kind of socket, made by sandboxes such as Flatpak (security-context-v1).
//! Programs that connect there do not even see the globals that reach beyond their own windows.
//! Each of those globals asks `not_boxed`; checks/boxed.py lists both kinds.

use crate::{ClientState, Minato};
use smithay::reexports::{
    calloop::{Interest, LoopHandle, Mode, PostAction, generic::Generic},
    wayland_server::{BindError, Client, ListeningSocket},
};
use smithay::wayland::security_context::{SecurityContext, SecurityContextHandler, SecurityContextListenerSource};
use std::{
    ffi::OsString,
    fs::File,
    io,
    os::unix::net::UnixStream,
    path::PathBuf,
    sync::Arc,
    sync::atomic::{AtomicU64, Ordering::Relaxed},
};

/// The limit on open files Minato was started with, which the programs it starts get back.
static GIVEN: AtomicU64 = AtomicU64::new(0);

/// Raises the limit on open files as far as allowed. It is usually 1024, for the sake of old
/// programs that use select(); a few dozen busy programs need more than that from Minato.
pub fn more_files() {
    let mut limit = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
    // SAFETY: both only read or write the struct.
    unsafe {
        if libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) != 0 {
            return;
        }
        GIVEN.store(limit.rlim_cur, Relaxed);
        // MINATO_FILES: fewer, for the checks.
        let asked = std::env::var("MINATO_FILES").ok().and_then(|n| n.parse().ok());
        limit.rlim_cur = asked.unwrap_or(limit.rlim_max).min(limit.rlim_max);
        libc::setrlimit(libc::RLIMIT_NOFILE, &limit);
    }
}

/// Restores the limit for a program Minato starts, between fork and exec.
pub fn files_as_given() {
    let mut limit = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
    let given = GIVEN.load(Relaxed);
    // SAFETY: both only read or write the struct, and are allowed between fork and exec.
    unsafe {
        if given > 0 && libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) == 0 {
            limit.rlim_cur = given.min(limit.rlim_max);
            libc::setrlimit(libc::RLIMIT_NOFILE, &limit);
        }
    }
}

/// Binds the first name that is free. A lock file beside a socket says that it is in use. A symlink
/// to a socket elsewhere has none here, and would be taken for a stale one and removed. In a window
/// that may be the host's.
fn free_name(guest: bool) -> Result<ListeningSocket, Box<dyn std::error::Error>> {
    let dir = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").ok_or("XDG_RUNTIME_DIR is not set")?);
    let host = std::env::var_os("WAYLAND_DISPLAY").filter(|_| guest).map(|h| dir.join(h));
    let taken = |name: &str| {
        let at = dir.join(name);
        host.as_ref() == Some(&at) || at.is_symlink()
    };
    for name in (1..33).map(|n| format!("wayland-{n}")).filter(|n| !taken(n)) {
        match ListeningSocket::bind(&name) {
            Err(BindError::AlreadyInUse) => {}
            done => return Ok(done?),
        }
    }
    Err(BindError::AlreadyInUse.into())
}

/// Opens the socket and returns its name. `guest`: WAYLAND_DISPLAY is that of the desktop around us.
pub fn open(handle: &LoopHandle<'static, Minato>, guest: bool) -> Result<OsString, Box<dyn std::error::Error>> {
    let socket = free_name(guest)?;
    let name = socket.socket_name().ok_or("a socket without a name")?.to_os_string();
    let mut kept = File::open("/dev/null").ok();
    handle.insert_source(Generic::new(socket, Interest::READ, Mode::Level), move |_, socket, q| {
        let_in(q, &mut kept, false, || socket.accept());
        Ok(PostAction::Continue)
    })?;
    Ok(name)
}

/// Accepts the programs that wait at a socket. `kept` is a spare file: without it none could even be
/// turned away, and the loop would wake for them again and again. False if the socket is of no more use.
fn let_in(
    q: &mut Minato,
    kept: &mut Option<File>,
    boxed: bool,
    mut accept: impl FnMut() -> io::Result<Option<UnixStream>>,
) -> bool {
    let mut good = true;
    // At most 64 at once: the rest come after everybody else had a turn.
    for _ in 0..64 {
        match accept() {
            Ok(Some(stream)) => {
                let _ = q.dh.insert_client(stream, Arc::new(ClientState { boxed, ..Default::default() }));
            }
            Ok(None) => break,
            Err(e) if matches!(e.raw_os_error(), Some(libc::EMFILE | libc::ENFILE)) => {
                // accept fails this way even if nobody is waiting, so this has to find out.
                *kept = None;
                let somebody = matches!(accept(), Ok(Some(_)));
                *kept = File::open("/dev/null").ok();
                if !somebody {
                    break;
                }
                eprintln!("minato: a program was turned away: {e}");
            }
            // one that hung up again
            Err(e) if matches!(e.raw_os_error(), Some(libc::ECONNABORTED | libc::EINTR)) => {}
            Err(e) => {
                eprintln!("minato: a program did not get in: {e}");
                good = false;
                break;
            }
        }
    }
    if kept.is_none() {
        *kept = File::open("/dev/null").ok();
    }
    good
}

/// Whether this program may see what reaches beyond its own windows: not from a sandbox, and not
/// if nothing is known of it.
pub fn not_boxed(who: &Client) -> bool {
    who.get_data::<ClientState>().is_some_and(|c| !c.boxed)
}

/// `fn can_view` for a global that only programs outside of a sandbox may see.
#[macro_export]
macro_rules! not_for_the_boxed {
    ($data:ty) => {
        fn can_view(who: Client, _: &$data) -> bool {
            $crate::door::not_boxed(&who)
        }
    };
}

impl SecurityContextHandler for Minato {
    /// A sandbox gets its own listening socket. It stays open after the program that made it has
    /// ended, until the other end of `close_fd` is closed.
    fn context_created(&mut self, source: SecurityContextListenerSource, _: SecurityContext) {
        let (socket, end) = source.into_parts();
        let mut kept = File::open("/dev/null").ok();
        let door = self.handle.insert_source(Generic::new(socket, Interest::READ, Mode::Level), move |_, socket, q| {
            let accept = || match socket.accept() {
                Ok((stream, _)) => Ok(Some(stream)),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => Ok(None),
                Err(e) => Err(e),
            };
            // One that only fails would wake the loop for ever. Whoever made it can shut it down.
            Ok(if let_in(q, &mut kept, true, accept) { PostAction::Continue } else { PostAction::Remove })
        });
        let door = match door {
            Ok(door) => door,
            Err(e) => return eprintln!("minato: a sandbox gets no socket: {}", e.error),
        };
        // Not watched for reading: data on it would be no reason to close. A hangup is reported in
        // any case.
        let closes = self.handle.insert_source(Generic::new(end, Interest::EMPTY, Mode::Level), move |_, _, q| {
            q.handle.remove(door);
            Ok(PostAction::Remove)
        });
        if let Err(e) = closes {
            // Nobody could ever close it.
            eprintln!("minato: a sandbox gets no socket: {}", e.error);
            self.handle.remove(door);
        }
    }
}

smithay::delegate_security_context!(Minato);
