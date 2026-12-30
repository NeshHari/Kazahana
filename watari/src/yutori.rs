//! Yutori (ゆとり, room to spare): how much of it this machine has, for all who keep something
//! ready. `watari run` watches it for as long as the session lasts and says it in one file,
//! $XDG_RUNTIME_DIR/watari/yutori, written anew only when something is different:
//!
//!     {"room":"ample|usual|tight|none","work":"free|little|none","power":"mains|battery|low","full":false,"why":"..."}
//!
//! `room` is memory, `work` the processors, for what is done ahead only. Memory is judged by the
//! share of it that is free and by whether programs wait for it, the processors by what others
//! than the desktop itself do with them. Who does not find the file, or cannot read it, does as
//! if there were none of this. If Watari crashes, the file goes too (first.rs, begin).
//!
//! While an island starts, nothing is taken from it: it writes started-<display> beside that file
//! once its first opening is ready, and until then no step down is said, unless memory really runs out.
//!
//! The kernel wakes us when programs have to wait (/proc/pressure), the desktop when its windows
//! change; else we look every ten seconds. WATARI_PROC is a folder in place of /proc and /sys
//! (meminfo, stat, pressure/memory, pressure/cpu, class/power_supply), for the checks: there we
//! look twice a second, and time goes ten times as fast. What the desktop's own programs take is
//! read from /proc there as well.

