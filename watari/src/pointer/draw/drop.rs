//! The drop: water with a sharp tip and a wet light on it. Over a link it spreads rings.
//! The other shapes are water that is pulled, pressed or stirred.

use super::Ink;
use super::kit::Style;
use super::pen::*;

const DROP: &str = "M6.5 5.5C24 7.5 50 16 50 34.5A15.8 15.8 0 0 1 34.2 50.3C16 50.3 8 24 6.5 5.5Z";
const S: f32 = 0.43;
const RIM: f32 = 1.15;

pub struct Drop;

/// A drop that lies to the left of its tip: `long`, with a belly of `r`.
fn tear(long: f32, r: f32) -> Path {
    let c = r - long;
    // Where the straight sides meet the belly, and a little out from there.
    let x = r / -c;
    let y = (1.0 - x * x).sqrt();
    let (tx, ty) = (c + r * x, r * y);
    let (hx, hy) = (tx * 0.5, ty * 0.5 + r * 0.1);
    Path::of(&format!("M0 0Q{hx:.4} {:.4} {tx:.4} {:.4}A{r} {r} 0 1 0 {tx:.4} {ty:.4}Q{hx:.4} {hy:.4} 0 0Z", -hy, -ty))
}
fn deep(ink: &Ink, t: f32) -> Rgb {
    let far = mix(ink.ink, ink.companion, 0.16);
    if t < 0.5 { mix(ink.accent, ink.companion, t * 2.0) } else { mix(ink.companion, far, t * 2.0 - 1.0) }
}
fn edge(pen: &mut Pen, ink: &Ink, f: &Field) {
    let rim = pen.least(RIM);
    pen.shadow(f, rim, 1.0, 1.7, 0.42);
    pen.fill(f, rim, |_| with(ink.rim, 1.0));
}
fn shine(pen: &mut Pen, f: &Field, strong: f32) {
    let w = pen.least(0.95);
    pen.wet(f, 0.55 + w, w, with([1.0; 3], 0.85 * strong), false);
    pen.wet(f, 0.35 + w * 0.5, w, with([1.0; 3], 0.38 * strong), true);
}

impl Drop {
    fn at(&self, pen: &mut Pen, ink: &Ink, tip: Spot, by: f32, awake: bool) {
        let s = S * by;
        let f = pen.shape(&Path::of(DROP).moved(-6.5, -5.5).scaled(s, s).moved(tip[0], tip[1]), REACH);
        let heart = [tip[0] + 29.0 * s, tip[1] + 30.0 * s];
        let r = 38.0 * s;
        edge(pen, ink, &f);
        pen.fill(&f, 0.0, |p| with(deep(ink, far(p, heart) / r * if awake { 0.7 } else { 1.0 }), 1.0));
        let to = |x: f32, y: f32| format!("{} {}", tip[0] + (x - 6.5) * s, tip[1] + (y - 5.5) * s);
        let light = Path::of(&format!("M{}C{} {} {}", to(14.5, 16.5), to(17.0, 27.0), to(21.5, 37.0), to(28.0, 42.6)));
        let g = pen.stroke(&light, pen.least(2.7 * s), 0.5);
        pen.fill(&g, 0.0, |_| with([1.0; 3], 0.78));
        let bead = Path::circle([tip[0] + 35.3 * s, tip[1] + 25.5 * s], pen.least(4.6 * s) / 2.0);
        let g = pen.shape(&bead, 0.5);
        pen.fill(&g, 0.0, |_| with([1.0; 3], 0.88));
    }
}

