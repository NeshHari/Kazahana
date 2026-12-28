//! Draws the small pictures. A shape is stored as the distance to its edge at each pixel
//! (a signed distance field). The body, the rim, the shadow and the inner light all come
//! from that one field, with soft edges.
//!
//! Lengths are in units: a pointer is 24 of them, and the picture 32, to leave room for a
//! shadow and a badge.

pub type Rgb = [f32; 3];
pub type Spot = [f32; 2];

/// How far the rim and the shadow reach beyond a body, and so how far the distance has to be known.
pub const REACH: f32 = 3.6;

/// From colour `a` to colour `b`.
pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
pub fn with(c: Rgb, alpha: f32) -> [f32; 4] {
    [c[0], c[1], c[2], alpha]
}
/// From 0 at `a` to 1 at `b`, smoothly.
pub fn ease(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
pub fn far(a: Spot, b: Spot) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Lines, some of them closed.
#[derive(Clone, Default)]
pub struct Path(Vec<(Vec<Spot>, bool)>);

impl Path {
    /// From the path syntax of SVG: M L H V C S Q A Z, absolute and relative.
    pub fn of(d: &str) -> Path {
        let mut all: Vec<(Vec<Spot>, bool)> = vec![];
        let (mut at, mut start, mut hand) = ([0f32; 2], [0f32; 2], None::<Spot>);
        let b = d.as_bytes();
        let (mut i, mut verb) = (0, b'M');
        let number = |i: &mut usize| -> f32 {
            while *i < b.len() && matches!(b[*i], b' ' | b',' | b'\n') {
                *i += 1;
            }
            let from = *i;
            let mut dot = false;
            while *i < b.len() && (b[*i].is_ascii_digit() || (b[*i] == b'-' && *i == from) || (b[*i] == b'.' && !dot)) {
                dot |= b[*i] == b'.';
                *i += 1;
            }
            d[from..*i].parse().unwrap_or_else(|_| panic!("no number at {from} of {d}"))
        };
        loop {
            while i < b.len() && matches!(b[i], b' ' | b',' | b'\n') {
                i += 1;
            }
            let Some(&c) = b.get(i) else { break };
            if c.is_ascii_alphabetic() {
                verb = c;
                i += 1;
            }
            let from = if verb.is_ascii_lowercase() { at } else { [0.0; 2] };
            let spot = |i: &mut usize| [number(i) + from[0], number(i) + from[1]];
            let mut next = None;
            match verb.to_ascii_uppercase() {
                b'M' => {
                    at = spot(&mut i);
                    start = at;
                    all.push((vec![at], false));
                    verb = if verb == b'M' { b'L' } else { b'l' };
                }
                b'Z' => {
                    if let Some(l) = all.last_mut() {
                        l.1 = true;
                    }
                    at = start;
                }
                v => {
                    let line = &mut all.last_mut().expect("a path starts with M").0;
                    match v {
                        b'L' => line.push(spot(&mut i)),
                        b'H' => line.push([number(&mut i) + from[0], at[1]]),
                        b'V' => line.push([at[0], number(&mut i) + from[1]]),
                        b'C' | b'S' => {
                            let p = if v == b'C' {
                                spot(&mut i)
                            } else {
                                hand.map_or(at, |h: Spot| [2.0 * at[0] - h[0], 2.0 * at[1] - h[1]])
                            };
                            let (q, r) = (spot(&mut i), spot(&mut i));
                            bend(line, at, p, q, r);
                            next = Some(q);
                        }
                        b'Q' => {
                            let (q, r) = (spot(&mut i), spot(&mut i));
                            let third = |a: Spot| [a[0] + (q[0] - a[0]) * 2.0 / 3.0, a[1] + (q[1] - a[1]) * 2.0 / 3.0];
                            bend(line, at, third(at), third(r), r);
                        }
                        b'A' => {
                            let (r, _, _) = (number(&mut i), number(&mut i), number(&mut i));
                            let (large, sweep) = (number(&mut i) > 0.5, number(&mut i) > 0.5);
                            let to = [number(&mut i) + from[0], number(&mut i) + from[1]];
                            round(line, at, to, r, large, sweep);
                        }
                        _ => panic!("{} is no part of a path", v as char),
                    }
                    at = *line.last().unwrap();
                }
            }
            hand = next;
        }
        Path(all)
    }
    pub fn circle(c: Spot, r: f32) -> Path {
        Path::arc(c, r, 0.0, 1.0).shut()
    }
    /// Part of a circle. `from` and `to` are in turns: 0 is right, a quarter is down.
    pub fn arc(c: Spot, r: f32, from: f32, to: f32) -> Path {
        let n = ((to - from).abs() * 48.0).ceil().max(2.0) as usize;
        Path(vec![(
            (0..=n)
                .map(|i| {
                    let a = (from + (to - from) * i as f32 / n as f32) * std::f32::consts::TAU;
                    [c[0] + r * a.cos(), c[1] + r * a.sin()]
                })
                .collect(),
            false,
        )])
    }
    pub fn line(a: Spot, b: Spot) -> Path {
        Path(vec![(vec![a, b], false)])
    }
    fn shut(mut self) -> Path {
        self.0.iter_mut().for_each(|l| l.1 = true);
        self
    }
    pub fn and(mut self, other: Path) -> Path {
        self.0.extend(other.0);
        self
    }
    fn each(mut self, f: impl Fn(Spot) -> Spot) -> Path {
        self.0.iter_mut().for_each(|l| l.0.iter_mut().for_each(|p| *p = f(*p)));
        self
    }
    pub fn moved(self, x: f32, y: f32) -> Path {
        self.each(|p| [p[0] + x, p[1] + y])
    }
    pub fn scaled(self, x: f32, y: f32) -> Path {
        self.each(|p| [p[0] * x, p[1] * y])
    }
    /// Bent sideways, more and more from `from` on.
    pub fn bent(self, from: f32, by: f32) -> Path {
        self.each(|p| [p[0], p[1] + by * (p[0] - from).powi(2)])
    }
    /// Turned around a point; 1 is a full turn.
    pub fn turned(self, c: Spot, turns: f32) -> Path {
        let (s, o) = (turns * std::f32::consts::TAU).sin_cos();
        self.each(|p| {
            let d = [p[0] - c[0], p[1] - c[1]];
            [c[0] + d[0] * o - d[1] * s, c[1] + d[0] * s + d[1] * o]
        })
    }
    fn sides(&self) -> impl Iterator<Item = (Spot, Spot)> + '_ {
        self.0.iter().flat_map(|(l, shut)| {
            let last = shut.then(|| (l[l.len() - 1], l[0]));
            l.windows(2).map(|w| (w[0], w[1])).chain(last)
        })
    }
}
fn bend(line: &mut Vec<Spot>, a: Spot, b: Spot, c: Spot, d: Spot) {
    let long = far(a, b) + far(b, c) + far(c, d);
    // Fine enough for the largest size.
    let n = (long.sqrt() * 2.2).ceil().clamp(3.0, 18.0) as usize;
    for i in 1..=n {
        let t = i as f32 / n as f32;
        let u = 1.0 - t;
        let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
        line.push([0, 1].map(|k| w[0] * a[k] + w[1] * b[k] + w[2] * c[k] + w[3] * d[k]));
    }
}
fn round(line: &mut Vec<Spot>, a: Spot, b: Spot, r: f32, large: bool, sweep: bool) {
    let half = [(b[0] - a[0]) / 2.0, (b[1] - a[1]) / 2.0];
    let h = half[0].hypot(half[1]).max(1e-6);
    let r = r.max(h);
    let up = (r * r - h * h).max(0.0).sqrt() / h * if large == sweep { -1.0 } else { 1.0 };
    let c = [a[0] + half[0] - half[1] * up, a[1] + half[1] + half[0] * up];
    let turn = |p: Spot| (p[1] - c[1]).atan2(p[0] - c[0]);
    let (from, mut to) = (turn(a), turn(b));
    let tau = std::f32::consts::TAU;
    if sweep && to < from {
        to += tau
    }
    if !sweep && to > from {
        to -= tau
    }
    let n = ((to - from).abs() / tau * 48.0).ceil().max(2.0) as usize;
    for i in 1..n {
        let t = from + (to - from) * i as f32 / n as f32;
        line.push([c[0] + r * t.cos(), c[1] + r * t.sin()]);
    }
    line.push(b);
}

