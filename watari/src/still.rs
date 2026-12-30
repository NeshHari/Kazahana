//! The picture of the old desktop, held still over everything until the next desktop is
//! there. Three things show it in turn, each starting before the last one stops:
//!
//! 1. `cover`, a window of Watari's own that needs only the desktop's socket, while the
//!    windows of the old desktop close;
//! 2. the graphics card (hold.rs), while no desktop runs at all;
//! 3. `cover` again, over the new desktop, until its island has drawn its first frame.
//!
//! The new island (Curtain.qml) then lets go of it: it opens on the windows, which are in their
//! places. One that is not back by then stays in sight as its picture and glides to its window
//! later. `picture` writes down where they were for that.
//!
//! Until 3, nothing of the new desktop itself may be seen. Hyprland's first picture is always
//! black, whoever hands it the card: it is kept from the screen (watari/veil). That of niri and of
//! xmonad is their bare ground: they sleep until the picture lies over it (seat/holder.rs).
//!
//! A change of theme uses only the island's curtain: `under_curtain`.

use crate::timeline;
use crate::util::*;
use crate::wire::{Arg::*, DISPLAY, Said, Wire};
use crate::wm::*;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex, OnceLock, mpsc};
use std::time::{Duration, Instant};
use std::{fs, thread};

pub fn file() -> PathBuf {
    own().join("last.ppm")
}
/// The same desktop a moment earlier, before the island said on it which one is starting: what the windows glide as.
fn bare() -> PathBuf {
    own().join("bare.ppm")
}
fn places() -> PathBuf {
    own().join("last.json")
}

/// A screen, as the desktop lays it out.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Screen {
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// Rotated or flipped.
    pub turned: bool,
}

pub struct Picture {
    pub w: usize,
    pub h: usize,
    rgb: Vec<u8>,
    /// The same in the form every desktop takes: painted once, shared by all of them.
    shared: OnceLock<Result<fs::File, String>>,
    /// Where the pointer was, in the picture's pixels. It is not in the picture: each desktop shows its own over
    /// it, and between two desktops hold.rs paints it.
    pointer: Mutex<Option<(f64, f64)>>,
}
/// Width, height, and where the pixels begin.
fn head(bytes: &[u8]) -> Option<(usize, usize, usize)> {
    // P6, width, height, 255, each with one space or line after it.
    let (mut at, mut words) = (0, vec![]);
    while words.len() < 4 {
        let end = at + bytes.get(at..)?.iter().take(20).position(|b| b.is_ascii_whitespace())?;
        words.push(std::str::from_utf8(&bytes[at..end]).ok()?);
        at = end + 1;
    }
    let (w, h) = (words[1].parse().ok()?, words[2].parse().ok()?);
    (words[0] == "P6" && words[3] == "255" && w > 0 && h > 0).then_some((w, h, at))
}
fn size(file: &Path) -> Option<(usize, usize)> {
    let mut first = [0; 64];
    let n = fs::File::open(file).ok()?.read(&mut first).ok()?;
    head(&first[..n]).map(|(w, h, _)| (w, h))
}
impl Picture {
    /// One colour, for when there is no picture or none is wanted.
    pub fn plain(colour: [u8; 3]) -> Picture {
        Picture { w: 1, h: 1, rgb: colour.into(), shared: OnceLock::new(), pointer: Mutex::default() }
    }
    fn read(bytes: Vec<u8>) -> Option<Picture> {
        let (w, h, at) = head(&bytes)?;
        let mut rgb = bytes;
        rgb.drain(..at);
        (rgb.len() >= w * h * 3).then_some(Picture { w, h, rgb, shared: OnceLock::new(), pointer: Mutex::default() })
    }
    /// Its pixels, four bytes each, in memory that can be shared with a desktop.
    fn shared(&self) -> io::Result<&fs::File> {
        // Whoever comes second waits for the first instead of painting it again.
        let made = self.shared.get_or_init(|| {
            let mut dots = vec![0; self.w * self.h * 4];
            for (to, from) in dots.chunks_exact_mut(4).zip(self.rgb.chunks_exact(3)) {
                to.copy_from_slice(&[from[2], from[1], from[0], 255]);
            }
            memory(dots.len()).and_then(|mut file| file.write_all(&dots).map(|()| file)).map_err(|e| e.to_string())
        });
        made.as_ref().map_err(|e| io::Error::other(e.clone()))
    }
    /// The part of it that is on one of the screens, in its own pixels.
    pub fn part(&self, of: &Screen, all: &[Screen]) -> (f64, f64, f64, f64) {
        let (x0, y0) = (all.iter().map(|s| s.x).min().unwrap_or(0), all.iter().map(|s| s.y).min().unwrap_or(0));
        let wide = all.iter().map(|s| s.x + s.w).max().unwrap_or(1) - x0;
        let k = self.w as f64 / wide.max(1) as f64;
        let (x, y) =
            (((of.x - x0) as f64 * k).min(self.w as f64 - 1.0), ((of.y - y0) as f64 * k).min(self.h as f64 - 1.0));
        (x, y, (of.w as f64 * k).clamp(1.0, self.w as f64 - x), (of.h as f64 * k).clamp(1.0, self.h as f64 - y))
    }
    /// How far sideways the tiles are from where they ought to be: the offset at which their
    /// upright edges fall on edges in the picture. None if that cannot be told.
    fn gone(&self, tiles: &[Value], screens: &[Value]) -> Option<i64> {
        let n = |v: &Value, k: &str| v[k].as_f64().unwrap_or(0.0);
        let least = |k: &str| screens.iter().map(|s| n(s, k)).fold(f64::MAX, f64::min);
        let (x0, y0) = (least("x"), least("y"));
        let k = self.w as f64 / (screens.iter().map(|s| n(s, "x") + n(s, "w")).fold(0.0, f64::max) - x0).max(1.0);
        let dot = |x: usize, y: usize| &self.rgb[(y * self.w + x) * 3..][..3];
        // In how many of the rows it crosses the picture changes there.
        let edge = |x: f64, t: &Value| -> f64 {
            let at = ((x - x0) * k).round();
            if at < 2.0 || at + 2.0 > self.w as f64 {
                return 0.0;
            }
            let rows = (0..24)
                .map(|i| (((n(t, "y") - y0 + n(t, "h") * (0.08 + 0.035 * i as f64)) * k) as usize).min(self.h - 1));
            let change = |x: usize, y: usize| {
                dot(x - 1, y).iter().zip(dot(x, y)).map(|(a, b)| a.abs_diff(*b) as u32).sum::<u32>() > 24
            };
            // An edge one pixel beside it counts for less: sizes come rounded.
            rows.map(|y| {
                if change(at as usize, y) {
                    1.0
                } else if change(at as usize - 1, y) || change(at as usize + 1, y) {
                    0.9
                } else {
                    0.0
                }
            })
            .sum::<f64>()
                / 24.0
        };
        let fits = |by: i64| {
            tiles
                .iter()
                .map(|t| edge(n(t, "x") + by as f64, t) + edge(n(t, "x") + n(t, "w") + by as f64, t))
                .sum::<f64>()
        };
        let far = screens.iter().map(|s| n(s, "w")).fold(0.0, f64::max) as i64;
        let best = (0..far)
            .flat_map(|by| [by, -by])
            .map(|by| (by, fits(by)))
            .fold((0, 0.0), |a, b| if b.1 > a.1 * 1.05 { b } else { a });
        (best.1 >= 1.5).then_some(best.0)
    }
    /// Whether the windows stood here where they stand in the later picture `there`, by their edges: one that was still
    /// on its way would be cut out of here at the wrong place. The card covers a part of an edge or two. Without windows
    /// nobody needs this picture.
    fn same_places(&self, later: &Picture, there: &Value) -> bool {
        let list = |k: &str| there[k].as_array().cloned().unwrap_or_default();
        if (self.w, self.h) != (later.w, later.h) || list("windows").is_empty() {
            return false;
        }
        let n = |v: &Value, k: &str| v[k].as_f64().unwrap_or(0.0);
        let least = |k: &str| list("screens").iter().map(|s| n(s, k)).fold(f64::MAX, f64::min);
        let (x0, y0) = (least("x"), least("y"));
        let k =
            self.w as f64 / (list("screens").iter().map(|s| n(s, "x") + n(s, "w")).fold(0.0, f64::max) - x0).max(1.0);
        let dot =
            |p: &Picture, x: usize, y: usize| -> [u8; 3] { std::array::from_fn(|i| p.rgb[(y * p.w + x) * 3 + i]) };
        list("windows").iter().all(|w| {
            let (x, y) = ((n(w, "x") - x0) * k, (n(w, "y") - y0) * k);
            let (wide, high) = (n(w, "w") * k, n(w, "h") * k);
            // Across each edge, from a little outside to a little inside.
            let spots = (0..32).flat_map(|i| {
                let part = 0.05 + 0.9 * i as f64 / 31.0;
                (-3..=3).flat_map(move |by| {
                    let by = by as f64;
                    [
                        (x + by, y + high * part),
                        (x + wide + by, y + high * part),
                        (x + wide * part, y + by),
                        (x + wide * part, y + high + by),
                    ]
                })
            });
            let seen: Vec<bool> = spots
                .filter(|(x, y)| *x >= 0.0 && *y >= 0.0 && *x < self.w as f64 && *y < self.h as f64)
                .map(|(x, y)| {
                    let (a, b) = (dot(self, x as usize, y as usize), dot(later, x as usize, y as usize));
                    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 24)
                })
                .collect();
            seen.iter().filter(|s| **s).count() * 4 >= seen.len() * 3
        })
    }
    /// Where on that part the pointer was, from 0 to 1 each way. None if it was elsewhere.
    pub fn pointed(&self, (x, y, w, h): (f64, f64, f64, f64)) -> Option<(f64, f64)> {
        let (px, py) = (*self.pointer.lock().ok()?)?;
        let at = ((px - x) / w, (py - y) / h);
        ((0.0..1.0).contains(&at.0) && (0.0..1.0).contains(&at.1)).then_some(at)
    }
    /// Painted into a buffer of w by h pixels of four bytes: blue, green, red, unused.
    pub fn paint(&self, (x, y, pw, ph): (f64, f64, f64, f64), to: &mut [u8], w: usize, h: usize, stride: usize) {
        let across: Vec<usize> =
            (0..w).map(|i| ((x + (i as f64 + 0.5) * pw / w as f64) as usize).min(self.w - 1) * 3).collect();
        for (j, line) in to.chunks_mut(stride).take(h).enumerate() {
            let from = ((y + (j as f64 + 0.5) * ph / h as f64) as usize).min(self.h - 1) * self.w * 3;
            let row = &self.rgb[from..from + self.w * 3];
            for (dot, at) in line.chunks_exact_mut(4).zip(&across) {
                dot.copy_from_slice(&[row[at + 2], row[at + 1], row[*at], 255]);
            }
        }
    }
}

