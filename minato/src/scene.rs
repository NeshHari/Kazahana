//! Puts one frame together: where everything is at the moment the frame will be
//! shown, from the wallpaper up to the pointer.
//!
//! - `moves.rs` steps the springs and says where a window is right now.
//! - `painter.rs` turns windows, menus, layer surfaces and ghosts into items.

mod moves;
mod painter;

pub use moves::{fade_of, goes_on, grown_to, now_at};

use crate::Minato;
use crate::board::Memory;
use crate::glass::{Glass, Whose};
use crate::paint::{Box as Area, Cut, Item, Shaders, What, moved, whole};
use crate::region::px;
use crate::river::{Node, Target, kind};
use crate::yutori::Full;
use moves::mix;
use painter::{Painter, rescaled};
use smithay::backend::renderer::{
    element::{Id, Kind},
    gles::GlesRenderer,
};
use smithay::desktop::layer_map_for_output;
use smithay::input::pointer::CursorImageStatus;
use smithay::utils::{Physical, Point, Rectangle, Size};
use smithay::wayland::shell::wlr_layer::Layer;
use std::collections::HashMap;
use std::rc::Rc;
use wayland_server::{Resource, protocol::wl_surface::WlSurface};

/// What one screen keeps from frame to frame.
#[derive(Default)]
pub struct Scene {
    glass: Glass,
    board: Memory,
    /// The last frame's items, its size, blur settings and wallpaper items, and what its glass showed.
    stamp: crate::board::Stamp,
    stamped: Option<(Size<i32, Physical>, crate::paint::Frost, usize)>,
    filled: Vec<Option<What>>,
    /// The element that stands in for a hidden pointer, see `finish`.
    no_pointer: Option<Id>,
    /// The plain colour behind everything, while there is no wallpaper.
    ground: Option<Id>,
    /// MINATO_SAME: draws every frame a second time from scratch, to compare.
    same: crate::same::Same,
    layers: HashMap<WlSurface, LayerMemory>,
    /// Unmapped layer surfaces that are still fading.
    leaving: Vec<Leaving>,
    pub blurs: u64,
    /// Pixels drawn for `blurs`.
    pub blurred: u64,
    /// How long the last frame took to take in the new content of programs.
    pub taking_in: std::time::Duration,
}

impl Scene {
    /// Frees what no glass has shown for a while.
    pub fn rest(&mut self) {
        if self.glass.rest() {
            (self.stamped, self.filled) = (None, vec![]);
        }
    }
    /// The screen is off: the next frame is drawn from scratch in any case.
    pub fn dark(&mut self) {
        (self.glass, self.stamped, self.filled) = (Glass::default(), None, vec![]);
    }
    pub fn kept(&self, k: &mut crate::memory::Kept) {
        self.glass.kept(k);
        for w in self.filled.iter().flatten() {
            if let What::Glass(_, Some((t, _))) = w {
                k.add("blur", t);
            }
        }
        self.layers.values().for_each(|l| k.items("last", &l.last));
        self.leaving.iter().for_each(|l| k.items("closed", &l.items));
    }
}

struct Leaving {
    items: Vec<Item>,
    on: Layer,
    since: std::time::Instant,
    lasts: f64,
}

struct LayerMemory {
    ids: [Id; 2],
    since: std::time::Instant,
    on: Layer,
    fade: f64,
    /// The items last drawn for it, kept only if it fades out.
    last: Vec<Item>,
    seen: bool,
}

fn area(x: f64, y: f64, w: f64, h: f64) -> Area {
    Rectangle::new((x, y).into(), (w.max(0.0), h.max(0.0)).into())
}

fn grown(a: Area, by: f64) -> Area {
    area(a.loc.x - by, a.loc.y - by, a.size.w + 2.0 * by, a.size.h + 2.0 * by)
}

/// The part of the global space a screen shows, and its scale.
#[derive(Clone, Copy)]
pub struct View {
    pub x: f64,
    pub y: f64,
    pub scale: f64,
}

impl View {
    /// Global coordinates, unchanged.
    pub const PLAIN: View = View { x: 0.0, y: 0.0, scale: 1.0 };

