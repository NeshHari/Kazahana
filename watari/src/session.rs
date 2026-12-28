//! The session: one desktop at a time, and the crossing from one to the next.
//! In this file is what happens between the login and the logout, event by event. The crossing itself is in
//! session/crossing.rs, and how a desktop is started and ended in session/desktop.rs.

mod closing;
mod crossing;
mod desktop;
mod door;
mod guard;
mod lock;
mod steps;

use crate::choice::*;
use crate::commands::misused;
use crate::util::*;
use crate::wm::*;
use crate::{hold, keep, resume, seat, still, timeline};
use closing::*;
use crossing::*;
use desktop::*;
pub use door::ask;
use door::*;
pub use guard::seat as keep_seat;
use lock::*;
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::os::fd::IntoRawFd;
use std::os::unix::net::UnixStream;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering::SeqCst};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use std::{fs, io, process, thread};

enum Event {
    /// A desktop has ended: its pid, exit code and signal.
    Ended(i32, Option<i32>, Option<i32>),
    /// The old desktop did not end by itself, out of sight, and was killed.
    Hung(Wm),
    /// `watari parts` runs on the desktop: its pid, that of the compositor, and the environment.
    Parts(Wm, i32, i32, Env),
    PartsGone(i32),
    Asked(String, UnixStream),
    /// The session was told to end (TOLD).
    Told,
    // The number in these says which start (or turn) they belong to: another may have begun meanwhile.
    /// What happened to the picture on the way: a word for the timeline.
    Seen(u32, String),
    /// The desktop has a screen and says what is on it, or why not.
    Stands(u32, Result<(), String>),
    /// It had to be locked and could not be.
    Open(u32, String),
    /// The windows are back: how many, of how many.
    Landed(u32, usize, usize),
}

static DESKTOP: AtomicI32 = AtomicI32::new(0);
static TOLD: AtomicBool = AtomicBool::new(false);
/// Written to by the signal, which may do little else.
static BELL: AtomicI32 = AtomicI32::new(-1);
extern "C" fn stop(_: i32) {
    TOLD.store(true, SeqCst);
    kill(DESKTOP.load(SeqCst), libc::SIGTERM);
    unsafe { libc::write(BELL.load(SeqCst), b"t".as_ptr().cast(), 1) };
}
/// Whoever waits for something to happen hears of the signal too, and need not look every second.
fn ring(tell: Sender<Event>) -> io::Result<()> {
    let (mut hears, rings) = io::pipe()?;
    BELL.store(rings.into_raw_fd(), SeqCst);
    thread::spawn(move || {
        while matches!(hears.read(&mut [0u8; 1]), Ok(1)) {
            let _ = tell.send(Event::Told);
        }
    });
    Ok(())
}
/// So long after a desktop is ready, nothing of the crossing is needed any more.
const SETTLED: u64 = 5000;

/// For a desktop that has lost the card: kill it as if it had crashed, so that it is started again.
pub fn fall() {
    kill_all(DESKTOP.load(SeqCst));
}
/// Not eprintln!, which panics if stderr is closed, as it may be after a logout: there is
/// still cleaning up to do then.
pub fn log(text: &str) {
    let _ = writeln!(io::stderr(), "watari: {text}");
}
fn remembered() -> std::path::PathBuf {
    state().join("watari/desktop")
}
fn last() -> Option<Wm> {
    Wm::parse(fs::read_to_string(remembered()).ok()?.trim())
}

/// Shows a notice, as soon as the island there can.
pub fn say(env: &Env, title: &str, text: &str) {
    let (env, title, text) = (env.clone(), title.to_string(), text.to_string());
    thread::spawn(move || {
        for _ in 0..30 {
            if answer(
                Command::new("notify-send").args(["-a", "Watari", "--", &title, &text]).envs(&env),
                b"",
                Duration::from_secs(3),
            )
            .is_ok()
            {
                return;
            }
            thread::sleep(Duration::from_millis(400));
        }
    });
}

