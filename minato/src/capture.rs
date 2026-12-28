//! Capture sessions for screens, single windows and the pointer (ext-image-copy-capture). A
//! window is captured by itself, wherever it is and whatever covers it: at its own size, with
//! its popups, without its shadow, its neighbours or what shows through it. shots.rs draws and
//! delivers the frames.

pub use self::{
    manager::ExtImageCopyCaptureManagerV1, of_screens::ExtOutputImageCaptureSourceManagerV1,
    of_windows::ExtForeignToplevelImageCaptureSourceManagerV1,
};
use crate::{
    Minato, Screens,
    paint::Item,
    shots::{Area, Form, Of, Shot, To, Who, fits},
};
use calloop::timer::{TimeoutAction, Timer};
use smithay::backend::{
    allocator::Fourcc,
    egl::EGLDevice,
    renderer::{gles::GlesRenderer, utils::RendererSurfaceStateUserData},
};
use smithay::desktop::PopupManager;
use smithay::output::Output;
use smithay::utils::{Physical, Rectangle, Size};
use smithay::wayland::compositor::{SurfaceAttributes, TraversalAction, with_surface_tree_downward};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use wayland_protocols::ext::{
    image_capture_source::v1::server::{
        ext_foreign_toplevel_image_capture_source_manager_v1 as of_windows,
        ext_image_capture_source_v1::{self as source, ExtImageCaptureSourceV1},
        ext_output_image_capture_source_manager_v1 as of_screens,
    },
    image_copy_capture::v1::server::{
        ext_image_copy_capture_cursor_session_v1::{self as cursor, ExtImageCopyCaptureCursorSessionV1},
        ext_image_copy_capture_frame_v1::{self as frame, ExtImageCopyCaptureFrameV1, FailureReason},
        ext_image_copy_capture_manager_v1 as manager,
        ext_image_copy_capture_session_v1::{self as session, ExtImageCopyCaptureSessionV1},
    },
};
use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
    backend::{ClientId, ObjectId},
    protocol::{wl_buffer::WlBuffer, wl_shm, wl_surface::WlSurface},
};

/// How long a hidden window may take to answer a frame callback before its first picture is taken as it is.
const ANSWERS: Duration = Duration::from_millis(500);

/// A hidden window that got its frame callbacks because hidden windows are being captured.
struct Woken {
    /// A hash of its state at that time.
    mark: u64,
    since: Duration,
    /// Its picture waits until then.
    until: Duration,
    /// It has drawn, and was called once more.
    twice: bool,
}

#[derive(Default)]
pub struct Capture {
    sessions: Vec<Session>,
    pointers: Vec<PointerSession>,
    was_locked: bool,
    tidied: Option<Instant>,
    /// A timer is set for the next frame of a window.
    armed: bool,
    woken: HashMap<u64, Woken>,
    /// The device id and the formats and modifiers it can render to. The outer `None` means it was
    /// not asked yet, the inner one that dmabufs are not possible.
    card: Option<Option<(Vec<u8>, Vec<(u32, Vec<u8>)>)>>,
}

struct Session {
    obj: ExtImageCopyCaptureSessionV1,
    of: Of,
    pointer: bool,
    told: Size<i32, Physical>,
    frame: Option<ExtImageCopyCaptureFrameV1>,
    /// It has had a frame. While the session is locked it waits; without a frame it is refused.
    film: bool,
    over: bool,
    /// A hash of the window's state at its last frame, and the earliest time for the next.
    mark: u64,
    next: Duration,
}

struct PointerSession {
    obj: ExtImageCopyCaptureCursorSessionV1,
    over: Of,
    /// `get_capture_session` was called, which a client may do once.
    has_session: bool,
    inside: bool,
    at: Option<(i32, i32)>,
    tip: Option<(i32, i32)>,
}

