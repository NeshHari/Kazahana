//! The figures as distances: for every point, how far it is to the figure's edge, more than 0
//! inside. An edge drawn from distances is sharp at every size, so one table serves every window,
//! and two figures can be blended like two liquids. A table is made once for each font.
//!
//! Lengths are in heights of the tallest figure, so a figure is 1 high at most.
use cosmic_text::fontdb::{Database, Family, Query, Weight};
use swash::{
    FontRef, Setting, Tag,
    scale::ScaleContext,
    shape::ShapeContext,
    zeno::{Command, PathData},
};
use utakata_face::look::Look;

/// Points of a table for one height. Between them distances are straight lines for the eye: on a
/// figure of 1000 pixels the error at its roundest place is a tenth of one.
const FINE: f32 = 208.0;
/// What a table has around the figure, for the liquid to swell into.
pub const ROOM: f32 = 0.14;
/// How far the softened copy of a figure is smoothed.
const SOFT: f32 = 0.055;
/// How far the liquid itself is smoothed in the middle of its way: no notch and no hair stays in it.
const THICK: f32 = 0.035;
/// How much of the liquid a figure keeps at rest: gaps and notches narrower than twice this are filled, and
/// then every corner is as round as a ball of this size. Fonts drawn of strokes show their seams without it.
const FILL: f32 = 0.028;
const ROUND: f32 = 0.034;
/// Then the edge is smoothed over this length, so that no knob stays where strokes met.
const EVEN: f32 = 0.04;
/// Holes and bridges thinner than twice this are not left while a figure changes.
const BRIDGE: f32 = 0.03;
/// What one step of a stored number is worth.
const UNIT: f32 = 1.0 / 16384.0;
/// Only every so manieth point is counted when the volume is compared.
const COARSE: usize = 5;

type Point = [f32; 2];

/// One figure: its distances, and the same smoothed, in which every corner is round.
struct Figure {
    sharp: Vec<i16>,
    soft: Vec<i16>,
    /// How many of the counted points are inside.
    volume: usize,
}

/// The ten figures of one font.
pub struct Shapes {
    figures: Vec<Figure>,
    /// Points across and down.
    pub nx: usize,
    pub ny: usize,
    /// The width of the widest figure. Each stands in the middle of a cell of this width.
    pub wide: f32,
    /// How thick its strokes are, which the drops between the figures go by.
    pub thick: f32,
}

/// The distances of a figure in one moment, as wide and high as the tables.
#[derive(Clone, Default)]
pub struct Field(pub Vec<f32>);

/// Which font, and what of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Want {
    pub names: [String; 2],
    pub weight: u16,
    pub axes: Vec<([u8; 4], f32)>,
}
impl Want {
    pub fn of(look: &Look) -> Want {
        Want {
            names: [look.clock.clone(), look.figures.clone()],
            weight: look.clock_weight,
            axes: look.clock_axes.clone(),
        }
    }
}

impl Shapes {
    /// Reads the font from the system. It takes a tenth of a second, so the window does it beside its work.
    pub fn find(want: &Want) -> Result<Shapes, String> {
        let mut all = Database::new();
        all.load_system_fonts();
        let id = all
            .query(&Query {
                families: &[Family::Name(&want.names[0]), Family::Name(&want.names[1]), Family::SansSerif],
                weight: Weight(want.weight),
                ..Query::default()
            })
            .ok_or_else(|| format!("neither {} nor {} is installed", want.names[0], want.names[1]))?;
        all.with_face_data(id, |data, index| Shapes::new(data, index as usize, want))
            .flatten()
            .ok_or_else(|| format!("the figures of {} cannot be read", want.names[0]))
    }

