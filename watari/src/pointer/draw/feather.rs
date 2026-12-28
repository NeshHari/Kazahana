//! The feather: one of the round bird on the lock. Pale, with a dark end, slits in its
//! vane and down at its foot. The quill has the accent, and its bare tip points like a pen.

use super::Ink;
use super::kit::{Style, both};
use super::pen::*;

// The feather lies to the right with its tip at 0, and is turned when it is drawn.
const VANE: &str =
    "M8.8 0C9.6 -2.7 13 -4.4 17.6 -4.5C23 -4.6 27.6 -2.9 29.4 0.3C28.4 3.7 24.4 5.7 19.4 5.7C14 5.7 10 3.9 8.8 0Z";
const SLITS: &str = "M22.9 -5.4L21.6 -5.4L18 -1.2ZM25 6.6L23.4 6.8L19.4 1.5ZM17.4 7L15.8 7L13.4 1.5Z";
const DOWN: &str = "M10.4 0Q8.4 -0.8 7.6 -3.1M11.4 0.4Q8.9 1.4 8.4 4.2M9.6 0Q7.6 0.6 6.5 2.3";
const QUILL: &str = "M0 0L3.2 -0.95L9 -0.95L26.5 -0.3L26.5 0.3L9 0.95L3.2 0.95Z";
const RIM: f32 = 1.05;

pub struct Feather;

fn edge(pen: &mut Pen, ink: &Ink, f: &Field) {
    let rim = pen.least(RIM);
    pen.shadow(f, rim, 1.0, 1.7, 0.4);
    pen.fill(f, rim, |_| with(ink.ink, 1.0));
}
fn white(ink: &Ink) -> Rgb {
    mix(ink.rim, [1.0; 3], 0.5)
}
fn dusk(ink: &Ink) -> Rgb {
    mix(ink.ink, ink.rim, 0.36)
}

/// Draws the feather with its tip at `tip`, turned by `turns` and scaled by `by`.
fn feather(pen: &mut Pen, ink: &Ink, tip: Spot, turns: f32, by: f32) {
    let set = |d: &str| Path::of(d).bent(6.0, -0.0045).scaled(by, by).moved(tip[0], tip[1]).turned(tip, turns);
    let vane = pen.shape(&set(VANE), REACH).without(&pen.shape(&set(SLITS), REACH));
    let down = pen.stroke(&set(DOWN), 1.5 * by, REACH);
    let quill = pen.shape(&set(QUILL), REACH);
    let soft = vane.melt(&down, 1.2 * by);
    edge(pen, ink, &soft.clone().or(&quill));
    let (s, o) = (turns * std::f32::consts::TAU).sin_cos();
    let (white, dark) = (white(ink), dusk(ink));
    pen.fill(&soft, 0.0, |p| {
        let d = [(p[0] - tip[0]) / by, (p[1] - tip[1]) / by];
        let (along, side) = (d[0] * o + d[1] * s, d[1] * o - d[0] * s);
        let t = ease(17.0, 29.0, along + side.abs() * 0.5);
        with(mix(mix(white, dark, 0.1 * ease(0.0, 5.0, side)), dark, t), 1.0)
    });
    // A thin shade around the quill, or it is lost where the vane is as light.
    pen.fill(&quill, 0.35 / pen.k, |_| with(ink.ink, 0.35));
    pen.fill(&quill, 0.1, |_| with(ink.accent, 1.0));
}