    fn px(&self, a: Area) -> Area {
        area(
            (a.loc.x - self.x) * self.scale,
            (a.loc.y - self.y) * self.scale,
            a.size.w * self.scale,
            a.size.h * self.scale,
        )
    }
}

impl Minato {
    /// Every item of screen `n`'s next frame, the top one first.
    pub fn compose(&mut self, n: usize, r: &mut GlesRenderer, shaders: &Rc<Shaders>) -> Vec<Item> {
        let head = &mut self.heads[n];
        let (view, size, head_id) = (head.view(), head.pixels(), head.id);
        let scale = view.scale;
        let mut scene = std::mem::take(&mut head.scene);
        scene.taking_in = Default::default();
        let mut p = Painter {
            r,
            shaders,
            view,
            scale,
            size,
            out: vec![],
            floor: 0,
            under: vec![],
            full: self.yutori.full(),
            scene: &mut scene,
        };

        let hides = self.hides();
        self.heads[n].veiled = hides;
        if hides {
            if self.lock_needs_black(&self.heads[n].output) {
                p.ground([0.0, 0.0, 0.0, 1.0]);
            }
            if let Some(s) = self.lock_face(&self.heads[n].output) {
                let list = p.surfaces(&s, (0.0, 0.0), 1.0);
                p.plain(list);
            }
            let out = p.out;
            return self.finish(n, r, shaders, scene, out, 0);
        }

        p.leave(&layer_map_for_output(&self.heads[n].output));
        if let Some(color) = self.ground {
            let bare =
                layer_map_for_output(&self.heads[n].output).layers_on(Layer::Background).all(|l| l.bbox().size.w <= 0);
            if bare {
                p.ground(color);
            }
        }
        let mut moving = self.layers(n, &mut p, Layer::Background);
        let wall = p.out.len();
        moving |= self.layers(n, &mut p, Layer::Bottom);
        p.floor = p.out.len();
        // A window on its way into the strip or out of it is above the others.
        let flies = |n: &Node| matches!(n, Node::Win(id) if self.river.win(*id).is_some_and(|w| w.motion.kind == kind::STRIP && !w.motion.arrived()));
        let (flying, mut order): (Vec<Node>, Vec<Node>) = self.river.order.iter().partition(|n| flies(n));
        order.extend(flying);
        let mut top_full = None;
        let tug = if self.tugged() == n { self.river.tug.at } else { 0.0 };
        for node in &order {
            match node {
                Node::Win(id) => {
                    let n = self.river.wins.iter().position(|w| w.id == *id);
                    let Some(n) = n.filter(|n| self.river.wins[*n].visible()) else { continue };
                    let home = self.heads[self.head_of(self.river.wins[n].goal())].id == head_id;
                    if self.river.wins[n].motion.over_bars {
                        if home {
                            top_full = Some(n);
                        }
                        continue;
                    }
                    p.window(&mut self.river.wins[n], self.river.popup_blur, home, tug);
                }
                Node::Shell(id) => {
                    let home = |s: &crate::river::Shell| self.heads[self.head_at(s.at.to_f64())].id == head_id;
                    let Some(home) = self.river.shells.iter().find(|s| s.id == *id).map(home) else { continue };
                    let Some(s) = self.river.shells.iter_mut().find(|s| s.id == *id) else { continue };
                    let at = ((s.x.at - view.x) * scale, (s.y.at - view.y) * scale + tug * size.h as f64);
                    let from = p.out.len();
                    let list = p.surfaces(&s.surface, at, s.shown.at.clamp(0.0, 1.0) as f32);
                    p.plain(list);
                    // The window manager draws the bar as wide as the distance between its rounded edges
                    // on the screen. Scaled by even one pixel, its text would blur.
                    if let Some(own) = smithay::backend::renderer::utils::with_renderer_surface_state(&s.surface, |s| {
                        s.view().map(|v| v.dst)
                    })
                    .flatten()
                    {
                        let id = Id::from_wayland_resource(&s.surface);
                        let edges = whole(area(at.0, at.1, own.w as f64 * scale, own.h as f64 * scale));
                        p.out[from..].iter_mut().filter(|i| i.id == id).for_each(|i| i.rect = edges);
                    }
                    // Kept for `bar_fades`, which shows it once the bar is gone.
                    if home && p.out.len() > from {
                        let back = Point::from((-at.0.round() as i32, -at.1.round() as i32));
                        s.last = p.out[from..].iter().cloned().map(|i| moved(i, back)).collect();
                        s.last_scale = scale;
                    }
                }
                Node::Ghost(id) => {
                    if let Some(g) = self.river.ghosts.iter().find(|g| g.id == *id) {
                        let t = (g.age.unwrap_or(0.0) / g.lasts).min(1.0);
                        let items: Vec<Item> =
                            g.items.iter().cloned().map(|i| rescaled(i, scale / g.scale * g.from_scale)).collect();
                        p.again(
                            &items,
                            g.dress.as_ref(),
                            view.px(g.area()),
                            g.radius * scale,
                            mix(1.0, g.to_scale, t),
                            g.left() as f32,
                        );
                    }
                }
            }
        }
        moving |= self.layers(n, &mut p, Layer::Top);
        if let Some(on_top) = top_full {
            let w = &mut self.river.wins[on_top];
            if w.full_on.is_none() || !w.motion.arrived() || w.motion.black.at < 1.0 {
                p.window(w, self.river.popup_blur, true, tug);
            } else {
                // Black behind it, for the parts it does not cover or that are translucent.
                p.black(&w.ids.0[5], Cut::new(Rectangle::from_size(size.to_f64()), 0.0), 1.0);
                let list = p.surfaces(w.top.wl_surface(), (0.0, 0.0), 1.0);
                p.plain(list);
                p.popups(w.top.wl_surface(), (0.0, 0.0), self.river.popup_blur);
            }
        }
        moving |= self.layers(n, &mut p, Layer::Overlay);
        let out = p.out;
        self.heads[n].pace.wanted |= moving;
        self.finish(n, r, shaders, scene, out, wall)
    }

