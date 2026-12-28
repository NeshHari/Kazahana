//! `~/.config/utakata/utakata.toml`. It is written once with every setting and its
//! default in it, and read again whenever it changes.
//!
//! `ROWS` is the one list of settings. The file, `utakata settings`, the page in the
//! window and the island all go by it.
use crate::toml::{self, Value};
use crate::util::{config, data, now, spread, var, write};
use crate::{ghostty, region};
use serde_json::json;
use std::collections::HashMap;
use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::{fs, io};
use utakata_think::{Digits, First, Kind, Ways, World};

pub const USUAL_SIZE: f32 = 16.;
pub const FIRST: &str = include_str!("utakata.toml");

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub folder: Option<PathBuf>,
    /// What a new note begins with: "empty", "math", "list" or "date".
    pub start: String,
    pub bin_days: u32,
    pub goes_days: u32,
    pub ways: Ways,
    /// None: Ghostty's.
    pub size: Option<f32>,
    pub font: String,
    pub keys: String,
    pub fresh: u32,
    pub sink: bool,
    pub collect: u32,
    pub patience: u32,
    pub bell: bool,
    pub words: Vec<(String, Kind)>,
    /// The settings that are in the file, as "part.name".
    pub said: Vec<String>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            folder: None,
            start: "empty".into(),
            bin_days: 30,
            goes_days: 0,
            ways: Ways::default(),
            size: Some(USUAL_SIZE),
            font: "desktop".into(),
            keys: "usual".into(),
            fresh: 0,
            sink: false,
            collect: 10,
            patience: 10,
            bell: true,
            words: vec![],
            said: vec![],
        }
    }
}

impl Settings {
    /// UTAKATA_FOLDER wins over the file, to try Utakata with other notes.
    pub fn folder(&self) -> PathBuf {
        var("UTAKATA_FOLDER").map(|f| spread(&f)).or(self.folder.clone()).unwrap_or_else(|| data().join("notes"))
    }
    /// The size and the font of the text. None: the desktop's font.
    pub fn writing(&self) -> (f32, Option<String>) {
        let theirs =
            if self.size.is_none() || self.font == "ghostty" { ghostty::font() } else { ghostty::Font::default() };
        // Ghostty counts in points, and three points are four pixels.
        let size = self.size.or(theirs.size.map(|s| (s * 4. / 3.).clamp(9., 40.))).unwrap_or(USUAL_SIZE);
        (
            size,
            match self.font.as_str() {
                "desktop" => None,
                "ghostty" => theirs.family,
                f => Some(f.into()),
            },
        )
    }
    fn whole(&mut self, name: &str) -> Option<&mut u32> {
        Some(match name {
            "bin_days" => &mut self.bin_days,
            "goes_days" => &mut self.goes_days,
            "fresh_minutes" => &mut self.fresh,
            "collect_minutes" => &mut self.collect,
            "command_seconds" => &mut self.patience,
            _ => return None,
        })
    }
    fn yes(&mut self, name: &str) -> Option<&mut bool> {
        Some(match name {
            "currency_sign" => &mut self.ways.sign,
            "ticked_to_end" => &mut self.sink,
            "bell" => &mut self.bell,
            _ => return None,
        })
    }
}

