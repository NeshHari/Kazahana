//! Motion: the parts of seseragi/water.mjs that a window needs, in Rust. seseragi/MOTION.md
//! says why it is built so. The numbers in the tests come from the original, and those of
//! seseragi/tests/motion.json hold here as they do for the island and the desktops.
//! Not here, because nothing in the window is drawn with them: honey, ooze, wobble, ripple, waves.
use std::cell::RefCell;

/// A character: how long it takes to settle, in seconds, and how far it swings past
/// its goal the first time, as a share of the way.
pub type Feel = (f64, f64);
/// Colour and opacity.
pub const STILL: Feel = (0.33, 0.0);
/// Large things.
pub const CALM: Feel = (0.43, 0.0);
/// The usual: a soft give past the goal.
pub const FLOW: Feel = (0.4, 0.035);
/// Small things that land.
pub const DROP: Feel = (0.56, 0.09);
/// Under a finger.
pub const SNAP: Feel = (0.2, 0.001);
/// All notes, and back into one.
pub const OVERVIEW: Feel = (0.38, 0.0015);
/// What appears.
pub const OPEN: Feel = (0.36, 0.01);
/// What gives way and comes back thick.
pub const HONEY: Feel = (0.34, 0.0);
/// Windows moving and resizing.
pub const TILE: Feel = (0.35, 0.005);
/// What only fades.
pub const FADE: Feel = (0.53, 0.0);
/// A desktop's own notices.
pub const NOTICE: Feel = (0.41, 0.07);
/// How strongly the things in a row hold on to their neighbours, see `together`.
pub const LINK: f64 = 0.6;

const SETTLED: f64 = 0.01;

fn ratio(swing: f64) -> f64 {
    if swing <= 0.0 {
        return 1.0;
    }
    let l = swing.min(0.9).ln();
    -l / (std::f64::consts::PI.powi(2) + l * l).sqrt()
}

/// The exact way of a unit mass on a spring, dt seconds on, d from its goal. A slow
/// frame lands where it should, and nothing can blow up.
fn exact(d: f64, v: f64, w: f64, z: f64, dt: f64) -> (f64, f64) {
    let fade = (-z * w * dt).exp();
    if z > 0.9999 {
        let b = v + w * d;
        return ((d + b * dt) * fade, (v - w * b * dt) * fade);
    }
    let wd = w * (1.0 - z * z).sqrt();
    let (s, c) = (wd * dt).sin_cos();
    let b = (v + z * w * d) / wd;
    (fade * (d * c + b * s), fade * (v * c - (w * d + z * v) * w / wd * s))
}

thread_local!(static TUNED: RefCell<Vec<(Feel, (f64, f64))>> = const { RefCell::new(Vec::new()) });

/// Natural frequency and damping ratio of a character.
fn tune(feel: Feel) -> (f64, f64) {
    TUNED.with_borrow_mut(|all| {
        if let Some((_, t)) = all.iter().find(|(f, _)| *f == feel) {
            return *t;
        }
        let z = ratio(feel.1.clamp(0.0, 0.9));
        let (mut lo, mut hi) = (0.0, 400.0);
        for _ in 0..60 {
            let m = (lo + hi) / 2.0;
            let (d, v) = exact(1.0, 0.0, 1.0, z, m);
            if d.hypot(v) > SETTLED { lo = m } else { hi = m }
        }
        let t = (if feel.0 > 0.0 { hi / feel.0 } else { 0.0 }, z);
        all.push((feel, t));
        t
    })
}

pub fn step(value: f64, velocity: f64, goal: f64, feel: Feel, dt: f64) -> (f64, f64) {
    if feel.0 <= 0.0 {
        return (goal, 0.0);
    }
    let (w, z) = tune(feel);
    let (d, v) = exact(value - goal, velocity, w, z, dt);
    (goal + d, v)
}

/// One step towards a goal that is itself on its way, as under a finger: it went from `had` to
/// `goal` in these dt seconds. Told how it moves, a spring goes along instead of staying behind.
pub fn follow(value: f64, velocity: f64, had: f64, goal: f64, feel: Feel, dt: f64) -> (f64, f64) {
    if feel.0 <= 0.0 || dt <= 0.0 {
        return (goal, 0.0);
    }
    let ((w, z), pace) = (tune(feel), (goal - had) / dt);
    let (d, v) = exact(value - had, velocity - pace, w, z, dt);
    (goal + d, v + pace)
}

