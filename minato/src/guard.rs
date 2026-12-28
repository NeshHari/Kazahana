//! What survives a crash of Minato. On a text console the shell that started Minato is still open
//! behind it, so a crash, or the kernel's OOM killer, would open a locked computer. Three things
//! prevent that:
//!
//! - While the screens are locked, Minato holds a lock (flock) on a file beside the socket. The
//!   kernel releases it however Minato ends. The next Minato in the same session finds the file and
//!   starts black and locked. The guard below also knows it without a file, because a full directory
//!   takes no new one.
//! - `minato` on a screen is two processes: a small guard that waits, and the one that does the work.
//!   When that one crashes the guard starts it again, so the shell never gets the console back.
//!   While locked it never gives up.
//! - Between the two the console is visible for a moment and gets the keys, and somebody may be
//!   typing a password. So the guard keeps it black, whoever writes there, and throws the keys away.
//!
//! It does not help when the guard is killed as well, or against a console on which someone is
//! logged in already.

use std::{
    fs::{File, OpenOptions},
    io::Write,
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::fs::{FileExt, OpenOptionsExt},
        unix::process::ExitStatusExt,
    },
    path::PathBuf,
    process::Command,
    sync::OnceLock,
    time::{Duration, Instant},
};

fn runtime() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|p| p.is_absolute())
}

/// One byte of memory that the guard shares with the Minato it starts: 1 while the screens are
/// locked. It is there before anything is locked, so that writing it needs no room anywhere.
struct Known(File);

impl Known {
    fn new() -> std::io::Result<Known> {
        // SAFETY: a call with a valid string.
        let fd = unsafe { libc::memfd_create(c"minato-locked".as_ptr(), 0) };
        if fd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        // SAFETY: the file is new and nobody else's.
        let known = Known(unsafe { File::from_raw_fd(fd) });
        known.set(false)?;
        Ok(known)
    }
    fn set(&self, locked: bool) -> std::io::Result<()> {
        self.0.write_all_at(&[locked as u8], 0)
    }
    /// What cannot be read counts as locked.
    fn locked(&self) -> bool {
        let mut is = [1];
        self.0.read_exact_at(&mut is, 0).is_err() || is[0] != 0
    }
}

/// Tells the Minato that the guard starts which open file that is.
const KNOWN: &str = "MINATO_KNOWN";
/// What this Minato shares with its guard, if it has one.
static GUARD: OnceLock<Known> = OnceLock::new();

/// Called first, while there is one thread. Nothing that Minato starts gets the file or hears of it.
pub fn has_one() {
    let Some(fd) = std::env::var(KNOWN).ok().and_then(|n| n.parse::<i32>().ok()) else { return };
    // SAFETY: there is one thread, as said above.
    unsafe { std::env::remove_var(KNOWN) };
    // SAFETY: only sets a flag, and fails if there is no such file.
    if unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) } == 0 {
        // SAFETY: the guard left it open for this process, and nothing else in here knows of it.
        let _ = GUARD.set(Known(unsafe { File::from_raw_fd(fd) }));
    }
}

/// Held as long as the screens are locked.
pub struct Mark {
    file: Option<(PathBuf, File)>,
}

fn hold(at: &PathBuf, new: bool) -> std::io::Result<Option<File>> {
    let f = OpenOptions::new()
        .read(true)
        .write(true)
        .create(new)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(at)?;
    // SAFETY: the file is open.
    Ok((unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0).then_some(f))
}

impl Mark {
    pub fn set() -> Mark {
        let guard = GUARD.get().is_some_and(|g| {
            g.set(true).inspect_err(|e| eprintln!("minato: its guard does not know of the lock: {e}")).is_ok()
        });
        let file = runtime().and_then(|d| {
            let at = d.join(format!("minato-locked.{}", std::process::id()));
            match hold(&at, true) {
                Ok(held) => held.map(|f| (at, f)),
                Err(e) => {
                    let crash = if guard { "a crash that takes the guard too" } else { "a crash" };
                    eprintln!("minato: locked, but {crash} would open it: {}: {e}", at.display());
                    None
                }
            }
        });
        Mark { file }
    }
    /// Only after an unlock. Otherwise all of it stays, whatever ends Minato.
    pub fn clear(self) {
        if let Some(Err(e)) = GUARD.get().map(|g| g.set(false)) {
            eprintln!("minato: unlocked, but its guard does not know: {e}");
        }
        if let Some((at, _)) = &self.file {
            let _ = std::fs::remove_file(at);
        }
    }
}

