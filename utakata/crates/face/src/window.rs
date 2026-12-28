//! The Wayland window: events from the compositor go to the app, and what the app draws goes
//! to the compositor. A frame is only drawn when the compositor asks for one, and nothing is
//! sent when nothing has changed.
//!
//! What the compositor says comes in by `window/events.rs`.
mod events;

use crate::{
    Order, Taste, Wake, Wish,
    app::{App, Ask},
    keys::Key,
    look::Look,
    paint::{self, Pixels, Scene},
    room::Place,
    water::Pacer,
};
use events::text_kind;
use smithay_client_toolkit::{
    compositor::{CompositorState, FrameCallbackData},
    data_device_manager::{DataDeviceManagerState, data_device::DataDevice},
    dispatch2::Dispatch2,
    output::OutputState,
    primary_selection::{PrimarySelectionManagerState, device::PrimarySelectionDevice},
    reexports::{
        calloop::{
            EventLoop, Interest, LoopHandle, Mode, PostAction,
            generic::Generic,
            ping::{Ping, make_ping},
        },
        calloop_wayland_source::WaylandSource,
        client::{
            Connection, Proxy, QueueHandle,
            globals::{GlobalList, registry_queue_init},
            protocol::{wl_keyboard, wl_shm, wl_surface},
        },
        protocols::wp::{
            fractional_scale::v1::client::{
                wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1, wp_fractional_scale_v1::WpFractionalScaleV1,
            },
            pointer_gestures::zv1::client::{
                zwp_pointer_gesture_pinch_v1::ZwpPointerGesturePinchV1, zwp_pointer_gestures_v1::ZwpPointerGesturesV1,
            },
            text_input::zv3::client::{
                zwp_text_input_manager_v3::ZwpTextInputManagerV3, zwp_text_input_v3::ZwpTextInputV3,
            },
            viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
        },
        protocols::xdg::toplevel_tag::v1::client::xdg_toplevel_tag_manager_v1::XdgToplevelTagManagerV1,
    },
    registry::RegistryState,
    seat::{
        SeatState,
        keyboard::{KeyEvent, Modifiers},
        pointer::{CursorIcon, ThemedPointer},
    },
    shell::{
        WaylandSurface,
        xdg::{
            XdgShell,
            window::{Window, WindowDecorations},
        },
    },
    shm::{
        Shm,
        slot::{Buffer, SlotPool},
    },
};
use std::{
    fs,
    io::{self, Read},
    os::fd::AsFd,
    path::PathBuf,
    sync::mpsc::{Receiver, Sender, channel},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use utakata_ink::Composed;
use utakata_keep::Keep;

struct Waker(Ping);
impl Wake for Waker {
    fn wake(&self) {
        self.0.ping();
    }
}

/// User data for the Wayland objects that the toolkit does not handle.
struct Mine;

/// What was read from the clipboard.
enum Pasted {
    Text(String),
    /** From a web page: as Markdown, and as plain text. */
    Web(String, String),
    /** For reading the words in it. */
    Read(Vec<u8>),
    /** To show in the note. */
    Picture(&'static str, Vec<u8>),
}

impl Pasted {
    fn text(b: Vec<u8>) -> Pasted {
        Pasted::Text(String::from_utf8_lossy(&b).into_owned())
    }
}

/// A buffer, and which parts of it still show an older frame.
struct Held {
    buffer: Buffer,
    old: Vec<Pixels>,
}

/// The window while it is open. It is made anew each time.
struct Shown {
    window: Window,
    viewport: Option<WpViewport>,
    fractional: Option<WpFractionalScaleV1>,
    ready: bool,
    /// The height the desktop said last, and what it was told.
    offered: u32,
    tag: String,
}

struct Win {
    app: App,
    orders: Receiver<Order>,
    wishes: Sender<Wish>,
    taste: Box<dyn Fn() -> Taste>,
    registry: RegistryState,
    seats: SeatState,
    outputs: OutputState,
    compositor: CompositorState,
    shell: XdgShell,
    shm: Shm,
    pool: SlotPool,
    held: Vec<Held>,
    pixels: (i32, i32),
    scene: Scene,
    shown: Option<Shown>,
    size: (u32, u32),
    place: Place,
    /// When the monitors last changed.
    screens: Instant,
    /// In 120ths, as the protocol counts.
    scale: u32,
    viewporter: Option<WpViewporter>,
    fractions: Option<WpFractionalScaleManagerV1>,
    tags: Option<XdgToplevelTagManagerV1>,
    handle: LoopHandle<'static, Win>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    mods: Modifiers,
    pointer: Option<ThemedPointer>,
    cursor: Option<CursorIcon>,
    gestures: Option<ZwpPointerGesturesV1>,
    pinch: Option<ZwpPointerGesturePinchV1>,
    inputs: Option<ZwpTextInputManagerV3>,
    input: Option<ZwpTextInputV3>,
    composed: Composed,
    clipboards: DataDeviceManagerState,
    clipboard: Option<DataDevice>,
    selections: Option<PrimarySelectionManagerState>,
    selection: Option<PrimarySelectionDevice>,
    pasted: (Sender<Pasted>, Receiver<Pasted>),
    ping: Ping,
    /// A frame was sent and the compositor has not asked for the next.
    waiting: bool,
    dirty: bool,
    pacer: Pacer,
    last: Instant,
    began: Instant,
    /// When it was asked to open, to time the first frame.
    asked: Option<Instant>,
    timing: bool,
    /// When the last key came that no frame shows yet.
    pressed: Option<Instant>,
    quit: bool,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}
fn size_file() -> Option<PathBuf> {
    let state = std::env::var_os("XDG_STATE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/state")))?;
    Some(state.join("utakata/size"))
}
fn size_kept() -> Option<(u32, u32)> {
    let s = fs::read_to_string(size_file()?).ok()?;
    let (w, h) = s.trim().split_once('x')?;
    Some((w.parse::<u32>().ok()?.clamp(320, 8000), h.parse::<u32>().ok()?.clamp(240, 8000)))
}