/// The island says on the screen which desktop is starting: in the card it was chosen in, or below the bar. The
/// picture is all one sees until that one is there, so it is taken once this can be read, and the island says
/// when. Without an island it is only waited for this long.
const SIGN: u64 = 600;
pub struct Sign(Option<UnixListener>);
impl Sign {
    fn put(wm: Wm, env: &Env, to: Wm) -> Sign {
        let path = own().join("leaves.sock");
        let _ = fs::remove_file(&path);
        let door = UnixListener::bind(&path).and_then(|d| d.set_nonblocking(true).map(|()| d));
        let told = crate::bridge::tell(wm, env, &format!("leaves {}", to.name()));
        Sign(door.ok().filter(|_| told.is_ok()))
    }
    /// The crossing is off before there was a picture.
    fn away(wm: Wm, env: &Env) {
        let _ = crate::bridge::tell(wm, env, "leaves");
    }
    fn seen(self) -> Card {
        let mut card = Card::default();
        let Some(door) = self.0 else { return card };
        let end = Instant::now() + patience(SIGN);
        while Instant::now() < end {
            if let Ok((s, _)) = door.accept() {
                card.hear(s, end);
                break;
            }
            thread::sleep(Duration::from_millis(4));
        }
        let _ = fs::remove_file(own().join("leaves.sock"));
        card
    }
}
/// What the island says of it, in two lines: at once whether nothing but the windows was to be seen before, "bare" or
/// "over", and once it can be read, where it is. On a busy machine the second may not come in time.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
struct Card {
    bare: bool,
    at: Option<[i32; 4]>,
}
impl Card {
    fn hear(&mut self, island: UnixStream, end: Instant) {
        let _ = island.set_nonblocking(false);
        let mut lines = BufReader::new(island);
        // An island from before an update connects when it can be read, and says nothing.
        for wait in [patience(50), end.saturating_duration_since(Instant::now())] {
            let mut line = String::new();
            let _ = lines.get_ref().set_read_timeout(Some(wait.max(Duration::from_millis(1))));
            if !lines.read_line(&mut line).is_ok_and(|n| n > 0) {
                return;
            }
            self.line(&line);
        }
    }
    fn line(&mut self, line: &str) {
        let at: Option<Vec<i32>> = line.split_whitespace().map(|n| n.parse().ok()).collect();
        match at.and_then(|at| at.try_into().ok()) {
            Some(at) => self.at = Some(at),
            None => self.bare = line.trim() == "bare",
        }
    }
}

