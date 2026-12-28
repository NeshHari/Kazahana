//! The DRM backend: one graphics card with every screen connected to it, and all input devices
//! of the seat through libinput.
//!
//! Here is the card itself: which one, opening it, losing it, and coming back from another console or from sleep.
//!
//! - `screens.rs` finds the screens that are connected and gives each a mode and a CRTC.
//! - `scanout.rs` is what presents frames on one screen, and how much is asked of the driver for that.
//! - `frames.rs` draws a frame, sends it, and hears when it was shown.
//! - `events.rs` takes what libinput reports.

mod events;
mod frames;
mod scanout;
mod screens;

pub use frames::{draw_if_due, set_vrr};
pub use scanout::Scanout;
pub use screens::{find_mode, fit};

use crate::head::{Back, Head};
use crate::{Gpu, Minato, Screens};
use calloop::RegistrationToken;
use events::took;
use frames::arrived;
use screens::{InUse, in_use, lit_as_wanted, scan};
use smithay::backend::{
    allocator::{format::FormatSet, gbm::GbmDevice},
    drm::{DrmDevice, DrmDeviceFd, DrmEvent, DrmEventTime, DrmNode},
    libinput::{LibinputInputBackend, LibinputSessionInterface},
    renderer::ImportDma,
    session::{Event as SessionEvent, Session, libseat::LibSeatSession},
    udev::{UdevBackend, UdevEvent, all_gpus, primary_gpu},
};
use smithay::reexports::{
    drm::{ClientCapability, Device as _},
    input::Libinput,
    rustix::fs::OFlags,
};
use smithay::utils::{Physical, Size};
use smithay::wayland::dmabuf::DmabufFeedbackBuilder;
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

type Fails = Box<dyn std::error::Error>;

pub struct Card {
    /// None if it was pulled out, or its driver is gone.
    parts: Option<Parts>,
    /// The device file as the seat gave it, to be closed through the seat when the card is given up.
    file: Option<OwnedFd>,
    node: Option<DrmNode>,
    /// The driver (NVIDIA) has no implicit sync: it shows a buffer before rendering to it
    /// has finished, unless it is given a fence.
    rash: bool,
    /// Each frame is drawn to its end before it is sent, for recorders that read the screen from the card.
    finish: bool,
    path: PathBuf,
    formats: FormatSet,
    session: LibSeatSession,
    pub active: bool,
    events: Option<RegistrationToken>,
    held: (bool, bool),
    asked: (Option<Size<i32, Physical>>, f64),
    /// CLOCK_BOOTTIME minus CLOCK_MONOTONIC: the time spent asleep.
    slept: Duration,
    rescan: Rescan,
}

#[derive(Default)]
struct Rescan {
    at: Option<Instant>,
    seconds: u64,
    /// How often in a row a repeated scan found a screen still refused.
    refused: u8,
    /// The CRTCs and modes in use when it stopped asking for a screen that was refused.
    beside: Option<InUse>,
}

/// How often a refused screen is tried again. After that only something new can make room for it:
/// a hotplug, or another screen that gives way.
const TRIES: u8 = 5;

impl Rescan {
    /// `unread`: something could not be read. `refused`: a screen could not be lit.
    fn after(&mut self, unread: bool, refused: bool, used: InUse) {
        let by_itself = self.at.is_some_and(|at| Instant::now() >= at);
        self.refused = if refused && by_itself { self.refused.saturating_add(1) } else { 0 };
        let again = unread || refused && self.refused < TRIES;
        self.seconds = if again { (self.seconds * 2).clamp(1, 30) } else { 0 };
        self.at = again.then(|| Instant::now() + Duration::from_secs(self.seconds));
        self.beside = (refused && !again).then_some(used);
    }
    fn due(&self, used: impl FnOnce() -> InUse) -> bool {
        self.at.is_some_and(|at| Instant::now() >= at) || self.beside.as_ref().is_some_and(|b| *b != used())
    }
}

struct Parts {
    device: DrmDevice,
    gbm: GbmDevice<DrmDeviceFd>,
}

const GONE: &str = "the graphics card is gone";

impl Card {
    pub fn open_gpu(&self) -> Result<Gpu, Fails> {
        crate::gpu::open(self.parts.as_ref().ok_or(GONE)?.gbm.clone())
    }
}

