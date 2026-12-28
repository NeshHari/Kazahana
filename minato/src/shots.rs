//! Captures of screens and single windows for other programs: grim, screen recorders, and the
//! portal that browsers and OBS share through. This file has wlr-screencopy, and what draws and
//! delivers every capture; capture.rs has the newer protocol, ext-image-copy-capture.
//!
//! Each captured view has one texture, in which only the damage is redrawn. From there it is
//! blitted into a client's dmabuf, or read back and copied into its shm buffer. Minato does not
//! wait for the graphics card: a fence signals when it is done, and only then is the client
//! told. A capture of a locked screen shows the lock, and one that was still unfinished when
//! the screen was locked is taken again.

use crate::{Minato, Screens, paint::Item};
use calloop::{
    Interest, Mode as Poll, PostAction,
    generic::Generic,
    timer::{TimeoutAction, Timer},
};
use smithay::backend::allocator::{Buffer, Fourcc};
use smithay::backend::egl::fence::EGLFence;
use smithay::backend::renderer::{
    Bind, Blit, ExportMem, Frame, Offscreen, Renderer, TextureFilter,
    damage::OutputDamageTracker,
    element::Kind,
    gles::{GlesMapping, GlesRenderer, GlesTexture},
};
use smithay::output::Output;
use smithay::utils::{Physical, Rectangle, Size, Transform};
use smithay::wayland::{
    dmabuf::get_dmabuf,
    shm::{with_buffer_contents, with_buffer_contents_mut},
};
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};
use wayland_protocols::ext::image_copy_capture::v1::server::ext_image_copy_capture_frame_v1::{
    ExtImageCopyCaptureFrameV1, FailureReason,
};
pub use wayland_protocols_wlr::screencopy::v1::server::zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1;
use wayland_protocols_wlr::screencopy::v1::server::{
    zwlr_screencopy_frame_v1::{self, ZwlrScreencopyFrameV1},
    zwlr_screencopy_manager_v1,
};
use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
    backend::{ClientId, ObjectId},
    protocol::{wl_buffer::WlBuffer, wl_shm},
};

type Fails = Box<dyn std::error::Error>;
pub type Area = Rectangle<i32, Physical>;

/// What is captured.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Of {
    Head(u32),
    Win(u64),
    /// The pointer image at a scale, kept as the bits of its f64.
    Pointer(u64),
}

/// What is captured, and whether the pointer is drawn into it.
pub type View = (Of, bool);

/// A client that captures repeatedly and wants the damage since its last frame.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Who {
    /// A capture session.
    Session(ObjectId),
    /// A wlr-screencopy manager, for one part of one screen.
    Manager(ObjectId, View, [i32; 4]),
}

pub struct Shot {
    pub view: View,
    /// In buffer pixels: on a rotated screen, before the output transform is undone.
    pub part: Area,
    pub to: To,
}

pub enum To {
    File(std::path::PathBuf),
    /// If the bool is set (copy_with_damage), answered only once something changed.
    Wlr(ZwlrScreencopyFrameV1, WlBuffer, bool),
    /// With the buffer damage: what the client says is out of date in its buffer.
    Ext(ExtImageCopyCaptureFrameV1, WlBuffer, Vec<Area>),
}

/// The size of the capture buffer, and the output transform its contents have.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Form {
    pub size: Size<i32, Physical>,
    pub turn: Transform,
}

/// Damage since the last frame, for one client or one mirror.
struct Track {
    damage: OutputDamageTracker,
    form: Form,
    /// `Head::changes` at the last frame.
    seen: u64,
    used: Instant,
}

/// The texture that a captured view is drawn into, shared by all who capture it.
struct Mirror {
    texture: GlesTexture,
    form: Form,
    track: Track,
    /// The same in memory for shm buffers, in the byte order B, G, R, A.
    bytes: Vec<u8>,
    /// Where `bytes` is older than the texture.
    stale: Vec<Area>,
    number: u64,
    used: Instant,
}

/// Captures that the graphics card is still working on.
struct Job {
    id: u64,
    done: Option<EGLFence>,
    view: View,
    mirror: u64,
    reads: Vec<(Area, GlesMapping)>,
    /// Each with the areas to copy into its shm buffer (none for a dmabuf), and the damage to report.
    shots: Vec<(Shot, Vec<Area>, Vec<Area>)>,
    turn: Transform,
    /// It shows nothing but the lock.
    safe: bool,
    at: Duration,
}

