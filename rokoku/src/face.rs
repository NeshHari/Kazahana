//! What is seen: the figures melting into each other, the drops, the water. It is told the
//! time, the size of its window and the look, moves by the desktop's springs, and paints only
//! what has changed.
use crate::{
    dress::{Dress, Ink, through},
    lay::{BETTER, CAST, Lay, Place, Widths},
    shape::{Field, From, Shapes},
};
use std::sync::Arc;
use utakata_face::{
    look::Colour,
    paint::Pixels,
    water::{Feel, OPEN, STILL, Spring, TILE},
};

/// A figure melting into the next: thick, and at rest long before the next second.
const MELT: Feel = (0.6, 0.012);
/// The figure to the left begins this much later, as when one runs over into the next.
const LATER: f64 = 0.045;
/// The water rises at every second, and runs out at the full minute.
const RISE: Feel = (0.6, 0.0);
const POUR: Feel = (1.35, 0.0);
/// Its surface gives, swings back once and lies still again before the next second.
const WAVE: Feel = (0.78, 0.14);
/// The drops before the seconds: a small give.
const GIVE: Feel = (0.6, 0.16);
/// How high the waves go at each second, against the window's height, and how much more when it runs out.
const HIGH: f32 = 0.0065;
const STORM: f32 = 4.0;
/// How deep the water is seen before it has faded into the ground, and how deep the light under its surface
/// goes, against the window's height.
const DEEP: f32 = 0.7;
const GLOW: f32 = 0.22;
/// xmonad and niri blend the old picture into the new one after a change of size, and in a window that shrinks the
/// old one stands beside the new one until the edge has come. After this long both are over.
const BLENDS: f64 = 0.34;
/// Changes of size closer together than this are one that goes on, as when keys make a window larger step by step.
const STEPS: f64 = 0.5;

struct Figure {
    shows: u8,
    /// What it comes from while it changes. None: it stands still.
    from: Option<Origin>,
    way: Spring,
    wait: f64,
    field: Field,
    /// Counts what `field` has been, so that a picture can tell whether it shows the present one.
    turn: u64,
}
enum Origin {
    Figure(u8),
    Field(Field),
}

/// Everything that a picture consists of, to compare it with the last one.
#[derive(Clone, PartialEq)]
struct Part {
    place: Place,
    turn: u64,
    inks: [Colour; 2],
}
#[derive(Clone, PartialEq)]
struct Bead {
    place: Place,
    give: f32,
    seen: f32,
    inks: [Colour; 2],
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct Surface {
    level: f32,
    waves: [f32; 2],
    turns: [f32; 2],
    /// The width that the waves go across.
    broad: f32,
}
#[derive(Clone, PartialEq)]
pub struct Picture {
    w: i32,
    h: i32,
    /// The height that is laid out, in pixels.
    tall: f32,
    line: f32,
    parts: [Part; 6],
    beads: [Bead; 4],
    surface: Surface,
    dress: Dress,
}

pub struct Face {
    shapes: Option<Arc<Shapes>>,
    figures: [Figure; 6],
    /// The size of the window, and the one that is laid out. The desktops blend a window's old picture into the
    /// new one, both from the upper left corner, and figures that already moved then would be seen twice. So the
    /// clock first stays as it was for as long as that takes (`waits`), and then goes to its new places.
    /// Hyprland does not blend. In a window that shrinks it draws the last column of the new picture on and on up
    /// to the old edge, so nothing may stand there, and the clock has its new size at once.
    size: (f32, f32),
    room: [Spring; 2],
    waits: f64,
    /// How long the next change of size still counts as a step of the last one.
    steps: f64,
    scale: f32,
    which: usize,
    weights: [Spring; 3],
    dress: (Dress, Dress, Spring),
    level: Spring,
    waves: [Spring; 2],
    give: Spring,
    /// 1 while the hours are 00, and while it is stopped.
    empty: Spring,
    quiet: Spring,
    second: u64,
    turn: u64,
    /// "Less motion": everything goes to its place at once.
    pub calm: bool,
    /// Whether the desktop blends a window's old picture into the new one.
    pub blends: bool,
    /// Whether there is water at all, for the pictures that compare.
    pub water: bool,
}

impl Face {
    pub fn new(dress: Dress) -> Face {
        let part = |at: f64, feel: Feel| Spring::new(at, feel, 0.001);
        Face {
            shapes: None,
            figures: std::array::from_fn(|_| Figure {
                shows: 0,
                from: None,
                // Less than a quarter of a pixel, even on a large figure.
                way: Spring::new(1.0, MELT, 0.003),
                wait: 0.0,
                field: Field::default(),
                turn: 0,
            }),
            size: (0.0, 0.0),
            room: [Spring::new(0.0, TILE, 0.05); 2],
            waits: 0.0,
            steps: 0.0,
            scale: 1.0,
            which: 0,
            weights: [1.0, 0.0, 0.0].map(|w| part(w, OPEN)),
            dress: (dress, dress, part(1.0, STILL)),
            level: Spring::new(0.0, RISE, 0.0001),
            waves: [Spring::new(0.0, WAVE, 0.06); 2],
            give: Spring::new(0.0, GIVE, 0.005),
            empty: part(1.0, STILL),
            quiet: part(0.0, STILL),
            second: 0,
            turn: 0,
            calm: false,
            blends: true,
            water: true,
        }
    }

