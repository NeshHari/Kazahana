//! Minato in a window of another desktop, the host. Frames are drawn into a texture, as without a
//! screen (headless.rs), and the damage is copied into the window's buffers: on the graphics card
//! if the host's card can be shared, otherwise through shared memory.
//!
//! The host's frame callbacks set the pace. A minimised window gets none; then a slow timer takes
//! over, so that the programs and the window manager inside do not wait until somebody looks.
//!
//! There is one window, so there is one screen. Its size is the window's, and so is its scale until
//! someone inside sets another. The host's pointer is hidden over it. A game's pointer lock cannot
//! lock the host's pointer, and there is no night light, because the host decides about both.

use crate::head::{Back, Head};
use crate::host::{Ear, Said};
use crate::input::{In, Touch};
use crate::pace::Beat;
use crate::shots::{Area, tidy};
use crate::{Gpu, Minato, Screens, devices::Kind};
use calloop::{Interest, Mode as Poll, PostAction, generic::Generic};
use smithay::backend::{
    allocator::{
        Allocator, Buffer, Fourcc, Modifier,
        dmabuf::{AsDmabuf, Dmabuf},
        gbm::{GbmAllocator, GbmBufferFlags, GbmDevice},
    },
    drm::{DrmNode, NodeType},
    renderer::{
        Bind, Blit, ExportMem, ImportDma, TextureFilter,
        gles::{GlesRenderer, GlesTexture},
    },
};
use smithay::output::{Mode, Scale};
use smithay::utils::{DeviceFd, Logical, Physical, Point, Rectangle, Size};
use smithay::wayland::dmabuf::DmabufFeedbackBuilder;
use std::collections::BTreeSet;
use std::os::{
    fd::{AsFd, AsRawFd, FromRawFd, OwnedFd},
    unix::fs::FileExt,
};
use std::time::Duration;
use wayland_client::{
    Connection, EventQueue, Proxy, QueueHandle,
    globals::{GlobalList, registry_queue_init},
    protocol::{
        wl_buffer::WlBuffer,
        wl_compositor::WlCompositor,
        wl_output::WlOutput,
        wl_seat::WlSeat,
        wl_shm::{self, WlShm},
        wl_surface::WlSurface,
    },
};
use wayland_protocols::{
    wp::{
        fractional_scale::v1::client::{
            wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1, wp_fractional_scale_v1::WpFractionalScaleV1,
        },
        linux_dmabuf::zv1::client::{
            zwp_linux_buffer_params_v1::{Flags, ZwpLinuxBufferParamsV1},
            zwp_linux_dmabuf_v1::ZwpLinuxDmabufV1,
        },
        viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
    },
    xdg::{
        decoration::zv1::client::{
            zxdg_decoration_manager_v1::ZxdgDecorationManagerV1, zxdg_toplevel_decoration_v1::Mode as Frame,
        },
        shell::client::{xdg_surface::XdgSurface, xdg_toplevel::XdgToplevel, xdg_wm_base::XdgWmBase},
    },
};

type Fails = Box<dyn std::error::Error>;

/// Without a frame callback for this long, the window is taken to be hidden.
const AWAY: Duration = Duration::from_millis(250);
/// One on the host's screen, one queued, one being drawn into, and one more for a slow host.
const BUFFERS: usize = 4;
/// Ctrl, Shift, Alt and Super, left and right (evdev codes).
const MODIFIERS: [u32; 8] = [29, 42, 54, 56, 97, 100, 125, 126];