/// One step for a row of things, each on its own way and each tied to its neighbours, so that
/// one that is pushed pulls the next along. Every independent way of the row is solved exactly.
pub fn together(values: &mut [f64], velocities: &mut [f64], goals: &[f64], feel: Feel, link: f64, dt: f64) {
    let n = goals.len();
    if feel.0 <= 0.0 {
        values.copy_from_slice(goals);
        velocities.fill(0.0);
        return;
    }
    let ((w, z), pi) = (tune(feel), std::f64::consts::PI);
    let (mut x, mut v) = (goals.to_vec(), vec![0.0; n]);
    for m in 0..n {
        let scale = (if m == 0 { 1.0 } else { 2.0 } / n as f64).sqrt();
        let row = |i: usize| scale * (pi * m as f64 * (i as f64 + 0.5) / n as f64).cos();
        let (d, u) =
            (0..n).fold((0.0, 0.0), |a, i| (a.0 + row(i) * (values[i] - goals[i]), a.1 + row(i) * velocities[i]));
        if d == 0.0 && u == 0.0 {
            continue;
        }
        let bend = 2.0 - 2.0 * (pi * m as f64 / n as f64).cos();
        let (d, u) = exact(d, u, w * (1.0 + link.max(0.0) * bend).sqrt(), z, dt);
        for i in 0..n {
            x[i] += row(i) * d;
            v[i] += row(i) * u;
        }
    }
    values.copy_from_slice(&x);
    velocities.copy_from_slice(&v);
}

/// Whether a size that changed by this much has jumped. `calm`: it stood still until now. If it was
/// already moving, it has to change seven times as much to count as a jump.
pub fn leapt(by: f64, calm: bool, leap: f64) -> bool {
    by.abs() > if calm { leap } else { 7.0 * leap }
}

/// One value on a spring.
#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub value: f64,
    pub velocity: f64,
    pub goal: f64,
    pub feel: Feel,
    epsilon: f64,
}

impl Spring {
    /// `epsilon` is a difference too small to see: a small part of a pixel, or of 1.
    pub fn new(value: f64, feel: Feel, epsilon: f64) -> Spring {
        Spring { value, velocity: 0.0, goal: value, feel, epsilon }
    }
    pub fn go(&mut self, goal: f64) {
        self.goal = goal;
    }
    pub fn put(&mut self, value: f64) {
        self.value = value;
        self.goal = value;
        self.velocity = 0.0;
    }
    /// Moves value and goal alike, when what they are measured from has moved.
    pub fn shift(&mut self, by: f64) {
        self.value += by;
        self.goal += by;
    }
    pub fn still(&self) -> bool {
        self.value == self.goal && self.velocity == 0.0
    }
    pub fn tick(&mut self, dt: f64) {
        if self.still() {
            return;
        }
        (self.value, self.velocity) = step(self.value, self.velocity, self.goal, self.feel, dt);
        if (self.value - self.goal).abs() < self.epsilon && self.velocity.abs() < self.epsilon * 20.0 {
            self.put(self.goal);
        }
    }
}

/// Turns the uneven time between two frames into whole refreshes of the screen, and corrects
/// the error bit by bit. A stall counts as no time at all.
pub struct Pacer {
    beat: f64,
    ticks: Vec<f64>,
    debt: f64,
    fresh: bool,
}
const LAST: usize = 9;
const STALL: f64 = 2.5 / 60.0;
const LOOSE: f64 = 0.4;
const CHANGE: f64 = 0.15;

impl Default for Pacer {
    fn default() -> Self {
        Pacer { beat: 1.0 / 60.0, ticks: vec![], debt: 0.0, fresh: true }
    }
}