use crate::util::*;
use crate::wm::ALL;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::ffi::CString;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;
use std::{fs, io, thread};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Room {
    None,
    Tight,
    #[default]
    Usual,
    Ample,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Work {
    None,
    Little,
    #[default]
    Free,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Power {
    #[default]
    Mains,
    Battery,
    Low,
}
use Power::*;

/// What a look at the machine finds. Memory in MB, shares in percent.
#[derive(Clone, Debug, Default)]
struct Seen {
    total: u64,
    free: u64,
    /// How long some programs, and how long all of them, waited for memory.
    waits: (f64, f64),
    busy: Busy,
    power: Power,
    full: bool,
    /// The island is not ready yet, or was not when some of these numbers were taken.
    starting: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Busy {
    /// How long some programs waited for a processor, as far as that is others' work.
    Waits(f64),
    /// Where the kernel does not say that: how much of the processors others use.
    Share(f64),
}
impl Default for Busy {
    fn default() -> Busy {
        Busy::Waits(0.0)
    }
}

/// How much is free where it is tight, and where there is none left: a share of what the machine
/// has, and no more than a large one needs. Below the first number it is one step less. Only from
/// the second on it is one more: what the others give back or make again (some 250 MB) lies
/// between, and moves nobody.
fn tight(total: u64) -> (u64, u64) {
    let low = (total * 15 / 100).min(1536);
    (low, low + 400)
}
fn none(total: u64) -> (u64, u64) {
    let low = (total * 7 / 100).min(614);
    (low, low + 300)
}
const AMPLE: (u64, u64) = (5120, 5620);
/// 12 GB as the kernel counts them, which keeps some for itself.
const LARGE: u64 = 11_000;
/// Waiting for memory: from the first on it is short, below the second no more.
const WAITS: (f64, f64) = (10.0, 2.0);
/// Seconds of calm before one step more, and the most it becomes for a machine that swings.
const CALM: f64 = 60.0;
const LONGEST: f64 = 960.0;
/// A step down so soon after one up is a swing.
const SOON: f64 = 600.0;
/// The same for the processors, which are quicker to come and go.
const QUIET: f64 = 20.0;

/// An island that has not said by then that it is ready keeps nobody waiting any longer.
const START: f64 = 30.0;

/// Memory really runs out: that does not wait for a start. Waiting alone is no sign of it, as
/// everything is read from the disk then.
fn emergency(s: &Seen) -> bool {
    s.free < none(s.total).0
}
/// With half of it free, a program that waits for memory has a limit of its own.
fn scarce(s: &Seen) -> bool {
    s.free < AMPLE.0.min(s.total / 2)
}
fn room(s: &Seen, up: bool) -> Room {
    let from = |limit: (u64, u64)| s.free >= if up { limit.1 } else { limit.0 };
    let waits = |w: f64| scarce(s) && w >= if up { WAITS.1 } else { WAITS.0 };
    if !from(none(s.total)) || waits(s.waits.1) {
        Room::None
    } else if !from(tight(s.total)) || waits(s.waits.0) {
        Room::Tight
    } else if from(AMPLE) && s.total >= LARGE {
        Room::Ample
    } else {
        Room::Usual
    }
}
fn work(b: Busy, up: bool) -> Work {
    let (n, little, none) = match (b, up) {
        (Busy::Waits(n), false) => (n, 10.0, 40.0),
        (Busy::Waits(n), true) => (n, 5.0, 20.0),
        (Busy::Share(n), false) => (n, 60.0, 85.0),
        (Busy::Share(n), true) => (n, 45.0, 70.0),
    };
    if n >= none {
        Work::None
    } else if n >= little {
        Work::Little
    } else {
        Work::Free
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Said {
    room: Room,
    work: Work,
    power: Power,
    full: bool,
    why: String,
}

#[derive(Debug, Default)]
struct Brain {
    room: Room,
    quick: Work,
    begun: bool,
    /// Since when there is room for one step more, and how long that has to be so.
    calm: Option<f64>,
    wait: f64,
    up: Option<f64>,
    quiet: Option<f64>,
}
impl Brain {
    /// What there is to be said after this look, at `now` in seconds.
    fn look(&mut self, s: &Seen, now: f64) -> Said {
        let (down, up) = (room(s, false), room(s, true));
        let spared = s.starting && !emergency(s);
        if !self.begun {
            (self.begun, self.room, self.quick, self.wait) = (true, down, work(s.busy, false), CALM);
            if spared {
                self.room = down.max(Room::Usual);
            }
            if s.starting {
                self.quick = Work::Free;
            }
        }
        if spared {
            self.calm = None;
        } else if down < self.room {
            if let Some(at) = self.up.take() {
                self.wait = if now - at < SOON { (self.wait * 2.0).min(LONGEST) } else { CALM };
            }
            (self.room, self.calm) = (down, None);
        } else if up > self.room {
            let next = match self.room {
                Room::None => none(s.total),
                Room::Tight => tight(s.total),
                _ => AMPLE,
            };
            // Far from the limit nothing swings: a large program has ended.
            let wait = if s.free >= 2 * next.1 { CALM } else { self.wait };
            if now - *self.calm.get_or_insert(now) >= wait {
                self.room = match self.room {
                    Room::None => Room::Tight,
                    Room::Tight => Room::Usual,
                    _ => Room::Ample,
                };
                (self.up, self.calm) = (Some(now), Some(now));
            }
        } else {
            self.calm = None;
        }
        let (down, up) = (work(s.busy, false), work(s.busy, true));
        if s.starting {
            self.quiet = None;
        } else if down < self.quick {
            (self.quick, self.quiet) = (down, None);
        } else if up > self.quick {
            if now - *self.quiet.get_or_insert(now) >= QUIET {
                (self.quick, self.quiet) = (up, None);
            }
        } else {
            self.quiet = None;
        }
        let mut why = vec![];
        let gb = |mb: u64| format!("{:.1}", mb as f64 / 1024.0);
        if scarce(s) && s.waits.0 >= WAITS.0 {
            why.push("programs wait for memory".to_string());
        }
        why.push(format!("{} of {} GB are free", gb(s.free), gb(s.total)));
        if s.starting {
            why.push("the desktop is starting".into());
        }
        let mut most = self.quick;
        for (so, limit, word) in [
            (self.quick < Work::Free, self.quick, "the processors are busy"),
            (s.power == Battery, Work::Little, "it runs on battery"),
            (s.power == Low, Work::None, "the battery is low"),
            (s.full, Work::None, "a window has the whole screen"),
        ] {
            if so {
                most = most.min(limit);
                why.push(word.into());
            }
        }
        Said { room: self.room, work: most, power: s.power, full: s.full, why: why.join(", ") }
    }
}
impl Said {
    fn line(&self) -> String {
        let word = |w: String| w.to_lowercase();
        json!({"room": word(format!("{:?}", self.room)), "work": word(format!("{:?}", self.work)), "power": word(format!("{:?}", self.power)), "full": self.full, "why": self.why}).to_string()
    }
    /// The reason alone is no news.
    fn same(&self, o: &Said) -> bool {
        (self.room, self.work, self.power, self.full) == (o.room, o.work, o.power, o.full)
    }
}

// ------------------------------------------------------- what the files say ---

/// All and free, in MB.
fn memory(text: &str) -> Option<(u64, u64)> {
    let of = |name: &str| {
        text.lines().find_map(|l| l.strip_prefix(name)?.trim().strip_suffix("kB")?.trim().parse::<u64>().ok())
    };
    Some((of("MemTotal:")? / 1024, of("MemAvailable:")? / 1024))
}
/// How long some, and how long all, waited in the last ten seconds, in percent.
fn pressure(text: &str) -> Option<(f64, f64)> {
    let of = |name: &str| {
        text.lines()
            .find(|l| l.starts_with(name))?
            .split_whitespace()
            .find_map(|w| w.strip_prefix("avg10=")?.parse::<f64>().ok())
    };
    Some((of("some")?, of("full").unwrap_or(0.0)))
}
/// Of the processors' time so far: what was used, and all of it.
fn spent(text: &str) -> Option<(u64, u64)> {
    let all: Vec<u64> =
        text.lines().next()?.strip_prefix("cpu ")?.split_whitespace().take(8).map_while(|n| n.parse().ok()).collect();
    let sum: u64 = all.iter().sum();
    // What has a low priority steps aside, and is not in anybody's way.
    (all.len() >= 5).then(|| (sum - all[1] - all[3] - all[4], sum))
}
/// Of one process, by its stat: its name, when it began, and its processor time so far.
fn process(text: &str) -> Option<(&str, u64, u64)> {
    let (name, rest) = text.split_once('(')?.1.rsplit_once(')')?;
    let of: Vec<&str> = rest.split_whitespace().collect();
    let n = |i: usize| of.get(i)?.parse::<u64>().ok();
    // What has a low priority is not in the sum either (spent).
    let low = of.get(16)?.parse::<i64>().ok()? > 0;
    Some((name, n(19)?, if low { 0 } else { n(11)? + n(12)? }))
}
/// The desktop itself: whoever draws it, and what belongs to it. The kernel keeps 15 letters of a
/// name, and Nix puts a dot before the program behind a wrapper.
fn ours(name: &str) -> bool {
    let name = name.trim_start_matches('.');
    name == "qs"
        || ["quickshell", "minato", "xmonad", "niri", "Hyprland", "watari", "utakata"]
            .iter()
            .any(|n| name.starts_with(n))
}
/// The part of the used processor time that is others' work, from 0 to 1.
fn others(used: u64, own: u64) -> f64 {
    if used == 0 { 0.0 } else { used.saturating_sub(own) as f64 / used as f64 }
}
/// The desktop's own processes: when each began, and what it had used at the last look.
#[derive(Default)]
struct Own {
    known: HashMap<u32, (u64, u64)>,
    /// When the last look was, in the kernel's hundredths since it started, and how many looks
    /// ago all processes were gone through.
    at: u64,
    since: u32,
}
impl Own {
    fn read(pid: u32) -> Option<(bool, u64, u64)> {
        let text = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        process(&text).map(|(name, began, used)| (ours(name), began, used))
    }
    /// What they used since the last look. New ones are looked for where it matters (`busy`),
    /// where one has gone, and once in a while.
    fn spent(&mut self, busy: bool) -> u64 {
        let (mut sum, before) = (0, self.known.len());
        self.known.retain(|&pid, last| match Own::read(pid) {
            Some((true, began, used)) if began == last.0 => {
                sum += used.saturating_sub(last.1);
                last.1 = used;
                true
            }
            _ => false,
        });
        self.since += 1;
        if busy || self.known.len() < before || before == 0 || self.since >= 6 {
            self.since = 0;
            for pid in fs::read_dir("/proc")
                .into_iter()
                .flatten()
                .flatten()
                .filter_map(|e| e.file_name().to_str()?.parse().ok())
            {
                if !self.known.contains_key(&pid)
                    && let Some((true, began, used)) = Own::read(pid)
                {
                    self.known.insert(pid, (began, used));
                    // All that one did that was not there at the last look falls into this one.
                    if began >= self.at {
                        sum += used;
                    }
                }
            }
        }
        let up = fs::read_to_string("/proc/uptime").ok().and_then(|t| t.split_whitespace().next()?.parse::<f64>().ok());
        self.at = up.map_or(u64::MAX, |s| (s * 100.0) as u64);
        sum
    }
}
/// Mains where there is no battery, or nobody can say.
fn power(supplies: &Path) -> Power {
    // What all batteries hold together: of two, one may be empty while the other is full.
    let (mut drains, mut all) = (false, Vec::new());
    for dir in fs::read_dir(supplies).into_iter().flatten().flatten().map(|e| e.path()) {
        let of = |name: &str| fs::read_to_string(dir.join(name)).map(|t| t.trim().to_string()).unwrap_or_default();
        // The battery of a mouse is not ours.
        if of("scope") == "Device" {
            continue;
        }
        if of("type") != "Battery" {
            if of("online") == "1" {
                return Mains;
            }
        } else {
            drains |= of("status") == "Discharging";
            let n = |name: &str| of(name).parse::<f64>().ok().filter(|n| *n > 0.0);
            let size = n("energy_full").or(n("charge_full")).unwrap_or(1.0);
            all.push((of("capacity").parse().unwrap_or(100.0f64).clamp(0.0, 100.0), size));
        }
    }
    let size: f64 = all.iter().map(|(_, size)| size).sum();
    match all.iter().map(|(part, of)| part * of).sum::<f64>() / size {
        _ if !drains => Mains,
        part if part <= 20.5 => Low,
        _ => Battery,
    }
}
/// Whether a window has a whole screen for itself, by what the desktop says is on it.
fn covered(desk: &Value) -> bool {
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    list(&desk["screens"]).iter().any(|s| {
        let wins = s["ws"].as_u64().map(|i| list(&desk["ws"][i as usize]["wins"])).unwrap_or_default();
        let n = |v: &Value, k: &str| v[k].as_f64().unwrap_or(f64::NAN);
        // xmonad only says where it is.
        let whole = |w: &Value| {
            w["full"] == true
                || n(w, "x") <= n(s, "x")
                    && n(w, "y") <= n(s, "y")
                    && n(w, "x") + n(w, "w") >= n(s, "x") + n(s, "w")
                    && n(w, "y") + n(w, "h") >= n(s, "y") + n(s, "h")
        };
        // One that is scrolled away or lies behind is not seen; under a small one that floats, it is.
        let small = wins.iter().any(|w| w["front"] == true && w["float"] == true && !whole(w));
        // Another desktop, live, is no film.
        let ours = |w: &Value| ALL.iter().any(|d| w["app"] == d.window());
        wins.iter().any(|w| whole(w) && w["min"] != true && !ours(w) && (small || w["front"] == true))
    })
}

/// What the kernel's average of ten seconds still holds of `before`, taken so many seconds ago, does not count.
fn since(n: f64, before: f64, seconds: f64) -> f64 {
    (n - before * (-seconds / 10.0).exp()).max(0.0)
}
/// Since when no island has said that it is ready.
#[derive(Default)]
struct Start {
    missing: Option<f64>,
    turn: u32,
}
impl Start {
    /// How many seconds longer it counts as starting. `turn` is another one for each desktop.
    fn left(&mut self, ready: bool, turn: u32, now: f64) -> f64 {
        if ready || turn != self.turn {
            (self.missing, self.turn) = (None, turn);
        }
        if ready { 0.0 } else { (START - (now - *self.missing.get_or_insert(now))).max(0.0) }
    }
}

// ------------------------------------------------------------------ looking ---

/// Where the desktop of now says what is on it, and who hears of it.
static DESK: Mutex<Option<PathBuf>> = Mutex::new(None);
/// The display of the desktop of now, and how many there were.
static DISPLAY: Mutex<(String, u32)> = Mutex::new((String::new(), 0));
static STARTING: AtomicBool = AtomicBool::new(true);
static HEARS: OnceLock<OwnedFd> = OnceLock::new();
/// Another desktop is there.
pub fn on(desk: PathBuf, display: &str) {
    // The island says beside our own file that it is ready, wherever the desktop has its own.
    for dir in desk.parent().into_iter().chain([own().as_path()]) {
        if let (Some(fd), Ok(dir)) = (HEARS.get(), CString::new(dir.as_os_str().as_encoded_bytes())) {
            unsafe { libc::inotify_add_watch(fd.as_raw_fd(), dir.as_ptr(), libc::IN_MOVED_TO | libc::IN_CLOSE_WRITE) };
        }
    }
    let mut of = DISPLAY.lock().unwrap_or_else(|e| e.into_inner());
    *of = (display.into(), of.1 + 1);
    drop(of);
    *DESK.lock().unwrap_or_else(|e| e.into_inner()) = Some(desk);
}
fn ready(display: &str) -> PathBuf {
    own().join(format!("started-{display}"))
}
/// An island is about to start there: what the one before it said is over.
pub fn starts(display: &str) {
    let _ = fs::remove_file(ready(display));
}
/// Returns once the first start is over. For what Watari does by itself and nobody waits for.
pub fn after_the_start() {
    while STARTING.load(Relaxed) {
        thread::sleep(std::time::Duration::from_secs(1));
    }
}
pub fn file() -> PathBuf {
    own().join("yutori")
}
/// Nobody watches any more.
pub fn end() {
    let _ = fs::remove_file(file());
}
/// Beside the session, to its end.
pub fn begin() {
    end();
    if let Ok(fd) = owned(unsafe { libc::inotify_init1(libc::IN_CLOEXEC | libc::IN_NONBLOCK) }) {
        let _ = HEARS.set(fd);
    }
    thread::spawn(watch);
}
fn owned(fd: i32) -> io::Result<OwnedFd> {
    if fd < 0 { Err(io::Error::last_os_error()) } else { Ok(unsafe { OwnedFd::from_raw_fd(fd) }) }
}
/// The kernel says when programs waited so many of two seconds; one who is not root may ask for
/// no shorter time. None where it cannot.
fn trigger(what: &str, line: &str) -> Option<fs::File> {
    use std::io::Write;
    let mut f = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(format!("/proc/pressure/{what}"))
        .ok()?;
    f.write_all(format!("{line}\0").as_bytes()).ok()?;
    Some(f)
}
/// The kernel's word that something is plugged in or out.
fn plugs() -> io::Result<OwnedFd> {
    let fd = owned(unsafe {
        libc::socket(
            libc::AF_NETLINK,
            libc::SOCK_DGRAM | libc::SOCK_CLOEXEC | libc::SOCK_NONBLOCK,
            libc::NETLINK_KOBJECT_UEVENT,
        )
    })?;
    let mut to: libc::sockaddr_nl = unsafe { std::mem::zeroed() };
    (to.nl_family, to.nl_groups) = (libc::AF_NETLINK as _, 1);
    match unsafe { libc::bind(fd.as_raw_fd(), &to as *const _ as *const _, size_of_val(&to) as _) } {
        0 => Ok(fd),
        _ => Err(io::Error::last_os_error()),
    }
}
/// All that is to be read there now, and whether the word is in it.
fn drain(fd: i32, word: &[u8]) -> bool {
    let (mut part, mut there) = ([0u8; 4096], false);
    loop {
        let n = unsafe { libc::read(fd, part.as_mut_ptr() as *mut _, part.len()) };
        if n <= 0 {
            return there;
        }
        there |= !word.is_empty() && part[..n as usize].windows(word.len()).any(|w| w == word);
    }
}

fn watch() {
    let own_files = var("WATARI_PROC").map(PathBuf::from);
    let real = own_files.is_none();
    let (proc_, sys) = own_files.map_or(("/proc".into(), "/sys".into()), |d| (d.clone(), d));
    let read = |name: &str| fs::read_to_string(proc_.join(name)).unwrap_or_default();
    let (tick, fast) = if real { (10_000, 1.0) } else { (500, 10.0) };
    // Short of memory: some, all. Of processors: some, much.
    let triggers = [
        ("memory", "some 200000 2000000"),
        ("memory", "full 200000 2000000"),
        ("cpu", "some 400000 2000000"),
        ("cpu", "some 1000000 2000000"),
    ]
    .map(|(what, line)| trigger(what, line).filter(|_| real));
    let plugs = plugs().ok().filter(|_| real);
    let (mut brain, mut said, began) = (Brain::default(), None::<Said>, Instant::now());
    let (mut before, mut last_free) = (None, 0);
    // By the last whole look: how much of the processors is in use, and how much of that is
    // others' work.
    let (mut own, mut share, mut of_others) = (Own { at: u64::MAX, ..Own::default() }, 0.0, 1.0);
    let (mut supply, mut asked) = (Mains, None::<Instant>);
    let (mut desk_of, mut full) = (None, false);
    let mut fired = [false; 4];
    // What the averages said when the start was over, and when that was.
    let (mut start, mut was, mut rest, mut over) = (Start::default(), true, (0.0, 0.0, 0.0), None::<Instant>);
    loop {
        // It asks somebody else to, and does not wait for it.
        crate::first::sort();
        let now = Instant::now();
        let (display, turn) = DISPLAY.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let left =
            start.left(!display.is_empty() && ready(&display).exists(), turn, began.elapsed().as_secs_f64() * fast);
        let starting = left > 0.0;
        let ended = was && !starting;
        was = starting;
        STARTING.store(starting, Relaxed);
        if ended {
            // From here on everything is counted anew.
            fall(&triggers, [true; 4], &[], 0);
            (before, fired) = (None, [false; 4]);
        }
        if asked.is_none_or(|at| at.elapsed().as_millis() >= 6 * tick as u128) {
            (supply, asked) = (power(&sys.join("class/power_supply")), Some(now));
        }
        // Read only if it may be another one than last time.
        let desk = DESK.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let stamp = desk.as_ref().and_then(|d| fs::metadata(d).ok()?.modified().ok());
        if stamp != desk_of {
            full = desk.and_then(|d| serde_json::from_slice(&fs::read(d).ok()?).ok()).is_some_and(|d| covered(&d));
            desk_of = stamp;
        }
        let (mut free, mut short) = (0, false);
        if let Some((total, there)) = memory(&read("meminfo")) {
            free = there;
            let mut waits = pressure(&read("pressure/memory")).unwrap_or_default();
            let mut queue = pressure(&read("pressure/cpu")).map(|(n, _)| n);
            if ended {
                (rest, over) = ((waits.0, waits.1, queue.unwrap_or(0.0)), Some(now));
            }
            let ago = over.map_or(f64::INFINITY, |at| at.elapsed().as_secs_f64() * fast);
            waits = (since(waits.0, rest.0, ago), since(waits.1, rest.1, ago));
            queue = queue.map(|n| since(n, rest.2, ago));
            let at_least = |n: &mut f64, so, least| {
                if so {
                    *n = f64::max(*n, least)
                }
            };
            at_least(&mut waits.0, fired[0] || fired[1], WAITS.0);
            at_least(&mut waits.1, fired[1], WAITS.0);
            // The first look after a start only says where to count from.
            let settles = over.is_some_and(|at| at.elapsed().as_millis() * 10 < tick as u128) || ended;
            // One who was woken early has seen too little of it to say anything new.
            if before.as_ref().is_none_or(|(at, _): &(Instant, _)| at.elapsed().as_millis() * 10 >= tick as u128) {
                let now = spent(&read("stat"));
                if let Some(((_, (a, b)), (c, d))) = before.take().zip(now) {
                    let used = c.saturating_sub(a);
                    share = 100.0 * used as f64 / d.saturating_sub(b).max(1) as f64;
                    of_others = others(used, own.spent(share >= 45.0));
                } else if now.is_some() {
                    own.spent(true);
                }
                before = now.map(|n| (Instant::now(), n));
            }
            let busy = match queue {
                Some(mut n) => {
                    at_least(&mut n, fired[2], 10.0);
                    at_least(&mut n, fired[3], 40.0);
                    Busy::Waits(n * of_others)
                }
                None => Busy::Share(share * of_others),
            };
            let seen = Seen { total, free, waits, busy, power: supply, full, starting: starting || settles };
            short = scarce(&seen);
            let new = brain.look(&seen, began.elapsed().as_secs_f64() * fast);
            if said.as_ref().is_none_or(|s| !s.same(&new)) {
                // What was told of the time before says nothing of the one that begins.
                fall(&triggers, [true; 4], &[], 0);
                match write(&file(), &format!("{}\n", new.line())) {
                    Ok(()) => said = Some(new),
                    Err(e) => crate::session::log(&format!("how much room there is cannot be said: {e}")),
                }
            }
        } else if said.take().is_some() {
            // Not known is not said.
            end();
        }
        // Who already knows that it is short need not be told again and again.
        let quick = brain.quick;
        let wanted = [
            !starting && short && brain.room > Room::Tight,
            short && brain.room > Room::None,
            !starting && quick > Work::Little,
            !starting && quick > Work::None,
        ];
        // Where it goes down fast, look again soon.
        let soon = if real && free < 2 * AMPLE.0 && free + 100 < last_free { 2000 } else { tick };
        last_free = free;
        let soon = if starting { soon.min((1000.0 * left / fast) as i32 + 1) } else { soon };
        let ears = [HEARS.get().map_or(-1, |f| f.as_raw_fd()), plugs.as_ref().map_or(-1, |f| f.as_raw_fd())];
        let told;
        (fired, told) = fall(&triggers, wanted, &ears, soon);
        if told[1] && drain(ears[1], b"SUBSYSTEM=power_supply") {
            asked = None;
        }
        if told[0] {
            // A title that changes all the time is looked at once a second, no more.
            let rest = 1000u128.saturating_sub(now.elapsed().as_millis()) as i32;
            if rest > 0 && real {
                let more = fall(&triggers, wanted, &[], rest).0;
                (0..4).for_each(|i| fired[i] |= more[i]);
            }
            drain(ears[0], b"");
            desk_of = None;
        }
    }
}
/// Waits for the kernel's word on what is wanted, for something to be read in one of the two
/// ears, or so many ms.
fn fall(triggers: &[Option<fs::File>; 4], wanted: [bool; 4], ears: &[i32], ms: i32) -> ([bool; 4], [bool; 2]) {
    let mut all: [libc::pollfd; 6] = std::array::from_fn(|i| {
        let (fd, events) = match i {
            0..=3 => (triggers[i].as_ref().filter(|_| wanted[i]).map_or(-1, |f| f.as_raw_fd()), libc::POLLPRI),
            _ => (ears.get(i - 4).copied().unwrap_or(-1), libc::POLLIN),
        };
        libc::pollfd { fd, events, revents: 0 }
    });
    if unsafe { libc::poll(all.as_mut_ptr(), 6, ms) } <= 0 {
        return Default::default();
    }
    if all.iter().any(|p| p.revents & (libc::POLLERR | libc::POLLNVAL) != 0) {
        // It would say so for ever.
        thread::sleep(std::time::Duration::from_millis(ms.max(0) as u64));
    }
    let so = |i: usize| all[i].revents & all[i].events != 0;
    (std::array::from_fn(so), std::array::from_fn(|i| so(i + 4)))
}

// ------------------------------------------------------------------ telling ---

/// What the others go by. None: nobody says it, and one does as if there were all.
pub fn now() -> Option<Value> {
    serde_json::from_str::<Value>(&fs::read_to_string(file()).ok()?).ok().filter(Value::is_object)
}
fn plain(v: &Value) -> String {
    let of =
        |k: &str, all: &[(&str, &'static str)]| all.iter().find(|(n, _)| v[k] == *n).map_or("not known", |(_, w)| w);
    let room = of(
        "room",
        &[
            ("ample", "plenty: everything is kept ready"),
            ("usual", "enough: what you use most is kept ready"),
            ("tight", "short: what nobody sees is given back"),
            ("none", "none left: all that can be made again is given back"),
        ],
    );
    let work = of("work", &[("free", "all of it"), ("little", "only what is likely soon"), ("none", "nothing")]);
    let power = of(
        "power",
        &[("mains", "from the mains"), ("battery", "from the battery"), ("low", "from a battery that is nearly empty")],
    );
    format!(
        "Memory: {room}\nDone ahead: {work}\nPower: {power}\nWhen this was last different: {}",
        v["why"].as_str().unwrap_or("not known")
    )
}
/// `watari yutori`
pub fn run(args: &[&str]) -> Result<(), String> {
    if !args.is_empty() {
        return Err(crate::commands::misused());
    }
    let v = now().ok_or("nothing is watched here: that begins with a session that \"watari run\" starts")?;
    println!("{}\nFirst at the processors: {}", plain(&v), crate::first::said());
    Ok(())
}
/// The line in `watari doctor`.
pub fn said() -> String {
    now().map_or("it is not watched here".into(), |v| {
        plain(&v).lines().next().unwrap_or("").trim_start_matches("Memory: ").into()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1024;
    fn eight(free: u64) -> Seen {
        Seen { total: 7800, free, ..Seen::default() }
    }
    #[test]
    fn every_step_of_the_room() {
        for (total, free, some, all, is) in [
            (15900, 9000, 0.0, 0.0, Room::Ample),
            (11500, 5120, 0.0, 0.0, Room::Ample),
            (15900, 5119, 0.0, 0.0, Room::Usual),
            (15900, 1536, 0.0, 0.0, Room::Usual),
            (15900, 1535, 0.0, 0.0, Room::Tight),
            (15900, 613, 0.0, 0.0, Room::None),
            (7800, 6000, 0.0, 0.0, Room::Usual),
            (7800, 1170, 9.9, 0.0, Room::Usual),
            (7800, 1169, 0.0, 0.0, Room::Tight),
            (7800, 545, 0.0, 0.0, Room::None),
            (7800, 3000, 10.0, 0.0, Room::Tight),
            (7800, 3000, 30.0, 10.0, Room::None),
            // A small machine with a gigabyte free is not short, unless programs wait for memory.
            (3800, 1000, 0.0, 0.0, Room::Usual),
            (3800, 1000, 10.0, 0.0, Room::Tight),
            (3800, 569, 0.0, 0.0, Room::Tight),
            (3800, 265, 0.0, 0.0, Room::None),
            (3800, 2000, 50.0, 50.0, Room::Usual),
            (15900, 9000, 50.0, 50.0, Room::Ample),
        ] {
            assert_eq!(
                room(&Seen { total, free, waits: (some, all), ..Seen::default() }, false),
                is,
                "{free} of {total}, {some} {all}"
            );
        }
    }
    #[test]
    fn every_step_of_the_work() {
        for (busy, power, full, is) in [
            (Busy::Waits(9.0), Mains, false, Work::Free),
            (Busy::Waits(10.0), Mains, false, Work::Little),
            (Busy::Waits(40.0), Mains, false, Work::None),
            (Busy::Share(59.0), Mains, false, Work::Free),
            (Busy::Share(60.0), Mains, false, Work::Little),
            (Busy::Share(85.0), Mains, false, Work::None),
            (Busy::Waits(0.0), Battery, false, Work::Little),
            (Busy::Waits(50.0), Battery, false, Work::None),
            (Busy::Waits(0.0), Low, false, Work::None),
            (Busy::Waits(0.0), Mains, true, Work::None),
        ] {
            assert_eq!(
                Brain::default().look(&Seen { busy, power, full, ..eight(4000) }, 0.0).work,
                is,
                "{busy:?} {power:?} {full}"
            );
        }
    }
    #[test]
    fn down_at_once_and_up_a_step_a_minute() {
        let mut b = Brain::default();
        let large = |free| Seen { total: 16 * GB, free, ..Seen::default() };
        assert_eq!(b.look(&large(9000), 0.0).room, Room::Ample);
        assert_eq!(b.look(&large(500), 1.0).room, Room::None, "past two steps in one go");
        let rooms: Vec<Room> = (0..20).map(|i| b.look(&large(12_000), 10.0 + 10.0 * i as f64).room).collect();
        assert_eq!(rooms[5..7], [Room::None, Room::Tight]);
        assert_eq!(rooms[11..13], [Room::Tight, Room::Usual]);
        assert_eq!(rooms[17..19], [Room::Usual, Room::Ample]);
        // The minute has to be a whole one.
        let mut b = Brain::default();
        b.look(&eight(1000), 0.0);
        for t in 1..60 {
            assert_eq!(b.look(&eight(if t % 5 == 0 { 1500 } else { 3000 }), t as f64 * 10.0).room, Room::Tight);
        }
    }
    #[test]
    fn nothing_is_taken_while_it_starts() {
        let at = |free, n| Seen { waits: (n, n), busy: Busy::Waits(n), starting: true, ..eight(free) };
        let mut b = Brain::default();
        for (t, free) in [(0.0, 1000), (5.0, 600), (20.0, 546)] {
            let said = b.look(&at(free, 90.0), t);
            assert_eq!((said.room, said.work), (Room::Usual, Work::Free), "{free}");
            assert!(said.why.contains("starting"));
        }
        assert_eq!(
            b.look(&Seen { power: Battery, ..at(3000, 0.0) }, 21.0).work,
            Work::Little,
            "that is so, busy or not"
        );
        // Afterwards the first look decides at once, by what it finds itself.
        assert_eq!(b.look(&eight(3000), 30.0).room, Room::Usual);
        assert_eq!(b.look(&eight(1000), 40.0).room, Room::Tight);
        // An island that starts again brings nothing back that is not there.
        assert_eq!(b.look(&at(800, 90.0), 50.0).room, Room::Tight);
        assert_eq!(b.look(&at(545, 0.0), 51.0).room, Room::None, "memory runs out");
        assert_eq!(Brain::default().look(&at(545, 0.0), 0.0).room, Room::None);
        let large = Seen { total: 16 * GB, free: 9000, starting: true, ..Seen::default() };
        assert_eq!(Brain::default().look(&large, 0.0).room, Room::Ample, "what there is, is said");
    }
    #[test]
    fn a_start_ends_with_its_word_or_after_half_a_minute() {
        let mut s = Start::default();
        assert_eq!((s.left(false, 0, 0.0), s.left(false, 0, 2.0)), (30.0, 28.0));
        assert_eq!(s.left(false, 1, 3.0), 30.0, "the desktop is up");
        assert_eq!((s.left(true, 1, 8.0), s.left(true, 1, 900.0)), (0.0, 0.0));
        assert_eq!(
            (s.left(false, 1, 1000.0), s.left(false, 1, 1030.0), s.left(false, 1, 5000.0)),
            (30.0, 0.0, 0.0),
            "started again, and it says nothing"
        );
        assert_eq!(s.left(false, 2, 5001.0), 30.0, "another desktop");
    }
    #[test]
    fn a_busy_start_is_not_counted_after_it() {
        // As the kernel does it: 80 % until the start was over, nothing from then on.
        let mut avg = 80.0;
        for t in 1..60 {
            avg *= (-0.1f64).exp();
            assert!(since(avg, 80.0, t as f64) < 0.001, "{t}");
        }
        // And if it goes on, that is seen after the first ten seconds.
        assert_eq!(work(Busy::Waits(since(80.0, 80.0, 10.0)), false), Work::None);
        assert_eq!(since(7.0, 80.0, f64::INFINITY), 7.0);
    }
    #[test]
    fn what_is_given_back_does_not_bring_it_back() {
        let mut b = Brain::default();
        b.look(&eight(1100), 0.0);
        for t in 1..1000 {
            assert_eq!(b.look(&eight(1100 + 300), t as f64 * 10.0).room, Room::Tight);
        }
    }
    #[test]
    fn an_hour_round_the_limit_has_few_changes() {
        for every in [30.0, 100.0, 180.0, 400.0, 900.0] {
            let (mut b, mut last, mut changes) = (Brain::default(), Room::Usual, 0);
            for t in (0..3600).step_by(10) {
                let now = t as f64;
                let free = 1350.0 + 500.0 * (now / every * std::f64::consts::TAU).sin();
                let is = b.look(&eight(free as u64), now).room;
                changes += (is != last) as u32;
                last = is;
            }
            assert!(changes <= 12, "{changes} with one swing in {every} s");
        }
    }
    #[test]
    fn processors_are_free_again_after_a_while() {
        let mut b = Brain::default();
        let at = |n| Seen { busy: Busy::Waits(n), ..eight(4000) };
        assert_eq!(b.look(&at(0.0), 0.0).work, Work::Free);
        assert_eq!(b.look(&at(60.0), 10.0).work, Work::None);
        assert_eq!(b.look(&at(7.0), 20.0).work, Work::None);
        assert_eq!(b.look(&at(7.0), 40.0).work, Work::Little);
        assert_eq!(b.look(&at(7.0), 100.0).work, Work::Little, "between the two limits it stays");
        assert_eq!(b.look(&at(1.0), 110.0).work, Work::Little);
        assert_eq!(b.look(&at(1.0), 130.0).work, Work::Free);
        // The battery and the screen are at once, both ways.
        assert_eq!(b.look(&Seen { full: true, ..at(1.0) }, 131.0).work, Work::None);
        assert_eq!(b.look(&at(1.0), 132.0).work, Work::Free);
    }
    #[test]
    fn what_the_files_say() {
        assert_eq!(
            memory("MemTotal:        8000000 kB\nMemFree: 1 kB\nMemAvailable:    2048000 kB\n"),
            Some((7812, 2000))
        );
        assert_eq!(
            pressure("some avg10=12.50 avg60=1.00 avg300=0.00 total=5\nfull avg10=3.00 avg60=0 avg300=0 total=1\n"),
            Some((12.5, 3.0))
        );
        assert_eq!(
            pressure("some avg10=1.00 avg60=1.00 avg300=0.00 total=5\n"),
            Some((1.0, 0.0)),
            "an older kernel has no more for the processors"
        );
        assert_eq!(spent("cpu  10 5 20 100 7 1 1 0 0 0\ncpu0 1\n"), Some((32, 144)));
        for text in
            ["", "MemTotal: x kB", "MemTotal: 5 kB\n", "some", "some avg10=", "cpu", "cpu 1 2", "cpu  a b c d e f"]
        {
            assert_eq!((memory(text), pressure(text), spent(text)), (None, None, None), "{text}");
        }
        crate::util::broken(
            &["MemTotal: 80 kB\nMemAvailable: 20 kB\n", "some avg10=1.0 total=5\n", "cpu  1 2 3 4 5 6 7 8\n"],
            |t| {
                let _ = (memory(t), pressure(t), spent(t));
            },
        );
    }
    #[test]
    fn the_desktop_s_own_work_does_not_count() {
        assert_eq!((others(0, 0), others(200, 150), others(200, 0), others(200, 230)), (0.0, 0.25, 1.0, 0.0));
        // It draws on all processors, and something else runs beside it on one of eight.
        assert_eq!(work(Busy::Share(100.0 * others(800, 700)), false), Work::Free);
        assert_eq!(work(Busy::Waits(70.0 * others(800, 720)), false), Work::Free);
        assert_eq!(work(Busy::Waits(70.0 * others(800, 80)), false), Work::None);
        for (name, is) in [
            ("quickshell", true),
            (".quickshell-wra", true),
            ("qs", true),
            ("minato", true),
            ("xmonad-x86_64-l", true),
            (".Hyprland-wrapp", true),
            ("watari", true),
            ("cargo", false),
            ("qsv", false),
            ("firefox", false),
            ("", false),
        ] {
            assert_eq!(ours(name), is, "{name}");
        }
        let of = |nice: &str| format!("7 (a (b) c) S 1 7 7 0 -1 4 1 2 3 4 30 12 5 6 20 {nice} 9 0 4711 1 2\n");
        assert_eq!(process(&of("0")), Some(("a (b) c", 4711, 42)));
        assert_eq!(process(&of("10")), Some(("a (b) c", 4711, 0)), "it steps aside, and is not in the sum");
        crate::util::broken(&[&of("0")], |t| {
            let _ = process(t);
        });
        // The one that runs this test is called watari as well. One with its number that began at another time was another one.
        let me = std::process::id();
        let mut own = Own { known: HashMap::from([(me, (0, 0))]), at: u64::MAX, since: 0 };
        assert_eq!(own.spent(false), 0, "what it did before anybody looked");
        let (_, began, used) = Own::read(me).unwrap();
        assert_eq!(own.known[&me].0, began, "another process with the same number");
        // At a low priority nothing of it is counted (process), so there is nothing to wait for.
        let stat = fs::read_to_string("/proc/self/stat").unwrap();
        let nice = stat.rsplit_once(')').unwrap().1.split_whitespace().nth(16).unwrap();
        if nice.parse::<i64>().unwrap() > 0 {
            assert_eq!((used, own.spent(false)), (0, 0), "it steps aside");
            return;
        }
        while Own::read(me).unwrap().2 < used + 3 {}
        assert!(own.spent(false) >= 3, "what it did since");
    }
    #[test]
    fn mains_and_battery() {
        let dir = std::env::temp_dir().join(format!("watari-power-{}", std::process::id()));
        let put = |name: &str, files: &[(&str, &str)]| {
            for (f, text) in files {
                write(&dir.join(name).join(f), text).unwrap()
            }
        };
        assert_eq!(power(&dir), Mains, "no such folder");
        put("BAT0", &[("type", "Battery\n"), ("status", "Discharging\n"), ("capacity", "80\n")]);
        put("mouse", &[("type", "Battery\n"), ("scope", "Device\n"), ("status", "Discharging\n"), ("capacity", "3\n")]);
        assert_eq!(power(&dir), Battery);
        put("BAT0", &[("capacity", "20\n")]);
        assert_eq!(power(&dir), Low);
        put("AC", &[("type", "Mains\n"), ("online", "1\n")]);
        assert_eq!(power(&dir), Mains);
        put("AC", &[("online", "0\n")]);
        put("BAT0", &[("capacity", "what\n")]);
        assert_eq!(power(&dir), Battery);
        put("BAT0", &[("capacity", "10\n"), ("energy_full", "24000000\n")]);
        put(
            "BAT1",
            &[("type", "Battery\n"), ("status", "Not charging\n"), ("capacity", "90\n"), ("energy_full", "24000000\n")],
        );
        assert_eq!(power(&dir), Battery, "the second one is nearly full");
        put("BAT1", &[("capacity", "25\n")]);
        assert_eq!(power(&dir), Low);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn a_window_over_the_whole_screen() {
        let screen = json!({"x": 0, "y": 0, "w": 1000, "h": 800, "ws": 1});
        let of = |wins: Value| {
            covered(&json!({"screens": [screen], "ws": [{"wins": [{"full": true, "front": true}]}, {"wins": wins}]}))
        };
        let whole = json!({"x": 0, "y": 0, "w": 1000, "h": 800, "front": true, "app": "mpv"});
        assert!(of(json!([whole])));
        assert!(of(json!([{"full": true, "front": true}])), "as niri and Hyprland say it");
        assert!(!of(json!([])), "one on a workspace nobody sees");
        assert!(!of(json!([{"x": 0, "y": 40, "w": 1000, "h": 760, "front": true}])), "the bar is there");
        assert!(
            !of(json!([{"x": 0, "y": 0, "w": 1000, "h": 800}, {"x": 5, "y": 5, "w": 9, "h": 9, "front": true}])),
            "behind another"
        );
        assert!(
            of(
                json!([{"x": 0, "y": 0, "w": 1000, "h": 800}, {"x": 5, "y": 5, "w": 9, "h": 9, "front": true, "float": true}])
            ),
            "a small one over it"
        );
        let mut guest = whole.clone();
        guest["app"] = json!(ALL[1].window());
        assert!(!of(json!([guest])));
        for odd in [
            json!(null),
            json!({"screens": 3}),
            json!({"screens": [{"ws": 9}], "ws": []}),
            json!({"screens": [{}], "ws": [{"wins": [{}]}]}),
        ] {
            assert!(!covered(&odd));
        }
    }
    #[test]
    fn it_is_one_line_that_can_be_read() {
        let said = Brain::default().look(&Seen { power: Battery, ..eight(1000) }, 0.0);
        let v: Value = serde_json::from_str(&said.line()).unwrap();
        assert_eq!(
            v,
            json!({"room": "tight", "work": "little", "power": "battery", "full": false, "why": "1.0 of 7.6 GB are free, it runs on battery"})
        );
        assert!(!said.line().contains('\n') && !plain(&v).contains("not known"));
        assert!(plain(&json!({})).contains("not known"));
    }
}
