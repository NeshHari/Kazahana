//! The glass: a clear, rounded blade that shows what is behind it. A bright edge inside a
//! dark one keeps it visible on any background, and the accent glows inside.

use super::Ink;
use super::kit::{Style, both};
use super::pen::*;

const BLADE: &str = "M9.8 5.8C7 5 5 7 5.8 9.8L17.6 47.6C18.8 51.6 24 52.2 26 48.6L31 39.5C33 36 36 33 39.5 31L48.6 26C52.2 24 51.6 18.8 47.6 17.6Z";
const S: f32 = 0.43;

pub struct Glass;

/// Lays glass over the picture. `warm` is how much the accent glows at `heart`, and `full`
/// how much of it is in all of the glass.
fn pane(pen: &mut Pen, ink: &Ink, f: &Field, heart: Spot, r: f32, warm: f32, full: f32) {
    let line = pen.least(1.0);
    let dark = pen.least(0.95);
    pen.shadow(f, line + dark, 1.0, 1.6, 0.4);
    pen.clear(f, 0.15);
    let k = pen.k;
    // Dark outside, then bright, then the clear middle, each with soft edges.
    let step = |d: f32, at: f32| ((d - at) * k + 0.5).clamp(0.0, 1.0);
    pen.skin(f, line + dark, |p, d| {
        let (bright, inner) = (step(d, -line), step(d, 0.0));
        let edge = mix(ink.ink, [1.0; 3], bright);
        let strong = 0.86 + 0.14 * bright;
        if inner == 0.0 {
            return with(edge, strong);
        }
        // Light from the upper left, shade to the lower right, the accent at its heart.
        let across = ((p[0] - heart[0]) * 0.6 + (p[1] - heart[1]) * 0.8) / r;
        let near = warm * ease(1.1, 0.0, far(p, heart) / r);
        let sheen = ease(0.25, -1.3, across);
        let base = mix(mix(ink.ink, ink.companion, 0.45), [1.0; 3], sheen);
        let colour = mix(base, both(ink, p, heart, r), (near * 0.9 + full).min(1.0));
        let alpha = (0.2 + 0.32 * sheen + 0.3 * near * (1.0 - full) + 0.62 * full).min(0.93);
        with(mix(edge, colour, inner), strong + (alpha - strong) * inner)
    });
    // A thin light inside the upper edge, and one in the accent inside the lower edge.
    pen.wet(f, 0.5 + line, line, with([1.0; 3], 0.55), false);
    pen.wet(f, 0.5 + line * 0.5, line * 1.3, with(ink.accent, 0.9 * (1.0 - full)), true);
}
fn blade(pen: &Pen, by: f32) -> Field {
    let s = S * by;
    pen.shape(&Path::of(BLADE).moved(-5.6, -5.6).scaled(s, s).moved(3.3, 3.3), REACH)
}

impl Style for Glass {
    fn body(&self, pen: &mut Pen, ink: &Ink, f: &Field, heart: Spot, r: f32) {
        pane(pen, ink, f, heart, r, 1.0, 0.0);
    }
    fn bright(&self, pen: &mut Pen, ink: &Ink, f: &Field, heart: Spot, r: f32) {
        pane(pen, ink, f, heart, r, 1.0, 0.6);
    }
    fn pointer(&self, pen: &mut Pen, ink: &Ink, by: f32) -> Spot {
        let s = S * by;
        let f = blade(pen, by);
        self.body(pen, ink, &f, [3.3 + 24.0 * s, 3.3 + 24.0 * s], 22.0 * s);
        [3.3, 3.3]
    }
    fn beside(&self) -> f32 {
        22.8
    }
    /// The blade filled with the accent, and two waves that go out from it.
    fn hand(&self, pen: &mut Pen, ink: &Ink) -> Spot {
        let f = blade(pen, 1.0);
        self.bright(pen, ink, &f, [13.5, 13.5], 11.0);
        for (r, strong) in [(9.2, 1.0), (13.2, 0.8)] {
            let g = pen.stroke(&Path::arc([14.0, 14.0], r, 0.05, 0.2), pen.least(1.4), REACH);
            pen.shadow(&g, 0.8, 0.5, 1.2, 0.4 * strong);
            pen.fill(&g, pen.least(0.8), |_| with(ink.ink, 0.8 * strong));
            pen.fill(&g, 0.0, |_| with(mix(ink.accent, [1.0; 3], 0.12), strong));
        }
        [3.3, 3.3]
    }
    fn crease(&self, pen: &mut Pen, _: &Ink, f: &Field) {
        pen.fill(f, 0.0, |_| with([1.0; 3], 0.85));
    }
    /// A clear ring, and the accent flows round in it.
    fn wait(&self, pen: &mut Pen, ink: &Ink, c: Spot, r: f32, at: f32) {
        let (w, tau) = (if r > 6.0 { 3.6 } else { 2.6 }, std::f32::consts::TAU);
        let f = pen.stroke(&Path::circle(c, r), w, REACH);
        pane(pen, ink, &f, c, r * 1.4, 0.0, 0.0);
        pen.fill(&f, 0.0, |p| {
            let turn = (p[1] - c[1]).atan2(p[0] - c[0]) / tau;
            let behind = (at - turn).rem_euclid(1.0);
            let head = 1.0 - ((1.0 - behind) * r * tau / (w * 0.5)).min(1.0);
            let t = (1.0 - behind / 0.6).max(0.0).max(head);
            with(mix(ink.companion, ink.accent, t), t)
        });
    }
}