    /// Blurs what lies behind glass, works out the damage, and puts the pointer on top. Smithay
    /// gets the whole screen as one element with exactly that damage, so it does no tracking of
    /// its own. The bottom `wall` items are the wallpaper.
    fn finish(
        &mut self,
        n: usize,
        r: &mut GlesRenderer,
        shaders: &Rc<Shaders>,
        mut scene: Scene,
        mut items: Vec<Item>,
        wall: usize,
    ) -> Vec<Item> {
        let size = self.heads[n].pixels();
        let frost = self.river.frost;
        let asked = scene.same.wanted().then(|| items.clone());
        let all = px(0, 0, size.w, size.h);
        // Often only the pointer has changed. Then the results of the last frame still hold.
        let same = scene.stamp.same(&items) && scene.stamped == Some((size, frost, wall));
        scene.stamped = Some((size, frost, wall));
        let (id, board) = if same {
            items.iter_mut().zip(&scene.filled).for_each(|(i, w)| {
                if let Some(w) = w {
                    i.what = w.clone()
                }
            });
            scene.board.again(items)
        } else {
            let shapes = scene.glass.fill(r, shaders, &mut items, wall, size, frost).unwrap_or_else(|e| {
                eprintln!("minato: could not blur: {e}");
                // Try again with the next frame, from the start: the panes count as drawn already,
                // and some of the textures may be missing.
                (scene.stamped, scene.glass) = (None, Glass::default());
                crate::board::shapes(&items)
            });
            scene.filled = items.iter().map(|i| matches!(i.what, What::Glass(..)).then(|| i.what.clone())).collect();
            (scene.blurs, scene.blurred) = (
                scene.blurs + std::mem::take(&mut scene.glass.blurs),
                scene.blurred + std::mem::take(&mut scene.glass.blurred),
            );
            scene.board.board(items, scene.glass.shows(), &shapes, all, |i| scene.glass.fresh(i))
        };
        let below = board.alone().unwrap_or_else(|| {
            vec![Item {
                id,
                part: 0,
                rect: all,
                what: What::Board(Rc::new(board)),
                alpha: 1.0,
                cut: None,
                kind: Kind::Unspecified,
                shaders: shaders.clone(),
            }]
        });
        let view = self.heads[n].view();
        let mut out = self.pointer_items(n, view, r, shaders, &mut scene);
        out.reverse();
        let pointer = out.len();
        // Smithay redraws an element whole when its place in the list changes. Where the pointer
        // is drawn with the rest, a transparent pixel keeps its place while it is hidden.
        if out.is_empty() && !matches!(self.screens, crate::Screens::Drm(_)) {
            let id = scene.no_pointer.get_or_insert_with(Id::new).clone();
            out.push(Item {
                id,
                part: 0,
                rect: px(0, 0, 1, 1),
                what: What::Flat([0.0; 4]),
                alpha: 1.0,
                cut: None,
                kind: Kind::Cursor,
                shaders: shaders.clone(),
            });
        }
        out.extend(below);
        if let Some(asked) = asked {
            scene.same.compare(r, shaders, &self.heads[n].output, &asked, wall, frost, &out, pointer);
        }
        self.heads[n].scene = scene;
        out
    }

