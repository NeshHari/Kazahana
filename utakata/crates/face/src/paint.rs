//! Drawing. A frame is a list of simple shapes, each with a place and a tone. It is built
//! anew each time and compared with the last one, and only the differences are painted, on
//! the CPU: README.md of this crate says why.
use crate::look::{Colour, TONES, Tone};
use std::{
    collections::{HashMap, VecDeque},
    hash::{DefaultHasher, Hash, Hasher},
    ops::Range,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }
    pub fn scaled(self, s: f32) -> Rect {
        Rect::new(self.x * s, self.y * s, self.w * s, self.h * s)
    }
    pub fn moved(self, x: f32, y: f32) -> Rect {
        Rect::new(self.x + x, self.y + y, self.w, self.h)
    }
    /// Smaller by this much on every side.
    pub fn within(self, by: f32) -> Rect {
        Rect::new(self.x + by, self.y + by, self.w - 2.0 * by, self.h - 2.0 * by)
    }
    pub fn has(self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
    /// Part of the way to another.
    pub fn towards(self, to: Rect, p: f32) -> Rect {
        Rect::new(
            self.x + (to.x - self.x) * p,
            self.y + (to.y - self.y) * p,
            self.w + (to.w - self.w) * p,
            self.h + (to.h - self.h) * p,
        )
    }
    /// The whole pixels it touches.
    pub fn pixels(self) -> Pixels {
        Pixels {
            x0: self.x.floor() as i32,
            y0: self.y.floor() as i32,
            x1: (self.x + self.w).ceil() as i32,
            y1: (self.y + self.h).ceil() as i32,
        }
    }
}

/// A block of whole pixels. x1 and y1 are just outside it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Pixels {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}
impl Pixels {
    pub const ALL: Pixels = Pixels { x0: i32::MIN / 2, y0: i32::MIN / 2, x1: i32::MAX / 2, y1: i32::MAX / 2 };
    pub fn both(self, o: Pixels) -> Pixels {
        Pixels { x0: self.x0.max(o.x0), y0: self.y0.max(o.y0), x1: self.x1.min(o.x1), y1: self.y1.min(o.y1) }
    }
    pub fn round(self, o: Pixels) -> Pixels {
        if self.empty() {
            return o;
        }
        if o.empty() {
            return self;
        }
        Pixels { x0: self.x0.min(o.x0), y0: self.y0.min(o.y0), x1: self.x1.max(o.x1), y1: self.y1.max(o.y1) }
    }
    pub fn empty(self) -> bool {
        self.x0 >= self.x1 || self.y0 >= self.y1
    }
    pub fn area(self) -> i64 {
        if self.empty() { 0 } else { (self.x1 - self.x0) as i64 * (self.y1 - self.y0) as i64 }
    }
    fn meets(self, o: Pixels) -> bool {
        !self.both(o).empty()
    }
}

/// One rendered letter: how much of each pixel it covers, or its own colours.
#[derive(Debug)]
pub struct Glyph {
    pub left: i32,
    pub top: i32,
    pub w: i32,
    pub h: i32,
    pub data: Vec<u8>,
    pub coloured: bool,
}
#[derive(Clone, Debug)]
pub struct Letter {
    pub x: i32,
    pub y: i32,
    pub glyph: Arc<Glyph>,
    pub tone: Tone,
}
/// Letters placed around one point, the left end of the baseline.
#[derive(Clone, Debug, Default)]
pub struct Set {
    pub letters: Vec<Letter>,
    pub bounds: Pixels,
}
/// A finished picture, with smaller copies, each half the size of the last, for when it is shown small.
#[derive(Debug)]
pub struct Sheet {
    pub sizes: Vec<(i32, i32, Vec<u32>)>,
}

impl Sheet {
    /// Without the smaller copies, for one shown at about its own size.
    pub fn flat(w: i32, h: i32, px: Vec<u32>) -> Sheet {
        Sheet { sizes: vec![(w, h, px)] }
    }
    pub fn new(w: i32, h: i32, px: Vec<u32>) -> Sheet {
        let mut sizes = vec![(w, h, px)];
        while let Some((w, h, px)) = sizes.last().filter(|s| s.0 > 96 && s.1 > 96) {
            let (nw, nh, w) = (w / 2, h / 2, *w as usize);
            let mut half = Vec::with_capacity((nw * nh) as usize);
            for y in 0..nh as usize {
                for x in 0..nw as usize {
                    let (a, i) = (y * 2 * w, x * 2);
                    let four = [px[a + i], px[a + i + 1], px[a + w + i], px[a + w + i + 1]];
                    let rb: u32 = four.iter().map(|p| p & 0xff00ff).sum::<u32>() + 0x20002;
                    let g: u32 = four.iter().map(|p| p >> 8 & 0xff).sum::<u32>() + 2;
                    half.push(0xff000000 | (rb >> 2) & 0xff00ff | (g >> 2) << 8);
                }
            }
            sizes.push((nw, nh, half));
        }
        Sheet { sizes }
    }
}