/// MINATO_CARD=/dev/dri/cardN picks the card. The first of `asked` is the size and scale for
/// every screen that has such a mode.
pub fn start(q: &mut Minato, asked: Vec<(Option<Size<i32, Physical>>, f64)>) -> Result<(), Fails> {
    let (mut session, notifier) = LibSeatSession::new()?;
    let seat = session.seat();
    let told: Option<PathBuf> = std::env::var_os("MINATO_CARD").map(Into::into);
    let cards = match &told {
        Some(c) => vec![c.clone()],
        None => cards(&seat),
    };
    settle(q, &mut session, &cards, asked[0], false)?;
    if q.heads.is_empty() {
        // No screen is connected yet. Windows need an output all the same, so this one stands in.
        let mut h = Head::new(
            q.next_head_id(),
            "NONE",
            ("minato".into(), "no screen".into()),
            (0, 0),
            crate::sixty((1920, 1080).into()),
            1.0,
        );
        h.there = false;
        q.add_head(h);
    }

    say_elsewhere(q, &seat);
    let (here, there) = (seat.clone(), seat.clone());
    q.handle.insert_source(UdevBackend::new(&seat)?, move |event, _, q| {
        let Screens::Drm(c) = &q.screens else { return };
        let ours = c.parts.as_ref().map(|p| p.device.device_id());
        let idle = ours.is_some() && !lit(q);
        match event {
            UdevEvent::Changed { device_id } if Some(device_id) == ours => {
                scan(q);
                if !lit(q) && told.is_none() {
                    another(q, &here)
                }
            }
            UdevEvent::Removed { device_id } if Some(device_id) == ours => {
                card_gone(q);
                another(q, &here);
            }
            // our card has no screen, and something changed on another
            UdevEvent::Changed { .. } | UdevEvent::Added { .. } if idle && told.is_none() => another(q, &here),
            // we have no card, so any will do
            UdevEvent::Added { path, .. } if ours.is_none() => card_back(q, Some(path)),
            // a frame that failed said so first, before udev did
            UdevEvent::Changed { .. } | UdevEvent::Removed { .. } if ours.is_none() => another(q, &here),
            _ => {}
        }
        say_elsewhere(q, &here);
    })?;

    let mut devices = Libinput::new_with_udev::<LibinputSessionInterface<LibSeatSession>>(session.into());
    devices.udev_assign_seat(&seat).map_err(|_| "the keyboards and pointers of this seat cannot be opened")?;
    q.handle.insert_source(LibinputInputBackend::new(devices.clone()), |event, _, q| took(q, event))?;
    q.handle.insert_source(notifier, move |event, _, q| {
        let Screens::Drm(c) = &mut q.screens else { return };
        match event {
            SessionEvent::PauseSession => {
                devices.suspend();
                c.parts.iter_mut().for_each(|p| p.device.pause());
                c.active = false;
                q.lock_shown();
                q.everything_up();
            }
            SessionEvent::ActivateSession => {
                let _ = devices.resume();
                c.parts.iter_mut().for_each(|p| {
                    p.device
                        .activate(false)
                        .unwrap_or_else(|e| eprintln!("minato: the graphics card did not come back: {e}"))
                });
                (c.active, c.held) = (true, (false, false));
                if c.parts.is_none() {
                    card_back(q, None);
                    if matches!(&q.screens, Screens::Drm(c) if c.parts.is_none()) {
                        another(q, &there);
                    }
                } else {
                    wake(q);
                }
                q.lid_opened_meanwhile();
            }
        }
    })?;
    Ok(())
}

