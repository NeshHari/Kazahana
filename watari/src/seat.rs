//! `watari seat`: a small process that holds the graphics card and the keyboards for the whole
//! session, and gives them to one desktop after the other.
//!
//! Without it every desktop gets them from logind and releases them only when it ends: the screen
//! goes off, and the console paints over it. With it the old desktop is only told to stop, the
//! picture is put on the screen in the same moment, and the next desktop has the card before the
//! old one has ended. The desktops need no change for it: libseat, which all three use, can talk
//! to a seatd instead of logind, and this process speaks seatd's protocol (LIBSEAT_BACKEND,
//! SEATD_SOCK). logind still sees one session that has the card, so sleep, the lock and
//! Ctrl+Alt+F3 work as usual.
//!
//! - `speech.rs` is seatd's protocol, `libseat.rs` asks the machine for the seat, `peer.rs` knows
//!   which process is on the other end, `holder.rs` decides who has the seat.
//! - Only a process that Watari itself started gets in, because whoever has the seat reads the keyboards.
//! - It is a separate process that does nothing else, because the desktop ends when it does. If it
//!   crashes, it is started again, and then the desktop.
//! - If Watari crashes, it stays, and the next Watari goes on with it (session/guard.rs).

mod holder;
mod libseat;
pub mod peer;
mod speech;

use crate::hold;
use crate::session::log;
use crate::util::*;
use holder::Holder;
use peer::May;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::net::UnixListener;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use std::{fs, io, thread};

fn door() -> PathBuf {
    own().join("seat.sock")
}
/// Holds the reason why there is no seat, for `watari doctor`.
fn why() -> PathBuf {
    own().join("seat.why")
}