impl Style for Feather {
    fn body(&self, pen: &mut Pen, ink: &Ink, f: &Field, heart: Spot, r: f32) {
        edge(pen, ink, f);
        let (white, dark) = (white(ink), dusk(ink));
        pen.fill(f, 0.0, |p| with(mix(white, dark, 0.55 * ease(0.35, 1.5, far(p, heart) / r)), 1.0));
    }
    fn bright(&self, pen: &mut Pen, ink: &Ink, f: &Field, heart: Spot, r: f32) {
        edge(pen, ink, f);
        pen.fill(f, 0.0, |p| with(both(ink, p, heart, r), 1.0));
    }
    fn crease(&self, pen: &mut Pen, ink: &Ink, f: &Field) {
        pen.fill(f, 0.0, |_| with(ink.ink, 0.85));
    }
    fn pointer(&self, pen: &mut Pen, ink: &Ink, by: f32) -> Spot {
        feather(pen, ink, [2.7, 2.7], 0.125, by);
        [2.7, 2.7]
    }
    fn beside(&self) -> f32 {
        23.3
    }
    /// The tip has found something: a ring around it.
    fn hand(&self, pen: &mut Pen, ink: &Ink) -> Spot {
        let tip = [7.6, 7.6];
        let ring = pen.stroke(&Path::circle(tip, 4.9), pen.least(1.7), REACH);
        self.bright(pen, ink, &ring, tip, 5.0);
        feather(pen, ink, tip, 0.125, 0.86);
        tip
    }
    /// A line of the accent with a tuft at each end.
    fn text(&self, pen: &mut Pen, ink: &Ink, turns: f32) -> Spot {
        let w = pen.whole(2.0);
        let m = pen.mid(w);
        let c = [m, m];
        let tufts = Path::of(
            "M0 -6.4C-0.4 -8.8 -2 -9.6 -3.9 -9.8M0 -6.4C0.4 -8.8 2 -9.6 3.9 -9.8M0 6.4C-0.4 8.8 -2 9.6 -3.9 9.8M0 6.4C0.4 8.8 2 9.6 3.9 9.8",
        );
        let ends = pen.stroke(&tufts.moved(m, m).turned(c, turns), pen.least(1.5), REACH);
        let stem = pen.stroke(&Path::line([m, m - 7.0], [m, m + 7.0]).turned(c, turns), w, REACH);
        edge(pen, ink, &ends.clone().or(&stem));
        pen.fill(&ends, 0.0, |_| with(white(ink), 1.0));
        pen.fill(&stem, 0.0, |_| with(ink.accent, 1.0));
        c
    }
    /// The heads are vanes with a slit on each side, and the quill runs through.
    fn arrows(&self, pen: &mut Pen, ink: &Ink, ends: &[f32], from: f32, long: f32) -> Spot {
        let w = pen.whole(1.9);
        let m = pen.mid(w);
        let c = [m, m];
        let by = if ends.len() > 2 { 0.64 } else { 1.0 };
        let (mut lines, mut vanes, mut slits) = (Path::default(), Path::default(), Path::default());
        for t in ends {
            let set = |d: &str| Path::of(d).scaled(by, by).moved(m + long + 0.4, m).turned(c, *t);
            lines = lines.and(Path::line([m + from, m], [m + long - 1.6, m]).turned(c, *t));
            vanes = vanes.and(set(
                "M0 0C-1.6 -1.6 -4 -5 -8.6 -5.3C-7.8 -3 -7.4 -1.4 -6.6 0C-7.4 1.4 -7.8 3 -8.6 5.3C-4 5 -1.6 1.6 0 0Z",
            ));
            slits = slits.and(set("M-7.4 -6L-6 -6L-5 -1.6ZM-7.4 6L-6 6L-5 1.6Z"));
        }
        let quill = pen.stroke(&lines, w, REACH);
        let mut vane = pen.shape(&vanes, REACH);
        // The small ones have no room for slits until they are large.
        if by * pen.k > 1.2 {
            vane = vane.without(&pen.shape(&slits, REACH));
        }
        edge(pen, ink, &vane.clone().or(&quill));
        let (white, dark) = (white(ink), dusk(ink));
        pen.fill(&vane, 0.0, |p| with(mix(white, dark, 0.6 * ease(5.0, 12.5, far(p, c))), 1.0));
        pen.fill(&quill, 0.0, |_| with(ink.accent, 1.0));
        c
    }
    fn split(&self, pen: &mut Pen, ink: &Ink, turns: f32) -> Spot {
        let w = pen.whole(2.0);
        let m = pen.mid(w);
        let c = [m, m];
        let at = |t: f32| {
            let (s, o) = (t * std::f32::consts::TAU).sin_cos();
            self.head(pen, [m + 11.6 * o, m + 11.6 * s], t, 0.9)
        };
        let heads = at(turns).or(&at(turns + 0.5));
        self.body(pen, ink, &heads, c, 9.0);
        let bar = pen.stroke(&Path::line([m, m - 9.0], [m, m + 9.0]).turned(c, turns), w, REACH);
        self.bright(pen, ink, &bar, c, 9.0);
        c
    }
    fn not(&self, pen: &mut Pen, ink: &Ink) -> Spot {
        let m = pen.mid(1.0);
        let c = [m, m];
        let d = 5.6;
        let slash = pen.stroke(&Path::line([m - d, m - d], [m + d, m + d]), 3.0, REACH);
        let ring = pen.stroke(&Path::circle(c, 8.2), 3.0, REACH);
        edge(pen, ink, &ring.clone().or(&slash));
        pen.fill(&slash, 0.0, |p| with(both(ink, p, c, 8.0), 1.0));
        pen.fill(&ring, 0.0, |_| with(white(ink), 1.0));
        c
    }
    /// Small feathers in a round, and the accent goes from one to the next.
    fn wait(&self, pen: &mut Pen, ink: &Ink, c: Spot, r: f32, at: f32) {
        // Six divides both 12 and 6 frames, so a frame moves the accent by one feather or half.
        let n = 6.0;
        let (from, to, w) = if r > 6.0 { (3.8, 11.0, 3.3) } else { (2.0, 5.8, 1.7) };
        let one = Path::of(&format!(
            "M{from} 0C{} -{w} {} -{w} {to} 0C{} {w} {} {w} {from} 0Z",
            from + 1.6,
            to - 0.6,
            to - 0.6,
            from + 1.6
        ));
        let all =
            (0..n as usize).fold(Path::default(), |p, i| p.and(one.clone().moved(c[0], c[1]).turned(c, i as f32 / n)));
        let f = pen.shape(&all, REACH);
        edge(pen, ink, &f);
        let white = white(ink);
        pen.fill(&f, 0.0, |p| {
            let turn = (p[1] - c[1]).atan2(p[0] - c[0]) / std::f32::consts::TAU;
            let behind = (at - (turn * n).round() / n).rem_euclid(1.0);
            with(mix(white, ink.accent, ease(0.62, 0.05, behind).max(ease(0.12, 0.0, 1.0 - behind))), 1.0)
        });
    }
    /// A pen, which a feather is after all.
    fn pencil(&self, pen: &mut Pen, ink: &Ink) -> Spot {
        let tip = [4.0, 27.8];
        feather(pen, ink, tip, -0.125, 0.98);
        tip
    }
}
