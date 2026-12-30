//! The Wayland window. It draws when the compositor asks for a frame and something moves, and
//! then only what has changed. At rest it sleeps until the next second, and when nobody sees it,
//! until somebody does.
//!
//! The connection to the desktop belongs to `run`, not to the process: when the desktop goes, it
//! returns, and `stay` opens the window on the next one, where the time has gone on.
use crate::{
    NAME, TITLE,
    dress::Dress,
    face::{Face, Picture, add_to},
    run::{Now, Run},
    shape::{Shapes, Want},
};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, FrameCallbackData},
    delegate_dispatch2, delegate_registry,
    dispatch2::Dispatch2,
    output::{OutputHandler, OutputState},
    reexports::{
        calloop::{
            EventLoop,
            ping::{Ping, make_ping},
        },
        calloop_wayland_source::WaylandSource,
        client::{
            Connection, Proxy, QueueHandle,
            globals::{GlobalList, registry_queue_init},
            protocol::{wl_keyboard, wl_output, wl_pointer, wl_seat, wl_shm, wl_surface},
        },
        csd_frame::WindowState,
        protocols::wp::{
            fractional_scale::v1::client::{
                wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
                wp_fractional_scale_v1::{self, WpFractionalScaleV1},
            },
            viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
        },
    },
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        Capability, SeatHandler, SeatState,
        keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers},
        pointer::{CursorIcon, PointerEvent, PointerEventKind, PointerHandler, ThemeSpec, ThemedPointer},
    },
    shell::{
        WaylandSurface,
        xdg::XdgSurface,
        xdg::{
            XdgShell,
            window::{Window, WindowConfigure, WindowDecorations, WindowHandler},
        },
    },
    shm::{
        Shm, ShmHandler,
        slot::{Buffer, SlotPool},
    },
};
use std::{
    io,
    os::unix::net::UnixStream,
    rc::Rc,
    sync::{
        Arc,
        mpsc::{Receiver, Sender, channel},
    },
    time::{Duration, Instant},
};
use utakata_face::{look::Look, paint::Pixels, water::Pacer};

/// What the command line and the watched files ask of the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order {
    /// Open, and count if it never has. `Show` only opens.
    Open,
    Show,
    Start,
    Stop,
    Toggle,
    Restart,
    /// The theme, the accent, the fonts or less motion.
    Changed,
    /// The window is wanted on another desktop.
    Move,
    Quit,
}
/// Why `run` returned.
#[derive(Debug, PartialEq)]
pub enum End {
    /// The window was closed, or its desktop is gone. The time goes on.
    Closed,
    Moved,
    Quit,
}

/// The size it asks for where the desktop leaves that open.
const SIZE: (u32, u32) = (720, 360);
const SMALLEST: (u32, u32) = (120, 48);

/// The figures of another font, with the one they were made for.
type Cast = Result<(Want, Shapes), String>;

/// User data for the Wayland objects that the toolkit does not handle.
struct Mine;

/// A buffer, and which parts of it still show an older frame.
struct Held {
    buffer: Buffer,
    old: Vec<Pixels>,
}

struct Win {
    run: Run,
    orders: Rc<Receiver<Order>>,
    face: Face,
    want: Want,
    cast: (Sender<Cast>, Receiver<Cast>),
    ping: Ping,
    registry: RegistryState,
    seats: SeatState,
    outputs: OutputState,
    shm: Shm,
    pool: SlotPool,
    held: Vec<Held>,
    picture: Option<Picture>,
    window: Window,
    viewport: Option<WpViewport>,
    /// Kept only so that it goes on telling the scale.
    fractional: Option<WpFractionalScaleV1>,
    ready: bool,
    unseen: bool,
    dragged: bool,
    size: (u32, u32),
    /// In 120ths, as the protocol counts.
    scale: u32,
    compositor: CompositorState,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    mods: Modifiers,
    pointer: Option<ThemedPointer>,
    /// A frame was sent and the compositor has not asked for the next.
    waiting: bool,
    dirty: bool,
    pacer: Pacer,
    last: Instant,
    /// For the checks: the time of every frame goes to the log, and what was done before it, as a new look.
    timing: bool,
    other: Duration,
    moved: bool,
    end: Option<End>,
}