    fn new(data: &[u8], index: usize, want: &Want) -> Option<Shapes> {
        let font = FontRef::from_index(data, index)?;
        let has = |tag: Tag| font.variations().any(|v| v.tag() == tag);
        let axes: Vec<Setting<f32>> = [(*b"wght", want.weight as f32)]
            .iter()
            .chain(&want.axes)
            .map(|(tag, value)| Setting { tag: Tag::from_be_bytes(*tag), value: *value })
            .filter(|a| has(a.tag))
            .collect();
        // Figures that all stand on the line, for a font whose own go up and down.
        let mut shaping = ShapeContext::new();
        let mut shaper = shaping.builder(font).variations(axes.iter().copied()).features(&[("lnum", 1)]).build();
        shaper.add_str("0123456789");
        let mut ids = vec![];
        shaper.shape_with(|c| ids.extend(c.glyphs.iter().map(|g| g.id)));
        if ids.len() != 10 {
            return None;
        }
        let mut scaling = ScaleContext::new();
        let mut scaler = scaling.builder(font).size(1000.0).hint(false).variations(axes.iter().copied()).build();
        let lines: Vec<Vec<[Point; 2]>> = ids
            .into_iter()
            .map(|id| Some(outline(scaler.scale_outline(id)?.path().commands())))
            .collect::<Option<_>>()?;
        Shapes::from_lines(lines)
    }

    fn from_lines(mut lines: Vec<Vec<[Point; 2]>>) -> Option<Shapes> {
        let around = |l: &[[Point; 2]]| {
            l.iter().flatten().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| {
                [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]
            })
        };
        let boxes: Vec<_> = lines.iter().map(|l| around(l)).collect();
        let (top, foot) = boxes.iter().fold((f32::MAX, f32::MIN), |b, x| (b.0.min(x[1]), b.1.max(x[3])));
        let high = foot - top;
        if lines.iter().any(Vec::is_empty) || high <= 0.0 {
            return None;
        }
        let wide = boxes.iter().map(|b| (b[2] - b[0]) / high).fold(0.0, f32::max);
        // The middle of its ink is the middle of its cell. A font's own 1 stands to one side.
        for (l, b) in lines.iter_mut().zip(&boxes) {
            for p in l.iter_mut().flatten() {
                *p = [(p[0] - (b[0] + b[2]) / 2.0) / high, (p[1] - (top + foot) / 2.0) / high];
            }
        }
        let (nx, ny) = (points(wide + 2.0 * ROOM), points(1.0 + 2.0 * ROOM));
        let figures: Vec<Figure> = std::thread::scope(|s| {
            let all: Vec<_> = lines.iter().map(|l| s.spawn(move || Figure::new(&pieces(l), nx, ny))).collect();
            all.into_iter().map(|f| f.join().ok()).collect::<Option<_>>()
        })?;
        // The 1 is little more than one stroke, and twice the way to its middle is how thick that is.
        let deep = figures[1].sharp.iter().max().copied().unwrap_or(0);
        Some(Shapes { figures, nx, ny, wide, thick: deep as f32 * UNIT * 2.0 })
    }

    /// Where a point of the cell lies in the table, for a place in heights from the cell's middle.
    pub fn at(&self, x: f32, y: f32) -> (f32, f32) {
        (x * FINE + (self.nx - 1) as f32 / 2.0, y * FINE + (self.ny - 1) as f32 / 2.0)
    }
    pub const FINE: f32 = FINE;
    /// Half the size of a table, in heights.
    pub fn half(&self) -> (f32, f32) {
        ((self.nx - 1) as f32 / 2.0 / FINE, (self.ny - 1) as f32 / 2.0 / FINE)
    }

    /// A figure at rest.
    pub fn still(&self, figure: usize, into: &mut Field) {
        into.0.clear();
        into.0.extend(self.figures[figure].sharp.iter().map(|d| *d as f32 * UNIT));
    }

    /// A figure on its way into the next, from 0 to 1 and a little beyond while it settles.
    ///
    /// Halfway between two distances lies a shape between the two figures, but a poor one: where they
    /// do not overlap it is thin or torn. Three things make a thick liquid of it. It runs from the top
    /// down, so the new figure pours into the old. On the way its corners are round, as in the
    /// softened tables. And its volume stays: it swells until it holds as much as the figures do.
    pub fn melt(&self, from: From, to: usize, way: f32, into: &mut Field) {
        let b = &self.figures[to];
        let (nx, ny) = (self.nx, self.ny);
        into.0.clear();
        into.0.reserve(nx * ny);
        for y in 0..ny {
            let down = y as f32 / (ny - 1) as f32;
            let k = (way * (1.0 + LEAD) - LEAD * down).clamp(0.0, if way > 1.0 { way } else { 1.0 });
            let s = (4.0 * k * (1.0 - k)).clamp(0.0, 1.0).sqrt() * UNIT;
            let r = UNIT - s;
            let row = y * nx..(y + 1) * nx;
            let new = b.sharp[row.clone()].iter().zip(&b.soft[row.clone()]);
            match from {
                From::Figure(a) => {
                    let a = &self.figures[a];
                    let old = a.sharp[row.clone()].iter().zip(&a.soft[row]);
                    into.0.extend(old.zip(new).map(|((a, sa), (b, sb))| {
                        (*a as f32 * r + *sa as f32 * s) * (1.0 - k) + (*b as f32 * r + *sb as f32 * s) * k
                    }));
                }
                From::Field(a) => {
                    into.0.extend(
                        a.0[row]
                            .iter()
                            .zip(new)
                            .map(|(a, (b, sb))| a * (1.0 - k) + (*b as f32 * r + *sb as f32 * s) * k),
                    );
                }
            }
        }
        let held = match from {
            From::Figure(a) => self.figures[a].volume,
            From::Field(a) => count(&a.0, nx),
        };
        let part = way.clamp(0.0, 1.0);
        // Whole in the middle of the way, and nothing at its ends, where the figures are as they rest.
        let amid = (std::f32::consts::PI * part).sin().max(0.0).sqrt();
        smooth(&mut into.0, nx, ny, amid);
        let want = (held as f32 + (b.volume as f32 - held as f32) * part) as usize;
        let mut some: Vec<f32> = counted(&into.0, nx).collect();
        if want == 0 || want >= some.len() {
            return;
        }
        let (_, edge, _) = some.select_nth_unstable_by(want, |a, b| b.total_cmp(a));
        let swell = -*edge * amid;
        into.0.iter_mut().for_each(|d| *d += swell);
    }
}