/// What a setting may be.
pub enum Takes {
    /// One of these: the value, and its label.
    One(&'static [(&'static str, &'static str)]),
    /// A number in a range. The page offers `steps` of it, and `word` as one more choice.
    Number {
        least: f64,
        most: f64,
        steps: &'static [f64],
        unit: &'static str,
        word: Option<(&'static str, &'static str)>,
    },
    Yes(&'static str, &'static str),
    Money,
    /// Any text, or one of these.
    Text(&'static [(&'static str, &'static str)]),
}
pub struct Row {
    pub part: &'static str,
    pub name: &'static str,
    pub title: &'static str,
    /// Stands above it in the file too, word for word.
    pub about: &'static str,
    pub takes: Takes,
}
const fn row(part: &'static str, name: &'static str, title: &'static str, takes: Takes, about: &'static str) -> Row {
    Row { part, name, title, about, takes }
}

pub const PARTS: [(&str, &str); 5] = [
    ("sums", "Sums and money"),
    ("dates", "Days and times"),
    ("notes", "Notes"),
    ("window", "Window"),
    ("around", "Timers and commands"),
];
const DAYS: &[f64] = &[1., 7., 14., 30., 60., 90., 180., 365., 730.];
pub const ROWS: &[Row] = &[
    row(
        "sums",
        "currency",
        "Your currency",
        Takes::Money,
        "Your currency, as three letters. Mixed currencies add up in it, an amount in another one\nis converted to it, and $ means your own dollar. \"none\" uses the first one in the sum.",
    ),
    row(
        "sums",
        "currency_sign",
        "Money is written",
        Takes::Yes("With its sign", "With its letters"),
        "Money with its sign (£12.50) and not with its letters (12.50 GBP).",
    ),
    row(
        "sums",
        "numbers",
        "Numbers",
        Takes::One(&[
            ("12 345.67", "Space and point"),
            ("12,345.67", "Comma and point"),
            ("12.345,67", "Point and comma"),
            ("12 345,67", "Space and comma"),
            ("12'345.67", "Apostrophe and point"),
        ]),
        "How a long number is written. Where a comma comes before the fraction, 1.200 is read as\ntwelve hundred, and what you copy has the comma, too.",
    ),
    row(
        "sums",
        "decimals",
        "Decimals",
        Takes::Number {
            least: 0.,
            most: 8.,
            steps: &[0., 1., 2., 3., 4., 5., 6., 7., 8.],
            unit: "",
            word: Some(("auto", "As many as it needs")),
        },
        "How many digits there are after the point at most. Money always has two.\n\"auto\" gives as many as it needs.",
    ),
    row(
        "sums",
        "units",
        "Results are in",
        Takes::One(&[("metric", "Metres and kilos"), ("imperial", "Feet and pounds")]),
        "The units of a result when the sum does not name one.\n\"metric\", or \"imperial\" with feet, pounds, US gallons and °F.",
    ),
    row(
        "dates",
        "order",
        "Dates",
        Takes::One(&[("day", "Day first"), ("month", "Month first"), ("year", "Year first")]),
        "How a date is written, and what 03/04 means.\n\"day\", \"month\" or \"year\".",
    ),
    row(
        "dates",
        "clock",
        "Clock",
        Takes::One(&[("24", "24 hours"), ("12", "12 hours")]),
        "How the time of day is written.\n\"24\" for 17:30, \"12\" for 5:30 pm.",
    ),
    row(
        "notes",
        "start",
        "A new note begins",
        Takes::One(&[("empty", "Empty"), ("math", "As sums"), ("list", "As a list"), ("date", "With the date")]),
        "What a new note begins with.\n\"empty\", \"math\", \"list\" or \"date\".",
    ),
    row(
        "window",
        "fresh_minutes",
        "A new note after",
        Takes::Number {
            least: 0.,
            most: 100_000.,
            steps: &[0., 5., 10., 15., 30., 60., 120., 240., 480., 1440.],
            unit: "minute",
            word: None,
        },
        "After this many minutes away, Utakata opens with a new note, not the last one. 0 is never.",
    ),
    row(
        "notes",
        "goes_days",
        "Bin old notes after",
        Takes::Number {
            least: 0.,
            most: 3650.,
            steps: &[0., 1., 7., 14., 30., 60., 90., 180., 365., 730.],
            unit: "day",
            word: None,
        },
        "A note goes into the bin when it was not changed for this many days. 0 is never.\nA locked note, or one in a slot (1 to 9), always stays.",
    ),
    row(
        "notes",
        "bin_days",
        "The bin keeps them for",
        Takes::Number { least: 1., most: 3650., steps: DAYS, unit: "day", word: None },
        "How many days a note stays in the bin before it is deleted.",
    ),
    row(
        "window",
        "size",
        "Text size",
        Takes::Number {
            least: 9.,
            most: 40.,
            steps: &[10., 11., 12., 13., 14., 15., 16., 17., 18., 19., 20., 22., 24., 28., 32., 36., 40.],
            unit: "",
            word: Some(("ghostty", "As in Ghostty")),
        },
        "The size of the text.\n\"ghostty\" uses Ghostty's font size.",
    ),
    row(
        "window",
        "font",
        "Font",
        Takes::Text(&[("desktop", "The desktop’s"), ("ghostty", "As in Ghostty")]),
        "The font of the text.\n\"desktop\", \"ghostty\", or the name of a font.",
    ),
    row(
        "window",
        "keys",
        "Keys",
        Takes::One(&[("usual", "The usual ones"), ("vim", "As in Vim")]),
        "The keys for writing and moving.\n\"usual\" or \"vim\".",
    ),
    row(
        "window",
        "ticked_to_end",
        "A ticked line",
        Takes::Yes("Goes to the end", "Stays where it is"),
        "A line you tick goes to the end of its list.",
    ),
    row(
        "around",
        "bell",
        "When a timer ends",
        Takes::Yes("It rings", "Only a notice"),
        "A timer rings when it ends. When this is off, it only shows a notice.",
    ),
    row(
        "around",
        "collect_minutes",
        "Collecting ends after",
        Takes::Number {
            least: 1.,
            most: 1440.,
            steps: &[1., 2., 5., 10., 15., 20., 30., 60., 120.],
            unit: "minute",
            word: None,
        },
        "Collecting what you copy ends when nothing was copied for this many minutes.",
    ),
    row(
        "around",
        "command_seconds",
        "A command may take",
        Takes::Number {
            least: 1.,
            most: 600.,
            steps: &[2., 5., 10., 20., 30., 60., 120., 300.],
            unit: "second",
            word: None,
        },
        "A command (::name) that takes longer than this many seconds is stopped.",
    ),
    row(
        "notes",
        "folder",
        "Folder",
        Takes::Text(&[]),
        "The folder for the notes, one Markdown file each. Notes in the old folder are not moved.",
    ),
];

impl Row {
    /// `about` without the sentences on how to write it in the file, which the page
    /// does not need.
    pub fn says(&self) -> String {
        self.about
            .replace('\n', " ")
            .split_inclusive(". ")
            .filter(|s| !s.contains('"'))
            .collect::<String>()
            .trim_end()
            .into()
    }
    pub fn called(&self) -> String {
        format!("{}.{}", self.part, self.name)
    }
    fn text(v: &str) -> Value {
        Value::Text(v.into())
    }
    /// What it is now.
    pub fn get(&self, s: &Settings) -> Value {
        // `whole` and `yes` want a `&mut`; here they are only read.
        let mut s = s.clone();
        if let Some(n) = s.whole(self.name) {
            return Value::Number((*n).into());
        }
        if let Some(y) = s.yes(self.name) {
            return Value::Yes(*y);
        }
        match self.name {
            "currency" => Self::text(s.ways.money.unwrap_or("none")),
            "numbers" => Self::text(match s.ways.digits {
                Digits::Space => "12 345.67",
                Digits::Comma => "12,345.67",
                Digits::Point => "12.345,67",
                Digits::SpaceComma => "12 345,67",
                Digits::Tick => "12'345.67",
            }),
            "decimals" => s.ways.places.map_or(Self::text("auto"), |n| Value::Number(n.into())),
            "units" => Self::text(if s.ways.imperial { "imperial" } else { "metric" }),
            "order" => Self::text(match s.ways.first {
                First::Day => "day",
                First::Month => "month",
                First::Year => "year",
            }),
            "clock" => Self::text(if s.ways.half_day { "12" } else { "24" }),
            "start" => Self::text(&s.start),
            "size" => s.size.map_or(Self::text("ghostty"), |n| Value::Number(n.into())),
            "font" => Self::text(&s.font),
            "keys" => Self::text(&s.keys),
            _ => Self::text(
                &s.folder.as_deref().map_or_else(|| "~/.local/share/utakata/notes".into(), crate::give::short),
            ),
        }
    }
    /// The value as this setting spells it, or why it does not fit.
    fn fit(&self, v: &Value) -> Result<Value, String> {
        let name = self.name;
        let words = || match v {
            Value::Text(t) => Ok(t.as_str()),
            _ => Err(format!("{name} is text between \" \"")),
        };
        Ok(match &self.takes {
            Takes::Yes(..) => match v {
                Value::Yes(_) => v.clone(),
                _ => return Err(format!("{name} is true or false")),
            },
            Takes::One(all) => {
                // 24 may be written without quotes.
                let said = v.bare();
                // "1,234.56" says the same as "12,345.67".
                let same = |a: &str| {
                    said.eq_ignore_ascii_case(a)
                        || name == "numbers"
                            && said == format!("1{}", &a[2..]).replacen("345", "234", 1).replacen("67", "56", 1)
                };
                let one = all.iter().find(|(a, _)| same(a)).ok_or_else(|| format!("{name} is {}", either(all)))?;
                Self::text(one.0)
            }
            Takes::Number { least, most, word, .. } => match v {
                Value::Number(n) if n >= least && n <= most && (name == "size" || n.fract() == 0.) => v.clone(),
                Value::Text(t) if word.is_some_and(|w| w.0 == t) => v.clone(),
                _ => {
                    return Err(format!(
                        "{name} is a {}number from {least} to {most}{}",
                        if name == "size" { "" } else { "whole " },
                        word.map_or(String::new(), |w| format!(", or \"{}\"", w.0))
                    ));
                }
            },
            Takes::Money => match words()? {
                "none" => v.clone(),
                t => Self::text(utakata_think::money(t).ok_or_else(|| format!("there is no currency called \"{t}\""))?),
            },
            Takes::Text(_) => {
                let t = words()?.trim();
                if name == "folder" && !spread(t).is_absolute() {
                    return Err("folder starts with / or ~/".into());
                }
                if t.is_empty() || t.chars().any(char::is_control) {
                    return Err(format!("{name} needs a name between \" \""));
                }
                Self::text(t)
            }
        })
    }
    fn put(&self, s: &mut Settings, v: &Value) -> Result<(), String> {
        let v = self.fit(v)?;
        let number = match v {
            Value::Number(n) => Some(n),
            _ => None,
        };
        if let (Some(to), Some(n)) = (s.whole(self.name), number) {
            *to = n as u32;
        }
        if let (Some(to), Value::Yes(y)) = (s.yes(self.name), &v) {
            *to = *y;
        }
        let t = v.bare();
        match self.name {
            "currency" => s.ways.money = utakata_think::money(&t),
            "numbers" => {
                s.ways.digits = match t.as_str() {
                    "12,345.67" => Digits::Comma,
                    "12.345,67" => Digits::Point,
                    "12 345,67" => Digits::SpaceComma,
                    "12'345.67" => Digits::Tick,
                    _ => Digits::Space,
                }
            }
            "decimals" => s.ways.places = number.map(|n| n as u8),
            "units" => s.ways.imperial = t == "imperial",
            "order" => {
                s.ways.first = match t.as_str() {
                    "month" => First::Month,
                    "year" => First::Year,
                    _ => First::Day,
                }
            }
            "clock" => s.ways.half_day = t == "12",
            "start" => s.start = t,
            "size" => s.size = number.map(|n| n as f32),
            "font" => s.font = t,
            "keys" => s.keys = t,
            "folder" => s.folder = Some(spread(&t)),
            _ => {}
        }
        Ok(())
    }
    /// Its default.
    pub fn first(&self) -> Value {
        match self.name {
            "currency" => Self::text(region::money().unwrap_or("none")),
            "numbers" => region::numbers().map_or_else(|| self.get(&Settings::default()), Self::text),
            "order" => region::order().map_or_else(|| self.get(&Settings::default()), Self::text),
            _ => self.get(&Settings::default()),
        }
    }
    /// From what is typed after "utakata settings set".
    pub fn typed(&self, t: &str) -> Result<Value, String> {
        let t = t.trim();
        let v = match &self.takes {
            Takes::Yes(..) => match t.to_lowercase().as_str() {
                "true" | "yes" | "on" => Value::Yes(true),
                "false" | "no" | "off" => Value::Yes(false),
                _ => Self::text(t),
            },
            Takes::Number { .. } => t
                .parse()
                .ok()
                .filter(|n: &f64| n.is_finite())
                .map_or_else(|| Self::text(&t.to_lowercase()), Value::Number),
            Takes::Money if t.eq_ignore_ascii_case("none") => Self::text("none"),
            _ => Self::text(t),
        };
        self.fit(&v)
    }
    fn kind(&self) -> &'static str {
        match self.takes {
            Takes::One(_) | Takes::Money => "choice",
            Takes::Number { .. } => "number",
            Takes::Yes(..) => "yes",
            Takes::Text(_) => "text",
        }
    }

    /// Its choices in order, each with a label. The present value is always among them.
    pub fn choices(&self, now: &Value) -> Vec<(Value, String)> {
        let mut all: Vec<(Value, String)> = match &self.takes {
            Takes::Yes(yes, no) => vec![(Value::Yes(true), (*yes).into()), (Value::Yes(false), (*no).into())],
            Takes::One(all) | Takes::Text(all) => all.iter().map(|(v, says)| (Self::text(v), (*says).into())).collect(),
            Takes::Money => {
                let mut m: Vec<_> =
                    utakata_think::monies().map(|(c, n)| (Self::text(c), format!("{n} ({c})"))).collect();
                m.insert(0, (Self::text("none"), "None: the first in the sum".into()));
                m
            }
            Takes::Number { steps, unit, word, .. } => {
                let mut steps = steps.to_vec();
                if let Value::Number(n) = now
                    && !steps.contains(n)
                {
                    steps.push(*n);
                    steps.sort_by(f64::total_cmp);
                }
                word.iter()
                    .map(|w| (Self::text(w.0), w.1.to_string()))
                    .chain(steps.into_iter().map(|n| (Value::Number(n), self.count(n, unit))))
                    .collect()
            }
        };
        if !all.iter().any(|c| c.0 == *now) {
            all.push((now.clone(), now.bare()));
        }
        all
    }
    fn count(&self, n: f64, unit: &str) -> String {
        match (n, unit) {
            (_, "") => Value::Number(n).bare(),
            (0., _) => "Never".into(),
            (n, "minute") if n >= 60. && n % 60. == 0. => crate::commands::many((n / 60.) as usize, "hour"),
            (n, u) => crate::commands::many(n as usize, u),
        }
    }
    /// An example of what this value does, with the other settings as they are.
    pub fn example(&self, s: &Settings, v: &Value, rates: &HashMap<String, f64>) -> String {
        let mut s = s.clone();
        if self.put(&mut s, v).is_err() {
            return String::new();
        }
        let now = now();
        let world = World {
            now,
            offset: crate::util::moment(now).offset,
            ahead: Some(crate::util::ahead),
            rates,
            other: &|_| None,
            words: &[],
            ways: s.ways,
        };
        let sum = |t: &str| {
            utakata_think::solved(t, None, &World { ways: s.ways, ..world }).map(|a| a.shown).unwrap_or_default()
        };
        let mine = s.ways.money.unwrap_or("EUR");
        match self.name {
            "currency" => match s.ways.money {
                None => sum("20 USD + 10 GBP + 0 USD"),
                // A currency without a rate says so here already.
                Some(m) => {
                    let other = if m == "USD" { "EUR" } else { "USD" };
                    let turned = sum(&format!("100 {other} in {m}"));
                    if rates.is_empty() || !rates.contains_key(m) && m != "EUR" {
                        format!("{}. {turned}", sum(&format!("0 {m} + 1234.5 {m}")))
                    } else {
                        sum(&format!("0 {m} + 1234.5 {m}"))
                    }
                }
            },
            "currency_sign" => sum(&format!("0 {mine} + 1234.5 {mine}")),
            "numbers" => sum("12345.67 + 0"),
            "decimals" => format!("2 / 3 = {}", sum("2 / 3")),
            "units" => format!("9 m² × 1 = {}", sum("3 m * 3 m * 1")).replace("9 m² × 1", "3 m × 3 m"),
            "order" => {
                let d = utakata_think::day(20_546, 0, &s.ways);
                format!(
                    "03/04/2026 is {}",
                    if s.ways.first == First::Day { d } else { utakata_think::day(20_516, 0, &s.ways) }
                )
            }
            "clock" => utakata_think::clock(63_000, &s.ways),
            "start" => utakata_think::begun(&s.start, now, world.offset, &s.ways).trim_end().into(),
            _ => String::new(),
        }
    }
}
fn either(all: &[(&str, &str)]) -> String {
    let all: Vec<String> = all.iter().map(|a| format!("\"{}\"", a.0)).collect();
    match all.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} or {last}", rest.join(", ")),
        _ => all.concat(),
    }
}