/// Tells systemd that there is a graphical session: portals start only in one. It lasts as long
/// as Watari does, and starts anew with each desktop, so that its services do not keep talking to
/// the old one. Without systemd nothing happens. One call at a time, and only for the current
/// desktop: systemd may be slow, and the old desktop must not have the last word.
fn declare(env: &Env, mine: u32, now: &AtomicU32) {
    static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _turn = TURN.lock();
    let ask = |program: &str, args: &[&str]| {
        if now.load(SeqCst) != mine {
            return Err(io::Error::other("another desktop has come"));
        }
        answer(Command::new(program).arg("--user").args(args).envs(env), b"", Duration::from_secs(10))
    };
    let systemctl = |args: &[&str]| ask("systemctl", args);
    if systemctl(&["show-environment"]).is_err() {
        return;
    }
    // Before the old one ends: a program that opens now has the portals started again right behind it.
    let names: Vec<&str> = env.keys().map(String::as_str).collect();
    let _ = systemctl(&[&["import-environment"], &names[..]].concat());
    let ended = end_last(&systemctl);
    let me = format!("--pid={}", guard::pid());
    let began = ask(
        "systemd-run",
        &[
            "--collect",
            "--unit=watari-session",
            "--description=A desktop of Watari",
            "--property=BindsTo=graphical-session.target",
            "--property=Before=graphical-session.target",
            "tail",
            &me,
            "-f",
            "/dev/null",
        ],
    );
    if let Err(why) = began
        && now.load(SeqCst) == mine
    {
        let last = ended.err().map_or(String::new(), |e| format!(". The last one did not end: {e}"));
        let why = why.to_string();
        let why = why.trim_end_matches('.');
        log(&format!("systemd began no graphical session, so portals may be missing on this desktop: {why}{last}"));
    }
}
/// Ends the last desktop's graphical session, and is back once it has ended. That of the service alone is not
/// enough: systemd ends the target after it, by itself, once every portal has stopped, and turns down a new
/// session until then. While a portal is just starting it does not even begin with it. So the target is
/// stopped by name, unless another desktop of this user holds it, such as the one Watari has a window on.
fn end_last(systemctl: &dyn Fn(&[&str]) -> io::Result<Vec<u8>>) -> io::Result<()> {
    const TARGET: &str = "graphical-session.target";
    // It fails if there is none: this is the first desktop, or the last one's was turned down.
    let _ = systemctl(&["stop", "watari-session.service"]);
    let holders = systemctl(&["show", "--value", "-p", "BoundBy", "-p", "RequiredBy", "-p", "WantedBy", TARGET])?;
    let holders = String::from_utf8_lossy(&holders);
    let holders: Vec<&str> = holders.split_whitespace().collect();
    if !holders.is_empty() && systemctl(&[&["is-active", "--quiet"], &holders[..]].concat()).is_ok() {
        return Ok(());
    }
    systemctl(&["stop", TARGET]).map(drop)
}