/// What the client has requested for one frame so far.
#[derive(Default)]
struct Asked {
    buffer: Option<WlBuffer>,
    lacks: Vec<Area>,
    sent: bool,
}
pub struct FrameOf {
    session: ObjectId,
    asked: Mutex<Asked>,
}

pub fn session_of(f: &ExtImageCopyCaptureFrameV1) -> Option<ObjectId> {
    f.data::<FrameOf>().map(|d| d.session.clone())
}

/// The window's surface and those of its popups. Subsurfaces hang below each.
fn all_surfaces(s: &WlSurface) -> Vec<WlSurface> {
    std::iter::once(s.clone()).chain(PopupManager::popups_for_surface(s).map(|(p, _)| p.wl_surface().clone())).collect()
}

/// The same with every subsurface.
pub fn whole_tree(top: &WlSurface) -> Vec<WlSurface> {
    let mut all = vec![];
    for s in all_surfaces(top) {
        with_surface_tree_downward(
            &s,
            (),
            |_, _, _| TraversalAction::DoChildren(()),
            |s, _, _| all.push(s.clone()),
            |_, _, _| true,
        );
    }
    all
}

/// Hashes every commit in the window's surface trees into `h`. Returns whether a frame callback is pending.
fn state_of(top: &WlSurface, h: &mut impl Hasher) -> bool {
    let mut waits = false;
    for s in all_surfaces(top) {
        with_surface_tree_downward(
            &s,
            (),
            |_, _, _| TraversalAction::DoChildren(()),
            |s, st, _| {
                s.id().hash(h);
                if let Some(d) = st.data_map.get::<RendererSurfaceStateUserData>() {
                    let d = d.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                    format!("{:?} {:?}", d.current_commit(), d.view()).hash(h);
                }
                waits |= !st.cached_state.get::<SurfaceAttributes>().current().frame_callbacks.is_empty();
            },
            |_, _, _| true,
        );
        let g = smithay::desktop::utils::bbox_from_surface_tree(&s, (0, 0));
        (g.loc.x, g.loc.y, g.size.w, g.size.h).hash(h);
    }
    waits
}

// A client chooses its own window and cursor sizes, so a capture may take 256 MiB at most.
// Screens are not checked: their sizes come from the backend.
fn fits_picture(size: Size<i32, Physical>) -> bool {
    (1..=16384).contains(&size.w) && (1..=16384).contains(&size.h) && i64::from(size.w) * i64::from(size.h) <= 1 << 26
}

fn cursor_area(parts: impl IntoIterator<Item = Area>) -> Option<Area> {
    let mut all: Option<Area> = None;
    for part in parts {
        if !fits_picture(part.size) || part.loc.x.unsigned_abs() > 1 << 20 || part.loc.y.unsigned_abs() > 1 << 20 {
            return None;
        }
        all = Some(all.map_or(part, |a| a.merge(part)));
    }
    all.filter(|a| fits_picture(a.size))
}

impl Minato {
    fn scale_of(&self, of: Of) -> f64 {
        match of {
            Of::Head(id) => self.heads.iter().chain(&self.spare).find(|h| h.id == id).map_or(1.0, |h| h.scale()),
            // A held window may have its new size but not its new place, and would seem to be on another screen.
            Of::Win(id) => self
                .river
                .win(id)
                .and_then(|w| {
                    if w.held { Some(w.last_scale) } else { Some(self.heads.get(self.head_of(w.goal()))?.scale()) }
                })
                .unwrap_or(1.0),
            Of::Pointer(bits) => f64::from_bits(bits),
        }
    }