/// How far the top is ahead of the foot while a figure changes, as a share of the way.
const LEAD: f32 = 0.55;

/// What a figure melts from: another figure, or the liquid it was when it was asked to change again.
#[derive(Clone, Copy)]
pub enum From<'a> {
    Figure(usize),
    Field(&'a Field),
}

fn points(length: f32) -> usize {
    (length * FINE).ceil() as usize + 1
}
fn counted(all: &[f32], nx: usize) -> impl Iterator<Item = f32> + '_ {
    all.chunks_exact(nx).step_by(COARSE).flat_map(|r| r.iter().step_by(COARSE).copied())
}
fn count(all: &[f32], nx: usize) -> usize {
    counted(all, nx).filter(|d| *d > 0.0).count()
}

impl Figure {
    fn new(lines: &[[Point; 2]], nx: usize, ny: usize) -> Figure {
        let mut drawn = distances(lines, nx, ny);
        for y in 0..ny {
            let at = place(0, y, nx, ny)[1];
            let mut cuts = crossings(lines, at);
            cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
            let (mut round, mut i) = (0, 0);
            for x in 0..nx {
                while i < cuts.len() && cuts[i].0 <= place(x, y, nx, ny)[0] {
                    round += cuts[i].1;
                    i += 1;
                }
                if round == 0 {
                    drawn[y * nx + x] *= -1.0;
                }
            }
        }
        // Grown, what is narrow closes. Shrunk by more than that, corners go. Grown again, they come back round.
        let grown = grow(&drawn, FILL, nx, ny);
        let mut round = grow(&grow(&grown, -FILL - ROUND, nx, ny), ROUND, nx, ny);
        let by = (EVEN * FINE).round() as usize;
        (0..3).for_each(|_| mean(&mut round, nx, ny, by));
        let far = grow(&round, 0.0, nx, ny);
        let volume = count(&far, nx);
        let mut soft = far.clone();
        // Three plain means in a row are as good as a bell curve.
        let by = (SOFT * FINE).round() as usize;
        for _ in 0..3 {
            mean(&mut soft, nx, ny, by);
        }
        let kept = |d: Vec<f32>| d.into_iter().map(|d| (d / UNIT).round().clamp(-32767.0, 32767.0) as i16).collect();
        Figure { sharp: kept(far), soft: kept(soft), volume }
    }
}

