//! A window: what the window manager asked for, what it has been told, where the window is right now, and what its
//! program and the window manager say about it. How it is drawn is in scene/painter.rs.

use super::nodes::{Node, first_node};
use super::units::{LARGE, boxed, parts};
use crate::Minato;
use crate::paint::Item;
use crate::proto::wm::{
    river_decoration_v1::{self, RiverDecorationV1},
    river_node_v1::RiverNodeV1,
    river_window_v1::{self, RiverWindowV1},
};
use crate::spring::{Pull, Spring};
use smithay::reexports::wayland_protocols::xdg::{
    decoration::zv1::server::zxdg_toplevel_decoration_v1::Mode, shell::server::xdg_toplevel,
};
use smithay::utils::{Logical, Point, Rectangle, Serial, Size};
use smithay::wayland::{compositor, shell::xdg::ToplevelSurface};
use std::time::{Duration, Instant};
use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, Resource, backend::ClientId, protocol::wl_surface::WlSurface,
};

/// What the window manager asked a window to look like. It is collected in
/// `Win::next` and takes effect as a whole when the render sequence finishes.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub at: Point<i32, Logical>,
    pub hidden: bool,
    pub border: i32,
    pub border_edges: u32,
    pub border_color: [f32; 4],
    /// The colours at its upper left and lower right, if the border is a gradient.
    pub border_runs: Option<[[f32; 4]; 2]>,
    pub clip: Option<Rectangle<i32, Logical>>,
    pub content_clip: Option<Rectangle<i32, Logical>>,
    pub opacity: f32,
    pub radius: f64,
    pub blur: f32,
    pub shadow: f64,
    pub shadow_at: (f64, f64),
    pub shadow_color: [f32; 4],
    pub dim: f32,
    pub close_fade: f64,
    pub close_scale: f64,
    pub resize_fade: f64,
    pub pull: Pull,
    pub show: u32,
    pub hide: u32,
    pub zoom: Option<f64>,
}

impl Default for Look {
    fn default() -> Self {
        Look {
            at: (0, 0).into(),
            hidden: false,
            border: 0,
            border_edges: 0,
            border_color: [0.0; 4],
            border_runs: None,
            clip: None,
            content_clip: None,
            opacity: 1.0,
            radius: 0.0,
            blur: 0.0,
            shadow: 0.0,
            shadow_at: (0.0, 0.0),
            shadow_color: [0.0; 4],
            dim: 0.0,
            close_fade: 0.0,
            close_scale: 1.0,
            resize_fade: 0.0,
            pull: Pull::default(),
            show: 0,
            hide: 0,
            zoom: None,
        }
    }
}

/// How a window comes or goes. 0 (not animated) to 4 are the values of
/// minato_window_look_v1.way; Minato adds the rest.
pub mod kind {
    pub const ZOOM: u32 = 1;
    pub const UNROLL: u32 = 2;
    pub const BELOW: u32 = 3;
    pub const ABOVE: u32 = 4;
    /// Into the bar's strip and out of it.
    pub const STRIP: u32 = 5;
    /// Takes the place of another window and fades over it.
    pub const FADE: u32 = 6;
    /// Lies under the other window until that is done.
    pub const UNDER: u32 = 7;
}

/// Where a window is drawn while it moves to its place.
#[derive(Clone, Default)]
pub struct Motion {
    pub x: Spring,
    pub y: Spring,
    pub w: Spring,
    pub h: Spring,
    /// 0 is away, 1 is here.
    pub shown: Spring,
    pub kind: u32,
    /// The middle of the bar's strip, while the window is in it or on its way.
    pub strip: Option<(f64, f64)>,
    /// The shadow's spread, its x and y offset, and how dark it is.
    pub shadow: [Spring; 4],
    /// Border width, corner radius, and the colours of the last border: one that fades out still needs them.
    pub border: Spring,
    pub radius: Spring,
    pub edge: [[f32; 4]; 2],
    /// How black the screen is behind a fullscreen window.
    pub black: Spring,
    /// Drawn above the bars: it is fullscreen, or was and is still moving.
    pub over_bars: bool,
    /// The content from before the last size change, and how much of it is left.
    pub old: Vec<Item>,
    pub old_left: Spring,
    /// How many seconds that fade takes for a window without a spring; 0 for one with a spring.
    pub old_lasts: f64,
    pub old_scale: f64,
    pub placed: bool,
}

