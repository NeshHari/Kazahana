//! `watari run` is two processes. The one the login has started only waits: it starts the session itself
//! as its child, keeps what that one says of its desktop, and starts it again after a crash. The new one
//! takes over the desktop as it is, with its windows, and the seat. Without this a crash of Watari ends the
//! login: a login screen comes back as soon as the process it started has ended.
//!
//! If this process is killed, the session and the desktop go with it, and the login screen comes back.

use super::*;
use crate::record::tied;
use crate::seat::{pair, peer};
use serde_json::{Value, json};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::sync::OnceLock;

/// Names the file through which the session hears its guard.
const LINE: &str = "WATARI_GUARDED";
static GUARD: OnceLock<OwnedFd> = OnceLock::new();

/// How long until the nth start after a crash, each within ten seconds of the one before. None: no more.
fn pause(quick: u32) -> Option<Duration> {
    [100, 300, 1000, 3000, 10_000].get(quick as usize).map(|ms| Duration::from_millis(*ms))
}

#[derive(Default)]
struct Known {
    /// What the session said last of its desktop (`Session::known`).
    desk: Value,
    /// The line to `watari seat`, and its pid.
    seat: Option<(OwnedFd, i32)>,
    /// How that desktop ended, if it did while this process was its parent.
    ended: Option<String>,
}
impl Known {
    fn desktop(&self) -> i32 {
        self.desk["pid"].as_i64().unwrap_or(0) as i32
    }
    fn hear(&mut self, word: &str, file: Option<OwnedFd>) {
        match (word.split_once(' '), file) {
            (Some(("desk", v)), _) => (self.desk, self.ended) = (serde_json::from_str(v).unwrap_or_default(), None),
            (Some(("seat", pid)), Some(file)) => self.seat = pid.parse().ok().map(|pid| (file, pid)),
            _ => self.seat = None,
        }
    }
    fn stands(&self) -> bool {
        self.desk["stands"] == true
    }
    /// What the next session hears first, and how the desktop ended that it takes over, if it did.
    fn first(&self) -> (Value, Option<String>) {
        let stands = self.stands();
        let seat = self.seat.as_ref().filter(|_| stands).map(|s| s.1);
        // The desktop had ended before the session crashed, which had not said so yet, and nobody knows how. A black
        // screen would stay. Counted as a logout: the login screen lets nobody in who was locked out.
        let unseen = || format!("ended {} 0 -", self.desktop());
        let ended =
            stands.then(|| self.ended.clone().or_else(|| (!resume::runs(self.desktop())).then(unseen))).flatten();
        // One that was to be locked again as it began still has to be.
        let locked = !stands && self.desk["locked"] == true;
        (json!({ "desk": if stands { &self.desk } else { &Value::Null }, "seat": seat, "locked": locked }), ended)
    }
    /// A desktop that was only just starting is not taken over: whoever knew what was to open on it is gone.
    fn clear(&mut self) {
        if self.stands() {
            return;
        }
        for pid in [&self.desk["old"], &self.desk["pid"], &self.desk["shows"]] {
            let pid = pid.as_i64().unwrap_or(0) as i32;
            if pid > 1 && resume::runs(pid) {
                kill_all(pid);
            }
        }
        self.ended = None;
    }
}

fn start(args: &[&str], known: &Known) -> io::Result<(i32, OwnedFd)> {
    let (ours, its) = pair()?;
    let fd = its.as_raw_fd();
    // This same program, even if an update has replaced the file.
    let mut c = Command::new("/proc/self/exe");
    std::os::unix::process::CommandExt::arg0(&mut c, "watari");
    c.arg("run").env(LINE, fd.to_string());
    match known.desk["wm"].as_str() {
        Some(name) => c.arg(name),
        None => c.args(args),
    };
    tied(&mut c, libc::SIGKILL);
    unsafe {
        std::os::unix::process::CommandExt::pre_exec(&mut c, move || {
            if libc::fcntl(fd, libc::F_SETFD, 0) < 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
        })
    };
    let seat = known.seat.as_ref().filter(|_| known.stands());
    let (first, ended) = known.first();
    peer::send(ours.as_raw_fd(), first.to_string().as_bytes(), seat.map(|s| s.0.as_raw_fd()))?;
    if let Some(ended) = ended {
        peer::send(ours.as_raw_fd(), ended.as_bytes(), None)?;
    }
    Ok((c.spawn()?.id() as i32, ours))
}