/// Take the picture. A crossing works without one, so nobody waits long for it.
fn take(env: &Env, to: &Path) -> bool {
    if fs::create_dir_all(own()).is_err() {
        return false;
    }
    let taken = answer(Command::new("grim").args(["-t", "ppm"]).arg(to).envs(env), b"", patience(500)).is_ok();
    if !taken {
        let _ = fs::remove_file(to);
    }
    taken
}
/// The same beside everything else. This returns as soon as the desktop has given the picture away, or after a quarter
/// of a second: grim opens its file only then, and has most of its work before it.
fn take_bare(env: &Env) -> Option<mpsc::Receiver<Option<Picture>>> {
    let env = env.clone();
    let picture = beside(move || take(&env, &bare()).then(|| fs::read(bare()).ok()).flatten().and_then(Picture::read));
    let end = Instant::now() + patience(250);
    while fs::metadata(bare()).map_or(0, |m| m.len()) == 0 {
        // Then the card would be in it.
        if Instant::now() > end {
            return None;
        }
        thread::sleep(Duration::from_millis(1));
    }
    Some(picture)
}
/// What has to be known of the old desktop, all of it asked at once.
pub struct Leaving {
    picture: mpsc::Receiver<Option<(Arc<Picture>, Option<Picture>, Card)>>,
    pub screens: mpsc::Receiver<Vec<Screen>>,
    pub client: mpsc::Receiver<Option<Client>>,
}
impl Leaving {
    pub fn of(wm: Wm, env: &Env, to: Wm) -> Leaving {
        let (one, two, three) = (env.clone(), env.clone(), env.clone());
        let (tell, picture) = mpsc::channel();
        thread::spawn(move || {
            forget();
            let before = take_bare(&one);
            let card = Sign::put(wm, &one, to).seen();
            let picture =
                take(&one, &file()).then(|| fs::read(file()).ok()).flatten().and_then(Picture::read).map(Arc::new);
            if picture.is_none() {
                forget();
            }
            let before = before.and_then(|b| b.recv_timeout(patience(50)).ok().flatten());
            let _ = tell.send(picture.clone().map(|p| (p, before, card)));
            // Painted for the desktops now, before anybody needs it.
            if let Some(p) = picture {
                let _ = p.shared();
            }
        });
        Leaving {
            picture,
            screens: beside(move || screens(&two).unwrap_or_default()),
            client: beside(move || door(&three).and_then(|d| Client::new(&d)).ok()),
        }
    }
    /// The picture, with where the windows are in it written beside it.
    pub fn picture(&self, desk: &Value, patience: Duration) -> Option<Arc<Picture>> {
        let (picture, before, card) = self.picture.recv_timeout(patience).ok().flatten()?;
        renew();
        let mut there = seen(desk, Some(&picture));
        if before.is_some_and(|b| card.bare && b.same_places(&picture, &there)) {
            there["bare"] = json!(true);
        } else {
            let _ = fs::remove_file(bare());
            there["over"] = json!(card.at);
        }
        let _ = write(&places(), &there.to_string());
        Some(picture)
    }
    /// The crossing is off: this desktop stays.
    pub fn nothing(self, wm: Wm, env: &Env) {
        let env = env.clone();
        thread::spawn(move || {
            let _ = self.picture.recv();
            forget();
            Sign::away(wm, &env);
        });
    }
}

/// Marks the picture as made now. Its file carries the time since the machine started and not the
/// date, because the date can jump, most of all soon after a start, and `fresh` would then take the
/// picture for that of an earlier crossing.
pub fn renew() {
    let _ = fs::File::open(file()).and_then(|f| f.set_modified(std::time::UNIX_EPOCH + since_start()));
}
/// When it was made, if it belongs to the crossing that is going on.
pub fn fresh() -> Option<std::time::SystemTime> {
    let made = fs::metadata(file()).and_then(|m| m.modified()).ok()?;
    (std::time::UNIX_EPOCH + since_start()).duration_since(made).is_ok_and(|e| e < patience(15_000)).then_some(made)
}
/// The clock used for that; it does not count sleep.
fn since_start() -> Duration {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut t) };
    Duration::new(t.tv_sec as u64, t.tv_nsec as u32)
}
/// The same for one that a change of theme left behind. It lies in memory, 33 MB for a large screen. Not as soon
/// as the theme has changed: the island opens from it for some time after that.
pub fn forget_old() {
    if fs::metadata(file()).and_then(|m| m.modified()).is_ok_and(|at| old(at, std::time::SystemTime::now())) {
        forget();
    }
}
fn old(made: std::time::SystemTime, now: std::time::SystemTime) -> bool {
    now.duration_since(made).is_ok_and(|e| e > patience(120_000))
}
pub fn forget() {
    for f in [file(), bare(), places()] {
        let _ = fs::remove_file(f);
    }
}

/// The windows that could be seen, and where. One that lies over another comes after it.
/// Those of niri are only known roughly: the picture says how far the row has been scrolled.
fn seen(desk: &Value, picture: Option<&Picture>) -> Value {
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let screens = list(&desk["screens"]);
    let mut wins = vec![];
    for s in &screens {
        let mut here = list(&desk["ws"][s["ws"].as_u64().unwrap_or(u64::MAX) as usize]["wins"]);
        let near: Vec<Value> = here.iter().map(|w| w["near"].clone()).filter(|n| !n.is_null()).collect();
        if let Some(by) = picture.filter(|_| !near.is_empty()).and_then(|p| p.gone(&near, &screens)) {
            for w in here.iter_mut().filter(|w| w["near"].is_object()) {
                let mut at = w["near"].take();
                at["x"] = json!(at["x"].as_i64().unwrap_or(0) + by);
                w.as_object_mut().into_iter().for_each(|w| w.extend(at.as_object().cloned().unwrap_or_default()));
            }
        }
        here.retain(|w| w["w"].as_f64().is_some_and(|w| w > 1.0) && w["h"].as_f64().is_some_and(|h| h > 1.0));
        here.sort_by_key(|w| w["front"] == true);
        // Behind one that fills the screen there is nothing to see.
        if let Some(full) = here
            .iter()
            .find(|w| w["front"] == true && w["w"].as_f64() >= s["w"].as_f64() && w["h"].as_f64() >= s["h"].as_f64())
            .cloned()
        {
            here = vec![full];
        }
        wins.extend(here.iter().map(
            |w| json!({"app": w["app"], "title": w["title"], "x": w["x"], "y": w["y"], "w": w["w"], "h": w["h"]}),
        ));
    }
    // The island goes by the size of the picture: what Qt calls a screen's scale is a whole number.
    let size = picture.map(|p| [p.w, p.h]);
    json!({"screens": screens.iter().map(|s| json!({"x": s["x"], "y": s["y"], "w": s["w"], "h": s["h"]})).collect::<Vec<_>>(), "windows": wins, "size": size})
}