/// Where a point of a table lies, in heights from its middle.
fn place(x: usize, y: usize, nx: usize, ny: usize) -> Point {
    [(x as f32 - (nx - 1) as f32 / 2.0) / FINE, (y as f32 - (ny - 1) as f32 / 2.0) / FINE]
}
/// How far every point of a table is from the nearest of these lines.
fn distances(lines: &[[Point; 2]], nx: usize, ny: usize) -> Vec<f32> {
    // Only the lines near a block of points can be the nearest to one of them.
    const BLOCK: usize = 8;
    let mut far = vec![0.0f32; nx * ny];
    let (mut from, mut near) = (vec![], vec![]);
    for by in (0..ny).step_by(BLOCK) {
        for bx in (0..nx).step_by(BLOCK) {
            let middle = place(bx + BLOCK / 2, by + BLOCK / 2, nx, ny);
            let reach = BLOCK as f32 * std::f32::consts::SQRT_2 / FINE;
            from.clear();
            from.extend(lines.iter().map(|l| apart(middle, l)));
            let least = from.iter().copied().fold(f32::MAX, f32::min).sqrt() + reach;
            near.clear();
            near.extend(lines.iter().zip(&from).filter(|(_, d)| **d <= least * least).map(|(l, _)| *l));
            for y in by..(by + BLOCK).min(ny) {
                for x in bx..(bx + BLOCK).min(nx) {
                    let p = place(x, y, nx, ny);
                    far[y * nx + x] = near.iter().map(|l| apart(p, l)).fold(f32::MAX, f32::min).sqrt();
                }
            }
        }
    }
    far
}
/// The distances of the shape that is larger by this much all round, or smaller if it is less than 0. They are
/// measured anew: just adding a number moves the edge, but beyond a corner it is no distance any more.
fn grow(all: &[f32], by: f32, nx: usize, ny: usize) -> Vec<f32> {
    let mut out = distances(&edge(all, -by, nx, ny), nx, ny);
    out.iter_mut().zip(all).filter(|(_, d)| **d <= -by).for_each(|(o, _)| *o *= -1.0);
    out
}
/// The line through a table along which it has this value.
fn edge(all: &[f32], level: f32, nx: usize, ny: usize) -> Vec<[Point; 2]> {
    let mut out = vec![];
    for y in 0..ny - 1 {
        for x in 0..nx - 1 {
            // Once around the square between four points.
            let corners = [(x, y), (x + 1, y), (x + 1, y + 1), (x, y + 1)];
            let d = corners.map(|(x, y)| all[y * nx + x] - level);
            let cut = |i: usize| {
                let (j, a) = ((i + 1) % 4, corners[i]);
                let (p, q) = (place(a.0, a.1, nx, ny), place(corners[j].0, corners[j].1, nx, ny));
                let t = d[i] / (d[i] - d[j]);
                [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]
            };
            let sides: Vec<usize> = (0..4).filter(|i| (d[*i] > 0.0) != (d[(*i + 1) % 4] > 0.0)).collect();
            match sides[..] {
                [a, b] => out.push([cut(a), cut(b)]),
                // Two corners across from each other are inside. Its middle says whether they are joined.
                [_, _, _, _] => {
                    let joined = d.iter().sum::<f32>() > 0.0;
                    let first = if joined == (d[0] > 0.0) { 0 } else { 3 };
                    out.push([cut(first), cut((first + 1) % 4)]);
                    out.push([cut((first + 2) % 4), cut((first + 3) % 4)]);
                }
                _ => {}
            }
        }
    }
    out
}

