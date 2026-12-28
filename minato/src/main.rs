//! Minato: a Wayland compositor that leaves window management to a separate program, xmonad
//! here, over River's protocols. README.md lists what works and what does not.
//!
//!   minato [-c COMMAND]     on a text console (DRM), COMMAND being the window manager
//!   minato --headless ...   without a screen; MINATO_SIZE=2560x1440@1.5,1920x1080 sets how many outputs and their sizes
//!   minato --window ...     in a window on another Wayland desktop, which is its only output

#[macro_use]
mod say;
mod arrows;
mod board;
mod capture;
mod devices;
mod door;
mod drm;
mod ends;
mod extras;
mod faults;
mod gamma;
mod gestures;
mod glass;
mod gpu;
mod guard;
mod handlers;
mod head;
mod headless;
mod holding;
mod host;
mod hyper;
mod input;
mod lock;
mod memory;
mod methods;
mod pace;
mod paint;
mod planes;
mod proto;
mod region;
mod river;
mod same;
mod scene;
mod shots;
mod spring;
mod swipe;
mod sync;
mod tablets;
mod touch;
mod typing;
mod unseen;
mod virtual_pointer;
mod window;
mod windows_list;
mod x11;
mod yutori;

use calloop::{
    EventLoop, Interest, LoopHandle, LoopSignal, Mode as Poll, PostAction,
    generic::Generic,
    signals::{Signal, Signals},
};
use smithay::desktop::{
    PopupManager, layer_map_for_output,
    utils::{OutputPresentationFeedback, take_presentation_feedback_surface_tree},
};
use smithay::input::{
    Seat, SeatState,
    keyboard::KeyboardHandle,
    pointer::{CursorImageStatus, PointerHandle},
};
use smithay::output::Mode;
use smithay::reexports::wayland_protocols::wp::presentation_time::server::wp_presentation_feedback::Kind as presentation_kind;
use smithay::utils::{Clock, Logical, Monotonic, Physical, Point, Rectangle, Size};
use smithay::wayland::{
    compositor::{CompositorClientState, CompositorState},
    cursor_shape::CursorShapeManagerState,
    dmabuf::DmabufState,
    fractional_scale::FractionalScaleManagerState,
    output::OutputManagerState,
    presentation::PresentationState,
    security_context::SecurityContextState,
    selection::{data_device::DataDeviceState, primary_selection::PrimarySelectionState},
    shell::{
        wlr_layer::WlrLayerShellState,
        xdg::{XdgShellState, decoration::XdgDecorationState},
    },
    shm::ShmState,
    single_pixel_buffer::SinglePixelBufferState,
    viewporter::ViewporterState,
};
use std::time::{Duration, Instant};
use wayland_server::{
    Display, DisplayHandle,
    backend::{ClientData, ClientId, DisconnectReason},
    protocol::wl_surface::WlSurface,
};

pub use gpu::Gpu;
pub use pace::Pace;