pub struct Window {
    conn: Connection,
    queue: EventQueue<Ear>,
    ear: Ear,
    surface: WlSurface,
    xdg: XdgSurface,
    _top: XdgToplevel,
    /// Needed for fractional scales. Without it there are only whole ones.
    viewport: Option<WpViewport>,
    _fine: Option<WpFractionalScaleV1>,
    shm: WlShm,
    card: Option<Card>,
    buffers: Vec<Held>,
    last: u64,
    /// In the host's logical pixels.
    size: Size<i32, Logical>,
    scale: f64,
    /// The sizes at the last commit.
    shown: Option<(Size<i32, Logical>, Size<i32, Physical>)>,
    /// The damage since then.
    unseen: Vec<Area>,
    /// Someone inside, or whoever started it, chose the scale.
    own_scale: bool,
    /// A frame callback is pending.
    waits: bool,
    /// The last frame could not be committed: the host holds all the buffers.
    behind: bool,
    /// Counts the frames, for the timer that stands in for the host's callbacks.
    turn: u64,
    down: Down,
    pub lost: bool,
}

/// The keys and buttons pressed while the window had the focus. The release of any other
/// belongs to a press in another window.
#[derive(Default)]
struct Down {
    keys: BTreeSet<u32>,
    buttons: BTreeSet<u32>,
}

impl Down {
    /// Whether this changes anything.
    fn news(all: &mut BTreeSet<u32>, code: u32, down: bool) -> bool {
        if down { all.insert(code) } else { all.remove(&code) }
    }
    /// The keyboard focus came while these keys were down. Only held modifiers count: the
    /// others were typed elsewhere.
    fn came(&mut self, keys: &[u32]) -> Vec<u32> {
        keys.iter().copied().filter(|k| MODIFIERS.contains(k) && self.keys.insert(*k)).collect()
    }
}

/// The host's graphics card, and the modifiers it accepts for our buffers.
struct Card {
    node: DrmNode,
    gbm: GbmDevice<DeviceFd>,
    way: ZwpLinuxDmabufV1,
    forms: Vec<Modifier>,
}

/// A buffer shared with the host.
struct Held {
    id: u64,
    wl: WlBuffer,
    size: Size<i32, Physical>,
    place: Place,
    /// The host has released it.
    free: bool,
    /// The damage since it was last filled.
    stale: Vec<Area>,
}
enum Place {
    Memory(Mapped),
    Card(Dmabuf),
}
struct Mapped(*mut u8, usize);

impl Drop for Mapped {
    fn drop(&mut self) {
        // SAFETY: it was mapped with this length, and nothing points into it any more.
        unsafe { libc::munmap(self.0.cast(), self.1) };
    }
}
impl Drop for Held {
    fn drop(&mut self) {
        self.wl.destroy();
    }
}

impl Mapped {
    fn new(len: usize) -> std::io::Result<(OwnedFd, Mapped)> {
        // SAFETY: plain calls; each result is checked before it is used.
        unsafe {
            let fd = libc::memfd_create(c"minato".as_ptr(), libc::MFD_CLOEXEC);
            if fd < 0 {
                return Err(std::io::Error::last_os_error());
            }
            let fd = OwnedFd::from_raw_fd(fd);
            if libc::ftruncate(fd.as_raw_fd(), len as libc::off_t) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            let at = libc::mmap(
                std::ptr::null_mut(),
                len,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_SHARED,
                fd.as_raw_fd(),
                0,
            );
            if at == libc::MAP_FAILED {
                return Err(std::io::Error::last_os_error());
            }
            Ok((fd, Mapped(at.cast(), len)))
        }
    }
}