#[derive(Default)]
pub struct Shots {
    pub waiting: Vec<Shot>,
    tracks: HashMap<Who, Track>,
    mirrors: HashMap<View, Mirror>,
    jobs: VecDeque<Job>,
    asking: bool,
    number: u64,
}

impl Shots {
    pub fn kept(&self, k: &mut crate::memory::Kept) {
        self.mirrors.values().for_each(|m| k.add("shots", &m.texture));
    }
}

impl Form {
    pub fn upright(size: Size<i32, Physical>) -> Self {
        Form { size, turn: Transform::Normal }
    }
    /// The size with the transform undone, as the user sees it.
    fn seen(&self) -> Size<i32, Physical> {
        self.turn.transform_size(self.size)
    }
    fn sent(&self, seen: Area) -> Area {
        self.turn.invert().transform_rect_in(seen, &self.seen())
    }
}

impl Track {
    fn new(form: Form) -> Self {
        Track {
            damage: OutputDamageTracker::new(form.seen(), 1.0, Transform::Normal),
            form,
            seen: u64::MAX,
            used: Instant::now(),
        }
    }
    /// The damage since the last call, with the transform undone. The first time it is everything.
    fn changed(&mut self, items: &[Item], form: Form) -> Vec<Area> {
        if self.form != form {
            *self = Track::new(form);
        }
        self.used = Instant::now();
        match self.damage.damage_output(1, items) {
            Ok((list, _)) => list.cloned().unwrap_or_default(),
            // it only fails for an output without a mode, and this tracker has a fixed size
            Err(_) => vec![Rectangle::from_size(form.seen())],
        }
    }
}

/// Merges areas that overlap, and all of them into one if more than 16 are left.
pub fn tidy(list: Vec<Area>) -> Vec<Area> {
    let mut out: Vec<Area> = vec![];
    for mut a in list.into_iter().filter(|a| !a.is_empty()) {
        while let Some(n) = out.iter().position(|o| o.overlaps(a)) {
            a = a.merge(out.swap_remove(n));
        }
        out.push(a);
    }
    if out.len() > 16 {
        out = out.into_iter().reduce(|a, b| a.merge(b)).into_iter().collect();
    }
    out
}

fn within(list: &[Area], part: Area) -> Vec<Area> {
    list.iter().filter_map(|a| a.intersection(part)).filter(|a| !a.is_empty()).collect()
}

impl Mirror {
    fn new(r: &mut GlesRenderer, form: Form, number: u64) -> Result<Self, Fails> {
        let texture = r.create_buffer(Fourcc::Abgr8888, (form.size.w, form.size.h).into())?;
        Ok(Mirror {
            texture,
            form,
            track: Track::new(form),
            bytes: vec![],
            stale: vec![],
            number,
            used: Instant::now(),
        })
    }

    /// Redraws the damage.
    fn refresh(&mut self, r: &mut GlesRenderer, items: &[Item], back: [f32; 4]) -> Result<(), Fails> {
        self.used = Instant::now();
        let changed = self.track.changed(items, self.form);
        if changed.is_empty() {
            return Ok(());
        }
        let mut draw = || -> Result<(), Fails> {
            let mut target = r.bind(&mut self.texture)?;
            let mut frame = r.render(&mut target, self.form.size, self.form.turn.invert())?;
            frame.clear(back.into(), &changed)?;
            smithay::backend::renderer::utils::draw_render_elements(&mut frame, 1.0, items, &changed)?;
            // Not waited for: `fence` makes one after the copies too.
            let _ = frame.finish()?;
            Ok(())
        };
        if let Err(e) = draw() {
            self.track = Track::new(self.form);
            return Err(e);
        }
        self.stale.extend(changed.iter().map(|a| self.form.sent(*a)));
        self.stale = tidy(std::mem::take(&mut self.stale));
        Ok(())
    }