/// `watari seat`. Its stdin is a socket to the Watari that started it.
pub fn run(args: &[&str]) -> Result<(), String> {
    let (mut kind, mut n) = (0i32, 4);
    let asked =
        unsafe { libc::getsockopt(0, libc::SOL_SOCKET, libc::SO_TYPE, &mut kind as *mut i32 as *mut _, &mut n) };
    if !args.is_empty() || asked != 0 || kind != libc::SOCK_SEQPACKET {
        return Err("\"watari run\" starts this by itself: it has the card and the keyboards for the desktops".into());
    }
    unsafe {
        // At logout every process gets these at once. This one has to end last.
        for s in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
            libc::signal(s, libc::SIG_IGN);
        }
        libc::umask(0o177);
    }
    let begun = begin();
    // So that no other process can take a keyboard out of this one. Only after `begin`:
    // logind has to see first whose process it is.
    unsafe { libc::prctl(libc::PR_SET_DUMPABLE, 0) };
    match begun {
        Ok((holder, door)) => {
            let _ = peer::send(0, b"up", None);
            let ended = serve(holder, &door, 0);
            let _ = fs::remove_file(self::door());
            ended.map_err(|e| format!("the seat: {e}"))
        }
        Err(e) => {
            let _ = peer::send(0, format!("no: {e}").as_bytes(), None);
            Err(format!("the seat: {e}"))
        }
    }
}
fn begin() -> io::Result<(Holder<libseat::Libseat>, UnixListener)> {
    // A holder that crashed a moment ago may still count as the owner of the seat.
    let until = Instant::now() + Duration::from_secs(1);
    let seat = loop {
        match libseat::Libseat::new() {
            Err(e) if e.raw_os_error().is_some() && Instant::now() < until => thread::sleep(Duration::from_millis(50)),
            done => break done?,
        }
    };
    let _ = fs::remove_file(door());
    let door = UnixListener::bind(door())?;
    door.set_nonblocking(true)?;
    let name = seat.name.clone();
    Ok((Holder::new(seat, &name), door))
}
/// `line` is the socket to Watari.
fn serve<S: holder::Seat>(mut h: Holder<S>, door: &UnixListener, line: RawFd) -> io::Result<()> {
    let mut watari = true;
    loop {
        for front in h.seat.hear()? {
            h.in_front(front);
        }
        if !watari && h.alone() {
            return Ok(());
        }
        let lines = h.lines();
        let poll =
            |fd: RawFd, listen: bool| libc::pollfd { fd, events: if listen { libc::POLLIN } else { 0 }, revents: 0 };
        // Clients that are not known yet are not read; poll only tells when they hang up.
        let mut all =
            vec![poll(h.seat.fd(), true), poll(if watari { line } else { -1 }, true), poll(door.as_raw_fd(), true)];
        all.extend(lines.iter().map(|(nth, fd)| poll(*fd, !h.waits(*nth))));
        let next = h.next().map(|at| at.saturating_duration_since(Instant::now()).as_millis() as i32 + 1);
        // Without Watari nothing tells when the last desktop has ended, so look twice a second.
        let wait = [next, (!watari).then_some(500)].into_iter().flatten().min().unwrap_or(-1);
        unsafe { libc::poll(all.as_mut_ptr(), all.len() as _, wait) };
        if all[1].revents != 0 {
            match peer::hear(line) {
                Ok(Some((word, file))) => {
                    let said = told(&mut h, &word, file);
                    let _ = peer::send(line, said.as_bytes(), None);
                }
                Err(e) if matches!(e.kind(), io::ErrorKind::Interrupted | io::ErrorKind::WouldBlock) => {}
                _ => watari = false,
            }
        }
        for (one, (nth, _)) in all[3..].iter().zip(&lines) {
            if one.revents != 0 {
                if h.waits(*nth) { h.leave(*nth) } else { h.hear(*nth) }
            }
        }
        if all[2].revents != 0
            && let Ok((line, _)) = door.accept()
        {
            h.come(line);
        }
        h.know();
        h.rise();
    }
}
/// How a process that may connect is announced: whether it is a guard, and whether the desktop dozes.
const EXPECT: [(&str, (bool, bool)); 4] = [
    ("expect self", (false, false)),
    ("expect guard", (true, false)),
    ("expect dozing", (false, true)),
    ("expect guard, dozing", (true, true)),
];
fn expect(how: (bool, bool)) -> &'static str {
    EXPECT.iter().find(|e| e.1 == how).unwrap().0
}
fn expected(word: &str) -> Option<(bool, bool)> {
    EXPECT.iter().find(|e| e.0 == word).map(|e| e.1)
}
/// Does what Watari asks, and returns the answer.
fn told<S: holder::Seat>(h: &mut Holder<S>, word: &str, file: Option<OwnedFd>) -> String {
    let mut lines = word.lines();
    match (lines.next(), file) {
        (Some(what), Some(process)) if let Some((guard, dozes)) = expected(what) => {
            h.expect(May::from(process, guard, dozes));
            "ok".into()
        }
        (Some("wake"), None) => {
            h.wake();
            "ok".into()
        }
        (Some("hold"), None) => {
            let Some(all) = lines.map(hold::heard).collect::<Option<Vec<_>>>() else {
                return "error: a picture that is none".into();
            };
            let all: Vec<(String, holder::Show)> =
                all.iter().map(|(card, put)| (card.clone(), put as holder::Show)).collect();
            h.hold(&all).map_or_else(|e| format!("error: {e}"), |n| format!("ok {n}"))
        }
        (Some("front"), None) => format!("ok {}", h.front as u8),
        _ => "error: not understood".into(),
    }
}

/// Watari's side: starts `watari seat`, starts it again after a crash, and talks to it.
#[derive(Clone)]
pub struct Keeper(Arc<(Mutex<State>, Condvar)>);
struct State {
    is: Is,
    /// The process that may connect, to be told again to a new `watari seat`.
    may: Option<(OwnedFd, bool)>,
    ends: bool,
}
enum Is {
    Starting,
    Up(Arc<OwnedFd>),
    Gone,
}
/// `watari seat` as a process: a child, or one that a session before this one has started.
enum Runs {
    Ours(std::process::Child),
    Taken(Option<OwnedFd>, i32),
}
impl Runs {
    fn pid(&self) -> i32 {
        match self {
            Runs::Ours(child) => child.id() as i32,
            Runs::Taken(_, pid) => *pid,
        }
    }
    /// Returns once it has ended, and how.
    fn wait(&mut self) -> String {
        match self {
            Runs::Ours(child) => child.wait().map_or_else(|e| e.to_string(), |s| s.to_string()),
            Runs::Taken(process, _) => {
                // A pidfd can be read once its process has ended.
                while let Some(process) = process {
                    let mut one = libc::pollfd { fd: process.as_raw_fd(), events: libc::POLLIN, revents: 0 };
                    if unsafe { libc::poll(&mut one, 1, -1) } > 0 {
                        break;
                    }
                }
                "it is gone".into()
            }
        }
    }
}
/// How often in a row it is started again after a crash.
const TRIES: u32 = 5;