/// By "part.name", or by the name alone.
pub fn row_named(name: &str) -> Result<&'static Row, String> {
    let name = name.trim();
    ROWS.iter().find(|r| r.name == name || r.called() == name).ok_or_else(|| {
        let near: Vec<String> = ROWS
            .iter()
            .filter(|r| {
                name.len() > 2 && (r.name.contains(name) || r.title.to_lowercase().contains(&name.to_lowercase()))
            })
            .map(Row::called)
            .collect();
        format!(
            "there is no setting called \"{name}\"{}",
            if near.is_empty() {
                ". \"utakata settings\" lists them".into()
            } else {
                format!(". Did you mean {}?", near.join(" or "))
            }
        )
    })
}

/// The settings that the page in the window shows.
pub fn page(s: &Settings, rates: &HashMap<String, f64>) -> Vec<utakata_face::Setting> {
    PARTS
        .iter()
        .flat_map(|p| ROWS.iter().filter(move |r| r.part == p.0 && r.name != "folder").map(move |r| (p.1, r)))
        .map(|(part, r)| {
            let (now, first) = (r.get(s), r.first());
            let all = r.choices(&now);
            let place = |v: &Value| all.iter().position(|c| c.0 == *v);
            utakata_face::Setting {
                name: r.called(),
                part: part.into(),
                title: r.title.into(),
                about: r.says(),
                free: matches!(r.takes, Takes::Number { .. } | Takes::Text(_)),
                at: place(&now).unwrap_or(0),
                first: place(&first),
                choices: all
                    .iter()
                    .map(|(v, says)| utakata_face::Choice {
                        value: v.bare(),
                        shows: says.clone(),
                        example: r.example(s, v, rates),
                    })
                    .collect(),
            }
        })
        .collect()
}

