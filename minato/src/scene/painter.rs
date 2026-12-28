//! The items that one screen's windows, menus, shadows, borders, glass and ghosts are made of, collected from the
//! bottom up.

use super::moves::{IN_STRIP, fade_of, grown_to, mix, slid};
use super::{Leaving, Scene, View, area, grown};
use crate::glass::Whose;
use crate::paint::{Box as Area, Cut, Item, Shaders, What, moved, whole};
use crate::region::{px, sides};
use crate::river::{Dress, Win, kind};
use crate::yutori::Full;
use smithay::backend::renderer::{
    element::{Element, Id, Kind, surface::render_elements_from_surface_tree},
    gles::GlesRenderer,
};
use smithay::desktop::PopupManager;
use smithay::utils::{Physical, Point, Rectangle, Size};
use smithay::wayland::shell::wlr_layer::Layer;
use std::rc::Rc;
use wayland_server::{Resource, protocol::wl_surface::WlSurface};

/// Roughly how opaque the content of a translucent window is: the terminal's `background-opacity`.
const GLASS_IS: f32 = 0.86;

type Surfaces = Vec<crate::paint::Surface>;

/// Values of `Item::part`: glass, the new content over the old, and the old beside and below the new.
const GLASS: u8 = 1;
const OVER_OLD: u8 = 2;
const BESIDE: u8 = 3;
const BELOW: u8 = 4;
const PLAIN_GLASS: u8 = 5;

pub(super) struct Painter<'a> {
    pub(super) r: &'a mut GlesRenderer,
    pub(super) shaders: &'a Rc<Shaders>,
    pub(super) view: View,
    pub(super) scale: f64,
    pub(super) size: Size<i32, Physical>,
    /// The items so far, the bottom one first.
    pub(super) out: Vec<Item>,
    /// The index in `out` where the windows begin. The shadows of tiles are inserted here.
    pub(super) floor: usize,
    /// The items of windows that another window fades over. The glass of the upper one does not show them.
    pub(super) under: Vec<Id>,
    pub(super) full: Full,
    pub(super) scene: &'a mut Scene,
}

/// `a` in whole pixels. The size is rounded by itself, not from the rounded edges, because a client's
/// buffer has the same size wherever it is. From the edges it could be one more, which leaves a gap.
fn snapped(a: Area) -> Area {
    area(a.loc.x.round(), a.loc.y.round(), a.size.w.round(), a.size.h.round())
}

/// An item that was kept at another scale.
pub(super) fn rescaled(mut i: Item, by: f64) -> Item {
    if by != 1.0 {
        let r = i.rect.to_f64();
        i.rect = whole(area(r.loc.x * by, r.loc.y * by, r.size.w * by, r.size.h * by));
    }
    i
}

