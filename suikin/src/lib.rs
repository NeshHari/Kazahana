//! Suikin: the sounds of the desktop, computed as they are heard. There are no recordings.
//!
//! `voice` says what a drop is made of, `score` which notes a sound has, `turns` which note comes
//! next and how loud, `mixer` computes the samples, and `player` hands them to PipeWire.

mod mixer;
mod pipewire;
mod player;
mod ring;
mod score;
mod turns;
mod voice;

pub use player::{Fine, finely, once, ring, serve, write};

use mixer::Sound;
use score::Scale;
use std::collections::HashMap;
use turns::Turns;
use voice::Luck;

/// A press at the volume 1 before `gain`: its energy over a tenth of a second, A-weighted, dBFS. The score names the others beside it.
const PRESS: f64 = -41.0;

/// A volume up to USUAL is just that share of a press. Above it grows by up to MORE dB beside that, so that the
/// top is heard next to music while the usual stays as soft as it is.
const USUAL: f64 = 0.6;
const MORE: f64 = 20.0;
fn gain(volume: f64) -> f64 {
    let over = ((volume - USUAL) / (1.0 - USUAL)).max(0.0);
    volume * 10f64.powf(MORE * over.powf(1.5) / 20.0)
}

/// What a line has asked for.
pub(crate) enum Asked {
    Nothing,
    /// A sound may follow.
    Ready,
    Sound(Heard, Box<Sound>),
}
/// What was heard, for whoever wants to know: the kind, the sound that was chosen for it, its share of the
/// loudness, and its side.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Heard {
    pub kind: String,
    pub name: String,
    pub share: f64,
    pub side: f64,
}

pub(crate) struct Engine {
    turns: Turns,
    /// How loud each sound is as it is written, in dB, so that it can be brought to where the score wants it.
    levels: HashMap<String, f64>,
    luck: Luck,
    scale: Scale,
}
impl Engine {
    pub fn new(seed: u64) -> Engine {
        Engine { turns: Turns::default(), levels: HashMap::new(), luck: Luck::new(seed), scale: Scale::default() }
    }
    /// Listens to every sound once, which takes some milliseconds, so that none has to wait for it later.
    pub fn warm(&mut self) {
        for (set, _) in voice::SETS {
            for name in score::names() {
                self.level(set, &name);
            }
        }
    }
    /// A line is "SET/KIND VOLUME [SIDE]", such as "cream/press 0.6 -0.2", or "ready", or "scale D E G A" for other notes from now on. `now` is in milliseconds.
    pub fn take(&mut self, line: &str, now: f64) -> Asked {
        if line == "ready" {
            return Asked::Ready;
        }
        if let Some(names) = line.strip_prefix("scale ") {
            if let Some(scale) = Scale::named(names) {
                self.scale = scale;
                self.levels.clear();
                self.warm();
            }
            return Asked::Nothing;
        }
        let words: Vec<_> = line.split_whitespace().collect();
        let (what, volume, side) = match words[..] {
            [what, volume] => (what, volume, "0"),
            [what, volume, side] => (what, volume, side),
            _ => return Asked::Nothing,
        };
        let (Ok(volume), Ok(side)) = (volume.parse::<f64>(), side.parse::<f64>()) else { return Asked::Nothing };
        let (set, kind) = what.split_once('/').unwrap_or(("", what));
        if !volume.is_finite() || volume <= 0.0 || !side.is_finite() || !score::knows(set, kind) {
            return Asked::Nothing;
        }
        let Some(turn) = self.turns.take(kind, now) else { return Asked::Nothing };
        let (volume, side) = (volume.min(1.0), side.clamp(-1.0, 1.0));
        // The bell is loud enough as it is written.
        let volume = if set.is_empty() { volume } else { gain(volume) };
        let sound = self.sound(set, &turn.name, volume * turn.share, side, turn.tired);
        Asked::Sound(Heard { kind: kind.into(), name: turn.name, share: turn.share, side }, sound)
    }
    /// One sound of the score, a little different each time.
    pub fn sound(&mut self, set: &str, name: &str, volume: f64, side: f64, tired: f64) -> Box<Sound> {
        let level = self.level(set, name);
        let mut sound = score::write(set, name, tired, &self.scale, &mut self.luck);
        let more = self.luck.between(-0.5, 0.5);
        sound.loud(volume * 10f64.powf((PRESS + score::loudness(name) + more - level) / 20.0), side);
        sound
    }
    fn level(&mut self, set: &str, name: &str) -> f64 {
        *self
            .levels
            .entry(format!("{set}/{name}"))
            .or_insert_with(|| mixer::level(score::write(set, name, 0.0, &self.scale, &mut Luck::none())))
    }
}

#[cfg(test)]
mod tests;