/// The files of those that ended while locked. If the flock is held, that Minato still runs.
fn left() -> Vec<PathBuf> {
    let Some(files) = runtime().and_then(|d| std::fs::read_dir(d).ok()) else { return vec![] };
    let all =
        files.flatten().filter(|f| f.file_name().to_string_lossy().starts_with("minato-locked.")).map(|f| f.path());
    all.filter(|p| matches!(hold(p, false), Ok(Some(_)))).collect()
}

/// Whether to start locked. The new file is there before the old ones are removed.
pub fn was_locked() -> Option<Mark> {
    let old = left();
    if old.is_empty() && !GUARD.get().is_some_and(Known::locked) {
        return None;
    }
    let mark = Mark::set();
    if let Some((at, _)) = &mark.file {
        old.iter().filter(|p| *p != at).for_each(|p| drop(std::fs::remove_file(p)));
    }
    Some(mark)
}

/// Whether this process is to be the guard. The checks go by Minato's pid and exit code, so there
/// is none with MINATO_ORDERS, unless MINATO_GUARD=1.
pub fn wanted(headless: bool) -> bool {
    match std::env::var("MINATO_GUARD").as_deref() {
        Ok("1") => true,
        Ok(_) => false, // the Minato that the guard starts has a 0 here
        Err(_) => !headless && std::env::var_os("MINATO_ORDERS").is_none(),
    }
}

/// The text console this was started on, black and without echo while this exists.
struct Dark {
    tty: File,
    keys: libc::termios,
    /// Watari's pid, if it set the colour (MINATO_GROUND). Then it restores the console itself, after
    /// the next desktop is there, so nobody sees the console in between (watari/src/hold.rs).
    parent: Option<i32>,
}
/// Sets all sixteen colours of the console to black, or to MINATO_GROUND, and hides the cursor:
/// nothing on it can be read.
fn one_colour(ground: Option<&str>) -> String {
    let c = ground.filter(|g| g.len() == 6 && g.bytes().all(|b| b.is_ascii_hexdigit())).unwrap_or("000000");
    (0..16).map(|n| format!("\x1b]P{n:X}{c}")).collect::<String>() + "\x1b[?25l"
}
/// The console's own colours and the cursor. Switching reverse video on and off redraws the text.
const PLAIN: &str = "\x1b]R\x1b[?25h\x1b[?5h\x1b[?5l";
const KDGETMODE: libc::c_ulong = 0x4b3b;

impl Dark {
    /// None in a terminal window or without a terminal.
    fn new() -> Option<Dark> {
        let mut tty = OpenOptions::new().read(true).write(true).custom_flags(libc::O_NOCTTY).open("/dev/tty").ok()?;
        let (fd, mut mode) = (tty.as_raw_fd(), 0i32);
        // SAFETY: the file is open, and both calls only fill in what they are given.
        let keys = unsafe {
            let mut keys: libc::termios = std::mem::zeroed();
            if libc::ioctl(fd, KDGETMODE as _, &mut mode) != 0 || libc::tcgetattr(fd, &mut keys) != 0 {
                return None;
            }
            keys
        };
        let mut deaf = keys;
        // no echo, no line left for whoever reads next, and no Ctrl+C for watari
        deaf.c_lflag &= !(libc::ECHO | libc::ECHONL | libc::ICANON | libc::ISIG);
        // SAFETY: the file is open.
        let told = unsafe { libc::tcsetattr(fd, libc::TCSAFLUSH, &deaf) } == 0;
        let ground = std::env::var("MINATO_GROUND").ok();
        if let Some(e) = tty
            .write_all(one_colour(ground.as_deref()).as_bytes())
            .err()
            .or_else(|| (!told).then(std::io::Error::last_os_error))
        {
            eprintln!("minato: after a crash the console would be seen for a moment: {e}");
        }
        // SAFETY: only asks.
        let parent = ground.map(|_| unsafe { libc::getppid() });
        Some(Dark { tty, keys, parent })
    }
}
impl Drop for Dark {
    fn drop(&mut self) {
        // TCSAFLUSH also throws away what was typed meanwhile.
        // SAFETY: the file is open.
        unsafe { libc::tcsetattr(self.tty.as_raw_fd(), libc::TCSAFLUSH, &self.keys) };
        // If watari is gone, nobody else restores the colours.
        // SAFETY: only asks.
        if self.parent != Some(unsafe { libc::getppid() }) {
            let _ = self.tty.write_all(PLAIN.as_bytes());
        }
    }
}

