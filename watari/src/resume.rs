//! What was open on the old desktop, and opening it again on the next one.

use crate::keep::crossing::{self, Kept, Seat};
use crate::util::*;
use crate::wm::*;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::{Duration, Instant};
use std::{fs, thread};

#[derive(Clone, Debug, PartialEq)]
pub struct Open {
    pub app: String,
    pub ws: usize,
    pub command: Vec<String>,
    pub folder: PathBuf,
    /// The program that was open. It may still be saving.
    pub pid: i32,
    /// What runs in this terminal goes on: its keeper has it (keep.rs).
    pub keep: Option<Seat>,
    /// The window's number, by which its place is found again (back.rs).
    pub who: u64,
}

/// Terminals. Each of their windows is opened again, in the folder its shell was in.
const TERMINALS: [&str; 6] = ["ghostty", "kitty", "foot", "alacritty", "wezterm", "rio"];
/// Programs that stay without a window, of which the desktop's parts start some (parts.rs): the name of the
/// window, and the argument that shows it. With the arguments of the running one, a second one would only wait for
/// the first to end.
const READY: [(&str, &str); 2] = [("utakata", "show"), ("rokoku", "show")];
/// Of these the process goes along to the next desktop, so nobody waits for it to end.
const GOES_ALONG: [&str; 1] = ["rokoku"];
/// Desktops and their parts, which are started in other ways.
const NOT: [&str; 6] = ["niri", "minato", "aquamarine", "quickshell", "org.quickshell", "xdg-desktop-portal"];

fn read_command(pid: i32) -> Vec<String> {
    let raw = fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
    raw.split(|b| *b == 0).map(|p| String::from_utf8_lossy(p).into_owned()).filter(|p| !p.is_empty()).collect()
}
/// What tells whether a program runs from a Flatpak or an AppImage. Its own command names files that
/// are only there while it runs, or only for itself.
#[derive(Default)]
struct Origin {
    /// `.flatpak-info`, which Flatpak puts at the top of what the program sees.
    info: String,
    exe: String,
    environ: String,
}
fn outside(pid: i32, line: &[String]) -> Option<Vec<String>> {
    let read =
        |what: &str| String::from_utf8_lossy(&fs::read(format!("/proc/{pid}/{what}")).unwrap_or_default()).into_owned();
    let exe = fs::read_link(format!("/proc/{pid}/exe")).map(|p| p.display().to_string()).unwrap_or_default();
    unboxed(line, &Origin { info: read("root/.flatpak-info"), exe, environ: read("environ") }, &found)
}
/// The command that starts it from outside. None for any other program, and where that cannot be told.
fn unboxed(line: &[String], from: &Origin, there: &dyn Fn(&str) -> bool) -> Option<Vec<String>> {
    let words = line.get(1..).unwrap_or_default();
    let app = from.info.lines().skip_while(|l| *l != "[Application]").skip(1).take_while(|l| !l.starts_with('['));
    if let Some(id) = app.filter_map(|l| l.strip_prefix("name=")).next() {
        let is_id = !id.starts_with('-') && id.contains('.');
        if !is_id || !id.chars().all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c)) || !there("flatpak") {
            return None;
        }
        // Its options may come from the sandbox, and without them the rest may mean something else. So it is
        // given only files and addresses, and only if there was nothing else.
        let words = if words.iter().all(|w| is_seen_outside(w)) { words } else { &[] };
        return Some([&["flatpak".into(), "run".into(), id.into()], words].concat());
    }
    let var = |name: &str| from.environ.split('\0').find_map(|v| v.strip_prefix(name)?.strip_prefix('='));
    let (image, inside) = (var("APPIMAGE")?, Path::new(var("APPDIR")?));
    // A program that was only started from one has these too.
    let its = |p: &str| Path::new(p).starts_with(inside);
    if !(its(&from.exe) || line.first().is_some_and(|p| its(p))) || !there(image) {
        return None;
    }
    let words = if words.iter().any(|w| its(w)) { &[] } else { words };
    Some([&[image.into()], words].concat())
}
/// A file that a program in a sandbox was given from outside, or an address.
fn is_seen_outside(word: &str) -> bool {
    let handed_in = |p: &Path| {
        ["/run/flatpak/doc", "/run/media", "/media", "/mnt"].iter().any(|d| p.starts_with(d))
            || p.strip_prefix("/run/user").is_ok_and(|p| p.components().nth(1).is_some_and(|c| c.as_os_str() == "doc"))
    };
    let path = Path::new(word);
    path.starts_with(home()) || handed_in(path) || {
        let kind = word.split_once("://").map_or("", |(kind, _)| kind);
        !kind.is_empty() && kind.chars().all(|c| c.is_ascii_alphanumeric())
    }
}
fn folder(pid: i32) -> Option<PathBuf> {
    fs::read_link(format!("/proc/{pid}/cwd")).ok().filter(|p| p.is_dir())
}
pub fn children(pid: i32) -> Vec<i32> {
    let mut all: Vec<i32> = fs::read_to_string(format!("/proc/{pid}/task/{pid}/children"))
        .unwrap_or_default()
        .split_whitespace()
        .filter_map(|p| p.parse().ok())
        .collect();
    if all.is_empty() {
        // Not every kernel has that file.
        all = fs::read_dir("/proc")
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.file_name().to_str()?.parse().ok())
            .filter(|p| parent(*p) == Some(pid))
            .collect();
    }
    all.sort();
    all
}
pub fn parent(pid: i32) -> Option<i32> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    stat.rsplit_once(')')?.1.split_whitespace().nth(1)?.parse().ok()
}
pub fn child_of(pid: i32, from: i32) -> bool {
    from > 1 && parent(pid) == Some(from)
}
pub fn comes_from(pid: i32, from: i32) -> bool {
    std::iter::successors(Some(pid), |p| parent(*p)).take_while(|p| *p > 1).take(6).any(|p| p == from)
}
/// A process that has ended and only waits to be collected does not count as running.
pub fn runs(pid: i32) -> bool {
    fs::read_to_string(format!("/proc/{pid}/stat"))
        .ok()
        .and_then(|s| s.rsplit_once(')').map(|(_, rest)| !rest.trim_start().starts_with(['Z', 'X'])))
        .unwrap_or(false)
}
/// It has to end before it can be opened again, and has not ended yet.
fn ending(o: &Open) -> bool {
    o.keep.is_none() && !GOES_ALONG.iter().any(|a| o.app.eq_ignore_ascii_case(a)) && runs(o.pid)
}
/// A browser still saves what was open after its window has closed. Without a desktop it cannot
/// end properly, so it gets this time, and no more: some programs stay without a window.
/// Terminals have nothing to save.
pub fn let_end(all: &[Open], patience: Duration) {
    let until = Instant::now() + patience;
    while Instant::now() < until && all.iter().any(|o| kind(&o.app).is_none() && ending(o)) {
        thread::sleep(Duration::from_millis(5));
    }
}
/// How Ghostty is told where to start.
fn in_folder(folder: &Path) -> String {
    format!("--working-directory={}", folder.display())
}
fn kind(app: &str) -> Option<&'static str> {
    let app = app.to_lowercase();
    TERMINALS.into_iter().find(|t| app.contains(t))
}