impl Motion {
    /// Comes or goes by `way` from now on. A window that is still on its way does not leap to where that way
    /// would have it: it goes on from the other side of its place if both ways slide, and otherwise goes back
    /// the way it came.
    pub fn takes(&mut self, way: u32) {
        let slides = |way| matches!(way, kind::BELOW | kind::ABOVE);
        if self.shown.at > 0.0 && self.shown.at != self.shown.to && way != self.kind {
            match (slides(self.kind), slides(way)) {
                (true, true) => (self.shown.at, self.shown.vel) = (2.0 - self.shown.at, -self.shown.vel),
                (false, false) => {}
                _ => return,
            }
        }
        self.kind = way;
    }

    /// Whether the content from before the last size change fills more of the window than `last`, which is newer.
    pub fn needs_old(&self, last: &[Item], scale: f64) -> bool {
        let size = |items: &[Item], scale: f64| {
            items.first().map_or((0.0, 0.0), |i| (i.rect.size.w as f64 / scale, i.rect.size.h as f64 / scale))
        };
        let now = (self.w.at, self.h.at);
        fills(now, size(&self.old, self.old_scale)) > fills(now, size(last, scale)) + now.0.max(now.1)
    }

    /// Fades the old content by one step. True while some of it is left.
    pub fn old_goes(&mut self, dt: f64, pull: Pull) -> bool {
        if self.old_lasts > 0.0 {
            self.old_left.at = (self.old_left.at - dt / self.old_lasts).max(0.0);
            return self.old_left.at > 0.0;
        }
        // Faster than the window's own spring, so that only the new content is left well before the edge arrives.
        self.old_left.step(dt, Pull { stiffness: pull.stiffness * 2.0, damping: pull.damping * 1.5 }, 0.01)
    }

    pub fn arrived(&self) -> bool {
        [&self.x, &self.y, &self.w, &self.h, &self.shown].iter().all(|s| s.at == s.to)
    }
}

pub struct Win {
    pub id: u64,
    pub top: ToplevelSurface,
    pub obj: Option<RiverWindowV1>,
    pub(super) node: Option<RiverNodeV1>,
    pub(super) announced: bool,
    pub(super) told_title: Option<Option<String>>,
    pub(super) told_app: Option<Option<String>>,
    pub(super) told_hint: Option<(i32, i32, i32, i32)>,
    pub(super) told_parent: Option<u64>,
    pub(super) told_deco: bool,
    pub deco: Option<Mode>,
    // sizes
    pub(super) proposed: Option<Size<i32, Logical>>,
    /// What it got where its program never gets that small, else as much as it likes. It is cut
    /// off there, or it would lie over the next tile.
    pub(super) room: Size<i32, Logical>,
    /// The size it was last asked for, unless it may choose or is fullscreen.
    pub(super) given: Option<Size<i32, Logical>>,
    pub(super) configured: bool,
    pub(super) waiting: Option<Serial>,
    acked: Option<Serial>,
    /// The configure that asked for another size, until its program has drawn itself in one.
    pub(super) asks: Option<Serial>,
    /// That size, while its program may still be getting there step by step.
    pub(super) aims: Option<Size<i32, Logical>>,
    /// When its program last chose another size without being asked.
    chose: Option<Instant>,
    /// Its program is changing the size step by step, which is a movement of its own: the border goes with
    /// the content, without a spring.
    pub(super) leads: bool,
    /// It did not answer the configure in time. Nobody waits for it until the next one.
    pub(super) late: bool,
    pub(super) owes_size: bool,
    pub size: Size<i32, Logical>,
    pub(super) told_size: Option<Size<i32, Logical>>,
    pub mapped: bool,
    /// The screen it is fullscreen on.
    pub full_on: Option<u32>,
    /// What it asked for before the window manager knew of it: many programs want to be fullscreen before they show anything.
    pub(super) early: Option<Ask>,
    pub focused: bool,
    // looks
    pub next: Look,
    pub look: Look,
    pub motion: Motion,
    /// The first render sequence that knew its size has finished.
    pub ready: bool,
    /// Its new content has another size. `last` is drawn until the render sequence finishes.
    pub held: bool,
    /// The content as last drawn, relative to the window's corner.
    pub last: Vec<Item>,
    pub last_scale: f64,
    pub ids: Ids,
    pub looks_commit: smithay::backend::renderer::utils::CommitCounter,
}