    /// The screen whose windows a swipe pulls: the focused window's, else the pointer's.
    fn tugged(&self) -> usize {
        match self.river.focused {
            Target::Win(id) => self.river.win(id).map_or(0, |w| self.head_of(w.goal())),
            _ => self.head_at(self.pointer.current_location()),
        }
    }

    fn layers(&self, n: usize, p: &mut Painter<'_>, on: Layer) -> bool {
        let map = layer_map_for_output(&self.heads[n].output);
        let mut moving = false;
        for l in map.layers_on(on) {
            let Some(g) = map.layer_geometry(l) else { continue };
            if l.bbox().size.w == 0 {
                continue;
            }
            let look = self.river.layer_looks.get(l.namespace()).cloned().unwrap_or_default();
            let s = l.wl_surface();
            let memory = p.scene.layers.entry(s.clone()).or_insert_with(|| LayerMemory {
                ids: [Id::new(), Id::new()],
                since: std::time::Instant::now(),
                on,
                fade: 0.0,
                last: vec![],
                seen: true,
            });
            (memory.on, memory.fade) = (on, look.fade);
            let from = p.out.len();
            let ids = memory.ids.clone();
            let shown = if look.fade > 0.0 { (memory.since.elapsed().as_secs_f64() / look.fade).min(1.0) } else { 1.0 };
            moving |= shown < 1.0;
            let at = (g.loc.x as f64 * p.scale, g.loc.y as f64 * p.scale);
            let a = area(at.0, at.1, g.size.w as f64 * p.scale, g.size.h as f64 * p.scale);
            let radius = look.radius * p.scale;
            if look.shadow > 0.0 && look.shadow_color[3] > 0.0 {
                p.shadow(&ids[0], a, radius, look.shadow, look.shadow_at, look.shadow_color, shown as f32);
            }
            let cut = (radius > 0.0).then_some(Cut::new(a, radius));
            // Blurring only behind what the surface draws would need its shape. Its whole box is
            // blurred only if it has corners set, as a panel does.
            if look.blur > 0.0 && radius > 0.0 {
                p.frosted(ids[1].clone(), Whose::Wall, Cut::new(a, radius), look.blur * shown as f32);
            }
            let list = p.surfaces(s, at, shown as f32);
            p.cut(list, cut);
            if look.fade > 0.0 {
                let last = p.out[from..].to_vec();
                p.scene.layers.get_mut(s).unwrap().last = last;
            }
            p.popups(s, at, self.river.popup_blur);
        }
        moving | p.leaving(on)
    }

