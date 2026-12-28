//! The stand-in: does in this process what the kernel does for a graphics card.
//!
//! Its shape is a recording of a real card (profile.rs). It enforces the rules of the kernel's
//! atomic API; what single drivers add to them are habits, each listed with its source in the
//! file `habits`. Every CRTC has vblanks at its mode's rate, so a frame appears when it would on a real
//! screen.
//!
//! Here is the card with all it knows, and what an order can do to it: screens that come and go, faults, sleep.
//!
//! - `calls.rs` answers every call of drm.h, `rules.rs` says which changes the kernel and the driver refuse.
//! - `frames.rs` brings a commit to the screen at its vblank, `buffers.rs` has the memory it shows.

mod buffers;
mod calls;
mod frames;
mod rules;

pub use buffers::{parts, yuv};
pub use calls::ioctl;
pub use frames::beats;

use crate::profile::{Kind, Profile, Screen};
use buffers::{Buf, Fb};
use calls::Sync;
use drm_sys::*;
use frames::Pipe;
use libc::{EACCES, EAGAIN, EBUSY, EINVAL, ENODEV, ENOMEM, ENOSPC, ERANGE, ETIMEDOUT};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::ffi::{CStr, CString};
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Condvar, Mutex, OnceLock, RwLock};
use std::time::Duration;

type State = HashMap<(u32, u32), u64>;
/// An error number, and the reason for the log.
type Refused = (i32, String);

struct Fault {
    what: String,
    how: i64,
    /// how many more times; none for always
    times: Option<u32>,
    /// it strikes once in this many tries, by chance
    one_in: u64,
}

pub struct Card {
    pub p: Profile,
    now: State,
    handles: HashMap<u32, Arc<Buf>>,
    pub inodes: HashMap<u64, Arc<Buf>>,
    fbs: HashMap<u32, Arc<Fb>>,
    blobs: HashMap<u32, Arc<Vec<u8>>>,
    syncs: HashMap<u32, Arc<Mutex<Sync>>>,
    tokens: HashMap<u64, Arc<Mutex<Sync>>>,
    pipes: HashMap<u32, Pipe>,
    pub screens: BTreeMap<u32, Option<Screen>>,
    next: u32,
    pub master: bool,
    client: [bool; 8],
    pub gone: bool,
    pub lost: u32,
    /// connectors whose link has to be trained again: the screen shows nothing until then
    pub broken: HashSet<u32>,
    faults: Vec<Fault>,
    seed: u64,
    pub counts: BTreeMap<String, u64>,
    /// where the card's events go
    pub events: i32,
    /// what udev is to tell: change or remove
    pub news: VecDeque<&'static str>,
    log: Option<std::fs::File>,
    /// what its lines in the log begin with; nothing for the first card
    pub name: String,
}

/// One card and where the program finds it.
pub struct Desk {
    pub card: Mutex<Card>,
    pub woken: Condvar,
    /// The program's ends of the card's file, by inode, so that a copy is known as well. Only the
    /// last is good; the others are of a card that was pulled out and put back.
    pub files: RwLock<Vec<(i32, u64)>>,
    /// /dev/dri/cardN, and renderD(128+N)
    pub number: u32,
    pub here: AtomicBool,
    /// What its PCI device says of `boot_vga`; none if it says nothing
    pub boot: Option<&'static CStr>,
    /// It has the file `boot_display`: drm_sysfs.c, for the one whose picture was there at the start
    pub boot_display: bool,
    pub places: Places,
    pub again: Box<dyn Fn(i32) -> Card + Send + std::marker::Sync>,
}
/// Its names, as udev gives them.
pub struct Places {
    pub sys: CString,
    pub node: CString,
    pub name: CString,
}
static DESKS: OnceLock<Vec<Desk>> = OnceLock::new();
/// The card that the program draws on: the last one it made a GBM device of.
pub static DRAWS_ON: AtomicUsize = AtomicUsize::new(0);

pub fn desks() -> &'static [Desk] {
    DESKS.get().map_or(&[], |d| d)
}
pub fn desk() -> Option<&'static Desk> {
    desks().get(DRAWS_ON.load(SeqCst))
}
pub fn set(all: Vec<Desk>) {
    let _ = DESKS.set(all);
}

pub fn clock() -> Duration {
    // SAFETY: a plain call that fills the value it is given.
    let mut t = unsafe { std::mem::zeroed::<libc::timespec>() };
    unsafe { libc::syscall(libc::SYS_clock_gettime, libc::CLOCK_MONOTONIC, &mut t) };
    Duration::new(t.tv_sec as u64, t.tv_nsec as u32)
}