impl Held {
    /// Brings it up to date with the texture.
    fn fill(&mut self, r: &mut GlesRenderer, texture: &mut GlesTexture) -> Result<(), Fails> {
        let from = r.bind(texture)?;
        match &mut self.place {
            Place::Card(b) => {
                let mut onto = r.bind(b)?;
                for a in &self.stale {
                    r.blit(&from, &mut onto, *a, *a, TextureFilter::Nearest)?;
                }
                // Not every driver has implicit sync, so wait until the copy is done.
                // SAFETY: a plain call on the renderer's own context.
                r.with_context(|gl| unsafe { gl.Finish() })?;
            }
            Place::Memory(to) => {
                let row = self.size.w as usize * 4;
                for a in &self.stale {
                    let map = r.copy_framebuffer(
                        &from,
                        Rectangle::new((a.loc.x, a.loc.y).into(), (a.size.w, a.size.h).into()),
                        Fourcc::Abgr8888,
                    )?;
                    let bytes = r.map_texture(&map)?;
                    let wide = a.size.w as usize * 4;
                    for (y, line) in bytes.chunks_exact(wide).take(a.size.h as usize).enumerate() {
                        let at = (a.loc.y as usize + y) * row + a.loc.x as usize * 4;
                        assert!(at + wide <= to.1);
                        // SAFETY: within the mapping, as just asserted. The host only reads it, and not
                        // before the commit.
                        let onto = unsafe { std::slice::from_raw_parts_mut(to.0.add(at), wide) };
                        for (t, p) in onto.chunks_exact_mut(4).zip(line.chunks_exact(4)) {
                            t.copy_from_slice(&[p[2], p[1], p[0], 0xff]);
                        }
                    }
                }
            }
        }
        self.stale.clear();
        Ok(())
    }
}

/// The size in pixels of a window of this logical size.
fn pixels(size: Size<i32, Logical>, scale: f64) -> Size<i32, Physical> {
    let of = |v: i32| ((v as f64 * scale).round() as i32).clamp(1, 16384);
    (of(size.w), of(size.h)).into()
}

impl Card {
    /// The host's graphics card, if we can draw on it too and the host accepts the buffers. The error says why not.
    fn open(globals: &GlobalList, queue: &mut EventQueue<Ear>, ear: &mut Ear) -> Result<(Card, Gpu), Fails> {
        let qh = queue.handle();
        // version 4 is the first that says which card
        let way: ZwpLinuxDmabufV1 =
            globals.bind(&qh, 4..=4, ()).map_err(|_| "the host does not accept buffers from a graphics card")?;
        let said = way.get_default_feedback(&qh, ());
        queue.roundtrip(ear)?;
        said.destroy();
        let offer = std::mem::take(&mut ear.offer);
        let node = DrmNode::from_dev_id(offer.device.ok_or("the host does not say which graphics card it uses")? as _)?;
        let path = node.dev_path_with_type(NodeType::Render).ok_or("the host's graphics card has no render node")?;
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let gbm = GbmDevice::new(DeviceFd::from(OwnedFd::from(file)))?;
        let gpu = crate::gpu::open(gbm.clone())?;
        let (table, len) = offer.table.ok_or("the host names no buffer formats")?;
        let theirs = forms(&std::fs::File::from(table), len, &offer.places)?;
        let ours = gpu.renderer.egl_context().dmabuf_render_formats().clone();
        let forms: Vec<Modifier> = ours
            .iter()
            .filter(|f| f.code == Fourcc::Xrgb8888)
            .map(|f| f.modifier)
            .filter(|m| theirs.contains(&(*m).into()))
            .collect();
        if forms.is_empty() {
            return Err("the host accepts none of the buffer formats Minato can draw".into());
        }
        let card = Card { node, gbm, way, forms };
        // Try one buffer now. Later ones are made with create_immed, where a refusal ends the connection.
        let (_, params, form) = card.buffer((64, 64).into(), &qh)?;
        params.create(64, 64, form as u32, Flags::empty());
        ear.tried = None;
        while ear.tried.is_none() {
            queue.blocking_dispatch(ear)?;
        }
        params.destroy();
        ear.tried.take().flatten().ok_or("the host refused a buffer")?.destroy();
        println!("minato: shares the graphics card {} with the host", path.display());
        Ok((card, gpu))
    }

