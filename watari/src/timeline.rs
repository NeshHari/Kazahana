//! Where the time goes in a crossing from one desktop to another, or in a change
//! of theme: one line for each, with what happened after how many ms. The last
//! forty are kept in ~/.local/state/watari/timeline; `watari timeline` shows them.
//!
//!     timeline::begin("xmonad to niri");
//!     timeline::mark("picture taken");
//!     timeline::end("windows back");
//!
//! A crossing that never ends would leave no line, and that is the one somebody wants
//! to read. So the session also writes what it is waiting for (`stage`) into
//! ~/.local/state/watari/way, and syncs it to the disk at once, so that it survives a
//! machine that is switched off. The next session makes a line of it. It holds the
//! names of desktops and stages, how long each took, and which program closed last; no
//! window titles, no folders and nothing else of what was open.

use crate::util::{own, patience, state, write};
use std::fs;
use std::io::Write;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

/// How many are kept.
const KEPT: usize = 40;

/// A stage of a crossing: what is waited for, for how many ms at most, and what is
/// done then. session.rs and still.rs use these same limits, so `watari timeline
/// stages` always shows the true ones.
pub struct Stage {
    pub name: &'static str,
    pub longest: u64,
    pub then: &'static str,
}
impl Stage {
    pub fn patience(&self) -> Duration {
        patience(self.longest)
    }
}
pub const ASK: Stage = Stage {
    name: "the old desktop says what is open",
    longest: 4000,
    then: "everything stays, and Watari says that the desktop does not answer; with \"now\" the crossing goes on without its answer",
};
pub const PICTURE: Stage =
    Stage { name: "its picture is taken", longest: 1500, then: "the crossing goes on without a picture" };
pub const COVER: Stage = Stage {
    name: "the picture is laid over it",
    longest: 400,
    then: "the crossing goes on, and you see the windows close",
};
pub const CLOSE: Stage = Stage {
    name: "the windows close",
    longest: 10_000,
    then: "you stay, Watari names the windows that are still open, and those that closed open again",
};
pub const LEAVE: Stage = Stage {
    name: "the old desktop ends",
    longest: 6000,
    then: "it has been killed, and the crossing goes on. If \"watari seat\" holds the graphics card, the next desktop waits at most 1.5 s for this",
};
pub const CARD: Stage = Stage {
    name: "the picture goes to the graphics card",
    longest: 4000,
    then: "the crossing goes on without it, and the screen is dark until the next desktop",
};
pub const START: Stage = Stage {
    name: "the next desktop starts",
    longest: 10_000,
    then: "it is killed, and the old desktop comes back with its windows",
};
pub const STAND: Stage = Stage {
    name: "the next desktop has a screen and says what is on it",
    longest: 10_000,
    then: "it is killed, and the old desktop comes back with its windows",
};
pub const ISLAND: Stage =
    Stage { name: "the island draws the picture itself", longest: 6000, then: "the picture is taken away without it" };
pub const LIFT: Stage = Stage {
    name: "the island lets go of the picture",
    longest: 8000,
    then: "the island is restarted without the picture, and Watari says so",
};
pub const FADE: Stage = Stage {
    name: "nothing of the picture is left",
    longest: 10_000,
    then: "the island is restarted without the picture, and Watari says so",
};
pub const WINDOWS: Stage = Stage {
    name: "the next window opens again",
    longest: 20_000,
    then: "Watari says how many windows did not open. The desktop can be used all the while",
};
/// Listed by `watari timeline stages`.
pub const STAGES: [&Stage; 12] =
    [&ASK, &PICTURE, &COVER, &CLOSE, &LEAVE, &CARD, &START, &STAND, &ISLAND, &LIFT, &FADE, &WINDOWS];

struct Line {
    what: String,
    began: Instant,
    marks: Vec<(String, u128)>,
}
static NOW: Mutex<Option<Line>> = Mutex::new(None);

/// What a thread writes to the disk, in this order, so that the crossing never waits for a disk.
enum Note {
    Begin(String),
    Word(String),
    /// The crossing is done, and this is its line.
    Done(String),
    /// Answer when everything before this is on the disk.
    Written(Sender<()>),
}
static PEN: OnceLock<Sender<Note>> = OnceLock::new();