impl Pacer {
    /// Movement starts after a rest, so the time since the last frame means nothing.
    pub fn rested(&mut self) {
        self.fresh = true;
        self.debt = 0.0;
    }
    pub fn pace(&mut self, seconds: f64) -> f64 {
        if self.fresh || seconds <= 0.0 {
            self.fresh = false;
            return self.beat;
        }
        self.ticks.push(seconds);
        if self.ticks.len() > LAST {
            self.ticks.remove(0);
        }
        let mut order = self.ticks.clone();
        order.sort_by(f64::total_cmp);
        let mid = order[order.len() / 2];
        let (mut time, mut beats, mut on) = (0.0, 0.0, 0);
        for &t in &self.ticks {
            let n = (t / mid).round();
            if (1.0..=4.0).contains(&n) && (t - n * mid).abs() < LOOSE * mid {
                time += t;
                beats += n;
                on += 1;
            }
        }
        let even = on * 4 >= self.ticks.len() * 3;
        let beat = if even && beats > 0.0 { time / beats } else { mid };
        if self.ticks.len() >= 3 {
            self.beat += (beat - self.beat) * if (beat - self.beat).abs() < 0.1 * self.beat { 0.2 } else { 1.0 };
        }
        if seconds > STALL.max(self.beat * 2.5) {
            self.debt = 0.0;
            return self.beat;
        }
        let n = (seconds / self.beat).round();
        let step = if even && n >= 1.0 && (seconds - n * self.beat).abs() < LOOSE * self.beat {
            n * self.beat
        } else {
            seconds
        };
        self.debt += seconds - step;
        let back = (self.debt * CHANGE).max(-step / 2.0);
        self.debt -= back;
        step + back
    }
}

/// How far something released at this speed, in units a second, glides on through water.
pub fn glide(velocity: f64) -> f64 {
    const DRAG: f64 = 0.5;
    const GRIP: f64 = 200.0;
    let (v, g) = (velocity.abs(), GRIP * DRAG);
    velocity.signum() * DRAG * (v - g * (v / g).ln_1p())
}

/// The one of `points` that a throw from `value` at `velocity` is meant for.
pub fn nearest(value: f64, velocity: f64, points: &[f64]) -> Option<f64> {
    let end = value + glide(velocity);
    points.iter().copied().min_by(|a, b| (a - end).abs().total_cmp(&(b - end).abs()))
}

/// Pulled past the end: every bit further gives less, and the whole never reaches `size`.
pub fn rubber(over: f64, size: f64) -> f64 {
    if size <= 0.0 {
        return 0.0;
    }
    over.signum() * size * -(-over.abs() * 0.55 / size).exp_m1()
}

/// x between low and high; past either it gives way less and less, up to `give`.
pub fn between(x: f64, low: f64, high: f64, give: f64) -> f64 {
    let past = if x < low {
        x - low
    } else if x > high {
        x - high
    } else {
        return x;
    };
    x.min(high).max(low) + rubber(past, give)
}

/// The speed of a finger, from where it was in the last moment.
#[derive(Default, Clone)]
pub struct Hand {
    at: Vec<(f64, f64)>,
}
impl Hand {
    pub fn touched(&mut self, x: f64, t: f64) {
        self.at.push((t, x));
        while self.at.len() > 2 && t - self.at[0].0 > 0.08 {
            self.at.remove(0);
        }
    }
    pub fn speed(&self, t: f64) -> f64 {
        let mut at: Vec<_> = self.at.iter().copied().filter(|p| t - p.0 <= 0.08).collect();
        let Some(&end) = at.last() else { return 0.0 };
        // A finger that rests before it lifts has no speed left.
        if t - end.0 > 0.02 {
            at.push((t, end.1));
        }
        let n = at.len() as f64;
        let (mt, mx) = (at.iter().map(|p| p.0).sum::<f64>() / n, at.iter().map(|p| p.1).sum::<f64>() / n);
        let tt: f64 = at.iter().map(|p| (p.0 - mt).powi(2)).sum();
        let tx: f64 = at.iter().map(|p| (p.0 - mt) * (p.1 - mx)).sum();
        if tt > 1e-6 { tx / tt } else { 0.0 }
    }
}