pub fn list(wins: &[Win], kept: &Kept) -> Vec<Open> {
    plan(wins, kept, &read_command, &outside, &|pid| folder(pid), &|pid| {
        children(pid).into_iter().filter_map(folder).collect()
    })
}
fn plan(
    wins: &[Win],
    kept: &Kept,
    command: &dyn Fn(i32) -> Vec<String>,
    outside: &dyn Fn(i32, &[String]) -> Option<Vec<String>>,
    folder: &dyn Fn(i32) -> Option<PathBuf>,
    inside: &dyn Fn(i32) -> Vec<PathBuf>,
) -> Vec<Open> {
    let mut seen: HashMap<i32, usize> = HashMap::new();
    let mut places: HashMap<i32, HashMap<String, PathBuf>> = HashMap::new();
    let mut all = vec![];
    for w in wins {
        if w.pid <= 1 || NOT.iter().any(|n| w.app.eq_ignore_ascii_case(n)) {
            continue;
        }
        let nth = seen.entry(w.pid).or_default();
        let at = *nth;
        *nth += 1;
        let line = command(w.pid);
        let Some(program) = line.first().cloned() else { continue };
        // A terminal is known by its keeper, not by its name: Neovim's own window has another one.
        if let Some((seat, place)) = kept.seat(&w.id) {
            // It opens with the arguments it was started with, except that it shows what was running in it.
            let end = line.iter().position(|a| a == "-e").map_or(line.len(), |i| i + 1);
            let mut first: Vec<String> = line[..end]
                .iter()
                .filter(|a| !a.starts_with("--working-directory=") && !a.starts_with("--initial-command="))
                .cloned()
                .collect();
            first.insert(1, in_folder(&place));
            all.push(Open {
                app: w.app.clone(),
                ws: w.ws,
                command: first,
                folder: place,
                pid: w.pid,
                keep: Some(seat),
                who: crate::back::who(&w.id),
            });
            continue;
        }
        if let Some(t) = kind(&w.app) {
            let place = places
                .entry(w.pid)
                .or_insert_with(|| match_up(wins, w.pid, inside(w.pid)))
                .remove(&w.id)
                .or_else(|| folder(w.pid))
                .unwrap_or_else(|| "/".into());
            let first = if t == "ghostty" {
                vec![program, in_folder(&place)]
            } else if at == 0 {
                line
            } else {
                vec![program]
            };
            all.push(Open {
                app: w.app.clone(),
                ws: w.ws,
                command: first,
                folder: place,
                pid: w.pid,
                keep: None,
                who: crate::back::who(&w.id),
            });
        } else if at == 0 {
            let ready = READY.iter().find(|(app, _)| w.app.eq_ignore_ascii_case(app));
            // If it is put away, the parts have it ready again already.
            if ready.is_some() && w.ws == PAD {
                continue;
            }
            let line = match ready {
                Some((_, show)) => vec![program, show.to_string()],
                None => outside(w.pid, &line).unwrap_or(line),
            };
            // The program itself brings back the rest of its windows.
            all.push(Open {
                app: w.app.clone(),
                ws: w.ws,
                command: line,
                folder: folder(w.pid).unwrap_or_else(|| "/".into()),
                pid: w.pid,
                keep: None,
                who: crate::back::who(&w.id),
            });
        }
    }
    all
}

/// Which window of a terminal is in which folder. Shells put the folder into the title; for the
/// rest, the oldest window gets the oldest shell.
fn match_up(wins: &[Win], pid: i32, mut folders: Vec<PathBuf>) -> HashMap<String, PathBuf> {
    let mut mine: Vec<&Win> = wins.iter().filter(|w| w.pid == pid).collect();
    mine.sort_by_key(|w| {
        w.id.strip_prefix("0x").map_or_else(|| w.id.parse().unwrap_or(0), |h| u64::from_str_radix(h, 16).unwrap_or(0))
    });
    let mut found = HashMap::new();
    mine.retain(|w| {
        let title = match w.title.strip_prefix('~') {
            Some(rest) => format!("{}{rest}", home().display()),
            None => w.title.clone(),
        };
        let Some(i) = folders.iter().position(|f| f.as_os_str() == title.as_str()) else { return true };
        found.insert(w.id.clone(), folders.remove(i));
        false
    });
    found.extend(mine.into_iter().map(|w| w.id.clone()).zip(folders));
    found
}

/// Its pid, if it started.
fn start(open: &Open, env: &Env) -> Option<i32> {
    let pid = launch(open, env)?;
    // The process of a terminal says nothing: it has several windows.
    if kind(&open.app).is_none() {
        crate::back::started(pid, open.who);
    }
    Some(pid)
}
/// Where it can start: in its folder, or at home if that is gone or may not be entered. A terminal can have been in
/// such a one, as root's, and starting a program there fails.
fn startable(folder: &Path) -> PathBuf {
    let enters = |p: &Path| {
        let name = CString::new(p.as_os_str().as_bytes());
        p.is_dir() && name.is_ok_and(|n| unsafe { libc::access(n.as_ptr(), libc::X_OK) } == 0)
    };
    let home = home();
    [folder, &home].into_iter().find(|p| enters(p)).unwrap_or(Path::new("/")).into()
}
pub fn launch(open: &Open, env: &Env) -> Option<i32> {
    let folder = startable(&open.folder);
    // Terminals are also told their folder in words.
    let (old, new) = (in_folder(&open.folder), in_folder(&folder));
    let mut c = Command::new(&open.command[0]);
    c.args(open.command[1..].iter().map(|a| if *a == old { &new } else { a }));
    if let Some(Seat { id, .. }) = &open.keep {
        if open.command.last().is_some_and(|a| a == "-e") {
            c.args(["watari", "keep", "--take", id]);
        } else if open.command.get(1).is_some_and(|a| a == "+new-window") {
            c.args(["-e", "watari", "keep", "--take", id]);
        } else {
            // "-e" would make this a Ghostty that ends with its first window.
            c.arg(format!("--initial-command=direct:watari keep --take {id}"));
        }
    }
    c.envs(env).current_dir(folder);
    for gone in ENV.iter().filter(|n| !env.contains_key(**n)) {
        c.env_remove(gone);
    }
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0);
    let mut child = c.spawn().ok()?;
    let pid = child.id() as i32;
    thread::spawn(move || {
        crate::first::apart(pid);
        child.wait()
    });
    Some(pid)
}

/// One that was asked for and has not appeared yet.
struct Asked {
    app: String,
    open: Open,
    pid: i32,
    since: Instant,
    times: u32,
}

/// What the timeline is told while windows come back: when the one you were in was there, and when the others
/// were asked for. If those come first, they waited for it in vain (ALONE).
#[derive(Default)]
struct Awaited {
    used: Option<u64>,
    there: bool,
    others: bool,
}
impl Awaited {
    fn asks(&mut self, who: u64) -> Option<&'static str> {
        let first = self.used.is_some_and(|u| u != who) && !std::mem::replace(&mut self.others, true);
        first.then_some("others asked for")
    }
    fn came(&mut self, mut all: impl Iterator<Item = u64>) -> Option<&'static str> {
        let first = !self.there && self.used.is_some_and(|u| all.any(|who| who == u));
        self.there |= first;
        first.then_some("your window back")
    }
}