pub fn run(
    keep: Keep,
    orders: Receiver<Order>,
    wishes: Sender<Wish>,
    ready: impl FnOnce(Box<dyn Wake>),
    taste: Box<dyn Fn() -> Taste>,
) -> io::Result<()> {
    let e = |what: &'static str| move |e: &dyn std::fmt::Display| io::Error::other(format!("{what}: {e}"));
    let conn = Connection::connect_to_env().map_err(|x| e("no Wayland desktop was found")(&x))?;
    let (globals, queue) = registry_queue_init::<Win>(&conn).map_err(|x| e("the desktop does not answer")(&x))?;
    let qh = queue.handle();
    let mut events: EventLoop<Win> = EventLoop::try_new().map_err(|x| e("no event loop")(&x))?;
    WaylandSource::new(conn.clone(), queue).insert(events.handle()).map_err(|x| e("no event loop")(&x))?;
    let (ping, source) = make_ping()?;
    events.handle().insert_source(source, |_, _, w: &mut Win| w.woken()).map_err(|x| e("no event loop")(&x))?;

    // `keep` has a file descriptor that tells when another program changed the folder.
    let notes = keep.as_fd().try_clone_to_owned()?;
    events
        .handle()
        .insert_source(Generic::new(notes, Interest::READ, Mode::Level), |_, _, w: &mut Win| {
            w.clock();
            w.app.look_round();
            w.dirty = true;
            Ok(PostAction::Continue)
        })
        .map_err(|x| e("no event loop")(&x))?;

    let compositor =
        CompositorState::bind(&globals, &qh).map_err(|x| e("the desktop does not offer wl_compositor")(&x))?;
    let shell = XdgShell::bind(&globals, &qh).map_err(|x| e("the desktop does not offer xdg_wm_base")(&x))?;
    let shm = Shm::bind(&globals, &qh).map_err(|x| e("the desktop does not offer wl_shm")(&x))?;
    let clipboards = DataDeviceManagerState::bind(&globals, &qh)
        .map_err(|x| e("the desktop does not offer wl_data_device_manager")(&x))?;
    fn may<I: Proxy + 'static>(g: &GlobalList, qh: &QueueHandle<Win>, v: u32) -> Option<I>
    where
        Mine: Dispatch2<I, Win>,
    {
        g.bind(qh, 1..=v, Mine).ok()
    }
    let place = Place::new(size_kept());
    let size = place.size();
    let pool = SlotPool::new((size.0 * size.1 * 4) as usize, &shm).map_err(|x| e("no memory for the window")(&x))?;
    let app = App::new(keep, taste(), Look::now()?, wishes.clone(), now())?;
    let mut win = Win {
        app,
        orders,
        wishes,
        taste,
        registry: RegistryState::new(&globals),
        seats: SeatState::new(&globals, &qh),
        outputs: OutputState::new(&globals, &qh),
        compositor,
        shell,
        shm,
        pool,
        held: vec![],
        pixels: (0, 0),
        scene: Scene::default(),
        shown: None,
        size,
        place,
        screens: Instant::now(),
        scale: 120,
        viewporter: may(&globals, &qh, 1),
        fractions: may(&globals, &qh, 1),
        tags: may(&globals, &qh, 1),
        handle: events.handle(),
        keyboard: None,
        mods: Modifiers::default(),
        pointer: None,
        cursor: None,
        gestures: may(&globals, &qh, 3),
        pinch: None,
        inputs: may(&globals, &qh, 1),
        input: None,
        composed: Default::default(),
        clipboards,
        clipboard: None,
        selections: PrimarySelectionManagerState::bind(&globals, &qh).ok(),
        selection: None,
        pasted: channel(),
        ping: ping.clone(),
        waiting: false,
        dirty: false,
        pacer: Pacer::default(),
        last: Instant::now(),
        began: Instant::now(),
        asked: None,
        pressed: None,
        timing: std::env::var_os("UTAKATA_TIMES").is_some(),
        quit: false,
    };
    // Render the letters before anybody waits for them.
    win.app.resize(size.0 as f32, size.1 as f32, 1.0);
    win.app.scene();
    let done = ping.clone();
    win.app.words.pictures.ping = Some(std::sync::Arc::new(move || done.ping()));
    ready(Box::new(Waker(ping)));
    win.woken();
    while !win.quit {
        let wait = win.app.wake_at().map(|t| Duration::from_secs_f64((t - win.began.elapsed().as_secs_f64()).max(0.0)));
        events.dispatch(wait, &mut win).map_err(|x| e("the connection to the desktop was lost")(&x))?;
        win.clock();
        win.dirty |= win.app.wake();
        win.asked_for();
        win.draw(&qh);
        conn.flush().map_err(|x| e("the connection to the desktop was lost")(&x))?;
    }
    win.app.settle_now();
    Ok(())
}

