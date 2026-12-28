//! Computes the samples, a few at a time, of all sounds that are heard at once.

use crate::voice::Luck;
use std::f64::consts::{PI, TAU};
use std::time::Instant;

/// The most sounds at once. More are left out, because cutting off an old one would crackle.
const VOICES: usize = 8;
/// The most with those that must be heard: some bells.
pub const MOST: usize = 4 * VOICES;
/// A sound is over this long after its last part, in seconds, when its filters are empty too.
const TAIL: f64 = 0.02;
/// How long a sound that has to stop takes to fade, in seconds.
pub const FADE: f64 = 0.06;
/// How long it takes to come back after a stall.
const BACK: f64 = 0.005;
/// How much of what still sounds a new drop looks at, in seconds.
const JOIN: f64 = 0.05;

/// A piece of a sound. Times are in seconds, notes in Hz.
pub struct Part {
    pub at: f64,
    pub loud: f64,
    pub is: Shape,
}
#[derive(Clone, Copy)]
pub enum Shape {
    /// A sine that glides to its note and dies away.
    Drop { note: f64, bend: f64, glide: f64, attack: f64, last: f64, second: f64 },
    /// Dark noise.
    Breath { below: f64, attack: f64, last: f64, luck: Luck },
    /// A tone that flows from one note to another, swells and is gone.
    Pour { long: f64, low: f64, high: f64, peak: f64, second: f64, air: f64, dark: f64, luck: Luck },
}

/// How much of what is above or below `hz` a one-pole filter lets through with each sample.
fn pole(hz: f64, rate: f64) -> f64 {
    1.0 - (-TAU * hz / rate).exp()
}
/// A soft beginning, without a click.
fn rise(share: f64) -> f64 {
    if share >= 1.0 { 1.0 } else { 0.5 - 0.5 * (PI * share).cos() }
}

/// What many loud sounds at once add up to stays below 1, bent softly instead of cut off. Up to ROOM nothing changes.
const ROOM: f64 = 0.7;
fn below(v: f64) -> f64 {
    let over = v.abs() - ROOM;
    if over <= 0.0 { v } else { (ROOM + (1.0 - ROOM) * (over / (1.0 - ROOM)).tanh()).copysign(v) }
}

/// A sine that goes round step by step, which costs a tenth of asking for a sine each time. Its pace
/// changes every PACE samples, a third of a millisecond.
#[derive(Clone, Copy)]
struct Wheel {
    cos: f64,
    sin: f64,
    /// How far it turns with each sample.
    by: (f64, f64),
}
const PACE: u32 = 16;
impl Wheel {
    fn at(turn: f64) -> Wheel {
        Wheel { cos: turn.cos(), sin: turn.sin(), by: (1.0, 0.0) }
    }
    fn pace(&mut self, by: f64) {
        self.by = (by.cos(), by.sin());
    }
    /// The sine, and that of its octave.
    fn next(&mut self) -> (f64, f64) {
        (self.cos, self.sin) =
            (self.cos * self.by.0 - self.sin * self.by.1, self.sin * self.by.0 + self.cos * self.by.1);
        (self.sin, 2.0 * self.sin * self.cos)
    }
}
/// How loud a part is: it rises softly and dies away.
#[derive(Clone, Copy)]
struct Hill {
    attack: f64,
    now: f64,
    falls: f64,
}
impl Hill {
    fn new(attack: f64, last: f64, rate: f64) -> Hill {
        Hill { attack: attack * rate, now: 1.0, falls: fall(last, rate) }
    }
    /// With the rise, and without.
    fn next(&mut self, i: f64) -> (f64, f64) {
        let now = self.now;
        self.now *= self.falls;
        (if i < self.attack { now * rise(i / self.attack) } else { now }, now)
    }
}
fn fall(seconds: f64, rate: f64) -> f64 {
    (-1.0 / (rate * seconds)).exp()
}