/// The square of the distance from a point to a line.
fn apart(p: Point, [a, b]: &[Point; 2]) -> f32 {
    let (d, q) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
    let long = d[0] * d[0] + d[1] * d[1];
    let t = if long > 0.0 { ((q[0] * d[0] + q[1] * d[1]) / long).clamp(0.0, 1.0) } else { 0.0 };
    (q[0] - d[0] * t).powi(2) + (q[1] - d[1] * t).powi(2)
}
/// Where the outline crosses a height, and which way round it goes there.
fn crossings(lines: &[[Point; 2]], y: f32) -> Vec<(f32, i32)> {
    lines
        .iter()
        .filter(|[a, b]| (a[1] <= y) != (b[1] <= y))
        .map(|[a, b]| (a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]), if a[1] <= y { 1 } else { -1 }))
        .collect()
}
/// The mean of each point and its neighbours, `by` to every side, across and then down.
fn mean(all: &mut [f32], nx: usize, ny: usize, by: usize) {
    let part = 1.0 / (2 * by + 1) as f32;
    let mut line = vec![0.0; nx];
    for row in all.chunks_exact_mut(nx) {
        line.copy_from_slice(row);
        let get = |i: usize| line[i.saturating_sub(by).min(nx - 1)];
        let mut sum: f32 = (0..=2 * by).map(get).sum();
        for (x, p) in row.iter_mut().enumerate() {
            *p = sum * part;
            sum += get(x + 2 * by + 1) - get(x);
        }
    }
    // Down, a whole row at a time, which is much faster than column by column.
    let old = all.to_vec();
    let row = |i: usize| &old[i.saturating_sub(by).min(ny - 1) * nx..][..nx];
    let mut sums = vec![0.0; nx];
    (0..=2 * by).for_each(|i| sums.iter_mut().zip(row(i)).for_each(|(s, v)| *s += v));
    for (y, out) in all.chunks_exact_mut(nx).enumerate() {
        let (come, gone) = (row(y + 2 * by + 1), row(y));
        for x in 0..nx {
            out[x] = sums[x] * part;
            sums[x] += come[x] - gone[x];
        }
    }
}

/// The largest of each point and its neighbours, or the smallest. One after the other closes what is thin.
fn most(all: &mut [f32], nx: usize, ny: usize, by: usize, of: fn(f32, f32) -> f32) {
    let old = all.to_vec();
    for (y, out) in all.chunks_exact_mut(nx).enumerate() {
        for i in y.saturating_sub(by)..(y + by + 1).min(ny) {
            out.iter_mut().zip(&old[i * nx..][..nx]).for_each(|(a, b)| *a = of(*a, *b));
        }
    }
    let mut line = vec![0.0; nx];
    for row in all.chunks_exact_mut(nx) {
        line.copy_from_slice(row);
        for i in 1..=by {
            row[i..].iter_mut().zip(&line).for_each(|(a, b)| *a = of(*a, *b));
            row.iter_mut().zip(&line[i..]).for_each(|(a, b)| *a = of(*a, *b));
        }
    }
}

/// Goes part of the way to a copy without thin places, and smoothed. Every second point is enough for one, at a quarter of the work.
fn smooth(all: &mut [f32], nx: usize, ny: usize, part: f32) {
    let (mx, my) = (nx / 2 + 1, ny / 2 + 1);
    let mut few = Vec::with_capacity(mx * my);
    for y in 0..my {
        let row = &all[(2 * y).min(ny - 1) * nx..][..nx];
        few.extend((0..mx).map(|x| row[(2 * x).min(nx - 1)]));
    }
    let by = (BRIDGE * FINE / 2.0).round() as usize;
    most(&mut few, mx, my, by, f32::max);
    most(&mut few, mx, my, by, f32::min);
    let by = (THICK * FINE / 2.0).round() as usize;
    (0..2).for_each(|_| mean(&mut few, mx, my, by));
    for (y, row) in all.chunks_exact_mut(nx).enumerate() {
        let (a, b) = (&few[y / 2 * mx..][..mx], &few[y.div_ceil(2) * mx..][..mx]);
        for (x, d) in row.iter_mut().enumerate() {
            let (i, j) = (x / 2, x.div_ceil(2));
            *d += ((a[i] + a[j] + b[i] + b[j]) / 4.0 - *d) * part;
        }
    }
}

/// An outline as short straight lines, with y down.
fn outline(all: impl Iterator<Item = Command>) -> Vec<[Point; 2]> {
    const STEPS: usize = 14;
    let (mut out, mut at, mut start): (Vec<[Point; 2]>, Point, Point) = (vec![], [0.0; 2], [0.0; 2]);
    let mut to = |at: &mut Point, p: Point| {
        if *at != p {
            out.push([*at, p]);
        }
        *at = p;
    };
    let mix = |a: Point, b: Point, t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
    for c in all {
        match c {
            Command::MoveTo(p) => {
                to(&mut at, start);
                (at, start) = ([p.x, -p.y], [p.x, -p.y]);
            }
            Command::LineTo(p) => to(&mut at, [p.x, -p.y]),
            Command::QuadTo(c, p) => {
                let (a, c, p) = (at, [c.x, -c.y], [p.x, -p.y]);
                (1..=STEPS).for_each(|i| {
                    let t = i as f32 / STEPS as f32;
                    to(&mut at, mix(mix(a, c, t), mix(c, p, t), t));
                });
            }
            Command::CurveTo(c, d, p) => {
                let (a, c, d, p) = (at, [c.x, -c.y], [d.x, -d.y], [p.x, -p.y]);
                (1..=STEPS).for_each(|i| {
                    let t = i as f32 / STEPS as f32;
                    let m = mix(c, d, t);
                    to(&mut at, mix(mix(mix(a, c, t), m, t), mix(m, mix(d, p, t), t), t));
                });
            }
            Command::Close => to(&mut at, start),
        }
    }
    to(&mut at, start);
    out
}