    fn buffer(
        &self,
        size: Size<i32, Physical>,
        qh: &QueueHandle<Ear>,
    ) -> Result<(Dmabuf, ZwpLinuxBufferParamsV1, Fourcc), Fails> {
        let made = GbmAllocator::new(self.gbm.clone(), GbmBufferFlags::RENDERING).create_buffer(
            size.w as u32,
            size.h as u32,
            Fourcc::Xrgb8888,
            &self.forms,
        )?;
        let b = made.export()?;
        let params = self.way.create_params(qh, ());
        let form: u64 = b.format().modifier.into();
        for (n, ((fd, offset), stride)) in b.handles().zip(b.offsets()).zip(b.strides()).enumerate() {
            params.add(fd, n as u32, offset, stride, (form >> 32) as u32, form as u32);
        }
        let code = b.format().code;
        Ok((b, params, code))
    }
}

/// The modifiers the host accepts for Xrgb8888. `places` are the indices of its format table that count.
fn forms(table: &std::fs::File, len: u32, places: &[u16]) -> std::io::Result<BTreeSet<u64>> {
    let mut all = BTreeSet::new();
    for at in places.iter().map(|p| *p as u64 * 16).filter(|at| at + 16 <= len as u64) {
        let mut b = [0u8; 16];
        table.read_exact_at(&mut b, at)?;
        if u32::from_ne_bytes([b[0], b[1], b[2], b[3]]) == Fourcc::Xrgb8888 as u32 {
            all.insert(u64::from_ne_bytes([b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]]));
        }
    }
    Ok(all)
}

/// Opens the window and the screen in it. `asked` is the size it would like, in the host's logical
/// pixels, and its scale. A tiling host ignores the size.
pub fn start(q: &mut Minato, asked: (Option<Size<i32, Physical>>, f64), own_scale: bool) -> Result<(), Fails> {
    let conn = Connection::connect_to_env()
        .map_err(|e| format!("cannot reach a Wayland desktop to open the window on: {e}"))?;
    let (globals, mut queue) = registry_queue_init::<Ear>(&conn)?;
    let qh = queue.handle();
    let mut ear = Ear::default();
    globals.contents().with_list(|all| {
        all.iter()
            .filter(|g| g.interface == WlOutput::interface().name)
            .for_each(|g| ear.add_screen(globals.registry(), &qh, g.name, g.version));
    });
    let compositor: WlCompositor = globals.bind(&qh, 4..=6, ()).map_err(|e| format!("wl_compositor: {e}"))?;
    let shm: WlShm = globals.bind(&qh, 1..=1, ()).map_err(|e| format!("wl_shm: {e}"))?;
    let base: XdgWmBase = globals.bind(&qh, 1..=6, ()).map_err(|e| format!("xdg_wm_base: {e}"))?;
    // From version 10 on the host may repeat keys itself, but Minato does that for its programs.
    let _seat: Option<WlSeat> = globals.bind(&qh, 1..=9, ()).ok();
    let porter: Option<WpViewporter> = globals.bind(&qh, 1..=1, ()).ok();
    let finer: Option<WpFractionalScaleManagerV1> = globals.bind(&qh, 1..=1, ()).ok();
    let frames: Option<ZxdgDecorationManagerV1> = globals.bind(&qh, 1..=1, ()).ok();

    let surface = compositor.create_surface(&qh, ());
    let viewport = porter.map(|p| p.get_viewport(&surface, &qh, ()));
    // of no use without the viewport
    let fine = finer.filter(|_| viewport.is_some()).map(|f| f.get_fractional_scale(&surface, &qh, ()));
    let xdg = base.get_xdg_surface(&surface, &qh, ());
    let top = xdg.get_toplevel(&qh, ());
    top.set_title("minato".into());
    top.set_app_id("minato".into());
    if let Some(f) = frames {
        f.get_toplevel_decoration(&top, &qh, ()).set_mode(Frame::ServerSide);
    }
    surface.commit();
    queue.roundtrip(&mut ear)?;
    // The host may ask its own window manager before it configures the window.
    while ear.asked.is_none() {
        queue.blocking_dispatch(&mut ear)?;
    }

    let (card, gpu) = match Card::open(&globals, &mut queue, &mut ear) {
        Ok((c, g)) => (Some(c), g),
        // Not an error: a host without a graphics card is normal in the checks. The log says why.
        Err(e) => {
            println!("minato: frames go to the host through shared memory: {e}");
            (None, crate::headless::open()?)
        }
    };
    if let Some(c) = &card {
        let feedback = DmabufFeedbackBuilder::new(c.node.dev_id(), gpu.renderer.dmabuf_formats()).build()?;
        q.dmabuf_global = Some(q.dmabuf.create_global_with_default_feedback::<Minato>(&q.dh, &feedback));
    }
    q.gpu = Some(gpu);

    let size: Size<i32, Logical> = asked.0.map_or((1280, 800), |s| (s.w, s.h)).into();
    let mut w = Window {
        surface,
        xdg,
        _top: top,
        viewport,
        _fine: fine,
        shm,
        card,
        buffers: vec![],
        last: 0,
        size,
        scale: 1.0,
        shown: None,
        unseen: vec![],
        own_scale,
        waits: false,
        behind: false,
        turn: 0,
        down: Down::default(),
        lost: false,
        conn: conn.clone(),
        queue,
        ear,
    };
    w.look();
    let mode = Mode { size: pixels(w.size, w.scale), refresh: w.ear.refresh() };
    let id = q.next_head_id();
    // the name other compositors give such a screen, and that settings use
    let mut h = Head::new(
        id,
        "WL-1",
        ("minato".into(), "a window".into()),
        (0, 0),
        mode,
        if own_scale { asked.1 } else { w.scale },
    );
    h.pace.latch.beat = Beat::Told;
    q.screens = Screens::Window(Box::new(w));
    if !q.fit(&mut h) {
        return Err("could not create the texture to draw into".into());
    }
    q.add_head(h);

    let socket = conn.backend().poll_fd().try_clone_to_owned()?;
    q.handle.insert_source(Generic::new(socket, Interest::READ, Poll::Level), move |_, _, q| {
        // None: events are already queued
        if let Some(Err(e)) = conn.prepare_read().map(|r| r.read())
            && !would_block(&e)
        {
            // the last events may say why
            listen(q);
            lost(q, &e.to_string());
        }
        listen(q);
        Ok(if gone(q) { PostAction::Remove } else { PostAction::Continue })
    })?;
    listen(q);
    Ok(())
}