    // --- What it is told

    pub fn wear(&mut self, dress: Dress) {
        if dress != self.dress.1 {
            self.dress.0 = Dress::between(&self.dress.0, &self.dress.1, self.dress.2.value);
            self.dress.1 = dress;
            self.dress.2.put(0.0);
            self.dress.2.go(1.0);
        }
    }
    /// The figures of another font. What stands there melts into them.
    pub fn cast(&mut self, shapes: Arc<Shapes>) {
        let old = self.shapes.replace(shapes.clone());
        for f in &mut self.figures {
            match &old {
                Some(old) => {
                    let mut was = Field(Vec::with_capacity(shapes.nx * shapes.ny));
                    let half = shapes.half();
                    for y in 0..shapes.ny {
                        for x in 0..shapes.nx {
                            let at = |i: usize, half: f32| i as f32 / Shapes::FINE - half;
                            let (x, y) = old.at(at(x, half.0), at(y, half.1));
                            was.0.push(taken(&f.field.0, old.nx, old.ny, x, y));
                        }
                    }
                    // It is painted before it has moved, and may be asked to change again.
                    f.field = was.clone();
                    f.from = Some(Origin::Field(was));
                    f.way.put(0.0);
                    f.way.go(1.0);
                    f.wait = 0.0;
                }
                None => shapes.still(f.shows as usize, &mut f.field),
            }
            self.turn += 1;
            f.turn = self.turn;
        }
        self.which = self.best(old.is_some().then_some(self.which), CAST);
        for (i, w) in self.weights.iter_mut().enumerate() {
            if old.is_some() { w.go((i == self.which) as u8 as f64) } else { w.put((i == self.which) as u8 as f64) }
        }
    }
    pub fn shapes(&self) -> Option<Arc<Shapes>> {
        self.shapes.clone()
    }
    /// `dragged`: by the mouse, where the edge follows the hand and no spring.
    pub fn resize(&mut self, w: f32, h: f32, scale: f32, dragged: bool) {
        if (w, h, scale) == (self.size.0, self.size.1, self.scale) {
            return;
        }
        let first = self.size.0 == 0.0;
        self.size = (w, h);
        self.scale = scale;
        // Between many small steps it goes on: with a wait at each it would never move.
        let single = self.steps <= 0.0 || self.room.iter().all(Spring::still);
        if first || dragged || !self.blends {
            self.waits = 0.0;
        } else if self.waits <= 0.0 && single {
            self.waits = BLENDS;
        }
        self.steps = STEPS;
        for (r, to) in self.room.iter_mut().zip([w, h]) {
            r.go(to as f64);
            if first || dragged || !self.blends && r.value > to as f64 {
                r.put(to as f64);
            }
        }
        self.which = self.best((!first).then_some(self.which), BETTER);
        for (i, s) in self.weights.iter_mut().enumerate() {
            let goal = (i == self.which) as u8 as f64;
            if first { s.put(goal) } else { s.go(goal) }
        }
    }
    fn widths(&self) -> Widths {
        self.shapes.as_deref().map_or(Widths { wide: 0.7, thick: 0.25 }, Widths::from)
    }
    fn best(&self, now: Option<usize>, better: f32) -> usize {
        self.widths().best(self.size.0, self.size.1, now, better)
    }