fn dress() -> io::Result<(Dress, Want, bool)> {
    let look = Look::now()?;
    let island = std::fs::read(crate::run::states().join("island.json")).unwrap_or_default();
    let island: serde_json::Value = serde_json::from_slice(&island).unwrap_or_default();
    Ok((Dress::of(&look), Want::of(&look), island["calm"] == true))
}

/// The figures last shown, for the window on the next desktop: it comes a good twentieth of a second sooner with them.
pub type Kept = Option<(Want, Arc<Shapes>)>;

/// Shows the window until it is closed or its desktop goes. `ready` gets what wakes it after an order.
pub fn run(
    display: UnixStream,
    orders: Rc<Receiver<Order>>,
    kept: &mut Kept,
    ready: impl FnOnce(Ping),
) -> io::Result<End> {
    let e = |what: &'static str| move |e: &dyn std::fmt::Display| io::Error::other(format!("{what}: {e}"));
    let conn = Connection::from_socket(display).map_err(|x| e("the desktop does not answer")(&x))?;
    let (globals, queue) = registry_queue_init::<Win>(&conn).map_err(|x| e("the desktop does not answer")(&x))?;
    let qh = queue.handle();
    let mut events: EventLoop<Win> = EventLoop::try_new().map_err(|x| e("no event loop")(&x))?;
    WaylandSource::new(conn.clone(), queue).insert(events.handle()).map_err(|x| e("no event loop")(&x))?;
    let (ping, source) = make_ping()?;
    events.handle().insert_source(source, |_, _, w: &mut Win| w.woken()).map_err(|x| e("no event loop")(&x))?;

    let compositor =
        CompositorState::bind(&globals, &qh).map_err(|x| e("the desktop does not offer wl_compositor")(&x))?;
    let shell = XdgShell::bind(&globals, &qh).map_err(|x| e("the desktop does not offer xdg_wm_base")(&x))?;
    let shm = Shm::bind(&globals, &qh).map_err(|x| e("the desktop does not offer wl_shm")(&x))?;
    fn may<I: Proxy + 'static>(g: &GlobalList, qh: &QueueHandle<Win>) -> Option<I>
    where
        Mine: Dispatch2<I, Win>,
    {
        g.bind(qh, 1..=1, Mine).ok()
    }
    let surface = compositor.create_surface(&qh);
    let fractions: Option<WpFractionalScaleManagerV1> = may(&globals, &qh);
    let viewporter: Option<WpViewporter> = may(&globals, &qh);
    let fractional = fractions.as_ref().map(|f| f.get_fractional_scale(&surface, &qh, Mine));
    let viewport = viewporter.as_ref().map(|v| v.get_viewport(&surface, &qh, Mine));
    let window = shell.create_window(surface, WindowDecorations::RequestServer, &qh);
    window.set_title(TITLE);
    window.set_app_id(NAME);
    window.set_min_size(Some(SMALLEST));
    // For the checks: a window of this size, which every desktop lets float.
    let fixed = std::env::var("ROKOKU_SIZE").ok().and_then(|s| {
        let (w, h) = s.split_once('x')?;
        Some((w.parse().ok()?, h.parse().ok()?))
    });
    if fixed.is_some() {
        window.set_min_size(fixed);
        window.set_max_size(fixed);
    }
    window.commit();

    let (dress, want, calm) = dress()?;
    let mut face = Face::new(dress);
    face.calm = calm;
    face.blends = !globals.contents().clone_list().iter().any(|g| g.interface.starts_with("hyprland_"));
    face.water = std::env::var_os("ROKOKU_DRY").is_none();
    // The first figures are waited for: a window without them would be an empty one.
    let shapes = match kept.take() {
        Some((had, shapes)) if had == want => shapes,
        _ => Arc::new(Shapes::find(&want).map_err(io::Error::other)?),
    };
    face.cast(shapes);
    let mut win = Win {
        run: Run::read(&Now::read()),
        orders,
        face,
        want,
        cast: channel(),
        ping: ping.clone(),
        registry: RegistryState::new(&globals),
        seats: SeatState::new(&globals, &qh),
        outputs: OutputState::new(&globals, &qh),
        pool: SlotPool::new(4096, &shm).map_err(|x| e("no memory for the window")(&x))?,
        shm,
        held: vec![],
        picture: None,
        window,
        viewport,
        fractional,
        ready: false,
        unseen: false,
        dragged: false,
        size: fixed.unwrap_or(SIZE),
        scale: 120,
        compositor,
        keyboard: None,
        mods: Modifiers::default(),
        pointer: None,
        waiting: false,
        dirty: true,
        pacer: Pacer::default(),
        last: Instant::now(),
        timing: std::env::var_os("ROKOKU_TIMES").is_some(),
        other: Duration::ZERO,
        moved: false,
        end: None,
    };
    ready(ping);
    win.woken();
    trim();
    let end = loop {
        // A desktop that goes takes its window along, and that is no fault of the clock. The next one may already
        // have asked for it by then.
        let gone = events.dispatch(win.nap(), &mut win).is_err();
        if win.end.is_none() && !gone {
            win.draw(&qh);
        }
        if let Some(end) = win.end.take() {
            break end;
        }
        if gone || conn.flush().is_err() {
            break End::Closed;
        }
    };
    *kept = win.face.shapes().map(|s| (win.want.clone(), s));
    Ok(end)
}