/// A part that is heard now, and where it is.
#[derive(Clone, Copy)]
struct Live {
    is: Is,
    loud: f64,
    /// The sample it is at, of how many.
    i: u32,
    of: u32,
}
#[derive(Clone, Copy)]
enum Is {
    /// `by` is how far the wheel turns with each sample at its note.
    Drop {
        wheel: Wheel,
        by: f64,
        bend: f64,
        glide: f64,
        hill: Hill,
        second: f64,
    },
    Breath {
        hill: Hill,
        a: f64,
        even: f64,
        s: [f64; 3],
        luck: Luck,
    },
    Pour {
        wheel: Wheel,
        by: f64,
        way: f64,
        bow: f64,
        second: f64,
        air: f64,
        a: f64,
        s: f64,
        luck: Luck,
    },
}
impl Live {
    fn new(part: &Part, tune: f64, rate: f64) -> Live {
        let (is, long) = match part.is {
            Shape::Drop { note, bend, glide, attack, last, second } => {
                let glide = fall(glide, rate).powi(PACE as i32);
                (
                    Is::Drop {
                        wheel: Wheel::at(0.0),
                        by: TAU * note * tune / rate,
                        bend,
                        glide,
                        hill: Hill::new(attack, last, rate),
                        second,
                    },
                    attack + 8.0 * last,
                )
            }
            Shape::Breath { below, attack, last, luck } => {
                let a = pole(below, rate);
                (
                    Is::Breath { hill: Hill::new(attack, last, rate), a, even: a.sqrt().recip(), s: [0.0; 3], luck },
                    attack + 7.0 * last,
                )
            }
            Shape::Pour { long, low, high, peak, second, air, dark, luck } => {
                let by = TAU * low * tune / rate;
                (
                    Is::Pour {
                        wheel: Wheel::at(0.0),
                        by,
                        way: (high / low).ln(),
                        bow: 0.5f64.ln() / peak.ln(),
                        second,
                        air: 1.5 * air,
                        a: pole(dark, rate),
                        s: 0.0,
                        luck,
                    },
                    long,
                )
            }
        };
        Live { is, loud: part.loud, i: 0, of: (long * rate) as u32 }
    }
    /// The next sample.
    fn next(&mut self) -> f64 {
        let (i, turns) = (f64::from(self.i), self.i.is_multiple_of(PACE));
        self.i += 1;
        self.loud
            * match &mut self.is {
                Is::Drop { wheel, by, bend, glide, hill, second } => {
                    if turns {
                        wheel.pace(*by * (1.0 + *bend));
                        *bend *= *glide;
                    }
                    let ((v, octave), (loud, now)) = (wheel.next(), hill.next(i));
                    loud * (v + *second * now * octave)
                }
                Is::Breath { hill, a, even, s, luck } => {
                    let mut v = luck.next();
                    for s in s {
                        *s += *a * (v - *s);
                        v = *s;
                    }
                    hill.next(i).0 * v * *even
                }
                Is::Pour { wheel, by, way, bow, second, air, a, s, luck } => {
                    let x = i / f64::from(self.of);
                    if turns {
                        wheel.pace(*by * (*way * rise(x * 1.35)).exp());
                    }
                    let (v, octave) = wheel.next();
                    *s += *a * (luck.next() - *s);
                    (PI * x.powf(*bow)).sin().powi(2) * (v + *second * octave + *air * *s)
                }
            }
    }
    /// Turns a drop so that it is in step with what still sounds. Otherwise the two would cancel each other for a
    /// moment, which is heard as a small tick.
    fn join<'a>(&mut self, others: impl Iterator<Item = (f64, &'a Live)>, rate: f64) {
        let (mut across, mut along) = (0.0, 0.0);
        for (gain, other) in others.filter(|(_, o)| !matches!(o.is, Is::Breath { .. })) {
            let (mut me, mut other) = (*self, *other);
            for i in 0..self.of.min(other.of - other.i).min((JOIN * rate) as u32) {
                me.next();
                let Is::Drop { wheel, hill, .. } = &me.is else { return };
                let v = gain * other.next() * rise(f64::from(i) / hill.attack);
                (across, along) = (across + v * wheel.cos, along + v * wheel.sin);
            }
        }
        if let Is::Drop { wheel, .. } = &mut self.is {
            *wheel = Wheel::at(f64::atan2(across, along));
        }
    }
}