impl Win {
    fn clock(&mut self) {
        self.app.time(self.began.elapsed().as_secs_f64(), now());
    }

    /// Handles new orders and whatever was read from the clipboard.
    fn woken(&mut self) {
        self.clock();
        while let Ok(o) = self.orders.try_recv() {
            match o {
                Order::Show => {
                    self.fetch();
                    self.show();
                }
                Order::Hide => self.hide(),
                Order::Toggle => {
                    if self.shown.is_some() && self.app.active {
                        self.hide()
                    } else {
                        self.fetch();
                        self.show()
                    }
                }
                Order::Changed => match Look::now() {
                    Ok(l) => {
                        let t = (self.taste)();
                        self.app.dress(l, t);
                    }
                    Err(e) => self.app.say(e.to_string()),
                },
                Order::Open(_) | Order::New(_) | Order::Search(_) | Order::Settings => {
                    self.fetch();
                    self.app.order(o);
                    self.show();
                }
                _ => self.app.order(o),
            }
        }
        while let Ok(p) = self.pasted.1.try_recv() {
            match p {
                Pasted::Text(t) => self.app.paste(&t),
                Pasted::Web(m, t) => self.app.paste_web(&m, &t),
                Pasted::Read(p) => {
                    let _ = self.wishes.send(Wish::Words(p));
                }
                Pasted::Picture(name, p) => {
                    self.app.paste("");
                    self.app.attach(name, &p);
                }
            }
        }
        self.dirty = true;
    }
    fn asked_for(&mut self) {
        for a in std::mem::take(&mut self.app.asks) {
            match a {
                Ask::Hide => self.hide(),
                Ask::Quit => self.quit = true,
                Ask::Paste => {
                    let Some(offer) = self.clipboard.as_ref().and_then(|c| c.data().selection_offer()) else {
                        self.app.paste("");
                        continue;
                    };
                    let picture = [("image/png", "picture.png"), ("image/jpeg", "picture.jpg")]
                        .into_iter()
                        .find(|k| offer.with_mime_types(|all| all.iter().any(|a| a == k.0)));
                    let web = offer.with_mime_types(|all| all.iter().any(|a| a == "text/html"));
                    match (offer.with_mime_types(text_kind), picture) {
                        // Asked for in this order and read in this order, as the other program may write one after the other.
                        (Some(m), _) if web => match (offer.receive("text/html".into()), offer.receive(m)) {
                            (Ok(page), Ok(p)) => self.read(page, move |page| {
                                let mut text = vec![];
                                let _ = p.take(64 << 20).read_to_end(&mut text);
                                match (utakata_ink::from_web(&String::from_utf8_lossy(&page)), Pasted::text(text)) {
                                    (Some(m), Pasted::Text(t)) => Pasted::Web(m, t),
                                    (_, t) => t,
                                }
                            }),
                            (_, Ok(p)) => self.read(p, Pasted::text),
                            _ => self.app.paste(""),
                        },
                        (Some(m), _) => match offer.receive(m) {
                            Ok(p) => self.read(p, Pasted::text),
                            Err(_) => self.app.paste(""),
                        },
                        (None, Some((m, name))) => {
                            if let Ok(p) = offer.receive(m.into()) {
                                self.read(p, move |b| Pasted::Picture(name, b));
                            }
                        }
                        _ => {
                            self.app.paste("");
                            self.app.say("The clipboard has neither text nor a picture");
                        }
                    }
                }
                Ask::Read => {
                    let words = self
                        .clipboard
                        .as_ref()
                        .and_then(|c| c.data().selection_offer())
                        .and_then(|o| Some((o.with_mime_types(text_kind)?, o)));
                    if let Some((m, o)) = words {
                        if let Ok(p) = o.receive(m) {
                            self.read(p, Pasted::text);
                        }
                        continue;
                    }
                    let png = |all: &[String]| all.iter().any(|a| a == "image/png").then(|| "image/png".to_string());
                    match self
                        .clipboard
                        .as_ref()
                        .and_then(|c| c.data().selection_offer())
                        .and_then(|o| Some((o.with_mime_types(png)?, o)))
                    {
                        Some((m, o)) => {
                            if let Ok(p) = o.receive(m) {
                                self.read(p, Pasted::Read);
                            }
                        }
                        None => self.app.say("The clipboard has neither text nor a picture"),
                    }
                }
            }
        }
    }
    /// Reads the clipboard in a thread, as the other program may be slow.
    fn read(&self, pipe: impl Read + Send + 'static, what: impl FnOnce(Vec<u8>) -> Pasted + Send + 'static) {
        let (to, ping) = (self.pasted.0.clone(), self.ping.clone());
        std::thread::spawn(move || {
            let mut all = vec![];
            if pipe.take(64 << 20).read_to_end(&mut all).is_ok() && to.send(what(all)).is_ok() {
                ping.ping();
            }
        });
    }