/// Of these the kernel tells through a file, so that one poll waits for everything.
fn signals() -> io::Result<OwnedFd> {
    unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        [libc::SIGCHLD, libc::SIGTERM, libc::SIGINT, libc::SIGHUP]
            .iter()
            .for_each(|s| _ = libc::sigaddset(&mut set, *s));
        libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
        match libc::signalfd(-1, &set, libc::SFD_CLOEXEC | libc::SFD_NONBLOCK) {
            fd if fd >= 0 => Ok(OwnedFd::from_raw_fd(fd)),
            _ => Err(io::Error::last_os_error()),
        }
    }
}
fn signal(from: &OwnedFd) -> Option<i32> {
    let mut one: libc::signalfd_siginfo = unsafe { std::mem::zeroed() };
    let n = size_of_val(&one);
    let got = unsafe { libc::read(from.as_raw_fd(), (&mut one as *mut libc::signalfd_siginfo).cast(), n) };
    (got == n as isize).then_some(one.ssi_signo as i32)
}
/// The next child that has ended: its pid, exit code and signal.
fn reaped() -> Option<(i32, Option<i32>, Option<i32>)> {
    let mut how = 0;
    let pid = unsafe { libc::waitpid(-1, &mut how, libc::WNOHANG) };
    (pid > 0).then(|| {
        let code = libc::WIFEXITED(how).then(|| libc::WEXITSTATUS(how));
        (pid, code, libc::WIFSIGNALED(how).then(|| libc::WTERMSIG(how)))
    })
}
fn poll(files: [RawFd; 2], wait: Option<Duration>) {
    let mut all = files.map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 });
    let ms = wait.map_or(-1, |d| d.as_millis().min(i32::MAX as u128) as i32);
    unsafe { libc::poll(all.as_mut_ptr(), 2, ms) };
}

/// Returns the session's exit code, once it has ended by itself or cannot be started any more.
pub(super) fn keep(args: &[&str]) -> io::Result<i32> {
    // Whatever a killed session leaves behind becomes this one's child: so it hears how the desktop ends.
    unsafe { libc::prctl(libc::PR_SET_CHILD_SUBREAPER, 1) };
    let signals = signals()?;
    let mut known = Known::default();
    let mut session = Some(start(args, &known)?);
    let (mut began, mut quick) = (Instant::now(), 0);
    // When it starts again, and until when an end is waited for that somebody else has asked for.
    let (mut again, mut told): (Option<Instant>, Option<Instant>) = (None, None);
    loop {
        let wait = [again, told.filter(|_| session.is_none())].into_iter().flatten().min();
        poll(
            [signals.as_raw_fd(), session.as_ref().map_or(-1, |s| s.1.as_raw_fd())],
            // One more, or it would look a moment too soon.
            wait.map(|at| at.saturating_duration_since(Instant::now()) + Duration::from_millis(1)),
        );
        let mut heard = session.as_ref().map(|s| s.1.as_raw_fd());
        while let Some(fd) = heard {
            let mut one = libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
            match unsafe { libc::poll(&mut one, 1, 0) } {
                1 => match peer::hear(fd) {
                    Ok(Some((word, file))) => known.hear(&word, file),
                    // It has ended, or is about to.
                    _ => {
                        heard = None;
                        if resume::runs(session.as_ref().map_or(0, |s| s.0)) {
                            thread::sleep(Duration::from_millis(5));
                        }
                    }
                },
                _ => heard = None,
            }
        }
        while let Some(s) = signal(&signals) {
            if s != libc::SIGCHLD {
                told.get_or_insert(Instant::now() + Duration::from_secs(7));
                kill(session.as_ref().map_or(known.desktop(), |s| s.0), s);
            }
        }
        while let Some((pid, code, by)) = reaped() {
            if session.as_ref().is_some_and(|s| s.0 == pid) {
                session = None;
                if let Some(code) = code.filter(|c| *c != 101) {
                    return Ok(code);
                }
                quick = if began.elapsed() < Duration::from_secs(10) { quick + 1 } else { 0 };
                again = pause(quick).map(|p| Instant::now() + p);
                let by = by.map_or("a panic".into(), |s| format!("signal {s}"));
                log(&format!(
                    "Watari itself crashed ({by}); {}",
                    if again.is_some() {
                        "it starts again, and the desktop goes on"
                    } else {
                        "it keeps crashing and is not started again. The desktop goes on without it"
                    }
                ));
                known.clear();
                if told.is_some() {
                    kill(known.desktop(), libc::SIGTERM);
                }
            } else if pid == known.desktop() {
                let n = |v: Option<i32>| v.map_or("-".into(), |v| v.to_string());
                let word = format!("ended {pid} {} {}", n(code), n(by));
                if let Some((_, line)) = &session {
                    let _ = peer::send(line.as_raw_fd(), word.as_bytes(), None);
                }
                known.ended = Some(word);
            }
        }
        if session.is_some() {
            continue;
        }
        if told.is_some() || again.is_none() {
            let over = known.ended.is_some() || !resume::runs(known.desktop());
            if over || told.is_some_and(|at| Instant::now() > at) {
                return Ok(1);
            }
        } else if again.is_some_and(|at| Instant::now() >= at) {
            (again, began) = (None, Instant::now());
            session = Some(start(args, &known)?);
        }
    }
}

// --- The session's side