    /// The time as it is now. What differs from what is shown begins to change.
    pub fn show(&mut self, seconds: u64, running: bool) {
        self.quiet.go(!running as u8 as f64);
        let figures = crate::run::figures(std::time::Duration::from_secs(seconds));
        self.empty.go((figures[0] == 0 && figures[1] == 0) as u8 as f64);
        let mut wait = 0.0;
        for (f, new) in self.figures.iter_mut().zip(figures).rev() {
            if f.shows == new {
                continue;
            }
            f.from = Some(match f.from.take() {
                Some(_) => Origin::Field(f.field.clone()),
                None => Origin::Figure(f.shows),
            });
            f.shows = new;
            f.way.put(0.0);
            f.way.go(1.0);
            f.wait = wait;
            wait += LATER;
        }
        if std::mem::replace(&mut self.second, seconds) == seconds {
            return;
        }
        let full = if self.water { (seconds % 60) as f64 / 60.0 } else { 0.0 };
        let pours = full < self.level.goal;
        // It goes on running out while the first seconds of the next minute already pass.
        self.level.feel = if pours || self.level.value > full + 0.03 { POUR } else { RISE };
        self.level.go(full);
        let high = (HIGH * self.room[1].value as f32 * if pours { STORM } else { 1.0 }) as f64;
        let side = if seconds.is_multiple_of(2) { 1.0 } else { -1.0 };
        // A push of this speed swings about as far as `high`.
        for (w, push) in self.waves.iter_mut().zip([side, 0.6]) {
            w.velocity += push * high * 14.0;
        }
        self.give.velocity += 1.7;
    }

    // --- Moving

    pub fn moving(&self) -> bool {
        let all = [&self.dress.2, &self.level, &self.give, &self.empty, &self.quiet];
        !all.into_iter().chain(&self.weights).chain(&self.waves).chain(&self.room).all(Spring::still)
            || self.waits > 0.0
            || self.figures.iter().any(|f| f.from.is_some())
    }
    pub fn tick(&mut self, dt: f64) {
        let calm = self.calm;
        let go = |s: &mut Spring| if calm { s.put(s.goal) } else { s.tick(dt) };
        for s in [&mut self.dress.2, &mut self.level, &mut self.empty, &mut self.quiet] {
            go(s);
        }
        self.steps -= dt;
        self.waits = if calm { 0.0 } else { self.waits - dt };
        if self.waits <= 0.0 {
            self.waits = 0.0;
            self.weights.iter_mut().chain(&mut self.room).for_each(go);
        }
        for s in self.waves.iter_mut().chain([&mut self.give]) {
            s.tick(dt);
            if calm {
                s.put(0.0);
            }
        }
        let Some(shapes) = &self.shapes else { return };
        for f in &mut self.figures {
            let Some(from) = &f.from else { continue };
            let gone = (dt - f.wait).max(0.0);
            f.wait = (f.wait - dt).max(0.0);
            if gone == 0.0 && !calm {
                continue;
            }
            if calm {
                f.way.put(1.0)
            } else {
                f.way.tick(gone)
            }
            if f.way.still() {
                shapes.still(f.shows as usize, &mut f.field);
                f.from = None;
            } else {
                let from = match from {
                    Origin::Figure(a) => From::Figure(*a as usize),
                    Origin::Field(a) => From::Field(a),
                };
                shapes.melt(from, f.shows as usize, f.way.value as f32, &mut f.field);
            }
            self.turn += 1;
            f.turn = self.turn;
        }
    }

    // --- Pictures

