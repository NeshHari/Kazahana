//! The score: which notes each sound has, and when. Every note is one of a scale: C D E G A, unless a line
//! names another (`Scale`). So whatever follows whatever sounds like a tune, and a list is a line that falls
//! or rises. What has a rhythm keeps to the song's too.
//!
//! To add a sound: a line in `SOUNDS`, and its notes in `notes`.

use crate::mixer::{Part, Shape, Sound};
use crate::voice::{DRIFT, LOW, Luck, SETS, Voice};

const D4: f64 = 293.665;
const E4: f64 = 329.628;
const G4: f64 = 391.995;
const A4: f64 = 440.0;
const C5: f64 = 523.251;
const D5: f64 = 587.330;
const E5: f64 = 659.255;
const G5: f64 = 783.991;
/// The notes of a list, from low to high: step1 to step8.
pub const STEPS: [f64; 8] = [D4, E4, G4, A4, C5, D5, E5, G5];
/// A thirty-second of the song, which has 112 beats a minute, in seconds.
const BEAT: f64 = 60.0 / 112.0 / 8.0;

/// How loud each is beside a press, in dB as the ear hears it.
const SOUNDS: [(&str, f64); 16] = [
    ("press", 0.0),
    ("release", -8.0),
    ("choose", 0.0),
    ("open", -4.0),
    ("close", -5.0),
    ("overview", -3.0),
    ("on", -1.0),
    ("off", -2.0),
    ("next", -5.0),
    ("previous", -5.0),
    ("burst", -3.0),
    ("splash", -2.0),
    ("take", -1.0),
    ("done", 1.0),
    ("notice", 2.0),
    ("no", -2.0),
];
const STEP: f64 = -7.0;
/// A list is finished. It is heard however much was just before.
pub const DONE: &str = "done";
/// The sound of timers and alarms, at its full volume. It is the same in every set, and not of water.
pub const BELL: &str = "bell";
const BELL_LOUD: f64 = 37.3;

/// The notes there are. One that is written and is not among them goes to the nearest that is, the higher of two.
pub struct Scale([bool; 12]);
impl Default for Scale {
    fn default() -> Scale {
        Scale::named("C D E G A").unwrap()
    }
}
impl Scale {
    /// From names such as "D E G A" or "F# Bb".
    pub fn named(names: &str) -> Option<Scale> {
        let mut has = [false; 12];
        for name in names.split_whitespace() {
            let (letter, sign) = name.split_at_checked(1)?;
            let at = match letter {
                "C" => 0,
                "D" => 2,
                "E" => 4,
                "F" => 5,
                "G" => 7,
                "A" => 9,
                "B" => 11,
                _ => return None,
            };
            has[match sign {
                "" => at,
                "#" => (at + 1) % 12,
                "b" => (at + 11) % 12,
                _ => return None,
            }] = true;
        }
        has.contains(&true).then_some(Scale(has))
    }
    fn has(&self, midi: i32) -> bool {
        self.0[midi.rem_euclid(12) as usize]
    }
    fn near(&self, note: f64) -> f64 {
        let midi = (69.0 + 12.0 * (note / A4).log2()).round() as i32;
        let by = (0..12).flat_map(|n| [n, -n]).find(|by| self.has(midi + by)).unwrap_or(0);
        note * 2f64.powf(f64::from(by) / 12.0)
    }
    /// The notes of a list: eight in a row, from the first at or above the lowest of STEPS.
    fn step(&self, name: &str) -> Option<f64> {
        let nth = STEPS.iter().position(|s| Some(*s) == step(name))?;
        let midi = (62..).filter(|m| self.has(*m)).nth(nth)?;
        Some(A4 * 2f64.powf(f64::from(midi - 69) / 12.0))
    }
}
fn step(name: &str) -> Option<f64> {
    STEPS.get(name.strip_prefix("step")?.parse::<usize>().ok()?.checked_sub(1)?).copied()
}
/// Every sound of a set.
pub fn names() -> impl Iterator<Item = String> {
    (1..=STEPS.len()).map(|n| format!("step{n}")).chain(SOUNDS.iter().map(|(name, _)| name.to_string()))
}
/// Whether there is such a kind in such a set. "up" and "down" become steps (turns.rs).
pub fn knows(set: &str, kind: &str) -> bool {
    if set.is_empty() {
        return kind == BELL;
    }
    SETS.iter().any(|(s, _)| *s == set)
        && (matches!(kind, "up" | "down") || step(kind).is_some() || SOUNDS.iter().any(|(s, _)| *s == kind))
}
pub fn loudness(name: &str) -> f64 {
    if name == BELL {
        return BELL_LOUD;
    }
    SOUNDS.iter().find(|(s, _)| *s == name).map_or(STEP, |(_, loud)| *loud)
}