/// Every graphics card of this seat, the one the computer booted with first.
fn cards(seat: &str) -> Vec<PathBuf> {
    let first = primary_gpu(seat).ok().flatten();
    let mut all = all_gpus(seat).unwrap_or_default();
    all.sort_by_key(|c| Some(c) != first.as_ref());
    all
}
fn lit(q: &Minato) -> bool {
    q.heads.iter().chain(&q.spare).any(|h| h.plug.is_some())
}
/// Opens the first of these cards that has a screen, or else the first that opens.
fn settle(
    q: &mut Minato,
    session: &mut LibSeatSession,
    cards: &[PathBuf],
    asked: (Option<Size<i32, Physical>>, f64),
    again: bool,
) -> Result<(), Fails> {
    let mut last: Fails = "there is no graphics card".into();
    let (mut dark, mut round) = (vec![], cards.to_vec());
    loop {
        for path in std::mem::take(&mut round) {
            match open_card(q, session, &path, asked) {
                Ok(()) => {}
                Err(e) => {
                    eprintln!("minato: {} cannot be used: {e}", path.display());
                    last = e;
                    // it opened a moment ago but does not now
                    dark.retain(|d| *d != path);
                    continue;
                }
            }
            if again {
                q.renew_gpu()
            }
            scan(q);
            if lit(q) || dark.is_empty() && cards.len() == 1 || dark.first() == Some(&path) {
                return Ok(());
            }
            println!("minato: no screen is connected to it, so the next card is tried");
            dark.push(path);
            card_gone(q);
        }
        match dark.first() {
            Some(d) => round = vec![d.clone()],
            None => return Err(last),
        }
    }
}
/// The connectors of this card that have a screen, from /sys/class/drm. Reading that does not
/// wake a sleeping card.
fn plugged(sys: &Path, card: &str) -> Vec<String> {
    let all = std::fs::read_dir(sys).into_iter().flatten().flatten();
    let mut on: Vec<String> = all
        .filter(|e| std::fs::read_to_string(e.path().join("status")).is_ok_and(|s| s.trim() == "connected"))
        .filter_map(|e| Some(e.file_name().to_str()?.strip_prefix(card)?.strip_prefix('-')?.to_string()))
        .collect();
    on.sort();
    on
}
/// Minato drives one card. If a screen on another stays dark, the log says why.
fn say_elsewhere(q: &mut Minato, seat: &str) {
    let Screens::Drm(c) = &q.screens else { return };
    let ours = c.parts.as_ref().map(|_| c.path.clone());
    let there: Vec<String> = cards(seat)
        .into_iter()
        .filter(|p| Some(p) != ours.as_ref())
        .filter_map(|p| Some((plugged(Path::new("/sys/class/drm"), p.file_name()?.to_str()?), p)))
        .filter(|(on, _)| !on.is_empty())
        .map(|(on, p)| format!("{} on {}", on.join(", "), p.display()))
        .collect();
    if !there.is_empty() && there != q.elsewhere {
        println!("minato: these screens stay dark, because Minato drives only one graphics card: {}", there.join("; "));
    }
    q.elsewhere = there;
}
/// Our card is gone or has no screen: tries the others.
fn another(q: &mut Minato, seat: &str) {
    let Screens::Drm(c) = &q.screens else { return };
    if !c.active {
        return;
    }
    let (mut session, asked) = (c.session.clone(), c.asked);
    let all = cards(seat);
    if all.is_empty() || all.len() == 1 && c.parts.is_some() {
        return;
    }
    card_gone(q);
    if let Err(e) = settle(q, &mut session, &all, asked, true) {
        eprintln!("minato: there is no other graphics card to use: {e}")
    }
}

/// Opens a card and sets up rendering on it.
fn open_card(
    q: &mut Minato,
    session: &mut LibSeatSession,
    path: &Path,
    asked: (Option<Size<i32, Physical>>, f64),
) -> Result<(), Fails> {
    let file = session.open(path, OFlags::RDWR | OFlags::CLOEXEC | OFlags::NOCTTY | OFlags::NONBLOCK)?;
    // Everything here works on a copy, so that the seat can have its own back at any time.
    let copy = file.try_clone().map_err(Fails::from);
    match copy.and_then(|fd| set_up(q, session, path, asked, DrmDeviceFd::new(fd.into()))) {
        Ok(card) => {
            q.screens = Screens::Drm(Box::new(Card { file: Some(file), ..card }));
            Ok(())
        }
        Err(e) => {
            give_back(session, file);
            Err(e)
        }
    }
}

/// The seat opens no card twice (logind: "Device already taken"), so each one goes back to it
/// before another is tried.
fn give_back(session: &mut LibSeatSession, file: OwnedFd) {
    session.close(file).unwrap_or_else(|e| eprintln!("minato: the seat did not take the card back: {e}"))
}

