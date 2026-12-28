//! What the four pointers share: the outline of each shape. A style says how a shape is
//! painted, and replaces a shape where it has a better one.

use super::pen::*;
use super::{Ink, Shape};

/// How large the badge by a pointer is.
pub const ROUND: f32 = 5.2;

/// The hand, drawn on a grid of 64.
const HAND: &str = "M17 7.5C17 1.8 25.6 1.8 25.6 7.5V23.5C27 21.4 32.4 21.6 33 25C35 23.2 39.6 23.8 40.2 27.2C42.6 25.8 47 27 47 31.5V39.5C47 49 41 55 31.5 55C23.6 55 19.6 51.6 15.6 44.8L8.4 33C5.8 28.6 11.4 24.8 14.6 28.6L17 31.4Z";

impl Pen {
    /// The middle of a picture for a line of `w` units: on a pixel for an odd
    /// width, between two for an even one, so that both its edges are sharp.
    pub fn mid(&self, w: f32) -> f32 {
        self.on(16.0, w)
    }
    pub fn on(&self, x: f32, w: f32) -> f32 {
        if (w * self.k).round() as i32 % 2 == 1 { ((x * self.k - 0.5).round() + 0.5) / self.k } else { self.snap(x) }
    }
    /// The odd number of pixels nearest to a width.
    pub fn odd(&self, w: f32) -> f32 {
        (((w * self.k - 1.0) / 2.0).round().max(0.0) * 2.0 + 1.0) / self.k
    }
}

/// Ink or rim, whichever stands out better on a colour.
pub fn on(ink: &Ink, c: Rgb) -> Rgb {
    let light = |c: Rgb| 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
    if light(c) > 0.56 { ink.ink } else { ink.rim }
}
/// The accent running into its companion, from the upper left.
pub fn both(ink: &Ink, p: Spot, c: Spot, r: f32) -> Rgb {
    let t = ((p[0] - c[0]) * 0.55 + (p[1] - c[1]) * 0.83) / r * 0.5 + 0.5;
    mix(ink.accent, ink.companion, t)
}

pub trait Style {
    /// A body of the style: what is chosen glows at `heart`, `r` units wide.
    fn body(&self, pen: &mut Pen, ink: &Ink, f: &Field, heart: Spot, r: f32);
    /// A body in the accent: the hand, a badge, a sign.
    fn bright(&self, pen: &mut Pen, ink: &Ink, f: &Field, heart: Spot, r: f32);
    /// The ordinary pointer. `by` scales it: it is smaller when a badge is beside it.
    fn pointer(&self, pen: &mut Pen, ink: &Ink, by: f32) -> Spot;
    /// The end of a line: a head with its tip at `at`, turned from pointing right.
    fn head(&self, pen: &Pen, at: Spot, turns: f32, by: f32) -> Field {
        let r = 1.1;
        let p = Path::of("M-0.9 0L-5.6 -4.5L-5.6 4.5Z").scaled(by, by).moved(at[0] - 0.4, at[1]);
        pen.shape(&p.turned(at, turns), REACH + r).grown(r)
    }
    /// Where the badge by the pointer sits.
    fn beside(&self) -> f32 {
        22.5
    }
    fn wait(&self, pen: &mut Pen, ink: &Ink, c: Spot, r: f32, at: f32);