// Halfway between two colours in red, green and blue is often a dull one. In OKLab
// (Björn Ottosson, 2020) equal steps look equal.
fn to_lab([r, g, b]: [f64; 3]) -> [f64; 3] {
    let f = |c: f64| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
    let (r, g, b) = (f(r), f(g), f(b));
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    [
        0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
        1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
        0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s,
    ]
}
fn from_lab([ll, a, b]: [f64; 3]) -> [f64; 3] {
    let l = (ll + 0.3963377774 * a + 0.2158037573 * b).powi(3);
    let m = (ll - 0.1055613458 * a - 0.0638541728 * b).powi(3);
    let s = (ll - 0.0894841775 * a - 1.2914855480 * b).powi(3);
    [
        4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
        -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
        -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s,
    ]
    .map(|c| {
        let x = c.clamp(0.0, 1.0);
        if x <= 0.0031308 { x * 12.92 } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 }
    })
}
/// The colour a share of the way from one to the other.
pub fn blend(from: [f64; 3], to: [f64; 3], part: f64) -> [f64; 3] {
    let (p, a, b) = (part.clamp(0.0, 1.0), to_lab(from), to_lab(to));
    from_lab([0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * p))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn near(a: &[f64], b: &[f64]) {
        assert_eq!(a.len(), b.len());
        // The moment a spring settles is found by a search, and where that ends depends on the last
        // digits of a sine, which differ from machine to machine.
        for (x, y) in a.iter().zip(b) {
            assert!((x - y).abs() <= 1e-7 * y.abs().max(1.0), "{x} is not {y}: {a:?}");
        }
    }
    fn run(feel: Feel) -> Vec<f64> {
        let (mut x, mut v, mut o) = (0.0, 0.0, vec![]);
        for i in 0..12 {
            (x, v) = step(x, v, 100.0, feel, 1.0 / 60.0);
            if i % 4 == 3 {
                o.extend([x, v]);
            }
        }
        o
    }
    #[test]
    fn springs_go_as_in_seseragi() {
        near(
            &run(STILL),
            &[
                41.054220610306686,
                727.1202405099643,
                77.12563095209548,
                356.15040092038254,
                92.33138653567482,
                130.8343871573305,
            ],
        );
        near(
            &run(CALM),
            &[
                29.353243133340882,
                594.0060594797966,
                63.54247012731094,
                403.5633805523827,
                83.38320466875602,
                205.63351104384645,
            ],
        );
        near(
            &run(FLOW),
            &[
                38.05918098926293,
                788.4991285342531,
                81.57150940518613,
                462.9933061409416,
                100.29259116410947,
                130.38845355731038,
            ],
        );
        near(
            &run(DROP),
            &[
                25.265327481463927,
                605.7141933079608,
                66.29883548002448,
                558.5065073907564,
                95.23866301281126,
                301.71278522553195,
            ],
        );
        near(
            &run(SNAP),
            &[
                60.25579799269842,
                864.7023799645107,
                93.28501292021188,
                212.94315448616473,
                99.5674923755004,
                25.871857655568792,
            ],
        );
        near(
            &run(OVERVIEW),
            &[
                27.148094229895136,
                581.9894873823497,
                62.40763658472684,
                435.6029890796126,
                84.20082371339733,
                227.4752793170162,
            ],
        );
        near(
            &run(OPEN),
            &[
                30.05797059149036,
                643.5652816539535,
                68.35345250871147,
                458.3464624859576,
                90.16709431848209,
                209.5232047994916,
            ],
        );
    }
    /// What seseragi/build writes for all that move as the island does.
    #[test]
    fn it_goes_as_everything_else_does() {
        let all: serde_json::Value =
            serde_json::from_str(include_str!("../../../../seseragi/tests/motion.json")).unwrap();
        let n = |v: &serde_json::Value| v.as_f64().unwrap();
        let list = |v: &serde_json::Value| v.as_array().unwrap().iter().map(n).collect::<Vec<_>>();
        let close = |a: f64, b: f64, e: f64, what: &str| assert!((a - b).abs() < e, "{what}: {a} is not {b}");
        assert_eq!(n(&all["settled"]), SETTLED);
        let mine = [
            ("still", STILL),
            ("calm", CALM),
            ("flow", FLOW),
            ("drop", DROP),
            ("snap", SNAP),
            ("honey", HONEY),
            ("tile", TILE),
            ("overview", OVERVIEW),
            ("open", OPEN),
            ("fade", FADE),
            ("notice", NOTICE),
        ];
        let feels = all["feels"].as_object().unwrap();
        assert_eq!(feels.len(), mine.len(), "a character is missing here, or there");
        for (name, feel) in mine {
            let f = &feels[name];
            assert_eq!((n(&f["settle"]), n(&f["swing"])), feel, "{name}");
            let (w, z) = tune(feel);
            close(w, n(&f["frequency"]), 1e-5, name);
            close(z, n(&f["ratio"]), 1e-5, name);
            for at in f["path"].as_array().unwrap() {
                let at = list(at);
                close(step(0.0, 0.0, 1.0, feel, at[0]).0, at[1], 1e-5, name);
            }
        }
        let row = &all["row"];
        assert_eq!(n(&row["link"]), LINK);
        for at in row["at"].as_array().unwrap() {
            let (mut x, goals) = (list(&row["from"]), list(&row["goals"]));
            let mut v = vec![0.0; x.len()];
            together(&mut x, &mut v, &goals, (n(&row["settle"]), n(&row["swing"])), LINK, n(&at[0]));
            for (a, b) in x.iter().zip(list(&at[1])) {
                close(*a, b, 1e-3, "a row");
            }
        }
        for at in all["glide"]["at"].as_array().unwrap() {
            close(glide(n(&at[0])), n(&at[1]), 1e-3, "glide");
        }
        for at in all["rubber"]["at"].as_array().unwrap() {
            close(rubber(n(&at[0]), n(&all["rubber"]["size"])), n(&at[1]), 1e-3, "rubber");
        }
    }
    #[test]
    fn what_follows_does_not_stay_behind() {
        let (mut x, mut v, mut had) = (0.0, 0.0, 0.0);
        for i in 1..60 {
            let goal = i as f64 * 5.0;
            (x, v) = follow(x, v, had, goal, SNAP, 1.0 / 60.0);
            had = goal;
        }
        assert!((x - had).abs() < 0.01, "{x} is behind {had}");
        assert_eq!(nearest(0.0, 1000.0, &[0.0, 300.0, 900.0]), Some(300.0));
        assert!(leapt(20.0, true, 6.0) && !leapt(20.0, false, 6.0) && !leapt(-5.0, true, 6.0));
    }
    #[test]
    fn hands_and_ends_go_as_in_seseragi() {
        near(
            &[0.0, 100.0, -900.0, 4000.0].map(glide),
            &[0.0, 15.342640972002734, -334.87074535029774, 1814.3213966647845],
        );
        near(
            &[-50.0, 0.0, 80.0, 900.0].map(|v| rubber(v, 120.0)),
            &[-24.57648122458491, 0.0, 36.83512558962702, 118.0603806494201],
        );
        near(
            &[-30.0, 50.0, 180.0].map(|x| between(x, 0.0, 100.0, 40.0)),
            &[-13.520272132366639, 50.0, 126.68515665207681],
        );
        let mut h = Hand::default();
        for (t, x) in [(0.0, 0.0), (0.01, 8.0), (0.02, 19.0), (0.03, 31.0), (0.04, 42.0)] {
            h.touched(x, t);
        }
        near(&[h.speed(0.041), h.speed(0.09)], &[1070.0, 374.74226804123714]);
    }
    #[test]
    fn the_clock_goes_as_in_seseragi() {
        let mut p = Pacer::default();
        let s = [
            0.016, 0.0171, 0.0166, 0.0160, 0.0333, 0.0167, 0.2, 0.0168, 0.0083, 0.0084, 0.0083, 0.0083, 0.0083, 0.0083,
            0.0083, 0.0083,
        ];
        near(
            &s.map(|s| p.pace(s)),
            &[
                0.016666666666666666,
                0.016731666666666666,
                0.016711916666666667,
                0.016588129166666667,
                0.033228709791666665,
                0.01660415665625,
                0.016629893333333333,
                0.01665761318095238,
                0.008321358022857142,
                0.008418154319428571,
                0.008315431171514285,
                0.008313116495787143,
                0.00834384132911138,
                0.00833752666820621,
                0.008330973565411178,
                0.008325021581881552,
            ],
        );
    }
    #[test]
    fn colours_go_as_in_seseragi() {
        near(
            &blend([0.8, 0.65, 0.97], [0.1, 0.3, 0.2], 0.4),
            &[0.5211194661964837, 0.5127768942714327, 0.6456252385525507],
        );
    }
    #[test]
    fn a_spring_comes_to_rest_where_it_should() {
        let mut s = Spring::new(0.0, FLOW, 0.01);
        s.go(300.0);
        let mut n = 0;
        while !s.still() {
            s.tick(1.0 / 60.0);
            n += 1;
            assert!(n < 120);
        }
        assert_eq!(s.value, 300.0);
    }
}