pub fn errno(name: &str) -> Option<i32> {
    Some(match name {
        "ENOMEM" => ENOMEM,
        "ENOSPC" => ENOSPC,
        "EINVAL" => EINVAL,
        "EBUSY" => EBUSY,
        "EACCES" => EACCES,
        "ERANGE" => ERANGE,
        "ENODEV" => ENODEV,
        "EIO" => libc::EIO,
        "EINTR" => libc::EINTR,
        "EAGAIN" => EAGAIN,
        "ETIMEDOUT" => ETIMEDOUT,
        _ => return None,
    })
}
const TEST: u32 = 0x100;
const NONBLOCK: u32 = 0x200;
const MODESET: u32 = 0x400;
const EVENT: u32 = 1;
const ASYNC: u32 = 2;

fn no<T>(errno: i32, why: impl Into<String>) -> Result<T, Refused> {
    Err((errno, why.into()))
}

impl Card {
    pub fn new(p: Profile, screens: &[Screen], events: i32, log: Option<std::fs::File>, seed: u64) -> Card {
        let pipes = p.all(Kind::Crtc).map(|c| (c.id, Pipe::default())).collect();
        // 18: a writeback connector, which never has a screen
        let plugs: Vec<u32> = p.all(Kind::Connector).filter(|c| c.sort != 18).map(|c| c.id).collect();
        let hung = plugs.iter().enumerate().map(|(n, c)| (*c, screens.get(n).copied())).collect();
        let mut card = Card {
            now: p.values.clone(),
            blobs: p.blobs.iter().map(|(n, b)| (*n, Arc::new(b.clone()))).collect(),
            p,
            handles: HashMap::new(),
            inodes: HashMap::new(),
            fbs: HashMap::new(),
            syncs: HashMap::new(),
            tokens: HashMap::new(),
            pipes,
            screens: hung,
            next: 100_000,
            master: true,
            client: [false; 8],
            gone: false,
            lost: 0,
            broken: HashSet::new(),
            faults: vec![],
            seed: seed | 1,
            counts: BTreeMap::new(),
            events,
            news: VecDeque::new(),
            log,
            name: String::new(),
        };
        plugs.into_iter().for_each(|c| card.name_screen(c));
        card
    }

    pub fn say(&mut self, text: &str) {
        if let Some(l) = &mut self.log {
            let _ = writeln!(l, "{}{text}", self.name);
        }
    }
    pub fn count(&mut self, what: &str) {
        *self.counts.entry(what.into()).or_default() += 1;
    }
    fn new_id(&mut self) -> u32 {
        self.next += 1;
        self.next
    }
    fn blob(&mut self, bytes: Vec<u8>) -> u32 {
        let id = self.new_id();
        self.blobs.insert(id, Arc::new(bytes));
        id
    }
    /// Every connector by the kernel's name for it (drm_connector.c, drm_connector_enum_list), and whether it has a screen.
    pub fn plug_names(&self) -> Vec<(String, bool)> {
        const NAMES: [&str; 21] = [
            "Unknown",
            "VGA",
            "DVI-I",
            "DVI-D",
            "DVI-A",
            "Composite",
            "SVIDEO",
            "LVDS",
            "Component",
            "DIN",
            "DP",
            "HDMI-A",
            "HDMI-B",
            "TV",
            "eDP",
            "Virtual",
            "DSI",
            "DPI",
            "Writeback",
            "SPI",
            "USB",
        ];
        let plugs: Vec<_> = self.p.all(Kind::Connector).collect();
        self.screens
            .iter()
            .map(|(id, screen)| {
                let sort = plugs.iter().find(|p| p.id == *id).unwrap().sort;
                let n = plugs.iter().filter(|p| p.sort == sort).position(|p| p.id == *id).unwrap() + 1;
                (format!("{}-{n}", NAMES[sort as usize]), screen.is_some())
            })
            .collect()
    }
    fn name_screen(&mut self, plug: u32) {
        let edid = self.screens[&plug].map_or(0, |s| self.blob(s.edid()) as u64);
        if let Some(p) = self.p.find(plug, "EDID") {
            self.now.insert((plug, p), edid);
        }
    }
    pub fn plug(&mut self, n: usize, screen: Option<Screen>) {
        if let Some(plug) = self.screens.keys().nth(n).copied() {
            self.screens.insert(plug, screen);
            self.name_screen(plug);
            self.news.push_back("change");
        }
    }

    /// The driver learned something new about a screen, such as that it supports a variable refresh rate.
    pub fn has(&mut self, n: usize, name: &str, value: u64) -> bool {
        let at = self.screens.keys().nth(n).and_then(|plug| Some((*plug, self.p.find(*plug, name)?)));
        if let Some(at) = at {
            self.now.insert(at, value);
        }
        self.news.push_back("change");
        at.is_some()
    }