    /// Starts reading back what is stale in `bytes`. `keep` stores it once the fence has signalled.
    fn read(&mut self, r: &mut GlesRenderer) -> Result<Vec<(Area, GlesMapping)>, Fails> {
        let target = r.bind(&mut self.texture)?;
        let list = std::mem::take(&mut self.stale);
        let asked: Result<Vec<(Area, GlesMapping)>, Fails> = list
            .iter()
            .map(|a| {
                let part = Rectangle::new((a.loc.x, a.loc.y).into(), (a.size.w, a.size.h).into());
                Ok((*a, r.copy_framebuffer(&target, part, Fourcc::Abgr8888)?))
            })
            .collect();
        if let Err(e) = asked {
            self.stale = list;
            return Err(e);
        }
        asked
    }

    /// Stores an area that was read back.
    fn keep(&mut self, r: &mut GlesRenderer, part: Area, map: &GlesMapping) -> Result<(), Fails> {
        let row = self.form.size.w as usize * 4;
        self.bytes.resize(row * self.form.size.h as usize, 0);
        let from = r.map_texture(map)?;
        let wide = part.size.w as usize * 4;
        for (y, line) in from.chunks_exact(wide).enumerate() {
            let at = (part.loc.y as usize + y) * row + part.loc.x as usize * 4;
            for (to, p) in self.bytes[at..at + wide].chunks_exact_mut(4).zip(line.chunks_exact(4)) {
                to.copy_from_slice(&[p[2], p[1], p[0], p[3]]);
            }
        }
        Ok(())
    }

    fn into_file(&self, path: &std::path::Path) -> Result<(), Fails> {
        let mut out = format!("P6\n{} {}\n255\n", self.form.size.w, self.form.size.h).into_bytes();
        out.extend(self.bytes.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]));
        Ok(std::fs::write(path, out)?)
    }

    /// Copies the areas in `list` into the shm buffer, which holds only `part` of the capture.
    fn into_shm(&self, buffer: &WlBuffer, part: Area, list: &[Area]) -> Result<(), Fails> {
        let whole = self.form.size.w as usize * 4;
        let done = with_buffer_contents_mut(buffer, |to, len, d| {
            if !shm_fits(&d, len, part.size) {
                return false;
            }
            for a in list {
                let wide = a.size.w as usize * 4;
                for y in 0..a.size.h as usize {
                    let from = &self.bytes[(a.loc.y as usize + y) * whole + a.loc.x as usize * 4..][..wide];
                    let at = d.offset as usize
                        + ((a.loc.y - part.loc.y) as usize + y) * d.stride as usize
                        + (a.loc.x - part.loc.x) as usize * 4;
                    // SAFETY: the areas lie within `part`, and `shm_fits` has just checked its size against the pool.
                    unsafe { std::ptr::copy_nonoverlapping(from.as_ptr(), to.add(at), wide) };
                }
            }
            true
        });
        if done? { Ok(()) } else { Err("the buffer is not of the size that was announced".into()) }
    }

    fn into_dmabuf(&mut self, r: &mut GlesRenderer, buffer: &WlBuffer, part: Area, list: &[Area]) -> Result<(), Fails> {
        let mut b = get_dmabuf(buffer)?.clone();
        let from = r.bind(&mut self.texture)?;
        let mut onto = r.bind(&mut b)?;
        for a in list {
            r.blit(&from, &mut onto, *a, Rectangle::new(a.loc - part.loc, a.size), TextureFilter::Nearest)?;
        }
        Ok(())
    }
}

fn shm_fits(d: &smithay::wayland::shm::BufferData, len: usize, size: Size<i32, Physical>) -> bool {
    let (row, rows) = (size.w as usize * 4, size.h as usize);
    d.width == size.w
        && d.height == size.h
        && d.offset >= 0
        && d.stride as usize >= row
        && matches!(d.format, wl_shm::Format::Xrgb8888 | wl_shm::Format::Argb8888)
        && d.offset as usize + d.stride as usize * (rows - 1) + row <= len
}

/// Whether the buffer has the size and a format for this capture.
pub fn fits(buffer: &WlBuffer, size: Size<i32, Physical>) -> bool {
    if let Ok(b) = get_dmabuf(buffer) {
        return (b.size().w, b.size().h) == (size.w, size.h)
            && matches!(b.format().code, Fourcc::Xrgb8888 | Fourcc::Argb8888);
    }
    size.h > 0 && with_buffer_contents(buffer, |_, len, d| shm_fits(&d, len, size)).unwrap_or(false)
}