impl Painter<'_> {
    /// Layer surfaces that are gone start to fade out.
    pub(super) fn leave(&mut self, map: &smithay::desktop::LayerMap) {
        for (s, m) in self.scene.layers.iter_mut() {
            m.seen = map.layers().any(|l| l.wl_surface() == s && l.bbox().size.w > 0);
        }
        let gone: Vec<WlSurface> = self.scene.layers.iter().filter(|(_, m)| !m.seen).map(|(s, _)| s.clone()).collect();
        for s in gone {
            let m = self.scene.layers.remove(&s).unwrap();
            if m.fade > 0.0 && !m.last.is_empty() {
                // New ids, because the surface may come back while this still fades.
                let items = m.last.into_iter().map(|i| Item { id: Id::new(), ..i }).collect();
                self.scene.leaving.push(Leaving { items, on: m.on, since: std::time::Instant::now(), lasts: m.fade });
            }
        }
        self.scene.leaving.retain(|l| l.since.elapsed().as_secs_f64() < l.lasts);
    }

    /// Draws what is still fading out on this layer. True if there is any.
    pub(super) fn leaving(&mut self, on: Layer) -> bool {
        let mut some = false;
        for l in self.scene.leaving.iter().filter(|l| l.on == on) {
            some = true;
            let left = 1.0 - (l.since.elapsed().as_secs_f64() / l.lasts).min(1.0) as f32;
            for i in &l.items {
                let mut i = i.clone();
                i.alpha *= left;
                self.out.push(i);
            }
        }
        some
    }

    /// A surface and its subsurfaces, the bottom one first.
    pub(super) fn surfaces(&mut self, s: &WlSurface, at: (f64, f64), alpha: f32) -> Surfaces {
        let at: Point<i32, Physical> = (at.0.round() as i32, at.1.round() as i32).into();
        let began = std::time::Instant::now();
        let mut list: Surfaces = render_elements_from_surface_tree(self.r, s, at, self.scale, alpha, Kind::Unspecified);
        self.scene.taking_in += began.elapsed();
        list.reverse();
        list
    }

    pub(super) fn item(&self, s: crate::paint::Surface, cut: Option<Cut>) -> Item {
        Item {
            id: s.id().clone(),
            part: 0,
            rect: s.geometry(self.scale.into()),
            alpha: s.alpha(),
            cut,
            kind: Kind::Unspecified,
            what: What::Surface(Rc::new(s), self.scale),
            shaders: self.shaders.clone(),
        }
    }

    pub(super) fn plain(&mut self, list: Surfaces) {
        self.cut(list, None);
    }

    pub(super) fn cut(&mut self, list: Surfaces, cut: Option<Cut>) {
        for s in list {
            let item = self.item(s, cut);
            self.out.push(item);
        }
    }

    /// `at` is the corner of the parent's window geometry, not of its shadow.
    pub(super) fn popups(&mut self, parent: &WlSurface, at: (f64, f64), blur: (f32, f64)) {
        for (popup, off) in PopupManager::popups_for_surface(parent).collect::<Vec<_>>() {
            let g = popup.geometry();
            let to = (at.0 + (off.x - g.loc.x) as f64 * self.scale, at.1 + (off.y - g.loc.y) as f64 * self.scale);
            let see_through =
                !smithay::backend::renderer::utils::with_renderer_surface_state(popup.wl_surface(), |s| {
                    s.opaque_regions().is_some_and(|o| o.iter().any(|o| o.contains_rect(g)))
                })
                .unwrap_or(false);
            if blur.0 > 0.0 && see_through && g.size.w > 0 {
                let k = self.scale;
                let a = area(
                    to.0 + g.loc.x as f64 * k,
                    to.1 + g.loc.y as f64 * k,
                    g.size.w as f64 * k,
                    g.size.h as f64 * k,
                );
                // the menu's own surface already uses this id
                let glass = Whose::Menu(popup.wl_surface().id());
                self.frosted_over(
                    Id::from_wayland_resource(popup.wl_surface()),
                    glass,
                    Cut::new(snapped(a), blur.1 * k),
                    blur.0,
                );
            }
            let list = self.surfaces(popup.wl_surface(), to, 1.0);
            self.plain(list);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn shadow(
        &mut self,
        id: &Id,
        body: Area,
        radius: f64,
        spread: f64,
        off: (f64, f64),
        color: [f32; 4],
        alpha: f32,
    ) {
        let alpha = alpha * self.full.shadow;
        let soft = spread * self.scale;
        let mut cast = body;
        cast.loc.x += off.0 * self.scale;
        cast.loc.y += off.1 * self.scale;
        self.out.push(Item {
            id: id.clone(),
            part: 0,
            rect: whole(grown(cast, soft)),
            alpha,
            cut: None,
            kind: Kind::Unspecified,
            shaders: self.shaders.clone(),
            what: What::Edge {
                color,
                end: color,
                outer: cast,
                outer_radius: radius,
                hole: body,
                hole_radius: radius,
                soft,
            },
        });
    }

    /// One colour over the whole screen, under everything.
    pub(super) fn ground(&mut self, color: [f32; 4]) {
        let id = self.scene.ground.get_or_insert_with(Id::new).clone();
        let rect = px(0, 0, self.size.w, self.size.h);
        self.out.push(Item {
            id,
            part: 0,
            rect,
            what: What::Flat(color),
            alpha: 1.0,
            cut: None,
            kind: Kind::Unspecified,
            shaders: self.shaders.clone(),
        });
    }

    pub(super) fn black(&mut self, id: &Id, cut: Cut, alpha: f32) {
        self.out.push(Item {
            id: id.clone(),
            part: 0,
            rect: whole(cut.to),
            what: What::Flat([0.0, 0.0, 0.0, 1.0]),
            alpha,
            cut: Some(cut),
            kind: Kind::Unspecified,
            shaders: self.shaders.clone(),
        });
    }

    /// The blurred backdrop. Behind a tile that is the wallpaper alone.
    pub(super) fn frosted(&mut self, id: Id, whose: Whose, cut: Cut, strength: f32) {
        let rect = whole(cut.to);
        if !rect.is_empty() {
            let what = What::Glass(whose, None);
            self.out.push(Item {
                id,
                part: GLASS,
                rect,
                what,
                alpha: strength,
                cut: Some(cut),
                kind: Kind::Unspecified,
                shaders: self.shaders.clone(),
            });
        }
    }

    /// The same over other windows. As far as Yutori leaves it out, the wallpaper's covers it.
    fn frosted_over(&mut self, id: Id, whose: Whose, cut: Cut, strength: f32) {
        let own = self.full.glass;
        if own > 0.0 {
            self.frosted(id.clone(), whose, cut, strength);
        }
        if own < 1.0 {
            self.frosted(id, Whose::Wall, cut, strength * (1.0 - own));
            self.out.last_mut().into_iter().for_each(|i| i.part = PLAIN_GLASS);
        }
    }

    /// `home`: this is the screen most of the window belongs on. Only there it slides out over the
    /// edge, and only there its content is kept in `last`.
    pub(super) fn window(&mut self, w: &mut Win, popups: (f32, f64), home: bool, tug: f64) {
        let k = self.scale;
        let m = &w.motion;
        let look = &w.look;
        let (sw, sh) = (self.size.w as f64, self.size.h as f64);
        let mut a = slid(w, self.view, sh, tug);
        let shown = m.shown.at.clamp(0.0, 1.0);
        let slides = matches!(m.kind, kind::BELOW | kind::ABOVE) && m.shown.at != 1.0;
        if !home && (shown < 1.0 || slides || !a.overlaps(area(0.0, 0.0, sw, sh))) {
            return;
        }
        let grow = grown_to(w);
        let fade = fade_of(w);
        a = snapped(a);
        let window = a;
        if m.kind == kind::UNROLL {
            // the content keeps its place and the lower edge moves
            a.size.h = (a.size.h * shown).round();
        }
        if let Some(c) = look.content_clip.or(look.clip) {
            let k = k * grow;
            let c = area(
                a.loc.x + c.loc.x as f64 * k,
                a.loc.y + c.loc.y as f64 * k,
                c.size.w as f64 * k,
                c.size.h as f64 * k,
            );
            let Some(both) = a.intersection(c) else { return };
            a = whole(both).to_f64();
        }
        // whole pixels too, and at least one
        let border = if m.border.at > 0.0 && (m.border.to > 0.0 || m.border.at * k >= 0.5) {
            (m.border.at * k * grow).round().max(1.0)
        } else {
            0.0
        };
        let round = m.radius.at.max(0.0);
        let radius = match m.kind {
            // its ends are half circles by the time it is in the strip
            kind::STRIP => mix(IN_STRIP.1 / 2.0, round, shown) * k,
            _ => round * k * grow,
        };
        // A window that covers the whole screen has no round corners, so its buffer can be scanned
        // out directly.
        let alone = m.arrived() && fade >= 1.0 && whole(a).contains_rect(Rectangle::from_size(self.size));
        let radius = if alone { 0.0 } else { radius };
        let frame = grown(a, border);
        if frame.loc.x >= sw
            || frame.loc.y >= sh
            || frame.loc.x + frame.size.w <= 0.0
            || frame.loc.y + frame.size.h <= 0.0
        {
            return;
        }
        let ids = &w.ids.0;
        let over = self.out[self.floor..].iter().any(|i| {
            matches!(i.what, What::Surface(..))
                && !(m.kind == kind::FADE && self.under.contains(&i.id))
                && i.rect.to_f64().intersection(a).is_some_and(|s| s.size.w > 4.0 * k && s.size.h > 4.0 * k)
        });
        // Under an opaque border the content reaches one pixel further at the corners. Where two
        // antialiased edges meet, what is behind both would shine through.
        let under = if border >= 2.0 && m.edge.iter().all(|c| c[3] >= 1.0) { 1.0 } else { 0.0 };
        let cut = Cut::new(grown(a, under), if radius > 0.0 { radius + under } else { 0.0 });
        // Before the shadow, or the glass would show the window's own shadow.
        if look.blur > 0.0 {
            // While a window fades in over another, glass and content together must hide the lower one by
            // exactly `fade`. The content already hides part of it, so the glass gets less than `fade`.
            let solid = GLASS_IS * look.opacity;
            let fade = if m.kind == kind::FADE { fade * (1.0 - solid) / (1.0 - solid * fade) } else { fade };
            if over {
                self.frosted_over(ids[1].clone(), Whose::Win(w.id), cut, look.blur * fade);
            } else {
                self.frosted(ids[1].clone(), Whose::Wall, cut, look.blur * fade);
            }
        }
        let [spread, right, down, dark] = m.shadow.each_ref().map(|s| s.at.max(0.0));
        if spread > 0.0 && dark > 0.0 && look.clip.is_none() {
            let color = [look.shadow_color[0], look.shadow_color[1], look.shadow_color[2], dark as f32];
            // Of two windows in one place, one shadow fades in as the other fades out.
            let fade = if m.kind == kind::UNDER { shown as f32 } else { fade };
            self.shadow(&ids[0], frame, radius + border, spread * grow, (right * grow, down * grow), color, fade);
            // A tile's shadow falls on the wallpaper, never on the tile beside it.
            if !over {
                let shadow = self.out.pop().unwrap();
                self.out.insert(self.floor, shadow);
            }
        }
        let black = m.black.at.clamp(0.0, 1.0);
        if black > 0.0 && home {
            // It grows from the window's area to the whole screen, as the window does.
            let part = |a: f64, b: f64| mix(a, b, black);
            let all = area(part(a.loc.x, 0.0), part(a.loc.y, 0.0), part(a.size.w, sw), part(a.size.h, sh));
            self.black(&ids[5], Cut::new(all, radius * (1.0 - black)), black as f32 * fade);
        }
        let opacity = mix(look.opacity as f64, 1.0, black) as f32;
        let cut = Some(cut);
        let from = self.out.len();
        let corner = Point::from((window.loc.x as i32, window.loc.y as i32));
        let content = if w.held && !w.last.is_empty() {
            // The new content waits until its place is known.
            w.last.iter().cloned().map(|i| moved(rescaled(i, k / w.last_scale), corner)).collect::<Vec<_>>()
        } else {
            let g = crate::river::window_geometry(w.top.wl_surface());
            let at = (window.loc.x - g.loc.x as f64 * k, window.loc.y - g.loc.y as f64 * k);
            let list = self.surfaces(w.top.wl_surface(), at, opacity);
            let items: Vec<Item> = list.into_iter().map(|s| self.item(s, None)).collect();
            if home {
                w.last_scale = k;
                // Every time, even if it looks the same: a program may commit a new buffer without
                // damage, and `last` must not hold back the old one.
                let back = Point::from((-corner.x, -corner.y));
                w.last = items.iter().cloned().map(|i| moved(i, back)).collect();
            }
            items
        };
        let resize = |i: &mut Item| {
            if grow != 1.0 {
                let c = (window.loc.x, window.loc.y);
                let b = i.rect.to_f64();
                i.rect = whole(area(
                    c.0 + (b.loc.x - c.0) * grow,
                    c.1 + (b.loc.y - c.1) * grow,
                    b.size.w * grow,
                    b.size.h * grow,
                ));
            }
        };
        let left = m.old_left.at.clamp(0.0, 1.0) as f32;
        let solid = look.blur <= 0.0 && look.opacity >= 1.0;
        // An opaque window stays opaque: the old content is drawn in full and the new one fades in
        // over it. In a translucent window the old one fades out over the new one.
        let over_old = if solid && !m.old.is_empty() { content.clone() } else { vec![] };
        // Where a translucent window's new content does not reach yet, the old one stays until the
        // edge arrives. Without content there would be a stripe of bare glass.
        let g = crate::river::window_geometry(w.top.wl_surface()).size;
        let size = if w.held {
            content.first().map(|i| i.rect.size.to_f64())
        } else {
            Some((g.w as f64 * k, g.h as f64 * k).into())
        };
        let reach = size.map(|s| whole(area(window.loc.x, window.loc.y, s.w * grow, s.h * grow)));
        for mut i in content {
            resize(&mut i);
            i.alpha *= fade;
            i.cut = cut;
            self.out.push(i);
        }
        if let Some(i) = m.old.first() {
            let mut i = moved(rescaled(i.clone(), k / m.old_scale), corner);
            i.id = ids[3].clone();
            resize(&mut i);
            i.alpha *= fade;
            i.cut = cut;
            if solid {
                self.out.push(i);
            } else {
                let new = reach.unwrap_or(i.rect);
                let ([l, t, r, b], [_, _, right, below]) = (sides(&new), sides(&whole(a)));
                let only = |p| cut.map(|c| Cut { only: Some(p), ..c });
                if right > r {
                    self.out.push(Item { part: BESIDE, cut: only(px(r, t, right, below.max(b))), ..i.clone() });
                }
                if below > b {
                    self.out.push(Item { part: BELOW, cut: only(px(l, b, r, below)), ..i.clone() });
                }
                if left > 0.0 {
                    self.out.push(Item { alpha: i.alpha * left, cut: only(new), ..i });
                }
            }
        }
        for mut i in over_old {
            i.part = OVER_OLD;
            resize(&mut i);
            i.alpha *= fade * (1.0 - left);
            i.cut = cut;
            self.out.push(i);
        }
        if look.dim > 0.0 {
            self.out.push(Item {
                id: ids[4].clone(),
                part: 0,
                rect: whole(a),
                what: What::Flat([0.0, 0.0, 0.0, look.dim]),
                alpha: fade,
                cut,
                kind: Kind::Unspecified,
                shaders: self.shaders.clone(),
            });
        }
        if border > 0.0 {
            let outer = if radius > 0.0 { radius + border } else { 0.0 };
            self.out.push(Item {
                id: ids[2].clone(),
                part: 0,
                rect: whole(frame),
                alpha: fade,
                cut: None,
                kind: Kind::Unspecified,
                shaders: self.shaders.clone(),
                what: What::Edge {
                    color: m.edge[0],
                    end: m.edge[1],
                    outer: frame,
                    outer_radius: outer,
                    hole: a,
                    hole_radius: radius,
                    soft: 0.0,
                },
            });
        }
        if m.kind == kind::UNDER && shown < 1.0 {
            self.under.extend(self.out[from..].iter().map(|i| i.id.clone()));
        }
        self.popups(w.top.wl_surface(), (window.loc.x, window.loc.y), popups);
    }

    /// Draws a ghost: the last items of something that is gone, with its border and shadow.
    pub(super) fn again(&mut self, items: &[Item], dress: Option<&Dress>, a: Area, radius: f64, grow: f64, alpha: f32) {
        let c = (a.loc.x + a.size.w / 2.0, a.loc.y + a.size.h / 2.0);
        let about = |b: Area| {
            area(c.0 + (b.loc.x - c.0) * grow, c.1 + (b.loc.y - c.1) * grow, b.size.w * grow, b.size.h * grow)
        };
        let radius = radius * grow;
        let (mut body, mut under, mut border) = (about(a), 0.0, 0.0);
        if let Some(d) = dress {
            // whole pixels, at least one, and corners that reach under an opaque border, as in `window`
            body = snapped(body);
            border = if d.border * self.scale >= 0.5 { (d.border * self.scale * grow).round().max(1.0) } else { 0.0 };
            under = if border >= 2.0 && d.edge.iter().all(|c| c[3] >= 1.0) { 1.0 } else { 0.0 };
            let frame = grown(body, border);
            if !frame.overlaps(Rectangle::from_size(self.size.to_f64())) {
                return;
            }
            let [spread, right, down, dark] = d.shadow;
            if spread > 0.0 && dark > 0.0 {
                let color = [d.shadow_color[0], d.shadow_color[1], d.shadow_color[2], dark as f32];
                self.shadow(
                    &d.ids[0],
                    frame,
                    radius + border,
                    spread * grow,
                    (right * grow, down * grow),
                    color,
                    alpha,
                );
                if !d.over {
                    let shadow = self.out.pop().unwrap();
                    self.out.insert(self.floor, shadow);
                }
            }
        }
        for i in items {
            let mut i = moved(i.clone(), Point::from((a.loc.x.round() as i32, a.loc.y.round() as i32)));
            i.rect = whole(about(i.rect.to_f64()));
            i.cut = Some(Cut::new(grown(body, under), if radius > 0.0 { radius + under } else { 0.0 }));
            i.alpha *= alpha;
            self.out.push(i);
        }
        if let Some(d) = dress.filter(|_| border > 0.0) {
            let frame = grown(body, border);
            self.out.push(Item {
                id: d.ids[1].clone(),
                part: 0,
                rect: whole(frame),
                alpha,
                cut: None,
                kind: Kind::Unspecified,
                shaders: self.shaders.clone(),
                what: What::Edge {
                    color: d.edge[0],
                    end: d.edge[1],
                    outer: frame,
                    outer_radius: if radius > 0.0 { radius + border } else { 0.0 },
                    hole: body,
                    hole_radius: radius,
                    soft: 0.0,
                },
            });
        }
    }
}