/// One setting, for --json.
pub fn json(r: &Row, s: &Settings, rates: &HashMap<String, f64>) -> serde_json::Value {
    let now = r.get(s);
    let mut v = json!({
        "name": r.called(), "part": r.part, "title": r.title, "about": r.says(), "kind": r.kind(),
        "value": now.json(), "default": r.first().json(), "set": s.said.contains(&r.called()), "example": r.example(s, &now, rates),
        "choices": r.choices(&now).iter().map(|(c, says)| json!({"value": c.json(), "shows": says, "example": r.example(s, c, rates)})).collect::<Vec<_>>(),
    });
    if let Takes::Number { least, most, unit, .. } = r.takes {
        v["least"] = Value::Number(least).json();
        v["most"] = Value::Number(most).json();
        v["unit"] = json!(unit);
    }
    v
}

fn kind(name: &str) -> Option<Kind> {
    Some(match name {
        "plain" => Kind::Plain,
        "list" => Kind::List,
        "hamon" | "math" => Kind::Math,
        "sum" => Kind::Sum,
        "average" => Kind::Average,
        "count" => Kind::Count,
        "timer" => Kind::Timer,
        "paste" => Kind::Paste,
        _ => Kind::Code(name.strip_prefix("code")?.trim().into()),
    })
}