impl Style for Drop {
    fn body(&self, pen: &mut Pen, ink: &Ink, f: &Field, heart: Spot, r: f32) {
        edge(pen, ink, f);
        pen.fill(f, 0.0, |p| with(deep(ink, far(p, heart) / (r * 1.35)), 1.0));
        shine(pen, f, 0.8);
    }
    fn bright(&self, pen: &mut Pen, ink: &Ink, f: &Field, heart: Spot, r: f32) {
        edge(pen, ink, f);
        let low = [heart[0] + r * 0.25, heart[1] + r * 0.35];
        pen.fill(f, 0.0, |p| with(deep(ink, 0.55 * far(p, low) / r), 1.0));
        shine(pen, f, 1.0);
    }
    fn pointer(&self, pen: &mut Pen, ink: &Ink, by: f32) -> Spot {
        self.at(pen, ink, [2.8, 2.6], by, false);
        [2.6, 2.4]
    }
    /// The tip has touched the water: rings go out from it.
    fn hand(&self, pen: &mut Pen, ink: &Ink) -> Spot {
        let tip = [9.7, 9.7];
        for (r, w, strong) in [(8.0, 0.9, 0.6), (4.6, 1.5, 1.0)] {
            let f = pen.stroke(&Path::circle(tip, r), pen.least(w), 3.0);
            pen.shadow(&f, 0.5, 0.3, 1.0, 0.5 * strong);
            pen.fill(&f, 0.0, |_| with(if strong < 1.0 { ink.rim } else { mix(ink.accent, ink.rim, 0.15) }, strong));
        }
        self.at(pen, ink, tip, 0.94, true);
        [tip[0] - 0.1, tip[1] - 0.1]
    }
    fn beside(&self) -> f32 {
        23.3
    }
    fn head(&self, pen: &Pen, at: Spot, turns: f32, by: f32) -> Field {
        pen.shape(&tear(9.0 * by, 3.3 * by).moved(at[0], at[1]).turned(at, turns), REACH)
    }
    /// Drops that pull away from each other, with a thread of water between.
    fn arrows(&self, pen: &mut Pen, ink: &Ink, ends: &[f32], from: f32, long: f32) -> Spot {
        let w = pen.whole(2.0);
        let m = pen.mid(w);
        let c = [m, m];
        let by = if ends.len() > 2 { 0.74 } else { 1.0 };
        let long = if ends.len() == 2 { long + 1.2 } else { long };
        let mut all: Option<Field> = None;
        for t in ends {
            let (s, o) = (t * std::f32::consts::TAU).sin_cos();
            let thread =
                pen.stroke(&Path::line([m + from + w / 2.0, m], [m + long - 6.0 * by, m]).turned(c, *t), w, REACH);
            let one = self.head(pen, [m + long * o, m + long * s], *t, by).melt(&thread, 1.8);
            all = Some(match all {
                Some(a) => a.melt(&one, 1.6),
                None => one,
            });
        }
        self.body(pen, ink, &all.unwrap(), c, long * 1.15);
        c
    }
    /// A thin column of water that widens at both ends, with a bead on it.
    fn text(&self, pen: &mut Pen, ink: &Ink, turns: f32) -> Spot {
        let w = pen.whole(2.0);
        let m = pen.mid(w);
        let c = [m, m];
        let h = pen.snap(9.6);
        let stem = pen.stroke(&Path::line([m, m - h], [m, m + h]).turned(c, turns), w, 4.0);
        let feet = Path::line([m - 2.7, m - h], [m + 2.7, m - h]).and(Path::line([m - 2.7, m + h], [m + 2.7, m + h]));
        let feet = pen.stroke(&feet.turned(c, turns), pen.whole(1.1), 4.0);
        let bead = pen.shape(&Path::circle(c, 2.1), 4.0);
        let f = stem.melt(&feet, 2.6).melt(&bead, 1.2);
        self.body(pen, ink, &f, c, 11.0);
        c
    }
    /// Four slim drops with their tips to the middle.
    fn crosshair(&self, pen: &mut Pen, ink: &Ink) -> Spot {
        let m = pen.mid(pen.odd(1.0));
        let c = [m, m];
        let one = tear(9.0, 1.9).scaled(-1.0, 1.0).moved(m + 3.6, m);
        let all = [0.0, 0.25, 0.5, 0.75].iter().fold(Path::default(), |p, t| p.and(one.clone().turned(c, *t)));
        let f = pen.shape(&all, 3.5);
        self.body(pen, ink, &f, c, 13.0);
        let dot = pen.stroke(&Path::line(c, c), pen.odd(1.2), 3.5);
        pen.fill(&dot, pen.least(0.8), |_| with(ink.rim, 1.0));
        pen.fill(&dot, 0.0, |_| with(mix(ink.ink, ink.accent, 0.75), 1.0));
        c
    }
    fn cell(&self, pen: &mut Pen, ink: &Ink) -> Spot {
        let m = pen.mid(2.0);
        let c = [m, m];
        let bar = |t: f32| pen.stroke(&Path::line([m - 6.4, m], [m + 6.4, m]).turned(c, t), 4.0, REACH);
        let f = bar(0.0).melt(&bar(0.25), 4.0);
        self.body(pen, ink, &f, c, 10.0);
        c
    }
    /// Open, a round drop with a ring around it; closed, both pressed flat.
    fn hold(&self, pen: &mut Pen, ink: &Ink, closed: bool) -> Spot {
        let m = pen.mid(2.0);
        let c = [m, m];
        let (wide, high, low) = if closed { (8.6, 5.2, 1.2) } else { (7.2, 7.2, 0.0) };
        let about = |more: f32| Path::circle([0.0; 2], 1.0).scaled(wide + more, high + more).moved(m, m + low);
        let ring = pen.stroke(&about(if closed { 3.0 } else { 4.2 }), pen.least(1.4), 3.0);
        pen.shadow(&ring, 0.5, 0.3, 1.0, 0.5);
        pen.fill(&ring, 0.0, |_| with(mix(ink.accent, ink.rim, 0.15), 1.0));
        let f = pen.shape(&about(0.0), REACH);
        self.bright(pen, ink, &f, [m, m + low], 9.0);
        c
    }
    /// A swell that runs around a thin ring of water, steep in front and long behind.
    fn wait(&self, pen: &mut Pen, ink: &Ink, c: Spot, r: f32, at: f32) {
        let (thin, fat) = if r > 6.0 { (0.8, 2.6) } else { (0.7, 1.9) };
        let tau = std::f32::consts::TAU;
        let f = pen.given(c, r + fat + 4.0, |p| {
            let off = (far(p, c) - r).abs();
            if off > fat + 4.0 {
                return off - fat;
            }
            let turn = (p[1] - c[1]).atan2(p[0] - c[0]) / tau;
            let behind = (at - turn).rem_euclid(1.0);
            let swell = if behind > 0.5 { ease(0.15, 0.0, 1.0 - behind) } else { ease(0.4, 0.0, behind) };
            off - thin - (fat - thin) * swell
        });
        let (s, o) = (at * tau).sin_cos();
        self.body(pen, ink, &f, [c[0] + r * o, c[1] + r * s], r * 1.5);
    }
    fn pencil(&self, pen: &mut Pen, ink: &Ink) -> Spot {
        let tip = [4.0, 27.6];
        let f = pen.shape(&tear(25.0, 3.0).moved(tip[0], tip[1]).turned(tip, 0.375), REACH);
        self.body(pen, ink, &f, [tip[0] + 15.0, tip[1] - 15.0], 18.0);
        tip
    }
}