pub struct Minato {
    pub dh: DisplayHandle,
    pub handle: LoopHandle<'static, Minato>,
    pub stop: LoopSignal,
    /// Why Minato ends, once it does.
    pub why: Option<String>,
    pub clock: Clock<Monotonic>,
    pub start_stamp: u128,
    pub river: river::River,
    /// The screens in the layout, in the order they came. Never empty once Minato runs.
    pub heads: Vec<head::Head>,
    /// Connected screens that an output configuration has switched off.
    pub spare: Vec<head::Head>,
    pub lid: head::Lid,
    pub were: head::Were,
    pub last_head: u32,
    pub default_head: u32,
    pub managers: head::Managers,
    pub powers: Vec<head::ZwlrOutputPowerV1>,
    pub gammas: Vec<gamma::ZwlrGammaControlV1>,
    pub screens: Screens,
    /// Taken out while a frame is drawn.
    pub gpu: Option<Gpu>,
    /// When a new context was last tried, while there is none.
    pub gpu_tried: Option<Instant>,
    pub faults: faults::Faults,
    pub sync: sync::Sync,
    pub pointer_pictures: planes::Pictures,
    /// A surface appeared, changed or went away, so another one may be under the pointer now.
    pub shown_anew: bool,
    pub lock: Option<lock::Lock>,
    /// MINATO_GROUND: the background colour until there is a wallpaper, instead of black. Not
    /// while the session is locked.
    pub ground: Option<[f32; 4]>,
    lock_starter: lock::Starter,
    /// The time up to which the springs were advanced, and whether one still moves.
    pub moved_to: Option<Duration>,
    pub moving: bool,
    /// How long the springs have moved, in seconds, scaled by `speed`.
    pub moved: f64,
    /// Words to say once everything is at rest.
    pub rests: Vec<String>,
    /// How often the event loop woke since `minato/try order memory` last asked.
    pub woken: u64,
    /// MINATO_SPEED: slows animations down for a closer look. MINATO_TRACE prints each step.
    pub speed: f64,
    pub trace: bool,
    pub yutori: yutori::Yutori,
    /// After a change of theme hidden windows may draw until then.
    pub hidden_draw_until: Option<Duration>,
    /// Whether the timer for windows under Watari's picture runs.
    pub beneath_draws: bool,
    pub swipe: Option<swipe::Swipe>,
    pub gear: input::Gear,
    pub popups: PopupManager,
    pub seat: Seat<Minato>,
    pub keyboard: KeyboardHandle<Minato>,
    pub pointer: PointerHandle<Minato>,
    pub cursor: CursorImageStatus,
    pub pointer_shown: bool,
    /// The pointer was moved, or there is a real screen that shows it. Until then no client gets
    /// pointer enter.
    pub pointer_used: bool,
    pub arrows: arrows::Arrows,
    pub pointer_ids: [smithay::backend::renderer::element::Id; 2],
    pub waiting_input: std::collections::VecDeque<input::In>,
    pub shots: shots::Shots,
    pub capture: capture::Capture,
    pub lists: windows_list::Lists,
    pub compositor: CompositorState,
    pub xdg: XdgShellState,
    pub layer_shell: WlrLayerShellState,
    pub shm: ShmState,
    pub dmabuf: DmabufState,
    pub dmabuf_global: Option<smithay::wayland::dmabuf::DmabufGlobal>,
    /// Screens on graphics cards that Minato does not drive, as last logged.
    pub elsewhere: Vec<String>,
    pub seats: SeatState<Minato>,
    pub data_device: DataDeviceState,
    pub primary: PrimarySelectionState,
    pub extras: extras::Extras,
    pub x11: Option<x11::X11>,
    _others: Vec<Box<dyn std::any::Any>>,
}

pub enum Screens {
    Headless,
    Window(Box<window::Window>),
    Drm(Box<drm::Card>),
}

#[derive(Default)]
pub struct ClientState {
    pub compositor: CompositorClientState,
    surfaces: std::sync::Mutex<Vec<wayland_server::Weak<WlSurface>>>,
    /// It connected through the socket for sandboxed programs, see door.rs.
    pub boxed: bool,
}
impl ClientData for ClientState {
    fn initialized(&self, _: ClientId) {}
    fn disconnected(&self, _: ClientId, why: DisconnectReason) {
        if let DisconnectReason::ProtocolError(e) = why {
            eprintln!("minato: a client broke the protocol: {} on {}: {}", e.code, e.object_interface, e.message);
        }
    }
}

impl Minato {
    /// False while another console is active.
    pub fn awake(&self) -> bool {
        match &self.screens {
            Screens::Headless | Screens::Window(_) => true,
            Screens::Drm(c) => c.active,
        }
    }

    pub fn redraw(&mut self) {
        self.heads.iter_mut().for_each(|h| h.pace.wanted = true);
    }

    /// Draws a new frame on the screens that touch this area.
    pub fn redraw_at(&mut self, at: Rectangle<i32, Logical>) {
        self.heads.iter_mut().filter(|h| h.area().overlaps_or_touches(at)).for_each(|h| h.pace.wanted = true);
    }