    /// The size of its capture buffer, or `None` if it is gone for good.
    fn size_of(&self, of: Of) -> Option<Size<i32, Physical>> {
        match of {
            Of::Head(id) => self
                .heads
                .iter()
                .chain(&self.spare)
                .find(|h| h.id == id)
                .filter(|h| h.there)
                .and_then(|h| Some(h.output.current_mode()?.size)),
            Of::Win(id) => {
                let w = self.river.win(id).filter(|w| w.mapped)?;
                let size = crate::river::window_geometry(w.top.wl_surface())
                    .size
                    .to_f64()
                    .to_physical(self.scale_of(of))
                    .to_i32_round::<i32>();
                Some((size.w.max(1), size.h.max(1)).into()).filter(|s| fits_picture(*s))
            }
            // known only once the pointer is drawn
            Of::Pointer(_) => None,
        }
    }

    /// Whether the shot belongs to a session that has had a frame.
    pub fn is_film(&self, shot: &Shot) -> bool {
        let To::Ext(f, ..) = &shot.to else { return false };
        let of = session_of(f);
        self.capture.sessions.iter().any(|s| Some(s.obj.id()) == of && s.film)
    }

    /// Marks the shot's session as one that has had a frame.
    pub fn captured(&mut self, shot: &Shot) {
        let To::Ext(f, ..) = &shot.to else { return };
        let of = session_of(f);
        self.capture.sessions.iter_mut().filter(|s| Some(s.obj.id()) == of).for_each(|s| s.film = true);
    }

    /// A capture was dropped before delivery: every window counts as changed.
    pub fn look_again(&mut self) {
        self.capture.sessions.iter_mut().for_each(|s| s.mark = 0);
    }