/// The settings, and what is wrong with them: "line 7: ...".
pub fn read(text: &str) -> (Settings, Vec<String>) {
    let (mut s, mut wrong, mut part) = (Settings::default(), vec![], String::new());
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Err(why) = one(&mut s, &mut part, line) {
            wrong.push(format!("line {}: {why}", i + 1));
        }
    }
    (s, wrong)
}

fn one(s: &mut Settings, part: &mut String, line: &str) -> Result<(), String> {
    if let Some(name) = toml::part(line) {
        let name = name?;
        *part = name.into();
        if name == "kinds" || PARTS.iter().any(|p| p.0 == name) {
            return Ok(());
        }
        return Err(format!("there is no part called [{name}]: sums, dates, notes, window, around, kinds"));
    }
    let (name, at) = toml::name(line).ok_or("this is neither a setting (name = value) nor a [part]")?;
    let v = toml::value(&line[at..])?.0;
    if part == "kinds" {
        if name.is_empty() || name.contains(char::is_whitespace) {
            return Err("a kind starts with one word".into());
        }
        let Value::Text(t) = &v else { return Err(format!("{name} is text between \" \"")) };
        let kind =
            kind(t).ok_or("a kind is plain, list, math, sum, average, count, timer, paste, or code and a language")?;
        s.words.retain(|(w, _)| w != name);
        s.words.push((name.into(), kind));
        return Ok(());
    }
    if part.is_empty() {
        return Err(format!("{name} is above the first [part]"));
    }
    let Some(r) = ROWS.iter().find(|r| r.part == part && r.name == name) else {
        let elsewhere =
            ROWS.iter().find(|r| r.name == name).map_or(String::new(), |r| format!("; it belongs to [{}]", r.part));
        return Err(format!("[{part}] has no setting called {name}{elsewhere}"));
    };
    r.put(s, &v)?;
    let called = r.called();
    if !s.said.contains(&called) {
        s.said.push(called);
    }
    Ok(())
}