/// A sound that waits to be heard, or is.
pub struct Sound {
    /// The next one is the last.
    parts: Vec<Part>,
    live: Vec<Live>,
    /// Above this many Hz there is little.
    soft: f64,
    /// A hair higher or lower.
    tune: f64,
    gain: f64,
    /// Left and right.
    side: [f64; 2],
    /// It is heard however many there are, and may come later than others.
    pub must: bool,
    pub asked: Instant,
    /// Samples since it began, and since it had nothing more to play.
    i: u64,
    rest: f64,
    /// What it is faded with, once it has to stop, and what is left of it.
    left: f64,
    stops: bool,
    /// The filters: twice below `soft`, once above 120 Hz. `poles` is how much each lets through, at the rate `of`.
    s: [f64; 3],
    poles: [f64; 2],
    of: f64,
}
impl Sound {
    pub fn new(mut parts: Vec<Part>, soft: f64, tune: f64, must: bool) -> Box<Sound> {
        // Those at the same moment stay in the order they were written.
        parts.reverse();
        parts.sort_by(|a, b| b.at.total_cmp(&a.at));
        let live = Vec::with_capacity(parts.len());
        Box::new(Sound {
            parts,
            live,
            soft,
            tune,
            gain: 1.0,
            side: [1.0; 2],
            must,
            asked: Instant::now(),
            i: 0,
            rest: 0.0,
            left: 1.0,
            stops: false,
            s: [0.0; 3],
            poles: [0.0; 2],
            of: 0.0,
        })
    }
    #[cfg(test)]
    pub fn shapes(&self) -> impl Iterator<Item = Shape> {
        self.parts.iter().rev().map(|p| p.is)
    }
    /// The far side gets softer, the near one no louder.
    pub fn loud(&mut self, gain: f64, side: f64) {
        self.gain = gain;
        self.side = [1.0 - side.max(0.0), 1.0 + side.min(0.0)];
    }
    fn next(&mut self, rate: f64) -> f64 {
        let (mut v, mut over) = (0.0, false);
        for l in &mut self.live {
            v += l.next();
            over |= l.i >= l.of;
        }
        if over {
            self.live.retain(|l| l.i < l.of);
        }
        if self.of != rate {
            (self.poles, self.of) = ([pole(self.soft, rate), pole(120.0, rate)], rate);
        }
        let [soft, low] = self.poles;
        let [s, t, b] = &mut self.s;
        *s += soft * (v - *s);
        *t += soft * (*s - *t);
        *b += low * (*t - *b);
        self.i += 1;
        self.rest = if self.live.is_empty() && self.parts.is_empty() { self.rest + 1.0 / rate } else { 0.0 };
        if self.stops {
            self.left -= 1.0 / (FADE * rate);
        }
        self.gain * if self.stops { rise(self.left.max(0.0)) } else { 1.0 } * (*t - *b)
    }
    fn over(&self) -> bool {
        self.rest > TAIL || self.left <= 0.0
    }
}