/// Where the islands say that their curtain is on the screen: one connection
/// for each screen.
pub struct Covered(UnixListener);
impl Covered {
    pub fn listen() -> io::Result<Covered> {
        fs::create_dir_all(own())?;
        let path = own().join("curtain.sock");
        let _ = fs::remove_file(&path);
        let door = UnixListener::bind(path)?;
        door.set_nonblocking(true)?;
        Ok(Covered(door))
    }
    /// The connections made since the last call.
    fn more(&self) -> Vec<UnixStream> {
        std::iter::from_fn(|| self.0.accept().ok()).map(|(s, _)| s).collect()
    }
    /// All of them, if they come in time.
    fn all(&self, screens: usize, end: Instant) -> Option<Vec<UnixStream>> {
        let mut all = vec![];
        while Instant::now() < end {
            all.extend(self.more());
            if all.len() >= screens.max(1) {
                return Some(all);
            }
            thread::sleep(Duration::from_millis(1));
        }
        None
    }
}

/// An island that runs on this desktop but does not answer when it is asked.
fn deaf_island(display: &str) -> Option<i32> {
    let mut asked = Command::new("qs");
    asked.args(["ipc", "-c", "island", "call", "island", "covered"]).env("WAYLAND_DISPLAY", display);
    match answer(&mut asked, b"", patience(3000)) {
        Err(e) if e.kind() == io::ErrorKind::TimedOut => {}
        // It answers, or there is none, and `watari parts` starts it.
        _ => return None,
    }
    let (home, desk) = (format!("XDG_RUNTIME_DIR={}", runtime().display()), format!("WAYLAND_DISPLAY={display}"));
    let has = |file: String, words: &[&str]| {
        let all = fs::read(file).unwrap_or_default();
        words.iter().all(|w| all.split(|b| *b == 0).any(|a| a == w.as_bytes()))
    };
    let all = fs::read_dir("/proc").ok()?.flatten().filter_map(|e| e.file_name().to_str()?.parse::<i32>().ok());
    all.filter(|p| has(format!("/proc/{p}/cmdline"), &["-c", "island"]) && !has(format!("/proc/{p}/cmdline"), &["ipc"]))
        .find(|p| has(format!("/proc/{p}/environ"), &[&home, &desk]))
}

const COMPOSITOR: &str = "wl_compositor";
const SHM: &str = "wl_shm";
const OUTPUT: &str = "wl_output";
const LAYERS: &str = "zwlr_layer_shell_v1";
const VIEWS: &str = "wp_viewporter";
const PLACES: &str = "zxdg_output_manager_v1";
const SEAT: &str = "wl_seat";
const HAND: &str = "zwlr_virtual_pointer_manager_v1";

/// A desktop, as a Wayland client sees it.
pub struct Client {
    wire: Wire,
    /// Its globals: the name there, the interface, the version.
    all: Vec<(u32, String, u32)>,
    registry: u32,
}
impl Client {
    fn new(path: &Path) -> io::Result<Client> {
        let mut wire = Wire::connect(path)?;
        let registry = wire.new_id();
        wire.send(DISPLAY, 1, &[U(registry)])?;
        let all = wire
            .settle_in(patience(2000))?
            .iter()
            .filter(|e| e.who == registry && e.what == 0)
            .map(|e| {
                let (s, next) = e.s(1);
                (e.u(0), s, e.u(next))
            })
            .collect();
        Ok(Client { wire, all, registry })
    }
    fn has(&self, what: &str) -> bool {
        self.all.iter().any(|a| a.1 == what)
    }
    /// Ask for every screen: the output, its position, and its name in the registry, which is
    /// what is announced when it goes. The answers come later.
    fn outputs(&mut self) -> io::Result<Vec<(u32, u32, u32)>> {
        let places = self.bind(PLACES, 3)?;
        let all: Vec<(u32, u32)> = self.all.iter().filter(|a| a.1 == OUTPUT).map(|a| (a.0, a.2)).collect();
        all.into_iter()
            .map(|(name, version)| {
                let (output, place) = (self.wire.new_id(), self.wire.new_id());
                self.wire.send(self.registry, 0, &[U(name), S(OUTPUT), U(version.min(4)), U(output)])?;
                self.wire.send(places, 1, &[U(place), U(output)])?;
                Ok((output, place, name))
            })
            .collect()
    }
    fn bind(&mut self, what: &str, version: u32) -> io::Result<u32> {
        let (name, _, most) = self
            .all
            .iter()
            .find(|a| a.1 == what)
            .cloned()
            .ok_or_else(|| io::Error::other(format!("the desktop has no {what}")))?;
        let id = self.wire.new_id();
        self.wire.send(self.registry, 0, &[U(name), S(what), U(version.min(most)), U(id)])?;
        Ok(id)
    }
    /// Put the pointer on a place of a screen, from 0 to 1 each way.
    fn point(&mut self, (x, y): (f64, f64), of: &Screen, all: &[Screen]) -> io::Result<()> {
        if !self.has(HAND) {
            eprintln!("watari: the pointer cannot be put back where it was: the desktop has no {HAND}");
            return Ok(());
        }
        // The place is given on all screens together, not on one of them: niri would rotate it
        // along with a rotated screen.
        let (x0, y0) = (all.iter().map(|s| s.x).min().unwrap_or(0), all.iter().map(|s| s.y).min().unwrap_or(0));
        let long = |ends: &dyn Fn(&Screen) -> i32, from: i32| {
            (all.iter().map(ends).max().unwrap_or(from) - from).max(1) as u32
        };
        let (w, h) = (long(&|s| s.x + s.w, x0), long(&|s| s.y + s.h, y0));
        let at = |part: f64, from: i32, long: i32| ((from as f64 + part * long as f64) * 64.0) as u32;
        let (hands, hand) = (self.bind(HAND, 1)?, self.wire.new_id());
        self.wire.send(hands, 0, &[U(0), U(hand)])?;
        self.wire.send(hand, 1, &[U(0), U(at(x, of.x - x0, of.w)), U(at(y, of.y - y0, of.h)), U(w * 64), U(h * 64)])?;
        self.wire.send(hand, 4, &[])?;
        self.wire.send(hand, 8, &[])?;
        self.wire.send(hands, 1, &[])?;
        Ok(())
    }
}
fn screen(said: &[Said], output: u32, place: u32) -> Screen {
    let mut s = Screen::default();
    for e in said {
        match (e.who, e.what) {
            // x, y, two sizes, subpixel, maker, model, then the rotation
            (w, 0) if w == output => s.turned = e.i(e.s(e.s(5).1).1) != 0,
            (w, 4) if w == output => s.name = e.s(0).0,
            (w, 0) if w == place => (s.x, s.y) = (e.i(0), e.i(1)),
            (w, 1) if w == place => (s.w, s.h) = (e.i(0), e.i(1)),
            _ => {}
        }
    }
    s
}
fn door(env: &Env) -> io::Result<PathBuf> {
    env.get("WAYLAND_DISPLAY").map(|d| runtime().join(d)).ok_or_else(|| io::Error::other("WAYLAND_DISPLAY is not set"))
}
/// The screens of a desktop, by their names.
pub fn screens(env: &Env) -> io::Result<Vec<Screen>> {
    let mut c = Client::new(&door(env)?)?;
    let asked = c.outputs()?;
    let said = c.wire.settle()?;
    Ok(asked
        .into_iter()
        .map(|(output, place, _)| screen(&said, output, place))
        .filter(|s| s.w > 0 && s.h > 0)
        .collect())
}