pub fn file() -> PathBuf {
    config().join("utakata.toml")
}

/// The settings from the file, or the defaults without one.
pub fn load() -> (Settings, Vec<String>) {
    match fs::read(file()) {
        Ok(t) => read(&String::from_utf8_lossy(&t)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => (Settings::default(), vec![]),
        Err(e) => (Settings::default(), vec![format!("{}: {e}", file().display())]),
    }
}

/// The file as it is first written, with the currency, the numbers and the dates of this region.
fn at_first() -> String {
    ROWS.iter()
        .filter(|r| ["currency", "numbers", "order"].contains(&r.name))
        .fold(FIRST.into(), |text, r| toml::set(&text, (r.part, r.name), &r.first(), r.about))
}
/// Writes the file, with every setting in it, if there is none.
pub fn first() -> io::Result<()> {
    if fs::symlink_metadata(file()).is_ok() { Ok(()) } else { write(&file(), at_first().as_bytes()) }
}

/// Writes one value into the file, and leaves everything else there as it is.
pub fn save(r: &Row, v: &Value) -> Result<(), String> {
    let v = r.fit(v)?;
    let said = |e: io::Error| format!("{} cannot be written: {e}", file().display());
    first().map_err(said)?;
    // Two programs that change a setting at once take turns.
    let lock = fs::File::open(config()).map_err(said)?;
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX) } != 0 {
        return Err(said(io::Error::last_os_error()));
    }
    // The file may be a link into a folder of dotfiles, and stays one.
    let to = fs::canonicalize(file()).map_err(said)?;
    let was =
        String::from_utf8(fs::read(&to).map_err(said)?).map_err(|_| format!("{} is not text", file().display()))?;
    let new = toml::set(&was, (r.part, r.name), &v, r.about);
    if new == was {
        return Ok(());
    }
    if r.get(&read(&new).0) != v {
        return Err(format!(
            "Utakata cannot change {} the way it is written. Put {} = {} under [{}] in it yourself",
            file().display(),
            r.name,
            v.written(),
            r.part
        ));
    }
    let rights = fs::metadata(&to).map_err(said)?.permissions();
    if rights.readonly() {
        return Err(format!("{} is read-only", file().display()));
    }
    write(&to, new.as_bytes()).map_err(said)?;
    fs::set_permissions(&to, rights).map_err(said)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_says_the_defaults() {
        let (s, wrong) = read(FIRST);
        assert_eq!(wrong, Vec::<String>::new());
        assert_eq!(Settings { folder: None, said: vec![], ..s.clone() }, Settings::default());
        // The only one that is not a constant.
        assert_eq!(s.folder, Some(crate::util::home().join(".local/share/utakata/notes")));
        // Each is in it, with its `about` as the comment above it.
        for r in ROWS {
            assert!(s.said.contains(&r.called()), "{}", r.called());
            let about: String = r.about.lines().map(|l| format!("# {l}\n")).collect();
            assert!(FIRST.contains(&format!("{about}{} = ", r.name)), "{} has another comment in the file", r.name);
        }
    }
    #[test]
    fn what_is_wrong_is_said_by_line_and_the_rest_holds() {
        let (s, wrong) = read(
            "size = 3\n[window]\nsize = 99\nkeys = \"vim\" # mine\nkeys = \"emacs\"\ncolour = 'red'\n[nothing]\n[around]\nbell = maybe\ncollect_minutes = 2.5\nbell = false\nhello\n[kinds]\ntodo = 'list'\npy = \"code python\"\nx = \"poem\"\n[sums]\ncurrency = 'XYZ'\nclock = 12\n[dates]\nclock = 12\norder = 'moon'",
        );
        assert_eq!((s.size, s.keys.as_str(), s.bell, s.collect, s.ways.half_day), (Some(16.), "vim", false, 10, true));
        assert_eq!(s.words, vec![("todo".into(), Kind::List), ("py".into(), Kind::Code("python".into()))]);
        let lines: Vec<&str> = wrong.iter().map(|w| w.split(':').next().unwrap()).collect();
        assert_eq!(
            lines,
            [
                "line 1", "line 3", "line 5", "line 6", "line 7", "line 9", "line 10", "line 12", "line 16", "line 18",
                "line 19", "line 22"
            ]
        );
        assert_eq!(wrong[1], "line 3: size is a number from 9 to 40, or \"ghostty\"");
        assert_eq!(wrong[2], "line 5: keys is \"usual\" or \"vim\"");
        assert_eq!(wrong[10], "line 19: [sums] has no setting called clock; it belongs to [dates]");
    }
    /// A file without [sums] and [dates], as they once were, still works.
    #[test]
    fn an_old_file_is_as_before() {
        let (s, wrong) = read("[notes]\nbin_days = 5\n[window]\nsize = 18\n[around]\nbell = false\n[kinds]\n");
        assert!(wrong.is_empty());
        assert_eq!(
            Settings { said: vec![], ..s },
            Settings { bin_days: 5, size: Some(18.), bell: false, ..Settings::default() }
        );
    }
    /// Every choice can be written into the file and read from it again.
    #[test]
    fn every_choice_goes_there_and_back() {
        let rates = HashMap::from([("USD".to_string(), 1.25), ("GBP".to_string(), 0.8)]);
        for r in ROWS {
            let first = r.get(&Settings::default());
            for (v, says) in r.choices(&first) {
                assert_eq!(r.fit(&v).as_ref(), Ok(&v), "{}", r.called());
                assert_eq!(r.typed(&v.bare()).as_ref(), Ok(&v), "{} as it is typed", r.called());
                let text = toml::set(FIRST, (r.part, r.name), &v, r.about);
                let (s, wrong) = read(&text);
                assert_eq!((r.get(&s), wrong), (v.clone(), vec![]), "{}", r.called());
                assert!(!says.is_empty());
                r.example(&s, &v, &rates);
            }
            assert!(r.says().ends_with('.') && !r.says().contains('"'), "{}: {}", r.name, r.says());
            assert!(r.about.lines().all(|l| l.chars().count() < 92), "{}", r.name);
            assert!(PARTS.iter().any(|p| p.0 == r.part));
        }
    }
    #[test]
    fn as_it_is_typed() {
        let t = |n: &str, v: &str| row_named(n).and_then(|r| r.typed(v)).map(|v| v.bare());
        assert_eq!(
            [
                t("currency", "gbp"),
                t("sums.currency", "£"),
                t("currency", "None"),
                t("numbers", "1.234,56"),
                t("bell", "off"),
                t("size", "Ghostty"),
                t("clock", "12")
            ]
            .map(Result::unwrap),
            ["GBP", "GBP", "none", "12.345,67", "false", "ghostty", "12"]
        );
        assert!(t("currency", "moon").unwrap_err().contains("no currency called \"moon\""));
        assert!(t("curr", "x").unwrap_err().ends_with("Did you mean sums.currency or sums.currency_sign?"));
        for (n, v) in [
            ("bell", "perhaps"),
            ("size", "8"),
            ("decimals", "1.5"),
            ("folder", "notes"),
            ("font", " "),
            ("nothing", "1"),
        ] {
            assert!(t(n, v).is_err(), "{n} {v}");
        }
    }
    #[test]
    fn examples() {
        let rates = HashMap::from([("USD".to_string(), 1.25), ("GBP".to_string(), 0.8)]);
        let of = |n: &str, v: &str, s: &Settings| {
            let r = row_named(n).unwrap();
            r.example(s, &r.typed(v).unwrap(), &rates).replace(['\u{2009}', '\u{a0}'], " ")
        };
        let british = read("[sums]\ncurrency = 'GBP'\ncurrency_sign = true\nnumbers = '1,234.56'\n").0;
        assert_eq!(of("currency", "GBP", &british), "£1,234.50");
        assert_eq!(of("numbers", "12.345,67", &british), "12.345,67");
        assert_eq!(of("currency", "THB", &british), "฿1,234.50. There is no rate for THB");
        assert_eq!(of("currency", "none", &Settings::default()), "35.63 USD");
        assert_eq!(of("order", "day", &british), "03/04/2026 is Friday 3 April 2026");
        assert_eq!(of("order", "month", &british), "03/04/2026 is Wednesday, March 4, 2026");
        assert_eq!(of("clock", "12", &british), "5:30 pm");
        assert_eq!(of("decimals", "2", &british), "2 / 3 = 0.67");
        assert_eq!(of("units", "imperial", &british), "3 m × 3 m = 96.875 square feet");
    }
}