    pub fn picture(&self) -> Picture {
        let s = self.scale;
        let (w, h) = ((self.size.0 * s).round(), (self.size.1 * s).round());
        let widths = self.widths();
        let weights = self.weights.map(|w| w.value as f32);
        let room = self.room.map(|r| (r.value as f32).max(1.0));
        let lay: Lay = widths.between(weights, room[0], room[1]);
        let (broad, tall) = (room[0] * s, room[1] * s);
        let px = |p: Place| Place { x: p.x * s, y: p.y * s, h: p.h * s };
        let dress = Dress::between(&self.dress.0, &self.dress.1, self.dress.2.value);
        let faint = dress.ink(Ink::Faint);
        let quiet = self.quiet.value * 0.7;
        let of = |ink: Ink, faded: f64| {
            let c = dress.ink(ink);
            [0, 1].map(|i| through(c[i], faint[i], faded.clamp(0.0, 1.0)))
        };
        let hours = self.empty.value.max(quiet);
        Picture {
            w: w as i32,
            h: h as i32,
            tall,
            line: (1.5 * s).max(1.0),
            parts: std::array::from_fn(|i| Part {
                place: px(lay.figures[i]),
                turn: self.figures[i].turn,
                inks: match i {
                    0 | 1 => of(Ink::Text, hours),
                    2 | 3 => of(Ink::Text, quiet),
                    _ => of(Ink::Second, quiet),
                },
            }),
            beads: std::array::from_fn(|i| {
                let pair = i / 2;
                let mut place = px(lay.drops[pair]);
                place.y += place.h * if i % 2 == 0 { -APART } else { APART };
                Bead {
                    place,
                    give: if pair == 1 { self.give.value as f32 * if i % 2 == 0 { 1.0 } else { 0.6 } } else { 0.0 },
                    seen: lay.seen[pair].clamp(0.0, 1.0),
                    inks: of(Ink::Drop, if pair == 0 { hours } else { quiet }),
                }
            }),
            surface: Surface {
                // Without water there is no line either, not even while the window's edge is on its way.
                level: if self.level.value > 0.0 { tall * (1.0 - self.level.value as f32) } else { h.max(tall) },
                waves: self.waves.map(|w| (w.value * s as f64) as f32),
                turns: turns((room[0], room[1])),
                broad,
            },
            dress,
        }
    }