/// A fence for all GL work so far. `None` if that is finished already.
fn fence(r: &mut GlesRenderer) -> Option<EGLFence> {
    let display = r.egl_context().display().clone();
    let made = r.with_context(|gl| {
        let fence = EGLFence::create(&display).ok();
        // SAFETY: plain GL calls on the renderer's own current context.
        unsafe { if fence.is_some() { gl.Flush() } else { gl.Finish() } };
        fence
    });
    made.ok().flatten()
}

impl Shot {
    pub fn alive(&self) -> bool {
        match &self.to {
            To::File(_) => true,
            To::Wlr(f, ..) => f.is_alive(),
            To::Ext(f, ..) => f.is_alive(),
        }
    }
    pub fn fail(&self, why: FailureReason) {
        match &self.to {
            To::File(p) => eprintln!("minato: no picture in {}", p.display()),
            To::Wlr(f, ..) => f.failed(),
            To::Ext(f, ..) => f.failed(why),
        }
    }
    fn who(&self) -> Option<Who> {
        match &self.to {
            To::File(_) => None,
            To::Wlr(f, ..) => {
                let t = f.data::<Option<Taken>>()?.as_ref()?;
                let p = self.part;
                Some(Who::Manager(t.manager.clone(), self.view, [p.loc.x, p.loc.y, p.size.w, p.size.h]))
            }
            To::Ext(f, ..) => Some(Who::Session(crate::capture::session_of(f)?)),
        }
    }
    /// Tells the client that its buffer is filled, and the damage.
    fn ready(&self, changed: &[Area], turn: Transform, at: Duration) {
        let time = ((at.as_secs() >> 32) as u32, at.as_secs() as u32, at.subsec_nanos());
        let changed = changed.iter().map(|a| Rectangle::new(a.loc - self.part.loc, a.size));
        match &self.to {
            To::File(_) => {}
            To::Wlr(f, _, only_new) => {
                f.flags(zwlr_screencopy_frame_v1::Flags::empty());
                if *only_new && f.version() >= 2 {
                    changed
                        .for_each(|a: Area| f.damage(a.loc.x as u32, a.loc.y as u32, a.size.w as u32, a.size.h as u32));
                }
                f.ready(time.0, time.1, time.2);
            }
            To::Ext(f, ..) => {
                f.transform(turn.into());
                changed.for_each(|a: Area| f.damage(a.loc.x, a.loc.y, a.size.w, a.size.h));
                f.presentation_time(time.0, time.1, time.2);
                f.ready();
            }
        }
    }
}

impl Minato {
    pub fn shoot(&mut self, n: usize, path: &str) {
        let h = &self.heads[n];
        let part = Rectangle::from_size(h.output.current_mode().unwrap().size);
        self.shots.waiting.push(Shot { view: (Of::Head(h.id), true), part, to: To::File(path.into()) });
        self.redraw();
    }

    /// Answers every waiting capture of screen `n` with this frame.
    pub fn answer_shots(&mut self, n: usize, r: &mut GlesRenderer, items: &[Item]) {
        let h = &self.heads[n];
        let (of, safe, changes) = (Of::Head(h.id), h.veiled, h.changes);
        if !self.shots.waiting.iter().any(|s| s.view.0 == of) {
            return;
        }
        let form = Form { size: h.output.current_mode().unwrap().size, turn: h.output.current_transform() };
        for pointer in [true, false] {
            if !self.shots.waiting.iter().any(|s| s.view == (of, pointer)) {
                continue;
            }
            let bare: Vec<Item> =
                if pointer { vec![] } else { items.iter().filter(|i| i.kind != Kind::Cursor).cloned().collect() };
            self.take_picture((of, pointer), r, if pointer { items } else { &bare }, form, safe, changes);
        }
    }