fn would_block(e: &wayland_client::backend::WaylandError) -> bool {
    matches!(e, wayland_client::backend::WaylandError::Io(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted))
}

fn window(q: &mut Minato) -> Option<&mut Window> {
    if let Screens::Window(w) = &mut q.screens { Some(w) } else { None }
}

fn gone(q: &Minato) -> bool {
    matches!(&q.screens, Screens::Window(w) if w.lost)
}

/// The connection to the host is gone, or the host closed it with an error.
fn lost(q: &mut Minato, why: &str) {
    let Some(w) = window(q).filter(|w| !w.lost) else { return };
    w.lost = true;
    let why = w.conn.protocol_error().map_or(why.into(), |e| e.to_string());
    q.end(&format!("the desktop around it is gone: {why}"));
}

/// Flushes the requests to the host. Called on every turn of the event loop.
pub fn flush(q: &mut Minato) {
    let Some(w) = window(q).filter(|w| !w.lost) else { return };
    if let Err(e) = w.conn.flush().or_else(|e| if would_block(&e) { Ok(()) } else { Err(e) }) {
        lost(q, &e.to_string());
    }
}

/// Handles all events from the host, in order.
fn listen(q: &mut Minato) {
    let Some(w) = window(q).filter(|w| !w.lost) else { return };
    let heard = w.queue.dispatch_pending(&mut w.ear);
    let all = std::mem::take(&mut w.ear.said);
    if let Err(e) = heard {
        return lost(q, &e.to_string());
    }
    // the size goes first: pointer positions refer to the new one
    settle(q);
    all.into_iter().for_each(|s| hear(q, s));
}