#[derive(Clone, Debug)]
pub enum What {
    /// Filled, with round corners.
    Box {
        round: f32,
    },
    /// Only the outline.
    Ring {
        round: f32,
        width: f32,
    },
    /// A shadow: soft on both sides of its edge.
    Shadow {
        round: f32,
        blur: f32,
    },
    Stroke {
        from: (f32, f32),
        to: (f32, f32),
        width: f32,
    },
    /// Part of a circle in the middle of its place. Angles are in turns, from the top.
    Arc {
        from: f32,
        to: f32,
        width: f32,
    },
    Words(Arc<Set>),
    Sheet {
        sheet: Arc<Sheet>,
        round: f32,
    },
}

#[derive(Clone, Debug)]
pub struct Item {
    pub at: Rect,
    pub tone: Tone,
    pub alpha: u8,
    pub clip: Pixels,
    pub what: What,
}

impl Item {
    pub(crate) fn pixels(&self) -> Pixels {
        match &self.what {
            What::Words(s) => {
                let (x, y) = (self.at.x.round() as i32, self.at.y.round() as i32);
                Pixels { x0: s.bounds.x0 + x, y0: s.bounds.y0 + y, x1: s.bounds.x1 + x, y1: s.bounds.y1 + y }
            }
            What::Shadow { blur, .. } => self.at.within(-blur * 1.5 - 1.0).pixels(),
            What::Stroke { width, .. } => self.at.within(-width - 1.0).pixels(),
            _ => self.at.pixels(),
        }
        .both(self.clip)
    }
    fn name(&self) -> u64 {
        let mut h = DefaultHasher::new();
        let f = |v: f32| v.to_bits();
        (f(self.at.x), f(self.at.y), f(self.at.w), f(self.at.h), self.tone, self.alpha, self.clip).hash(&mut h);
        match &self.what {
            What::Box { round } => (0, f(*round)).hash(&mut h),
            What::Ring { round, width } => (1, f(*round), f(*width)).hash(&mut h),
            What::Shadow { round, blur } => (2, f(*round), f(*blur)).hash(&mut h),
            What::Stroke { from, to, width } => (3, f(from.0), f(from.1), f(to.0), f(to.1), f(*width)).hash(&mut h),
            What::Arc { from, to, width } => (4, f(*from), f(*to), f(*width)).hash(&mut h),
            What::Words(s) => (5, Arc::as_ptr(s) as usize).hash(&mut h),
            What::Sheet { sheet, round } => (6, Arc::as_ptr(sheet) as usize, f(*round)).hash(&mut h),
        }
        h.finish()
    }
}

/// A finished frame: its items, and a hash of each to compare two frames by.
#[derive(Default)]
pub struct Scene {
    pub items: Vec<Item>,
    names: Vec<u64>,
}
impl Scene {
    pub fn new(items: Vec<Item>) -> Scene {
        let names = items.iter().map(Item::name).collect();
        Scene { items, names }
    }

    /// What has to be painted to get from the old frame to this one.
    pub fn changed(&self, old: &Scene) -> Vec<Pixels> {
        let (a, b) = (&old.names, &self.names);
        let first = a.iter().zip(b).take_while(|(x, y)| x == y).count();
        let last = a[first..].iter().rev().zip(b[first..].iter().rev()).take_while(|(x, y)| x == y).count();
        let (a, b) = (first..a.len() - last, first..b.len() - last);
        // An item in both frames is unchanged only if it is over and under the same items as before.
        let mut places: HashMap<u64, VecDeque<usize>> = HashMap::new();
        for i in a.clone() {
            places.entry(old.names[i]).or_default().push_back(i);
        }
        let pairs: Vec<(usize, usize)> =
            b.clone().filter_map(|i| Some((places.get_mut(&self.names[i])?.pop_front()?, i))).collect();
        let (mut was, mut is) = (vec![false; a.len()], vec![false; b.len()]);
        for (x, y) in in_order(&pairs) {
            (was[x - first], is[y - first]) = (true, true);
        }
        let mut areas = vec![];
        for (i, stays) in a.zip(was) {
            if !stays {
                add(&mut areas, old.items[i].pixels());
            }
        }
        for (i, stays) in b.zip(is) {
            if !stays {
                add(&mut areas, self.items[i].pixels());
            }
        }
        areas
    }