    /// Draws `items` for the captures that wait for `view`. Those that wait for damage and have
    /// none go on waiting.
    pub fn take_picture(
        &mut self,
        view: View,
        r: &mut GlesRenderer,
        items: &[Item],
        form: Form,
        safe: bool,
        changes: u64,
    ) {
        // From the moment of locking no capture may show the desktop, even while the screen still
        // does. Files are only written for Minato's own checks, which look at exactly that.
        let held = self.lock.is_some() && !safe;
        let mut due = vec![];
        for shot in std::mem::take(&mut self.shots.waiting) {
            if shot.view != view || held && !matches!(shot.to, To::File(_)) {
                self.shots.waiting.push(shot);
                continue;
            }
            let buffer = match &shot.to {
                To::File(_) => None,
                To::Wlr(_, b, _) | To::Ext(_, b, _) => Some(b),
            };
            let inside = Rectangle::from_size(form.size).contains_rect(shot.part)
                && !matches!(shot.to, To::Ext(..) if shot.part.size != form.size);
            if !inside || buffer.is_some_and(|b| !fits(b, shot.part.size)) {
                shot.fail(FailureReason::BufferConstraints);
                continue;
            }
            let all = vec![shot.part];
            let Some(who) = shot.who() else {
                due.push((shot, all, vec![]));
                continue;
            };
            let track = self.shots.tracks.entry(who).or_insert_with(|| Track::new(form));
            track.seen = changes;
            let changed: Vec<Area> = track.changed(items, form).into_iter().map(|a| form.sent(a)).collect();
            let changed = within(&changed, shot.part);
            let (patient, copy) = match &shot.to {
                To::Ext(_, _, lacks) => (true, tidy(changed.iter().copied().chain(within(lacks, shot.part)).collect())),
                // This protocol has no buffer damage, so the whole buffer is filled.
                To::Wlr(_, _, only_new) => (*only_new, all),
                To::File(_) => (false, all),
            };
            if patient && changed.is_empty() {
                self.shots.waiting.push(shot);
                continue;
            }
            due.push((shot, copy, changed));
        }
        if due.is_empty() {
            return;
        }

        let back = if matches!(view.0, Of::Head(_)) { [0.0, 0.0, 0.0, 1.0] } else { [0.0; 4] };
        let made = match self.shots.mirrors.remove(&view).filter(|m| m.form == form) {
            Some(m) => Ok(m),
            None => {
                self.shots.number += 1;
                Mirror::new(r, form, self.shots.number)
            }
        };
        let made = made.and_then(|mut m| m.refresh(r, items, back).map(|_| m));
        let mut m = match made {
            Ok(m) => m,
            Err(e) => {
                eprintln!("minato: no picture: {e}");
                due.iter().for_each(|(s, ..)| self.no_picture(s, FailureReason::Unknown));
                return;
            }
        };
        let mut memory = false;
        let mut shots = vec![];
        for (shot, copy, changed) in due {
            let card = match &shot.to {
                To::Wlr(_, b, _) | To::Ext(_, b, _) if get_dmabuf(b).is_ok() => m.into_dmabuf(r, b, shot.part, &copy),
                _ => {
                    memory = true;
                    shots.push((shot, copy, changed));
                    continue;
                }
            };
            match card {
                Ok(()) => shots.push((shot, vec![], changed)),
                Err(e) => {
                    eprintln!("minato: no picture: {e}");
                    self.no_picture(&shot, FailureReason::Unknown);
                }
            }
        }
        let reads = if memory { m.read(r) } else { Ok(vec![]) };
        match reads {
            Ok(reads) => {
                self.shots.number += 1;
                let job = Job {
                    id: self.shots.number,
                    done: fence(r),
                    view,
                    mirror: m.number,
                    reads,
                    shots,
                    turn: form.turn,
                    safe,
                    at: self.clock.now().into(),
                };
                self.shots.jobs.push_back(job);
                self.shots_later();
            }
            Err(e) => {
                eprintln!("minato: no picture: {e}");
                shots.iter().for_each(|(s, ..)| self.no_picture(s, FailureReason::Unknown));
            }
        }
        self.shots.mirrors.insert(view, m);
    }

    /// The capture failed after its damage had been taken as reported, so the next one starts afresh.
    fn no_picture(&mut self, shot: &Shot, why: FailureReason) {
        if let Some(who) = shot.who() {
            self.shots.tracks.remove(&who);
        }
        if shot.alive() {
            shot.fail(why);
        }
    }