    /// Paints these parts of a picture, `w` pixels wide.
    pub fn paint(&self, picture: &Picture, px: &mut [u32], areas: &[Pixels]) {
        let Some(shapes) = self.shapes.as_deref() else { return };
        let p = picture;
        let whole = Pixels { x0: 0, y0: 0, x1: p.w, y1: p.h };
        let sea = Sea::new(p);
        let drop = self.widths().drop();
        for a in areas.iter().map(|a| a.both(whole)).filter(|a| !a.empty()) {
            for y in a.y0..a.y1 {
                let row = &mut px[(y * p.w) as usize..((y + 1) * p.w) as usize];
                sea.ground(y, &mut row[a.x0 as usize..a.x1 as usize], a.x0);
                for (part, f) in p.parts.iter().zip(&self.figures) {
                    let b = part.area(shapes).both(a);
                    if (b.y0..b.y1).contains(&y) && !b.empty() {
                        let brush = Brush::new(&sea, part.inks, y);
                        figure(shapes, f, &part.place, y, b.x0, b.x1, row, &brush);
                    }
                }
                for bead in &p.beads {
                    let b = bead.area(drop).both(a);
                    if (b.y0..b.y1).contains(&y) && !b.empty() {
                        let brush = Brush::new(&sea, bead.inks, y);
                        for x in b.x0..b.x1 {
                            let cover = bead.inside(drop, x as f32 + 0.5, y as f32 + 0.5) + 0.5;
                            brush.dab(&mut row[x as usize], x, cover);
                        }
                    }
                }
            }
        }
    }
}

/// Puts a block on a list of what to paint. Blocks may overlap, as painting one twice gives the same;
/// only those that go well into one are joined, or a strip of water and a figure would become half the window.
pub fn add_to(all: &mut Vec<Pixels>, new: Pixels) {
    if all.iter().any(|a| a.both(new) == new) {
        return;
    }
    all.retain(|a| a.both(new) != *a);
    match all.iter_mut().find(|a| a.round(new).area() <= a.area() + new.area() - a.both(new).area()) {
        Some(a) => *a = a.round(new),
        None => all.push(new),
    }
}

/// How far each drop is from the middle of its pair.
const APART: f32 = 0.19;

/// How often each of the two waves goes up and down across the window: waves of about the same
/// length in every window, and never two that fit into each other.
fn turns((w, h): (f32, f32)) -> [f32; 2] {
    let n = (w / h * 1.4).round().clamp(1.0, 5.0);
    [n, n + 1.0]
}

impl Part {
    fn area(&self, s: &Shapes) -> Pixels {
        let (hw, hh) = s.half();
        block(&self.place, hw, hh)
    }
}
fn block(p: &Place, hw: f32, hh: f32) -> Pixels {
    Pixels {
        x0: (p.x - hw * p.h).floor() as i32,
        y0: (p.y - hh * p.h).floor() as i32,
        x1: (p.x + hw * p.h).ceil() as i32,
        y1: (p.y + hh * p.h).ceil() as i32,
    }
}

impl Bead {
    fn area(&self, r: f32) -> Pixels {
        if self.seen <= 0.01 { Pixels::default() } else { block(&self.place, r * 1.6, r * 2.4) }
    }
    /// How far a point is inside, in pixels. A drop is a ball that a much smaller one above it is drawn out
    /// of. When it gives, it gets longer and thinner, as its volume stays.
    fn inside(&self, r: f32, x: f32, y: f32) -> f32 {
        let give = self.give.clamp(-0.4, 0.4);
        let r = r * self.place.h * self.seen;
        let (big, small, long) = (r * (1.0 - 0.18 * give), r * 0.3, r * (1.1 + 1.1 * give));
        // The middle of its weight is a little above that of the large ball.
        let (x, y) = (x - self.place.x, self.place.y + r * 0.24 - y);
        let (a, b) = (big - x.hypot(y), small - x.hypot(y - long));
        let near = r * 1.15;
        let k = (near - (a - b).abs()).max(0.0) / near;
        a.max(b) + k * k * near / 4.0
    }
}

impl Surface {
    /// Its height at every pixel across.
    fn across(&self, w: i32) -> Vec<f32> {
        let at = |x: i32| (x as f32 + 0.5) / self.broad * std::f32::consts::PI;
        (0..w)
            .map(|x| {
                let s = self.waves[0] * (at(x) * self.turns[0]).cos() + self.waves[1] * (at(x) * self.turns[1]).cos();
                self.level + s
            })
            .collect()
    }
    /// The rows it passes through, with its line.
    fn band(&self, line: f32) -> (i32, i32) {
        let a = self.high();
        ((self.level - a).floor() as i32 - 1, (self.level + a + line).ceil() as i32 + 1)
    }
    fn high(&self) -> f32 {
        self.waves[0].abs() + self.waves[1].abs()
    }
    /// The rows in which the water looks different at a wave than beside it.
    fn stirred(&self, tall: f32) -> i32 {
        if self.high() < 0.05 { 0 } else { (self.level + GLOW * tall).ceil() as i32 }
    }
}

impl Picture {
    /// What differs from another picture.
    pub fn changed(&self, old: &Picture, shapes: &Face) -> Vec<Pixels> {
        let whole = Pixels { x0: 0, y0: 0, x1: self.w, y1: self.h };
        if (self.w, self.h, self.tall, self.dress) != (old.w, old.h, old.tall, old.dress) {
            return vec![whole];
        }
        let Some(s) = shapes.shapes.as_deref() else { return vec![] };
        let mut out = vec![];
        let mut add = |a: Pixels, b: Pixels| {
            let r = a.round(b).both(whole);
            if !r.empty() {
                add_to(&mut out, r);
            }
        };
        for (a, b) in self.parts.iter().zip(&old.parts).filter(|(a, b)| a != b) {
            add(a.area(s), b.area(s));
        }
        let drop = shapes.widths().drop();
        for (a, b) in self.beads.iter().zip(&old.beads).filter(|(a, b)| a != b) {
            add(a.area(drop), b.area(drop));
        }
        if self.surface != old.surface {
            // A wave is seen down to where the light ends, and a new level as deep as there is water.
            let deep = if self.surface.level == old.surface.level { GLOW } else { DEEP } * self.tall;
            let rows = |s: &Surface, line: f32| {
                let (y0, y1) = s.band(line);
                Pixels { x0: 0, y0, x1: self.w, y1: y1.max((s.level + deep).ceil() as i32) }
            };
            add(rows(&self.surface, self.line), rows(&old.surface, old.line));
        }
        out
    }
    pub fn whole(&self) -> Pixels {
        Pixels { x0: 0, y0: 0, x1: self.w, y1: self.h }
    }
}

// --- Painting. Pixels are 0xAARRGGBB, with the colours already multiplied by the opacity.

fn pixel(c: Colour, opacity: f32) -> u32 {
    let of = |v: u8| (v as f32 * opacity).round() as u32;
    ((255.0 * opacity).round() as u32) << 24 | of(c[0]) << 16 | of(c[1]) << 8 | of(c[2])
}
/// Part of the way from one pixel to another, in 256 steps.
fn mixed(a: u32, b: u32, part: u32) -> u32 {
    let (p, q) = (part, 256 - part);
    let rb = ((a & 0xff00ff) * q + (b & 0xff00ff) * p + 0x800080) >> 8 & 0xff00ff;
    let ag = ((a >> 8 & 0xff00ff) * q + (b >> 8 & 0xff00ff) * p + 0x800080) & 0xff00ff00;
    rb | ag
}
fn part(cover: f32) -> u32 {
    (cover.clamp(0.0, 1.0) * 256.0 + 0.5) as u32
}

/// The ground and the water of one picture. The water is light more than paint: brightest under its surface,
/// and further down there is only the ground.
struct Sea {
    top: Vec<f32>,
    surface: Surface,
    band: (i32, i32),
    /// Down to here the depth is another one at each pixel across.
    stirred: i32,
    tall: f32,
    line: f32,
    dry: u32,
    shine: u32,
    /// For every depth in pixels: the colour, and how much the water does to a figure there.
    depths: Vec<([f32; 4], f32)>,
}
/// Which of 16 neighbours gets the brighter one of two colours first. Light that fades over hundreds of
/// pixels has only a few steps of colour in it, and they would be seen as stripes.
const MESH: [[f32; 4]; 4] =
    [[0.5, 8.5, 2.5, 10.5], [12.5, 4.5, 14.5, 6.5], [3.5, 11.5, 1.5, 9.5], [15.5, 7.5, 13.5, 5.5]];
fn meshed(c: &[f32; 4], x: i32, y: i32) -> u32 {
    let m = MESH[(y & 3) as usize][(x & 3) as usize] / 16.0;
    c.iter().fold(0, |all, v| all << 8 | (v + m) as u32)
}
impl Sea {
    fn new(p: &Picture) -> Sea {
        let o = p.dress.opacity;
        let ink = |i: Ink, at: usize| pixel(p.dress.ink(i)[at], o);
        let [dry, wet] = p.dress.ink(Ink::Ground);
        let glow = p.dress.ink(Ink::Glow)[1];
        let high = p.tall;
        let depths = (0..p.h.max(1))
            .map(|y| {
                let left = |of: f32| (1.0 - y as f32 / (of * high)).max(0.0);
                let (deep, light) = (left(DEEP).powi(2), left(GLOW).powi(2));
                let c: [f32; 3] = std::array::from_fn(|i| {
                    let water = dry[i] as f32 + (wet[i] as f32 - dry[i] as f32) * deep;
                    (water + (glow[i] as f32 - water) * light) * o
                });
                // The ground itself has no mesh.
                let c = if deep == 0.0 { c.map(f32::round) } else { c };
                ([(255.0 * o).round(), c[0], c[1], c[2]], deep)
            })
            .collect();
        let gone = p.surface.level >= p.h as f32 && p.surface.waves == [0.0; 2];
        Sea {
            top: p.surface.across(p.w),
            surface: p.surface,
            band: if gone { (p.h, p.h) } else { p.surface.band(p.line) },
            stirred: p.surface.stirred(p.tall),
            tall: p.tall,
            line: p.line,
            dry: ink(Ink::Ground, 0),
            shine: ink(Ink::Surface, 1),
            depths,
        }
    }
    /// How much of a pixel is under water.
    fn under(&self, x: i32, y: i32) -> f32 {
        (y as f32 + 1.0 - self.top[x as usize]).clamp(0.0, 1.0)
    }
    /// How deep a pixel is. The light follows the waves, and less so further down.
    fn depth(&self, x: i32, y: i32) -> usize {
        let level = y as f32 - self.surface.level;
        let deep = if y < self.stirred {
            let calm = (level / (GLOW * self.tall)).clamp(0.0, 1.0);
            level - (self.top[x as usize] - self.surface.level) * (1.0 - calm)
        } else {
            level
        };
        (deep.max(0.0) as usize).min(self.depths.len() - 1)
    }
    fn ground(&self, y: i32, row: &mut [u32], x0: i32) {
        if y < self.band.0 {
            row.fill(self.dry);
        } else if y >= self.band.1.max(self.stirred) {
            let c = &self.depths[self.depth(x0, y)].0;
            let four: [u32; 4] = std::array::from_fn(|i| meshed(c, x0 + i as i32, y));
            for some in row.chunks_mut(4) {
                some.copy_from_slice(&four[..some.len()]);
            }
        } else {
            for (x, p) in (x0..).zip(row) {
                let below = (y as f32 + 1.0 - self.top[x as usize] - self.line).clamp(0.0, 1.0);
                let water = mixed(self.shine, meshed(&self.depths[self.depth(x, y)].0, x, y), part(below));
                *p = mixed(self.dry, water, part(self.under(x, y)));
            }
        }
    }
}

/// A colour in one row of the window: one above the water, one in it.
struct Brush<'a> {
    sea: &'a Sea,
    inks: [u32; 2],
    y: i32,
    /// The whole row has one colour.
    one: Option<u32>,
}
impl<'a> Brush<'a> {
    fn new(sea: &'a Sea, inks: [Colour; 2], y: i32) -> Brush<'a> {
        let inks = inks.map(|c| pixel(c, 1.0));
        let one = if y < sea.band.0 {
            Some(inks[0])
        } else if y >= sea.band.1.max(sea.stirred) {
            Some(mixed(inks[0], inks[1], part(sea.depths[sea.depth(0, y)].1)))
        } else {
            None
        };
        Brush { sea, inks, y, one }
    }
    fn at(&self, x: i32) -> u32 {
        self.one.unwrap_or_else(|| {
            let wet = self.sea.under(x, self.y) * self.sea.depths[self.sea.depth(x, self.y)].1;
            mixed(self.inks[0], self.inks[1], part(wet))
        })
    }
    fn dab(&self, to: &mut u32, x: i32, cover: f32) {
        if cover > 0.0 {
            *to = mixed(*to, self.at(x), part(cover));
        }
    }
}

/// One row of a figure. A point that is far from every edge says how far one can go without
/// meeting any, so only the edges cost something.
fn figure(s: &Shapes, figure: &Figure, at: &Place, y: i32, x0: i32, x1: i32, row: &mut [u32], brush: &Brush) {
    let (f, melts) = (&figure.field, figure.from.is_some());
    let (_, gy) = s.at(0.0, (y as f32 + 0.5 - at.y) / at.h);
    let gy = gy.clamp(0.0, (s.ny - 1) as f32 - 0.001);
    // The two rows of the table on both sides, and how near the second one is.
    let (above, v) = (gy as usize * s.nx, gy.fract());
    let (above, below) = (&f.0[above..above + s.nx], &f.0[above + s.nx..above + 2 * s.nx]);
    let (first, step) = (s.at((0.5 - at.x) / at.h, 0.0).0, Shapes::FINE / at.h);
    let last = (s.nx - 1) as f32 - 0.001;
    let mut x = x0;
    while x < x1 {
        let gx = (first + x as f32 * step).clamp(0.0, last);
        let (i, u) = (gx as usize, gx.fract());
        let (a, b) = (above[i] + (above[i + 1] - above[i]) * u, below[i] + (below[i + 1] - below[i]) * u);
        let d = (a + (b - a) * v) * at.h;
        // Whole pixels, up to half a one from the edge.
        let free = ((d.abs() - 0.5) as i32 + 1).clamp(1, x1 - x);
        if d >= 0.5 {
            match brush.one {
                Some(c) => row[x as usize..(x + free) as usize].fill(c),
                None => (x..x + free).for_each(|x| row[x as usize] = brush.at(x)),
            }
            x += free;
        } else if d <= -0.5 {
            x += free;
        } else {
            if !melts {
                brush.dab(&mut row[x as usize], x, d + 0.5);
                x += 1;
                continue;
            }
            // Where a figure is changing, distances may grow more slowly than the way does, and the edge
            // would be a blur. Divided by how fast they grow it is one pixel wide again.
            let slope = |dx: f32, dy: f32| {
                taken(&f.0, s.nx, s.ny, gx + dx, gy + dy) - taken(&f.0, s.nx, s.ny, gx - dx, gy - dy)
            };
            let fast = (slope(0.7, 0.0).hypot(slope(0.0, 0.7)) * Shapes::FINE / 1.4).clamp(0.12, 1.0);
            brush.dab(&mut row[x as usize], x, d / fast + 0.5);
            x += 1;
        }
    }
}
/// A distance between the points of the table.
fn taken(all: &[f32], nx: usize, ny: usize, x: f32, y: f32) -> f32 {
    let (x, y) = (x.clamp(0.0, (nx - 1) as f32 - 0.001), y.clamp(0.0, (ny - 1) as f32 - 0.001));
    let (i, j) = (x as usize, y as usize);
    let (u, v) = (x - i as f32, y - j as f32);
    let at = j * nx + i;
    let (a, b) = (&all[at..at + 2], &all[at + nx..at + nx + 2]);
    (a[0] + (a[1] - a[0]) * u) * (1.0 - v) + (b[0] + (b[1] - b[0]) * u) * v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::tests::boxes;
    fn dress() -> Dress {
        Dress { inks: [[[20; 3], [40; 3]]; 7], opacity: 1.0 }
    }
    /// A new font has tables of another size. It may come at any moment: at rest, in a change, and in the very
    /// frame in which the second changes too.
    #[test]
    fn a_new_font_can_come_at_any_moment() {
        let fonts = [0.5, 0.8, 0.4].map(|w| Arc::new(boxes(w)));
        for at in 0..24 {
            let mut f = Face::new(dress());
            f.resize(200.0, 100.0, 1.0, false);
            f.cast(fonts[0].clone());
            for n in 0..70u64 {
                if n >= at && (n - at) % 7 == 0 && n < at + 30 {
                    f.cast(fonts[(1 + (n - at) / 7) as usize % 3].clone());
                }
                f.show(58 + (n + 7) / 60, true);
                f.tick(1.0 / 60.0);
                let p = f.picture();
                let mut px = vec![0; p.whole().area() as usize];
                f.paint(&p, &mut px, &[p.whole()]);
            }
        }
    }

    /// While the desktops blend a window's old picture into the new one, both have to show the same, or the
    /// figures would be seen twice: as long as that lasts, a clock whose window has changed looks as one whose
    /// window has not.
    #[test]
    fn nothing_is_seen_twice_while_the_desktop_blends() {
        let sizes = [(420.0, 200.0), (200.0, 200.0), (120.0, 48.0), (130.0, 400.0), (640.0, 360.0)];
        let paint = |f: &Face| {
            let p = f.picture();
            let mut px = vec![0; p.whole().area() as usize];
            f.paint(&p, &mut px, &[p.whole()]);
            (p.w as usize, px)
        };
        let beat = 1.0 / 60.0;
        let scale = 1.25;
        for (from, to) in sizes.iter().flat_map(|a| sizes.map(|b| (*a, b))) {
            // The water is high and moves, and a second changes meanwhile.
            let mut both = [0, 1].map(|_| {
                let mut f = Face::new(dress());
                f.resize(from.0, from.1, scale, false);
                f.cast(Arc::new(boxes(0.5)));
                for n in 0..45 {
                    f.show(30 + n / 30, true);
                    f.tick(beat);
                }
                f
            });
            both[1].resize(to.0, to.1, scale, false);
            for n in 0..(BLENDS / beat) as u64 {
                let [(w, old), (v, new)] = both.each_ref().map(paint);
                let same = old.chunks(w).zip(new.chunks(v)).all(|(a, b)| a[..w.min(v)] == b[..w.min(v)]);
                assert!(same, "picture {n} from {from:?} to {to:?} at {scale}");
                for f in &mut both {
                    f.show(31 + n / 3, true);
                    f.tick(beat);
                }
            }
            // Where the desktop does not blend, the clock is never laid out beyond the new window.
            both[0].blends = false;
            both[0].resize(to.0, to.1, scale, false);
            assert!(both[0].room.iter().zip([to.0, to.1]).all(|(r, to)| r.value <= to as f64), "{from:?} to {to:?}");
            // And it ends as a window that has always had this size.
            (0..200).for_each(|_| both[1].tick(beat));
            assert!(!both[1].moving() && both[1].picture().tall == to.1 * scale);
        }
    }

    /// A window that changes again before the clock has quite arrived is waited for too; one that changes in small
    /// steps is followed.
    #[test]
    fn single_changes_are_waited_for_and_steps_are_followed() {
        let mut f = Face::new(dress());
        f.resize(1200.0, 600.0, 1.0, false);
        f.cast(Arc::new(boxes(0.5)));
        let beat = 1.0 / 60.0;
        for w in [560.0, 1200.0] {
            f.resize(w, 600.0, 1.0, false);
            let was = f.room[0].value;
            (0..(BLENDS / beat) as u64).for_each(|_| f.tick(beat));
            assert_eq!(f.room[0].value, was, "to {w}");
            (0..30).for_each(|_| f.tick(beat));
        }
        for n in 0..60 {
            f.resize(1200.0 - 10.0 * n as f32, 600.0, 1.0, false);
            f.tick(beat);
        }
        assert!(f.room[0].value < 800.0, "{} is far behind", f.room[0].value);
    }
}