    /// Once per turn of the event loop: tells clients that capture or list windows what changed,
    /// and captures windows, which do not follow any screen's frames.
    pub fn serve_sharing(&mut self) {
        let locked = self.lock.is_some();
        if locked != std::mem::replace(&mut self.capture.was_locked, locked) {
            self.forget_pictures();
        }
        self.tell_lists();
        if self.capture.tidied.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
            self.capture.tidied = Some(Instant::now());
            self.tidy_shots();
        }
        if self.capture.sessions.is_empty() && self.capture.pointers.is_empty() {
            return;
        }
        let Some(mut gpu) = self.gpu.take() else { return };
        self.serve_pointers(&mut gpu.renderer, &gpu.shaders);
        self.serve_sessions(&mut gpu.renderer, &gpu.shaders, locked);
        self.gpu = Some(gpu);
    }

    fn serve_sessions(&mut self, r: &mut GlesRenderer, shaders: &std::rc::Rc<crate::paint::Shaders>, locked: bool) {
        let now: Duration = self.clock.now().into();
        let mut wake: Option<Duration> = None;
        self.follow_woken(now);
        for n in 0..self.capture.sessions.len() {
            let s = &self.capture.sessions[n];
            if s.over {
                continue;
            }
            let (of, pointer, id, told) = (s.of, s.pointer, s.obj.id(), s.told);
            let waiting = self
                .shots
                .waiting
                .iter()
                .any(|s| matches!(&s.to, To::Ext(f, ..) if session_of(f).as_ref() == Some(&id)));
            let mut items: Option<Vec<Item>> = None;
            let size = match of {
                Of::Pointer(bits) => {
                    if !waiting && told.w > 1 {
                        continue;
                    }
                    let (list, size, _) = self.pointer_picture(f64::from_bits(bits), r, shaders);
                    items = Some(list);
                    // a hidden pointer keeps its last size
                    Some(if size.is_empty() { told } else { size })
                }
                _ => self.size_of(of),
            };
            let Some(size) = size else {
                self.stop(n);
                continue;
            };
            if size != self.capture.sessions[n].told {
                self.tell_session(n, size);
            }
            if !waiting || matches!(of, Of::Head(_)) {
                continue;
            }
            if locked {
                // A running session goes on after unlocking; the first frame of a new one is refused.
                if !self.capture.sessions[n].film {
                    self.refuse(&id, FailureReason::Unknown);
                }
                continue;
            }
            let form = Form::upright(size);
            if let Some(items) = items {
                if !items.is_empty() {
                    self.take_picture((of, pointer), r, &items, form, false, 0);
                }
                continue;
            }
            let Of::Win(win) = of else { continue };
            let Some(w) = self.river.win(win) else { continue };
            let (top, home, seen) = (w.top.wl_surface().clone(), self.head_of(w.goal()), w.visible());
            // A window that no screen shows gets its frame callbacks only from here.
            let alone = !seen || !self.heads[home].lit();
            if alone && !self.capture.sessions[n].film {
                if !self.capture.woken.contains_key(&win) {
                    self.wake_hidden(now);
                }
                if let Some(until) = self.capture.woken.get(&win).map(|w| w.until).filter(|t| now < *t) {
                    wake = Some(wake.map_or(until, |w| w.min(until)));
                    continue;
                }
            }
            let mut h = std::hash::DefaultHasher::new();
            let waits = state_of(&top, &mut h);
            let tip = if pointer { self.pointer_on(win) } else { None };
            tip.map(|t| (t.0.to_bits(), t.1.to_bits(), format!("{:?}", self.cursor))).hash(&mut h);
            (size.w, size.h).hash(&mut h);
            let mark = h.finish().max(1);
            let new = mark != self.capture.sessions[n].mark;
            if !new && !(alone && waits) {
                continue;
            }
            let next = self.capture.sessions[n].next;
            if now < next {
                wake = Some(wake.map_or(next, |w| w.min(next)));
                continue;
            }
            let beat = self.heads[home].refresh();
            self.capture.sessions[n].next = now + beat.mul_f64(0.75);
            if new {
                self.capture.sessions[n].mark = mark;
                let scale = self.scale_of(of);
                let items = self.compose_window(win, scale, tip, r, shaders);
                self.take_picture((of, pointer), r, &items, form, false, 0);
            }
            if alone {
                self.call(&top, home);
            }
        }
        if let Some(at) = wake.filter(|_| !self.capture.armed) {
            self.capture.armed = true;
            // The timer only wakes the event loop, which calls serve_sharing again.
            let _ = self.handle.insert_source(Timer::from_duration(at.saturating_sub(now)), |_, _, q: &mut Minato| {
                q.capture.armed = false;
                TimeoutAction::Drop
            });
        }
    }

    /// A hidden window may still show what is long out of date, such as the colours of the theme before:
    /// it has the new ones to draw, but waits for a frame callback. All of them get theirs with the first
    /// that is captured, because the others usually follow, and would otherwise be waited for one by one.
    fn wake_hidden(&mut self, now: Duration) {
        for w in &self.river.wins {
            let (top, home) = (w.top.wl_surface(), self.head_of(w.goal()));
            if !self.is_unseen(w) || self.capture.woken.contains_key(&w.id) {
                continue;
            }
            let mut h = std::hash::DefaultHasher::new();
            // After a change of theme it may have its callback already, and be drawing.
            if state_of(top, &mut h) || self.hidden_draw_until.is_some() {
                self.call(top, home);
                let woken = Woken { mark: h.finish(), since: now, until: now + ANSWERS, twice: false };
                self.capture.woken.insert(w.id, woken);
            }
        }
    }

    /// Looks whether they have drawn. The first frame may have been ready before the change, held back only
    /// by the callback, so each is called a second time, and has twice as long as it took for the first.
    fn follow_woken(&mut self, now: Duration) {
        let mut all = std::mem::take(&mut self.capture.woken);
        all.retain(|id, k| {
            let Some(w) = self.river.win(*id) else { return false };
            let (top, home) = (w.top.wl_surface(), self.head_of(w.goal()));
            let mut h = std::hash::DefaultHasher::new();
            let waits = state_of(top, &mut h);
            let mark = h.finish();
            if mark != k.mark && now < k.until {
                let again = waits && !k.twice;
                let took = now.saturating_sub(k.since).max(self.heads[home].refresh());
                if again {
                    self.call(top, home);
                }
                *k = Woken {
                    mark,
                    since: now,
                    until: if again { now + (took * 2).min(ANSWERS) } else { now },
                    twice: true,
                };
            }
            now < k.since + Duration::from_secs(1)
        });
        self.capture.woken = all;
    }

    /// The pointer image, its size and its hotspot.
    fn pointer_picture(
        &mut self,
        scale: f64,
        r: &mut GlesRenderer,
        shaders: &std::rc::Rc<crate::paint::Shaders>,
    ) -> (Vec<Item>, Size<i32, Physical>, (i32, i32)) {
        let mut items = self.compose_pointer((0.0, 0.0), scale, r, shaders);
        let Some(all) = cursor_area(items.iter().map(|i| i.rect)) else { return Default::default() };
        for i in &mut items {
            i.rect.loc -= all.loc;
            if let Some(c) = &mut i.cut {
                c.to.loc -= all.loc.to_f64();
            }
        }
        (items, all.size, (-all.loc.x, -all.loc.y))
    }

    /// Where the pointer is within a window, in logical units, if it is over it.
    fn pointer_on(&self, id: u64) -> Option<(f64, f64)> {
        let w =
            self.river.win(id).filter(|_| self.pointer_shown && self.lock.is_none() && self.river.over == Some(id))?;
        let at = self.pointer.current_location();
        Some((at.x - w.motion.x.at, at.y - w.motion.y.at))
    }

    /// Sends enter, leave, position and hotspot to cursor sessions.
    fn serve_pointers(&mut self, r: &mut GlesRenderer, shaders: &std::rc::Rc<crate::paint::Shaders>) {
        for n in 0..self.capture.pointers.len() {
            let over = self.capture.pointers[n].over;
            let scale = self.scale_of(over);
            let spot = match over {
                Of::Head(id) => self.head(id).filter(|h| h.lit() && self.pointer_shown).map(|h| {
                    let (at, corner) = (self.pointer.current_location(), h.output.current_location());
                    ((at.x - corner.x as f64), (at.y - corner.y as f64))
                }),
                Of::Win(id) => self.pointer_on(id),
                Of::Pointer(_) => None,
            }
            .map(|(x, y)| ((x * scale).round() as i32, (y * scale).round() as i32));
            let room = match over {
                Of::Head(id) => self.head(id).map(|h| h.pixels()),
                _ => self.size_of(over),
            };
            let (_, size, tip) = self.pointer_picture(scale, r, shaders);
            let spot = spot.filter(|(x, y)| {
                let left = x.saturating_sub(tip.0);
                let top = y.saturating_sub(tip.1);
                if left.checked_add(size.w).is_none() || top.checked_add(size.h).is_none() {
                    return false;
                }
                let shown: Area = Rectangle::new((left, top).into(), size);
                !size.is_empty() && room.is_some_and(|r| shown.overlaps(Rectangle::from_size(r)))
            });
            let p = &mut self.capture.pointers[n];
            let Some(at) = spot else {
                if std::mem::take(&mut p.inside) {
                    p.obj.leave();
                    (p.at, p.tip) = (None, None);
                }
                continue;
            };
            if !std::mem::replace(&mut p.inside, true) {
                p.obj.enter();
            }
            if p.at.replace(at) != Some(at) {
                p.obj.position(at.0, at.1);
            }
            if p.tip.replace(tip) != Some(tip) {
                p.obj.hotspot(tip.0, tip.1);
            }
        }
    }

    /// Fails the frames that a session waits for.
    fn refuse(&mut self, session: &ObjectId, why: FailureReason) {
        self.shots.waiting.retain(|s| {
            let ours = matches!(&s.to, To::Ext(f, ..) if session_of(f).as_ref() == Some(session));
            if ours {
                s.fail(why);
            }
            !ours
        });
    }

    /// Ends session `n`: what it captured is gone.
    fn stop(&mut self, n: usize) {
        let s = &mut self.capture.sessions[n];
        s.over = true;
        s.obj.stopped();
        let id = s.obj.id();
        self.refuse(&id, FailureReason::Stopped);
        self.forget_who(|w| *w == Who::Session(id.clone()));
    }

    /// Sends the buffer constraints: size, formats and modifiers.
    fn tell_session(&mut self, n: usize, size: Size<i32, Physical>) {
        let s = &mut self.capture.sessions[n];
        s.told = size;
        s.obj.buffer_size(size.w as u32, size.h as u32);
        // Windows and pointers can be translucent, so a format with alpha comes first.
        let formats = if matches!(s.of, Of::Head(_)) {
            [wl_shm::Format::Xrgb8888, wl_shm::Format::Argb8888]
        } else {
            [wl_shm::Format::Argb8888, wl_shm::Format::Xrgb8888]
        };
        formats.into_iter().for_each(|f| s.obj.shm_format(f));
        if let Some(Some((device, layouts))) = &self.capture.card {
            s.obj.dmabuf_device(device.clone());
            for (format, modifiers) in layouts {
                s.obj.dmabuf_format(*format, modifiers.clone());
            }
        }
        s.obj.done();
    }

    /// Asks the graphics card once which dmabufs it can render to.
    fn ask_card(&mut self) {
        if self.capture.card.is_some() {
            return;
        }
        let Some(gpu) = &self.gpu else { return };
        let egl = gpu.renderer.egl_context();
        let node =
            EGLDevice::device_for_display(egl.display()).ok().and_then(|d| d.try_get_render_node().ok().flatten());
        let node = node.filter(|_| matches!(self.screens, Screens::Drm(_)));
        self.capture.card = Some(node.map(|node| {
            let list = [Fourcc::Xrgb8888, Fourcc::Argb8888].map(|code| {
                let all = egl.dmabuf_render_formats().iter().filter(|f| f.code == code);
                (code as u32, all.flat_map(|f| u64::from(f.modifier).to_ne_bytes()).collect::<Vec<u8>>())
            });
            (node.dev_id().to_ne_bytes().to_vec(), list.into_iter().filter(|(_, m)| !m.is_empty()).collect())
        }));
    }

    fn new_session(&mut self, obj: ExtImageCopyCaptureSessionV1, of: Option<Of>, pointer: bool) {
        self.ask_card();
        let first = match of {
            Some(Of::Pointer(_)) => Some((1, 1).into()),
            Some(of) => self.size_of(of),
            None => None,
        };
        self.capture.sessions.push(Session {
            obj,
            of: of.unwrap_or(Of::Win(0)),
            pointer,
            told: (0, 0).into(),
            frame: None,
            film: false,
            over: false,
            mark: 0,
            next: Duration::ZERO,
        });
        let n = self.capture.sessions.len() - 1;
        match (of, first) {
            // The next serve_sharing draws the pointer and sends its size.
            (Some(Of::Pointer(_)), _) => {}
            (_, Some(size)) => self.tell_session(n, size),
            _ => self.stop(n),
        }
    }

    /// Queues the capture of a session's frame.
    fn ask_session(&mut self, f: &ExtImageCopyCaptureFrameV1, about: &FrameOf) {
        let (buffer, lacks) = {
            let mut a = about.asked.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            a.sent = true;
            (a.buffer.clone().unwrap(), std::mem::take(&mut a.lacks))
        };
        let Some(s) = self.capture.sessions.iter_mut().find(|s| s.obj.id() == about.session).filter(|s| !s.over) else {
            return f.failed(FailureReason::Stopped);
        };
        let size = s.told;
        if !fits(&buffer, size) {
            return f.failed(FailureReason::BufferConstraints);
        }
        let shot =
            Shot { view: (s.of, s.pointer), part: Rectangle::from_size(size), to: To::Ext(f.clone(), buffer, lacks) };
        match s.of {
            Of::Head(id) => self.ask(shot, id),
            _ => self.shots.waiting.push(shot),
        }
    }
}