    /// The same for the screens that show the pointer.
    pub fn redraw_pointer(&mut self) {
        let at = self.pointer.current_location().to_i32_round();
        self.redraw_at(Rectangle::new(at - Point::from((64, 64)), (128, 128).into()));
    }

    /// Every surface that belongs to screen `n`, which is the one that shows most of it.
    pub fn surfaces_of(&self, n: usize) -> Vec<WlSurface> {
        let mut all: Vec<WlSurface> = self.lock_face(&self.heads[n].output).into_iter().collect();
        all.extend(
            self.river
                .wins
                .iter()
                .filter(|w| (w.visible() || w.changes()) && self.head_of(w.goal()) == n)
                .map(|w| w.top.wl_surface().clone()),
        );
        all.extend(self.river.shells.iter().filter(|s| self.head_at(s.at.to_f64()) == n).map(|s| s.surface.clone()));
        all.extend(layer_map_for_output(&self.heads[n].output).layers().map(|l| l.wl_surface().clone()));
        for s in all.clone() {
            all.extend(PopupManager::popups_for_surface(&s).map(|(p, _)| p.wl_surface().clone()));
        }
        if self.head_at(self.pointer.current_location()) == n {
            all.extend(self.extras.drag.iter().map(|(s, _)| s.clone()));
            if let CursorImageStatus::Surface(s) = &self.cursor {
                all.push(s.clone());
            }
        }
        all
    }

    /// Collects the presentation feedback and fifo barriers to answer when this frame is shown.
    pub fn ask_when_seen(&mut self, n: usize) -> sync::Told {
        let output = self.heads[n].output.clone();
        let mut f = OutputPresentationFeedback::new(&output);
        let all = self.surfaces_of(n);
        for s in &all {
            take_presentation_feedback_surface_tree(
                s,
                &mut f,
                |_, _| Some(output.clone()),
                |_, _| presentation_kind::empty(),
            );
        }
        let seen: Vec<WlSurface> = all.into_iter().filter(|s| self.heads.iter().any(|h| h.pace.is_shown(s))).collect();
        sync::Told::new(f, &seen)
    }
}

/// The backend.
#[derive(Clone, Copy, PartialEq)]
enum On {
    Screen,
    Nothing,
    Window,
}

fn main() {
    guard::has_one();
    let mut args = std::env::args().skip(1);
    let (mut on, mut command) = (On::Screen, None);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--headless" if on == On::Screen => on = On::Nothing,
            "--window" if on == On::Screen => on = On::Window,
            "-c" => command = args.next(),
            _ => {
                eprintln!("usage: minato [--headless | --window] [-c COMMAND]");
                std::process::exit(2);
            }
        }
    }
    // In a window there is no console to give back, even if MINATO_GUARD is set in the
    // environment of the host desktop.
    if on != On::Window && guard::wanted(on == On::Nothing) {
        guard::wait();
    }
    ends::say_faults();
    door::more_files();
    memory::give_back();
    say::beside();
    let rest = say::Rest;
    if let Err(e) = run(on, command) {
        eprintln!("minato: ends: {e}");
        drop(rest);
        std::process::exit(1);
    }
}