impl Win {
    pub fn goal(&self) -> Rectangle<i32, Logical> {
        Rectangle::new(self.look.at, self.shown_size())
    }
    /// Its size on the screen: its own, or no more than the room it was given.
    pub(super) fn shown_size(&self) -> Size<i32, Logical> {
        (self.size.w.min(self.room.w), self.size.h.min(self.room.h)).into()
    }
    pub fn title(&self) -> String {
        self.told_title.clone().flatten().unwrap_or_default()
    }
    pub fn visible(&self) -> bool {
        self.ready && self.mapped && (!self.look.hidden || self.motion.shown.at > 0.0)
    }
    /// It has not drawn itself in the size it was last asked for.
    pub fn owes(&self) -> bool {
        self.mapped && (self.waiting.is_some() || self.owes_size)
    }
    /// It has drawn itself in another size. One that nobody asked for may be a single change, which a
    /// spring makes smooth. The second in a row is a step of the program's own movement.
    fn chooses(&mut self, was: Size<i32, Logical>) {
        self.aims.take_if(|aim| self.asks.is_none() && !nearer(*aim, was, self.size));
        if self.asks.is_some() || self.aims.is_some() {
            self.asks.take_if(|asked| self.acked.is_some_and(|got| got >= *asked));
            (self.chose, self.leads) = (None, false);
            return;
        }
        self.leads = self.chose.replace(Instant::now()).is_some_and(|last| last.elapsed() < IN_A_ROW);
    }
    /// It has to go on drawing though it may not be seen: nobody has placed it yet, nobody has answered
    /// its new size, or it is waited for. A program may draw the size it was asked for only after the
    /// frame callback of its last picture.
    pub fn changes(&self) -> bool {
        !self.ready || self.held || self.waiting.is_some() && !self.late
    }
    /// It needs no frame when it draws. One that changes does: with the frame it is told to go on.
    pub fn unseen(&self) -> bool {
        self.mapped && !self.changes() && !self.visible()
    }
}

/// How much of a window of the size `now` content of this size fills.
fn fills(now: (f64, f64), size: (f64, f64)) -> f64 {
    now.0.min(size.0).max(0.0) * now.1.min(size.1).max(0.0)
}

/// Whether a size is a step towards the one that was asked for. The window's own spring makes these smooth.
fn nearer(aim: Size<i32, Logical>, was: Size<i32, Logical>, now: Size<i32, Logical>) -> bool {
    let left = |s: Size<i32, Logical>| (aim.w - s.w).abs() + (aim.h - s.h).abs();
    left(now) < left(was)
}

/// Changes of size no further apart than this are steps of one movement, on a slow machine too.
const IN_A_ROW: Duration = Duration::from_millis(250);

pub struct Ids(pub Vec<smithay::backend::renderer::element::Id>);
impl Ids {
    pub fn new() -> Self {
        Ids((0..6).map(|_| smithay::backend::renderer::element::Id::new()).collect())
    }
}

pub(super) fn toplevel_names(s: &WlSurface) -> (Option<String>, Option<String>) {
    compositor::with_states(s, |st| {
        let d = st
            .data_map
            .get::<smithay::wayland::shell::xdg::XdgToplevelSurfaceData>()
            .unwrap()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        (d.title.clone(), d.app_id.clone())
    })
}