fn hear(q: &mut Minato, said: Said) {
    let Some(w) = window(q) else { return };
    match said {
        Said::Close => q.end("its window was closed"),
        Said::Beat => {
            w.waits = false;
            seen(q);
        }
        Said::Free(id) => {
            w.buffers.iter_mut().filter(|b| b.id == id).for_each(|b| b.free = true);
            if w.behind {
                hand_over(q, vec![]);
                // so that whoever waits for this frame to be shown hears of it
                q.redraw();
            }
        }
        Said::Keys(keys) => {
            let held = w.down.came(&keys);
            held.into_iter().for_each(|k| q.input(In::Key(k, true)));
        }
        Said::KeysAway => {
            // Their releases will not arrive here.
            let keys = std::mem::take(&mut w.down.keys);
            keys.into_iter().rev().for_each(|k| q.input(In::Key(k, false)));
        }
        Said::Key(code, down) => {
            if Down::news(&mut w.down.keys, code, down) {
                q.input(In::Key(code, down));
            }
        }
        Said::Locks(caps, num) => q.locks_are(caps, num),
        Said::At(x, y) => {
            if let Some(at) = place(q, x, y) {
                q.input(In::MoveTo(at.x, at.y));
            }
        }
        Said::PointerAway => {
            let buttons = std::mem::take(&mut w.down.buttons);
            buttons.into_iter().for_each(|b| q.input(In::Button(b, false)));
            q.pointer_shown = false;
            q.redraw();
        }
        Said::Button(code, down) => {
            if Down::news(&mut w.down.buttons, code, down) {
                q.input(In::Button(code, down));
            }
        }
        Said::Wheel(w) => q.input(In::Scroll {
            x: w.by[0],
            y: w.by[1],
            steps: w.steps.map(|s| (s[0], s[1])),
            from: w.source(),
            turned: w.turned,
        }),
        Said::Glass(true) => q.add_device(Kind::Touch, GLASS.into(), None),
        Said::Glass(false) => q.device_went(|name, _| name == GLASS),
        Said::Finger(n, x, y, first) => {
            if let Some(at) = place(q, x, y) {
                q.input(In::Touch(n, if first { Touch::Down(at) } else { Touch::By(at) }));
            }
        }
        Said::FingerUp(n) => q.input(In::Touch(n, Touch::Up)),
        Said::Fingers => q.input(In::Touch(0, Touch::Frame)),
        Said::FingersLost => q.input(In::TouchLost),
    }
}

/// What the host's touch screen is called in here.
const GLASS: &str = "touch screen";

/// The point on our screen under a point in the window.
fn place(q: &Minato, x: f64, y: f64) -> Option<Point<f64, Logical>> {
    let Screens::Window(w) = &q.screens else { return None };
    let h = q.heads.first()?;
    // the texture is rotated with the output
    let (turn, area) = (h.output.current_transform(), h.area().to_f64());
    let sent = turn.invert().transform_size(area.size);
    let part = |v: f64, of: i32| (v / of.max(1) as f64).clamp(0.0, 1.0);
    let on: Point<f64, Logical> = (part(x, w.size.w) * sent.w, part(y, w.size.h) * sent.h).into();
    Some(area.loc + turn.transform_point_in(on, &sent))
}

/// Gives our screen the size, scale and refresh rate of the window.
fn settle(q: &mut Minato) {
    let Some(w) = window(q) else { return };
    w.look();
    let (px, refresh, own, scale) = (pixels(w.size, w.scale), w.ear.refresh(), w.own_scale, w.scale);
    let answer = w.ear.asked.is_some() && w.shown == Some((w.size, px));
    if answer {
        // Nothing to redraw, so no frame would carry the ack.
        w.answer();
        w.surface.commit();
    }
    let Some(h) = q.heads.first() else { return };
    let mode = Mode { size: px, refresh };
    let old = h.output.current_mode();
    if old == Some(mode) && (own || h.scale() == scale) {
        return;
    }
    let mut h = q.heads.remove(0);
    h.output.change_current_state(Some(mode), None, (!own).then_some(Scale::Fractional(scale)), None);
    h.output.set_preferred(mode);
    old.filter(|o| *o != mode).into_iter().for_each(|o| h.output.delete_mode(o));
    q.fit(&mut h);
    q.heads.insert(0, h);
    q.heads_changed();
}

