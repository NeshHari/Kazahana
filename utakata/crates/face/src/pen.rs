//! Builds a scene in logical pixels. Things that move together are moved by whole pixels of
//! the screen, so that letters keep their shapes and do not jitter.
use crate::{
    look::Tone,
    paint::{Item, Pixels, Rect, Sheet, What},
    words::Laid,
};
use std::sync::Arc;

#[derive(Clone, Copy)]
pub struct Frame {
    pub x: f32,
    pub y: f32,
    pub clip: Pixels,
    pub alpha: f32,
}

pub struct Pen {
    pub items: Vec<Item>,
    pub scale: f32,
    pub frame: Frame,
}

impl Pen {
    pub fn new(scale: f32) -> Pen {
        Pen { items: vec![], scale, frame: Frame { x: 0.0, y: 0.0, clip: Pixels::ALL, alpha: 1.0 } }
    }
    /// Everything in `f` is moved by x and y, clipped to `clip` (as it is before moving) and drawn with `alpha`.
    pub fn inside<R>(&mut self, x: f64, y: f64, clip: Option<Rect>, alpha: f32, f: impl FnOnce(&mut Pen) -> R) -> R {
        let was = self.frame;
        if let Some(c) = clip {
            let c = c.scaled(self.scale);
            let c = Rect::new(c.x.round() + was.x, c.y.round() + was.y, c.w.round(), c.h.round()).pixels();
            self.frame.clip = was.clip.both(c);
        }
        self.frame.x += (x * self.scale as f64).round() as f32;
        self.frame.y += (y * self.scale as f64).round() as f32;
        self.frame.alpha *= alpha.clamp(0.0, 1.0);
        let r = f(self);
        self.frame = was;
        r
    }
    fn add(&mut self, at: Rect, tone: Tone, alpha: f32, what: What) {
        let alpha = (alpha * self.frame.alpha * 255.0).round().clamp(0.0, 255.0) as u8;
        if alpha > 0 && !self.frame.clip.empty() {
            self.items.push(Item { at, tone, alpha, clip: self.frame.clip, what });
        }
    }
    fn place(&self, r: Rect) -> Rect {
        r.scaled(self.scale).moved(self.frame.x, self.frame.y)
    }
    /// With its edges on whole pixels, for what should look sharp.
    fn sharp(&self, r: Rect) -> Rect {
        let r = self.place(r);
        let (x, y) = (r.x.round(), r.y.round());
        Rect::new(x, y, ((r.x + r.w).round() - x).max(1.0), ((r.y + r.h).round() - y).max(1.0))
    }
    pub fn fill(&mut self, r: Rect, round: f32, tone: Tone, alpha: f32) {
        let at = self.sharp(r);
        self.add(at, tone, alpha, What::Box { round: round * self.scale });
    }
    /// Without rounding to whole pixels, for what glides.
    pub fn float(&mut self, r: Rect, round: f32, tone: Tone, alpha: f32) {
        let at = self.place(r);
        self.add(at, tone, alpha, What::Box { round: round * self.scale });
    }
    pub fn ring(&mut self, r: Rect, round: f32, width: f32, tone: Tone, alpha: f32) {
        let at = self.sharp(r);
        self.add(at, tone, alpha, What::Ring { round: round * self.scale, width: (width * self.scale).max(1.0) });
    }
    pub fn shadow(&mut self, r: Rect, round: f32, blur: f32, alpha: f32) {
        let at = self.place(r);
        self.add(at, Tone::Shade, alpha, What::Shadow { round: round * self.scale, blur: blur * self.scale });
    }
    pub fn stroke(&mut self, from: (f32, f32), to: (f32, f32), width: f32, tone: Tone, alpha: f32) {
        let s = self.scale;
        let p = |p: (f32, f32)| (p.0 * s + self.frame.x, p.1 * s + self.frame.y);
        let (a, b) = (p(from), p(to));
        self.add(
            Rect::new(a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs()),
            tone,
            alpha,
            What::Stroke { from: a, to: b, width: width * s },
        );
    }
    pub fn arc(&mut self, r: Rect, from: f32, to: f32, width: f32, tone: Tone, alpha: f32) {
        let at = self.place(r);
        self.add(at, tone, alpha, What::Arc { from, to, width: width * self.scale });
    }
    /// Text with its top left corner at x, y.
    pub fn words(&mut self, l: &Laid, x: f32, y: f32, alpha: f32) {
        for r in &l.rows {
            if r.letters.is_empty() {
                continue;
            }
            let at = self.place(Rect::new(x, y + r.foot, 0.0, 0.0));
            let at = Rect::new(at.x.round(), at.y.round(), 0.0, 0.0);
            let low = at.y as i32 + r.set.bounds.y1 < self.frame.clip.y0
                || at.y as i32 + r.set.bounds.y0 > self.frame.clip.y1;
            if !low {
                self.add(at, Tone::Text, alpha, What::Words(r.set.clone()));
            }
        }
    }
    /// One line of text with its baseline at `foot`, for digits that roll.
    pub fn slip(&mut self, l: &Laid, x: f32, foot: f32, alpha: f32) {
        self.words(l, x, foot - l.rows[0].foot, alpha);
    }
    pub fn sheet(&mut self, sheet: &Arc<Sheet>, r: Rect, round: f32, alpha: f32) {
        let at = self.place(r);
        self.add(at, Tone::Text, alpha, What::Sheet { sheet: sheet.clone(), round: round * self.scale });
    }
    /// A tick, drawn as far as `part`.
    pub fn tick(&mut self, r: Rect, part: f32, width: f32, tone: Tone) {
        let p = |x: f32, y: f32| (r.x + r.w * x, r.y + r.h * y);
        let (a, b, c) = (p(0.25, 0.53), p(0.43, 0.70), p(0.76, 0.32));
        let first = (part / 0.4).clamp(0.0, 1.0);
        let second = ((part - 0.4) / 0.6).clamp(0.0, 1.0);
        let go = |a: (f32, f32), b: (f32, f32), t: f32| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        if first > 0.0 {
            self.stroke(a, go(a, b, first), width, tone, 1.0);
        }
        if second > 0.0 {
            self.stroke(b, go(b, c, second), width, tone, 1.0);
        }
    }
}