/// Reading the fonts takes some memory for a moment, which stays with the process otherwise.
fn trim() {
    unsafe { libc::malloc_trim(0) };
}

impl Win {
    /// How long to sleep: until the next second, if somebody would see it.
    fn nap(&self) -> Option<Duration> {
        if self.waiting || self.unseen || !self.ready {
            return None;
        }
        if self.dirty || self.face.moving() {
            return Some(Duration::ZERO);
        }
        self.run.running().then(|| {
            let gone = self.run.time(&Now::read());
            // A little beyond it, or it would wake just before and find nothing to do.
            Duration::from_secs(gone.as_secs() + 1) - gone + Duration::from_micros(200)
        })
    }

    /// Does what was ordered, and wears what has come.
    fn woken(&mut self) {
        let begin = Instant::now();
        while let Ok(o) = self.orders.try_recv() {
            match o {
                Order::Changed => self.changed(),
                Order::Quit => self.end = Some(End::Quit),
                Order::Move => self.end = Some(End::Moved),
                // Already open.
                Order::Show => {}
                Order::Open if !self.run.fresh() => {}
                o => self.count(o),
            }
        }
        while let Ok(s) = self.cast.1.try_recv() {
            match s {
                Ok((want, s)) => {
                    // Several may be on their way. Only the font that is wanted now is worn.
                    if want == self.want {
                        self.face.cast(Arc::new(s));
                    }
                }
                Err(e) => eprintln!("{NAME}: {e}"),
            }
            trim();
        }
        self.dirty = true;
        self.other += begin.elapsed();
    }
    fn count(&mut self, o: Order) {
        self.run.follow(o);
        self.dirty = true;
    }
    fn changed(&mut self) {
        let (dress, want, calm) = match dress() {
            Ok(d) => d,
            Err(e) => return eprintln!("{NAME}: {e}"),
        };
        self.face.wear(dress);
        self.face.calm = calm;
        if want != self.want {
            self.want = want.clone();
            let (to, ping) = (self.cast.0.clone(), self.ping.clone());
            std::thread::spawn(move || {
                let _ = to.send(Shapes::find(&want).map(|s| (want, s)));
                ping.ping();
            });
        }
    }

