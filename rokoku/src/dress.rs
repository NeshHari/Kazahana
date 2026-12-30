//! The colours of the clock, out of the desktop's present look: the ground and the water, and
//! every figure above the surface and below it. Figures read at 7 to 1 on both, as all text of
//! the desktop does, and hours that are still 00 at 4.5 to 1.
use utakata_face::{
    look::{Colour, Look, Tone, contrast, mix},
    water::blend,
};

/// What is painted. Each has two colours: on the dry ground, and in the water.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ink {
    /// The ground, and the water itself.
    Ground,
    Text,
    /// The seconds, in the accent.
    Second,
    /// Hours that are still 00, and all figures of a clock that was stopped.
    Faint,
    Drop,
    /// The line where water and air meet.
    Surface,
    /// The light right under it.
    Glow,
}
const INKS: usize = Ink::Glow as usize + 1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dress {
    /// For each ink: dry, and in the water.
    pub inks: [[Colour; 2]; INKS],
    /// How much of the ground stands before what is behind the window.
    pub opacity: f32,
}

/// The colour, or the nearest one towards black or white that reads this well on the paper.
fn readable(c: Colour, paper: Colour, need: f64) -> Colour {
    let to = if contrast([255; 3], paper) > contrast([0; 3], paper) { [255; 3] } else { [0; 3] };
    (0..=50).map(|i| mix(c, to, i as f64 / 50.0)).find(|c| contrast(*c, paper) >= need).unwrap_or(to)
}

/// The accent, brighter where it has to be. Its own colour is raised as far as it goes before any white
/// is added, or an orange would turn into a pale pink.
fn bright(accent: Colour, paper: Colour, need: f64) -> Colour {
    if contrast([0; 3], paper) > contrast([255; 3], paper) {
        return readable(accent, paper, need);
    }
    let most = accent.into_iter().max().unwrap_or(255).max(1) as f64;
    let part = |i: i32| accent.map(|v| (v as f64 * (1.0 + (255.0 / most - 1.0) * i as f64 / 20.0)).round() as u8);
    (0..=20).map(part).find(|c| contrast(*c, paper) >= need).unwrap_or_else(|| readable(part(20), paper, need))
}
/// The colour, faded into the paper as far as it still reads this well.
fn faded(c: Colour, paper: Colour, need: f64) -> Colour {
    (0..=50).map(|i| through(paper, c, i as f64 / 50.0)).find(|c| contrast(*c, paper) >= need).unwrap_or(c)
}
/// How far the water stands out from the ground, as contrast. One sees that it is water, in a small tile too.
const STEP: f64 = 1.42;
/// The water is the ground a step raised, as a card on this desktop is: on the way over the theme's own next
/// tones, the first colour that is this far from the ground. Only the light on it has the accent. Water of dark
/// yellow or rose would be mud.
fn raised(ground: Colour, next: Colour, last: Colour, need: f64) -> Colour {
    let way = |i: i32| match i {
        0..=50 => through(ground, next, i as f64 / 50.0),
        _ => through(next, last, (i - 50) as f64 / 50.0),
    };
    (0..=100).map(way).find(|c| contrast(*c, ground) >= need).unwrap_or(last)
}

/// The accent with more colour and as bright as it is. A pale one, thinned into the water, would be grey.
fn clear(accent: Colour) -> Colour {
    let high = accent.into_iter().max().unwrap_or(0) as f64;
    accent.map(|v| (high - (high - v as f64) * 1.6).max(0.0).round() as u8)
}

impl Dress {
    pub fn of(look: &Look) -> Dress {
        let t = |t: Tone| look.tones[t as usize];
        let (ground, accent, text) = (t(Tone::Ground), t(Tone::Accent), t(Tone::Text));
        let water = raised(ground, t(Tone::Hover), t(Tone::Line), STEP);
        // By day accents are strong already.
        let (shine, much) = if look.light { (accent, 0.32) } else { (clear(accent), 0.42) };
        // Gold thinned on indigo is brown, and vermilion on paper is salmon. A theme with a colour for that has it
        // as the light, and the accent as the line alone.
        let glow = match look.gilt {
            Some(gilt) => through(water, gilt, 0.8),
            None => through(water, shine, much),
        };
        // Under water everything has a little of its colour.
        let under = through(text, accent, 0.3);
        let accents = [bright(accent, ground, 7.0), bright(accent, water, 7.0)];
        Dress {
            inks: [
                [ground, water],
                [readable(text, ground, 7.0), readable(under, water, 7.0)],
                accents,
                [faded(text, ground, 4.5), faded(under, water, 4.5)],
                accents,
                [through(water, shine, 0.85); 2],
                [glow; 2],
            ],
            opacity: look.opacity,
        }
    }
    pub fn between(from: &Dress, to: &Dress, part: f64) -> Dress {
        Dress {
            inks: std::array::from_fn(|i| [0, 1].map(|w| through(from.inks[i][w], to.inks[i][w], part))),
            opacity: from.opacity + (to.opacity - from.opacity) * part as f32,
        }
    }
    pub fn ink(&self, ink: Ink) -> [Colour; 2] {
        self.inks[ink as usize]
    }
}

/// Part of the way between two colours, as the eye sees it.
pub fn through(a: Colour, b: Colour, part: f64) -> Colour {
    if part <= 0.0 || a == b {
        return a;
    }
    let f = |c: Colour| c.map(|v| v as f64 / 255.0);
    blend(f(a), f(b), part).map(|v| (v * 255.0).round() as u8)
}
