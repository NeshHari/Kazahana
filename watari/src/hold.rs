//! Between two desktops nobody draws, and Linux shows its text console for up to a second:
//! in a bright room, a black flash. So Watari puts its picture on the graphics card itself
//! the moment the old desktop lets go of the card, and it stays there until the new desktop
//! shows its own.
//!
//! It uses what every card understands: a "dumb" buffer, and the mode the screen has already.
//! Whoever opens the card while nobody is its master becomes the master. Watari gives that
//! back just before the new desktop starts (`Held::let_go`) and does not touch the card
//! again; the picture stays for as long as it is in the card's memory.
//!
//! The pointer is painted into it, where it last was: no desktop is there to draw it (`Held::point`).
//!
//! Normally `watari seat` has the card for all desktops (seat.rs), shows the picture between
//! two of them, and the screen never goes off. The rest here is for when it could not start.
//!
//! Two moments remain in which the picture cannot be shown. The old desktop switches its
//! screen off as it ends; that is over as soon as the card is free. And the console, given
//! its terminal back, paints over whoever has the card. So the console gets no text and only
//! the main colour of the picture (`Console`), and so does the background of the next
//! desktop (`ground`), until the picture lies over it.

use crate::pointer::Arrow;
use crate::still::{Picture, Screen};
use crate::util::{config, write};
use crate::wm::Wm;
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