    /// A line with a head at each of the places `ends`, in turns about the middle.
    fn arrows(&self, pen: &mut Pen, ink: &Ink, ends: &[f32], from: f32, long: f32) -> Spot {
        let w = pen.whole(2.6);
        let m = pen.mid(w);
        let c = [m, m];
        let mut all: Option<Field> = None;
        // Four heads are smaller, so that there is space between them.
        let by = if ends.len() > 2 { 0.72 } else { 1.0 };
        for t in ends {
            let shaft = pen.stroke(&Path::line([m + from + w / 2.0, m], [m + long - 5.0, m]).turned(c, *t), w, REACH);
            let head = {
                let (s, o) = (t * std::f32::consts::TAU).sin_cos();
                self.head(pen, [m + long * o, m + long * s], *t, by)
            };
            let one = head.melt(&shaft, 1.6);
            all = Some(match all {
                Some(a) => a.melt(&one, 1.2),
                None => one,
            });
        }
        self.body(pen, ink, &all.unwrap(), c, long * 0.8);
        c
    }
    /// Two edges being moved: a bar between two heads.
    fn split(&self, pen: &mut Pen, ink: &Ink, turns: f32) -> Spot {
        let w = pen.whole(2.0);
        let m = pen.mid(w);
        let c = [m, m];
        let bar = pen.stroke(&Path::line([m, m - 9.0], [m, m + 9.0]).turned(c, turns), w, REACH);
        let mut all = bar;
        for t in [turns, turns + 0.5] {
            let (s, o) = (t * std::f32::consts::TAU).sin_cos();
            all = all.or(&self.head(pen, [m + 11.6 * o, m + 11.6 * s], t, 0.9));
        }
        self.body(pen, ink, &all, c, 9.0);
        c
    }
    fn text(&self, pen: &mut Pen, ink: &Ink, turns: f32) -> Spot {
        let w = pen.whole(2.0);
        let m = pen.mid(w);
        let (c, h) = ([m, m], 9.0);
        let stem = Path::line([m, m - h + 1.5], [m, m + h - 1.5]);
        let far = pen.snap(h);
        let ends = Path::line([-3.0, -far], [3.0, -far]).and(Path::line([-3.0, far], [3.0, far]));
        let f = pen
            .stroke(&stem.turned(c, turns), w, 3.5)
            .melt(&pen.stroke(&ends.moved(m, m).turned(c, turns), w, 3.5), 2.0);
        self.body(pen, ink, &f, c, 6.5);
        c
    }
    fn crosshair(&self, pen: &mut Pen, ink: &Ink) -> Spot {
        let w = pen.odd(1.9);
        let m = pen.mid(w);
        let c = [m, m];
        let arm = Path::line([m + 4.6, m], [m + 11.0, m]);
        let all = [0.0, 0.25, 0.5, 0.75].iter().fold(Path::default(), |p, t| p.and(arm.clone().turned(c, *t)));
        let f = pen.stroke(&all, w, 3.5);
        self.body(pen, ink, &f, c, 10.0);
        let dot = pen.stroke(&Path::line(c, c), w.max(1.6), 3.5);
        self.bright(pen, ink, &dot, c, 2.0);
        c
    }
    fn cell(&self, pen: &mut Pen, ink: &Ink) -> Spot {
        let w = pen.whole(4.6);
        let m = pen.mid(w);
        let c = [m, m];
        let half = w / 2.0;
        let r = 0.9;
        let bar = |a: f32, b: f32| Path::of("M-1 -1H1V1H-1Z").scaled(a - r, b - r).moved(m, m);
        let f = pen.shape(&bar(8.4, half), REACH + r).or(&pen.shape(&bar(half, 8.4), REACH + r)).grown(r);
        self.body(pen, ink, &f, c, 8.0);
        c
    }
    /// The open hand and the closed one: four fingers, a thumb, a palm.
    fn hold(&self, pen: &mut Pen, ink: &Ink, closed: bool) -> Spot {
        let w = pen.whole(3.6);
        let left = pen.snap(8.8);
        let tops = if closed { [12.6, 11.4, 11.6, 13.2] } else { [8.4, 6.2, 6.8, 9.4] };
        let x = |i: usize| left + w * (i as f32 + 0.5);
        let mut fingers = Path::default();
        for (i, top) in tops.iter().enumerate() {
            fingers = fingers.and(Path::line([x(i), top + w / 2.0], [x(i), 18.0]));
        }
        let right = left + 4.0 * w;
        let palm =
            Path::of(&format!("M{left} 15.5H{right}V19.4C{right} 24.2 20.8 26.8 17 26.8C13 26.8 11.4 24.8 {left} 21Z"));
        let thumb = if closed { Path::of("M10.2 21.4L7.9 18.2") } else { Path::of("M10.6 22.4L6.2 17.2") };
        let f = pen.stroke(&fingers, w, REACH).or(&pen.shape(&palm, REACH)).melt(&pen.stroke(&thumb, 3.4, REACH), 1.4);
        let c = [16.0, 17.0];
        self.bright(pen, ink, &f, c, 10.0);
        let line = pen.whole(0.9);
        let between = (1..4).fold(Path::default(), |p, i| {
            let top = tops[i - 1].max(tops[i]) + 0.6;
            let at = pen.on(left + w * i as f32, line);
            p.and(Path::line([at, top], [at, if closed { 17.6 } else { 17.0 }]))
        });
        let g = pen.stroke(&between, line, 0.5);
        self.crease(pen, ink, &g);
        c
    }
    fn hand(&self, pen: &mut Pen, ink: &Ink) -> Spot {
        // The finger stands on whole pixels: its left edge, then its width.
        let s = pen.whole(3.7) / 8.6;
        let x = pen.snap(12.0) - 17.0 * s;
        let y = pen.snap(3.2) - 3.2 * s;
        let f = pen.shape(&Path::of(HAND).scaled(s, s).moved(x, y), REACH);
        self.bright(pen, ink, &f, [x + 28.0 * s, y + 30.0 * s], 26.0 * s);
        let line = pen.whole(0.9);
        let cut = |a: f32, from: f32, to: f32| {
            let at = pen.on(x + a * s, line);
            Path::line([at, y + from * s], [at, y + to * s])
        };
        let g = pen.stroke(&cut(25.4, 25.0, 31.5).and(cut(33.0, 26.8, 32.5)).and(cut(40.2, 29.0, 33.5)), line, 0.5);
        self.crease(pen, ink, &g);
        [x + 21.3 * s, y + 4.0 * s]
    }
    /// The lines between the fingers.
    fn crease(&self, pen: &mut Pen, ink: &Ink, f: &Field) {
        pen.fill(f, 0.0, |_| with(ink.rim, 0.8));
    }
    /// The round sign by the pointer, and what is on it.
    fn badge(&self, pen: &mut Pen, ink: &Ink, sign: &Path, w: f32) -> Spot {
        let hot = self.pointer(pen, ink, 1.0);
        let w = pen.whole(w);
        let c = [pen.on(self.beside(), w); 2];
        let f = pen.shape(&Path::circle(c, ROUND), REACH);
        self.bright(pen, ink, &f, c, ROUND);
        let g = pen.stroke(&sign.clone().moved(c[0], c[1]), w, 0.5);
        let colour = on(ink, mix(ink.accent, ink.companion, 0.4));
        pen.fill(&g, 0.0, |_| with(colour, 1.0));
        hot
    }
    fn menu(&self, pen: &mut Pen, ink: &Ink) -> Spot {
        let hot = self.pointer(pen, ink, 1.0);
        let x = pen.snap(self.beside() - 5.5);
        let y = x;
        let (w, h) = (pen.whole(10.0), pen.whole(11.0));
        let r = 1.6;
        let f = pen
            .shape(&Path::of("M0 0H1V1H0Z").scaled(w - 2.0 * r, h - 2.0 * r).moved(x + r, y + r), REACH + r)
            .grown(r);
        self.bright(pen, ink, &f, [x + w / 2.0, y + h / 2.0], 6.0);
        let line = pen.whole(1.2);
        let colour = on(ink, mix(ink.accent, ink.companion, 0.4));
        let all = [0.25, 0.5, 0.75].iter().fold(Path::default(), |p, t| {
            let at = pen.on(y + h * t, line);
            p.and(Path::line([x + 2.6, at], [x + w - 2.6, at]))
        });
        let g = pen.stroke(&all, line, 0.5);
        pen.fill(&g, 0.0, |_| with(colour, 1.0));
        hot
    }
    fn not(&self, pen: &mut Pen, ink: &Ink) -> Spot {
        let m = pen.mid(1.0);
        let c = [m, m];
        let (r, w) = (8.2, 3.2);
        let d = r * 0.6;
        let f = pen
            .stroke(&Path::circle(c, r), w, REACH)
            .melt(&pen.stroke(&Path::line([m - d, m - d], [m + d, m + d]), w, REACH), 1.4);
        self.bright(pen, ink, &f, c, 10.0);
        c
    }
    fn zoom(&self, pen: &mut Pen, ink: &Ink, more: bool) -> Spot {
        let sign = pen.whole(1.9);
        let m = pen.on(13.6, sign);
        let c = [m, m];
        let handle = pen.stroke(&Path::line([m + 7.0, m + 7.0], [m + 12.2, m + 12.2]), 3.8, REACH);
        self.bright(pen, ink, &handle, [m + 9.0, m + 9.0], 6.0);
        let lens = pen.shape(&Path::circle(c, 7.0), REACH);
        pen.fill(&lens, 0.0, |p| {
            with(mix(ink.rim, ink.accent, 0.12), 0.72 + 0.2 * ease(6.0, -6.0, p[0] + p[1] - 2.0 * m))
        });
        let ring = pen.stroke(&Path::circle(c, 8.0), 2.4, REACH);
        self.body(pen, ink, &ring, [m + 5.7, m + 5.7], 10.0);
        let mut p = Path::line([m - 3.2, m], [m + 3.2, m]);
        if more {
            p = p.and(Path::line([m, m - 3.2], [m, m + 3.2]));
        }
        let f = pen.stroke(&p, sign, 0.5);
        pen.fill(&f, 0.0, |_| with(ink.ink, 1.0));
        c
    }
    fn lone(&self, pen: &mut Pen, ink: &Ink, turns: f32) -> Spot {
        let c = self.arrows(pen, ink, &[turns], -8.0, 10.0);
        let (s, o) = (turns * std::f32::consts::TAU).sin_cos();
        [c[0] + 9.6 * o, c[1] + 9.6 * s]
    }
    fn pencil(&self, pen: &mut Pen, ink: &Ink) -> Spot {
        let tip = [4.2, 27.4];
        let p = Path::of("M0.6 0L5.4 -2.1H22.4C24 -2.1 24.8 -1.2 24.8 0C24.8 1.2 24 2.1 22.4 2.1H5.4Z")
            .moved(tip[0], tip[1])
            .turned(tip, -0.125);
        let f = pen.shape(&p, REACH + 0.3).grown(0.3);
        self.body(pen, ink, &f, [tip[0] + 14.0, tip[1] - 14.0], 7.0);
        tip
    }
    fn pirate(&self, pen: &mut Pen, ink: &Ink) -> Spot {
        let m = pen.mid(1.0);
        let c = [m, m];
        let p =
            Path::line([m - 6.6, m - 6.6], [m + 6.6, m + 6.6]).and(Path::line([m - 6.6, m + 6.6], [m + 6.6, m - 6.6]));
        let f = pen.stroke(&p, 4.2, REACH);
        self.body(pen, ink, &f, c, 8.0);
        c
    }