/// A frame was drawn. It goes to the window, and counts as shown at the host's next frame
/// callback, or after `AWAY` without one.
pub fn drawn(q: &mut Minato, n: usize, changed: Vec<Area>) {
    hand_over(q, changed);
    let when = q.now() + AWAY;
    let id = q.heads[n].id;
    let Some(w) = window(q) else { return };
    w.turn += 1;
    let turn = w.turn;
    q.at(id, when, move |q, _| {
        if window(q).is_some_and(|w| w.turn == turn) {
            seen(q);
        }
    });
}

/// Nothing changed, but a configure may still need its ack.
pub fn drawn_the_same(q: &mut Minato) {
    if window(q).is_some_and(|w| w.ear.asked.is_some() || w.behind) {
        hand_over(q, vec![]);
    }
}

/// Whether the host still lacks the last frame that was drawn.
pub fn is_behind(q: &Minato) -> bool {
    matches!(&q.screens, Screens::Window(w) if w.behind)
}

fn seen(q: &mut Minato) {
    let (now, behind) = (q.now(), is_behind(q));
    let Some(h) = q.heads.first_mut() else { return };
    let refresh = h.refresh();
    let Some(s) = h.pace.on_way.pop_front() else { return };
    h.pace.arrived(&s, now, now, refresh);
    // the lock is not confirmed before the host has the frame that covers everything
    q.frame_over(0, s.veiled && !behind, s.told, None);
}

fn hand_over(q: &mut Minato, changed: Vec<Area>) {
    let Screens::Window(w) = &mut q.screens else { return };
    let Some(Head { back: Back::Headless(p), .. }) = q.heads.first_mut() else { return };
    let Some(gpu) = q.gpu.as_mut() else { return };
    if let Err(e) = w.show(&mut gpu.renderer, &mut p.texture, p.size, changed) {
        eprintln!("minato: could not show a frame in the window: {e}");
        // Try again with the next frame, or a little later if there is none.
        w.behind = true;
        let (id, when) = (q.heads[0].id, q.now() + AWAY);
        q.at(id, when, |q, _| q.redraw());
    }
}

impl Window {
    /// Takes over the size and scale the host wants.
    fn look(&mut self) {
        let (w, h) = self.ear.size;
        self.size = (if w > 0 { w } else { self.size.w }, if h > 0 { h } else { self.size.h }).into();
        let whole = self.ear.host_scale() as f64;
        self.scale = self.ear.fine_scale.filter(|_| self.viewport.is_some()).map_or(whole, |f| f as f64 / 120.0);
    }

    fn answer(&mut self) {
        if let Some(serial) = self.ear.asked.take() {
            self.xdg.ack_configure(serial);
        }
    }

    pub fn open_gpu(&self) -> Result<Gpu, Fails> {
        match &self.card {
            Some(c) => crate::gpu::open(c.gbm.clone()),
            None => crate::headless::open(),
        }
    }

    pub fn has_own_scale(&mut self) {
        self.own_scale = true;
    }

    fn make(&mut self, size: Size<i32, Physical>) -> Result<Held, Fails> {
        let qh = self.queue.handle();
        self.last += 1;
        let id = self.last;
        let (wl, place) = match &self.card {
            Some(c) => {
                let (b, params, form) = c.buffer(size, &qh)?;
                let wl = params.create_immed(size.w, size.h, form as u32, Flags::empty(), &qh, id);
                params.destroy();
                (wl, Place::Card(b))
            }
            None => {
                let len = size.w as usize * size.h as usize * 4;
                let (fd, map) = Mapped::new(len)?;
                let pool = self.shm.create_pool(fd.as_fd(), i32::try_from(len)?, &qh, ());
                let wl = pool.create_buffer(0, size.w, size.h, size.w * 4, wl_shm::Format::Xrgb8888, &qh, id);
                pool.destroy();
                (wl, Place::Memory(map))
            }
        };
        Ok(Held { id, wl, size, place, free: true, stale: vec![Rectangle::from_size(size)] })
    }