/// The xdg window geometry, without any shadow the program draws itself.
pub fn window_geometry(s: &WlSurface) -> Rectangle<i32, Logical> {
    let set = compositor::with_states(s, |st| {
        st.cached_state.get::<smithay::wayland::shell::xdg::SurfaceCachedState>().current().geometry
    });
    let all = smithay::desktop::utils::bbox_from_surface_tree(s, (0, 0));
    set.map_or(all, |g| g.intersection(all).unwrap_or(all))
}

/// What a window asks of the window manager.
pub enum Ask {
    Move,
    Resize(u32),
    Maximize(bool),
    Full(Option<u32>),
    NotFull,
    Minimize,
}

impl Minato {
    pub fn new_window(&mut self, top: ToplevelSurface) {
        let id = self.river.id();
        self.river.wins.push(Win {
            id,
            top,
            obj: None,
            node: None,
            announced: false,
            told_title: None,
            told_app: None,
            told_hint: None,
            told_parent: None,
            told_deco: false,
            deco: None,
            proposed: None,
            room: (LARGE, LARGE).into(),
            given: None,
            configured: false,
            waiting: None,
            acked: None,
            asks: None,
            aims: None,
            chose: None,
            leads: false,
            late: false,
            owes_size: false,
            size: (0, 0).into(),
            told_size: None,
            mapped: false,
            full_on: None,
            early: None,
            focused: false,
            next: Look::default(),
            look: Look::default(),
            motion: Motion::default(),
            ready: false,
            held: false,
            last: vec![],
            last_scale: 1.0,
            ids: Ids::new(),
            looks_commit: Default::default(),
        });
    }

    pub fn window_acked(&mut self, s: &WlSurface, serial: Serial) {
        if let Some(w) = self.river.by_surface(s) {
            w.acked = Some(serial);
        }
    }

    /// A window's surface was committed.
    pub fn window_commit(&mut self, s: &WlSurface) {
        let has_buffer = smithay::backend::renderer::utils::with_renderer_surface_state(s, |st| st.buffer().is_some())
            .unwrap_or(false);
        let geometry = window_geometry(s);
        let Some(w) = self.river.by_surface(s) else { return };
        if !has_buffer {
            if w.mapped {
                // Unmapped. For the window manager that window is closed; if it maps again it is a new one.
                let (id, top, deco) = (w.id, w.top.clone(), w.deco);
                self.window_gone(id);
                self.new_window(top);
                // The program negotiates its decoration mode only once.
                self.river.wins.last_mut().into_iter().for_each(|w| w.deco = deco);
            } else if !w.announced {
                // Queued behind the keys pressed before it: after Super+3 it opens on workspace 3.
                let id = w.id;
                if self.waiting_input.is_empty() {
                    self.river.announce(id);
                } else {
                    self.waiting_input.push_back(crate::input::In::Opened(id));
                }
            }
            return;
        }
        if !w.configured {
            return;
        }
        let first = !w.mapped;
        w.mapped = true;
        if geometry.size != w.size {
            // The old content stays up until the window manager has answered.
            w.held = w.ready && !w.last.is_empty();
            let was = std::mem::replace(&mut w.size, geometry.size);
            w.chooses(was);
            self.river.dirty_sizes = true;
        }
        let w = self.river.by_surface(s).unwrap();
        if let (Some(want), Some(got)) = (w.waiting, w.acked)
            && got >= want
        {
            w.waiting = None;
        }
        // Also for a late answer that keeps the old size: the window manager waits for it.
        if first || w.owes_size && w.waiting.is_none() {
            self.river.dirty_sizes = true;
        }
    }

