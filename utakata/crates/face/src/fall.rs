//! A note that is thrown away runs together into the message that says so, and comes back out of it.
//! So it is seen where it went and what brings it back.
//!
//! The next note lies under it from the first frame, and takes keys at once.
use crate::{
    app::{App, HEAD},
    look::Tone,
    paint::{Rect, Sheet},
    pen::Pen,
    water::Spring,
};
use std::sync::Arc;

pub(crate) struct Fall {
    /// Falling: a picture of the note that goes. Coming back: of the one that was there meanwhile.
    sheet: Arc<Sheet>,
    /// The part of the window it fills.
    from: Rect,
    /// 0: all of it. 1: the message. What leads, and what comes after it.
    front: Spring,
    late: Spring,
    pub back: bool,
}
impl Fall {
    fn new(sheet: Arc<Sheet>, from: Rect, back: bool) -> Fall {
        let (at, to) = if back { (1.0, 0.0) } else { (0.0, 1.0) };
        let spring = |feel| {
            let mut s = Spring::new(at, feel, 0.002);
            s.go(to);
            s
        };
        Fall { sheet, from, front: spring((0.3, 0.0)), late: spring((0.4, 0.012)), back }
    }
    /// Falling, its sides run together first and its top sinks after them. Coming back, its top rises first.
    fn shape(&self, to: Rect) -> Rect {
        let (a, b) = (self.front.value as f32, self.late.value as f32);
        let (sides, top) = if self.back { (b, a) } else { (a, b) };
        let go = |x: f32, y: f32, p: f32| x + (y - x) * p;
        let f = self.from;
        let (x, y) = (go(f.x, to.x, sides), go(f.y, to.y, top));
        let (right, foot) = (go(f.x + f.w, to.x + to.w, sides), go(f.y + f.h, to.y + to.h, a));
        Rect::new(x, y, (right - x).max(1.0), (foot - y).max(1.0))
    }
    pub fn tick(&mut self, dt: f64) {
        self.front.tick(dt);
        self.late.tick(dt);
    }
    pub fn still(&self) -> bool {
        self.front.still() && self.late.still()
    }
    /// How far the words of the message can be seen in what falls.
    pub fn words(&self) -> f32 {
        let p = self.late.value as f32;
        (if self.back { (p - 0.7) / 0.3 } else { (p - 0.35) / 0.4 }).clamp(0.0, 1.0)
    }
}

impl App {
    /// A picture of the note in front, to be thrown away or covered. None where that would not be seen, or with less motion.
    fn fall_sheet(&mut self) -> Option<(Arc<Sheet>, Rect)> {
        if self.taste.still || self.grid.is_some() || self.beside.is_some() || self.slide.is_some() || self.fading() {
            return None;
        }
        let (id, from) = (self.current.clone(), Rect::new(0.0, HEAD, self.w, (self.low() - HEAD).max(1.0)));
        let s = self.raster(from.w, from.h, |a, pen| {
            pen.fill(Rect::new(0.0, 0.0, from.w, from.h), 0.0, Tone::Ground, 1.0);
            pen.inside(0.0, -HEAD as f64, None, 1.0, |pen| a.note(pen, &id, 0.0, false));
        });
        Some((Arc::new(Sheet::flat(s.0, s.1, s.2)), from))
    }
    /// Before the note goes.
    pub(crate) fn falls(&mut self) -> bool {
        self.fall = self.fall_sheet().map(|(s, r)| Fall::new(s, r, false));
        self.fall.is_some()
    }
    /// Brings back the note thrown away last. If the message about it is still there, out of that.
    pub(crate) fn comes_back(&mut self) {
        let there =
            self.said_do == Some(crate::keys::Do::BringBack) && self.said.as_ref().is_some_and(|s| s.2.goal == 1.0);
        let under = if there { self.fall_sheet() } else { None };
        let Some(id) = self.bring_back() else { return };
        self.go_to(&id);
        if let Some((s, r)) = under {
            let i = self.here() as f64;
            self.flow.put(i);
            self.detour = None;
            self.fall = Some(Fall::new(s, r, true));
        }
    }
    pub(crate) fn fall_draw(&mut self, pen: &mut Pen) {
        let Some((_, to)) = self.said_place() else {
            self.fall = None;
            return;
        };
        let Some(f) = &self.fall else { return };
        let (r, p) = (f.shape(to), f.front.value.clamp(0.0, 1.0) as f32);
        // Rounder on the way than at either end, as a drop is.
        let round = 12.0 * (p * 4.0).min(1.0) + if f.back { 0.0 } else { 14.0 * (4.0 * p * (1.0 - p)) };
        if f.back {
            // The note itself is there already. What was in its place is drawn round it, and the drop over it clears.
            let (a, w, h) = (f.from, f.sheet.sizes[0].0 as f32 / pen.scale, f.sheet.sizes[0].1 as f32 / pen.scale);
            // A little into it, so that nothing looks out behind its round corners.
            // Its edges are whole pixels, so that the four parts round it leave no gap.
            let whole = |v: f32| (v * pen.scale).round() / pen.scale;
            let hole = r.within(round * 0.3);
            let (right, foot) = (whole(hole.x + hole.w), whole(hole.y + hole.h));
            let hole = Rect::new(whole(hole.x), whole(hole.y), right - whole(hole.x), foot - whole(hole.y));
            for c in [
                Rect::new(a.x, a.y, a.w, hole.y - a.y),
                Rect::new(a.x, foot, a.w, a.y + a.h - foot),
                Rect::new(a.x, hole.y, hole.x - a.x, hole.h),
                Rect::new(right, hole.y, a.x + a.w - right, hole.h),
            ] {
                if c.w > 0.0 && c.h > 0.0 {
                    pen.inside(0.0, 0.0, Some(c), 1.0, |pen| {
                        pen.sheet(&f.sheet, Rect::new(a.x, a.y, w, h), 0.0, 1.0);
                        // Gone before the edge gets to it: two texts cut through by one line cannot be read.
                        pen.fill(c, 0.0, Tone::Ground, ((1.0 - p) * 2.2).min(1.0));
                    });
                }
            }
            pen.float(r, round, Tone::Surface, ((p - 0.06) * 2.6).clamp(0.0, 1.0));
            pen.ring(r, round, 1.0, Tone::Line, 0.7 * (p * 6.0).min(1.0));
            return;
        }
        // The shadow of something as large as the window would cost more than it shows.
        if p > 0.7 {
            pen.shadow(r.moved(0.0, 6.0), 12.0, 18.0, (p - 0.7) / 0.3 * if self.look.light { 0.2 } else { 0.5 });
        }
        pen.float(r, round, Tone::Surface, 1.0);
        let seen = (1.0 - 1.7 * p).max(0.0);
        pen.float(r, round, Tone::Ground, seen);
        let small = r.w / f.from.w;
        let picture = Rect::new(r.x, r.y, r.w, f.sheet.sizes[0].1 as f32 / pen.scale * small);
        pen.inside(0.0, 0.0, Some(r.within(round * 0.3)), seen, |pen| pen.sheet(&f.sheet, picture, 0.0, 1.0));
        pen.ring(r, round, 1.0, Tone::Line, 0.7);
    }
}