struct Session {
    wm: Wm,
    pid: i32,
    /// The compositor itself. With Minato `pid` is its guard, which may start another.
    shows: i32,
    began: Instant,
    /// When it is killed if it is not up yet, and whether that has happened.
    until: Instant,
    killed: bool,
    /// The last one was locked when it ended, so this one has to be locked.
    locked: bool,
    env: Option<Env>,
    parts: i32,
    /// What was open on the last desktop, until it is back on this one.
    open: Vec<resume::Open>,
    /// The desktop we came from, until this one is ready.
    from: Option<Wm>,
    /// Why this is not the desktop you expect: a notice's title and text, shown as soon as possible.
    sorry: Option<(String, String)>,
    /// Why this one was given up, if its own last words do not say so.
    failed: Option<String>,
    held: Option<hold::Held>,
    /// `watari seat`, which has the card and the keyboards for all desktops. None in a window.
    seat: Option<seat::Keeper>,
    gone: Arc<AtomicBool>,
    /// The old desktop, which may still be ending.
    old: Option<Arc<Old>>,
    /// The text console, hidden during a crossing.
    console: Option<hold::Console>,
    /// When to let go of the console, and to give the new desktop the theme's background again.
    settles: Option<Instant>,
    /// The last picture of the old desktop, until this one is ready.
    picture: Option<Arc<still::Picture>>,
    /// The screens it is of.
    screens: Vec<still::Screen>,
    /// The windows are back.
    landed: bool,
    /// The picture is still over this desktop.
    under: bool,
    /// Tells the thread that holds the picture to stop: its desktop never came.
    given_up: Arc<AtomicBool>,
    /// Tells the thread that opens windows to stop.
    enough: Arc<AtomicBool>,
    /// How many desktops were started.
    starts: Arc<AtomicU32>,
    /// How often windows were opened again.
    turns: u32,
    /// Events that came while something else was waited for.
    later: VecDeque<Event>,
    tell: Sender<Event>,
    /// Since when the session has been told to end.
    farewell: Option<Instant>,
}
/// `watari run`: ends when the session does.
pub fn start_here(args: &[&str]) -> Result<(), String> {
    let first = match args {
        [] => None,
        [name] => Some(Wm::named(name)?),
        _ => return Err(misused()),
    };
    let Some(left) = guard::line() else { process::exit(words(guard::keep(args))?) };
    crate::leftovers::small();
    process::exit(words(run(first, left))?)
}
/// `watari to`
pub fn go(args: &[&str]) -> Result<(), String> {
    match args {
        [name] => ask(&format!("to {}", crate::without::may(Wm::named(name)?)?.name())).map(drop),
        [name, "now"] => ask(&format!("to {} now", crate::without::may(Wm::named(name)?)?.name())).map(drop),
        _ => Err(misused()),
    }
}
/// `watari list`
pub fn list(_: &[&str]) -> Result<(), String> {
    crate::choice::list(crate::bridge::here().map(|h| h.0), &Wm::installed)
        .iter()
        .filter(|l| !l.split(' ').nth(1).is_some_and(crate::without::out))
        .for_each(|l| println!("{l}"));
    Ok(())
}
/// `watari quit`
pub fn quit(_: &[&str]) -> Result<(), String> {
    let (wm, env) = crate::bridge::here().ok_or(crate::bridge::NONE)?;
    words(wm.quit(&env))
}
/// `watari status`
pub fn status(_: &[&str]) -> Result<(), String> {
    ask("status").map(|said| println!("{said}"))
}