fn set_up(
    q: &mut Minato,
    session: &LibSeatSession,
    path: &Path,
    asked: (Option<Size<i32, Physical>>, f64),
    fd: DrmDeviceFd,
) -> Result<Card, Fails> {
    // For tests in a virtual machine. Its driver hides the cursor plane from clients that do not set
    // the hotspot (Minato does not, so a host may draw the pointer slightly off). "1" makes the
    // plane visible. "late" does so after the planes were listed, so that every frame with it fails.
    let plane = std::env::var("MINATO_POINTER_PLANE").ok().filter(|_| std::env::var_os("MINATO_ORDERS").is_some());
    let show = || {
        [ClientCapability::UniversalPlanes, ClientCapability::Atomic, ClientCapability::CursorPlaneHotspot]
            .map(|c| fd.set_client_capability(c, true).is_ok())
    };
    if plane.as_deref() == Some("1") {
        show();
    }
    // `false`: the connectors are not switched off, so the screen keeps its content, see below.
    let (mut device, events) = DrmDevice::new(fd.clone(), false)?;
    if plane.as_deref() == Some("late") {
        show();
    }
    let rash = device.get_driver().is_ok_and(|d| d.name().to_string_lossy().to_lowercase().contains("nvidia"));
    let gbm = GbmDevice::new(fd.clone())?;
    let gpu = crate::gpu::open(gbm.clone())?;
    // The last desktop's frame (watari/src/hold.rs) stays on the screen until our first one, if its
    // CRTC is the one we would choose. Otherwise all screens go off first, so that none keeps a
    // CRTC that another needs.
    if !lit_as_wanted(&device) {
        device.reset_state()?;
    }
    let node = DrmNode::from_path(path).ok();
    let formats = gpu.renderer.egl_context().dmabuf_render_formats().clone();
    if let Some(node) = node {
        // tells clients which card to render on
        let feedback = DmabufFeedbackBuilder::new(node.dev_id(), gpu.renderer.dmabuf_formats()).build()?;
        match &q.dmabuf_global {
            Some(g) => q.dmabuf.set_default_feedback(g, &feedback),
            None => q.dmabuf_global = Some(q.dmabuf.create_global_with_default_feedback::<Minato>(&q.dh, &feedback)),
        }
    }
    println!("minato: the graphics card is {}", path.display());
    q.sync.offer(&q.dh, &fd);
    q.gpu = Some(gpu);
    let events = q.handle.insert_source(events, |event, about, q| match event {
        DrmEvent::VBlank(crtc) => {
            let at = about.as_ref().and_then(|a| match a.time {
                DrmEventTime::Monotonic(t) if !t.is_zero() => Some(t),
                _ => None,
            });
            if crate::faults::hit(&mut q.faults.flip) {
                return;
            }
            let head = q.heads.iter().position(|h| matches!(&h.back, Back::Drm(d) if d.compositor.crtc() == crtc));
            head.into_iter().for_each(|n| arrived(q, n, at));
        }
        DrmEvent::Error(e) => {
            eprintln!("minato: the graphics card: {e}");
            if no_device(&e) {
                card_gone(q);
            }
        }
    })?;
    Ok(Card {
        parts: Some(Parts { device, gbm }),
        file: None,
        node,
        rash,
        finish: std::env::var_os("MINATO_FINISH").is_some_and(|v| v == "1"),
        path: path.into(),
        formats,
        session: session.clone(),
        active: true,
        events: Some(events),
        held: (false, false),
        asked,
        slept: asleep(),
        rescan: Rescan::default(),
    })
}