/// Starts Minato, waits for its end, and starts it again if that was a crash.
pub fn wait() -> ! {
    let end = keep();
    std::process::exit(end)
}

fn keep() -> i32 {
    let mut heard = signals(&[libc::SIGTERM, libc::SIGHUP, libc::SIGCHLD]);
    // the console's own keys, such as Ctrl+C, end nothing
    // SAFETY: nothing runs in a handler.
    unsafe {
        for s in [libc::SIGINT, libc::SIGQUIT, libc::SIGTSTP, libc::SIGTTOU] {
            libc::signal(s, libc::SIG_IGN);
        }
    }
    let _dark = Dark::new();
    let known = Known::new().inspect_err(|e| eprintln!("minato: its guard cannot be told of a lock: {e}")).ok();
    let mut pause = Duration::from_millis(200);
    loop {
        let began = Instant::now();
        let me = std::env::current_exe().unwrap_or_else(|_| "minato".into());
        let mut minato = Command::new(me);
        minato.args(std::env::args_os().skip(1)).env("MINATO_GUARD", "0");
        if let Some(k) = &known {
            minato.env(KNOWN, k.0.as_raw_fd().to_string());
        }
        crate::hears_signals(&mut minato);
        let mut child = match minato.spawn() {
            Ok(c) => c,
            Err(e) => {
                eprintln!("minato: ends: it could not be started: {e}");
                return 1;
            }
        };
        let mut told = false;
        let end = loop {
            if let Ok(Some(end)) = child.try_wait() {
                break end;
            }
            if let Some(s @ (libc::SIGTERM | libc::SIGHUP)) = next(&mut heard, None) {
                told = true;
                // SAFETY: it has not been waited for, so the pid is still its own.
                unsafe { libc::kill(child.id() as i32, s) };
            }
        };
        let locked = known.as_ref().is_some_and(Known::locked) || !left().is_empty();
        let fell = !end.success();
        if fell {
            let core = if end.core_dumped() { ", with a core" } else { "" };
            eprintln!("minato: ends: {end}{core}, after {} s", began.elapsed().as_secs());
        }
        // One that crashes at once would do it again. While locked it is started again all the same.
        if told || !locked && (!fell || began.elapsed() < Duration::from_secs(5)) {
            return end.code().unwrap_or(1);
        }
        pause = if began.elapsed() > Duration::from_secs(60) {
            Duration::from_millis(200)
        } else {
            (pause * 2).min(Duration::from_secs(30))
        };
        eprintln!("minato: starts again{}", if locked { ", locked" } else { "" });
        let until = Instant::now() + pause;
        while let Some(left) = until.checked_duration_since(Instant::now()) {
            if let Some(libc::SIGTERM | libc::SIGHUP) = next(&mut heard, Some(left)) {
                return 0;
            }
        }
    }
}

fn signals(which: &[i32]) -> libc::sigset_t {
    // SAFETY: fills the set and blocks these signals, so that they can be waited for.
    unsafe {
        let mut set = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        for s in which {
            libc::sigaddset(&mut set, *s);
        }
        libc::sigprocmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
        set
    }
}

fn next(set: &mut libc::sigset_t, wait: Option<Duration>) -> Option<i32> {
    // SAFETY: only waits.
    let s = unsafe {
        match wait {
            None => libc::sigwaitinfo(set, std::ptr::null_mut()),
            Some(w) => libc::sigtimedwait(
                set,
                std::ptr::null_mut(),
                &libc::timespec { tv_sec: w.as_secs() as _, tv_nsec: w.subsec_nanos() as _ },
            ),
        }
    };
    (s > 0).then_some(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_guard_knows_of_a_lock_without_a_file() {
        let guard = Known::new().unwrap();
        assert!(!guard.locked());
        let minato = Known(guard.0.try_clone().unwrap());
        minato.set(true).unwrap();
        drop(minato);
        assert!(guard.locked());
        guard.set(false).unwrap();
        assert!(!guard.locked());
        guard.0.set_len(0).unwrap();
        assert!(guard.locked(), "what cannot be read counts as locked");
    }
}
