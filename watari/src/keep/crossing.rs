//! What watari has to do with the terminals in a crossing: tell each keeper that its window
//! will go, learn which window has which, and see to it that each gets one again.

use super::*;
use crate::resume::Open;
use crate::wm::{Env, Win};
use std::collections::HashSet;
use std::fs;
use std::time::{Duration, Instant};

/// A keeper waits so long for a new window: longer than a desktop that does not start and
/// the way back take together.
const LEASE: u64 = 120;

/// The title a window has for a moment, so that nobody has to guess which it is.
pub fn name(id: &str) -> String {
    format!("watari:{id}")
}

/// One terminal, that is one shell or program in a window, a tab or a part of one.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct One {
    pub id: String,
    /// The Ghostty it is in, and Ghostty's own number for it.
    pub terminal: i32,
    pub surface: Option<u64>,
    /// The window, as the desktop names it.
    pub window: Option<String>,
    /// Another one was in front of it there.
    pub behind: bool,
    pub shown: bool,
    pub runs: String,
    pub folder: PathBuf,
    pub began: u64,
    /// The last crossing it was told of.
    pub crossing: u64,
}
fn read(state: &str) -> Option<One> {
    let v: Value = serde_json::from_str(state).ok()?;
    let surface = v["about"]["env"]["GHOSTTY_SURFACE_ID"]
        .as_str()
        .and_then(|s| u64::from_str_radix(s.strip_prefix("0x")?, 16).ok());
    Some(One {
        id: v["id"].as_str()?.into(),
        terminal: v["about"]["terminal"].as_i64().unwrap_or(0) as i32,
        surface,
        window: None,
        behind: false,
        shown: v["window"] == true,
        runs: v["runs"].as_str().unwrap_or("").into(),
        folder: v["folder"].as_str().unwrap_or("/").into(),
        began: v["began"].as_u64().unwrap_or(0),
        crossing: v["crossing"].as_u64().unwrap_or(0),
    })
}

fn say(id: &str, word: Value) -> Option<String> {
    ask(&place().join(format!("{id}.sock")), &format!("{word}\n"), patience(1000), true).ok()
}
/// Every session there is; the door of one that fell is taken away.
fn ids() -> Vec<String> {
    let mut all: Vec<String> = fs::read_dir(place())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| Some(e.file_name().to_str()?.strip_suffix(".sock")?.to_string()))
        .collect();
    all.retain(|id| {
        let path = place().join(format!("{id}.sock"));
        match UnixStream::connect(&path) {
            Err(e) if e.kind() == io::ErrorKind::ConnectionRefused => {
                for end in ["sock", "env", "offered"] {
                    let _ = fs::remove_file(path.with_extension(end));
                }
                false
            }
            r => r.is_ok(),
        }
    });
    all.sort();
    all
}
pub fn all() -> Vec<String> {
    ids().iter().filter_map(|id| say(id, json!({"ask": "state"}))).collect()
}
fn state(id: &str) -> Option<One> {
    read(&say(id, json!({"ask": "state"}))?)
}
/// Those without a window that the next terminal may have. One of them may have fallen since.
pub fn offered() -> Vec<String> {
    fs::read_dir(place())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| Some(e.file_name().to_str()?.strip_suffix(".offered")?.to_string()))
        .collect()
}
/// It goes on running and has no window.
pub fn waits(id: &str) -> bool {
    state(id).is_some_and(|o| !o.shown)
}

/// For how long its new window has known what is to be seen in it, or None if it does not yet. One that has ended,
/// and a keeper that is older than this question, are not waited for.
pub fn knows(id: &str) -> Option<Duration> {
    let v: Value = say(id, json!({"ask": "state"})).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    (v["knows"] != false).then(|| v["knows"].as_u64().map_or(Duration::MAX, Duration::from_millis))
}

/// Until it is so, or for as long as that.
fn till(long: Duration, so: &dyn Fn() -> bool) -> bool {
    let until = Instant::now() + long;
    while !so() {
        if Instant::now() >= until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    true
}

/// All of them on one desktop, and what their Ghostty is called on the bus.
#[derive(Default)]
pub struct Kept {
    pub all: Vec<One>,
    /// Its number.
    pub crossing: u64,
    app: Option<String>,
}
/// Where one of them is to come back: in a window of its own, with others behind it.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Seat {
    pub id: String,
    pub behind: Vec<String>,
    pub crossing: u64,
}