fn run(on: On, command: Option<String>) -> Result<(), Box<dyn std::error::Error>> {
    let mut events: EventLoop<'static, Minato> = EventLoop::try_new()?;
    let display: Display<Minato> = Display::new()?;
    let dh = display.handle();
    type Q = Minato;
    // xmonad binds version 5, so Minato offers nothing newer.
    dh.create_global::<Q, proto::wm::river_window_manager_v1::RiverWindowManagerV1, _>(5, ());
    dh.create_global::<Q, proto::keys::river_xkb_bindings_v1::RiverXkbBindingsV1, _>(3, ());
    dh.create_global::<Q, proto::layers::river_layer_shell_v1::RiverLayerShellV1, _>(1, ());
    dh.create_global::<Q, proto::devices::river_input_manager_v1::RiverInputManagerV1, _>(2, devices::Ours);
    dh.create_global::<Q, proto::looks::minato_looks_v1::MinatoLooksV1, _>(1, ());
    dh.create_global::<Q, shots::ZwlrScreencopyManagerV1, _>(3, ());
    dh.create_global::<Q, virtual_pointer::ZwlrVirtualPointerManagerV1, _>(2, ());
    dh.create_global::<Q, typing::ZwpVirtualKeyboardManagerV1, _>(1, ());
    dh.create_global::<Q, windows_list::ExtForeignToplevelListV1, _>(1, ());
    dh.create_global::<Q, windows_list::ZwlrForeignToplevelManagerV1, _>(3, ());
    dh.create_global::<Q, capture::ExtOutputImageCaptureSourceManagerV1, _>(1, ());
    dh.create_global::<Q, capture::ExtForeignToplevelImageCaptureSourceManagerV1, _>(1, ());
    dh.create_global::<Q, capture::ExtImageCopyCaptureManagerV1, _>(1, ());

    dh.create_global::<Q, head::ZwlrOutputManagerV1, _>(4, ());
    dh.create_global::<Q, head::ZwlrOutputPowerManagerV1, _>(1, ());
    dh.create_global::<Q, gamma::ZwlrGammaControlManagerV1, _>(1, ());
    dh.create_global::<Q, lock::ExtSessionLockManagerV1, _>(1, ());

    let mut seats = SeatState::new();
    let mut seat = seats.new_wl_seat(&dh, "default");
    let keyboard = seat.add_keyboard(Default::default(), 600, 25)?;
    let pointer = seat.add_pointer();
    let clock = Clock::new();
    let primary = PrimarySelectionState::new::<Q>(&dh);
    let extras = extras::Extras::new(&dh, events.handle(), &primary);
    let mut q = Minato {
        handle: events.handle(),
        stop: events.get_signal(),
        why: None,
        start_stamp: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_millis(),
        river: river::River::new(),
        heads: vec![],
        spare: vec![],
        lid: Default::default(),
        were: Default::default(),
        last_head: 0,
        default_head: 0,
        managers: Default::default(),
        powers: vec![],
        gammas: vec![],
        screens: Screens::Headless,
        gpu: None,
        gpu_tried: None,
        faults: Default::default(),
        sync: sync::Sync::new(&dh),
        pointer_pictures: Default::default(),
        shown_anew: false,
        lock: None,
        ground: std::env::var("MINATO_GROUND").ok().and_then(|s| colour(&s)),
        lock_starter: Default::default(),
        moved_to: None,
        moving: false,
        moved: 0.0,
        woken: 0,
        rests: vec![],
        speed: std::env::var("MINATO_SPEED").ok().and_then(|s| s.parse().ok()).filter(|s| *s > 0.0).unwrap_or(1.0),
        trace: std::env::var_os("MINATO_TRACE").is_some(),
        yutori: yutori::Yutori::new(on == On::Nothing),
        hidden_draw_until: None,
        beneath_draws: false,
        swipe: None,
        popups: Default::default(),
        seat,
        keyboard,
        pointer,
        cursor: CursorImageStatus::default_named(),
        pointer_shown: on == On::Screen,
        pointer_used: on == On::Screen,
        arrows: Default::default(),
        pointer_ids: [smithay::backend::renderer::element::Id::new(), smithay::backend::renderer::element::Id::new()],
        waiting_input: Default::default(),
        shots: Default::default(),
        capture: Default::default(),
        lists: Default::default(),
        compositor: CompositorState::new::<Q>(&dh),
        xdg: XdgShellState::new::<Q>(&dh),
        layer_shell: WlrLayerShellState::new_with_filter::<Q, _>(&dh, door::not_boxed),
        shm: ShmState::new::<Q>(&dh, vec![]),
        dmabuf: DmabufState::new(),
        dmabuf_global: None,
        elsewhere: vec![],
        seats,
        data_device: DataDeviceState::new::<Q>(&dh),
        primary,
        extras,
        x11: None,
        gear: input::Gear::new(&dh),
        _others: vec![
            Box::new(OutputManagerState::new_with_xdg_output::<Q>(&dh)),
            Box::new(ViewporterState::new::<Q>(&dh)),
            Box::new(FractionalScaleManagerState::new::<Q>(&dh)),
            Box::new(CursorShapeManagerState::new::<Q>(&dh)),
            Box::new(SinglePixelBufferState::new::<Q>(&dh)),
            Box::new(XdgDecorationState::new::<Q>(&dh)),
            Box::new(PresentationState::new::<Q>(&dh, clock.id() as u32)),
            Box::new(SecurityContextState::new::<Q, _>(&dh, door::not_boxed)),
        ],
        clock,
        dh,
    };

    q.look_at_settings();
    if on != On::Screen {
        q.add_device(devices::Kind::Keyboard, "keyboard".into(), None);
        q.add_device(devices::Kind::Mouse, "pointer".into(), None);
    }
    match on {
        On::Screen => drm::start(&mut q, asked_sizes())?,
        On::Nothing => headless::start(&mut q, asked_sizes())?,
        On::Window => {
            window::start(&mut q, asked_sizes()[0], std::env::var("MINATO_SIZE").is_ok_and(|s| s.contains('@')))?
        }
    }

    // Locking a window would not protect the computer.
    if on != On::Window {
        q.locked_before();
    }
    let name = door::open(&events.handle(), on == On::Window)?;
    events.handle().insert_source(Generic::new(display, Interest::READ, Poll::Level), |_, display, q| {
        // SAFETY: the display lives as long as its source.
        unsafe { display.get_mut().dispatch_clients(q) }?;
        Ok(PostAction::Continue)
    })?;
    input::listen_for_orders(&mut q)?;
    faults::listen(&mut q)?;
    if let Err(e) = yutori::listen(&mut q, &name.to_string_lossy()) {
        eprintln!("minato: cannot hear whether memory is short: {e}");
    }
    if let Err(e) = unseen::listen(&mut q) {
        eprintln!("minato: cannot hear of a new theme: {e}");
    }
    // These signals end Minato in order; SIGUSR1 prints its memory use.
    let ends = Signals::new(&[Signal::SIGTERM, Signal::SIGINT, Signal::SIGHUP, Signal::SIGUSR1])?;
    events.handle().insert_source(ends, |e, _, q| match e.signal() {
        Signal::SIGUSR1 => println!("{}", memory::said(q)),
        s => q.end(&format!("{s:?}, sent by process {}", e.pid())),
    })?;

    println!("minato: WAYLAND_DISPLAY={}", name.to_string_lossy());
    // For everything Minato starts.
    // SAFETY: our only other thread writes the log, and never looks at the environment.
    unsafe {
        std::env::set_var("WAYLAND_DISPLAY", &name);
        std::env::set_var("XDG_SESSION_TYPE", "wayland");
        std::env::remove_var("DISPLAY");
    }
    if let Some(n) = x11::start(&mut q) {
        // SAFETY: as above.
        unsafe { std::env::set_var("DISPLAY", format!(":{n}")) };
    }
    let start = |command: &str| {
        let mut sh = std::process::Command::new("sh");
        hears_signals(&mut sh);
        sh.arg("-c").arg(command).spawn().inspect(memory::goes_first)
    };
    let mut child = command.as_deref().map(start).transpose()?;
    let (mut started, mut again, mut wait) = (Instant::now(), None, 0);

    let mut looked = Instant::now();
    events.run(Some(Duration::from_secs(1)), &mut q, |q| {
        q.woken += 1;
        if std::mem::take(&mut q.shown_anew) {
            q.pointer_lies_still();
        }
        q.tidy_drag();
        q.turn();
        q.popups.cleanup();
        if !q.river.busy() && q.river.gate.is_none() {
            // The last key changed nothing, so no frame will answer it.
            q.heads.iter_mut().filter(|h| !h.pace.wanted).for_each(|h| (h.pace.asked, h.pace.answered) = (None, None));
        }
        q.look_after_gpu();
        headless::draw_if_due(q);
        drm::draw_if_due(q);
        q.serve_sharing();
        q.say_rests();
        let _ = q.dh.flush_clients();
        window::flush(q);
        if looked.elapsed() > Duration::from_secs(1) {
            looked = Instant::now();
            drm::look_after(q);
            q.tell_hidden();
            q.look_at_yutori();
            q.tidy();
            x11::look_after(q);
            q.see_who_is_awake();
            q.see_to_the_lock();
            q.look_at_settings();
            // A window manager that hangs must not block the keyboard.
            if q.river.gate.as_ref().is_some_and(|g| g.since.elapsed() > Duration::from_secs(3)) {
                q.river.gate = None;
                q.swipe_answered();
                q.release_input();
            }
            // A window manager that failed is started again and finds its windows where they were.
            // If it fails within 5 seconds, the wait doubles each time, up to 30 seconds.
            if let Some(end) = child.as_mut().and_then(|c| c.try_wait().ok().flatten()) {
                eprintln!("minato: the window manager ended: {end}");
                child = None;
                if !end.success() {
                    wait = if started.elapsed() > Duration::from_secs(5) { 0 } else { (wait * 2).clamp(1, 30) };
                    again = Some(Instant::now() + Duration::from_secs(wait));
                }
            }
            if again.is_some_and(|a| a <= Instant::now()) {
                (again, started) = (None, Instant::now());
                child = command.as_deref().and_then(|c| start(c).ok());
            }
        }
    })?;
    if let Some(mut c) = child {
        let _ = c.kill();
    }
    let why = q.why.take().unwrap_or("told to, by a key or an order".into());
    if matches!(&q.screens, Screens::Window(w) if w.lost) {
        return Err(why.into());
    }
    println!("minato: ends: {why}");
    Ok(())
}