    /// Painted by itself, on a ground of its own.
    pub fn alone(&self, w: i32, h: i32, tones: &[Colour; TONES]) -> Vec<u32> {
        let mut px = vec![0u32; (w * h) as usize];
        self.paint(&mut px, w, h, &[Pixels { x0: 0, y0: 0, x1: w, y1: h }], tones);
        px
    }
    /// Paints the parts of it that lie in `areas`. `px` is the whole window.
    pub fn paint(&self, px: &mut [u32], w: i32, h: i32, areas: &[Pixels], tones: &[Colour; TONES]) {
        let all = Pixels { x0: 0, y0: 0, x1: w, y1: h };
        let areas: Vec<Pixels> = areas.iter().map(|a| a.both(all)).filter(|a| !a.empty()).collect();
        let boxes: Vec<Pixels> = self.items.iter().map(Item::pixels).collect();
        let much: i64 = areas.iter().map(|a| a.area()).sum();
        // For a small area, starting threads costs more than it saves.
        let hands = if much < 400_000 { 1 } else { hands() };
        // Every hand takes the next free strip, so that none waits for one with more to do.
        let rows = if hands == 1 { (h as usize).max(1) } else { STRIP };
        let covers: Vec<[Pixels; 2]> = self.items.iter().map(covers).collect();
        let work = |top: i32, band: &mut [u32]| {
            let mut c = Canvas { px: band, w, top };
            let mine = Pixels { x0: 0, y0: top, x1: w, y1: top + (c.px.len() as i32 / w) };
            let mut here = vec![];
            for area in &areas {
                let area = area.both(mine);
                if area.empty() {
                    continue;
                }
                here.clear();
                here.extend((0..boxes.len()).filter(|i| self.items[*i].alpha > 0 && boxes[*i].meets(area)));
                for cell in cells(area) {
                    // Whatever is under something that hides the whole cell need not be painted.
                    let from = here.iter().rposition(|i| covers[*i].iter().any(|c| c.both(cell) == cell)).unwrap_or(0);
                    for i in &here[from..] {
                        let part = boxes[*i].both(cell);
                        if !part.empty() {
                            c.item(&self.items[*i], part, tones);
                        }
                    }
                }
            }
        };
        let strips = Mutex::new(px.chunks_mut(rows * w as usize).enumerate());
        let take = || {
            loop {
                let next = strips.lock().unwrap_or_else(|e| e.into_inner()).next();
                let Some((i, band)) = next else { return };
                work((i * rows) as i32, band);
            }
        };
        if hands == 1 {
            return take();
        }
        std::thread::scope(|s| {
            for _ in 1..hands {
                s.spawn(take);
            }
            take();
        });
    }
}

/// How many threads paint something large.
fn hands() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, 6)
}
/// Paints several small pictures at once, each by one hand.
pub fn many(plans: &[(i32, i32, Scene)], tones: &[Colour; TONES]) -> Vec<Sheet> {
    let (next, done) = (AtomicUsize::new(0), Mutex::new(vec![]));
    let work = || {
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            let Some((w, h, scene)) = plans.get(i) else { return };
            let sheet = Sheet::flat(*w, *h, scene.alone(*w, *h, tones));
            done.lock().unwrap_or_else(|e| e.into_inner()).push((i, sheet));
        }
    };
    std::thread::scope(|s| {
        for _ in 1..hands().min(plans.len()) {
            s.spawn(work);
        }
        work();
    });
    let mut done = done.into_inner().unwrap_or_else(|e| e.into_inner());
    done.sort_by_key(|d| d.0);
    done.into_iter().map(|d| d.1).collect()
}

/// How many rows a hand paints at a time, and how large the cells are for which it is worked out what is hidden.
const STRIP: usize = 64;
const CELL: i32 = 256;
fn cells(area: Pixels) -> impl Iterator<Item = Pixels> {
    // A small area is one cell: looking for what is hidden costs more there than it saves.
    let step = if area.area() < 1 << 14 { (i32::MAX / 4, i32::MAX / 4) } else { (CELL, STRIP as i32) };
    (area.y0..area.y1).step_by(step.1 as usize).flat_map(move |y| {
        (area.x0..area.x1).step_by(step.0 as usize).map(move |x| Pixels {
            x0: x,
            y0: y,
            x1: x.saturating_add(step.0).min(area.x1),
            y1: y.saturating_add(step.1).min(area.y1),
        })
    })
}

/// Two blocks in which nothing under an item can be seen: across its middle and down its middle, without the round
/// corners. Empty for whatever lets something through.
fn covers(i: &Item) -> [Pixels; 2] {
    let (round, edge) = match i.what {
        What::Box { round } => (round.min(i.at.w / 2.0).min(i.at.h / 2.0).max(0.0), 0.0),
        What::Sheet { round, .. } => (round.max(0.0), 1.0),
        _ => return [Pixels::default(); 2],
    };
    if i.alpha < 255 {
        return [Pixels::default(); 2];
    }
    let whole = |x: f32, y: f32| {
        Pixels {
            x0: (i.at.x + x).ceil() as i32,
            y0: (i.at.y + y).ceil() as i32,
            x1: (i.at.x + i.at.w - x).floor() as i32,
            y1: (i.at.y + i.at.h - y).floor() as i32,
        }
        .both(i.clip)
    };
    [whole(edge, round + edge), whole(round + edge, edge)]
}