    /// Calls `hand_over` when the newest job is done.
    fn shots_later(&mut self) {
        let Some(job) = self.shots.jobs.back() else { return };
        let id = job.id;
        let fd = job.done.as_ref().filter(|f| f.is_native()).and_then(|f| f.export().ok());
        if let Some(fd) = fd {
            let waits = self.handle.insert_source(
                Generic::new(fd, Interest::READ, Poll::Level),
                move |_, _, q: &mut Minato| {
                    // GL work finishes in order, so all earlier jobs are done too
                    q.shots.jobs.iter_mut().filter(|j| j.id <= id).for_each(|j| j.done = None);
                    q.hand_over();
                    Ok(PostAction::Remove)
                },
            );
            if waits.is_ok() {
                return;
            }
        }
        // Without native fences there is no fd to poll, so a timer asks every millisecond.
        if !std::mem::replace(&mut self.shots.asking, true) {
            let _ = self.handle.insert_source(Timer::immediate(), |_, _, q: &mut Minato| {
                q.hand_over();
                q.shots.asking = !q.shots.jobs.is_empty();
                if q.shots.asking { TimeoutAction::ToDuration(Duration::from_millis(1)) } else { TimeoutAction::Drop }
            });
        }
    }

    /// Delivers the captures whose jobs are finished.
    pub fn hand_over(&mut self) {
        let done = |j: &Job| j.done.as_ref().is_none_or(|f| f.client_wait(Some(Duration::ZERO), false).unwrap_or(true));
        while self.shots.jobs.front().is_some_and(done) {
            let Some(mut gpu) = self.gpu.take() else { return };
            let job = self.shots.jobs.pop_front().unwrap();
            self.hand_over_one(&mut gpu.renderer, job);
            self.gpu = Some(gpu);
        }
    }

    fn hand_over_one(&mut self, r: &mut GlesRenderer, job: Job) {
        // If a mirror of another size has replaced this job's, the new one stays.
        let there = self.shots.mirrors.get(&job.view).is_some_and(|m| m.number == job.mirror);
        let mut m = if there { self.shots.mirrors.remove(&job.view) } else { None };
        let mut came: Result<(), Fails> = Ok(());
        if let Some(m) = &mut m {
            for (part, map) in &job.reads {
                if let Err(e) = m.keep(r, *part, map) {
                    m.stale.push(*part);
                    came = Err(e);
                }
            }
        }
        let locked = self.lock.is_some() && !job.safe;
        for (shot, copy, changed) in job.shots {
            if !shot.alive() {
                // the client never got this frame, so its damage must not count from it
                shot.who().into_iter().for_each(|w| drop(self.shots.tracks.remove(&w)));
                continue;
            }
            let file = matches!(shot.to, To::File(_));
            // The screen was locked in the meantime, or the mirror is gone: capture again.
            if locked && !file || m.is_none() && !copy.is_empty() {
                shot.who().into_iter().for_each(|w| drop(self.shots.tracks.remove(&w)));
                self.shots.waiting.push(shot);
                self.look_again();
                self.redraw();
                continue;
            }
            let given = match (&came, &shot.to, &m) {
                (Err(e), ..) => Err(e.to_string().into()),
                (_, To::File(path), Some(m)) => m.into_file(path),
                (_, To::Wlr(_, b, _) | To::Ext(_, b, _), Some(m)) if !copy.is_empty() => {
                    m.into_shm(b, shot.part, &copy)
                }
                _ => Ok(()),
            };
            match given {
                Ok(()) => {
                    shot.ready(&changed, job.turn, job.at);
                    self.captured(&shot);
                }
                Err(e) => {
                    eprintln!("minato: no picture: {e}");
                    self.no_picture(&shot, FailureReason::Unknown);
                }
            }
        }
        if let Some(m) = m {
            self.shots.mirrors.insert(job.view, m);
        }
    }

    /// Fails the captures of screens that are off. A session that has had a frame goes on waiting.
    pub fn drop_shots(&mut self) {
        let lit: Vec<Of> = self.heads.iter().filter(|h| h.lit()).map(|h| Of::Head(h.id)).collect();
        for shot in std::mem::take(&mut self.shots.waiting) {
            if !matches!(shot.view.0, Of::Head(_)) || lit.contains(&shot.view.0) || self.is_film(&shot) {
                self.shots.waiting.push(shot);
            } else {
                shot.fail(FailureReason::Unknown);
            }
        }
    }