    /// The driver loses the DisplayPort link to a screen and says so: `link-status` is bad, the
    /// screen gets nothing, and the program has to set its mode again (drm_connector.c).
    pub fn unlink(&mut self, n: usize) {
        let Some(plug) = self.screens.keys().nth(n).copied() else { return };
        if let Some(p) = self.p.find(plug, "link-status") {
            self.now.insert((plug, p), 1);
        }
        self.broken.insert(plug);
        self.news.push_back("change");
    }

    /// `WHAT HOW [xN | 1/N | always]`, once unless it says otherwise.
    pub fn fault(&mut self, words: &[&str]) -> bool {
        let [what, how, rest @ ..] = words else { return false };
        let how = match (errno(how), how.parse()) {
            (Some(e), _) => e as i64,
            (_, Ok(n)) => n,
            _ => ["lost", "stuck", "twice"].iter().position(|h| h == how).map_or(-1, |n| n as i64),
        };
        let (mut times, mut one_in) = (Some(1), 1);
        match rest.first() {
            Some(&"always") => times = None,
            Some(w) if w.starts_with('x') => times = w[1..].parse().ok(),
            Some(w) if w.starts_with("1/") => (times, one_in) = (None, w[2..].parse().unwrap_or(1)),
            _ => {}
        }
        self.faults.push(Fault { what: what.to_string(), how, times, one_in });
        how >= 0
    }
    /// The program opens the card. A sleeping card wakes for it, which takes a while.
    pub fn opened(&mut self) -> Result<Duration, i32> {
        self.count("times it was opened");
        if let Some(e) = self.hit("open") {
            return Err(e as i32);
        }
        Ok(Duration::from_millis(self.hit("wake").unwrap_or(0) as u64))
    }
    pub fn no_faults(&mut self) {
        self.faults.clear();
    }
    /// Is this the time for a fault of this kind?
    fn hit(&mut self, what: &str) -> Option<i64> {
        let n = self.faults.iter().position(|f| f.what == what)?;
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        if !self.seed.is_multiple_of(self.faults[n].one_in) {
            return None;
        }
        let how = self.faults[n].how;
        if let Some(t) = &mut self.faults[n].times {
            *t -= 1;
            if *t == 0 {
                self.faults.remove(n);
            }
        }
        self.count(&format!("fault {what}"));
        Some(how)
    }
    fn trip(&mut self, what: &str) -> Result<(), Refused> {
        self.hit(what).map_or(Ok(()), |e| no(e as i32, format!("the fault that was asked for: {what}")))
    }

    fn val(&self, s: &State, object: u32, name: &str) -> u64 {
        self.p.find(object, name).and_then(|p| s.get(&(object, p)).copied()).unwrap_or(0)
    }
    fn num(&self, s: &State, object: u32, name: &str) -> i64 {
        self.val(s, object, name) as i64
    }
    fn mode(&self, s: &State, crtc: u32) -> Option<drm_mode_modeinfo> {
        let b = self.blobs.get(&(self.val(s, crtc, "MODE_ID") as u32))?;
        // SAFETY: looked at when it was set: exactly as long as a mode.
        (b.len() == size_of::<drm_mode_modeinfo>())
            .then(|| unsafe { b.as_ptr().cast::<drm_mode_modeinfo>().read_unaligned() })
    }
    fn index(&self, crtc: u32) -> u32 {
        self.p.all(Kind::Crtc).position(|c| c.id == crtc).unwrap_or(31) as u32
    }

    pub fn shown_by(&self) -> String {
        self.screens
            .keys()
            .filter_map(|p| self.pipes.get(&(self.val(&self.now, *p, "CRTC_ID") as u32)))
            .map(|p| p.came.to_string())
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Another program gets the screens, or Minato gets them back.
    pub fn hand_over(&mut self, ours: bool) {
        self.master = ours;
        if !ours && self.p.habit("away-turns-off") > 0 {
            self.all_off();
        }
    }
    /// The driver turns everything off by itself.
    pub fn all_off(&mut self) {
        for ((_, p), v) in self.now.iter_mut() {
            if matches!(self.p.props[p].name.as_str(), "ACTIVE" | "MODE_ID" | "FB_ID" | "CRTC_ID") {
                *v = 0;
            }
        }
        let now = self.now.clone();
        self.pipes.values_mut().for_each(|p| (p.shown, p.fbs, p.looks, p.beat) = (now.clone(), vec![], vec![], None));
    }

    /// Every buffer loses what was in it, as with NVIDIA's driver over a sleep.
    pub fn forget(&mut self) {
        for b in self.inodes.values() {
            // SAFETY: the whole of a mapping of ours.
            unsafe { std::ptr::write_bytes(b.map, 0xa5, b.size) };
        }
        // so that this does not count as drawing by the program
        self.pipes.values_mut().for_each(|p| p.looks = p.fbs.iter().map(|(n, f)| (*n, f.look())).collect());
    }
}