/// Minato blocks the signals that end it and reads them in its event loop. A child would inherit
/// the blocked mask, and SIGTERM would not end it.
pub fn hears_signals(c: &mut std::process::Command) {
    use std::os::unix::process::CommandExt;
    // SAFETY: only async-signal-safe calls between fork and exec.
    unsafe {
        c.pre_exec(|| {
            let mut none = std::mem::zeroed::<libc::sigset_t>();
            libc::sigemptyset(&mut none);
            libc::sigprocmask(libc::SIG_SETMASK, &none, std::ptr::null_mut());
            // The guard ignores these. Every program would inherit that, and Ctrl+C would do nothing in a terminal.
            for s in [libc::SIGINT, libc::SIGQUIT, libc::SIGTSTP, libc::SIGTTOU] {
                libc::signal(s, libc::SIG_DFL);
            }
            door::files_as_given();
            Ok(())
        });
    }
}

/// Parses MINATO_SIZE: WIDTHxHEIGHT@SCALE, each part optional; commas separate several screens.
fn asked_sizes() -> Vec<(Option<Size<i32, Physical>>, f64)> {
    std::env::var("MINATO_SIZE").unwrap_or_default().split(',').map(asked_size).collect()
}

pub fn asked_size(text: &str) -> (Option<Size<i32, Physical>>, f64) {
    let (size, scale) = text.split_once('@').unwrap_or((text, "1"));
    let size = size.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?).into()));
    (size, scale.parse().ok().filter(|s| (0.1..=16.0).contains(s)).unwrap_or(1.0))
}

/// Parses "10131e": a hex colour without the #.
fn colour(text: &str) -> Option<[f32; 4]> {
    let n = u32::from_str_radix(text, 16).ok().filter(|_| text.len() == 6)?;
    let part = |by: u32| (n >> by & 255) as f32 / 255.0;
    Some([part(16), part(8), part(0), 1.0])
}

pub fn sixty(size: Size<i32, Physical>) -> Mode {
    Mode { size, refresh: 60_000 }
}