    fn draw(&mut self, qh: &QueueHandle<Self>) {
        if self.waiting || self.unseen || !self.ready {
            return;
        }
        let now = Now::read();
        self.face.show(self.run.time(&now).as_secs(), self.run.running());
        self.face.resize(self.size.0 as f32, self.size.1 as f32, self.scale as f32 / 120.0, self.dragged);
        let begin = Instant::now();
        let gone = (begin - std::mem::replace(&mut self.last, begin)).as_secs_f64();
        let moves = self.face.moving();
        if moves {
            let dt = self.pacer.pace(gone);
            self.face.tick(dt);
        } else {
            self.pacer.rested();
            if !self.dirty {
                return;
            }
        }
        self.dirty = false;
        let moved = std::mem::replace(&mut self.moved, moves && self.face.moving());

        let picture = self.face.picture();
        let whole = picture.whole();
        let (w, h) = (whole.x1, whole.y1);
        let new = match &self.picture {
            Some(old) if old.whole() == whole => picture.changed(old, &self.face),
            _ => {
                self.held.clear();
                vec![whole]
            }
        };
        self.picture = Some(picture);
        let surface = self.window.wl_surface().clone();
        if new.is_empty() {
            // Something still moves, by less than can be seen: ask for the next frame all the same.
            if self.face.moving() {
                surface.frame(qh, FrameCallbackData(surface.clone()));
                self.window.commit();
                self.waiting = true;
            }
            return;
        }
        for held in &mut self.held {
            new.iter().for_each(|a| add_to(&mut held.old, *a));
        }
        let free = (0..self.held.len()).find(|i| self.held[*i].buffer.canvas(&mut self.pool).is_some());
        let i = match free {
            Some(i) => i,
            None => match self.pool.create_buffer(w, h, w * 4, wl_shm::Format::Argb8888) {
                Ok((buffer, _)) => {
                    self.held.push(Held { buffer, old: vec![whole] });
                    self.held.len() - 1
                }
                Err(e) => return eprintln!("{NAME}: no memory for the window: {e}"),
            },
        };
        let (held, picture) = (&mut self.held[i], self.picture.as_ref());
        let (Some(canvas), Some(picture)) = (held.buffer.canvas(&mut self.pool), picture) else { return };
        // SAFETY: the pool is shared memory, and any four bytes are a valid u32.
        let (before, px, _) = unsafe { canvas.align_to_mut::<u32>() };
        if !before.is_empty() {
            return eprintln!("{NAME}: the window's memory is not aligned");
        }
        self.face.paint(picture, px, &held.old);
        held.old.clear();
        for a in &new {
            surface.damage_buffer(a.x0, a.y0, a.x1 - a.x0, a.y1 - a.y0);
        }
        self.window.set_window_geometry(0, 0, self.size.0, self.size.1);
        match &self.viewport {
            Some(v) => v.set_destination(self.size.0 as i32, self.size.1 as i32),
            None => surface.set_buffer_scale((self.scale / 120).max(1) as i32),
        }
        surface.frame(qh, FrameCallbackData(surface.clone()));
        if held.buffer.attach_to(&surface).is_err() {
            return;
        }
        self.window.commit();
        self.waiting = true;
        if self.timing {
            let area: i64 = new.iter().map(|a| a.area()).sum();
            let ms = |d: Duration| d.as_secs_f64() * 1e3;
            let other = std::mem::take(&mut self.other);
            let work = ms(begin.elapsed());
            eprintln!(
                "frame {work:.2} ms, {area} px of {}, before it {:.2} ms, {} {gone:.4} s",
                whole.area(),
                ms(other),
                if moved { "moving" } else { "resting" }
            );
        }
    }
    fn typed(&mut self, e: KeyEvent) {
        // With one of these held it is a key of the desktop.
        if self.mods.ctrl || self.mods.alt || self.mods.logo {
            return;
        }
        match e.keysym {
            Keysym::space => self.count(Order::Toggle),
            Keysym::r | Keysym::R => self.count(Order::Restart),
            _ => {}
        }
    }
}

impl Drop for Win {
    fn drop(&mut self) {
        if let Some(v) = self.viewport.take() {
            v.destroy();
        }
        if let Some(f) = self.fractional.take() {
            f.destroy();
        }
    }
}

// --- What the compositor says