// ---- the protocol objects

macro_rules! global {
    ($($t:ty),*) => {$(
        impl GlobalDispatch<$t, ()> for Minato {
            fn bind(_: &mut Self, _: &DisplayHandle, _: &Client, new: New<$t>, _: &(), init: &mut DataInit<'_, Self>) {
                init.init(new, ());
            }
            crate::not_for_the_boxed!(());
        }
    )*};
}
global!(
    ExtImageCopyCaptureManagerV1,
    ExtOutputImageCaptureSourceManagerV1,
    ExtForeignToplevelImageCaptureSourceManagerV1
);

/// `None` for a source that is gone already: its session is stopped at once.
impl Dispatch<ExtImageCaptureSourceV1, Option<Of>> for Minato {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &ExtImageCaptureSourceV1,
        _: source::Request,
        _: &Option<Of>,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
    }
}
impl Dispatch<ExtOutputImageCaptureSourceManagerV1, ()> for Minato {
    fn request(
        q: &mut Self,
        _: &Client,
        _: &ExtOutputImageCaptureSourceManagerV1,
        req: of_screens::Request,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        if let of_screens::Request::CreateSource { source, output } = req {
            let head = Output::from_resource(&output)
                .and_then(|o| q.heads.iter().chain(&q.spare).find(|h| h.output == o))
                .map(|h| Of::Head(h.id));
            init.init(source, head);
        }
    }
}
impl Dispatch<ExtForeignToplevelImageCaptureSourceManagerV1, ()> for Minato {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &ExtForeignToplevelImageCaptureSourceManagerV1,
        req: of_windows::Request,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        if let of_windows::Request::CreateSource { source, toplevel_handle } = req {
            init.init(source, toplevel_handle.data::<u64>().map(|id| Of::Win(*id)));
        }
    }
}