/// A file in memory, which is how shared memory is handed over.
fn memory(size: usize) -> io::Result<fs::File> {
    let fd = unsafe { libc::memfd_create(c"watari".as_ptr(), libc::MFD_CLOEXEC) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    let file = fs::File::from(unsafe { OwnedFd::from_raw_fd(fd) });
    file.set_len(size as u64)?;
    Ok(file)
}

/// Hold the picture over a desktop until `enough` says so. `enough` is told how many screens
/// there are, so that one unplugged meanwhile is not waited for. `laid` is called when the desktop
/// has the picture for every screen, so that its next frame shows it, and `seen` when it did. On
/// the desktop that is `leaving` this notes where the pointer is, and on the next one it puts it
/// back there. Everything is asked for at once: each question a new desktop has to answer first is
/// a frame seen without the picture.
fn cover(
    mut c: Client,
    picture: &Picture,
    leaving: bool,
    laid: &dyn Fn(),
    seen: &dyn Fn(),
    enough: &dyn Fn(usize) -> bool,
) -> io::Result<()> {
    let end = Instant::now() + timeline::ISLAND.patience();
    let (compositor, shm, layers, views) =
        (c.bind(COMPOSITOR, 4)?, c.bind(SHM, 1)?, c.bind(LAYERS, 1)?, c.bind(VIEWS, 1)?);
    let stride = picture.w * 4;
    let size = stride * picture.h;
    let shared = picture.shared()?;
    let (pool, buffer, nowhere) = (c.wire.new_id(), c.wire.new_id(), c.wire.new_id());
    c.wire.send_with(shm, 0, &[U(pool), I(size as i32)], Some(shared.as_raw_fd()))?;
    // Over the old desktop its dots are said to have no alpha (1), so nothing under it is painted any more: not even
    // a half-painted frame has the bare windows in it. Over the next one they are (0): its island must go on drawing.
    let dots = U(leaving as u32);
    c.wire.send(pool, 0, &[U(buffer), I(0), I(picture.w as i32), I(picture.h as i32), I(stride as i32), dots])?;
    // The mouse goes through it, except on the old desktop: there it reports where the
    // pointer is, and keeps clicks from reaching windows that are just closing.
    c.wire.send(compositor, 1, &[U(nowhere)])?;
    let seat = if leaving && c.has(SEAT) { c.bind(SEAT, 1)? } else { 0 };
    let (mut mouse, mut under) = (0, None);

    let on = c.outputs()?;
    let hang = |c: &mut Client, output: u32| -> io::Result<[u32; 3]> {
        let [surface, view, layer] = [(); 3].map(|()| c.wire.new_id());
        c.wire.send(compositor, 0, &[U(surface)])?;
        c.wire.send(views, 1, &[U(view), U(surface)])?;
        // Above everything, to every edge, without taking room or keys.
        c.wire.send(layers, 0, &[U(layer), U(surface), U(output), U(3), S("island-curtain")])?;
        c.wire.send(layer, 1, &[U(15)])?;
        c.wire.send(layer, 2, &[I(-1)])?;
        if !leaving {
            c.wire.send(surface, 5, &[U(nowhere)])?;
        }
        c.wire.send(surface, 6, &[])?;
        Ok([surface, view, layer])
    };
    let mut hung = vec![];
    for (output, ..) in &on {
        hung.push(hang(&mut c, *output)?);
    }
    // The frames asked for, each with its screen; which screens have the picture; which are gone.
    let (mut frames, mut there, mut gone, mut told) = (vec![], vec![false; on.len()], vec![false; on.len()], false);
    // Which screens were given the picture, and the question whether the desktop has read that.
    let (mut given, mut read) = (vec![false; on.len()], 0);
    // Their properties arrive before the first of them is given its size.
    let (mut said, mut all) = (vec![], vec![]);
    while Instant::now() < end && !enough(gone.iter().filter(|g| !**g).count()) {
        for e in c.wire.hear(Duration::from_millis(2))? {
            if on.iter().any(|o| o.0 == e.who || o.1 == e.who) {
                said.push(e);
                all = on.iter().map(|&(output, place, _)| screen(&said, output, place)).collect();
            } else if e.who == c.registry {
                if let Some(i) = (e.what == 1).then(|| on.iter().position(|o| o.2 == e.u(0))).flatten() {
                    gone[i] = true;
                }
            } else if let Some(i) = hung.iter().position(|h| h[2] == e.who) {
                let [surface, view, layer] = hung[i];
                if e.what == 0 {
                    let (x, y, w, h) = picture.part(&all[i], &all);
                    c.wire.send(layer, 6, &[U(e.u(0))])?;
                    c.wire.send(view, 1, &[F(x), F(y), F(w), F(h)])?;
                    c.wire.send(view, 2, &[I(e.i(1).max(1)), I(e.i(2).max(1))])?;
                    c.wire.send(surface, 1, &[U(buffer), I(0), I(0)])?;
                    c.wire.send(surface, 9, &[I(0), I(0), I(i32::MAX), I(i32::MAX)])?;
                    let frame = c.wire.new_id();
                    c.wire.send(surface, 3, &[U(frame)])?;
                    frames.push((frame, i));
                    c.wire.send(surface, 6, &[])?;
                    given[i] = true;
                    if let Some(at) = picture.pointed((x, y, w, h)).filter(|_| !leaving) {
                        c.point(at, &all[i], &all)?;
                    }
                } else if !gone[i] {
                    // Closed: a compositor whose xmonad is not there yet does that. So once more.
                    thread::sleep(Duration::from_millis(4));
                    hung[i] = hang(&mut c, on[i].0)?;
                }
            } else if let Some((_, i)) = frames.iter().find(|f| f.0 == e.who) {
                there[*i] = true;
            } else if read != 0 && e.who == read {
                laid();
            } else if seat != 0 && e.who == seat {
                // Only bound where it exists: anything else ends the connection.
                if e.what == 0 && e.u(0) & 1 != 0 && mouse == 0 {
                    mouse = c.wire.new_id();
                    c.wire.send(seat, 0, &[U(mouse)])?;
                }
            } else if mouse != 0 && e.who == mouse {
                // The pointer enters a screen: serial, surface, x, y. It moves there: time, x, y.
                let at = match e.what {
                    0 => {
                        under = hung.iter().position(|h| h[0] == e.u(1));
                        2
                    }
                    2 => 1,
                    _ => continue,
                };
                if let Some(s) = under.and_then(|i: usize| all.get(i)) {
                    let (x, y, w, h) = picture.part(s, &all);
                    let to = |v: i32, long: i32, dots: f64| v as f64 / 256.0 / long.max(1) as f64 * dots;
                    *picture.pointer.lock().unwrap() = Some((x + to(e.i(at), s.w, w), y + to(e.i(at + 1), s.h, h)));
                }
            }
        }
        if read == 0 && given.contains(&true) && given.iter().zip(&gone).all(|(t, g)| *t || *g) {
            read = c.wire.new_id();
            c.wire.send(DISPLAY, 0, &[U(read)])?;
        }
        if !told && there.contains(&true) && there.iter().zip(&gone).all(|(t, g)| *t || *g) {
            told = true;
            seen();
        }
    }
    // The island says that it has drawn a moment before the desktop shows it: without this there
    // could be a frame of neither picture. The second frame from here is begun after the island's came.
    let end = Instant::now() + patience(200);
    for _ in 0..if leaving { 0 } else { 2 } {
        let mut waits = vec![];
        for ([surface, ..], _) in hung.iter().zip(&gone).filter(|(_, gone)| !**gone) {
            let frame = c.wire.new_id();
            c.wire.send(*surface, 3, &[U(frame)])?;
            c.wire.send(*surface, 9, &[I(0), I(0), I(1), I(1)])?;
            c.wire.send(*surface, 6, &[])?;
            waits.push(frame);
        }
        while !waits.is_empty() && Instant::now() < end {
            for e in c.wire.hear(Duration::from_millis(2))? {
                waits.retain(|frame| *frame != e.who);
            }
        }
    }
    for [surface, view, layer] in hung {
        c.wire.send(layer, 7, &[])?;
        c.wire.send(view, 0, &[])?;
        c.wire.send(surface, 0, &[])?;
    }
    // This arrives before the connection ends, even at a desktop that is busy just now.
    let _ = c.wire.settle();
    Ok(())
}

/// The picture over the old desktop. It ends when this is dropped, or with the desktop.
pub struct Over {
    enough: Arc<AtomicBool>,
    held: mpsc::Receiver<()>,
}
impl Over {
    /// Returns once the picture is on the screen, or after `patience` without it; the second
    /// value says which.
    pub fn put(
        client: mpsc::Receiver<Option<Client>>,
        env: Env,
        picture: &Arc<Picture>,
        patience: Duration,
    ) -> (Over, bool) {
        let enough = Arc::new(AtomicBool::new(false));
        let (tell, told) = mpsc::channel();
        let (picture, until) = (picture.clone(), enough.clone());
        let holding = beside(move || {
            let client = client.recv().ok().flatten().map_or_else(|| door(&env).and_then(|d| Client::new(&d)), Ok);
            let _ = client.and_then(|c| {
                cover(
                    c,
                    &picture,
                    true,
                    &|| {},
                    &|| {
                        let _ = tell.send(());
                    },
                    &|_| until.load(SeqCst),
                )
            });
        });
        let seen = told.recv_timeout(patience).is_ok();
        (Over { enough, held: holding }, seen)
    }
}
impl Drop for Over {
    fn drop(&mut self) {
        self.enough.store(true, SeqCst);
        // The window closes itself. A desktop that hangs never confirms it, so the wait is short.
        let _ = self.held.recv_timeout(Duration::from_millis(500));
    }
}

/// The sockets of desktops that are there, each with its inode: a new desktop takes the
/// name of the old one's socket.
pub fn doors() -> HashSet<(PathBuf, u64)> {
    let all = fs::read_dir(runtime()).into_iter().flatten().flatten();
    all.filter(|e| {
        e.file_name().to_string_lossy().starts_with("wayland-") && e.file_type().is_ok_and(|t| t.is_socket())
    })
    .filter_map(|e| Some((e.path(), e.metadata().ok()?.ino())))
    .collect()
}

/// Over a desktop that has only just been started: from the moment it accepts connections
/// until its island has the same picture on the screen. `old` are the sockets from before;
/// `tell` is told what happened, for the timeline.
pub fn arrive(
    old: &HashSet<(PathBuf, u64)>,
    picture: &Picture,
    given_up: &AtomicBool,
    laid: &dyn Fn(),
    tell: &dyn Fn(&str),
) -> io::Result<()> {
    let islands = Covered::listen()?;
    picture.shared()?;
    let end = Instant::now() + patience(15_000);
    // It may accept a connection before it has a screen or the protocol for this.
    let (c, display) = loop {
        if given_up.load(SeqCst) || Instant::now() > end {
            return Ok(());
        }
        let new = doors()
            .difference(old)
            .next()
            .and_then(|(d, _)| Some((Client::new(d).ok()?, d.file_name()?.to_string_lossy().into_owned())));
        match new.filter(|(c, _)| c.has(OUTPUT) && c.has(LAYERS)) {
            Some(new) => break new,
            None => thread::sleep(Duration::from_millis(3)),
        }
    };
    let drawn = std::cell::RefCell::new(vec![]);
    cover(c, picture, false, laid, &|| tell("picture held"), &|screens| {
        drawn.borrow_mut().extend(islands.more());
        given_up.load(SeqCst) || drawn.borrow().len() >= screens
    })?;
    let drawn = drawn.into_inner();
    if let Some(age) = drawn.first().and_then(|s| age(crate::parts::peer(s))) {
        timeline::mark_before("island begun", age);
    }
    tell(if drawn.is_empty() { ALONE } else { DRAWN });
    if let Some(pid) = lift(drawn, &islands, given_up, &display, tell) {
        forget();
        kill(pid, libc::SIGKILL);
        tell(HUNG);
    }
    Ok(())
}
/// How long a process has run already.
fn age(pid: i32) -> Option<Duration> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // Its name may have spaces and brackets; after it the time of its start is the twentieth.
    let ticks: u64 = stat.rsplit_once(')')?.1.split_whitespace().nth(19)?.parse().ok()?;
    let mut now = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    let each = unsafe {
        libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut now);
        libc::sysconf(libc::_SC_CLK_TCK).max(1) as u64
    };
    Duration::new(now.tv_sec as u64, now.tv_nsec as u32).checked_sub(Duration::from_millis(ticks * 1000 / each))
}
/// What the island says of its start as it lets go: "lifting", then words and when they were, in ms since 1970.
fn told_late(line: &str) -> Vec<(String, Duration)> {
    let now = std::time::UNIX_EPOCH.elapsed().unwrap_or_default();
    let mut words = line.split_whitespace().skip(1);
    let mut all = vec![];
    while let (Some(what), Some(at)) = (words.next(), words.next()) {
        if let Some(ago) = at.parse().ok().and_then(|ms| now.checked_sub(Duration::from_millis(ms))) {
            all.push((what.replace('_', " "), ago));
        }
    }
    all
}
/// Wait until nothing of the picture is left on any screen. The island says when it lets go
/// of it ("lifting"), and its connection ends when the last of it has faded. It has its own
/// limits for both (Curtain.qml). One that goes past them hangs, with a picture over
/// everything and nobody to take it away; so does one that never connected and does not
/// answer when it is asked. Returned is the pid of an island that hangs, so that it can be ended.
fn lift(
    drawn: Vec<UnixStream>,
    islands: &Covered,
    given_up: &AtomicBool,
    display: &str,
    tell: &dyn Fn(&str),
) -> Option<i32> {
    let mut end = Instant::now() + timeline::LIFT.patience();
    // Each with whether it has let go.
    let mut all: Vec<(UnixStream, bool)> = drawn.into_iter().map(|s| (s, false)).collect();
    let (mut came, mut lifted, mut said) = (false, false, false);
    loop {
        all.extend(islands.more().into_iter().map(|s| (s, false)));
        came |= !all.is_empty();
        all.retain_mut(|(s, let_go)| {
            let _ = s.set_nonblocking(true);
            let mut line = [0; 256];
            match (&*s).read(&mut line) {
                Ok(n) => {
                    *let_go |= n > 0;
                    // Each screen says the same.
                    if n > 0 && !std::mem::replace(&mut said, true) {
                        told_late(&String::from_utf8_lossy(&line[..n]))
                            .iter()
                            .for_each(|(what, ago)| timeline::mark_before(what, *ago));
                    }
                    n > 0
                }
                Err(e) => matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted),
            }
        });
        if given_up.load(SeqCst) {
            return None;
        }
        if came && !lifted && all.iter().all(|a| a.1) {
            lifted = true;
            end = Instant::now() + timeline::FADE.patience();
            tell(LIFTED);
        }
        if came && all.is_empty() {
            return None;
        }
        if Instant::now() > end {
            return all.first().map(|a| crate::parts::peer(&a.0)).or_else(|| deaf_island(display));
        }
        thread::sleep(Duration::from_millis(10));
    }
}
/// What the timeline says when the island shows the picture.
pub const DRAWN: &str = "island drawn";
/// It never showed it.
pub const ALONE: &str = "no island";
/// It lets go: the new desktop can be seen, and what is left of the picture fades.
pub const LIFTED: &str = "seen";
/// It never let go, and was ended.
pub const HUNG: &str = "island hung";