/// Every terminal on this desktop outlives its window from now on. It takes the title of
/// each to know which window it is in, so this is for when nobody sees the windows any more.
pub fn hold(env: &Env, windows: &dyn Fn() -> Option<Vec<Win>>) -> Kept {
    let crossing = now_ms() as u64;
    let word = json!({"ask": "hold", "on": env.get("WAYLAND_DISPLAY"), "seconds": patience(LEASE * 1000).as_secs(), "name": true, "crossing": crossing});
    let mut all: Vec<One> = ids().iter().filter_map(|id| read(&say(id, word.clone())?)).filter(|o| o.shown).collect();
    all.sort_by_key(|o| o.began);
    if all.is_empty() {
        return Kept { crossing, ..Kept::default() };
    }
    let app = find(&mut all, windows, &|app, surface| activate(app, "present-surface", &["t", &surface.to_string()]));
    Kept { all, crossing, app }
}
/// Finds the window of each, and which one is in front there. Returns what the desktop calls them.
fn find(
    all: &mut [One],
    windows: &dyn Fn() -> Option<Vec<Win>>,
    present: &dyn Fn(&str, u64) -> bool,
) -> Option<String> {
    let terminals: HashSet<i32> = all.iter().map(|o| o.terminal).collect();
    let mut app = None;
    // A window that was started with a title of its own does not take another. But as long as
    // names still come, the others are only slow.
    let (began, mut last, mut count) = (Instant::now(), Instant::now(), 0);
    loop {
        let wins = windows().unwrap_or_default();
        app = app.or_else(|| wins.iter().find(|w| terminals.contains(&w.pid)).map(|w| w.app.clone()));
        known(all, &wins);
        let now = all.iter().filter(|o| o.window.is_some()).count();
        if now > count {
            (last, count) = (Instant::now(), now);
        }
        let named = |w: &Win| !terminals.contains(&w.pid) || w.title.starts_with("watari:");
        if !wins.is_empty() && wins.iter().all(named)
            || last.elapsed() > patience(250)
            || began.elapsed() > patience(1000)
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let windows_now = windows().unwrap_or_default();
    known(all, &windows_now);
    // One that is in no window's title is behind another, in a tab or beside it. Ghostty
    // brings it to the front, and then its window has the name.
    for i in 0..all.len() {
        // Its name may have come while another one was looked for.
        let (None, Some(surface), Some(app)) = (&all[i].window, all[i].surface, &app) else { continue };
        if !present(app, surface) {
            continue;
        }
        let until = Instant::now() + patience(200);
        while all[i].window.is_none() && Instant::now() < until {
            known(all, &windows().unwrap_or_default());
            std::thread::sleep(Duration::from_millis(5));
        }
        all[i].behind = true;
    }
    // What is left has a window that keeps the title it was started with, or none that is known:
    // then it comes back behind the first one of its Ghostty.
    for i in 0..all.len() {
        if all[i].window.is_none() {
            let own = |w: &&Win| w.pid == all[i].terminal;
            let free = windows_now.iter().filter(own).find(|w| !all.iter().any(|o| o.window.as_ref() == Some(&w.id)));
            let any = free.or_else(|| windows_now.iter().find(own)).map(|w| w.id.clone());
            (all[i].behind, all[i].window) = (free.is_none(), any);
        }
    }
    // One in each window is in front, also where the names came too late to say which: a window
    // without it would come back with a new shell, and nobody would have those that wait.
    for i in 0..all.len() {
        let same = |o: &&One| o.window == all[i].window;
        if all[i].window.is_some() && all.iter().filter(same).all(|o| o.behind) {
            all[i].behind = false;
        }
    }
    app
}
/// Goes by the titles. The first one seen in a window is the one in front.
fn known(all: &mut [One], wins: &[Win]) {
    for one in all.iter_mut().filter(|o| o.window.is_none()) {
        let name = name(&one.id);
        one.window = wins.iter().find(|w| w.title == name).map(|w| w.id.clone());
    }
}

/// An order to a Ghostty that runs, over the session bus: `with` is the kind and the words.
fn activate(app: &str, what: &str, with: &[&str]) -> bool {
    let path = format!("/{}", app.replace('.', "/").replace('-', "_"));
    let mut args = vec![
        "--user",
        "--timeout=2",
        "--quiet",
        "--",
        "call",
        app,
        &path,
        "org.gtk.Actions",
        "Activate",
        "sava{sv}",
        what,
    ];
    if with.is_empty() {
        args.push("0");
    } else {
        args.push("1");
        args.extend_from_slice(with);
    }
    args.push("0");
    quietly("busctl", &args)
}

impl Kept {
    /// Who sits in this window, and the folder of the one in front.
    pub fn seat(&self, window: &str) -> Option<(Seat, PathBuf)> {
        let here =
            |behind: bool| self.all.iter().filter(move |o| o.behind == behind && o.window.as_deref() == Some(window));
        let front = here(false).next()?;
        Some((
            Seat { id: front.id.clone(), behind: here(true).map(|o| o.id.clone()).collect(), crossing: front.crossing },
            front.folder.clone(),
        ))
    }
    pub fn has(&self, window: &str) -> bool {
        self.all.iter().any(|o| o.window.as_deref() == Some(window))
    }
    /// The terminals close by themselves, as if what ran in them had ended. So nobody asks
    /// whether they may.
    pub fn leave(&self) {
        self.all.iter().for_each(|o| drop(say(&o.id, json!({"ask": "leave"}))));
    }
    /// It came to nothing, and they are all still there: ordinary terminals again, each
    /// window with the one in front that was.
    pub fn stay(&self) {
        for one in self.all.iter().filter(|o| !o.behind) {
            if let (Some(app), Some(surface)) = (&self.app, one.surface)
                && self.all.iter().any(|o| o.behind && o.window == one.window)
            {
                activate(app, "present-surface", &["t", &surface.to_string()]);
            }
        }
        self.all.iter().for_each(|o| drop(say(&o.id, json!({"ask": "free"}))));
    }
}

/// The windows are back, and with them those in front. The others follow, each in a tab of
/// its window. Who has a window is an ordinary terminal from now on; the rest is offered to
/// the next terminal that somebody opens, and what they are is returned.
pub fn complete(seats: &[(String, Seat)]) -> Vec<String> {
    // A window is there a moment before what ran in it has found its way into it.
    till(patience(1500), &|| !seats.iter().any(|s| waits(&s.1.id)));
    for (app, seat) in seats.iter().filter(|s| !s.1.behind.is_empty()) {
        let Some(front) = state(&seat.id).and_then(|o| o.surface) else { continue };
        for id in &seat.behind {
            // Ghostty does not hear everything that is asked of it while it opens another. One that
            // comes twice after all finds its session taken, and closes.
            for _ in 0..3 {
                activate(app, "new-tab", &["(tas)", &front.to_string(), "5", "-e", "watari", "keep", "--take", id]);
                if till(patience(1200), &|| !waits(id)) {
                    break;
                }
            }
        }
        activate(app, "present-surface", &["t", &front.to_string()]);
    }
    // Somebody may have gone on to the next desktop while windows still came here. Then the
    // terminals are on their way again, and the end of this crossing is none for them: freed now
    // they would end with their windows.
    let ours = seats.iter().map(|s| s.1.crossing).max();
    let word = ours.map_or(json!({"ask": "state"}), |c| json!({"ask": "free", "crossing": c}));
    let mut left = vec![];
    for id in ids() {
        let Some(one) = say(&id, word.clone()).and_then(|s| read(&s)) else { continue };
        if !one.shown && ours.is_none_or(|c| c == one.crossing) {
            say(&id, json!({"ask": "offer", "seconds": patience(LEASE * 1000).as_secs()}));
            left.push(one.runs);
        }
    }
    left
}
/// Those that a watari which fell in the middle has left without a window.
pub fn left_behind() -> Vec<Open> {
    ids()
        .iter()
        .filter_map(|id| state(id))
        .filter(|o| !o.shown)
        .map(|o| Open {
            app: "com.mitchellh.ghostty".into(),
            ws: 0,
            command: vec!["ghostty".into(), format!("--working-directory={}", o.folder.display())],
            folder: o.folder,
            pid: 0,
            who: 0,
            keep: Some(Seat { id: o.id, behind: vec![], crossing: o.crossing }),
        })
        .collect()
}
/// The desktop one came from has gone, and with it every window there. One of them may not have
/// heard of that yet, or came at the last moment: who runs in it is to have one here.
pub fn off() {
    for id in ids() {
        let v: Value =
            say(&id, json!({"ask": "state"})).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        if v["window"] == true && v["waits"] == true {
            say(&id, json!({"ask": "leave"}));
        }
    }
}
/// Logged out: nothing goes on that nobody sees.
pub fn end_all() {
    ids().iter().for_each(|id| drop(say(id, json!({"ask": "end"}))));
}
/// Said by a keeper itself, that ends as it was offered long enough.
pub fn nobody_came(state: &str) {
    if let Some(one) = read(state) {
        crate::session::log(&format!("nobody opened a terminal for {}, and it has ended", one.runs));
        quietly(
            "notify-send",
            &[
                "-a",
                "Watari",
                "--",
                "A program in a terminal has ended",
                &format!(
                    "{} had lost its window on the way to this desktop, and nobody opened a terminal for it.",
                    one.runs
                ),
            ],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_that_is_there_already_gets_the_time_to_take_what_ran_in_it() {
        let begun = Instant::now();
        assert!(
            till(Duration::from_secs(5), &|| begun.elapsed() > Duration::from_millis(40)),
            "it came a moment later"
        );
        assert!(begun.elapsed() < Duration::from_secs(4), "and nobody waits longer than that");
        assert!(!till(Duration::from_millis(20), &|| false), "what does not come is not waited for without end");
    }
    fn one(id: &str, terminal: i32, surface: u64) -> One {
        One { id: id.into(), terminal, surface: Some(surface), shown: true, ..One::default() }
    }
    fn found(all: &[One]) -> Vec<(&str, &str, bool)> {
        all.iter().map(|o| (o.id.as_str(), o.window.as_deref().unwrap_or(""), o.behind)).collect()
    }
    /// Two windows of one Ghostty, "a" and "c" in front, "b" in a tab behind "a". Their titles
    /// come after so long.
    fn look(after: [u64; 2], shows: bool) -> Vec<One> {
        let (began, front) = (Instant::now(), std::cell::Cell::new("a"));
        let title = |id: &str, ms: u64| {
            if shows && began.elapsed() > Duration::from_millis(ms) { name(id) } else { "fish".into() }
        };
        let windows = || {
            let win = |id: &str, title: String| Win {
                id: id.into(),
                app: "com.mitchellh.ghostty".into(),
                pid: 7,
                title,
                ..Win::default()
            };
            Some(vec![win("1", title(front.get(), after[0])), win("2", title("c", after[1]))])
        };
        let present = |_: &str, surface: u64| {
            if surface < 3 {
                front.set(if surface == 1 { "a" } else { "b" });
            }
            true
        };
        let mut all = vec![one("a", 7, 1), one("b", 7, 2), one("c", 7, 3)];
        find(&mut all, &windows, &present);
        all
    }
    #[test]
    fn each_is_found_in_its_window_and_a_tab_behind_it() {
        assert_eq!(found(&look([0, 0], true)), [("a", "1", false), ("b", "1", true), ("c", "2", false)]);
        // One title is slow, or both.
        assert_eq!(found(&look([0, 200], true)), [("a", "1", false), ("b", "1", true), ("c", "2", false)]);
        assert_eq!(found(&look([350, 350], true)), [("a", "1", false), ("b", "1", true), ("c", "2", false)]);
    }
    /// The machine is so slow, or the titles so fixed, that nothing is known: all the same every
    /// window has somebody in front, and everybody is in a window.
    #[test]
    fn no_window_is_left_without_one_in_front() {
        for all in [look([600, 600], true), look([0, 0], false), look([300, 5000], true)] {
            for window in ["1", "2"] {
                assert_eq!(
                    all.iter().filter(|o| o.window.as_deref() == Some(window) && !o.behind).count(),
                    1,
                    "{:?}",
                    found(&all)
                );
            }
            assert!(all.iter().all(|o| o.window.is_some()));
        }
    }
}
