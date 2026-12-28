//! What is gone and still fades out: closed windows, with their border and shadow, and bars.

use super::nodes::Node;
use super::windows::Win;
use super::{River, Target};
use crate::Minato;
use crate::paint::Item;
use crate::spring::{Pull, Spring};

/// How long a bar takes to fade away, in seconds.
const BAR_FADES: f64 = 0.18;

/// A closed window or bar that is still fading out.
pub struct Ghost {
    pub id: u64,
    pub items: Vec<Item>,
    pub scale: f64,
    /// How large it was drawn when it closed; 1 is its own size.
    pub from_scale: f64,
    /// Seconds since the other windows began to take its place. None before that, and it does not fade yet.
    pub age: Option<f64>,
    /// A manage sequence has started since it closed. The answer to an earlier one
    /// says nothing about its place.
    pub told: bool,
    pub lasts: f64,
    pub to_scale: f64,
    pub radius: f64,
    /// Its x, y, width and height, in global coordinates. One that closes while it moves goes on to where it was going.
    pub place: [Spring; 4],
    pub pull: Pull,
    /// How opaque it was drawn when it closed.
    pub from_fade: f64,
    pub bar: bool,
    pub dress: Option<Dress>,
    /// The windows it lay over.
    pub over: Vec<u64>,
}

/// The border and shadow a window had when it closed. They fade with its content.
pub struct Dress {
    /// The shadow's and the border's.
    pub ids: [smithay::backend::renderer::element::Id; 2],
    pub border: f64,
    pub edge: [[f32; 4]; 2],
    /// Spread, x and y offset, and how dark it is.
    pub shadow: [f64; 4],
    pub shadow_color: [f32; 4],
    /// It lay over another window, and so does its shadow. A tile's shadow falls on the wallpaper alone.
    pub over: bool,
}

impl Ghost {
    pub fn area(&self) -> crate::paint::Box {
        let [x, y, w, h] = self.place.each_ref().map(|s| s.at);
        crate::paint::Box::new((x, y).into(), (w.max(0.0), h.max(0.0)).into())
    }
    /// How opaque it is now.
    pub fn left(&self) -> f64 {
        self.from_fade * (1.0 - (self.age.unwrap_or(0.0) / self.lasts).min(1.0))
    }
}

impl Dress {
    fn of(w: &Win, grown: f64, over: bool) -> Dress {
        let m = &w.motion;
        let [spread, right, down, dark] = m.shadow.each_ref().map(|s| s.at.max(0.0));
        Dress {
            ids: [w.ids.0[0].clone(), w.ids.0[2].clone()],
            border: m.border.at.max(0.0) * grown,
            edge: m.edge,
            // a clipped window had no shadow while it was open either
            shadow: if w.look.clip.is_some() { [0.0; 4] } else { [spread * grown, right * grown, down * grown, dark] },
            shadow_color: w.look.shadow_color,
            over,
        }
    }
}

impl River {
    /// The window manager restacks its windows when one closes, but does not know of the ghost
    /// that is still fading. The ghost stays above the windows it lay over.
    pub(super) fn keep_over(&mut self) {
        for g in self.ghosts.iter().filter(|g| !g.over.is_empty()) {
            let order = &mut self.next_order;
            let Some(at) = order.iter().position(|n| *n == Node::Ghost(g.id)) else { continue };
            let highest = order.iter().rposition(|n| matches!(n, Node::Win(w) if g.over.contains(w)));
            if let Some(h) = highest.filter(|h| *h > at) {
                order.remove(at);
                order.insert(h, Node::Ghost(g.id));
            }
        }
    }
}

impl Minato {
    pub(super) fn window_gone(&mut self, id: u64) {
        let Some(n) = self.river.wins.iter().position(|w| w.id == id) else { return };
        let w = self.river.wins.remove(n);
        // The window that takes its place is drawn over it. Only the windows it lay over stay below.
        let mine = w.goal();
        let under = |b: &u64| {
            self.river
                .win(*b)
                .filter(|b| b.visible() && !b.look.hidden)
                .and_then(|b| b.goal().intersection(mine))
                .is_some_and(|i| i.size.w > 4 && i.size.h > 4)
        };
        let over: Vec<u64> = self
            .river
            .order
            .iter()
            .take_while(|n| **n != Node::Win(id))
            .filter_map(|n| match n {
                Node::Win(b) => Some(*b).filter(under),
                _ => None,
            })
            .collect();
        let below = !over.is_empty();
        if let Some(obj) = &w.obj {
            obj.closed();
            self.river.dirty = true;
        }
        let ghost = Node::Ghost(id);
        // with every screen off the fade would never end
        let fades = self.heads.iter().any(|h| h.lit())
            && w.visible()
            && !w.look.hidden
            && w.look.close_fade > 0.0
            && !w.last.is_empty()
            && w.full_on.is_none();
        for list in [&mut self.river.order, &mut self.river.next_order] {
            if let Some(p) = list.iter().position(|n| *n == Node::Win(id)) {
                list.remove(p);
                if fades {
                    list.insert(if below { p } else { 0 }, ghost);
                }
            }
        }
        if fades {
            let tall = self.heads[self.head_of(w.goal())].size().h as f64;
            let (from_scale, from_fade) = (crate::scene::grown_to(&w), crate::scene::fade_of(&w) as f64);
            let place = crate::scene::goes_on(&w, tall);
            let dress = Some(Dress::of(&w, from_scale, below));
            self.river.ghosts.push(Ghost {
                id,
                items: w.last,
                scale: w.last_scale,
                from_scale,
                age: w.obj.is_none().then_some(0.0),
                told: false,
                lasts: w.look.close_fade,
                to_scale: w.look.close_scale,
                radius: w.motion.radius.at.max(0.0) * from_scale,
                place,
                pull: w.look.pull,
                from_fade,
                bar: false,
                dress,
                over,
            });
        }
        if self.river.over == Some(id) {
            self.river.over = None;
        }
        if matches!(self.river.focused, Target::Win(f) if f == id) {
            self.river.focused = Target::None;
        }
        self.redraw();
    }

    /// A bar that is gone fades away where it was.
    pub fn bar_fades(&mut self, n: usize) {
        let s = &mut self.river.shells[n];
        let last = std::mem::take(&mut s.last);
        s.shown.jump(0.0);
        let Some(all) = last.iter().map(|i| i.rect).reduce(|a, b| a.merge(b)) else { return };
        if s.fades.stiffness <= 0.0 || !self.heads.iter().any(|h| h.lit()) {
            return;
        }
        let (node, at, scale) = (Node::Shell(s.id), (s.x.at, s.y.at), s.last_scale);
        let place = [at.0, at.1, (all.loc.x + all.size.w) as f64 / scale, (all.loc.y + all.size.h) as f64 / scale];
        // New ids, because the bar may come back while this one still fades.
        let items =
            last.into_iter().map(|i| Item { id: smithay::backend::renderer::element::Id::new(), ..i }).collect();
        let id = self.river.id();
        for list in [&mut self.river.order, &mut self.river.next_order] {
            if let Some(p) = list.iter().position(|n| *n == node) {
                list.insert(p + 1, Node::Ghost(id));
            }
        }
        self.river.ghosts.push(Ghost {
            id,
            items,
            scale,
            from_scale: 1.0,
            age: Some(0.0),
            told: true,
            lasts: BAR_FADES,
            to_scale: 1.0,
            radius: 0.0,
            place: place.map(Spring::still),
            pull: Pull::default(),
            from_fade: 1.0,
            bar: true,
            dress: None,
            over: vec![],
        });
    }
}