    /// Closes a window that is open elsewhere without the keyboard, as on another workspace, so that it opens here.
    fn fetch(&mut self) {
        if !self.app.active && self.shown.as_ref().is_some_and(|s| s.ready) {
            self.hide();
        }
    }
    fn show(&mut self) {
        if self.shown.is_some() {
            return;
        }
        self.asked = Some(Instant::now());
        self.dirty = true;
    }
    fn make_window(&mut self, qh: &QueueHandle<Win>) {
        let surface = self.compositor.create_surface(qh);
        let fractional = self.fractions.as_ref().map(|f| f.get_fractional_scale(&surface, qh, Mine));
        let viewport = self.viewporter.as_ref().map(|v| v.get_viewport(&surface, qh, Mine));
        let window = self.shell.create_window(surface, WindowDecorations::RequestServer, qh);
        window.set_title("Utakata");
        window.set_app_id("utakata");
        window.set_min_size(Some((360, 280)));
        window.commit();
        self.waiting = false;
        self.app.shown();
        self.shown = Some(Shown { window, viewport, fractional, ready: false, offered: 0, tag: String::new() });
    }
    fn hide(&mut self) {
        self.asked = None;
        let Some(s) = self.shown.take() else { return };
        self.app.hidden();
        if let Some(v) = s.viewport {
            v.destroy();
        }
        if let Some(f) = s.fractional {
            f.destroy();
        }
        drop(s.window);
        self.waiting = false;
        self.app.active = false;
        // Hidden, it needs no pictures of itself. The next first one is painted whole in any case.
        self.held.clear();
        (self.pixels, self.scene) = ((0, 0), Scene::default());
        match SlotPool::new(4096, &self.shm) {
            Ok(p) => self.pool = p,
            Err(e) => eprintln!("utakata: the window's memory could not be given back: {e}"),
        }
        let _ = self.wishes.send(Wish::Hidden);
        if let (Some(size), Some(f)) = (self.place.away(), size_file()) {
            let kept = f
                .parent()
                .map_or(Ok(()), fs::create_dir_all)
                .and_then(|()| fs::write(&f, format!("{}x{}\n", size.0, size.1)));
            if let Err(e) = kept {
                eprintln!("utakata: the size of the window could not be saved: {e}");
            }
        }
    }

