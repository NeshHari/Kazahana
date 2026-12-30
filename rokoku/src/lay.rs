//! Where the figures stand. There are three arrangements: one row, hours and minutes over the
//! seconds, and three rows. The one with the largest figures wins, but fewer rows are read as a
//! clock sooner, so more have to be clearly larger.
//!
//! All three are worked out for the present size of the window, and the figures stand between
//! them, each arrangement having its weight. So a window may change from one to another at any
//! moment, and since every arrangement fits the window, so does all that lies between them:
//! nothing is ever cut off.
use crate::shape::Shapes;

/// A place in the window: the middle, and how high a figure is there.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    pub x: f32,
    pub y: f32,
    pub h: f32,
}

/// The places of the six figures, of the two pairs of drops, and how much of each pair is there.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lay {
    pub figures: [Place; 6],
    pub drops: [Place; 2],
    pub seen: [f32; 2],
}

/// What it takes to lay out: widths against the height of a figure.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Widths {
    /// The widest figure.
    pub wide: f32,
    pub thick: f32,
}
impl From<&Shapes> for Widths {
    fn from(s: &Shapes) -> Widths {
        Widths { wide: s.wide, thick: s.thick }
    }
}

/// Air between two figures of a pair, between two rows, and on each side of the drops.
const NEAR: f32 = 0.025;
const ROWS: f32 = 0.2;
const ASIDE: f32 = 0.15;
/// Air around everything: this share of the window's shorter side, but on a small window more than nothing.
const AROUND: f32 = 0.1;
const LEAST: f32 = 5.0;
/// Another arrangement has to be this much better, or a window at the border between two would change back and forth.
pub const BETTER: f32 = 1.05;
/// And this much when only the font has changed: the figures stay where they are, unless they would be small there.
pub const CAST: f32 = 1.4;
/// How much each arrangement is worth beside the size of its figures: the fewer rows, the more it is a clock.
const WORTH: [f32; 3] = [1.9, 1.3, 1.0];

impl Widths {
    fn pair(&self) -> f32 {
        2.0 * self.wide + NEAR
    }
    /// From the edge of one pair to the edge of the next, with the drops between them.
    fn apart(&self) -> f32 {
        2.0 * (ASIDE + self.drop())
    }
    /// Half the width of a drop: with the strokes, but thin ones still have drops that can be seen.
    pub fn drop(&self) -> f32 {
        (self.thick * 0.27).clamp(0.055, 0.09)
    }
    /// Width and height of each arrangement when a figure is 1 high.
    fn sizes(&self) -> [(f32, f32); 3] {
        let (p, a) = (self.pair(), self.apart());
        [(3.0 * p + 2.0 * a, 1.0), (2.0 * p + a, 2.0 + ROWS), (p, 3.0 + 2.0 * ROWS)]
    }
    fn height(&self, which: usize, w: f32, h: f32) -> f32 {
        let around = (AROUND * w.min(h)).max(LEAST);
        let (sw, sh) = self.sizes()[which];
        ((w - 2.0 * around) / sw).min((h - 2.0 * around) / sh).max(1.0)
    }
    /// The best arrangement, for a window that has this one now.
    pub fn best(&self, w: f32, h: f32, now: Option<usize>, better: f32) -> usize {
        let of = |i: usize| self.height(i, w, h) * WORTH[i] * if now == Some(i) { better } else { 1.0 };
        (0..3).max_by(|a, b| of(*a).total_cmp(&of(*b))).unwrap_or(0)
    }
    /// One arrangement by itself, in the middle of the window.
    pub fn lay(&self, which: usize, w: f32, h: f32) -> Lay {
        let high = self.height(which, w, h);
        let (cx, cy) = (w / 2.0, h / 2.0);
        let (step, next) = (self.pair() + self.apart(), 1.0 + ROWS);
        // The middle of each pair, and whether there are drops before it and in which place they would be.
        let pairs: [(f32, f32); 3] = match which {
            0 => [(-step, 0.0), (0.0, 0.0), (step, 0.0)],
            1 => [(-step / 2.0, -next / 2.0), (step / 2.0, -next / 2.0), (0.0, next / 2.0)],
            _ => [(0.0, -next), (0.0, 0.0), (0.0, next)],
        };
        let at = |x: f32, y: f32| Place { x: cx + x * high, y: cy + y * high, h: high };
        let half = (self.wide + NEAR) / 2.0;
        let between = |i: usize| {
            let (a, b) = (pairs[i], pairs[i + 1]);
            at((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0)
        };
        Lay {
            figures: std::array::from_fn(|i| {
                let (x, y) = pairs[i / 2];
                at(x + if i % 2 == 0 { -half } else { half }, y)
            }),
            drops: [between(0), between(1)],
            seen: [[1.0, 1.0], [1.0, 0.0], [0.0, 0.0]][which],
        }
    }
    /// Between the three, by their weights, which add up to 1.
    pub fn between(&self, weights: [f32; 3], w: f32, h: f32) -> Lay {
        let mut out = Lay::default();
        for (i, k) in weights.into_iter().enumerate().filter(|(_, k)| *k != 0.0) {
            let l = self.lay(i, w, h);
            let add = |a: &mut Place, b: &Place| (a.x, a.y, a.h) = (a.x + b.x * k, a.y + b.y * k, a.h + b.h * k);
            out.figures.iter_mut().zip(&l.figures).for_each(|(a, b)| add(a, b));
            out.drops.iter_mut().zip(&l.drops).for_each(|(a, b)| add(a, b));
            out.seen.iter_mut().zip(l.seen).for_each(|(a, b)| *a += b * k);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ALL: [Widths; 3] =
        [Widths { wide: 0.5, thick: 0.1 }, Widths { wide: 0.72, thick: 0.28 }, Widths { wide: 0.9, thick: 0.2 }];
    const SIZES: [(f32, f32); 9] = [
        (120.0, 48.0),
        (48.0, 120.0),
        (80.0, 80.0),
        (320.0, 200.0),
        (900.0, 900.0),
        (640.0, 1000.0),
        (500.0, 1400.0),
        (1600.0, 1000.0),
        (3840.0, 2160.0),
    ];
    #[test]
    fn nothing_is_cut_off_or_touches_in_any_window() {
        for f in ALL {
            for (w, h) in SIZES {
                for i in 0..3 {
                    let l = f.lay(i, w, h);
                    for (n, p) in l.figures.iter().enumerate() {
                        let (x, y) = (p.h * f.wide / 2.0, p.h / 2.0);
                        assert!(p.x - x >= 0.0 && p.x + x <= w && p.y - y >= 0.0 && p.y + y <= h, "{i} in {w}x{h}");
                        for q in &l.figures[..n] {
                            let free = (p.x - q.x).abs() >= p.h * f.wide || (p.y - q.y).abs() >= p.h;
                            assert!(free, "two figures touch in {i} in {w}x{h}");
                        }
                    }
                }
                let best = f.best(w, h, None, BETTER);
                let high = |i| f.lay(i, w, h).figures[0].h;
                assert!((0..3).all(|i| high(i) * WORTH[i] <= high(best) * WORTH[best]));
            }
        }
    }
    #[test]
    fn wide_has_one_row_and_tall_has_three() {
        for f in ALL {
            assert_eq!(f.best(1600.0, 500.0, None, BETTER), 0);
            assert_eq!(f.best(900.0, 900.0, None, BETTER), 1);
            assert_eq!(f.best(400.0, 1200.0, None, BETTER), 2);
        }
    }
}