fn run(asked: Option<Wm>, left: guard::Left) -> io::Result<i32> {
    // The session before this one crashed, and its desktop goes on (guard.rs).
    let there = left.desk["wm"].as_str().and_then(Wm::parse);
    let wm = match there {
        Some(wm) => wm,
        None => first(asked, last(), &Wm::there).map_err(io::Error::other)?,
    };
    // Asked first of all: it also saves which pointer the user had before anything changes it.
    let size = crate::pointer::size();
    for (name, value) in [
        ("XCURSOR_SIZE", size.as_str()),
        ("QT_QPA_PLATFORM", "wayland;xcb"),
        ("QT_QPA_PLATFORMTHEME", "qt6ct"),
        ("MOZ_ENABLE_WAYLAND", "1"),
        ("ELECTRON_OZONE_PLATFORM_HINT", "auto"),
    ] {
        if var(name).is_none() {
            // Safe: nothing else runs in this process yet.
            unsafe { std::env::set_var(name, value) };
        }
    }
    let path = format!("{}:{}", home().join(".local/bin").display(), var("PATH").unwrap_or_default());
    unsafe { std::env::set_var("PATH", path) };
    crate::wallpaper::renew_shell();
    crate::compiled::begin();
    let (tell, told) = mpsc::channel();
    listen(tell.clone())?;
    crate::first::begin(&crate::yutori::file(), there.and(left.desk["shows"].as_i64()).map(|pid| pid as i32));
    crate::yutori::begin();
    crate::update::watch();
    ring(tell.clone())?;
    for s in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
        unsafe { libc::signal(s, stop as extern "C" fn(i32) as libc::sighandler_t) };
    }
    if let Some(line) = timeline::watch() {
        log(&format!("the last crossing never finished: {line}"));
    }
    if there.is_some() {
        let mut s = Session::new(wm, tell);
        s.take_over(left);
        log(&format!("back with {}, as it was", wm.name()));
        return finish(s, &told);
    }
    timeline::begin(&format!("start of {}", wm.name()));
    let mut s = Session::new(wm, tell);
    s.locked = left.locked;
    let _ = fs::remove_file(runtime().join("island/left-locked"));
    s.open = keep::crossing::left_behind();
    // When the first desktop goes, the console shows for a moment what it painted last. So it is
    // painted now, while it can be, without the text the login left there.
    if hold::on_a_card() {
        let seat = seat::Keeper::new();
        if !seat.there() {
            s.console = hold::of_theme().and_then(hold::Console::hide);
        }
        s.seat = Some(seat);
    }
    s.begin(None, false);
    log(&format!("{} started", wm.name()));
    finish(s, &told)
}
/// Up to the logout, and what is left to do then.
fn finish(mut s: Session, told: &Receiver<Event>) -> io::Result<i32> {
    let ended = turns(&mut s, told);
    if let Some(old) = s.old.take().filter(|o| o.runs()) {
        old.kill();
    }
    // After this the console is the system's again and can be cleaned up.
    if let Some(seat) = s.seat.take() {
        seat.end();
    }
    drop(s);
    if hold::on_a_card() {
        hold::console_as_ever();
    }
    timeline::flush();
    keep::crossing::end_all();
    let _ = fs::remove_file(own().join("watari.sock"));
    crate::yutori::end();
    ended
}
fn turns(s: &mut Session, told: &Receiver<Event>) -> io::Result<i32> {
    // How often it crashed in a row, each time within a minute of its start.
    let mut crashes = 0;
    loop {
        if s.late() {
            log("ended, without its desktop");
            return Ok(0);
        }
        let event = match s.later.pop_front() {
            Some(event) => event,
            None => match told.recv_timeout(if s.waits() { Duration::from_secs(1) } else { Duration::from_secs(3600) })
            {
                Ok(event) => event,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(e) => return Err(io::Error::other(e)),
            },
        };
        match event {
            Event::Parts(wm, pid, shows, env) if wm == s.wm && !s.killed => {
                s.parts = pid;
                let name = s.wm.name();
                let again = s.env.is_some() && shows != s.shows;
                let new = s.env.is_none() || again;
                s.shows = shows;
                crate::yutori::on(wm.says(&env), env.get("WAYLAND_DISPLAY").map_or("", String::as_str));
                s.env = Some(env);
                if again {
                    log(&format!("{name} crashed, and its guard started it again"));
                    s.began = Instant::now();
                } else if new {
                    log(&format!("{name} is up after {} ms", s.began.elapsed().as_millis()));
                }
                if new {
                    timeline::mark(&format!("{name} up"));
                    timeline::stage(&timeline::STAND);
                    s.ask_if_it_stands();
                }
            }
            Event::Parts(..) => {}
            Event::Stands(nth, said) if nth == s.starts.load(SeqCst) && s.env.is_some() => {
                let name = s.wm.name();
                if let Err(why) = said {
                    log(&format!("{name}: {why}"));
                    if s.from.is_some() {
                        s.failed = Some(why);
                        s.drop_it();
                        continue;
                    }
                }
                s.locked = false;
                // A crossing has arrived: earlier crashes do not count any more.
                if s.from.take().is_some() {
                    crashes = 0;
                }
                s.picture = None;
                s.settles = Some(Instant::now() + patience(SETTLED));
                // Its first frame comes a moment after this.
                if let Some(held) = s.held.take() {
                    thread::spawn(move || {
                        thread::sleep(Duration::from_millis(1500));
                        drop(held);
                    });
                }
                let env = s.env.clone().unwrap_or_default();
                if let Some((title, why)) = s.sorry.take() {
                    say(&env, &title, &why);
                }
                let _ = write(&remembered(), &format!("{name}\n"));
                s.known(true);
                let starts = s.starts.clone();
                thread::spawn(move || declare(&env, nth, &starts));
                timeline::stage(if s.under { &timeline::ISLAND } else { &timeline::WINDOWS });
                s.restore();
            }
            Event::Stands(..) => {}
            // Crashing a locked desktop must not let anybody in. After this comes the login screen.
            Event::Open(nth, why) if nth == s.starts.load(SeqCst) => {
                log(&format!("the last desktop was locked and {} could not be ({why}); the session ends", s.wm.name()));
                s.drop_it();
                return Ok(1);
            }
            Event::Open(..) => {}
            Event::Seen(nth, word) if nth == s.starts.load(SeqCst) => {
                timeline::mark(&word);
                if word == still::DRAWN {
                    timeline::stage(&timeline::LIFT);
                }
                if [still::ALONE, still::LIFTED, still::HUNG].contains(&word.as_str()) {
                    s.under = false;
                    if s.landed && s.from.is_none() {
                        timeline::finish();
                    } else if s.from.is_none() {
                        timeline::stage(&timeline::WINDOWS);
                    }
                }
                if word == still::HUNG {
                    log("the island hung with the last picture over the desktop, and was ended");
                    if let Some(env) = &s.env {
                        say(
                            env,
                            "The island did not answer",
                            "It kept the picture of the last desktop on the screen, so it was started again.",
                        );
                    }
                }
            }
            Event::Seen(..) => {}
            // The desktop crashed meanwhile: they are opened once it is back.
            Event::Landed(turn, back, all) if turn == s.turns && back < all && !resume::runs(s.pid) => {
                log(&format!("{} crashed when {back} of {all} windows were back", s.wm.name()));
            }
            Event::Landed(turn, back, all) if turn == s.turns && !s.landed => {
                log(&format!("{} is ready, {back} of {all} windows came along", s.wm.name()));
                timeline::mark(&format!("{back} of {all} windows"));
                s.landed = true;
                s.open.clear();
                // The timeline ends with whichever comes last, this or the island.
                if !s.under {
                    timeline::finish();
                }
                thread::spawn(crate::leftovers::sweep);
                if back < all
                    && let Some(env) = &s.env
                {
                    say(
                        env,
                        "Not every window came along",
                        &format!("{} of {all} did not open again on {}.", all - back, s.wm.name()),
                    );
                }
            }
            Event::Landed(..) | Event::Told => {}
            Event::PartsGone(pid) => {
                // If the desktop still runs without its `watari parts`, start that again.
                if pid == s.parts
                    && let Some(env) = &s.env
                {
                    thread::sleep(Duration::from_millis(60));
                    if UnixStream::connect(runtime().join(env.get("WAYLAND_DISPLAY").map(String::as_str).unwrap_or("")))
                        .is_ok()
                    {
                        let _ = Command::new(this_program())
                            .arg("parts")
                            .env("WATARI_DESK", s.wm.name())
                            .envs(env)
                            .stdin(Stdio::null())
                            .spawn()
                            .map(|mut c| thread::spawn(move || c.wait()));
                    }
                }
            }
            Event::Asked(line, mut guest) => {
                let words: Vec<&str> = line.split_whitespace().collect();
                let said = match words[..] {
                    ["status"] => s.status(s.env.is_some() && s.from.is_none()),
                    // For a shell that was opened on the desktop before (bridge.rs). Not on the way to another one.
                    ["where"] => match s.env.as_ref().filter(|_| s.from.is_none()) {
                        Some(env) => serde_json::json!([s.wm.name(), env]).to_string(),
                        None => "error: the desktop is still starting".into(),
                    },
                    ["to", name, ref rest @ ..] => match Wm::parse(name) {
                        Some(to) => match cross(s, to, rest.contains(&"now"), told, &mut guest) {
                            Ok(()) => continue,
                            Err(e) => format!("error: {e}"),
                        },
                        None => format!("error: there is no desktop called \"{name}\""),
                    },
                    _ => "error: not understood".into(),
                };
                let _ = writeln!(guest, "{said}");
            }
            Event::Ended(pid, code, signal) if pid == s.pid => {
                let by_itself =
                    code == Some(0) && s.env.is_some() || matches!(signal, Some(libc::SIGTERM | libc::SIGINT));
                if TOLD.load(SeqCst) || by_itself && s.from.is_none() {
                    log("ended");
                    return Ok(0);
                }
                if left_locked() {
                    s.seal();
                }
                log(&format!(
                    "{} ended with {code:?} {signal:?}{}",
                    s.wm.name(),
                    if s.locked { ", locked" } else { "" }
                ));
                // If only the guard was killed, the compositor still has the screen.
                if s.shows != pid && resume::runs(s.shows) {
                    kill_all(s.shows);
                }
                crashes = if s.began.elapsed() < Duration::from_secs(60) { crashes + 1 } else { 1 };
                // It never got ready: go back to the one before.
                if let Some(from) = s.from.take() {
                    log(&format!("back to {}", from.name()));
                    timeline::mark(&format!("{} did not start", s.wm.name()));
                    let word = s.failed.take().unwrap_or_else(|| last_words(s.wm));
                    let why = format!("{} did not start{}{word}", s.wm.name(), if word.is_empty() { "" } else { ": " });
                    log(&why);
                    s.sorry = Some((format!("Back on {}", from.name()), why));
                    s.wm = from;
                    let seated = s.seated().map(|seat| seat.hold(s.held.as_ref()));
                    if let Some(said) = seated {
                        said.unwrap_or_else(|e| log(&format!("the picture could not stay on the screen: {e}")));
                    } else if let Some(mut held) = s.held.take() {
                        let shown = beside(move || {
                            let _ = held.show(Duration::from_millis(200));
                            held
                        });
                        s.held = shown.recv_timeout(Duration::from_secs(1)).ok();
                    }
                } else if crashes == 4 {
                    match instead(s.wm, &|wm| wm.installed() && !crate::without::out(wm.name())) {
                        Some((other, why)) => {
                            log(&why);
                            s.sorry = Some((format!("Now on {}", other.name()), why));
                            s.wm = other;
                        }
                        None => {
                            return Err(io::Error::other(format!(
                                "{} crashed four times in a row, and no other desktop is installed",
                                s.wm.name()
                            )));
                        }
                    }
                } else if crashes > 6 {
                    log(&format!("{} keeps crashing; the session ends", s.wm.name()));
                    return Ok(1);
                }
                thread::sleep(Duration::from_millis(if crashes > 1 { 700 } else { 50 }));
                s.begin(None, crashes >= 2);
            }
            Event::Ended(..) => {}
            Event::Hung(wm) => {
                let (title, why) = hung(wm, OUT_OF_SIGHT[1]);
                match s.env.as_ref().filter(|_| s.from.is_none()) {
                    Some(env) => say(env, &title, &why),
                    // If something went wrong with this one, that is the more important notice.
                    None => {
                        s.sorry.get_or_insert((title, why));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_who_waits_hears_of_the_signal() {
        let (tell, told) = mpsc::channel();
        ring(tell).unwrap();
        unsafe { libc::write(BELL.load(SeqCst), b"t".as_ptr().cast(), 1) };
        assert!(matches!(told.recv_timeout(Duration::from_secs(5)), Ok(Event::Told)));
    }
}