    fn draw(&mut self, qh: &QueueHandle<Win>) {
        if self.asked.is_some() && self.shown.is_none() {
            self.make_window(qh);
        }
        let moving = self.app.moving();
        if self.waiting || !(self.dirty || moving) {
            return;
        }
        let Some(shown) = self.shown.as_mut().filter(|s| s.ready) else { return };
        let begin = Instant::now();
        let gone = (begin - self.last).as_secs_f64();
        self.last = begin;
        if moving {
            let dt = self.pacer.pace(gone);
            self.app.tick(dt);
        } else {
            self.pacer.rested();
        }
        self.dirty = false;

        // As high as its content, unless somebody gave it a size.
        let scale = self.scale as f32 / 120.0;
        let whole = self.place.size();
        // Without a viewport the height cannot change smoothly.
        self.app.room = self.place.room().filter(|_| shown.viewport.is_some());
        let mut size = whole;
        if self.app.room.is_some() {
            self.app.w = whole.0 as f32;
            self.app.words.scale(scale);
            size.1 = self.app.reach().clamp(1.0, whole.1 as f32) as u32;
            self.place.took((size.0, self.app.h as u32), size.1);
        } else {
            self.app.resize(size.0 as f32, size.1 as f32, scale);
        }
        // Hyprland does not go by the height of what it is sent. Its config reads the height from the
        // tag (hypr/.config/hypr/hyprland.lua), which has to come before the picture.
        if let Some(tags) = &self.tags {
            let tag = match self.app.room {
                Some(_) if size.1 != self.app.h as u32 => format!("flows {}", size.1),
                Some(_) => format!("rests {}", size.1),
                None => "stays".to_string(),
            };
            if tag != shown.tag {
                tags.set_toplevel_tag(shown.window.xdg_toplevel(), tag.clone());
                shown.tag = tag;
            }
            // It squeezes a picture that is lower than it last said, and cuts one that is higher.
            if self.app.room.is_some() {
                size.1 = size.1.max(shown.offered).min(whole.1);
            }
        }
        let grown = std::mem::replace(&mut self.size, size) != size;
        // The buffer is as high as the window may get, and only part of it is shown. So a window
        // that grows needs no new buffer, and nothing is painted twice.
        let px = |v: u32| ((v * self.scale + 60) / 120) as i32;
        let (w, h) = (px(whole.0), px(whole.1));
        let part = size.1 as f64 * self.scale as f64 / 120.0;
        let scene = self.app.scene();
        let built = begin.elapsed();
        let mut new = if self.pixels == (w, h) {
            scene.changed(&self.scene)
        } else {
            self.held.clear();
            self.pixels = (w, h);
            vec![Pixels { x0: 0, y0: 0, x1: w, y1: h }]
        };
        // While the colours fade, everything has to be painted.
        if self.app.fading() {
            new = vec![Pixels { x0: 0, y0: 0, x1: w, y1: h }];
        }
        self.scene = scene;
        for b in &mut self.held {
            for a in &new {
                paint::add(&mut b.old, *a);
            }
        }
        let surface = shown.window.wl_surface();
        let first = self.asked.is_some();
        if new.is_empty() && !first && !grown {
            self.pressed = None;
            // Something still moves, by less than a pixel: ask for the next frame all the same.
            if self.app.moving() {
                surface.frame(qh, FrameCallbackData(surface.clone()));
                shown.window.commit();
                self.waiting = true;
            }
            return;
        }
        let free = (0..self.held.len()).find(|i| self.held[*i].buffer.canvas(&mut self.pool).is_some());
        let i = match free {
            Some(i) => i,
            None => match self.pool.create_buffer(w, h, w * 4, wl_shm::Format::Xrgb8888) {
                Ok((buffer, _)) => {
                    self.held.push(Held { buffer, old: vec![Pixels { x0: 0, y0: 0, x1: w, y1: h }] });
                    self.held.len() - 1
                }
                Err(e) => {
                    eprintln!("utakata: no memory for the window: {e}");
                    return;
                }
            },
        };
        let held = &mut self.held[i];
        let Some(canvas) = held.buffer.canvas(&mut self.pool) else { return };
        // SAFETY: the pool is shared memory, and any four bytes are a valid u32.
        let (before, px, _) = unsafe { canvas.align_to_mut::<u32>() };
        if !before.is_empty() {
            eprintln!("utakata: the window's memory is not aligned");
            return;
        }
        self.scene.paint(px, w, h, &held.old, self.app.tones());
        self.app.painted();
        held.old.clear();
        if first || grown {
            surface.damage_buffer(0, 0, w, h);
        }
        for a in &new {
            surface.damage_buffer(a.x0, a.y0, a.x1 - a.x0, a.y1 - a.y0);
        }
        match &shown.viewport {
            Some(v) => {
                v.set_source(0.0, 0.0, w as f64, part.min(h as f64));
                v.set_destination(self.size.0 as i32, self.size.1 as i32);
            }
            None => surface.set_buffer_scale((self.scale / 120).max(1) as i32),
        }
        surface.frame(qh, FrameCallbackData(surface.clone()));
        if held.buffer.attach_to(surface).is_err() {
            return;
        }
        shown.window.commit();
        self.waiting = true;
        if self.timing {
            let area: i64 = new.iter().map(|a| a.area()).sum();
            eprintln!(
                "frame {:.2} ms, of it the scene {:.2} ms, {} px{}",
                begin.elapsed().as_secs_f64() * 1e3,
                built.as_secs_f64() * 1e3,
                area,
                self.asked.map_or(String::new(), |a| format!(
                    ", first picture after {:.2} ms",
                    a.elapsed().as_secs_f64() * 1e3
                ))
            );
        }
        if let Some(p) = self.pressed.take().filter(|_| self.timing) {
            eprintln!("key seen after {:.2} ms", p.elapsed().as_secs_f64() * 1e3);
        }
        self.asked = None;
        self.tell_input();
    }