    /// Draws what is the same in every frame, and sets the hot spot.
    fn still(&self, shape: Shape, pen: &mut Pen, ink: &Ink) {
        if shape == Shape::Progress {
            pen.hot = self.pointer(pen, ink, 1.0);
        }
    }
    fn draw(&self, shape: Shape, pen: &mut Pen, ink: &Ink, at: f32) -> Spot {
        match shape {
            Shape::Default => self.pointer(pen, ink, 1.0),
            Shape::Pointer => self.hand(pen, ink),
            Shape::Text => self.text(pen, ink, 0.0),
            Shape::VerticalText => self.text(pen, ink, 0.25),
            Shape::Wait => {
                let m = pen.mid(2.0);
                self.wait(pen, ink, [m, m], 8.4, at);
                [m, m]
            }
            Shape::Progress => {
                // `still` has drawn the pointer already.
                let hot = pen.hot;
                self.wait(pen, ink, [self.beside(); 2], 4.6, at);
                hot
            }
            Shape::Crosshair => self.crosshair(pen, ink),
            Shape::Move => self.arrows(pen, ink, &[0.0, 0.25, 0.5, 0.75], 0.0, 12.0),
            Shape::Grab => self.hold(pen, ink, false),
            Shape::Grabbing => self.hold(pen, ink, true),
            Shape::EwResize => self.arrows(pen, ink, &[0.0, 0.5], 0.0, 11.4),
            Shape::NsResize => self.arrows(pen, ink, &[0.25, 0.75], 0.0, 11.4),
            Shape::NwseResize => self.arrows(pen, ink, &[0.125, 0.625], 0.0, 11.4),
            Shape::NeswResize => self.arrows(pen, ink, &[0.375, 0.875], 0.0, 11.4),
            Shape::ColResize => self.split(pen, ink, 0.0),
            Shape::RowResize => self.split(pen, ink, 0.25),
            Shape::NotAllowed => self.not(pen, ink),
            Shape::NoDrop => self.badge(pen, ink, &Path::of("M-2 -2L2 2M-2 2L2 -2"), 1.7),
            Shape::Copy => self.badge(pen, ink, &Path::of("M-2.6 0H2.6M0 -2.6V2.6"), 1.9),
            Shape::Alias => self.badge(pen, ink, &Path::of("M-2.4 2.4L2.2 -2.2M-1.6 -2.4H2.4V1.6"), 1.45),
            Shape::Help => self.badge(
                pen,
                ink,
                &Path::of("M-1.8 -1.5C-1.8 -3.7 1.8 -3.7 1.8 -1.5C1.8 0 0 -0.1 0 1.1M0 3.1V3.2"),
                1.5,
            ),
            Shape::ContextMenu => self.menu(pen, ink),
            Shape::Cell => self.cell(pen, ink),
            Shape::ZoomIn => self.zoom(pen, ink, true),
            Shape::ZoomOut => self.zoom(pen, ink, false),
            Shape::UpArrow => self.lone(pen, ink, 0.75),
            Shape::DownArrow => self.lone(pen, ink, 0.25),
            Shape::LeftArrow => self.lone(pen, ink, 0.5),
            Shape::RightArrow => self.lone(pen, ink, 0.0),
            Shape::RightPtr => {
                let mut other = Pen::new_like(pen);
                let hot = self.pointer(&mut other, ink, 1.0);
                pen.mirror(&other);
                [pen.side as f32 / pen.k - hot[0], hot[1]]
            }
            Shape::Pencil => self.pencil(pen, ink),
            Shape::Pirate => self.pirate(pen, ink),
        }
    }
}