/// Start them all, and have each window put where it was when it appears. Programs are told apart
/// by their process. The windows of one terminal cannot be, so they are opened one after the other,
/// and if one is so slow that the next is asked for as well, their keepers tell which is which;
/// Ghostty also loses some when several are asked for at once. `enough` ends this early: another
/// crossing has begun, and the next desktop may have the same socket name as this one.
pub fn restore(wm: Wm, env: &Env, mut all: Vec<Open>, enough: &AtomicBool) -> usize {
    // If its program ended during the crossing, the window would have closed: leave it out.
    let asked = all.len();
    all.retain(|o| o.keep.as_ref().is_none_or(|s| crossing::waits(&s.id)));
    let ended = asked - all.len();
    let seats: Vec<(String, Seat)> = all.iter().filter_map(|o| Some((o.app.clone(), o.keep.clone()?))).collect();
    let apps: Vec<&str> = all.iter().map(|o| &o.app[..]).collect();
    let kept = all.iter().filter_map(|o| Some((o.who, o.keep.as_ref()?.id.clone()))).collect();
    let back = crate::back::Back::new(wm, env, &apps, &|app| kind(app).is_some(), kept);
    all.sort_by_key(|o| back.first(o.who));
    let used = all.first().map(|o| o.who).filter(|who| back.is_used(*who));
    let awaited = RefCell::new(Awaited { used: used.filter(|_| all.len() > 1), ..Awaited::default() });
    let n = bring(
        all,
        used,
        patience(4000),
        &|| back.windows(),
        &|o| {
            awaited.borrow_mut().asks(o.who).into_iter().for_each(crate::timeline::mark);
            back.heads(&o.app, o.who);
            start(o, env)
        },
        &|pid| children(pid).len(),
        &|o| o.keep.as_ref().is_some_and(|s| !crossing::waits(&s.id)),
        &|news, all| {
            awaited.borrow_mut().came(news.iter().map(|n| n.1)).into_iter().for_each(crate::timeline::mark);
            back.came(news, all)
        },
        &|who| back.holds(who),
        &|| back.turn(true),
        enough,
    );
    // Those that have not appeared are remembered in their places, for the next desktop.
    if enough.load(SeqCst) {
        return ended + n;
    }
    back.done();
    let left = crossing::complete(&seats);
    if !left.is_empty() {
        crate::session::say(
            env,
            "A terminal did not come back",
            &format!(
                "Still running, without a window: {}. The next terminal you open shows it; after two minutes it is ended.",
                left.join(", ")
            ),
        );
    }
    ended + n
}
/// Those of `all` that are not `here`: still on their way, or closed.
pub fn missing(all: &[Open], here: &[Open]) -> Vec<Open> {
    let mut here: Vec<&Open> = here.iter().collect();
    let mut left: Vec<&Open> = all.iter().collect();
    // By number (back.rs). Only if one of the two has none, by what looks most alike: the
    // process, then command and place, and last any window of that program.
    let place = |a: &Open, b: &Open| a.ws == b.ws && a.folder == b.folder;
    let same: [&dyn Fn(&Open, &Open) -> bool; 4] = [
        &|a, b| a.pid > 1 && a.pid == b.pid && place(a, b),
        &|a, b| a.pid > 1 && a.pid == b.pid,
        &|a, b| a.command == b.command && place(a, b),
        &|_, _| true,
    ];
    let numbers = |o: &Open, h: &Open| o.who > 0 && o.who == h.who;
    let looks = same
        .map(|f| move |o: &Open, h: &Open| (o.who == 0 || h.who == 0) && o.app.eq_ignore_ascii_case(&h.app) && f(o, h));
    for same in std::iter::once(&numbers as &dyn Fn(&Open, &Open) -> bool).chain(looks.iter().map(|f| f as _)) {
        left.retain(|o| match here.iter().position(|h| same(o, h)) {
            Some(i) => {
                here.remove(i);
                false
            }
            None => true,
        });
    }
    left.into_iter().cloned().collect()
}
/// What was open, looked at twice. The second look counts. Added from the first are those whose
/// window is still `there` but whose program is not: the desktop has crashed in between. One that
/// was closed since is not opened again.
pub fn again(first: Vec<Open>, mut later: Vec<Open>, there: &dyn Fn(u64) -> bool) -> Vec<Open> {
    let mut gone = missing(&first, &later);
    gone.retain(|o| there(o.who) && !later.iter().any(|l| l.pid > 1 && l.pid == o.pid && kind(&l.app).is_none()));
    later.extend(gone);
    later
}
/// Windows that appeared while the others were closing. One that was still on its way is in the list
/// already.
pub fn later(open: &mut Vec<Open>, late: Vec<Open>) {
    open.retain(|o| o.who == 0 || !late.iter().any(|l| l.who == o.who));
    open.extend(late);
}
/// How long the others wait for the window you were in. If one of them were there first, it would have the
/// keyboard until then.
const ALONE: u64 = 700;
/// `used` is the window you were in, the first of `all`; `soon` is how long a program that already runs is given;
/// `shells` is how many programs run in the windows of a terminal; `took` is whether what ran in this one has a window
/// again; `holds` is whether a terminal is not to be asked for this window yet.
fn bring(
    all: Vec<Open>,
    used: Option<u64>,
    soon: Duration,
    windows: &dyn Fn() -> Vec<Win>,
    start: &dyn Fn(&Open) -> Option<i32>,
    shells: &dyn Fn(i32) -> usize,
    took: &dyn Fn(&Open) -> bool,
    came: &dyn Fn(&[(Win, u64)], &[Win]),
    holds: &dyn Fn(u64) -> bool,
    turn: &dyn Fn(),
    enough: &AtomicBool,
) -> usize {
    let mut placed: Vec<String> = windows().into_iter().map(|w| w.id).collect();
    let mut queues: Vec<(String, VecDeque<Open>)> = vec![];
    for o in all {
        let app = o.app.to_lowercase();
        match queues.iter_mut().find(|(a, _)| *a == app) {
            Some((_, q)) => q.push_back(o),
            None => queues.push((app, VecDeque::from([o]))),
        }
    }
    let ghostty = |app: &str| kind(app) == Some("ghostty");
    // Started for one program (-e), it is a separate Ghostty.
    let alone = |o: &Open| o.command.iter().any(|a| a == "-e");
    // A running Ghostty is asked for another window with other arguments.
    let another = |mut o: Open| {
        if o.command.get(1).is_none_or(|a| a != "+new-window") {
            o.command.insert(1, "+new-window".into());
        }
        o
    };
    let mut out: Vec<Asked> = vec![];
    // The programs that are there: one of their windows has appeared.
    let mut here: HashSet<String> = HashSet::new();
    // Their processes. A second window of one of these is not the answer to having started
    // another program of the same name.
    let mut known: HashSet<i32> = HashSet::new();
    // Windows of a terminal of which it is not known yet which they are, and since when they are there.
    let mut unclaimed: HashMap<String, Instant> = HashMap::new();
    // For each terminal its process, and when its last window appeared.
    let mut terminals: HashMap<String, (i32, Instant)> = HashMap::new();
    let (mut there, mut news): (Vec<Win>, Vec<(Win, u64)>) = (vec![], vec![]);
    let (mut back, began, mut last) = (0, Instant::now(), Instant::now());
    let mut used = used.filter(|_| queues.iter().map(|(_, q)| q.len()).sum::<usize>() > 1);
    // Counted from the last window, not from the first: many windows take longer. And from the last terminal
    // asked for: if two in a row do not appear, those behind them still get their turn.
    while last.elapsed() < soon * 5 && !enough.load(SeqCst) {
        let mut waiting = false;
        // Ghostty is there but has not opened it, so the request was lost. Ask again, twice at most.
        for a in out.iter_mut().filter(|a| {
            ghostty(&a.app) && here.contains(&a.app) && a.times < 3 && !alone(&a.open) && a.since.elapsed() > soon
        }) {
            a.open = another(a.open.clone());
            (a.since, a.times) = (Instant::now(), a.times + 1);
            start(&a.open);
        }
        used = used.filter(|_| began.elapsed() < patience(ALONE));
        for (app, queue) in &mut queues {
            if used.is_some() && queue.front().is_some_and(|o| Some(o.who) != used) {
                waiting = true;
                continue;
            }
            if kind(app).is_none() {
                for o in std::mem::take(queue) {
                    if used.is_some_and(|u| u != o.who) {
                        waiting = true;
                        queue.push_back(o);
                        continue;
                    }
                    // A browser that is opened while the old one still has its files gives up.
                    if began.elapsed() < Duration::from_secs(4) && ending(&o) {
                        waiting = true;
                        queue.push_back(o);
                    } else if let Some(pid) = start(&o) {
                        out.push(Asked { app: app.clone(), open: o, pid, since: Instant::now(), times: 1 });
                    }
                }
                continue;
            }
            // One that does not appear must not keep the others waiting. But a second window asked
            // of a Ghostty that is not there yet is lost.
            let long = if ghostty(app) && !here.contains(app) { soon * 4 } else { soon };
            if out.iter().any(|a| a.app == *app && a.since.elapsed() < long) {
                continue;
            }
            // Ghostty's window is there before its shell, and a shell that has not started yet
            // begins in the folder of the window that is asked for next.
            if ghostty(app)
                && !queue.is_empty()
                && terminals.get(app).is_some_and(|(pid, came)| {
                    came.elapsed() < soon / 2 && shells(*pid) < there.iter().filter(|w| w.pid == *pid).count()
                })
            {
                waiting = true;
                continue;
            }
            // First it is heard which has just come.
            if queue.front().is_some_and(|o| !news.is_empty() || holds(o.who)) {
                waiting = true;
                continue;
            }
            while let Some(mut o) = queue.pop_front() {
                if ghostty(app) && here.contains(app) && !alone(&o) {
                    o = another(o);
                }
                if let Some(pid) = start(&o) {
                    last = Instant::now();
                    out.push(Asked { app: app.clone(), open: o, pid, since: Instant::now(), times: 1 });
                    break;
                }
            }
        }
        // The next one starts while the last is taken to its place.
        came(&std::mem::take(&mut news), &there);
        turn();
        if out.is_empty() && !waiting {
            break;
        }
        thread::sleep(Duration::from_millis(5));
        there = windows();
        let mut fresh: Vec<&Win> = there.iter().filter(|w| !placed.contains(&w.id) && !w.app.is_empty()).collect();
        // Those that nobody has claimed yet, in the order in which they appeared.
        fresh.sort_by_key(|w| unclaimed.get(&w.id).map_or((true, None), |since| (false, Some(*since))));
        for w in fresh {
            let same = |a: &Asked| a.app.eq_ignore_ascii_case(&w.app);
            // By the process, its own or a child's; not every desktop gives one, so else by the name.
            let mut mine = out.iter().position(|a| same(a) && w.pid > 1 && comes_from(w.pid, a.pid));
            // Two of one terminal are on their way: it is the one whose program has found a window. That
            // takes a moment, and without keepers the first that was asked for counts.
            if mine.is_none() && kind(&w.app).is_some() && out.iter().filter(|a| same(a)).count() > 1 {
                mine = out.iter().position(|a| same(a) && took(&a.open));
                let since = unclaimed.entry(w.id.clone()).or_insert_with(Instant::now);
                if mine.is_none() && out.iter().any(|a| same(a) && a.open.keep.is_some()) && since.elapsed() < soon / 2
                {
                    continue;
                }
            }
            if let Some(i) = mine.or_else(|| {
                out.iter().position(|a| same(a) && (kind(&a.app).is_some() || w.pid <= 1 || !known.contains(&w.pid)))
            }) {
                let a = out.remove(i);
                used = used.filter(|u| *u != a.open.who);
                back += 1;
                last = Instant::now();
                known.insert(w.pid);
                if kind(&a.app).is_some() {
                    terminals.insert(a.app.clone(), (w.pid, Instant::now()));
                }
                news.push((w.clone(), a.open.who));
                // A separate Ghostty (-e) takes no requests: the next one is started, not asked for.
                if !alone(&a.open) {
                    here.insert(a.app);
                }
            } else {
                news.push((w.clone(), 0));
            }
            placed.push(w.id.clone());
        }
    }
    came(&news, &there);
    back
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folders_by_title_then_age() {
        let w = |id: &str, title: &str| Win {
            id: id.into(),
            app: "ghostty".into(),
            title: title.into(),
            pid: 9,
            ..Win::default()
        };
        // Listed by workspace: the youngest first.
        let wins = [w("30", "vim"), w("20", "/etc"), w("10", "top")];
        let got = match_up(&wins, 9, vec!["/usr".into(), "/etc".into(), "/var".into()]);
        assert_eq!(
            (got["10"].to_str(), got["20"].to_str(), got["30"].to_str()),
            (Some("/usr"), Some("/etc"), Some("/var"))
        );
    }
    fn win(app: &str, pid: i32, ws: usize) -> Win {
        Win { id: format!("{pid}{ws}"), app: app.into(), pid, ws, ..Win::default() }
    }
    #[test]
    fn one_start_for_each_program_but_every_terminal() {
        let wins = [
            win("firefox", 10, 0),
            win("firefox", 10, 2),
            win("com.mitchellh.ghostty", 20, 1),
            win("com.mitchellh.ghostty", 20, 3),
            win("niri", 30, 0),
            win("gone", 40, 0),
            win("x", 0, 0),
        ];
        let got = plan(
            &wins,
            &Kept::default(),
            &|p| match p {
                10 => vec!["firefox".into(), "--x".into()],
                20 => vec!["ghostty".into(), "-e".into(), "y".into()],
                30 => vec!["niri".into()],
                _ => vec![],
            },
            &|_, _| None,
            &|_| Some("/home".into()),
            &|p| if p == 20 { vec!["/a".into(), "/b".into()] } else { vec![] },
        );
        assert_eq!(got.len(), 3);
        assert_eq!(got[0].command, ["firefox", "--x"]);
        assert_eq!((got[1].command[1].as_str(), got[1].ws), ("--working-directory=/a", 1));
        assert_eq!((got[2].command[1].as_str(), got[2].ws), ("--working-directory=/b", 3));
    }
    /// A terminal whose shell is in a folder of root's, or in one that is gone, opens at home.
    #[test]
    fn a_folder_that_may_not_be_entered_is_no_loss() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("watari-shut-{}", std::process::id()));
        let (shut, said) = (dir.join("shut"), dir.join("said"));
        fs::create_dir_all(&shut).unwrap();
        fs::set_permissions(&shut, fs::Permissions::from_mode(0o000)).unwrap();
        let at = |folder: &Path, keep: Option<Seat>| {
            let _ = fs::remove_file(&said);
            let write = format!("echo \"$(pwd -P) $1\" >{0}.new; mv {0}.new {0}", said.display());
            let open = Open {
                app: "ghostty".into(),
                ws: 0,
                command: vec!["sh".into(), "-c".into(), write, "sh".into(), in_folder(folder)],
                folder: folder.into(),
                pid: 0,
                keep,
                who: 0,
            };
            assert!(launch(&open, &Env::new()).is_some(), "it did not start in {}", folder.display());
            let until = Instant::now() + Duration::from_secs(10);
            while !said.exists() && Instant::now() < until {
                thread::sleep(Duration::from_millis(5));
            }
            fs::read_to_string(&said).unwrap_or_default().trim().to_string()
        };
        let both = |p: &Path| format!("{} {}", p.canonicalize().unwrap().display(), in_folder(p));
        // Root may enter every folder.
        if unsafe { libc::geteuid() } != 0 {
            assert!(shut.is_dir());
            assert_eq!(at(&shut, None), both(&home()));
            assert_eq!(at(&shut, Some(Seat { id: "k1".into(), ..Seat::default() })), both(&home()), "a kept one");
        }
        assert_eq!(at(&dir.join("gone"), None), both(&home()));
        assert_eq!(at(&dir, None), both(&dir));
        fs::set_permissions(&shut, fs::Permissions::from_mode(0o700)).unwrap();
        fs::remove_dir_all(&dir).unwrap();
    }
    /// The desktop's parts start Utakata without a window on every desktop. If it was put away
    /// it is not waited for; if it could be seen it is started with the argument that shows it.
    #[test]
    fn the_notes_come_back_only_where_they_were_seen() {
        let stay = |_: i32| vec!["/usr/bin/utakata".to_string(), "stay".into()];
        let of = |ws| {
            plan(
                &[win("utakata", 10, ws), win("pane", 20, 0)],
                &Kept::default(),
                &stay,
                &|_, _| None,
                &|_| None,
                &|_| vec![],
            )
        };
        assert_eq!(of(PAD).iter().map(|o| o.app.as_str()).collect::<Vec<_>>(), ["pane"]);
        assert_eq!(of(0)[0].command, ["/usr/bin/utakata", "show"]);
        assert_eq!(of(0).len(), 2);
    }
    #[test]
    fn a_program_in_a_box_is_started_from_outside() {
        let words = |all: &[&str]| all.iter().map(|w| w.to_string()).collect::<Vec<_>>();
        let info = "[Application]\nname=org.example.Draw\nruntime=runtime/org.x/1\n\n[Instance]\nname=no\n";
        let flat = |line: &[&str]| unboxed(&words(line), &Origin { info: info.into(), ..Origin::default() }, &|_| true);
        let runs = |more: &[&str]| Some([words(&["flatpak", "run", "org.example.Draw"]), words(more)].concat());
        assert_eq!(flat(&["/app/bin/draw"]), runs(&[]));
        let paper = format!("{}/a b.svg", home().display());
        assert_eq!(flat(&["/app/bin/draw", &paper, "https://a.b/c"]), runs(&[&paper, "https://a.b/c"]));
        assert_eq!(flat(&["draw", "/run/user/1000/doc/1a/a.svg"]), runs(&["/run/user/1000/doc/1a/a.svg"]));
        // Not the program's own words, nor what only it can see; and then none at all.
        for no in [
            &["python3", "/app/bin/draw"][..],
            &["/app/main/electron", "/app/main/app.asar", &paper],
            &["draw", "--out", &paper],
            &["draw", "--app=https://a.b"],
            &["draw", "/tmp/a.svg"],
            &["draw", "a.svg"],
        ] {
            assert_eq!(flat(no), runs(&[]), "{no:?}");
        }
        for odd in ["", "[Runtime]\nname=org.x\n", "[Application]\nname=--command=sh\n", "[Application]\nname=a b\n"] {
            assert_eq!(
                unboxed(&words(&["x"]), &Origin { info: odd.into(), ..Origin::default() }, &|_| true),
                None,
                "{odd}"
            );
        }
        let flat = Origin { info: info.into(), ..Origin::default() };
        assert_eq!(unboxed(&words(&["x"]), &flat, &|p| p != "flatpak"), None, "without flatpak all stays as it was");

        let image = |exe: &str, line: &[&str], there: bool| {
            let said = "A=1\0APPIMAGE=/home/me/Draw 2.AppImage\0APPDIR=/tmp/.mount_DrawX1\0";
            unboxed(&words(line), &Origin { exe: exe.into(), environ: said.into(), ..Origin::default() }, &|_| there)
        };
        let own = "/tmp/.mount_DrawX1/usr/bin/draw";
        assert_eq!(
            image(own, &["usr/bin/draw", "--dark", "a.svg"], true),
            Some(words(&["/home/me/Draw 2.AppImage", "--dark", "a.svg"]))
        );
        assert_eq!(image(own, &[own, "/tmp/.mount_DrawX1/app.asar"], true), Some(words(&["/home/me/Draw 2.AppImage"])));
        assert_eq!(image(own, &[own], false), None, "the file was moved or deleted");
        assert_eq!(image("/usr/bin/firefox", &["firefox"], true), None, "only started from within one");
        assert_eq!(image("/tmp/.mount_DrawX12/draw", &["draw"], true), None, "another image");
    }
    #[test]
    fn a_boxed_program_comes_back_and_a_terminal_as_ever() {
        let line = |p: i32| vec![if p == 20 { "/app/bin/ghostty" } else { "/app/bin/x" }.to_string()];
        let from = |p: i32, _: &[String]| (p != 30).then(|| vec!["flatpak".to_string(), "run".into(), "org.x".into()]);
        let wins = [win("x", 10, 0), win("ghostty", 20, 0), win("y", 30, 0)];
        let got = plan(&wins, &Kept::default(), &line, &from, &|_| None, &|_| vec![]);
        assert_eq!(got[0].command, ["flatpak", "run", "org.x"]);
        assert_eq!(got[1].command, ["/app/bin/ghostty", "--working-directory=/"]);
        assert_eq!(got[2].command, ["/app/bin/x"], "nothing is known of it");
    }
    #[test]
    fn gone_is_gone_and_also_before_it_is_counted() {
        let mut child = Command::new("sleep").arg("30").spawn().unwrap();
        let pid = child.id() as i32;
        assert!(runs(pid));
        child.kill().unwrap();
        let open =
            |app: &str| Open { app: app.into(), ws: 0, command: vec![], folder: "/".into(), pid, keep: None, who: 0 };
        let_end(&[open("firefox")], Duration::from_secs(5));
        assert!(!runs(pid) && fs::metadata(format!("/proc/{pid}")).is_ok());
        child.wait().unwrap();
        assert!(!runs(pid));
        let since = Instant::now();
        let me = Open { pid: std::process::id() as i32, ..open("ghostty") };
        let_end(&[me], Duration::from_secs(5));
        assert!(since.elapsed() < Duration::from_secs(1));
    }
    /// The clock's process goes along, so its window is asked for at once. A browser's has to end first.
    #[test]
    fn who_goes_along_is_not_waited_for() {
        let took = |app: &str, slow: u64| {
            let mut old = Command::new("sleep").arg("30").spawn().unwrap();
            let o = Open {
                app: app.into(),
                ws: 0,
                command: vec![],
                folder: "/".into(),
                pid: old.id() as i32,
                keep: None,
                who: 1,
            };
            let (since, asked) = (Instant::now(), std::cell::Cell::new(None));
            let old = std::cell::RefCell::new(&mut old);
            let n = bring(
                vec![o.clone()],
                None,
                Duration::from_millis(100),
                &|| {
                    if since.elapsed() > Duration::from_millis(slow) {
                        let _ = old.borrow_mut().kill();
                    }
                    asked.get().map(|_| Win { id: "1".into(), app: app.into(), ..Win::default() }).into_iter().collect()
                },
                &|_| {
                    asked.set(Some(since.elapsed()));
                    Some(4_000_001)
                },
                &|_| usize::MAX,
                &|_| false,
                &|_, _| (),
                &|_| false,
                &|| (),
                &AtomicBool::new(false),
            );
            let _ = old.borrow_mut().kill();
            let _ = old.borrow_mut().wait();
            assert_eq!(n, 1, "{app}");
            asked.get().unwrap()
        };
        assert!(took("rokoku", 300) < Duration::from_millis(150));
        assert!(took("firefox", 300) >= Duration::from_millis(300));
    }
    #[test]
    fn reads_itself() {
        let me = std::process::id() as i32;
        assert!(!read_command(me).is_empty() && folder(me).is_some() && parent(me).is_some());
    }
    /// A Ghostty that takes `slow` for its first window, loses every request until then, and
    /// loses one more later.
    fn with_ghostty(slow: Duration, deaf: usize) -> usize {
        let o = |ws| Open {
            app: "com.mitchellh.ghostty".into(),
            ws,
            command: vec!["ghostty".into(), "--x".into()],
            folder: "/".into(),
            pid: 0,
            keep: None,
            who: 0,
        };
        let (wins, first, asked) =
            (std::cell::RefCell::new(vec![]), std::cell::Cell::new(None), std::cell::Cell::new(0));
        let there = || first.get().is_some_and(|t: Instant| t.elapsed() > slow);
        let windows = || {
            if there() && wins.borrow().is_empty() {
                wins.borrow_mut().push(win("com.mitchellh.ghostty", 1, 0));
            }
            wins.borrow().clone()
        };
        let start = |o: &Open| {
            let more = o.command[1] == "+new-window";
            asked.set(asked.get() + 1);
            if !more && first.get().is_none() {
                first.set(Some(Instant::now()));
            } else if more && there() && asked.get() != deaf {
                let n = wins.borrow().len();
                wins.borrow_mut().push(win("com.mitchellh.ghostty", 1, n));
            }
            Some(1)
        };
        bring(
            (0..3).map(o).collect(),
            None,
            Duration::from_millis(100),
            &windows,
            &start,
            &|_| usize::MAX,
            &|_| false,
            &|_, _| (),
            &|_| false,
            &|| (),
            &AtomicBool::new(false),
        )
    }
    #[test]
    fn looked_at_twice_the_second_time_counts() {
        let o = |app: &str, pid, who| Open {
            app: app.into(),
            ws: 0,
            command: vec![],
            folder: "/".into(),
            pid,
            keep: None,
            who,
        };
        let (a, b, c) = (o("a", 1001, 1), o("b", 1002, 2), o("c", 1003, 3));
        let whos = |all: Vec<Open>| all.iter().map(|o| o.who).collect::<Vec<_>>();
        assert_eq!(
            whos(again(vec![a.clone(), b.clone()], vec![c.clone()], &|w| w == 3)),
            [3],
            "two closed meanwhile, and one opened"
        );
        assert_eq!(whos(again(vec![a.clone(), b.clone()], vec![b.clone()], &|w| w == 2)), [2], "one closed");
        assert_eq!(
            whos(again(vec![a.clone(), b.clone()], vec![], &|w| w < 3)),
            [1, 2],
            "the desktop crashed, and its programs with it"
        );
        assert_eq!(whos(again(vec![a.clone(), b.clone()], vec![c.clone()], &|_| true)), [3, 1, 2]);
        // One program with two windows is started once, whichever of them is listed.
        assert_eq!(whos(again(vec![a.clone()], vec![Open { who: 7, ..a.clone() }], &|_| true)), [7]);
        let term = |who| o("com.mitchellh.ghostty", 1009, who);
        assert_eq!(
            whos(again(vec![term(1), term(2)], vec![term(2)], &|_| true)),
            [2, 1],
            "but each window of a terminal"
        );
    }
    /// A Ghostty whose windows are there a moment before their shells. Each shell starts in the
    /// folder that was asked for last.
    #[test]
    fn every_shell_starts_in_its_own_folder() {
        let o = |f: &str| Open {
            app: "com.mitchellh.ghostty".into(),
            ws: 0,
            command: vec!["ghostty".into(), "--x".into()],
            folder: f.into(),
            pid: 0,
            keep: None,
            who: 0,
        };
        let (asked, opened, began) =
            (std::cell::RefCell::new(PathBuf::new()), std::cell::RefCell::new(vec![]), std::cell::RefCell::new(vec![]));
        let tick = || {
            let (opened, mut began) = (opened.borrow(), began.borrow_mut());
            while opened.get(began.len()).is_some_and(|t: &Instant| t.elapsed() > Duration::from_millis(30)) {
                began.push(asked.borrow().clone());
            }
        };
        let windows = || {
            tick();
            (0..opened.borrow().len()).map(|n| win("com.mitchellh.ghostty", 1, n)).collect()
        };
        let start = |o: &Open| {
            tick();
            *asked.borrow_mut() = o.folder.clone();
            opened.borrow_mut().push(Instant::now());
            Some(1)
        };
        let shells = |_: i32| {
            tick();
            began.borrow().len()
        };
        assert_eq!(
            bring(
                ["/usr", "/etc", "/var"].map(o).to_vec(),
                None,
                Duration::from_millis(1000),
                &windows,
                &start,
                &shells,
                &|_| false,
                &|_, _| (),
                &|_| false,
                &|| (),
                &AtomicBool::new(false)
            ),
            3
        );
        thread::sleep(Duration::from_millis(40));
        tick();
        assert_eq!(began.into_inner(), ["/usr", "/etc", "/var"].map(PathBuf::from));
    }
    #[test]
    fn what_has_not_come_is_not_forgotten() {
        let o = |app: &str, ws, folder: &str| Open {
            app: app.into(),
            ws,
            command: vec![],
            folder: folder.into(),
            pid: 0,
            keep: None,
            who: 0,
        };
        let all = [o("ghostty", 0, "/a"), o("ghostty", 0, "/b"), o("ghostty", 1, "/a"), o("firefox", 2, "/")];
        assert_eq!(missing(&all, &[o("Ghostty", 0, "/b"), o("firefox", 0, "/")]), [all[0].clone(), all[2].clone()]);
        assert!(missing(&all, &all).is_empty());
        // Two of one program in one place, each its own process: the one that stayed is not the one that closed.
        let two = [Open { pid: 7, ..o("pane", 0, "/") }, Open { pid: 8, ..o("pane", 0, "/") }];
        assert_eq!(missing(&two, &two[1..]), two[..1]);
        // And by its number, wherever it is now and whatever else is there.
        let numbered = [Open { who: 1, ..o("pane", 0, "/") }, Open { who: 2, ..o("pane", 0, "/") }];
        assert_eq!(
            missing(&numbered, &[Open { who: 2, ..o("pane", 3, "/tmp") }, Open { who: 9, ..o("pane", 0, "/") }]),
            numbered[..1]
        );
        assert_eq!(missing(&all, &[]), all);
        // A new window only stands in for one of the same program.
        assert_eq!(missing(&all[..1], &[o("foot", 0, "/a")]), all[..1]);
    }
    #[test]
    fn one_on_its_way_that_appears_late_is_opened_once() {
        let o = |who, folder: &str| Open {
            app: "pane".into(),
            ws: 0,
            command: vec![],
            folder: folder.into(),
            pid: 0,
            keep: None,
            who,
        };
        let mut open = vec![o(1, "/"), o(2, "/"), o(0, "/")];
        later(&mut open, vec![o(2, "/new"), o(5, "/"), o(0, "/")]);
        assert_eq!(open, [o(1, "/"), o(0, "/"), o(2, "/new"), o(5, "/"), o(0, "/")]);
    }
    /// Three of one program are asked for at once and appear in reverse order, one of them opens a
    /// second window before the last is there, and one was started by another process.
    #[test]
    fn each_window_is_told_by_its_process() {
        let me = std::process::id() as i32;
        let o = |who| Open {
            app: "pane".into(),
            ws: 0,
            command: vec!["pane".into()],
            folder: "/".into(),
            pid: 0,
            keep: None,
            who,
        };
        let (asked, turns) = (std::cell::RefCell::new(vec![]), std::cell::Cell::new(0));
        // The second is this process, whose parent was started; the others have made-up numbers.
        let pids = [4_000_001, parent(me).unwrap(), 4_000_003];
        let start = |o: &Open| {
            asked.borrow_mut().push(o.who);
            Some(pids[o.who as usize - 1])
        };
        let windows = || {
            turns.set(turns.get() + 1);
            let named = |id: &str, pid| Win { id: id.into(), app: "pane".into(), pid, ..Win::default() };
            [named("c", pids[2]), named("c2", pids[2]), named("b", me), named("a", pids[0])][..(turns.get() - 1).min(4)]
                .to_vec()
        };
        let got = std::cell::RefCell::new(vec![]);
        let n = bring(
            (1..=3).map(o).collect(),
            None,
            Duration::from_millis(100),
            &windows,
            &start,
            &|_| usize::MAX,
            &|_| false,
            &|news, _| got.borrow_mut().extend(news.iter().map(|(w, who)| (w.id.clone(), *who))),
            &|_| false,
            &|| (),
            &AtomicBool::new(false),
        );
        assert_eq!((n, asked.into_inner()), (3, vec![1, 2, 3]));
        assert_eq!(got.into_inner(), [("c".to_string(), 3), ("c2".into(), 0), ("b".into(), 2), ("a".into(), 1)]);
    }
    /// Two terminals, of which the first is so slow that the second is asked for, and appears, before it.
    /// `pids`: their processes; `kept`: what ran in them tells which has a window.
    fn a_slow_first_terminal(app: &str, pids: [i32; 2], kept: bool) -> Vec<(String, u64)> {
        let keep = |who| kept.then(|| Seat { id: format!("k{who}"), ..Seat::default() });
        let o = |who| Open {
            app: app.into(),
            ws: who as usize,
            command: vec![app.into(), "--x".into()],
            folder: "/".into(),
            pid: 0,
            keep: keep(who),
            who,
        };
        let second = std::cell::Cell::new(None::<Instant>);
        let there = |ms: u64| second.get().is_some_and(|t| t.elapsed() > Duration::from_millis(ms));
        let start = |o: &Open| {
            if o.who == 2 {
                second.set(Some(Instant::now()))
            }
            Some(4_000_000 + o.who as i32)
        };
        let windows = || {
            let w = |id: &str, pid| Win { id: id.into(), app: app.into(), pid, ..Win::default() };
            [(60, w("first", pids[0])), (10, w("second", pids[1]))]
                .into_iter()
                .filter(|(ms, _)| there(*ms))
                .map(|(_, w)| w)
                .collect()
        };
        // Its program is there a moment after its window.
        let took = |o: &Open| kept && there(if o.who == 1 { 80 } else { 40 });
        let got = std::cell::RefCell::new(vec![]);
        let n = bring(
            vec![o(1), o(2)],
            None,
            Duration::from_millis(100),
            &windows,
            &start,
            &|_| usize::MAX,
            &took,
            &|news, _| got.borrow_mut().extend(news.iter().map(|(w, who)| (w.id.clone(), *who))),
            &|_| false,
            &|| (),
            &AtomicBool::new(false),
        );
        assert_eq!(n, 2);
        let mut got = got.into_inner();
        got.sort();
        got
    }
    #[test]
    fn a_slow_terminal_keeps_its_own_number() {
        let right = [("first".to_string(), 1), ("second".into(), 2)];
        assert_eq!(a_slow_first_terminal("foot", [4_000_001, 4_000_002], false), right, "each its own process");
        assert_eq!(
            a_slow_first_terminal("com.mitchellh.ghostty", [7, 7], true),
            right,
            "one process, but each has its keeper"
        );
    }
    #[test]
    fn no_terminal_is_lost_on_the_way() {
        assert_eq!(with_ghostty(Duration::ZERO, 0), 3);
        assert_eq!(with_ghostty(Duration::from_millis(250), 0), 3, "the first one is slow");
        assert_eq!(with_ghostty(Duration::ZERO, 2), 3, "one is not heard");
    }
    /// Neither a terminal nor another program that cannot be started takes a window from the rest, or time.
    #[test]
    fn one_that_does_not_start_holds_up_nobody() {
        let o = |who, app: &str| Open {
            app: app.into(),
            ws: 0,
            command: vec![app.into(), "--x".into()],
            folder: "/".into(),
            pid: 0,
            keep: app.contains("ghostty").then(|| Seat { id: format!("k{who}"), ..Seat::default() }),
            who,
        };
        let term = "com.mitchellh.ghostty";
        let (wins, got) = (std::cell::RefCell::new(vec![]), std::cell::RefCell::new(vec![]));
        let start = |o: &Open| {
            // The first and the last of the terminals, and one of the others.
            if [1, 4, 5].contains(&o.who) {
                return None;
            }
            let pid = if o.app == term { 7 } else { 4_000_000 + o.who as i32 };
            wins.borrow_mut().push(Win { id: o.who.to_string(), app: o.app.clone(), pid, ..Win::default() });
            Some(pid)
        };
        let (soon, since) = (Duration::from_millis(1000), Instant::now());
        let n = bring(
            vec![o(1, term), o(2, term), o(3, term), o(4, term), o(5, "gone"), o(6, "pane")],
            None,
            soon,
            &|| wins.borrow().clone(),
            &start,
            &|_| usize::MAX,
            &|_| false,
            &|news, _| got.borrow_mut().extend(news.iter().map(|(w, who)| (w.id.clone(), *who))),
            &|_| false,
            &|| (),
            &AtomicBool::new(false),
        );
        assert!(since.elapsed() < soon, "it waited for one that was never started");
        let mut got = got.into_inner();
        got.sort();
        assert_eq!((n, got), (3, vec![("2".to_string(), 2), ("3".into(), 3), ("6".into(), 6)]));
    }
    /// While the terminals in sight are empty no other is asked for, and all of them are afterwards.
    #[test]
    fn those_out_of_sight_wait_until_the_ones_in_sight_are_drawn() {
        let o = |who| Open {
            app: "com.mitchellh.ghostty".into(),
            ws: 0,
            command: vec!["ghostty".into(), "--x".into()],
            folder: "/".into(),
            pid: 0,
            keep: Some(Seat { id: format!("k{who}"), ..Seat::default() }),
            who,
        };
        let (wins, asked) = (std::cell::RefCell::new(vec![]), std::cell::RefCell::new(vec![]));
        let start = |o: &Open| {
            asked.borrow_mut().push((o.who, Instant::now()));
            wins.borrow_mut().push(Win { id: o.who.to_string(), app: o.app.clone(), pid: 7, ..Win::default() });
            Some(7)
        };
        let (long, came) = (Duration::from_millis(150), std::cell::Cell::new(None::<Instant>));
        let n = bring(
            vec![o(1), o(2), o(3), o(4)],
            None,
            Duration::from_millis(1000),
            &|| wins.borrow().clone(),
            &start,
            &|_| usize::MAX,
            &|_| false,
            &|news, _| news.iter().filter(|(_, who)| *who == 2).for_each(|_| came.set(Some(Instant::now()))),
            &|who| who > 2 && came.get().is_none_or(|t| t.elapsed() < long),
            &|| (),
            &AtomicBool::new(false),
        );
        let asked = asked.into_inner();
        assert_eq!((n, asked.iter().map(|a| a.0).collect::<Vec<_>>()), (4, vec![1, 2, 3, 4]));
        assert!(asked[2].1 - came.get().unwrap() >= long, "the third came too soon");
    }
    /// Two in a row are started and never appear. Those behind them are opened all the same.
    #[test]
    fn those_behind_one_that_never_appears_are_opened() {
        let o = |who| Open {
            app: "com.mitchellh.ghostty".into(),
            ws: 0,
            command: vec!["ghostty".into(), "--x".into()],
            folder: "/".into(),
            pid: 0,
            keep: Some(Seat { id: format!("k{who}"), ..Seat::default() }),
            who,
        };
        let never = |o: &Open| [2, 3].contains(&o.who);
        let (wins, got) = (std::cell::RefCell::new(vec![]), std::cell::RefCell::new(vec![]));
        let start = |o: &Open| {
            if !never(o) {
                let w = Win { id: o.who.to_string(), app: o.app.clone(), pid: 7, ..Win::default() };
                wins.borrow_mut().push(w);
            }
            // Who asks is another process than the Ghostty that opens it.
            Some(4_000_000 + o.who as i32)
        };
        let n = bring(
            (1..=5).map(o).collect(),
            None,
            Duration::from_millis(100),
            &|| wins.borrow().clone(),
            &start,
            &|_| usize::MAX,
            &|o| wins.borrow().iter().any(|w| w.id == o.who.to_string()),
            &|news, _| got.borrow_mut().extend(news.iter().map(|(w, who)| (w.id.clone(), *who))),
            &|_| false,
            &|| (),
            &AtomicBool::new(false),
        );
        assert_eq!((n, got.into_inner()), (3, vec![("1".to_string(), 1), ("4".into(), 4), ("5".into(), 5)]));
    }
    /// The others wait for the window you were in, but not for ever.
    #[test]
    fn the_window_you_were_in_comes_first() {
        let o = |who: u64| Open {
            app: if who == 1 { "com.mitchellh.ghostty" } else { "pane" }.into(),
            ws: 0,
            command: vec!["x".into()],
            folder: "/".into(),
            pid: 0,
            keep: None,
            who,
        };
        for comes in [true, false] {
            let (began, asked) = (Instant::now(), std::cell::RefCell::new(vec![]));
            let windows = || {
                let all = asked.borrow();
                let there = |a: &&(u64, Duration)| a.0 != 1 || comes && began.elapsed() > Duration::from_millis(60);
                all.iter()
                    .filter(there)
                    .map(|a| win(if a.0 == 1 { "com.mitchellh.ghostty" } else { "pane" }, 4_000_000 + a.0 as i32, 0))
                    .collect()
            };
            let start = |o: &Open| {
                asked.borrow_mut().push((o.who, began.elapsed()));
                Some(4_000_000 + o.who as i32)
            };
            let soon = Duration::from_millis(300);
            let no = AtomicBool::new(false);
            bring(
                vec![o(1), o(2)],
                Some(1),
                soon,
                &windows,
                &start,
                &|_| usize::MAX,
                &|_| false,
                &|_, _| (),
                &|_| false,
                &|| (),
                &no,
            );
            let asked = asked.into_inner();
            assert_eq!(asked[1].0, 2);
            assert!(asked[1].1 >= if comes { Duration::from_millis(60) } else { patience(ALONE) });
            assert!(!comes || asked[1].1 < patience(ALONE));
        }
    }
    #[test]
    fn the_timeline_is_told_once_what_was_waited_for() {
        let mut a = Awaited { used: Some(1), ..Awaited::default() };
        assert_eq!((a.asks(1), a.came([].into_iter())), (None, None));
        assert_eq!((a.asks(2), a.asks(3)), (Some("others asked for"), None));
        assert_eq!(a.came([2, 0].into_iter()), None);
        assert_eq!(a.came([3, 1].into_iter()), Some("your window back"));
        assert_eq!(a.came([1].into_iter()), None);
        let mut none = Awaited::default();
        assert_eq!((none.asks(2), none.came([2, 0].into_iter())), (None, None), "nobody waits for one");
    }
    /// One that was started for one program (`-e`) is there, and opens no window for another.
    #[test]
    fn no_window_is_asked_of_a_ghostty_of_its_own() {
        let o = |end: &str| Open {
            app: "com.mitchellh.ghostty".into(),
            ws: 0,
            command: vec!["ghostty".into(), end.into()],
            folder: "/".into(),
            pid: 0,
            keep: None,
            who: 0,
        };
        let asked = std::cell::RefCell::new(vec![]);
        let windows = || (1..=asked.borrow().len()).map(|n| win("com.mitchellh.ghostty", n as i32, 0)).collect();
        let start = |o: &Open| {
            asked.borrow_mut().push(o.command[1].clone());
            Some(1)
        };
        assert_eq!(
            bring(
                ["-e", "--x", "--x"].map(o).to_vec(),
                None,
                Duration::from_millis(100),
                &windows,
                &start,
                &|_| usize::MAX,
                &|_| false,
                &|_, _| (),
                &|_| false,
                &|| (),
                &AtomicBool::new(false)
            ),
            3
        );
        assert_eq!(asked.into_inner(), ["-e", "--x", "+new-window"]);
    }
}