    /// Tells the input method where the caret is.
    fn tell_input(&mut self) {
        let Some(i) = self.input.as_ref().filter(|_| self.app.active) else { return };
        let r = self.app.caret_seen();
        let (text, at, from) = self.app.surrounding();
        i.set_surrounding_text(text, at as i32, from as i32);
        i.set_cursor_rectangle(r.x as i32, r.y as i32, r.w.max(1.0) as i32, r.h as i32);
        i.commit();
    }
    fn typed(&mut self, e: KeyEvent) {
        self.clock();
        self.pressed.get_or_insert_with(Instant::now);
        let k = Key {
            sym: e.keysym,
            code: e.raw_code,
            text: e.utf8,
            ctrl: self.mods.ctrl,
            alt: self.mods.alt,
            shift: self.mods.shift,
            logo: self.mods.logo,
        };
        if !k.sym.is_modifier_key() {
            self.app.typing();
        }
        self.app.key(&k);
        self.dirty = true;
    }
    fn mine(&self, s: &wl_surface::WlSurface) -> bool {
        self.shown.as_ref().is_some_and(|x| x.window.wl_surface() == s)
    }
    fn point_with(&mut self, conn: &Connection, icon: CursorIcon) {
        if self.cursor == Some(icon) {
            return;
        }
        if let Some(p) = &self.pointer
            && p.set_cursor(conn, icon).is_ok()
        {
            self.cursor = Some(icon);
        }
    }
}