    /// Whether screen content may have changed since the last frame of `who`. It compares counters only.
    pub fn may_be_new(&self, who: &Who, changes: u64) -> bool {
        self.shots.tracks.get(who).is_none_or(|t| t.seen != changes)
    }

    pub fn forget_who(&mut self, gone: impl Fn(&Who) -> bool) {
        self.shots.tracks.retain(|w, _| !gone(w));
    }

    /// Drops all mirrors at once: the session was locked or unlocked, or the graphics card changed.
    pub fn forget_pictures(&mut self) {
        self.shots.mirrors.clear();
    }

    /// The GL context is lost, and with it the mirrors and all unfinished captures.
    pub fn lose_pictures(&mut self) {
        self.forget_pictures();
        for job in std::mem::take(&mut self.shots.jobs) {
            job.shots.iter().for_each(|(s, ..)| self.no_picture(s, FailureReason::Unknown));
        }
    }

    /// Drops mirrors that were not used for 3 seconds. Each is as large as its screen or window.
    pub fn tidy_shots(&mut self) {
        let jobs = &self.shots.jobs;
        self.shots
            .mirrors
            .retain(|v, m| m.used.elapsed() < Duration::from_secs(3) || jobs.iter().any(|j| j.view == *v));
        // A client that captures another region each time would add a tracker each time.
        while self.shots.tracks.keys().filter(|w| matches!(w, Who::Manager(..))).count() > 64 {
            let oldest = self
                .shots
                .tracks
                .iter()
                .filter(|(w, _)| matches!(w, Who::Manager(..)))
                .min_by_key(|(_, t)| t.used)
                .map(|(w, _)| w.clone());
            oldest.into_iter().for_each(|w| drop(self.shots.tracks.remove(&w)));
        }
    }
}

pub struct Taken {
    of: (u32, bool, Area),
    manager: ObjectId,
}