/// The most pairs that can be picked so that both numbers ascend. They come sorted by the second.
fn in_order(pairs: &[(usize, usize)]) -> Vec<(usize, usize)> {
    // The last pair of the best pick of every length, and for each pair the one before it.
    let (mut ends, mut before): (Vec<usize>, Vec<Option<usize>>) = (vec![], vec![]);
    for (n, p) in pairs.iter().enumerate() {
        let i = ends.partition_point(|e| pairs[*e].0 < p.0);
        before.push(i.checked_sub(1).map(|i| ends[i]));
        if i == ends.len() {
            ends.push(n);
        } else {
            ends[i] = n;
        }
    }
    std::iter::successors(ends.last().copied(), |n| before[*n]).map(|n| pairs[n]).collect()
}

/// Adds a block to those to be painted. Blocks that meet are joined, and there are never many.
pub fn add(areas: &mut Vec<Pixels>, mut new: Pixels) {
    if new.empty() {
        return;
    }
    while let Some(i) = areas.iter().position(|a| a.meets(new)) {
        new = new.round(areas.swap_remove(i));
    }
    areas.push(new);
    if areas.len() > 24 {
        let all = areas.iter().fold(Pixels::default(), |a, b| a.round(*b));
        *areas = vec![all];
    }
}

fn pack(c: Colour) -> u32 {
    0xff000000 | (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32
}
/// c over d; a is 0 to 256.
#[inline(always)]
fn over(d: u32, c: u32, a: u32) -> u32 {
    let b = 256 - a;
    let rb = ((c & 0xff00ff) * a + (d & 0xff00ff) * b) >> 8 & 0xff00ff;
    let g = ((c >> 8 & 0xff) * a + (d >> 8 & 0xff) * b) & 0xff00;
    0xff000000 | rb | g
}
#[inline(always)]
fn whole(a: f32) -> u32 {
    (a.clamp(0.0, 1.0) * 256.0 + 0.5) as u32
}

struct Canvas<'a> {
    px: &'a mut [u32],
    w: i32,
    top: i32,
}
impl Canvas<'_> {
    #[inline(always)]
    fn row(&mut self, y: i32, x: Range<i32>) -> &mut [u32] {
        let a = ((y - self.top) * self.w) as usize;
        &mut self.px[a + x.start as usize..a + x.end as usize]
    }

    fn item(&mut self, i: &Item, part: Pixels, tones: &[Colour; TONES]) {
        let colour = pack(tones[i.tone as usize]);
        let strength = i.alpha as f32 / 255.0;
        match &i.what {
            What::Box { round } => self.cover(part, i.at, *round, colour, strength),
            What::Ring { round, width } => {
                let (r, w) = (*round, *width);
                // A ring is empty inside, so only its four sides are visited.
                let q = i.at.pixels();
                let (b, m) = ((r.max(w) + 1.0).ceil() as i32, (w + 1.0).ceil() as i32);
                let (y0, y1) = ((q.y0 + b).min(q.y1), (q.y1 - b).max((q.y0 + b).min(q.y1)));
                for side in [
                    Pixels { y1: y0, ..q },
                    Pixels { y0: y1, ..q },
                    Pixels { y0, y1, x1: (q.x0 + m).min(q.x1), ..q },
                    Pixels { y0, y1, x0: (q.x1 - m).max(q.x0 + m).min(q.x1), ..q },
                ] {
                    self.shape(side.both(part), colour, strength, |x, y| {
                        let d = edge(i.at, r, x, y);
                        (0.5 - d).clamp(0.0, 1.0) - (0.5 - d - w).clamp(0.0, 1.0)
                    });
                }
            }
            What::Shadow { round, blur } => {
                let (r, b) = (*round, *blur);
                self.shape(part, colour, strength, |x, y| {
                    let t = (0.5 - edge(i.at, r, x, y) / (2.0 * b)).clamp(0.0, 1.0);
                    t * t * (3.0 - 2.0 * t)
                });
            }
            What::Stroke { from, to, width } => {
                let (ax, ay, half) = (from.0, from.1, width / 2.0);
                let (dx, dy) = (to.0 - ax, to.1 - ay);
                let long = (dx * dx + dy * dy).max(1e-6);
                self.shape(part, colour, strength, |x, y| {
                    let t = (((x - ax) * dx + (y - ay) * dy) / long).clamp(0.0, 1.0);
                    (half + 0.5 - (x - ax - dx * t).hypot(y - ay - dy * t)).clamp(0.0, 1.0)
                });
            }
            What::Arc { from, to, width } => {
                let (cx, cy, r) =
                    (i.at.x + i.at.w / 2.0, i.at.y + i.at.h / 2.0, i.at.w.min(i.at.h) / 2.0 - width / 2.0);
                let (from, to, half) = (*from, *to, width / 2.0);
                let end = |t: f32| {
                    let a = t * std::f32::consts::TAU;
                    (cx + r * a.sin(), cy - r * a.cos())
                };
                let (a, b) = (end(from), end(to));
                self.shape(part, colour, strength, |x, y| {
                    let turn = ((x - cx).atan2(cy - y) / std::f32::consts::TAU).rem_euclid(1.0);
                    let on = to - from >= 1.0 || (turn - from).rem_euclid(1.0) <= to - from;
                    let d = if on {
                        ((x - cx).hypot(y - cy) - r).abs()
                    } else {
                        (x - a.0).hypot(y - a.1).min((x - b.0).hypot(y - b.1))
                    };
                    if to <= from { 0.0 } else { (half + 0.5 - d).clamp(0.0, 1.0) }
                });
            }
            What::Words(set) => self.words(set, i.at, part, tones, i.alpha as u32 + (i.alpha >> 7) as u32),
            What::Sheet { sheet, round } => self.sheet(sheet, i.at, *round, part, strength),
        }
    }

    fn shape(&mut self, part: Pixels, colour: u32, strength: f32, f: impl Fn(f32, f32) -> f32) {
        if part.empty() {
            return;
        }
        for y in part.y0..part.y1 {
            for (x, d) in (part.x0..part.x1).zip(self.row(y, part.x0..part.x1)) {
                let a = f(x as f32 + 0.5, y as f32 + 0.5);
                if a > 0.0 {
                    *d = over(*d, colour, whole(a * strength));
                }
            }
        }
    }

    /// A filled box. Only its edge and corners are worked out pixel by pixel.
    fn cover(&mut self, part: Pixels, at: Rect, round: f32, colour: u32, strength: f32) {
        let round = round.min(at.w / 2.0).min(at.h / 2.0).max(0.0);
        let inner = Pixels {
            x0: (at.x + round).ceil() as i32,
            y0: at.y.ceil() as i32,
            x1: (at.x + at.w - round).floor() as i32,
            y1: (at.y + at.h).floor() as i32,
        }
        .both(part);
        let full = whole(strength);
        for y in part.y0..part.y1 {
            let fy = y as f32 + 0.5;
            let straight = fy - at.y >= round && at.y + at.h - fy >= round;
            let (a, b) = if y < inner.y0 || y >= inner.y1 || inner.x0 >= inner.x1 {
                (part.x1, part.x1)
            } else if straight {
                ((at.x.ceil() as i32).clamp(part.x0, part.x1), ((at.x + at.w).floor() as i32).clamp(part.x0, part.x1))
            } else {
                (inner.x0, inner.x1)
            };
            let (a, b) = (a.min(b), b);
            for sides in [part.x0..a, b..part.x1] {
                for (x, d) in sides.clone().zip(self.row(y, sides)) {
                    let c = (0.5 - edge(at, round, x as f32 + 0.5, fy)).clamp(0.0, 1.0);
                    if c > 0.0 {
                        *d = over(*d, colour, whole(c * strength));
                    }
                }
            }
            if a < b {
                let row = self.row(y, a..b);
                if full >= 256 {
                    row.fill(colour);
                } else {
                    veil(row, colour, full);
                }
            }
        }
    }

    fn words(&mut self, set: &Set, at: Rect, part: Pixels, tones: &[Colour; TONES], alpha: u32) {
        let (ox, oy) = (at.x.round() as i32, at.y.round() as i32);
        for l in &set.letters {
            let g = &*l.glyph;
            let (x, y) = (ox + l.x + g.left, oy + l.y - g.top);
            let b = Pixels { x0: x, y0: y, x1: x + g.w, y1: y + g.h }.both(part);
            if b.empty() {
                continue;
            }
            let colour = pack(tones[l.tone as usize]);
            for py in b.y0..b.y1 {
                let from = ((py - y) * g.w) as usize;
                let (a, z) = ((b.x0 - x) as usize, (b.x1 - x) as usize);
                let row = self.row(py, b.x0..b.x1);
                if g.coloured {
                    for (d, s) in row.iter_mut().zip(g.data[(from + a) * 4..(from + z) * 4].as_chunks::<4>().0) {
                        let k = (s[3] as u32 * alpha) >> 8;
                        *d = over(*d, pack([s[0], s[1], s[2]]), k + (k >> 7));
                    }
                } else {
                    for (d, &s) in row.iter_mut().zip(&g.data[from + a..from + z]) {
                        if s > 0 {
                            let k = (s as u32 * alpha) >> 8;
                            *d = over(*d, colour, k + (k >> 7));
                        }
                    }
                }
            }
        }
    }

    fn sheet(&mut self, sheet: &Sheet, at: Rect, round: f32, part: Pixels, strength: f32) {
        let Some(first) = sheet.sizes.first() else { return };
        if at.w < 1.0 || at.h < 1.0 {
            return;
        }
        let small = sheet.sizes.iter().take_while(|s| s.0 as f32 >= at.w).last().unwrap_or(first);
        let (sw, sh, px) = (small.0, small.1, &small.2);
        let (kx, ky) = (sw as f32 / at.w, sh as f32 / at.h);
        let same = (kx - 1.0).abs() < 1e-4 && (ky - 1.0).abs() < 1e-4 && at.x.fract() == 0.0 && at.y.fract() == 0.0;
        let full = whole(strength);
        let wide = (part.x1 - part.x0) as usize;
        // Which column of the picture each pixel comes from, and how much of the next: the same in every row.
        let columns: Vec<(u32, u32)> = if same {
            vec![]
        } else {
            (part.x0..part.x1)
                .map(|x| {
                    let u = ((x as f32 + 0.5 - at.x) * kx - 0.5).clamp(0.0, (sw - 1) as f32);
                    (u as u32, (u.fract() * 256.0) as u32)
                })
                .collect()
        };
        // Shown at nearly its own size, whole pieces of a row come from beside each other: where each begins, there and here.
        let mut runs: Vec<(usize, usize)> = vec![];
        if (0.8..1.2).contains(&kx) {
            for (n, c) in columns.iter().enumerate() {
                if runs.last().is_none_or(|r| r.0 + n - r.1 != c.0 as usize) {
                    runs.push((c.0 as usize, n));
                }
            }
        }
        // The amounts for each byte of a row, to blend by.
        let shares: Vec<u16> = columns.iter().flat_map(|c| [c.1 as u16; 4]).collect();
        let mut next = vec![0u32; if same { 0 } else { wide }];
        // Two rows of the picture, already as wide as it is shown: often the next row needs one of them again.
        let mut rows = [(-1, vec![0u32; wide]), (-1, vec![0u32; wide])];
        let mut line = vec![0u32; wide];
        for y in part.y0..part.y1 {
            let fy = y as f32 + 0.5;
            let near = round > 0.0 && (fy < at.y + round + 1.0 || fy > at.y + at.h - round - 1.0);
            let v = ((fy - at.y) * ky - 0.5).clamp(0.0, (sh - 1) as f32);
            let (v0, vf) = (v as i32, (v.fract() * 256.0) as u32);
            let row = self.row(y, part.x0..part.x1);
            if same {
                let a = &px[(v0 * sw) as usize..((v0 + 1) * sw) as usize];
                let from = (part.x0 - at.x as i32).max(0) as usize;
                let n = row.len().min(a.len() - from);
                if full >= 256 && round == 0.0 {
                    row[..n].copy_from_slice(&a[from..from + n]);
                    continue;
                }
                line[..n].copy_from_slice(&a[from..from + n]);
            } else {
                let v1 = (v0 + 1).min(sh - 1);
                if rows[1].0 == v0 {
                    rows.swap(0, 1);
                }
                for (held, v) in rows.iter_mut().zip([v0, v1]) {
                    if held.0 != v && (v == v0 || vf > 0) {
                        held.0 = v;
                        let from = &px[(v * sw) as usize..((v + 1) * sw) as usize];
                        for (i, &(u, n)) in runs.iter().enumerate() {
                            let long = runs.get(i + 1).map_or(wide, |r| r.1) - n;
                            held.1[n..n + long].copy_from_slice(&from[u..u + long]);
                            let more = long.min(from.len() - u - 1);
                            next[n..n + more].copy_from_slice(&from[u + 1..u + 1 + more]);
                            next[n + more..n + long].fill(from[from.len() - 1]);
                        }
                        if runs.is_empty() {
                            for ((d, n), c) in held.1.iter_mut().zip(&mut next).zip(&columns) {
                                let u = c.0 as usize;
                                (*d, *n) = (from[u], from[(u + 1).min(from.len() - 1)]);
                            }
                        }
                        blend_by(&mut held.1, &next, &shares);
                    }
                }
                line.copy_from_slice(&rows[0].1);
                if vf > 0 {
                    blend(&mut line, &rows[1].1, vf);
                }
            }
            // Only the round corners and the outermost pixels are seen through.
            let (l, r) = if near {
                (wide, wide)
            } else {
                let l = ((at.x + 1.0).ceil() as i32).clamp(part.x0, part.x1);
                let r = ((at.x + at.w - 1.0).floor() as i32).clamp(l, part.x1);
                ((l - part.x0) as usize, (r - part.x0) as usize)
            };
            for n in (0..l).chain(r..wide) {
                let k =
                    whole((0.5 - edge(at, round, (part.x0 + n as i32) as f32 + 0.5, fy)).clamp(0.0, 1.0) * strength);
                row[n] = over(row[n], line[n], k);
            }
            if full >= 256 {
                row[l..r].copy_from_slice(&line[l..r]);
            } else {
                blend(&mut row[l..r], &line[l..r], full);
            }
        }
    }
}