pub struct Mixer {
    rate: f64,
    /// Below 1 while it comes back after a stall.
    back: f64,
    /// Boxed, as they come from another thread: this one, which must not wait, then allocates nothing.
    #[expect(clippy::vec_box)]
    sounds: Vec<Box<Sound>>,
}
impl Mixer {
    pub fn new(rate: f64) -> Mixer {
        // So that it never has to grow while it plays.
        Mixer { rate, back: 1.0, sounds: Vec::with_capacity(MOST) }
    }
    /// Another speaker has another rate. What sounds just then goes on a little higher or lower, and what is still to
    /// come stays on its moment.
    pub fn at(&mut self, rate: f64) {
        for s in &mut self.sounds {
            s.i = (s.i as f64 * rate / self.rate).round() as u64;
        }
        self.rate = rate;
    }
    /// `over` gets it if there are too many. Here and below that decides what becomes of a sound: this never drops one.
    pub fn add(&mut self, sound: Box<Sound>, over: &mut impl FnMut(Box<Sound>)) {
        if self.sounds.len() < VOICES || sound.must && self.sounds.len() < MOST {
            self.sounds.push(sound);
        } else {
            over(sound);
        }
    }
    /// Everything fades.
    pub fn hush(&mut self) {
        for s in &mut self.sounds {
            s.stops = true;
        }
    }
    /// The machine stood still for a moment, and what sounds was cut off. It comes back softly, or that would be a second tick.
    pub fn stalled(&mut self) {
        self.back = 0.0;
    }
    pub fn silent(&self) -> bool {
        self.sounds.is_empty()
    }
    /// The next sample, left and right. `over` gets the sounds that end with it.
    pub fn next(&mut self, over: &mut impl FnMut(Box<Sound>)) -> [f32; 2] {
        for k in 0..self.sounds.len() {
            let (rate, i) = (self.rate, self.sounds[k].i as f64);
            while let Some(part) = self.sounds[k].parts.pop_if(|p| p.at * rate <= i) {
                let mut new = Live::new(&part, self.sounds[k].tune, self.rate);
                let ours = self.sounds[k].gain.max(1e-9);
                new.join(self.sounds.iter().flat_map(|s| s.live.iter().map(move |l| (s.gain / ours, l))), self.rate);
                self.sounds[k].live.push(new);
            }
        }
        let mut out = [0.0; 2];
        for s in &mut self.sounds {
            let v = s.next(self.rate);
            out = [out[0] + v * s.side[0], out[1] + v * s.side[1]];
        }
        let mut k = 0;
        while k < self.sounds.len() {
            if self.sounds[k].over() { over(self.sounds.remove(k)) } else { k += 1 }
        }
        if self.back < 1.0 {
            out = out.map(|v| v * rise(self.back));
            self.back += 1.0 / (BACK * self.rate);
        }
        out.map(|v| below(v) as f32)
    }
    pub fn fill(&mut self, out: &mut [[f32; 2]], over: &mut impl FnMut(Box<Sound>)) {
        for frame in out {
            *frame = if self.sounds.is_empty() { [0.0; 2] } else { self.next(over) };
        }
    }
}

/// How loud a sound is to the ear: its A-weighted energy over a tenth of a second, in dB.
pub fn level(sound: Box<Sound>) -> f64 {
    const RATE: f64 = 48_000.0;
    let mut mixer = Mixer::new(RATE);
    mixer.add(sound, &mut drop);
    let (mut ear, mut sum) = (Ear::new(RATE), 0.0);
    while !mixer.silent() {
        sum += ear.hear(f64::from(mixer.next(&mut drop)[0])).powi(2);
    }
    10.0 * (sum / (RATE / 10.0) + 1e-20).log10()
}
/// The A-weighting curve: what an ear makes of soft sounds. Four filters that take away what is low, and two for what is high.
pub struct Ear {
    low: [(f64, f64); 4],
    high: [(f64, f64); 2],
}
impl Ear {
    pub fn new(rate: f64) -> Ear {
        Ear {
            low: [20.6, 20.6, 107.7, 737.9].map(|hz| (pole(hz, rate), 0.0)),
            high: [12194.0; 2].map(|hz| (pole(hz, rate), 0.0)),
        }
    }
    pub fn hear(&mut self, mut v: f64) -> f64 {
        for (a, s) in &mut self.low {
            *s += *a * (v - *s);
            v -= *s;
        }
        for (a, s) in &mut self.high {
            *s += *a * (v - *s);
            v = *s;
        }
        // So that a tone of 1000 Hz keeps its loudness.
        v * 1.336
    }
}