impl Keeper {
    /// It starts in the background; whoever needs it waits for it.
    pub fn new() -> Keeper {
        let one = Keeper(Arc::new((Mutex::new(State { is: Is::Starting, may: None, ends: false }), Condvar::new())));
        let mine = one.clone();
        thread::spawn(move || mine.keep(None));
        one
    }
    /// One that runs already: the line to it, its pid, and the desktop that has the seat.
    pub fn again(line: OwnedFd, pid: i32, desktop: i32, guard: bool) -> Keeper {
        let may = peer::open(desktop).ok().map(|process| (process, guard));
        let one = Keeper(Arc::new((Mutex::new(State { is: Is::Starting, may, ends: false }), Condvar::new())));
        let mine = one.clone();
        thread::spawn(move || mine.keep(Some((line, pid))));
        one
    }
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.0.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn is(&self, is: Is) {
        self.state().is = is;
        self.0.1.notify_all();
    }
    fn keep(&self, mut there: Option<(OwnedFd, i32)>) {
        let (mut was_up, mut tries) = (false, 0);
        while !self.state().ends {
            let began = Instant::now();
            let again = there.is_some();
            let up = match there.take() {
                Some((line, pid)) => Ok((Runs::Taken(peer::open(pid).ok(), pid), line)),
                None => start().and_then(|(mut child, line)| match answer(&line, patience(5000)) {
                    Ok(word) if word == "up" => Ok((Runs::Ours(child), line)),
                    Ok(word) => {
                        let _ = child.wait();
                        Err(io::Error::other(word.strip_prefix("no: ").unwrap_or(&word).to_string()))
                    }
                    Err(e) => {
                        let _ = child.kill();
                        let _ = child.wait();
                        Err(e)
                    }
                }),
            };
            match up {
                Ok((mut child, line)) => {
                    let _ = fs::remove_file(why());
                    let line = Arc::new(line);
                    crate::session::keep_seat(Some((&line, child.pid())));
                    {
                        let mut state = self.state();
                        if let Some((process, guard)) = state.may.as_ref().filter(|_| !again) {
                            let _ = ask(&line, expect((*guard, false)), Some(process.as_raw_fd()));
                        }
                        if !state.ends {
                            state.is = Is::Up(line);
                        }
                        self.0.1.notify_all();
                    }
                    was_up = true;
                    let end = child.wait();
                    crate::session::keep_seat(None);
                    if self.state().ends {
                        return self.is(Is::Gone);
                    }
                    log(&format!("\"watari seat\" crashed ({}), and the desktop with it; both start again", end));
                    self.is(Is::Starting);
                    // Hyprland goes on without card and keyboards, and nobody could leave it, so it
                    // is ended here. Minato ends by itself, and its guard starts it again, locked if it was.
                    if self.state().may.as_ref().is_some_and(|(_, guard)| !guard) {
                        crate::session::fall();
                    }
                    if began.elapsed() > Duration::from_secs(60) {
                        tries = 0;
                    }
                }
                Err(e) => {
                    let _ = fs::create_dir_all(own()).and_then(|()| write(&why(), &e.to_string()));
                    log(&format!("the seat: {e}"));
                    tries = tries.max(if was_up { 0 } else { TRIES });
                }
            }
            tries += 1;
            if tries > TRIES {
                log(
                    "\"watari seat\" is not started again: each desktop now takes the graphics card by itself, and the screen is dark for a moment between two of them",
                );
                self.is(Is::Gone);
                if was_up {
                    // Minato's guard would go on starting a Minato that looks for the seat here. If
                    // it was locked, the next desktop sees that and starts locked.
                    crate::session::fall();
                }
                return;
            }
            thread::sleep(Duration::from_millis(100 * (tries as u64 - 1)));
        }
        self.is(Is::Gone);
    }
    fn line(&self) -> Option<Arc<OwnedFd>> {
        let state = self.state();
        let (state, _) = self
            .0
            .1
            .wait_timeout_while(state, patience(7000), |s| matches!(s.is, Is::Starting))
            .unwrap_or_else(|e| e.into_inner());
        match &state.is {
            Is::Up(line) => Some(line.clone()),
            _ => None,
        }
    }
    /// Whether the desktops get the card from it. Waits while it is starting.
    pub fn there(&self) -> bool {
        self.line().is_some()
    }
    /// Makes this desktop ask here and not logind. Returns whether it will.
    pub fn tell(&self, desktop: &mut Command) -> bool {
        let there = self.there();
        if there {
            desktop.env("LIBSEAT_BACKEND", "seatd").env("SEATD_SOCK", door());
        }
        there
    }
    /// Lets this process, which Watari has just started, connect, and no other. One that `dozes`
    /// draws nothing until `wake`.
    pub fn expect(&self, pid: i32, guard: bool, dozes: bool) {
        let Some(line) = self.line() else { return };
        let done = peer::open(pid).and_then(|process| {
            let said = ask(&line, expect((guard, dozes)), Some(process.as_raw_fd()));
            self.state().may = Some((process, guard));
            said
        });
        if let Err(e) = done {
            log(&format!("the seat: {e}"));
        }
    }
    /// The picture lies over the new desktop, or never will: it draws from here on.
    pub fn wake(&self) {
        if let Some(line) = self.line()
            && let Err(e) = ask(&line, "wake", None)
        {
            log(&format!("the seat: {e}"));
        }
    }
    /// Takes the seat from the desktop that has it, and puts the picture on the screens.
    pub fn hold(&self, held: Option<&hold::Held>) -> Result<(), String> {
        let line = self.line().ok_or("\"watari seat\" is not running")?;
        ask(&line, &format!("hold\n{}", held.map(hold::Held::said).unwrap_or_default()), None)
            .map(drop)
            .map_err(|e| e.to_string())
    }
    /// Whether this session is in front and may use the card. After a switch back to its console
    /// this takes a moment to become true.
    pub fn front(&self) -> bool {
        self.line().is_none_or(|line| ask(&line, "front", None).is_ok_and(|said| said == "ok 1"))
    }
    /// The session is over. When this returns, the console belongs to the machine again.
    pub fn end(self) {
        let mut state = self.state();
        state.ends = true;
        if let Is::Up(line) = &state.is {
            // Watari's guard has it too, so that closing it is not enough.
            unsafe { libc::shutdown(line.as_raw_fd(), libc::SHUT_RDWR) };
            // This ends the line, and no desktop is left: so `watari seat` ends.
            state.is = Is::Starting;
            let _ = self.0.1.wait_timeout_while(state, patience(1500), |s| matches!(s.is, Is::Starting));
        }
        let _ = fs::remove_file(why());
    }
}
/// Both ends of a socket that keeps messages apart.
pub fn pair() -> io::Result<(OwnedFd, OwnedFd)> {
    let mut ends = [-1; 2];
    if unsafe { libc::socketpair(libc::AF_UNIX, libc::SOCK_SEQPACKET | libc::SOCK_CLOEXEC, 0, ends.as_mut_ptr()) } != 0
    {
        return Err(io::Error::last_os_error());
    }
    let [ours, its] = ends.map(|fd| unsafe { OwnedFd::from_raw_fd(fd) });
    Ok((ours, its))
}
fn start() -> io::Result<(std::process::Child, OwnedFd)> {
    let (ours, its) = pair()?;
    // This same program, even if an update has replaced the file.
    let child = Command::new("/proc/self/exe")
        .arg("seat")
        .stdin(Stdio::from(its))
        .stdout(Stdio::null())
        .process_group(0)
        .spawn()?;
    Ok((child, ours))
}
fn answer(line: &OwnedFd, wait: Duration) -> io::Result<String> {
    let end = Instant::now() + wait;
    loop {
        let left = end.saturating_duration_since(Instant::now());
        let mut one = libc::pollfd { fd: line.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        unsafe { libc::poll(&mut one, 1, left.as_millis() as i32) };
        if one.revents != 0 {
            return peer::hear(line.as_raw_fd())?
                .map(|(word, _)| word)
                .ok_or_else(|| io::Error::other("\"watari seat\" has ended"));
        }
        if left.is_zero() {
            return Err(io::Error::new(io::ErrorKind::TimedOut, "\"watari seat\" does not answer"));
        }
    }
}
/// Sends one request and returns its answer, never two at a time.
fn ask(line: &OwnedFd, word: &str, file: Option<RawFd>) -> io::Result<String> {
    static TURN: Mutex<()> = Mutex::new(());
    let _turn = TURN.lock();
    // Drop answers that came too late for an earlier request.
    while answer(line, Duration::ZERO).is_ok() {}
    peer::send(line.as_raw_fd(), word.as_bytes(), file)?;
    let said = answer(line, patience(1500))?;
    match said.strip_prefix("error: ") {
        Some(e) => Err(io::Error::other(e.to_string())),
        None => Ok(said),
    }
}

/// For `watari doctor`: what the screen does during a crossing, or why `watari seat` does not run.
pub fn look() -> Result<String, String> {
    if let Ok(why) = fs::read_to_string(why()) {
        return Err(why);
    }
    Ok(if door().exists() { "the picture stays on the screen while you change desktops" } else { "" }.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// In front from the beginning if true. Its only device is /dev/null.
    struct Null(bool);
    impl holder::Seat for Null {
        fn fd(&self) -> RawFd {
            -1
        }
        fn hear(&mut self) -> io::Result<Vec<bool>> {
            Ok(if std::mem::take(&mut self.0) { vec![true] } else { vec![] })
        }
        fn open(&mut self, path: &str) -> io::Result<(i32, OwnedFd)> {
            if path == "/dev/null" {
                Ok((7, fs::File::open(path)?.into()))
            } else {
                Err(io::Error::from_raw_os_error(libc::EACCES))
            }
        }
        fn close(&mut self, _: i32) {}
        fn rests(&mut self) {}
        fn go(&mut self, _: i32) -> io::Result<()> {
            Ok(())
        }
    }
    #[test]
    #[ignore = "the next one starts it"]
    fn as_a_desktop() {
        libseat::tests::as_a_desktop();
    }
    #[test]
    #[ignore = "the last one starts it"]
    fn as_one_that_dozes() {
        libseat::tests::as_one_that_dozes();
    }
    /// The libseat that the desktops use, against the protocol as it is written here.
    #[test]
    fn libseat_itself_is_answered_and_a_stranger_is_not() {
        // Safe: only looks whether it is there.
        if unsafe { libc::dlopen(c"libseat.so.1".as_ptr(), libc::RTLD_NOW) }.is_null() {
            return eprintln!("no libseat here: nothing was tried");
        }
        let at = std::env::temp_dir().join(format!("watari-seat-{}", std::process::id()));
        let _ = fs::remove_file(&at);
        let door = UnixListener::bind(&at).unwrap();
        door.set_nonblocking(true).unwrap();
        let (line, its) = pair().unwrap();
        let serves = thread::spawn(move || {
            serve(Holder::new(Null(true), "seat0"), &door, its.as_raw_fd()).map_err(|e| e.to_string())
        });
        let me = std::env::current_exe().unwrap();
        let start = || {
            Command::new(&me)
                .args(["--ignored", "--exact", "seat::tests::as_a_desktop", "--nocapture"])
                .env("LIBSEAT_BACKEND", "seatd")
                .env("SEATD_SOCK", &at)
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .unwrap()
        };
        let desktop = start();
        let process = peer::open(desktop.id() as i32).unwrap();
        ask(&line, "expect self", Some(process.as_raw_fd())).unwrap();
        // A process of the same user, but not the one that was announced.
        let stranger = start();
        // By now the desktop has done all the rest. This is the crossing.
        thread::sleep(Duration::from_millis(1000));
        assert_eq!(ask(&line, "hold\n", None).unwrap(), "ok 0");
        let said = |c: std::process::Child| String::from_utf8(c.wait_with_output().unwrap().stdout).unwrap();
        let stranger = said(stranger);
        assert!(stranger.contains("not let in") && !stranger.contains("in seat0"), "{stranger}");
        let desktop = said(desktop);
        for word in [
            "in seat0",
            "awake true",
            "device 1, open true",
            "refused Some(13)",
            "switch true",
            "asleep true",
            "over Some(1)",
            "never again true",
        ] {
            assert!(desktop.lines().any(|l| l.ends_with(word)), "{word}: {desktop}");
        }
        // Watari goes, and no process is left that may connect.
        drop(line);
        assert_eq!(serves.join().unwrap(), Ok(()));
        fs::remove_file(at).unwrap();
    }
    #[test]
    fn what_watari_may_say() {
        let mut h = Holder::new(Null(false), "seat0");
        let me = || peer::open(std::process::id() as i32).ok();
        assert_eq!(told(&mut h, "expect self", me()), "ok");
        assert_eq!(told(&mut h, "hold\n", None), "ok 0", "nothing to show");
        assert_eq!(told(&mut h, "front", None), "ok 0");
        h.in_front(true);
        assert_eq!(told(&mut h, "front", None), "ok 1");
        for how in [(false, true), (true, false), (true, true)] {
            assert_eq!((expected(expect(how)), told(&mut h, expect(how), me())), (Some(how), "ok".into()));
        }
        assert_eq!(told(&mut h, "wake", None), "ok");
        for (no, file) in
            [("expect self", None), ("wake", me()), ("expect me", me()), ("", None), ("hold\nx", None), ("hold", me())]
        {
            assert!(told(&mut h, no, file).starts_with("error: "), "{no}");
        }
    }
    #[test]
    fn nobody_starts_it_by_hand() {
        assert!(run(&[]).is_err() && run(&["x"]).is_err());
    }
    /// The libseat that the desktops use hears both words at once, in the right order.
    #[test]
    fn libseat_itself_dozes() {
        // Safe: only looks whether it is there.
        if unsafe { libc::dlopen(c"libseat.so.1".as_ptr(), libc::RTLD_NOW) }.is_null() {
            return eprintln!("no libseat here: nothing was tried");
        }
        let at = std::env::temp_dir().join(format!("watari-doze-{}", std::process::id()));
        let _ = fs::remove_file(&at);
        let door = UnixListener::bind(&at).unwrap();
        door.set_nonblocking(true).unwrap();
        let (line, its) = pair().unwrap();
        let serves = thread::spawn(move || {
            serve(Holder::new(Null(true), "seat0"), &door, its.as_raw_fd()).map_err(|e| e.to_string())
        });
        let mut desktop = Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "seat::tests::as_one_that_dozes", "--nocapture"])
            .env("LIBSEAT_BACKEND", "seatd")
            .env("SEATD_SOCK", &at)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        ask(&line, "expect dozing", Some(peer::open(desktop.id() as i32).unwrap().as_raw_fd())).unwrap();
        let (mut said, out) = (vec![], desktop.stdout.take().unwrap());
        for l in io::BufRead::lines(io::BufReader::new(out)).map(Result::unwrap) {
            if l.ends_with("asleep") {
                ask(&line, "wake", None).unwrap();
            }
            said.push(l);
        }
        desktop.wait().unwrap();
        for word in ["heard [true, false]", "open true", "awake, before it woke by itself true"] {
            assert!(said.iter().any(|l| l.ends_with(word)), "{word}: {said:?}");
        }
        drop(line);
        assert_eq!(serves.join().unwrap(), Ok(()));
        fs::remove_file(at).unwrap();
    }
    #[test]
    fn the_next_watari_goes_on_with_a_seat_that_runs() {
        let (ours, its) = pair().unwrap();
        let mut runs = Command::new("sleep").arg("20").spawn().unwrap();
        // The guard's: with it the line does not close when Watari's end does.
        let kept = ours.try_clone().unwrap();
        let seat = Keeper::again(ours, runs.id() as i32, std::process::id() as i32, false);
        let holder = thread::spawn(move || {
            let mut heard = vec![];
            while let Ok(Some((word, _))) = peer::hear(its.as_raw_fd()) {
                peer::send(its.as_raw_fd(), b"ok 1", None).unwrap();
                heard.push(word);
            }
            runs.kill().unwrap();
            runs.wait().unwrap();
            heard
        });
        assert!(seat.there() && seat.front());
        seat.end();
        assert_eq!(holder.join().unwrap(), ["front"], "it was told nothing it knew, and heard of the end");
        drop(kept);
    }
}