/// `over` for a whole row. Byte by byte, as the compiler turns that into its widest steps on every processor.
fn blend(row: &mut [u32], with: &[u32], a: u32) {
    let (a, b) = (a as u16, 256 - a as u16);
    // SAFETY: any four bytes are a valid u32, and bytes need no alignment.
    let (to, from) = unsafe { (row.align_to_mut::<u8>().1, with.align_to::<u8>().1) };
    for (d, c) in to.iter_mut().zip(from) {
        *d = ((*c as u16 * a + *d as u16 * b) >> 8) as u8;
    }
}
/// The same with an amount for every byte.
fn blend_by(row: &mut [u32], with: &[u32], shares: &[u16]) {
    // SAFETY: as above.
    let (to, from) = unsafe { (row.align_to_mut::<u8>().1, with.align_to::<u8>().1) };
    for ((d, c), a) in to.iter_mut().zip(from).zip(shares) {
        *d = ((*c as u16 * a + *d as u16 * (256 - a)) >> 8) as u8;
    }
}
/// The same with one colour.
fn veil(row: &mut [u32], colour: u32, a: u32) {
    let b = 256 - a as u16;
    let mut c = [0u16; 16];
    for (i, c) in c.iter_mut().enumerate() {
        *c = colour.to_ne_bytes()[i % 4] as u16 * a as u16;
    }
    // SAFETY: as above.
    let to = unsafe { row.align_to_mut::<u8>().1 };
    let (whole, rest) = to.as_chunks_mut::<16>();
    for d in whole {
        for (d, c) in d.iter_mut().zip(&c) {
            *d = ((*c + *d as u16 * b) >> 8) as u8;
        }
    }
    for (d, c) in rest.iter_mut().zip(&c) {
        *d = ((*c + *d as u16 * b) >> 8) as u8;
    }
}