    /// The pointer and its drag icon, the bottom one first.
    fn pointer_items(
        &mut self,
        n: usize,
        view: View,
        r: &mut GlesRenderer,
        shaders: &Rc<Shaders>,
        scene: &mut Scene,
    ) -> Vec<Item> {
        let at = self.pointer.current_location();
        // over the edge between two screens it is on both
        let near = Rectangle::new((at.x - 64.0, at.y - 64.0).into(), (128.0, 128.0).into());
        if !self.pointer_shown || !self.heads[n].area().to_f64().overlaps(near) {
            return vec![];
        }
        let size = self.heads[n].pixels();
        let (scale, at) = (view.scale, ((at.x - view.x) * view.scale, (at.y - view.y) * view.scale));
        let mut p =
            Painter { r, shaders, view, scale, size, out: vec![], floor: 0, under: vec![], full: Full::ALL, scene };
        if let Some((s, off)) = self.extras.drag.clone().filter(|(s, _)| s.is_alive() && self.lock.is_none()) {
            let list = p.surfaces(&s, (at.0 + off.x as f64 * scale, at.1 + off.y as f64 * scale), 1.0);
            p.plain(list);
        }
        // The pulse of a new pointer shape (arrows.rs) also scales a cursor drawn by a program.
        let scale = scale * self.arrows.breath.at;
        p.scale = scale;
        match &self.cursor {
            CursorImageStatus::Hidden => {}
            CursorImageStatus::Surface(s) if s.is_alive() => {
                let hot = smithay::wayland::compositor::with_states(s, |st| {
                    st.data_map
                        .get::<smithay::input::pointer::CursorImageSurfaceData>()
                        .map(|d| d.lock().unwrap_or_else(std::sync::PoisonError::into_inner).hotspot)
                        .unwrap_or_default()
                });
                let list = p.surfaces(s, (at.0 - hot.x as f64 * scale, at.1 - hot.y as f64 * scale), 1.0);
                for s in list {
                    let item = p.item(s, None);
                    p.out.push(Item { kind: Kind::Cursor, ..item });
                }
            }
            other => {
                let icon = if let CursorImageStatus::Named(i) = other { *i } else { Default::default() };
                let arrow = self.arrow(p.r, shaders, icon, at, scale);
                p.out.extend(arrow);
            }
        }
        p.out
    }
}

// ---- captures of a single window or of the pointer alone, see capture.rs

impl Minato {
    /// One window with its corner at 0,0, its popups, and the pointer if `pointer` says where. The top one first.
    pub fn compose_window(
        &mut self,
        id: u64,
        scale: f64,
        pointer: Option<(f64, f64)>,
        r: &mut GlesRenderer,
        shaders: &Rc<Shaders>,
    ) -> Vec<Item> {
        let mut out = match pointer {
            Some(at) => self.compose_pointer(at, scale, r, shaders),
            None => vec![],
        };
        let Some(w) = self.river.win(id) else { return vec![] };
        let g = crate::river::window_geometry(w.top.wl_surface());
        let mut scene = Scene::default();
        let size = g.size.to_f64().to_physical(scale).to_i32_round();
        let mut p = Painter {
            r,
            shaders,
            view: View { scale, ..View::PLAIN },
            scale,
            size,
            out: vec![],
            floor: 0,
            under: vec![],
            full: Full::ALL,
            scene: &mut scene,
        };
        let list = p.surfaces(w.top.wl_surface(), (-g.loc.x as f64 * scale, -g.loc.y as f64 * scale), 1.0);
        p.plain(list);
        p.popups(w.top.wl_surface(), (0.0, 0.0), (0.0, 0.0));
        out.extend(p.out.into_iter().rev());
        out
    }

    /// The pointer alone, with its hotspot at `at`, in logical pixels.
    pub fn compose_pointer(
        &mut self,
        at: (f64, f64),
        scale: f64,
        r: &mut GlesRenderer,
        shaders: &Rc<Shaders>,
    ) -> Vec<Item> {
        let now = self.pointer.current_location();
        let n = self.head_at(now);
        let view = View { x: now.x - at.0, y: now.y - at.1, scale };
        // without the drag icon
        self.pointer_items(n, view, r, shaders, &mut Scene::default())
            .into_iter()
            .rev()
            .filter(|i| i.kind == Kind::Cursor)
            .collect()
    }
}