impl GlobalDispatch<ZwlrScreencopyManagerV1, ()> for Minato {
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        new: New<ZwlrScreencopyManagerV1>,
        _: &(),
        init: &mut DataInit<'_, Self>,
    ) {
        init.init(new, ());
    }
    crate::not_for_the_boxed!(());
}
impl Dispatch<ZwlrScreencopyManagerV1, ()> for Minato {
    fn request(
        q: &mut Self,
        _: &Client,
        m: &ZwlrScreencopyManagerV1,
        req: zwlr_screencopy_manager_v1::Request,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        use zwlr_screencopy_manager_v1::Request::*;
        let (frame, pointer, output, part) = match req {
            CaptureOutput { frame, overlay_cursor, output } => (frame, overlay_cursor, output, None),
            CaptureOutputRegion { frame, overlay_cursor, output, x, y, width, height } => {
                (frame, overlay_cursor, output, Some((x, y, width, height)))
            }
            _ => return,
        };
        let head =
            Output::from_resource(&output).and_then(|o| q.head_of_output(&o)).map(|n| &q.heads[n]).filter(|h| h.lit());
        let of = head.and_then(|h| {
            let size = h.output.current_mode()?.size;
            let part = match part {
                None => Rectangle::from_size(size),
                Some((x, y, w, h_)) => {
                    let asked = Rectangle::<f64, smithay::utils::Logical>::new(
                        (x as f64, y as f64).into(),
                        (w.max(0) as f64, h_.max(0) as f64).into(),
                    );
                    let seen: Area = asked.to_physical(h.scale()).to_i32_round();
                    // clamped before the transform, which would overflow on huge numbers from a client
                    let seen = seen.intersection(Rectangle::from_size(h.pixels()))?;
                    let turned = h.output.current_transform().invert().transform_rect_in(seen, &h.pixels());
                    turned.intersection(Rectangle::from_size(size))?
                }
            };
            (part.size.w > 0 && part.size.h > 0).then_some((h.id, pointer != 0, part))
        });
        let f = init.init(frame, of.map(|of| Taken { of, manager: m.id() }));
        let Some((_, _, part)) = of else { return f.failed() };
        let (w, h) = (part.size.w as u32, part.size.h as u32);
        f.buffer(wl_shm::Format::Xrgb8888, w, h, w * 4);
        if f.version() >= 3 {
            if matches!(q.screens, Screens::Drm(_)) {
                f.linux_dmabuf(Fourcc::Xrgb8888 as u32, w, h);
            }
            f.buffer_done();
        }
    }
    fn destroyed(q: &mut Self, _: ClientId, m: &ZwlrScreencopyManagerV1, _: &()) {
        q.forget_who(|w| matches!(w, Who::Manager(o, ..) if *o == m.id()));
    }
}
impl Dispatch<ZwlrScreencopyFrameV1, Option<Taken>> for Minato {
    fn request(
        q: &mut Self,
        _: &Client,
        f: &ZwlrScreencopyFrameV1,
        req: zwlr_screencopy_frame_v1::Request,
        taken: &Option<Taken>,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        use zwlr_screencopy_frame_v1::Request::*;
        let Some(t) = taken else { return };
        let (buffer, only_new) = match req {
            Copy { buffer } => (buffer, false),
            // The first copy has no earlier frame to compare with, so it is answered at once.
            CopyWithDamage { buffer } => (buffer, true),
            _ => return,
        };
        let ours = |s: &Shot| matches!(&s.to, To::Wlr(o, ..) if o == f);
        if q.shots.waiting.iter().any(ours) || q.shots.jobs.iter().any(|j| j.shots.iter().any(|(s, ..)| ours(s))) {
            return f.post_error(zwlr_screencopy_frame_v1::Error::AlreadyUsed, "this frame was copied already");
        }
        let (head, pointer, part) = t.of;
        q.ask(Shot { view: (Of::Head(head), pointer), part, to: To::Wlr(f.clone(), buffer, only_new) }, head);
    }
    fn destroyed(q: &mut Self, _: ClientId, f: &ZwlrScreencopyFrameV1, _: &Option<Taken>) {
        q.shots.waiting.retain(|s| !matches!(&s.to, To::Wlr(o, ..) if o == f));
    }
}

impl Minato {
    /// Queues a capture of a screen, and a new frame if it needs one.
    pub fn ask(&mut self, shot: Shot, head: u32) {
        let patient = !matches!(shot.to, To::Wlr(_, _, false));
        let new = self.head(head).is_some_and(|h| shot.who().is_none_or(|w| self.may_be_new(&w, h.changes)));
        self.shots.waiting.push(shot);
        // Waiting for a change is no reason to draw a frame.
        if new || !patient {
            self.head_mut(head).into_iter().for_each(|h| h.pace.wanted = true);
        }
        self.drop_shots();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(x: i32, y: i32, w: i32, h: i32) -> Area {
        Rectangle::new((x, y).into(), (w, h).into())
    }

    #[test]
    fn what_changed_is_said_once_and_in_few_parts() {
        // the third touches both others, and one is empty
        assert_eq!(
            tidy(vec![area(0, 0, 10, 10), area(30, 0, 10, 10), area(5, 5, 30, 2), area(3, 3, 0, 9)]),
            [area(0, 0, 40, 10)]
        );
        assert_eq!(tidy(vec![area(0, 0, 10, 10), area(20, 0, 10, 10)]).len(), 2);
        assert_eq!(tidy((0..40).map(|n| area(n * 10, 0, 5, 5)).collect()), [area(0, 0, 395, 5)]);
    }

    #[test]
    fn a_screen_on_its_side_is_filmed_as_it_is_sent() {
        for turn in [
            Transform::Normal,
            Transform::_90,
            Transform::_180,
            Transform::_270,
            Transform::Flipped,
            Transform::Flipped90,
            Transform::Flipped180,
            Transform::Flipped270,
        ] {
            let form = Form { size: (1280, 720).into(), turn };
            let all = form.sent(Rectangle::from_size(form.seen()));
            assert_eq!(all, area(0, 0, 1280, 720), "{turn:?}");
            assert!(all.contains_rect(form.sent(area(10, 20, 30, 40))), "{turn:?}");
        }
    }
}
