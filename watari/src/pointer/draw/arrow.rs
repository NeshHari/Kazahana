//! The round arrow: dark, with a pale edge, and the accent glowing in its fold.

use super::Ink;
use super::kit::{Style, both};
use super::pen::*;

const ARROW: &str = "M10.6 6.4C7.9 5.4 5.4 7.9 6.4 10.6L20.8 49.4C22 52.6 26.5 52.5 27.6 49.3L32 36.4C32.7 34.3 34.3 32.7 36.4 32L49.3 27.6C52.5 26.5 52.6 22 49.4 20.8Z";
const RIM: f32 = 1.2;

pub struct Arrow;

/// The dark body's own colour, `t` of the way out from where it glows.
fn glow(ink: &Ink, t: f32) -> Rgb {
    let half = mix(ink.ink, ink.companion, 0.62);
    if t < 0.55 { mix(ink.accent, half, t / 0.55) } else { mix(half, ink.ink, (t - 0.55) / 0.45) }
}
fn edge(pen: &mut Pen, ink: &Ink, f: &Field) {
    let rim = pen.least(RIM);
    pen.shadow(f, rim, 1.0, 1.7, 0.42);
    pen.fill(f, rim, |_| with(ink.rim, 1.0));
}

impl Style for Arrow {
    fn body(&self, pen: &mut Pen, ink: &Ink, f: &Field, heart: Spot, r: f32) {
        edge(pen, ink, f);
        pen.fill(f, 0.0, |p| with(glow(ink, far(p, heart) / r), 1.0));
    }
    fn bright(&self, pen: &mut Pen, ink: &Ink, f: &Field, heart: Spot, r: f32) {
        edge(pen, ink, f);
        pen.fill(f, 0.0, |p| with(both(ink, p, heart, r), 1.0));
    }
    fn pointer(&self, pen: &mut Pen, ink: &Ink, by: f32) -> Spot {
        let s = 0.425 * by;
        let f = pen.shape(&Path::of(ARROW).scaled(s, s).moved(2.9 - 5.9 * s, 2.9 - 5.9 * s), REACH);
        self.body(pen, ink, &f, [2.9 + 26.5 * s, 2.9 + 26.5 * s], 23.0 * s);
        if pen.k > 1.2 {
            let at = |x: f32, y: f32| [2.9 + (x - 5.9) * s, 2.9 + (y - 5.9) * s];
            let shine = pen.stroke(&Path::line(at(12.8, 13.6), at(23.0, 41.0)), pen.least(2.0 * s), 0.5);
            pen.fill(&shine, 0.0, |p| with([1.0; 3], 0.34 * ease(43.0 * s, 20.0 * s, p[1] - 2.9)));
        }
        [3.1, 3.1]
    }
    /// A dark ring, and in it a light that goes round with its tail behind it.
    fn wait(&self, pen: &mut Pen, ink: &Ink, c: Spot, r: f32, at: f32) {
        let w = if r > 6.0 { 4.0 } else { 3.0 };
        let f = pen.stroke(&Path::circle(c, r), w, REACH);
        edge(pen, ink, &f);
        pen.fill(&f, 0.0, |p| {
            let turn = (p[1] - c[1]).atan2(p[0] - c[0]) / std::f32::consts::TAU;
            // How far behind the head, in turns.
            let behind = (at - turn).rem_euclid(1.0);
            let ahead = 1.0 - behind;
            let head = 1.0 - (ahead * r * std::f32::consts::TAU / (w * 0.5)).min(1.0);
            let t = (1.0 - behind / 0.72).max(0.0).powf(1.3).max(head);
            with(
                if t > 0.5 {
                    mix(ink.companion, ink.accent, t * 2.0 - 1.0)
                } else {
                    mix(ink.ink, ink.companion, t * 2.0)
                },
                1.0,
            )
        });
    }
}