/// Whether the cause of the error is ENODEV: the device is gone.
fn no_device(e: &(dyn std::error::Error + 'static)) -> bool {
    error_number(e) == Some(libc::ENODEV)
}

fn error_number(e: &(dyn std::error::Error + 'static)) -> Option<i32> {
    let mut next = Some(e);
    while let Some(e) = next {
        if let Some(n) = e.downcast_ref::<std::io::Error>().and_then(|e| e.raw_os_error()) {
            return Some(n);
        }
        next = e.source();
    }
    None
}

/// The card is gone. Its screens count as unplugged; the last one stands in, so that windows
/// keep their places until a card comes.
pub fn card_gone(q: &mut Minato) {
    let Screens::Drm(c) = &mut q.screens else { return };
    let Some(parts) = c.parts.take() else { return };
    println!("minato: {GONE}");
    let events = c.events.take();
    let ids: Vec<u32> = q.heads.iter().chain(&q.spare).filter(|h| h.plug.is_some()).map(|h| h.id).collect();
    // the screens that were switched off are gone too
    q.spare.clear();
    ids.into_iter().for_each(|id| q.unplug(id));
    events.into_iter().for_each(|e| q.handle.remove(e));
    (q.gpu, q.gpu_tried) = (None, None);
    q.sync.withdraw(&q.dh);
    drop(parts);
    let Screens::Drm(c) = &mut q.screens else { return };
    if let Some(file) = c.file.take() {
        give_back(&mut c.session, file)
    }
}

/// A card has come back, at `path` or where the old one was.
pub fn card_back(q: &mut Minato, path: Option<PathBuf>) {
    let Screens::Drm(c) = &q.screens else { return };
    if c.parts.is_some() || !c.active {
        return;
    }
    let (mut session, path, asked) = (c.session.clone(), path.unwrap_or(c.path.clone()), c.asked);
    match open_card(q, &mut session, &path, asked) {
        Ok(()) => {
            // textures of the old GL context are of no use here
            q.renew_gpu();
            scan(q);
        }
        Err(e) => eprintln!("minato: this card cannot be used: {e}"),
    }
}

/// For a screen that was refused: this looks after it from now on.
pub fn scan_again(q: &mut Minato) {
    if matches!(&q.screens, Screens::Drm(c) if c.active && c.parts.is_some()) {
        scan(q);
    }
}

/// Sets up every screen again after a console switch or after sleep.
fn wake(q: &mut Minato) {
    // Video memory may be lost, and the pointer images with it.
    q.pointer_pictures.clear();
    for h in &mut q.heads {
        if let Back::Drm(d) = &mut h.back {
            d.light();
            if h.dark {
                d.dark();
            }
        }
    }
    scan(q);
    (0..q.heads.len()).filter(|n| q.heads[*n].gamma.is_some()).collect::<Vec<_>>().into_iter().for_each(|n| {
        q.gamma_again(n);
    });
    q.redraw();
}

fn asleep() -> Duration {
    let read = |which| {
        // SAFETY: clock_gettime only fills the value it is given.
        let mut t = unsafe { std::mem::zeroed::<libc::timespec>() };
        unsafe { libc::clock_gettime(which, &mut t) };
        Duration::new(t.tv_sec as u64, t.tv_nsec as u32)
    };
    let running = read(libc::CLOCK_MONOTONIC);
    read(libc::CLOCK_BOOTTIME).saturating_sub(running)
}

/// Once a second: sets the screens up again after sleep, and repeats a scan that failed.
pub fn look_after(q: &mut Minato) {
    let Screens::Drm(c) = &mut q.screens else { return };
    let slept = asleep();
    let woke = slept > c.slept + Duration::from_secs(1);
    c.slept = slept;
    if !c.active || c.parts.is_none() {
        return;
    }
    if woke {
        println!("minato: awake again");
        wake(q);
    } else if c.rescan.due(|| in_use(&q.heads)) {
        scan(q);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_missed_scan_backs_off_and_success_cancels_it() {
        let mut retry = super::Rescan::default();
        retry.after(true, false, vec![]);
        assert_eq!(retry.seconds, 1);
        for _ in 0..20 {
            retry.at = Some(std::time::Instant::now());
            retry.after(true, false, vec![]);
        }
        assert_eq!(retry.seconds, 30);
        retry.after(false, false, vec![]);
        assert!(retry.at.is_none());
        retry.after(true, false, vec![]);
        assert_eq!(retry.seconds, 1);
    }

    #[test]
    fn a_screen_that_stays_refused_is_not_tried_for_ever() {
        let mut retry = super::Rescan::default();
        let refuse = |r: &mut super::Rescan| {
            (0..100)
                .take_while(|_| {
                    r.after(false, true, vec![]);
                    // its time has come
                    r.at.is_some_and(|_| {
                        r.at = Some(std::time::Instant::now());
                        true
                    })
                })
                .count()
        };
        assert_eq!(refuse(&mut retry), super::TRIES as usize);
        assert!(!retry.due(Vec::new));
        // another screen was switched off, or has another mode
        let crtc = smithay::reexports::drm::control::from_u32(1).unwrap();
        // SAFETY: a mode is plain numbers.
        let less = || vec![(crtc, unsafe { std::mem::zeroed() })];
        assert!(retry.due(less));
        // a hotplug begins anew
        assert_eq!(refuse(&mut retry), super::TRIES as usize);
        retry.after(false, false, vec![]);
        assert!(!retry.due(less));
    }

    #[test]
    fn plugs_of_one_card_only() {
        let sys = std::env::temp_dir().join(format!("minato-plugs-{}", std::process::id()));
        for (plug, status) in [
            ("card1-HDMI-A-1", "connected\n"),
            ("card1-DP-1", "disconnected\n"),
            ("card10-DP-2", "connected\n"),
            ("card0-eDP-1", "connected\n"),
        ] {
            std::fs::create_dir_all(sys.join(plug)).unwrap();
            std::fs::write(sys.join(plug).join("status"), status).unwrap();
        }
        std::fs::create_dir_all(sys.join("card1")).unwrap();
        let found = super::plugged(&sys, "card1");
        std::fs::remove_dir_all(&sys).unwrap();
        assert_eq!(found, ["HDMI-A-1"]);
    }
}