    pub fn window_destroyed(&mut self, top: &ToplevelSurface) {
        if let Some(id) = self.river.by_surface(top.wl_surface()).map(|w| w.id) {
            self.window_gone(id);
        }
    }
    pub fn window_asks(&mut self, s: &WlSurface, ask: Ask) {
        let seat = self.river.seat.clone();
        let Some(w) = self.river.by_surface(s) else { return };
        let Some(obj) = w.obj.clone() else {
            if !matches!(ask, Ask::Move | Ask::Resize(_)) {
                w.early = Some(ask);
            }
            return;
        };
        match (ask, seat) {
            (Ask::Move, Some(seat)) => obj.pointer_move_requested(&seat),
            // xdg_toplevel's edges are the same bits: 1 top, 2 bottom, 4 left, 8 right
            (Ask::Resize(e), Some(seat)) => {
                obj.pointer_resize_requested(&seat, river_window_v1::Edges::from_bits_truncate(e))
            }
            (Ask::Maximize(true), _) => obj.maximize_requested(),
            (Ask::Maximize(false), _) => obj.unmaximize_requested(),
            (Ask::Full(on), _) => {
                obj.fullscreen_requested(on.and_then(|id| self.head(id)).and_then(|h| h.river.obj.as_ref()))
            }
            (Ask::NotFull, _) => obj.exit_fullscreen_requested(),
            (Ask::Minimize, _) => obj.minimize_requested(),
            _ => return,
        }
        self.river.dirty = true;
    }
}

impl Dispatch<RiverWindowV1, u64> for Minato {
    fn request(
        q: &mut Self,
        _: &Client,
        obj: &RiverWindowV1,
        req: river_window_v1::Request,
        id: &u64,
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        use river_window_v1::Request::*;
        // New objects must be initialised even if the window is gone.
        let req = match req {
            GetNode { id: new } => {
                let node = init.init(new, Some(Node::Win(*id)));
                if let Some(w) = q.river.win_mut(*id).filter(|w| w.obj.as_ref() == Some(obj))
                    && !first_node(&mut w.node, node)
                {
                    obj.post_error(river_window_v1::Error::NodeExists, "this window already has a node");
                }
                return;
            }
            GetDecorationAbove { id: new, .. } | GetDecorationBelow { id: new, .. } => {
                init.init(new, ());
                return;
            }
            other => other,
        };
        let Some(w) = q.river.win_mut(*id).filter(|w| w.obj.as_ref() == Some(obj)) else { return };
        let state = |on: bool, s: xdg_toplevel::State| {
            w.top.with_pending_state(|p| if on { p.states.set(s) } else { p.states.unset(s) });
        };
        match req {
            Close => w.top.send_close(),
            ProposeDimensions { width, height } => {
                if width < 0 || height < 0 {
                    obj.post_error(river_window_v1::Error::InvalidDimensions, "a size below zero");
                    return;
                }
                w.proposed = Some((width.min(LARGE), height.min(LARGE)).into());
            }
            Hide => w.next.hidden = true,
            Show => w.next.hidden = false,
            UseCsd => w.top.with_pending_state(|p| p.decoration_mode = w.deco.map(|_| Mode::ClientSide)),
            UseSsd => w.top.with_pending_state(|p| p.decoration_mode = w.deco.map(|_| Mode::ServerSide)),
            SetBorders { edges, width, r, g, b, a } => {
                if width < 0 {
                    obj.post_error(river_window_v1::Error::InvalidBorder, "a width below zero");
                    return;
                }
                w.next.border = width.min(LARGE);
                w.next.border_edges = edges.into_result().ok().map_or(0, |e: river_window_v1::Edges| e.bits());
                w.next.border_color = parts(r, g, b, a);
            }
            SetTiled { edges } => {
                let e = edges.into_result().ok().map_or(0, |e: river_window_v1::Edges| e.bits());
                state(e & 1 != 0, xdg_toplevel::State::TiledTop);
                state(e & 2 != 0, xdg_toplevel::State::TiledBottom);
                state(e & 4 != 0, xdg_toplevel::State::TiledLeft);
                state(e & 8 != 0, xdg_toplevel::State::TiledRight);
            }
            InformResizeStart => state(true, xdg_toplevel::State::Resizing),
            InformResizeEnd => state(false, xdg_toplevel::State::Resizing),
            InformMaximized => state(true, xdg_toplevel::State::Maximized),
            InformUnmaximized => state(false, xdg_toplevel::State::Maximized),
            InformFullscreen => state(true, xdg_toplevel::State::Fullscreen),
            InformNotFullscreen => state(false, xdg_toplevel::State::Fullscreen),
            Fullscreen { output } => {
                w.full_on = output.data::<u32>().copied();
                // manage_finish takes the size from the screen
                w.proposed = Some((0, 0).into());
            }
            ExitFullscreen => w.full_on = None,
            SetClipBox { x, y, width, height } => w.next.clip = boxed(x, y, width, height),
            SetContentClipBox { x, y, width, height } => w.next.content_clip = boxed(x, y, width, height),
            SetDimensionBounds { max_width, max_height } => w.top.with_pending_state(|p| {
                p.bounds = (max_width > 0 && max_height > 0).then_some((max_width, max_height).into())
            }),
            _ => {}
        }
    }
    fn destroyed(q: &mut Self, _: ClientId, obj: &RiverWindowV1, id: &u64) {
        if let Some(w) = q.river.win_mut(*id).filter(|w| w.obj.as_ref() == Some(obj)) {
            w.obj = None;
        }
    }
}
impl Dispatch<RiverDecorationV1, ()> for Minato {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &RiverDecorationV1,
        _: river_decoration_v1::Request,
        _: &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_old_content_goes_in_the_time_it_was_given() {
        let mut m = Motion { old_left: Spring { at: 1.0, vel: 0.0, to: 0.0 }, old_lasts: 0.2, ..Default::default() };
        assert!(m.old_goes(0.05, Pull::default()) && (m.old_left.at - 0.75).abs() < 1e-9);
        assert!(m.old_goes(0.1, Pull::default()) && !m.old_goes(0.1, Pull::default()));
        assert_eq!(m.old_left.at, 0.0);
        // without a time it goes with the spring, and at once if there is none
        let mut m = Motion { old_left: Spring { at: 1.0, vel: 0.0, to: 0.0 }, ..Default::default() };
        assert!(m.old_goes(0.02, Pull { stiffness: 224.0, damping: 25.7 }) && m.old_left.at < 1.0);
        assert!(!m.old_goes(0.02, Pull::default()) && m.old_left.at == 0.0);
    }