#[repr(C)]
#[derive(Clone, Copy)]
struct Mode {
    clock: u32,
    /// Width first, height sixth.
    timing: [u16; 10],
    rest: [u32; 3],
    name: [u8; 32],
}
#[repr(C)]
struct Resources {
    ids: [u64; 4],
    /// Buffers, crtcs, connectors, encoders.
    counts: [u32; 4],
    limits: [u32; 4],
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Crtc {
    connectors: u64,
    count: u32,
    id: u32,
    buffer: u32,
    x: u32,
    y: u32,
    gamma: u32,
    valid: u32,
    mode: Mode,
}
#[repr(C)]
struct Connector {
    lists: [u64; 4],
    /// Modes, properties, encoders.
    counts: [u32; 3],
    encoder: u32,
    id: u32,
    kind: u32,
    nth: u32,
    rest: [u32; 5],
}
#[repr(C)]
struct Encoder {
    id: u32,
    kind: u32,
    crtc: u32,
    could: [u32; 2],
}
#[repr(C)]
struct Buffer {
    id: u32,
    w: u32,
    h: u32,
    pitch: u32,
    bits: u32,
    depth: u32,
    handle: u32,
}
#[repr(C)]
struct Dumb {
    h: u32,
    w: u32,
    bits: u32,
    flags: u32,
    handle: u32,
    pitch: u32,
    size: u64,
}
#[repr(C)]
struct Pointer {
    flags: u32,
    crtc: u32,
    /// Place and size.
    at: [i32; 4],
    handle: u32,
}
#[repr(C)]
struct Map {
    handle: u32,
    pad: u32,
    offset: u64,
}

const SET_MASTER: u64 = 0x641e;
const DROP_MASTER: u64 = 0x641f;
const fn both<T>(n: u64) -> u64 {
    3 << 30 | (size_of::<T>() as u64) << 16 | 0x6400 | n
}
fn call<T>(card: &impl AsRawFd, what: u64, with: &mut T) -> io::Result<()> {
    if unsafe { libc::ioctl(card.as_raw_fd(), what as _, with as *mut T) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}
fn zero<T>() -> T {
    // Safe: every struct here is only numbers, for which zero is valid.
    unsafe { std::mem::zeroed() }
}

/// The kernel's names for the kinds of connectors; every desktop names its screens with them.
const KINDS: [&str; 21] = [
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

/// A screen that is on: its name, its connector and crtc, and its mode.
struct Lit {
    name: String,
    connector: u32,
    crtc: u32,
    mode: Mode,
}
fn lit(card: &fs::File) -> io::Result<Vec<Lit>> {
    let mut r: Resources = zero();
    call(card, both::<Resources>(0xa0), &mut r)?;
    let mut ids = vec![0u32; r.counts[2] as usize];
    let mut again: Resources = zero();
    again.counts[2] = r.counts[2];
    again.ids[2] = ids.as_mut_ptr() as u64;
    call(card, both::<Resources>(0xa0), &mut again)?;
    let mut all = vec![];
    for id in ids {
        // Room for one mode: asked for none, the kernel would probe the screen again, which is slow.
        let mut mode: Mode = zero();
        let mut c: Connector = zero();
        (c.id, c.counts[0], c.lists[1]) = (id, 1, &mut mode as *mut Mode as u64);
        if call(card, both::<Connector>(0xa7), &mut c).is_err() || c.encoder == 0 {
            continue;
        }
        let mut e: Encoder = zero();
        e.id = c.encoder;
        let mut crtc: Crtc = zero();
        if call(card, both::<Encoder>(0xa6), &mut e).is_err() || e.crtc == 0 {
            continue;
        }
        crtc.id = e.crtc;
        if call(card, both::<Crtc>(0xa1), &mut crtc).is_ok() && crtc.valid != 0 {
            all.push(Lit {
                name: format!("{}-{}", KINDS.get(c.kind as usize).unwrap_or(&"Unknown"), c.nth),
                connector: id,
                crtc: e.crtc,
                mode: crtc.mode,
            });
        }
    }
    Ok(all)
}

/// A screen the picture is for: its connector, and the call that shows it there.
struct Shown {
    connector: u32,
    crtc: Crtc,
}
impl Shown {
    fn put(&mut self, card: &impl AsRawFd) -> io::Result<()> {
        self.crtc.connectors = &self.connector as *const u32 as u64;
        call(card, both::<Crtc>(0xa2), &mut self.crtc)
    }
    /// As a line for the process that has the seat, which shows it with the old desktop's rights (seat.rs).
    fn said(&self, card: &Path) -> String {
        // Safe: numbers without a gap between them.
        let bytes = unsafe { std::slice::from_raw_parts(&self.crtc as *const Crtc as *const u8, size_of::<Crtc>()) };
        format!(
            "{} {} {}",
            card.display(),
            self.connector,
            bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
        )
    }
}
/// Reads a line of `Shown::said`: the card, and what shows the picture there. That also hides the
/// old desktop's own pointer: ours is in the picture.
pub fn heard(line: &str) -> Option<(String, impl Fn(&std::os::fd::OwnedFd) -> io::Result<()> + use<>)> {
    let mut words = line.split(' ');
    let (path, connector, hex) = (words.next()?, words.next()?.parse().ok()?, words.next()?);
    if hex.len() != size_of::<Crtc>() * 2 || !hex.is_ascii() {
        return None;
    }
    let bytes: Vec<u8> =
        (0..size_of::<Crtc>()).map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok()).collect::<Option<_>>()?;
    // Safe: as many bytes as it has, all of them numbers.
    let crtc: Crtc = unsafe { std::ptr::read_unaligned(bytes.as_ptr() as *const Crtc) };
    let put = move |card: &std::os::fd::OwnedFd| {
        Shown { connector, crtc }.put(card)?;
        let mut none: Pointer = zero();
        (none.flags, none.crtc) = (1, crtc.id);
        let _ = call(card, both::<Pointer>(0xa3), &mut none);
        Ok(())
    };
    Some((path.into(), put))
}
/// Where the picture for a screen lies in the memory of the card, so that the pointer can be painted into it.
struct Dots {
    dumb: Dumb,
    /// The part of the picture that is on this screen.
    part: (f64, f64, f64, f64),
    /// Read and scaled before it is needed: at that moment nothing may take long.
    arrow: Option<Arrow>,
}
impl Dots {
    fn with(&self, card: &fs::File, paint: impl FnOnce(&mut [u8], usize, usize, usize)) -> io::Result<()> {
        let mut m: Map = zero();
        m.handle = self.dumb.handle;
        call(card, both::<Map>(0xb3), &mut m)?;
        let size = self.dumb.size as usize;
        // Safe: the kernel gives as many bytes as the buffer has, or fails, and nobody else has them.
        unsafe {
            let (read, shared) = (libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED);
            let at = libc::mmap(std::ptr::null_mut(), size, read, shared, card.as_raw_fd(), m.offset as _);
            if at == libc::MAP_FAILED {
                return Err(io::Error::last_os_error());
            }
            let dots = std::slice::from_raw_parts_mut(at as *mut u8, size);
            paint(dots, self.dumb.w as usize, self.dumb.h as usize, self.dumb.pitch as usize);
            libc::munmap(at, size);
        }
        Ok(())
    }
}
/// One graphics card. The picture is in its memory before the old desktop goes, so that
/// showing it takes a single call.
struct Card {
    path: PathBuf,
    /// The pictures are there for as long as this is open.
    memory: fs::File,
    screens: Vec<Shown>,
    dots: Vec<Dots>,
    /// Open while we are the card's master.
    master: Option<fs::File>,
}
impl Card {
    /// Wait until nobody has the card, and show the picture on it.
    fn seize(&mut self, end: Instant) -> io::Result<()> {
        let card = loop {
            // If another console is in front, the picture would lie over that one, with nobody
            // to take it away.
            if !in_front() {
                return Err(io::Error::other("another console is in front"));
            }
            let card = open(&self.path)?;
            if call(&card, SET_MASTER, &mut 0u64).is_ok() {
                break card;
            }
            if Instant::now() > end {
                return Err(io::Error::other("the graphics card was not released in time"));
            }
            std::thread::sleep(Duration::from_millis(1));
        };
        self.master = Some(card);
        self.put()
    }
    fn put(&mut self) -> io::Result<()> {
        let Some(card) = &self.master else { return Ok(()) };
        self.screens.iter_mut().try_for_each(|s| s.put(card))
    }
    /// Whether a screen shows something other than what was put there.
    fn lost(&self) -> bool {
        self.master.as_ref().is_some_and(|card| {
            self.screens.iter().any(|s| {
                let mut now: Crtc = zero();
                now.id = s.crtc.id;
                call(card, both::<Crtc>(0xa1), &mut now).is_ok() && now.buffer != s.crtc.buffer
            })
        })
    }
}

/// The picture for every screen. It stays while this lives, until a desktop draws
/// something else.
pub struct Held(Vec<Card>);
impl Held {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    /// Paint the pointer where it is now, just before the picture is shown. The next desktop shows its own in
    /// the same place (still.rs). Without this there was none for half a second.
    pub fn point(&self, picture: &Picture) {
        for card in &self.0 {
            for dots in &card.dots {
                let Some((arrow, (x, y))) = dots.arrow.as_ref().zip(picture.pointed(dots.part)) else { continue };
                let _ = dots.with(&card.memory, |to, w, h, pitch| {
                    arrow.paint((x * w as f64, y * h as f64), to, w, h, pitch);
                });
            }
        }
    }
    /// Take over from the desktop that is leaving, or has left.
    pub fn show(&mut self, patience: Duration) -> io::Result<()> {
        let end = Instant::now() + patience;
        self.0.iter_mut().try_for_each(|c| c.seize(end))?;
        // About now the seat of the old desktop is cleaned up. The console gets its terminal
        // back and paints over everything, whoever has the card. It does that only once, so
        // putting the picture there again is enough.
        let (seat, mut paint) = (Instant::now() + Duration::from_millis(250), None);
        while Instant::now() < paint.unwrap_or(seat) {
            if !in_front() {
                self.let_go();
                return Err(io::Error::other("another console came to the front"));
            }
            if self.0.iter().any(Card::lost) {
                return self.0.iter_mut().try_for_each(Card::put);
            }
            if paint.is_none() && console_is_back() {
                paint = Some(Instant::now() + Duration::from_millis(25));
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        Ok(())
    }
    /// The pictures, one line for each screen.
    pub fn said(&self) -> String {
        self.0.iter().flat_map(|c| c.screens.iter().map(|s| s.said(&c.path))).collect::<Vec<_>>().join("\n")
    }
    /// Free the card for the next desktop, and leave it alone from then on: a desktop that
    /// asks for it while somebody else has it stays without a screen.
    pub fn let_go(&mut self) {
        for card in self.0.iter_mut().filter_map(|c| c.master.take()) {
            let _ = call(&card, DROP_MASTER, &mut 0u64);
        }
    }
}
/// Whether this session's console is the one in front, and not another one (Ctrl+Alt+F3).
/// If that cannot be told, it is.
pub fn in_front() -> bool {
    front(crate::util::var("XDG_VTNR").as_deref(), fs::read_to_string("/sys/class/tty/tty0/active").ok().as_deref())
}
fn front(mine: Option<&str>, active: Option<&str>) -> bool {
    mine.zip(active).is_none_or(|(mine, active)| active.trim() == format!("tty{mine}"))
}
/// Whether a screen is plugged in. If no card can say, as in a window, there is one.
pub fn plugged_in() -> bool {
    let plugs: Vec<String> = fs::read_dir("/sys/class/drm")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| fs::read_to_string(e.path().join("status")).ok())
        .collect();
    plugs.is_empty() || plugs.iter().any(|s| s.trim() == "connected")
}
/// Whether the text console has its terminal again (KDGETMODE says 0). Without a console
/// nobody paints.
fn console_is_back() -> bool {
    let Ok(tty) = fs::File::open("/dev/tty") else { return true };
    let mut mode: libc::c_int = 0;
    unsafe { libc::ioctl(tty.as_raw_fd(), 0x4b3b, &mut mode) != 0 || mode == 0 }
}

/// Red, green, blue.
pub type Colour = [u8; 3];
/// The most common colour of a picture.
pub fn main_colour(picture: &Picture) -> Colour {
    let (w, h) = (96, 54);
    let mut dots = vec![0; w * h * 4];
    picture.paint((0.0, 0.0, picture.w as f64, picture.h as f64), &mut dots, w, h, w * 4);
    most(&dots)
}
/// From pixels of four bytes: blue, green, red, unused. Colours that are nearly the same count
/// as one, and the result is their average.
fn most(dots: &[u8]) -> Colour {
    let mut all: BTreeMap<Colour, ([u32; 3], u32)> = BTreeMap::new();
    for dot in dots.chunks_exact(4) {
        let colour = [dot[2], dot[1], dot[0]];
        let (sum, n) = all.entry(colour.map(|v| v >> 5)).or_default();
        for (s, v) in sum.iter_mut().zip(colour) {
            *s += v as u32;
        }
        *n += 1;
    }
    all.values().max_by_key(|(_, n)| *n).map_or([0; 3], |(sum, n)| sum.map(|s| (s / n) as u8))
}
/// The background of the current theme, for when there is no picture.
pub fn of_theme() -> Option<Colour> {
    read(crate::theme::data(&crate::theme::now())["roles"]["ground"].as_str()?)
}
fn read(text: &str) -> Option<Colour> {
    let n = text.strip_prefix('#').filter(|t| t.len() == 6).and_then(|t| u32::from_str_radix(t, 16).ok())?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}
fn hex([r, g, b]: Colour) -> String {
    format!("{r:02x}{g:02x}{b:02x}")
}

/// The background the next desktop shows until the picture lies over it, told in the way each
/// understands: Minato (MINATO_GROUND) and Hyprland (hyprland.lua) as they start, niri in a file.
pub fn ground(wm: Wm, colour: Colour, c: &mut Command) {
    match wm {
        Wm::Xmonad => {
            c.env("MINATO_GROUND", hex(colour));
        }
        Wm::Hyprland => {
            c.env("WATARI_GROUND", hex(colour));
        }
        Wm::Niri => drop(write(&niri_ground(), &for_niri(Some(colour)))),
    }
}
/// The picture has gone: niri's overview shows the theme's own background again.
pub fn ground_again(wm: Wm) {
    if wm == Wm::Niri {
        let _ = write(&niri_ground(), &for_niri(None));
    }
}
fn niri_ground() -> PathBuf {
    config().join("niri/ground.kdl")
}
fn for_niri(colour: Option<Colour>) -> String {
    let what = colour.map(|c| format!("overview {{\n    backdrop-color \"#{}\"\n}}\n", hex(c))).unwrap_or_default();
    format!("// Written by Watari on the way from one desktop to another (watari/src/hold.rs).\n{what}")
}

/// The text console under the desktops, with no text and in one colour. It is not visible
/// while a desktop has the terminal, but it is what the console paints when it gets the terminal
/// back. When this is dropped, the console has its own colours again.
///
/// Minato's guard does the same in black, for a crash while the screens are locked, and
/// restores the colours as it ends (minato/src/guard.rs). Just between two desktops that would
/// be black, or the old text. So the colour is set `again` once the old desktop has gone, and
/// what the next one's guard has made black is left to that guard (`leave_it`).
pub struct Console {
    tty: fs::File,
    colour: Colour,
    /// Whether it is up to us to restore the console's colours.
    ours: bool,
}
impl Console {
    /// None where there is no such console, as in a window or over ssh.
    pub fn hide(colour: Colour) -> Option<Console> {
        let mut console = Console::of(colour)?;
        console.again();
        Some(console)
    }
    fn of(colour: Colour) -> Option<Console> {
        // Ctrl+S may have stopped it: do not wait for that.
        let tty = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(libc::O_NONBLOCK | libc::O_NOCTTY)
            .open("/dev/tty")
            .ok()?;
        let mut mode: libc::c_int = 0;
        if unsafe { libc::ioctl(tty.as_raw_fd(), 0x4b3b, &mut mode) } != 0 {
            return None;
        }
        Some(Console { tty, colour, ours: true })
    }
    /// The kernel takes new colours only while nobody has the card, and paints with the last it
    /// took. So they are set again between two desktops, ready for when the next one ends: Hyprland
    /// gives the terminal back some 50 ms before the card.
    pub fn again(&mut self) {
        let _ = self.tty.write_all(plain(self.colour).as_bytes());
    }
    /// Somebody else has the console by now.
    pub fn leave_it(mut self) {
        self.ours = false;
    }
}
impl Drop for Console {
    fn drop(&mut self) {
        if self.ours {
            // Inverting the screen and back makes it draw its text again.
            let _ = self.tty.write_all(b"\x1b]R\x1b[?25h\x1b[?5h\x1b[?5l");
        }
    }
}
/// At the end of the session, when no desktop has the card and the kernel takes colours again:
/// give the console its own colours back, so that nothing is printed in those of a picture. The
/// text on it stays.
pub fn console_as_ever() {
    drop(Console::of([0; 3]));
}
/// Background and text in the same colour, because Watari itself prints there during a crossing;
/// no cursor, and an empty screen (console_codes(4)).
fn plain(colour: Colour) -> String {
    let c = hex(colour);
    format!("\x1b]P0{c}\x1b]P7{c}\x1b[0m\x1b[?25l\x1b[H\x1b[2J")
}

/// Hyprland shows an empty, black picture first. This library, loaded into it, keeps ours on the
/// card instead, until the file `veil` is gone (watari/veil).
pub const VEIL: &str = "/usr/local/lib/watari/veil.so";
fn veil_file() -> PathBuf {
    crate::util::runtime().join("watari/veil")
}
/// Whether it is there and has been told to.
pub fn veil(c: &mut Command) -> bool {
    let file = veil_file();
    c.env("WATARI_VEIL", &file);
    Path::new(VEIL).is_file() && write(&file, "").is_ok()
}
/// Our picture lies over the new desktop: from here on it shows its own.
pub fn unveil() {
    let _ = fs::remove_file(veil_file());
}

/// Whether there is a card to hold: not where Watari itself runs in a window or without a screen.
pub fn on_a_card() -> bool {
    use crate::util::var;
    var("WAYLAND_DISPLAY").is_none() && var("DISPLAY").is_none() && var("WLR_BACKENDS").is_none()
}
fn cards() -> Vec<PathBuf> {
    let mut all: Vec<_> = fs::read_dir("/dev/dri")
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("card")))
        .collect();
    all.sort();
    all
}
fn open(path: &Path) -> io::Result<fs::File> {
    fs::OpenOptions::new().read(true).write(true).open(path)
}

/// Paint the picture into the memory of every card, for the screens that are on.
pub fn prepare(picture: &Picture, screens: &[Screen]) -> Held {
    let one = |path: PathBuf| -> Option<Card> {
        let memory = open(&path).ok()?;
        // If the desktop has crashed already, nobody had the card and opening it made us its
        // master. This file stays open, so give that up, or neither we nor the next desktop
        // could have it.
        let _ = call(&memory, DROP_MASTER, &mut 0u64);
        let (shown, dots): (Vec<Shown>, Vec<Dots>) = lit(&memory)
            .ok()?
            .into_iter()
            .filter_map(|l| {
                let s = screens.iter().find(|s| s.name == l.name && !s.turned)?;
                draw(&memory, l, picture, s, picture.part(s, screens)).ok()
            })
            .unzip();
        (!shown.is_empty()).then_some(Card { path, memory, screens: shown, dots, master: None })
    };
    Held(cards().into_iter().filter_map(one).collect())
}
fn draw(
    card: &fs::File,
    l: Lit,
    picture: &Picture,
    of: &Screen,
    part: (f64, f64, f64, f64),
) -> io::Result<(Shown, Dots)> {
    let (w, h) = (l.mode.timing[0] as u32, l.mode.timing[5] as u32);
    let mut dumb: Dumb = zero();
    (dumb.w, dumb.h, dumb.bits) = (w, h, 32);
    call(card, both::<Dumb>(0xb2), &mut dumb)?;
    let arrow = crate::pointer::arrow(w as f64 / of.w.max(1) as f64);
    let dots = Dots { dumb, part, arrow };
    dots.with(card, |to, w, h, pitch| picture.paint(part, to, w, h, pitch))?;
    let mut b = Buffer { id: 0, w, h, pitch: dots.dumb.pitch, bits: 32, depth: 24, handle: dots.dumb.handle };
    call(card, both::<Buffer>(0xae), &mut b)?;
    let crtc = Crtc { connectors: 0, count: 1, id: l.crtc, buffer: b.id, x: 0, y: 0, gamma: 0, valid: 1, mode: l.mode };
    Ok((Shown { connector: l.connector, crtc }, dots))
}

#[cfg(test)]
mod tests {
    use super::*;
    // The kernel reads these byte by byte: drm_mode.h.
    #[test]
    fn as_large_as_the_kernel_has_them() {
        assert_eq!(
            [
                size_of::<Mode>(),
                size_of::<Resources>(),
                size_of::<Crtc>(),
                size_of::<Connector>(),
                size_of::<Encoder>(),
                size_of::<Buffer>(),
                size_of::<Dumb>(),
                size_of::<Map>()
            ],
            [68, 64, 104, 80, 20, 28, 32, 16]
        );
        assert_eq!(both::<Crtc>(0xa2), 0xc068_64a2);
        assert_eq!(both::<Dumb>(0xb2), 0xc020_64b2);
        assert_eq!(both::<Pointer>(0xa3), 0xc01c_64a3);
    }
    #[test]
    fn a_picture_is_told_to_who_has_the_card() {
        let mut crtc: Crtc = zero();
        (crtc.id, crtc.buffer, crtc.mode.timing[0]) = (51, 97, 1280);
        let line = Shown { connector: 38, crtc }.said(Path::new("/dev/dri/card1"));
        assert!(line.starts_with("/dev/dri/card1 38 0000"));
        let (path, put) = heard(&line).unwrap();
        assert_eq!(path, "/dev/dri/card1");
        // A file that is no graphics card is refused.
        assert!(put(&fs::File::open("/dev/null").unwrap().into()).is_err());
        for no in [
            "",
            "/dev/dri/card1",
            "/dev/dri/card1 x 00",
            "/dev/dri/card1 38 00",
            &line[..line.len() - 1],
            &line.replace("33", "é"),
        ] {
            assert!(heard(no).is_none(), "{no}");
        }
    }
    #[test]
    fn the_console_in_front() {
        assert!(
            front(Some("2"), Some("tty2\n")) && !front(Some("2"), Some("tty3\n")) && !front(Some("2"), Some("tty20\n"))
        );
        assert!(front(None, Some("tty3\n")) && front(Some("2"), None));
    }
    #[test]
    fn the_colour_there_is_most_of() {
        // Blue, green, red: two that are nearly the same against one that is different.
        let dots: Vec<u8> = [[30, 20, 10, 255], [30, 22, 12, 255], [255, 255, 255, 255]].concat();
        assert_eq!(most(&dots), [11, 21, 30]);
        assert_eq!(most(&[]), [0; 3]);
        assert_eq!((read("#10131e"), read("10131e"), read("#fff")), (Some([0x10, 0x13, 0x1e]), None, None));
    }
    #[test]
    fn the_console_and_niri_are_told() {
        assert_eq!(plain([0x10, 0x13, 0x1e]), "\x1b]P010131e\x1b]P710131e\x1b[0m\x1b[?25l\x1b[H\x1b[2J");
        assert!(for_niri(Some([255, 0, 10])).ends_with("overview {\n    backdrop-color \"#ff000a\"\n}\n"));
        assert_eq!(for_niri(None).lines().count(), 1);
    }
    #[test]
    fn nothing_to_hold_without_a_card() {
        let mut held = Held(vec![]);
        assert!(held.is_empty() && held.show(Duration::ZERO).is_ok());
    }
}