/// The sheet a sound is written on. `deep`, `long` and `wet` are what this one has of each.
struct Sheet<'a> {
    v: &'a Voice,
    luck: &'a mut Luck,
    scale: &'a Scale,
    deep: f64,
    long: f64,
    wet: f64,
    parts: Vec<Part>,
}
/// One drop. Everything but its note is a share of what the voice says.
#[derive(Clone, Copy)]
struct Drip {
    note: f64,
    loud: f64,
    long: f64,
    wet: f64,
    bend: f64,
    /// How much longer it takes to be there.
    slow: f64,
}
fn drip(note: f64, loud: f64) -> Drip {
    Drip { note, loud, long: 1.0, wet: 1.0, bend: 1.0, slow: 1.0 }
}
impl Drip {
    fn long(self, long: f64) -> Drip {
        Drip { long, ..self }
    }
    fn wet(self, wet: f64) -> Drip {
        Drip { wet, ..self }
    }
    fn dry(self) -> Drip {
        self.wet(0.0)
    }
    fn bend(self, bend: f64) -> Drip {
        Drip { bend, ..self }
    }
    fn slow(self, slow: f64) -> Drip {
        Drip { slow, ..self }
    }
}
impl Sheet<'_> {
    fn put(&mut self, at: f64, loud: f64, is: Shape) {
        self.parts.push(Part { at, loud, is });
    }
    /// A drop with its touch, the small bubble that rises after it, and its breath.
    fn drip(&mut self, at: f64, d: Drip) {
        let (v, d) = (self.v, Drip { note: self.scale.near(d.note), ..d });
        // A low note glides for longer instead of beginning lower, or it would be a beep.
        let bend = (v.bend * self.deep * d.bend).max(LOW / d.note - 1.0);
        let last = v.last * self.long * d.long;
        self.put(
            at,
            d.loud,
            Shape::Drop {
                note: d.note,
                bend,
                glide: v.glide * d.slow * (A4 / d.note).max(1.0),
                attack: v.attack * d.slow,
                last,
                second: v.second,
            },
        );
        let after = v.after * self.luck.between(0.9, 1.15);
        if v.wet * d.wet > 0.0 {
            let loud = d.loud * v.wet * d.wet * self.wet;
            self.put(
                at + after,
                loud,
                Shape::Drop {
                    note: 2.0 * d.note,
                    bend: -0.45 * self.deep * d.bend,
                    glide: v.glide * 0.7,
                    attack: v.attack * 0.7,
                    last: v.last * 0.45,
                    second: 0.0,
                },
            );
        }
        if v.touch > 0.0 {
            self.breath(at, d.loud * v.touch, v.dark, 0.0015, 0.004);
        }
        if v.air > 0.0 {
            self.breath(at, d.loud * v.air, v.dark, v.attack, last * 0.6);
        }
    }
    /// The same, counted in beats of the song.
    fn beat(&mut self, beats: f64, d: Drip) {
        self.drip(beats * BEAT, d);
    }
    fn breath(&mut self, at: f64, loud: f64, below: f64, attack: f64, last: f64) {
        let luck = self.luck.seed();
        self.put(at, loud, Shape::Breath { below, attack, last, luck });
    }
    /// It flows from one note to another. `peak` is when it is at its loudest, as a share of its length.
    fn pour(&mut self, at: f64, loud: f64, long: f64, low: f64, high: f64, peak: f64) {
        let luck = self.luck.seed();
        let (low, high) = (self.scale.near(low), self.scale.near(high));
        self.put(
            at,
            loud,
            Shape::Pour { long, low, high, peak, second: self.v.second, air: self.v.air, dark: self.v.dark, luck },
        );
    }
    fn near(&self, note: f64) -> f64 {
        self.scale.near(note)
    }
    fn step(&self, name: &str) -> Option<f64> {
        self.scale.step(name)
    }
    fn notes(&mut self, name: &str) {
        let (v, long) = (self.v, self.long);
        match name {
            // The sets in which nothing slides have a drop for each end of what pours in the others.
            "open" if v.flow == 0.0 => {
                self.beat(0.0, drip(D4, 0.6).long(0.75).dry());
                self.beat(1.0, drip(A4, 1.0).long(1.1).slow(1.2));
            }
            "close" if v.flow == 0.0 => {
                self.beat(0.0, drip(A4, 0.75).long(0.75).dry());
                self.beat(1.0, drip(D4, 1.0).long(1.0).slow(1.2));
            }
            "next" | "previous" if v.flow == 0.0 => {
                let (from, to) = if name == "next" { (G4, C5) } else { (C5, G4) };
                self.beat(0.0, drip(from, 0.7).long(0.75).dry());
                self.beat(0.75, drip(to, 1.0).slow(1.2));
            }
            "burst" if v.flow == 0.0 => {
                self.drip(0.0, drip(E5, 1.0).long(0.6).bend(2.5));
                for (at, note, loud) in [(0.052, G5, 0.34), (0.098, D5, 0.27), (0.168, C5, 0.18)] {
                    let at = at * self.luck.between(0.93, 1.08);
                    self.drip(at, drip(note, loud).long(0.55).dry());
                }
            }
            // It is not heard while it falls.
            "splash" if v.flow == 0.0 => {
                self.drip(0.255, drip(E4, 1.0).long(1.4).slow(1.3));
                self.drip(0.262, drip(C5, 0.4).long(1.4));
                self.breath(0.255, 1.6 * (v.air + v.touch), 1.3 * v.dark, 0.03, 0.10);
                for (at, note, loud) in
                    [(0.36, E5, 0.30), (0.43, C5, 0.27), (0.52, D5, 0.20), (0.62, A4, 0.15), (0.75, G4, 0.10)]
                {
                    let at = at + self.luck.between(-0.012, 0.012);
                    self.drip(at, drip(note, loud).long(0.75).wet(0.5));
                }
            }
            "press" => self.beat(0.0, drip(G4, 1.0)),
            "release" => self.beat(0.0, drip(C5, 1.0).long(0.6).dry()),
            // It falls in, and is there.
            "choose" => {
                self.beat(0.0, drip(G4, 0.75).long(0.8).dry());
                self.beat(1.0, drip(C5, 1.0).long(1.25).slow(1.2));
            }
            // Out of the bar: it stretches, and drops.
            "open" => {
                self.pour(0.0, 0.8, 0.17 * long, D4, A4, 0.42);
                self.beat(1.05, drip(C5, 0.75).long(1.1).slow(1.3));
            }
            // Back up into it.
            "close" => {
                self.beat(0.0, drip(C5, 0.7).long(0.7).dry());
                self.pour(0.0, 0.8, 0.19 * long, A4, D4, 0.36);
            }
            // Everything comes up at once.
            "overview" => {
                for (i, (at, note)) in [(0.0, E4), (0.85, G4), (2.1, C5), (3.1, E5)].into_iter().enumerate() {
                    self.beat(at, drip(note, 1.0 - 0.17 * i as f64).long(0.7).wet(0.2 * i as f64));
                }
            }
            "on" => {
                self.beat(0.0, drip(G4, 0.75).long(0.75).dry());
                self.beat(1.25, drip(D5, 1.0).long(1.1).slow(1.25));
            }
            "off" => {
                self.beat(0.0, drip(D5, 0.75).long(0.75).dry());
                self.beat(1.25, drip(G4, 1.0).long(1.1).wet(0.4).slow(1.25));
            }
            // The desktop slides by.
            "next" | "previous" => {
                let (from, to) = if name == "next" { (G4, C5) } else { (C5, G4) };
                self.pour(0.0, 0.8, 0.17 * long, from, to, 0.38);
                self.beat(0.75, drip(to, 0.5).long(0.9).slow(1.3));
            }
            // The skin gives way, and three droplets fall.
            "burst" => {
                self.put(
                    0.0,
                    1.0,
                    Shape::Drop {
                        note: self.near(E5),
                        bend: -0.5 * self.deep,
                        glide: 0.011,
                        attack: v.attack * 0.8,
                        last: v.last * 0.55 * long,
                        second: v.second,
                    },
                );
                self.breath(0.0, 1.6 * (v.air + v.touch), 1.4 * v.dark, v.attack, 0.68 * v.last);
                for (at, note, loud) in [(0.052, G5, 0.34), (0.098, D5, 0.27), (0.168, C5, 0.18)] {
                    let at = at * self.luck.between(0.93, 1.08);
                    self.drip(at, drip(note, loud).long(0.55).dry());
                }
            }
            // It falls for 0.26 s as on the screen (seseragi/effects/plunge.mjs), lands and runs out.
            "splash" => {
                self.pour(0.03, 0.13, 0.25, C5, A4, 0.6);
                self.drip(0.255, drip(E4, 1.0).long(1.7).bend(1.5).dry().slow(1.5));
                self.drip(0.262, drip(C5, 0.4).long(1.4));
                self.breath(0.255, 1.6 * (v.air + v.touch), 1.3 * v.dark, 0.03, 0.10);
                for (at, note, loud) in
                    [(0.36, E5, 0.30), (0.43, C5, 0.27), (0.52, D5, 0.20), (0.62, A4, 0.15), (0.75, G4, 0.10)]
                {
                    let at = at + self.luck.between(-0.012, 0.012);
                    self.drip(at, drip(note, loud).long(0.75).wet(0.5));
                }
            }
            // One falls in, a small one jumps up after it.
            "take" => {
                self.beat(0.0, drip(A4, 1.0).long(0.6).dry().bend(-0.8));
                self.beat(1.0, drip(E5, 0.5).long(0.7).slow(1.2));
            }
            // The last of a list: it begins like "on", and comes home.
            "done" => {
                self.beat(0.0, drip(G4, 0.7).long(0.75).dry());
                self.beat(1.25, drip(D5, 0.8).long(0.9).slow(1.2));
                self.beat(3.25, drip(C5, 1.0).long(1.5).wet(0.6).slow(1.4));
                self.beat(3.5, drip(E5, 0.4).long(1.3).dry().slow(1.6));
            }
            "notice" => {
                self.beat(0.0, drip(C5, 0.8).long(1.4).wet(0.6).bend(1.2).slow(1.4));
                self.beat(2.0, drip(G5, 0.7).long(1.3).wet(0.4).bend(1.2).slow(2.2));
            }
            // It does not give, and sinks back, softer.
            "no" => {
                self.beat(0.0, drip(G4, 1.0).long(0.8).dry().bend(1.2).slow(1.5));
                self.beat(1.75, drip(E4, 0.65).long(0.8).dry().bend(1.2).slow(1.5));
            }
            // A bar of wood with a little metal in it: two soft strokes a fifth apart, and once more, softer.
            BELL => {
                for (at, note, hard) in [(0.0, C5, 0.9), (0.16, G5, 0.75), (0.62, C5, 0.5), (0.78, G5, 0.42)] {
                    for (times, loud, last) in
                        [(1.0, 1.0, 0.55), (2.01, 0.22, 0.3), (3.93, 0.3, 0.16), (6.7, 0.08, 0.07)]
                    {
                        self.put(
                            at,
                            hard * loud,
                            Shape::Drop { note: note * times, bend: 0.0, glide: 1.0, attack: 0.004, last, second: 0.0 },
                        );
                    }
                }
            }
            _ => self.beat(0.0, drip(self.step(name).unwrap_or(C5), 1.0).long(0.72).wet(0.8)),
        }
    }
}

/// `tired` is from 0 to 1: after many quick steps a drop is drier and darker (and softer, which turns.rs sees to).
pub fn write(set: &str, name: &str, tired: f64, scale: &Scale, luck: &mut Luck) -> Box<Sound> {
    let v = &SETS.iter().find(|(s, _)| *s == set).unwrap_or(&SETS[0]).1;
    let (deep, long) = (luck.between(DRIFT.deep.0, DRIFT.deep.1), luck.between(DRIFT.long.0, DRIFT.long.1));
    let tune = 2f64.powf(DRIFT.cents * luck.next() / 1200.0);
    let mut sheet = Sheet { v, luck, scale, deep, long, wet: 1.0 - 0.6 * tired, parts: Vec::new() };
    sheet.notes(name);
    let parts = sheet.parts;
    if name == BELL {
        Sound::new(parts, f64::INFINITY, 1.0, true)
    } else {
        Sound::new(parts, v.soft * (1.0 - 0.3 * tired), tune, false)
    }
}
