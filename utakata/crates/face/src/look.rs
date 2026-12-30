//! The colours and fonts: the desktop's theme and accent, from the files that `watari theme`
//! and the island keep. Utakata has no theme of its own. Contrast follows the island's rule
//! (Theme.qml): 7 to 1 for text, 4.5 to 1 for the rest.
use crate::water;
use serde_json::Value;
use std::{env, fs, io, path::PathBuf};

pub type Colour = [u8; 3];

/// Every colour by its purpose. Whatever is drawn names one of these, so that it need not
/// change with the theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Tone {
    Ground,
    Raised,
    Surface,
    Hover,
    Line,
    Text,
    Soft,
    Faint,
    Accent,
    Mark,
    OverAccent,
    Companion,
    Picked,
    Red,
    Yellow,
    Green,
    Peach,
    Blue,
    Shade,
}
pub const TONES: usize = Tone::Shade as usize + 1;

#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub name: String,
    pub light: bool,
    pub tones: [Colour; TONES],
    /// The fonts of the text, of headings, of numbers and of code.
    pub text: String,
    pub display: String,
    pub figures: String,
    pub mono: String,
    /// The weight of headings, and the axes to set on each of the four, in that order, if it is
    /// a variable font. Not the width axis: letters are laid out with the font's own widths.
    pub weight: u16,
    /// The weight of plain text. How much larger the headings' font has to be to look as large as others, and
    /// how far apart its letters stand, as a share of the size.
    pub body: u16,
    pub grow: f32,
    pub spacing: f32,
    pub axes: [Vec<([u8; 4], f32)>; 4],
    /// The lock's clock, for Rokoku: its font, weight and axes, here with the width, as Rokoku measures each figure.
    pub clock: String,
    pub clock_weight: u16,
    pub clock_axes: Vec<([u8; 4], f32)>,
    /// How much of the ground stands before what is behind the window, as in the terminal.
    pub opacity: f32,
    /// What a theme lays where others lay their accent thinly, if its own would turn muddy there (`gilt`).
    pub gilt: Option<Colour>,
}

fn hex(s: &str) -> Option<Colour> {
    let n = s.strip_prefix('#').filter(|h| h.len() == 6).and_then(|h| u32::from_str_radix(h, 16).ok())?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}
fn luminance(c: Colour) -> f64 {
    let of = |v: u8| {
        let v = v as f64 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * of(c[0]) + 0.7152 * of(c[1]) + 0.0722 * of(c[2])
}
pub fn contrast(a: Colour, b: Colour) -> f64 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}
pub fn mix(a: Colour, b: Colour, part: f64) -> Colour {
    [0, 1, 2].map(|i| (a[i] as f64 + (b[i] as f64 - a[i] as f64) * part).round() as u8)
}

/// The breath of the accent: a colour leans a few hundredths towards it and stays as light as
/// it was. It leans less when the accent is on the other side of the colour wheel (Theme.qml, breathe).
fn breathe(c: Colour, accent: Colour, much: f64) -> Colour {
    let side = |c: Colour| {
        let [r, g, b] = c.map(|v| v as f64 / 255.0);
        [r - g, (r + g) / 2.0 - b]
    };
    let (a, b) = (side(c), side(accent));
    let near = (a[0] * b[0] + a[1] * b[1]) / (a[0].hypot(a[1]) * b[0].hypot(b[1])).max(0.0001);
    let part = much * (0.62 + 0.38 * near);
    let m = [0, 1, 2].map(|i| c[i] as f64 + (accent[i] as f64 - c[i] as f64) * part);
    let k = ((luminance(c) + 0.001) / (luminance(m.map(|v| v.round() as u8)) + 0.001)).powf(1.0 / 2.2);
    m.map(|v| (v * k).round().min(255.0) as u8)
}

fn folder(var: &str, home: &str) -> Option<PathBuf> {
    env::var_os(var)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(env::var_os("HOME")?).join(home)))
}

/// The names an accent can be chosen by. Each theme has its own colour for every one of them (`wears`).
const NAMES: [&str; 12] =
    ["pink", "mauve", "red", "maroon", "peach", "yellow", "green", "teal", "sky", "sapphire", "blue", "lavender"];