/// How far a point is outside a box with round corners. Negative inside.
#[inline(always)]
fn edge(b: Rect, round: f32, x: f32, y: f32) -> f32 {
    let r = round.min(b.w / 2.0).min(b.h / 2.0);
    let qx = (x - b.x - b.w / 2.0).abs() - b.w / 2.0 + r;
    let qy = (y - b.y - b.h / 2.0).abs() - b.h / 2.0 + r;
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tones() -> [Colour; TONES] {
        let mut t = [[0; 3]; TONES];
        t[Tone::Text as usize] = [255; 3];
        t[Tone::Accent as usize] = [200, 100, 50];
        t
    }
    fn item(at: Rect, tone: Tone, what: What) -> Item {
        Item { at, tone, alpha: 255, clip: Pixels::ALL, what }
    }

    /// Painting only what changed gives the same frame as painting all of it, whatever moved.
    #[test]
    fn only_what_changed_is_enough() {
        let mut seed = 7u32;
        let mut next = |n: u32| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) % n
        };
        let (w, h) = (160, 120);
        let sheet = Arc::new(Sheet::new(120, 100, (0..12000).map(|i| 0xff000000 | (i * 77)).collect()));
        let mut make = || {
            let mut v = vec![item(Rect::new(0.0, 0.0, 160.0, 120.0), Tone::Ground, What::Box { round: 0.0 })];
            for _ in 0..next(6) {
                let at = Rect::new(
                    next(150) as f32 - 10.0,
                    next(110) as f32 / 3.0,
                    5.0 + next(60) as f32,
                    5.0 + next(50) as f32 / 2.0,
                );
                let round = next(9) as f32;
                let what = match next(6) {
                    0 => What::Ring { round, width: 1.5 },
                    1 => What::Shadow { round, blur: 6.0 },
                    2 => What::Arc { from: 0.1, to: 0.7, width: 3.0 },
                    3 => What::Stroke { from: (at.x, at.y), to: (at.x + at.w, at.y + at.h), width: 2.0 },
                    4 => What::Sheet { sheet: sheet.clone(), round },
                    _ => What::Box { round },
                };
                v.push(Item {
                    alpha: 100 + next(155) as u8,
                    ..item(at, if next(2) == 0 { Tone::Text } else { Tone::Accent }, what)
                });
            }
            v
        };
        let all = [Pixels { x0: 0, y0: 0, x1: w, y1: h }];
        let mut old = Scene::new(make());
        let mut px = vec![0u32; (w * h) as usize];
        old.paint(&mut px, w, h, &all, &tones());
        for _ in 0..400 {
            let mut items = make();
            if next_bool(&items) {
                items.extend(old.items.iter().skip(1).take(2).cloned());
            }
            let new = Scene::new(items);
            new.paint(&mut px, w, h, &new.changed(&old), &tones());
            let mut whole = vec![0u32; (w * h) as usize];
            new.paint(&mut whole, w, h, &all, &tones());
            assert!(px == whole);
            old = new;
        }
    }
    /// What is left out because it is hidden, and who paints which strip, cannot be seen.
    #[test]
    fn what_is_hidden_need_not_be_painted() {
        let (w, h) = (1100, 700);
        let sheet = Arc::new(Sheet::flat(300, 200, (0..60000).map(|i| 0xff000000 | (i * 7919)).collect()));
        let ground = item(Rect::new(0.0, 0.0, 1100.0, 700.0), Tone::Ground, What::Box { round: 0.0 });
        for n in 0..40u32 {
            let f = |k: u32, most: u32| (n.wrapping_mul(2654435761).rotate_left(k) >> 8) % most;
            let mut items = vec![ground.clone()];
            for k in 0..9 {
                let at = Rect::new(
                    f(k, 900) as f32 / 2.0 - 90.0,
                    f(k + 3, 700) as f32 / 3.0 - 60.0,
                    f(k + 5, 1200) as f32 + 0.5,
                    f(k + 7, 800) as f32,
                );
                let round = f(k + 11, 40) as f32;
                let what = if k % 2 == 0 { What::Sheet { sheet: sheet.clone(), round } } else { What::Box { round } };
                let clip = if k == 4 { Pixels { x0: 50, y0: 40, x1: 900, y1: 650 } } else { Pixels::ALL };
                items.push(Item { alpha: if k % 3 == 2 { 140 } else { 255 }, clip, ..item(at, Tone::Accent, what) });
            }
            let all = [Pixels::ALL];
            let mut one = vec![0u32; (w * h) as usize];
            for i in &items {
                Scene::new(vec![i.clone()]).paint(&mut one, w, h, &all, &tones());
            }
            let mut together = vec![0u32; (w * h) as usize];
            Scene::new(items).paint(&mut together, w, h, &all, &tones());
            assert!(one == together, "scene {n}");
        }
    }
    fn next_bool(i: &[Item]) -> bool {
        i.len().is_multiple_of(2)
    }
    #[test]
    fn what_changes_places_is_painted() {
        let b = |x: f32, tone| item(Rect::new(x, 4.0, 20.0, 20.0), tone, What::Box { round: 0.0 });
        let one = Scene::new(vec![b(0.0, Tone::Text), b(10.0, Tone::Accent), b(50.0, Tone::Text)]);
        let two = Scene::new(vec![b(10.0, Tone::Accent), b(0.0, Tone::Text), b(50.0, Tone::Text)]);
        let areas = two.changed(&one);
        assert!(areas.iter().any(|a| a.x0 <= 10 && a.x1 >= 20) && areas.iter().all(|a| a.x1 <= 30), "{areas:?}");
        assert_eq!(in_order(&[(3, 0), (0, 1), (1, 2), (2, 3)]), [(2, 3), (1, 2), (0, 1)]);
    }
    #[test]
    fn the_same_picture_paints_nothing() {
        let make = || Scene::new(vec![item(Rect::new(1.0, 2.0, 30.0, 40.0), Tone::Text, What::Box { round: 3.0 })]);
        assert!(make().changed(&make()).is_empty());
    }
    #[test]
    fn many_hands_paint_as_one() {
        let (w, h) = (1000, 900);
        let s = Scene::new(vec![
            item(Rect::new(0.0, 0.0, 1000.0, 900.0), Tone::Ground, What::Box { round: 0.0 }),
            item(Rect::new(50.5, 20.25, 800.0, 850.0), Tone::Accent, What::Box { round: 40.0 }),
        ]);
        let mut a = vec![0u32; (w * h) as usize];
        let mut b = a.clone();
        s.paint(&mut a, w, h, &[Pixels::ALL], &tones());
        for y in 0..9 {
            s.paint(&mut b, w, h, &[Pixels { x0: 0, y0: y * 100, x1: w, y1: y * 100 + 100 }], &tones());
        }
        assert!(a == b);
    }
}