    /// Copies the texture into a free buffer and commits it. `changed` is the frame's damage.
    fn show(
        &mut self,
        r: &mut GlesRenderer,
        texture: &mut GlesTexture,
        px: Size<i32, Physical>,
        changed: Vec<Area>,
    ) -> Result<(), Fails> {
        let all = Rectangle::from_size(px);
        let changed: Vec<Area> = changed.into_iter().filter_map(|a| a.intersection(all)).collect();
        self.unseen.extend(&changed);
        self.buffers.retain(|b| b.size == px || !b.free);
        for b in self.buffers.iter_mut().filter(|b| b.size == px) {
            b.stale.extend(&changed);
            b.stale = tidy(std::mem::take(&mut b.stale));
        }
        let n = match self.buffers.iter().position(|b| b.free) {
            Some(n) => n,
            None if self.buffers.iter().filter(|b| b.size == px).count() < BUFFERS => {
                let new = self.make(px)?;
                self.buffers.push(new);
                self.buffers.len() - 1
            }
            None => {
                self.behind = true;
                return Ok(());
            }
        };
        self.buffers[n].fill(r, texture)?;
        self.answer();
        let now = Some((self.size, px));
        if self.shown != now {
            match &self.viewport {
                Some(v) => v.set_destination(self.size.w, self.size.h),
                None => self.surface.set_buffer_scale(self.scale as i32),
            }
            self.unseen = vec![all];
        }
        self.shown = now;
        self.surface.attach(Some(&self.buffers[n].wl), 0, 0);
        for a in tidy(std::mem::take(&mut self.unseen)) {
            self.surface.damage_buffer(a.loc.x, a.loc.y, a.size.w, a.size.h);
        }
        if !self.waits {
            self.surface.frame(&self.queue.handle(), ());
            self.waits = true;
        }
        self.surface.commit();
        self.buffers[n].free = false;
        self.behind = false;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_has_whole_pixels_and_never_none() {
        assert_eq!(pixels((1280, 801).into(), 1.25), (1600, 1001).into());
        assert_eq!(pixels((0, 7).into(), 1.0), (1, 7).into());
    }

    #[test]
    fn only_what_went_down_here_comes_up_here() {
        let mut d = Down::default();
        // Super+l moved the focus here: Super is still held, l was for the host
        assert_eq!(d.came(&[125, 38]), [125]);
        assert!(!Down::news(&mut d.keys, 38, false));
        assert!(Down::news(&mut d.keys, 36, true));
        assert!(!Down::news(&mut d.keys, 36, true), "a repeated one is no news");
        assert_eq!(d.keys, BTreeSet::from([36, 125]));
        assert!(Down::news(&mut d.keys, 36, false) && Down::news(&mut d.keys, 125, false) && d.keys.is_empty());
    }

    #[test]
    fn a_table_of_formats_is_read_where_it_is_meant() {
        use std::io::Write;
        let (fd, _map) = Mapped::new(48).unwrap();
        let mut f = std::fs::File::from(fd);
        for (code, form) in [(Fourcc::Xrgb8888, 7u64), (Fourcc::Argb8888, 8), (Fourcc::Xrgb8888, 9)] {
            f.write_all(&(code as u32).to_ne_bytes()).unwrap();
            f.write_all(&[0; 4]).unwrap();
            f.write_all(&form.to_ne_bytes()).unwrap();
        }
        assert_eq!(forms(&f, 48, &[0, 1]).unwrap(), BTreeSet::from([7]));
        assert_eq!(forms(&f, 48, &[2, 400]).unwrap(), BTreeSet::from([9]));
    }
}