/// The distance of each pixel from an edge, in units; negative is inside. The box is the
/// part of the picture where the values are known: left, top, right, bottom.
#[derive(Clone)]
pub struct Field(Vec<f32>, Box);
pub type Box = [usize; 4];
pub fn both(a: Box, b: Box) -> Box {
    [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
}

impl Field {
    /// Both of them, as one shape.
    pub fn or(mut self, other: &Field) -> Field {
        self.1 = both(self.1, other.1);
        self.0.iter_mut().zip(&other.0).for_each(|(a, b)| *a = a.min(*b));
        self
    }
    /// Both, melted together like water over `r` units.
    pub fn melt(mut self, other: &Field, r: f32) -> Field {
        self.1 = both(self.1, other.1);
        self.0.iter_mut().zip(&other.0).for_each(|(a, b)| {
            let h = (r - (*a - *b).abs()).max(0.0) / r;
            *a = a.min(*b) - h * h * r / 4.0;
        });
        self
    }
    /// Only where the other is not.
    pub fn without(mut self, other: &Field) -> Field {
        self.0.iter_mut().zip(&other.0).for_each(|(a, b)| *a = a.max(-*b));
        self
    }
    /// Larger all round.
    pub fn grown(mut self, by: f32) -> Field {
        self.0.iter_mut().for_each(|a| *a -= by);
        self
    }
}

/// One picture while it is drawn.
#[derive(Clone)]
pub struct Pen {
    /// Pixels in a unit.
    pub k: f32,
    pub side: usize,
    /// The hot spot, set by `still`.
    pub hot: Spot,
    dots: Vec<[f32; 4]>,
    /// The box that has been drawn on so far.
    used: Box,
}

impl Pen {
    pub fn new(size: u32, side: usize) -> Pen {
        Pen { k: size as f32 / 24.0, side, hot: [0.0; 2], dots: vec![[0.0; 4]; side * side], used: [side, side, 0, 0] }
    }
    /// An empty one of the same size.
    pub fn new_like(other: &Pen) -> Pen {
        Pen {
            hot: [0.0; 2],
            dots: vec![[0.0; 4]; other.side * other.side],
            used: [other.side, other.side, 0, 0],
            ..*other
        }
    }
    /// Another picture, mirrored left to right.
    pub fn mirror(&mut self, other: &Pen) {
        self.used = [0, 0, self.side, self.side];
        for (to, from) in self.dots.chunks_mut(self.side).zip(other.dots.chunks(self.side)) {
            to.iter_mut().zip(from.iter().rev()).for_each(|(a, b)| *a = *b);
        }
    }
    /// The nearest edge between two pixels.
    pub fn snap(&self, x: f32) -> f32 {
        (x * self.k).round() / self.k
    }
    /// A width in whole pixels, at least one.
    pub fn whole(&self, w: f32) -> f32 {
        (w * self.k).round().max(1.0) / self.k
    }
    /// The width itself, but at least one pixel.
    pub fn least(&self, w: f32) -> f32 {
        w.max(1.0 / self.k)
    }

    /// The distance to the lines of a path, known up to `reach` units from them. A field that
    /// is grown afterwards needs that much more reach.
    pub fn near(&self, path: &Path, reach: f32) -> Field {
        let (n, k) = (self.side, self.k);
        let reach = reach + 1.5 / k;
        let mut d = vec![f32::MAX; n * n];
        let mut all = [n, n, 0, 0];
        for (a, b) in path.sides() {
            let clip = |v: f32| (v.max(0.0) as usize).min(n);
            let (x0, x1) = (clip((a[0].min(b[0]) - reach) * k), clip((a[0].max(b[0]) + reach) * k + 1.0));
            let (y0, y1) = (clip((a[1].min(b[1]) - reach) * k), clip((a[1].max(b[1]) + reach) * k + 1.0));
            if x0 >= x1 || y0 >= y1 {
                continue;
            }
            all = both(all, [x0, y0, x1, y1]);
            let way = [b[0] - a[0], b[1] - a[1]];
            let per = 1.0 / (way[0] * way[0] + way[1] * way[1]).max(1e-12);
            for y in y0..y1 {
                let dy = (y as f32 + 0.5) / k - a[1];
                for (x, d) in (x0..x1).zip(&mut d[y * n + x0..y * n + x1]) {
                    let dx = (x as f32 + 0.5) / k - a[0];
                    let t = ((dx * way[0] + dy * way[1]) * per).clamp(0.0, 1.0);
                    let (ex, ey) = (dx - way[0] * t, dy - way[1] * t);
                    *d = d.min(ex * ex + ey * ey);
                }
            }
        }
        for y in all[1]..all[3] {
            d[y * n + all[0]..y * n + all[2]].iter_mut().for_each(|d| *d = d.sqrt());
        }
        Field(d, all)
    }
    /// The shape inside a path.
    pub fn shape(&self, path: &Path, reach: f32) -> Field {
        let mut f = self.near(path, reach);
        let (n, k) = (self.side, self.k);
        let mut cuts: Vec<(f32, i32)> = vec![];
        for y in 0..n {
            let at = (y as f32 + 0.5) / k;
            cuts.clear();
            for (a, b) in path.sides() {
                if (a[1] <= at) != (b[1] <= at) {
                    cuts.push((a[0] + (b[0] - a[0]) * (at - a[1]) / (b[1] - a[1]), if b[1] > a[1] { 1 } else { -1 }));
                }
            }
            cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut wind = 0;
            for i in 0..cuts.len().saturating_sub(1) {
                wind += cuts[i].1;
                if wind != 0 {
                    let edge = |x: f32| ((x * k - 0.5).ceil().max(0.0) as usize).min(n);
                    f.0[y * n + edge(cuts[i].0)..y * n + edge(cuts[i + 1].0).max(edge(cuts[i].0))]
                        .iter_mut()
                        .for_each(|d| *d = -*d);
                }
            }
        }
        f
    }
    /// A line of a width, round at its ends.
    pub fn stroke(&self, path: &Path, width: f32, reach: f32) -> Field {
        self.near(path, width / 2.0 + reach).grown(width / 2.0)
    }

    /// A shape from a distance function, within `r` units of a point.
    pub fn given(&self, c: Spot, r: f32, far: impl Fn(Spot) -> f32) -> Field {
        let (n, k) = (self.side, self.k);
        let to = |v: f32| ((v * k).max(0.0) as usize).min(n);
        let part = [to(c[0] - r), to(c[1] - r), to(c[0] + r) + 1, to(c[1] + r) + 1].map(|v| v.min(n));
        let mut d = vec![f32::MAX; n * n];
        for y in part[1]..part[3] {
            for x in part[0]..part[2] {
                d[y * n + x] = far([(x as f32 + 0.5) / k, (y as f32 + 0.5) / k]);
            }
        }
        Field(d, part)
    }
    /// Light from the upper left on a round body: a line `deep` units inside the edges that
    /// face it. `away` lights the opposite edges instead.
    pub fn wet(&mut self, f: &Field, deep: f32, wide: f32, colour: [f32; 4], away: bool) {
        let n = self.side;
        let k = self.k;
        let d = &f.0;
        let from = if away { -std::f32::consts::FRAC_1_SQRT_2 } else { std::f32::consts::FRAC_1_SQRT_2 };
        self.lay(f.1, |i, _| {
            let (x, y) = (i % n, i / n);
            if d[i] > 0.0 || x == 0 || y == 0 || x + 1 == n || y + 1 == n {
                return [0.0; 4];
            }
            let side = [(d[i + 1] - d[i - 1]) * k / 2.0, (d[i + n] - d[i - n]) * k / 2.0];
            let to = (-(side[0] * 0.8 + side[1] * 1.15) * from).clamp(0.0, 1.0);
            let line = (1.0 - (-d[i] - deep).abs() / (wide * 0.5 + 0.5 / k)).max(0.0);
            [colour[0], colour[1], colour[2], colour[3] * to * to * (line * 2.0).min(1.0)]
        });
    }

    /// Paints the shape, up to `grow` units outside its edge.
    pub fn fill(&mut self, f: &Field, grow: f32, paint: impl Fn(Spot) -> [f32; 4]) {
        let k = self.k;
        self.lay(f.1, |i, at| {
            let cover = (0.5 - (f.0[i] - grow) * k).clamp(0.0, 1.0);
            if cover == 0.0 {
                return [0.0; 4];
            }
            let mut c = paint(at);
            c[3] *= cover;
            c
        });
    }
    /// The same, but `paint` also gets the distance inside the edge; negative is outside.
    pub fn skin(&mut self, f: &Field, grow: f32, paint: impl Fn(Spot, f32) -> [f32; 4]) {
        let k = self.k;
        self.lay(f.1, |i, at| {
            let cover = (0.5 - (f.0[i] - grow) * k).clamp(0.0, 1.0);
            if cover == 0.0 {
                return [0.0; 4];
            }
            let mut c = paint(at, -f.0[i]);
            c[3] *= cover;
            c
        });
    }
    /// Clears what is already drawn inside the shape, down to the share `left`.
    pub fn clear(&mut self, f: &Field, left: f32) {
        for (d, f) in self.dots.iter_mut().zip(&f.0) {
            let keep = 1.0 - (0.5 - f * self.k).clamp(0.0, 1.0) * (1.0 - left);
            *d = d.map(|v| v * keep);
        }
    }
    /// A soft shadow of the shape grown by `grow`, `drop` units below it.
    pub fn shadow(&mut self, f: &Field, grow: f32, drop: f32, blur: f32, dark: f32) {
        let down = (drop * self.k).round() as usize;
        let n = self.side;
        let part = [f.1[0], f.1[1], f.1[2], (f.1[3] + down).min(n)];
        self.lay(part, |i, _| {
            let d = if i >= down * n { f.0[i - down * n] - grow } else { f32::MAX };
            if d >= blur { [0.0; 4] } else { [0.0, 0.0, 0.0, dark * (1.0 - ease(-blur, blur, d))] }
        });
    }
    fn lay(&mut self, part: Box, paint: impl Fn(usize, Spot) -> [f32; 4]) {
        self.used = both(self.used, part);
        let n = self.side;
        let one = 1.0 / self.k;
        for y in part[1]..part[3] {
            for x in part[0]..part[2] {
                let i = y * n + x;
                let c = paint(i, [(x as f32 + 0.5) * one, (y as f32 + 0.5) * one]);
                if c[3] <= 0.0 {
                    continue;
                }
                let d = &mut self.dots[i];
                let left = 1.0 - c[3];
                *d = [
                    c[0] * c[3] + d[0] * left,
                    c[1] * c[3] + d[1] * left,
                    c[2] * c[3] + d[2] * left,
                    c[3] + d[3] * left,
                ];
            }
        }
    }
    /// The pixels as an Xcursor file has them: premultiplied ARGB.
    pub fn done(&self) -> Vec<u32> {
        let byte = |v: f32| (v * 255.0 + 0.5) as u32;
        let mut out = vec![0; self.dots.len()];
        for y in self.used[1]..self.used[3] {
            let line = y * self.side + self.used[0]..y * self.side + self.used[2];
            for (o, d) in out[line.clone()].iter_mut().zip(&self.dots[line]) {
                let a = byte(d[3]).min(255);
                *o = a << 24 | byte(d[0]).min(a) << 16 | byte(d[1]).min(a) << 8 | byte(d[2]).min(a);
            }
        }
        out
    }
    /// The smallest box around every visible pixel of `dots` and the hot spot.
    pub fn seen(&self, dots: &[u32], hot: [usize; 2]) -> Box {
        let mut all = [hot[0], hot[1], hot[0] + 1, hot[1] + 1];
        for y in self.used[1]..self.used[3] {
            let line = &dots[y * self.side + self.used[0]..y * self.side + self.used[2]];
            let shows = |d: &u32| *d >> 24 > 5;
            if let (Some(a), Some(b)) = (line.iter().position(shows), line.iter().rposition(shows)) {
                all = both(all, [self.used[0] + a, y, self.used[0] + b + 1, y + 1]);
            }
        }
        all
    }
}