impl CompositorHandler for Win {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, new: i32) {
        if self.fractional.is_none() {
            self.scale = new.max(1) as u32 * 120;
            self.dirty = true;
        }
    }
    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: wl_output::Transform,
    ) {
    }
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, s: &wl_surface::WlSurface, _: u32) {
        if s == self.window.wl_surface() {
            self.waiting = false;
        }
    }
    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
}
impl OutputHandler for Win {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}
impl WindowHandler for Win {
    fn request_close(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &Window) {
        self.end = Some(End::Closed);
    }
    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &Window, c: WindowConfigure, _: u32) {
        let new = (c.new_size.0.map(|v| v.get()), c.new_size.1.map(|v| v.get()));
        let had = self.size;
        self.size = (new.0.unwrap_or(had.0), new.1.unwrap_or(had.1));
        self.unseen = c.state.contains(WindowState::SUSPENDED);
        self.dragged = c.state.contains(WindowState::RESIZING);
        // The desktop may wait for the new size before it goes on, so this frame is not saved for the next refresh.
        self.waiting &= self.size == had;
        self.ready = true;
        self.dirty = true;
    }
}
impl SeatHandler for Win {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat, c: Capability) {
        if c == Capability::Keyboard && self.keyboard.is_none() {
            let keys = self.seats.get_keyboard(qh, &seat, None);
            self.keyboard = keys.map_err(|e| eprintln!("{NAME}: no keyboard: {e}")).ok();
        }
        if c == Capability::Pointer && self.pointer.is_none() {
            let surface = self.compositor.create_surface(qh);
            self.pointer = self
                .seats
                .get_pointer_with_theme::<Self, ()>(qh, &seat, self.shm.wl_shm(), surface, ThemeSpec::System)
                .map_err(|e| eprintln!("{NAME}: no pointer: {e}"))
                .ok();
        }
    }
    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat, c: Capability) {
        if c == Capability::Keyboard
            && let Some(k) = self.keyboard.take()
        {
            k.release();
        }
        if c == Capability::Pointer {
            self.pointer = None;
        }
    }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}
impl KeyboardHandler for Win {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: &wl_surface::WlSurface,
        _: u32,
        _: &[u32],
        _: &[Keysym],
    ) {
    }
    fn leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: &wl_surface::WlSurface,
        _: u32,
    ) {
    }
    fn press_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, e: KeyEvent) {
        self.typed(e);
    }
    fn repeat_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, _: KeyEvent) {}
    fn release_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, _: KeyEvent) {
    }
    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        m: Modifiers,
        _: RawModifiers,
        _: u32,
    ) {
        self.mods = m;
    }
}
impl PointerHandler for Win {
    fn pointer_frame(
        &mut self,
        conn: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_pointer::WlPointer,
        events: &[PointerEvent],
    ) {
        for e in events.iter().filter(|e| &e.surface == self.window.wl_surface()).cloned().collect::<Vec<_>>() {
            match e.kind {
                PointerEventKind::Enter { .. } => {
                    if let Some(p) = &self.pointer {
                        // Without a theme for pointers it keeps the one it came with.
                        let _ = p.set_cursor(conn, CursorIcon::Default);
                    }
                }
                PointerEventKind::Press { button: 0x110, .. } => self.count(Order::Toggle),
                _ => {}
            }
        }
    }
}
impl ShmHandler for Win {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}
impl Dispatch2<WpFractionalScaleV1, Win> for Mine {
    fn event(
        &self,
        w: &mut Win,
        _: &WpFractionalScaleV1,
        e: wp_fractional_scale_v1::Event,
        _: &Connection,
        _: &QueueHandle<Win>,
    ) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = e
            && scale > 0
            && scale != w.scale
        {
            w.scale = scale;
            w.dirty = true;
        }
    }
}
macro_rules! silent { ($($t:ty),*) => { $(impl Dispatch2<$t, Win> for Mine { fn event(&self, _: &mut Win, _: &$t, _: <$t as Proxy>::Event, _: &Connection, _: &QueueHandle<Win>) {} })* } }
silent!(WpFractionalScaleManagerV1, WpViewporter, WpViewport);

delegate_registry!(Win);
impl ProvidesRegistryState for Win {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState, SeatState];
}
delegate_dispatch2!(Win);