impl Dispatch<ExtImageCopyCaptureManagerV1, ()> for Minato {
    fn request(
        q: &mut Self,
        _: &Client,
        m: &ExtImageCopyCaptureManagerV1,
        req: manager::Request,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        match req {
            manager::Request::CreateSession { session, source, options } => {
                let new = init.init(session, ());
                let Ok(options) = options.into_result() else {
                    return m.post_error(manager::Error::InvalidOption, "unknown option");
                };
                q.new_session(
                    new,
                    source.data::<Option<Of>>().copied().flatten(),
                    options.contains(manager::Options::PaintCursors),
                );
            }
            manager::Request::CreatePointerCursorSession { session, source, .. } => {
                let obj = init.init(session, ());
                let over = source.data::<Option<Of>>().copied().flatten().unwrap_or(Of::Win(0));
                q.capture.pointers.push(PointerSession {
                    obj,
                    over,
                    has_session: false,
                    inside: false,
                    at: None,
                    tip: None,
                });
            }
            _ => {}
        }
    }
}
impl Dispatch<ExtImageCopyCaptureCursorSessionV1, ()> for Minato {
    fn request(
        q: &mut Self,
        _: &Client,
        obj: &ExtImageCopyCaptureCursorSessionV1,
        req: cursor::Request,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        let cursor::Request::GetCaptureSession { session } = req else { return };
        let new = init.init(session, ());
        let Some(p) = q.capture.pointers.iter_mut().find(|p| p.obj == *obj) else { return };
        if std::mem::replace(&mut p.has_session, true) {
            return obj
                .post_error(cursor::Error::DuplicateSession, "this cursor session has a capture session already");
        }
        let over = p.over;
        let of = q.size_of(over).map(|_| Of::Pointer(q.scale_of(over).to_bits()));
        q.new_session(new, of, true);
    }
    fn destroyed(q: &mut Self, _: ClientId, obj: &ExtImageCopyCaptureCursorSessionV1, _: &()) {
        q.capture.pointers.retain(|p| p.obj != *obj);
    }
}
impl Dispatch<ExtImageCopyCaptureSessionV1, ()> for Minato {
    fn request(
        q: &mut Self,
        _: &Client,
        obj: &ExtImageCopyCaptureSessionV1,
        req: session::Request,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        let session::Request::CreateFrame { frame } = req else { return };
        let new = init.init(frame, FrameOf { session: obj.id(), asked: Default::default() });
        let Some(s) = q.capture.sessions.iter_mut().find(|s| s.obj == *obj) else { return };
        if s.frame.as_ref().is_some_and(|f| f.is_alive()) {
            return obj.post_error(session::Error::DuplicateFrame, "the previous frame was not destroyed");
        }
        s.frame = Some(new);
    }
    fn destroyed(q: &mut Self, _: ClientId, obj: &ExtImageCopyCaptureSessionV1, _: &()) {
        // The client may destroy the session before its frame, which is still answered.
        let last = |s: &Session| s.frame.as_ref().is_some_and(|f| f.is_alive());
        q.capture.sessions.retain(|s| s.obj != *obj || last(s));
        if !q.capture.sessions.iter().any(|s| s.obj == *obj) {
            q.forget_who(|w| *w == Who::Session(obj.id()));
        }
    }
}
impl Dispatch<ExtImageCopyCaptureFrameV1, FrameOf> for Minato {
    fn request(
        q: &mut Self,
        _: &Client,
        f: &ExtImageCopyCaptureFrameV1,
        req: frame::Request,
        about: &FrameOf,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        if let frame::Request::Destroy = req {
            return;
        }
        let mut a = about.asked.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if a.sent {
            return f.post_error(frame::Error::AlreadyCaptured, "this frame was captured already");
        }
        match req {
            frame::Request::AttachBuffer { buffer } => a.buffer = Some(buffer),
            frame::Request::DamageBuffer { x, y, width, height } => {
                if x < 0 || y < 0 || width <= 0 || height <= 0 {
                    return f.post_error(
                        frame::Error::InvalidBufferDamage,
                        "damage with a negative position or without a size",
                    );
                }
                // larger than any buffer, and small enough that sums do not overflow
                let most = 1 << 20;
                let part =
                    Rectangle::new((x.min(most), y.min(most)).into(), (width.min(most), height.min(most)).into());
                match a.lacks.len() {
                    0..=63 => a.lacks.push(part),
                    _ => a.lacks[0] = a.lacks[0].merge(part),
                }
            }
            frame::Request::Capture if a.buffer.is_none() => {
                f.post_error(frame::Error::NoBuffer, "no buffer is attached")
            }
            frame::Request::Capture => {
                drop(a);
                q.ask_session(f, about);
            }
            _ => {}
        }
    }
    fn destroyed(q: &mut Self, _: ClientId, f: &ExtImageCopyCaptureFrameV1, about: &FrameOf) {
        q.shots.waiting.retain(|s| !matches!(&s.to, To::Ext(o, ..) if o == f));
        q.capture.sessions.retain(|s| s.obj.id() != about.session || s.obj.is_alive());
        // the session was destroyed before its last frame, so its damage tracker goes now
        if !q.capture.sessions.iter().any(|s| s.obj.id() == about.session) {
            q.forget_who(|w| matches!(w, Who::Session(s) if *s == about.session));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_bounds_are_checked_before_merging_or_allocating() {
        assert!(fits_picture((7680, 4320).into()));
        assert!(!fits_picture((2_000_000_000, 1).into()));
        assert!(!fits_picture((16384, 16384).into()));
        let rect = |x| Area::new((x, 0).into(), (32, 32).into());
        assert!(cursor_area([rect(i32::MIN)]).is_none());
        assert!(cursor_area([rect(0), rect(i32::MAX)]).is_none());
        assert_eq!(cursor_area([rect(-8), rect(8)]).unwrap().size.w, 48);
    }
}