    #[test]
    fn a_window_that_shrinks_again_is_filled_by_what_was_larger() {
        let now = (900.0, 800.0);
        assert!(fills(now, (900.0, 1100.0)) > fills(now, (900.0, 550.0)));
        // both are larger than it: the newer one will do
        assert_eq!(fills(now, (900.0, 1100.0)), fills(now, (900.0, 850.0)));
    }

    #[test]
    fn steps_to_the_size_asked_for_are_no_movement_of_its_own() {
        let near = |was: (i32, i32), now: (i32, i32)| nearer((900, 550).into(), was.into(), now.into());
        assert!(near((900, 1100), (900, 962)) && near((900, 688), (900, 550)));
        assert!(!near((900, 550), (900, 540)) && !near((900, 540), (900, 530)));
    }

    /// Its own height away from its place: a slide from above lies on the other side of one from below.
    fn off(m: &Motion) -> (f64, f64) {
        let side = if m.kind == kind::ABOVE { -1.0 } else { 1.0 };
        (side * (1.0 - m.shown.at), -side * m.shown.vel)
    }

    #[test]
    fn another_way_halfway_neither_leaps_nor_stops() {
        let halfway = |kind| Motion { kind, shown: Spring { at: 0.3, vel: 2.0, to: 1.0 }, ..Default::default() };
        let mut m = halfway(kind::BELOW);
        let before = off(&m);
        m.takes(kind::ABOVE);
        assert_eq!(m.kind, kind::ABOVE);
        assert!((off(&m).0 - before.0).abs() < 1e-9 && (off(&m).1 - before.1).abs() < 1e-9);
        // one that slides and is then to grow goes back the way it came
        let mut m = halfway(kind::BELOW);
        m.takes(kind::ZOOM);
        assert_eq!((m.kind, off(&m)), (kind::BELOW, before));
        // at rest it takes any way as it is
        let mut m = Motion { kind: kind::BELOW, shown: Spring::still(1.0), ..Default::default() };
        m.takes(kind::ZOOM);
        assert_eq!((m.kind, m.shown), (kind::ZOOM, Spring::still(1.0)));
    }
}