fn file() -> PathBuf {
    state().join("watari/timeline")
}
fn way() -> PathBuf {
    state().join("watari/way")
}
fn with<T>(f: impl FnOnce(&mut Option<Line>) -> T) -> T {
    f(&mut NOW.lock().unwrap_or_else(|e| e.into_inner()))
}
fn note(n: Note) -> bool {
    PEN.get().is_some_and(|p| p.send(n).is_ok())
}

/// From now on every crossing is also written down while it lasts. Returns the line of the
/// last one, if it never finished.
pub fn watch() -> Option<String> {
    let broken = fs::read_to_string(way()).ok().and_then(|t| broken_off(&t));
    if let Some(line) = &broken {
        add(line);
    }
    let _ = fs::remove_file(way());
    let (tell, told) = mpsc::channel();
    let _ = PEN.set(tell);
    thread::spawn(move || {
        let mut open: Option<fs::File> = None;
        while let Ok(first) = told.recv() {
            let mut wrote = false;
            // Everything that has come meanwhile is synced at once.
            let mut answers = vec![];
            for n in std::iter::once(first).chain(told.try_iter()) {
                match n {
                    Note::Begin(text) => {
                        let _ = fs::create_dir_all(state().join("watari"));
                        open = fs::File::create(way()).ok();
                        wrote |= open.as_mut().is_some_and(|f| writeln!(f, "{text}").is_ok());
                    }
                    Note::Word(text) => wrote |= open.as_mut().is_some_and(|f| writeln!(f, "{text}").is_ok()),
                    Note::Done(line) => {
                        add(&line);
                        (open, wrote) = (None, false);
                        let _ = fs::remove_file(way());
                    }
                    Note::Written(who) => answers.push(who),
                }
            }
            if let Some(f) = open.as_ref().filter(|_| wrote) {
                let _ = f.sync_data();
            }
            for who in answers {
                let _ = who.send(());
            }
        }
    });
    broken
}
/// Before the process ends: waits, at most a second, until everything is on the disk.
pub fn flush() {
    let (tell, told) = mpsc::channel();
    if note(Note::Written(tell)) {
        let _ = told.recv_timeout(Duration::from_secs(1));
    }
}

pub fn begin(what: &str) {
    begin_at(what, Instant::now());
}
/// Begins one that started a moment ago.
pub fn begin_at(what: &str, began: Instant) {
    finish();
    note(Note::Begin(format!("{what}, begun {}", clock())));
    with(|n| *n = Some(Line { what: what.into(), began, marks: vec![] }));
}
/// What is waited for from now on.
pub fn stage(s: &Stage) {
    if with(|n| n.is_some()) {
        note(Note::Word(format!("> {}: at most {} s", s.name, s.patience().as_secs_f32())));
    }
}
/// Something happened. Ignored if nothing has begun.
pub fn mark(what: &str) {
    let at = with(|n| {
        n.as_mut().map(|l| {
            let ms = l.began.elapsed().as_millis();
            l.marks.push((what.into(), ms));
            ms
        })
    });
    if let Some(ms) = at {
        note(Note::Word(format!("{ms} {what}")));
    }
}
/// The same for something that happened a while ago and is only told now: it stands in its place in the line.
pub fn mark_before(what: &str, ago: Duration) {
    let at = with(|n| {
        n.as_mut().and_then(|l| {
            let ms = l.began.elapsed().checked_sub(ago)?.as_millis();
            put(&mut l.marks, what, ms);
            Some(ms)
        })
    });
    if let Some(ms) = at {
        note(Note::Word(format!("{ms} {what}")));
    }
}
fn put(marks: &mut Vec<(String, u128)>, what: &str, ms: u128) {
    let place = marks.iter().rposition(|m| m.1 <= ms).map_or(0, |i| i + 1);
    marks.insert(place, (what.into(), ms));
}
/// Sets the last mark, and writes the line.
pub fn end(what: &str) {
    mark(what);
    finish();
}
/// Writes the line, if one has begun.
pub fn finish() {
    if let Some(l) = with(Option::take) {
        let line = said(&l.what, &l.marks);
        if !note(Note::Done(line.clone())) {
            add(&line);
        }
    }
}