/// The outline in small pieces, without those that lie inside: the strokes of a variable font are
/// drawn one over the other, and there is no edge where they overlap.
fn pieces(lines: &[[Point; 2]]) -> Vec<[Point; 2]> {
    const LONG: f32 = 0.02;
    const BESIDE: f32 = 0.0008;
    let inside = |p: Point| crossings(lines, p[1]).iter().filter(|c| c.0 <= p[0]).map(|c| c.1).sum::<i32>() != 0;
    let mut out = vec![];
    for [a, b] in lines {
        let d = [b[0] - a[0], b[1] - a[1]];
        let long = d[0].hypot(d[1]);
        let n = (long / LONG).ceil().max(1.0);
        for i in 0..n as usize {
            let at = |t: f32| [a[0] + d[0] * t / n, a[1] + d[1] * t / n];
            let (m, aside) = (at(i as f32 + 0.5), [-d[1] / long * BESIDE, d[0] / long * BESIDE]);
            if inside([m[0] + aside[0], m[1] + aside[1]]) != inside([m[0] - aside[0], m[1] - aside[1]]) {
                out.push([at(i as f32), at(i as f32 + 1.0)]);
            }
        }
    }
    out
}

#[cfg(test)]
pub mod tests {
    use super::*;
    /// Ten boxes, of which the 1 is narrow and drawn of two that overlap.
    pub fn boxes(wide: f32) -> Shapes {
        let of = |x0: f32, y0: f32, x1: f32, y1: f32| {
            let p = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
            (0..4).map(|i| [p[i], p[(i + 1) % 4]]).collect::<Vec<_>>()
        };
        let mut all: Vec<_> = (0..10).map(|_| of(10.0, 0.0, 10.0 + 1000.0 * wide, 1000.0)).collect();
        all[1] = [of(0.0, 0.0, 200.0, 700.0), of(0.0, 300.0, 200.0, 1000.0)].concat();
        Shapes::from_lines(all).unwrap()
    }
    #[test]
    fn distances_are_those_of_the_outline() {
        let s = boxes(0.5);
        assert!((s.wide - 0.5).abs() < 1e-3, "{}", s.wide);
        assert!((s.thick - 0.2).abs() < 0.01, "where two strokes overlap there is no edge: {}", s.thick);
        let mut f = Field::default();
        s.still(0, &mut f);
        let at = |x: f32, y: f32| {
            let (x, y) = s.at(x, y);
            f.0[y.round() as usize * s.nx + x.round() as usize]
        };
        for (x, y, d) in [(0.0, 0.0, 0.25), (0.2, 0.0, 0.05), (0.3, 0.0, -0.05), (0.0, 0.45, 0.05), (0.0, -0.6, -0.1)] {
            assert!((at(x, y) - d).abs() < 0.006, "{x}, {y}: {} is not {d}", at(x, y));
        }
    }
    #[test]
    fn it_begins_and_ends_at_rest_and_keeps_its_volume() {
        let s = boxes(0.5);
        let (mut still, mut f) = (Field::default(), Field::default());
        for (way, figure) in [(0.0, 0), (1.0, 1)] {
            s.still(figure, &mut still);
            s.melt(From::Figure(0), 1, way, &mut f);
            assert!(still.0.iter().zip(&f.0).all(|(a, b)| (a - b).abs() < 1e-3), "at {way}");
        }
        s.melt(From::Figure(0), 1, 0.5, &mut f);
        let (held, mean) = (count(&f.0, s.nx), (s.figures[0].volume + s.figures[1].volume) / 2);
        assert!(held.abs_diff(mean) * 20 < mean, "{held} is not near {mean}");
    }
}