/// Do something that changes the whole screen under the island's curtain, which shows what
/// was there and then opens on what is there now. Without an island it is done all the same.
pub fn under_curtain<T>(env: &Env, change: impl FnOnce() -> T) -> T {
    let island = |words| crate::bridge::ui(words).is_ok();
    let screens = screens(env).map_or(1, |s| s.len());
    // The curtain may still be opening from the last time. It is stopped first, and only
    // then takes the new picture.
    let hold = || {
        let (door, end) = (Covered::listen().ok()?, Instant::now() + patience(900));
        let mut all = island("curtain").then(|| door.all(screens, end))??;
        timeline::mark("still");
        forget();
        if !take(env, &file()) {
            return None;
        }
        timeline::mark("picture");
        let (w, h) = size(&file())?;
        all.iter_mut().try_for_each(|s| s.write_all(format!("picture {w} {h}\n").as_bytes())).ok()?;
        let there = |s: &UnixStream| {
            s.set_nonblocking(false)
                .and_then(|()| s.set_read_timeout(Some(patience(600))))
                .and_then(|()| (&*s).read_exact(&mut [0; 6]))
        };
        all.iter().try_for_each(there).ok()?;
        Some(all)
    };
    let held = hold();
    timeline::mark(if held.is_some() { "curtain" } else { "no curtain" });
    let done = change();
    island("curtain off");
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small() -> Picture {
        // Two by two: red, green, blue, white.
        let mut b = b"P6\n2 2\n255\n".to_vec();
        b.extend([255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255]);
        Picture::read(b).unwrap()
    }
    #[test]
    fn a_picture_is_read_and_painted() {
        let mut to = [7; 24];
        small().paint((0.0, 0.0, 2.0, 2.0), &mut to, 2, 2, 12);
        assert_eq!(to[..12], [0, 0, 255, 255, 0, 255, 0, 255, 7, 7, 7, 7], "what is past the edge stays");
        assert_eq!(to[12..20], [255, 0, 0, 255, 255, 255, 255, 255]);
        // Twice as large, the right half alone.
        let mut to = [0; 64];
        small().paint((1.0, 0.0, 1.0, 2.0), &mut to, 4, 4, 16);
        assert_eq!((to[..4].to_vec(), to[60..].to_vec()), (vec![0, 255, 0, 255], vec![255; 4]));
    }
    #[test]
    fn the_island_says_how_its_start_went() {
        let ms = std::time::UNIX_EPOCH.elapsed().unwrap().as_millis();
        let all = told_late(&format!("lifting island_loaded {} wallpaper {}\n", ms - 500, ms - 200));
        assert_eq!((&all[0].0[..], &all[1].0[..]), ("island loaded", "wallpaper"));
        assert!(all[0].1 >= Duration::from_millis(500) && all[1].1 < Duration::from_millis(400), "{all:?}");
        assert!(told_late("lifting\n").is_empty() && told_late("lifting x\n").is_empty());
        assert!(age(std::process::id() as i32).is_some_and(|a| a < Duration::from_secs(600)));
    }
    #[test]
    fn the_pointer_is_on_one_screen_only() {
        let p =
            Picture { w: 400, h: 200, rgb: vec![], shared: OnceLock::new(), pointer: Mutex::new(Some((250.0, 50.0))) };
        assert_eq!(p.pointed((0.0, 0.0, 200.0, 200.0)), None);
        assert_eq!(p.pointed((200.0, 0.0, 200.0, 200.0)), Some((0.25, 0.25)));
        assert_eq!(small().pointed((0.0, 0.0, 2.0, 2.0)), None, "not known: it is left where it is");
    }
    #[test]
    fn one_colour_is_a_picture_too() {
        let (mut to, screen) = ([9; 24], Screen { w: 100, h: 50, ..Screen::default() });
        let p = Picture::plain([1, 2, 3]);
        p.paint(p.part(&screen, std::slice::from_ref(&screen)), &mut to, 2, 3, 8);
        assert!(to.chunks(4).all(|d| d == [3, 2, 1, 255]));
    }
    #[test]
    fn a_picture_in_use_is_not_old() {
        let now = std::time::SystemTime::now();
        assert!(!old(now - Duration::from_secs(30), now) && !old(now + Duration::from_secs(900), now));
        assert!(old(now - Duration::from_secs(900), now));
    }
    #[test]
    fn half_a_picture_is_none() {
        for b in [&b""[..], b"P6", b"P6\n2 2\n255\n", b"P5\n1 1\n255\nabc", b"P6\nx 1\n255\nabc", b"P6\n0 0\n255\nabc"]
        {
            assert!(Picture::read(b.to_vec()).is_none());
        }
    }
    #[test]
    fn each_screen_has_its_own_part() {
        let s = |x, y, w, h| Screen { x, y, w, h, ..Screen::default() };
        let all = [s(-100, 0, 100, 50), s(0, 0, 100, 100)];
        let p =
            Picture { w: 400, h: 200, rgb: vec![0; 400 * 200 * 3], shared: OnceLock::new(), pointer: Mutex::default() };
        assert_eq!(p.part(&all[0], &all), (0.0, 0.0, 200.0, 100.0));
        assert_eq!(p.part(&all[1], &all), (200.0, 0.0, 200.0, 200.0));
        // Never outside of it: the desktop would end the connection for that.
        let (x, y, w, h) = p.part(&s(500, 900, 100, 100), &all);
        assert!(x + w <= 400.0 && y + h <= 200.0 && w >= 1.0 && h >= 1.0);
    }
    #[test]
    fn windows_that_were_still_moving_do_not_glide_from_the_earlier_picture() {
        let picture = |at: usize| {
            let mut p = Picture { w: 200, h: 100, rgb: vec![20; 200 * 100 * 3], ..small() };
            (30..90).for_each(|y| p.rgb[(y * 200 + at) * 3..(y * 200 + at + 80) * 3].fill(200));
            p
        };
        let there = json!({"screens": [{"x": 0, "y": 0, "w": 200, "h": 100}],
            "windows": [{"x": 40, "y": 30, "w": 80, "h": 60}]});
        let mut later = picture(40);
        // The card, over a third of its upper edge.
        (20..45).for_each(|y| later.rgb[(y * 200 + 90) * 3..(y * 200 + 120) * 3].fill(90));
        assert!(picture(40).same_places(&later, &there));
        assert!(!picture(60).same_places(&later, &there));
        assert!(!small().same_places(&later, &there), "another size");
    }
    #[test]
    fn the_island_says_where_the_card_is() {
        let hear = |said: &str| {
            let (mut one, two) = UnixStream::pair().unwrap();
            one.write_all(said.as_bytes()).unwrap();
            drop(one);
            let mut card = Card::default();
            card.hear(two, Instant::now() + Duration::from_millis(200));
            card
        };
        assert_eq!(hear("bare\n640 52 320 82\n"), Card { bare: true, at: Some([640, 52, 320, 82]) });
        assert_eq!(hear("over\n-9 0 1 2\n"), Card { bare: false, at: Some([-9, 0, 1, 2]) });
        assert_eq!(hear("bare\n"), Card { bare: true, at: None }, "too late to be read");
        for odd in ["", "\n", "over\n1 2 3\n", "over\n1 2 3 4 5\n", "else\na 2 3 4\n"] {
            assert_eq!(hear(odd), Card::default(), "{odd:?}");
        }
    }
    #[test]
    fn the_picture_says_how_far_niri_has_scrolled() {
        // Two tiles of 60 by 60 on a ground of 200 by 100, 37 to the left of where they ought to be.
        let mut p = Picture {
            w: 200,
            h: 100,
            rgb: vec![20; 200 * 100 * 3],
            shared: OnceLock::new(),
            pointer: Mutex::default(),
        };
        for (from, colour) in [(63, 200), (133, 120)] {
            for y in 30..90 {
                p.rgb[(y * 200 + from) * 3..(y * 200 + from + 60) * 3].fill(colour);
            }
        }
        let screens = [json!({"x": 0, "y": 0, "w": 200, "h": 100})];
        let tiles = [json!({"x": 100, "y": 30, "w": 60, "h": 60}), json!({"x": 170, "y": 30, "w": 60, "h": 60})];
        assert_eq!(p.gone(&tiles, &screens), Some(-37));
        p.rgb.fill(20);
        assert_eq!(p.gone(&tiles, &screens), None, "nothing to go by");
        let desk = json!({"screens": [{"x": 0, "y": 0, "w": 200, "h": 100, "ws": 0}], "ws": [{"wins": [{"app": "a", "near": tiles[0]}]}]});
        assert!(seen(&desk, Some(&p))["windows"].as_array().unwrap().is_empty(), "better none than a wrong one");
    }
    #[test]
    fn only_windows_that_were_seen_glide() {
        let win = |id: &str, x: i32, w: i32, front: bool| json!({"id": id, "app": id, "title": "", "x": x, "y": 0, "w": w, "h": 100, "front": front});
        let desk = |first: Vec<Value>| json!({"screens": [{"x": 0, "y": 0, "w": 200, "h": 100, "ws": 1}], "ws": [{"wins": [win("away", 0, 50, true)]}, {"wins": first}]});
        let names = |d: &Value| {
            seen(d, None)["windows"]
                .as_array()
                .unwrap()
                .iter()
                .map(|w| w["app"].as_str().unwrap().to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            names(&desk(vec![win("a", 0, 100, true), win("b", 100, 100, false)])),
            ["b", "a"],
            "the one in front is on top"
        );
        assert_eq!(names(&desk(vec![win("full", 0, 200, true), win("behind", 0, 100, false)])), ["full"]);
        assert_eq!(names(&json!({})), Vec::<String>::new());
    }
}