impl Look {
    /// The desktop's present look.
    pub fn now() -> io::Result<Look> {
        let state =
            folder("XDG_STATE_HOME", ".local/state").ok_or_else(|| io::Error::other("there is no home folder"))?;
        let config = folder("XDG_CONFIG_HOME", ".config").ok_or_else(|| io::Error::other("there is no home folder"))?;
        // Until a theme is chosen it is the dark one, as everywhere on this desktop.
        let name = fs::read_to_string(state.join("xw/theme"))
            .map(|s| s.trim().to_string())
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "dark".into());
        let file = config.join("quickshell/island/themes").join(format!("{name}.json"));
        // The font set that `watari fonts` chose. A light theme and its dark pair share one, under
        // the dark one's name.
        let worn = fs::read_to_string(state.join("xw/fonts.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .unwrap_or_default();
        let theme = fs::read_to_string(&file).map_err(|e| {
            io::Error::new(e.kind(), format!("the theme \"{name}\" cannot be read from {}: {e}", file.display()))
        })?;
        let kept = fs::read_to_string(state.join("island.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .unwrap_or_default();
        let last =
            fs::read_to_string(state.join("xw/accent")).ok().and_then(|s| Some(s.split(' ').next()?.to_string()));
        let accent = match kept["accent"].as_str() {
            Some("wallpaper") => last,
            Some(n) if NAMES.contains(&n) => Some(n.into()),
            _ => None,
        };
        Look::with(&theme, accent.as_deref(), &worn).map_err(|e| io::Error::other(format!("{}: {e}", file.display())))
    }

    /// From a theme's file, with an accent by its name or the theme's own.
    pub fn of(json: &str, accent: Option<&str>) -> Result<Look, String> {
        Look::with(json, accent, &Value::Null)
    }
    fn with(json: &str, accent: Option<&str>, worn: &Value) -> Result<Look, String> {
        let t: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let role =
            |n: &str| t["roles"][n].as_str().and_then(hex).ok_or_else(|| format!("it has no colour for \"{n}\""));
        let hue = |n: &str| t["colours"][n].as_str().and_then(hex).ok_or_else(|| format!("it has no \"{n}\""));
        let own = t["accent"].as_str().and_then(hex).ok_or("it has no accent")?;
        let accent = accent
            .and_then(|a| t["wears"][a].as_str())
            .and_then(|a| t["accentNames"].as_array()?.iter().position(|n| n == a))
            .and_then(|i| t["accents"][i].as_str().and_then(hex))
            .unwrap_or(own);
        let light = t["light"].as_bool().unwrap_or(false);
        let lean = |c: Colour| breathe(c, accent, if light { 0.035 } else { 0.06 });
        let (ground, raised, surface, hover) =
            (lean(role("ground")?), lean(role("raised")?), lean(role("surface")?), lean(role("hover")?));
        // The accent that goes with it in this theme, for a second colour.
        let place = t["accents"]
            .as_array()
            .and_then(|all| all.iter().position(|a| a.as_str().and_then(hex) == Some(accent)))
            .ok_or("its accent is not on its list of accents")?;
        let companion = t["companions"][place].as_str().and_then(hex).ok_or("its accent has no companion")?;
        // Gold thinned on indigo is olive. A theme can name a colour for what is chosen (`gilt`, as in Look.qml).
        let picked = match t["gilt"].as_str() {
            Some(n) => mix(ground, hue(n)?, if light { 0.5 } else { 0.45 }),
            None => mix(ground, accent, if light { 0.14 } else { 0.2 }),
        };
        let papers = [ground, raised, surface, hover, picked];
        let readable = |c: Colour, need: f64| {
            let (to, mut now, mut part) = (if light { [0; 3] } else { [255; 3] }, c, 0.04);
            while part <= 1.0 && papers.iter().any(|p| contrast(now, *p) < need) {
                now = mix(c, to, part);
                part += 0.04;
            }
            now
        };
        let dark = [0x11, 0x11, 0x1b];
        // The ground colour, or a lighter or a darker one where the contrast is too low.
        let (plain, paper) = (role("ground")?, role("surface")?);
        let better = |a: Colour, b: Colour| if contrast(b, accent) > contrast(a, accent) { b } else { a };
        let over = if contrast(plain, accent) >= 4.5 { plain } else { better(better(plain, paper), dark) };
        use Tone::*;
        let mut tones = [[0; 3]; TONES];
        for (tone, c) in [
            (Ground, ground),
            (Raised, raised),
            (Surface, surface),
            (Hover, hover),
            (Line, lean(role("line")?)),
            (Text, readable(role("text")?, 7.0)),
            (Soft, readable(lean(role("soft")?), 5.2)),
            (Faint, readable(lean(role("faint")?), 4.5)),
            (Accent, accent),
            (Mark, readable(accent, 4.5)),
            (OverAccent, over),
            (Companion, readable(companion, 4.5)),
            (Picked, picked),
            (Red, readable(role("error")?, 4.5)),
            (Yellow, readable(role("warning")?, 4.5)),
            (Green, readable(role("success")?, 4.5)),
            (Peach, readable(hue("peach")?, 4.5)),
            (Blue, readable(hue("blue")?, 4.5)),
            (Shade, if light { mix(role("text")?, ground, 0.15) } else { [0; 3] }),
        ] {
            tones[tone as usize] = c;
        }
        let want = worn[t[if light { "pair" } else { "name" }].as_str().unwrap_or("")].as_str();
        let set = t["fontSets"]
            .as_array()
            .and_then(|a| a.iter().find(|s| want.is_some() && s["name"].as_str() == want))
            .unwrap_or(&t["fonts"]);
        let face = |n: &str, or: &str| set[n].as_str().unwrap_or(or).to_string();
        let axes_with = |n: &str, width: bool| {
            set[n]
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(k, _)| width || *k != "wdth")
                .filter_map(|(k, v)| Some((k.as_bytes().try_into().ok()?, v.as_f64()? as f32)))
                .collect()
        };
        let axes = |n: &str| axes_with(n, false);
        let display = face("display", "Inter Display");
        let figures = face("figures", &display);
        let weight = set["weight"].as_u64().unwrap_or(500);
        Ok(Look {
            name: t["name"].as_str().unwrap_or("").into(),
            light,
            tones,
            text: face("text", "Inter"),
            // As Theme.qml has it: a clock that is left out is like the figures, and those like the headings.
            clock: face("clock", &figures),
            clock_weight: set["clock_weight"].as_u64().or(set["figure_weight"].as_u64()).unwrap_or(weight) as u16,
            clock_axes: axes_with("clock_axes", true),
            opacity: t["opacity"].as_f64().unwrap_or(1.0) as f32,
            gilt: t["gilt"].as_str().map(hue).transpose()?,
            figures,
            display,
            mono: worn["code"].as_str().map_or_else(|| face("mono", "JetBrainsMono Nerd Font"), String::from),
            weight: weight as u16,
            body: set["text_weight"].as_u64().unwrap_or(400) as u16,
            grow: set["grow"].as_f64().unwrap_or(1.0) as f32,
            spacing: set["spacing"].as_f64().unwrap_or(0.0) as f32,
            axes: [axes("text_axes"), axes("axes"), axes("figure_axes"), vec![]],
        })
    }
}

/// The colours part of the way from one look to another.
pub fn between(from: &[Colour; TONES], to: &[Colour; TONES], part: f64) -> [Colour; TONES] {
    std::array::from_fn(|i| {
        let f = |c: Colour| c.map(|v| v as f64 / 255.0);
        water::blend(f(from[i]), f(to[i]), part).map(|v| (v * 255.0).round() as u8)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    const THEMES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../quickshell/.config/quickshell/island/themes");
    fn themes() -> Vec<(String, String)> {
        let list: Value = serde_json::from_str(&fs::read_to_string(format!("{THEMES}/index.json")).unwrap()).unwrap();
        let names = list["themes"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap().to_string());
        names.map(|n| (n.clone(), fs::read_to_string(format!("{THEMES}/{n}.json")).unwrap())).collect()
    }
    #[test]
    fn every_accent_is_the_one_the_theme_has_for_it() {
        for (name, json) in themes() {
            let t: Value = serde_json::from_str(&json).unwrap();
            for accent in NAMES {
                let its = t["colours"][t["wears"][accent].as_str().unwrap()].as_str().and_then(hex);
                assert_eq!(
                    Look::of(&json, Some(accent)).unwrap().tones[Tone::Accent as usize],
                    its.unwrap(),
                    "{name}: {accent}"
                );
            }
        }
    }
    #[test]
    fn every_theme_can_be_read_and_reads_well() {
        for (name, json) in themes() {
            for accent in std::iter::once(None).chain(NAMES.map(Some)) {
                let l = Look::of(&json, accent).unwrap();
                let c = |a: Tone, b: Tone| contrast(l.tones[a as usize], l.tones[b as usize]);
                for paper in [Tone::Ground, Tone::Surface, Tone::Hover, Tone::Picked] {
                    assert!(c(Tone::Text, paper) >= 7.0, "{name}: writing");
                    for ink in [Tone::Faint, Tone::Mark, Tone::Companion, Tone::Red, Tone::Green, Tone::Yellow] {
                        assert!(c(ink, paper) >= 4.5, "{name}: {ink:?} on {paper:?}");
                    }
                }
            }
        }
    }
    #[test]
    fn the_fonts_that_were_chosen_are_worn() {
        let json = fs::read_to_string(format!("{THEMES}/light.json")).unwrap();
        let t: Value = serde_json::from_str(&json).unwrap();
        let sets = t["fontSets"].as_array().unwrap();
        let own = Look::of(&json, None).unwrap();
        assert_eq!(own.display, t["fonts"]["display"].as_str().unwrap());
        for s in sets {
            let l = Look::with(&json, None, &serde_json::json!({ "dark": s["name"], "code": "Some Mono" })).unwrap();
            assert_eq!(
                (l.text.as_str(), l.display.as_str(), l.mono.as_str()),
                (s["text"].as_str().unwrap(), s["display"].as_str().unwrap(), "Some Mono")
            );
        }
        assert_eq!(Look::with(&json, None, &serde_json::json!({ "ukiyo": "x", "dark": "gone" })).unwrap(), own);
    }
    #[test]
    fn a_broken_theme_says_what_is_wrong() {
        assert!(Look::of("{", None).is_err());
        assert_eq!(Look::of("{\"accent\": \"#ffffff\"}", None).unwrap_err(), "it has no colour for \"ground\"");
    }
}