fn add(line: &str) {
    let old = fs::read_to_string(file()).unwrap_or_default();
    let _ = write(&file(), &kept(&old, line));
}
fn said(what: &str, marks: &[(String, u128)]) -> String {
    let marks: Vec<String> = marks.iter().map(|(m, ms)| format!("{m} {ms}")).collect();
    format!("{what}: {} ms", marks.join(", "))
}
fn kept(old: &str, new: &str) -> String {
    let mut all: Vec<&str> = old.lines().chain([new]).collect();
    all.drain(..all.len().saturating_sub(KEPT));
    all.join("\n") + "\n"
}
/// What was written during a crossing, as one line: how far it came, and what it waited for.
fn broken_off(text: &str) -> Option<String> {
    let mut lines = text.lines();
    let (what, begun) = lines.next()?.split_once(", begun ")?;
    let (mut marks, mut waits) = (vec![], None);
    for l in lines {
        match l.strip_prefix("> ") {
            Some(s) => waits = Some(s),
            None => marks.extend(l.split_once(' ').and_then(|(ms, m)| Some((m.to_string(), ms.parse().ok()?)))),
        }
    }
    Some(format!(
        "{}, and no further. It waited for this: {} (begun {begun})",
        said(what, &marks),
        waits.unwrap_or("nothing yet")
    ))
}
/// The local time, so that the crossing can be found in the system's log.
fn clock() -> String {
    let mut buffer = [0u8; 32];
    // Safe: `t` and `buffer` are ours, and strftime returns how much of the buffer it filled.
    let n = unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut t: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut t);
        libc::strftime(buffer.as_mut_ptr().cast(), buffer.len(), c"%Y-%m-%d %H:%M:%S".as_ptr(), &t)
    };
    String::from_utf8_lossy(&buffer[..n]).into_owned()
}

/// `watari timeline`
pub fn show(args: &[&str]) -> Result<(), String> {
    match args {
        [] => {}
        ["stages"] => {
            STAGES
                .iter()
                .for_each(|s| println!("{}: at most {} s; then {}", s.name, s.longest as f32 / 1000.0, s.then));
            return Ok(());
        }
        _ => return Err(crate::commands::misused()),
    }
    let (past, now) = (fs::read_to_string(file()).ok(), fs::read_to_string(way()).ok().and_then(|t| broken_off(&t)));
    if past.is_none() && now.is_none() {
        println!("Nothing here yet. Go to another desktop or change the theme first");
    }
    print!("{}", past.unwrap_or_default());
    if let Some(line) = now {
        let here = UnixStream::connect(own().join("watari.sock")).is_ok();
        println!("{}{line}", if here { "still running: " } else { "never finished: " });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_line_says_what_happened_when() {
        assert_eq!(said("a to b", &[("picture".into(), 40), ("up".into(), 300)]), "a to b: picture 40, up 300 ms");
    }
    #[test]
    fn what_is_told_late_stands_where_it_happened() {
        let mut marks = vec![("asked".to_string(), 0), ("up".into(), 300), ("drawn".into(), 900)];
        put(&mut marks, "loaded", 700);
        put(&mut marks, "begun", 300);
        assert_eq!(said("a to b", &marks), "a to b: asked 0, up 300, begun 300, loaded 700, drawn 900 ms");
    }
    #[test]
    fn only_the_last_ones_are_kept() {
        let mut text = String::new();
        for i in 0..KEPT + 5 {
            text = kept(&text, &i.to_string());
        }
        assert_eq!((text.lines().count(), text.lines().next()), (KEPT, Some("5")));
    }
    #[test]
    fn a_way_that_broke_off_says_where() {
        let text = "a to b, begun 2026-12-25 00:30:01\n0 asked\n> the windows close: at most 10 s\n31 windows closed\n> the old desktop ends: at most 6 s\n";
        assert_eq!(
            broken_off(text).unwrap(),
            "a to b: asked 0, windows closed 31 ms, and no further. It waited for this: the old desktop ends: at most 6 s (begun 2026-12-25 00:30:01)"
        );
        // Switched off in the middle of a line, or before the first one.
        assert!(broken_off("a to b, begun x\n0 asked\n> the win").unwrap().contains("for this: the win"));
        assert!(broken_off("a to b, begun x\n12").unwrap().contains("nothing yet"));
        assert_eq!(broken_off(""), None);
        assert_eq!(clock().len(), 19);
    }
}