/// What a session that crashed has left.
pub(super) struct Left {
    pub(super) desk: Value,
    pub(super) seat: Option<(OwnedFd, i32)>,
    /// The next desktop has to be locked as it begins.
    pub(super) locked: bool,
}
/// Whether this process is the session, and what it takes over. Called before there are threads.
pub(super) fn line() -> Option<Left> {
    let fd: RawFd = var(LINE)?.parse().ok().filter(|fd| *fd > 2)?;
    unsafe {
        // A session that is started from a terminal in this one has a guard of its own.
        std::env::remove_var(LINE);
        // Started through /proc/self/exe it would be called "exe".
        libc::prctl(libc::PR_SET_NAME, c"watari".as_ptr());
        if libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) < 0 {
            return None;
        }
    }
    let line = GUARD.get_or_init(|| unsafe { OwnedFd::from_raw_fd(fd) });
    let (word, file) = peer::hear(line.as_raw_fd()).ok()??;
    let v: Value = serde_json::from_str(&word).ok()?;
    Some(Left {
        desk: v["desk"].clone(),
        seat: file.zip(v["seat"].as_i64().map(|pid| pid as i32)),
        locked: v["locked"] == true,
    })
}
/// The process that is there for as long as the login: the guard, or this one if it has none.
pub(super) fn pid() -> u32 {
    if GUARD.get().is_some() { std::os::unix::process::parent_id() } else { process::id() }
}
fn say(word: &str, file: Option<RawFd>) {
    if let Some(line) = GUARD.get() {
        let _ = peer::send(line.as_raw_fd(), word.as_bytes(), file);
    }
}
pub(super) fn desk(known: Value) {
    say(&format!("desk {known}"), None);
}
/// The line to `watari seat`, for the next session if this one crashes. Without one there is no seat.
pub fn seat(line: Option<(&OwnedFd, i32)>) {
    match line {
        Some((line, pid)) => say(&format!("seat {pid}"), Some(line.as_raw_fd())),
        None => say("no-seat", None),
    }
}
/// The desktop taken over is the guard's child, so the guard says when it ends.
pub(super) fn hears(tell: Sender<Event>, desktop: i32, gone: Arc<AtomicBool>) {
    let Some(line) = GUARD.get() else { return };
    thread::spawn(move || {
        while let Ok(Some((word, _))) = peer::hear(line.as_raw_fd()) {
            if let Some((pid, code, by)) = ended(&word).filter(|e| e.0 == desktop) {
                gone.store(true, SeqCst);
                let _ = DESKTOP.compare_exchange(pid, 0, SeqCst, SeqCst);
                let _ = tell.send(Event::Ended(pid, code, by));
            }
        }
    });
}
fn ended(word: &str) -> Option<(i32, Option<i32>, Option<i32>)> {
    let mut words = word.strip_prefix("ended ")?.split(' ');
    let pid = words.next()?.parse().ok()?;
    let mut next = || words.next().and_then(|w| w.parse().ok());
    Some((pid, next(), next()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_end_is_told_as_it_was() {
        assert_eq!(ended("ended 12 0 -"), Some((12, Some(0), None)));
        assert_eq!(ended("ended 12 - 9"), Some((12, None, Some(9))));
        assert_eq!(ended("desk {}"), None);
    }
    #[test]
    fn it_does_not_try_for_ever() {
        assert!(pause(0).is_some_and(|p| p < Duration::from_millis(500)) && pause(5).is_none());
    }
    #[test]
    fn nobody_gets_in_or_stays_in_the_dark() {
        let mut k = Known::default();
        assert_eq!(k.first(), (json!({"desk": null, "seat": null, "locked": false}), None));
        k.hear("desk {\"pid\":0,\"stands\":false,\"locked\":true}", None);
        assert_eq!(k.first().0["locked"], true, "it was being locked again");
        k.hear(&format!("desk {{\"pid\":{},\"stands\":true}}", process::id()), None);
        assert_eq!(k.first().1, None);
        // No process can have this number.
        k.hear("desk {\"pid\":2000000000,\"stands\":true}", None);
        assert_eq!(k.first().1.as_deref(), Some("ended 2000000000 0 -"));
        k.ended = Some("ended 2000000000 - 9".into());
        assert_eq!(k.first().1, k.ended);
    }
    #[test]
    fn the_last_word_counts() {
        let mut k = Known::default();
        k.hear("desk {\"pid\":7,\"stands\":true}", None);
        k.ended = Some("ended 7 0 -".into());
        k.hear("desk {\"pid\":8,\"stands\":false}", None);
        assert!(k.desktop() == 8 && k.ended.is_none(), "the end was another desktop's");
        let (line, _) = pair().unwrap();
        k.hear("seat 5", Some(line));
        assert_eq!(k.seat.as_ref().map(|s| s.1), Some(5));
        k.hear("no-seat", None);
        assert!(k.seat.is_none());
    }
}
