//! What could be written at the caret: names in this note, units after a number, the words for a
//! kind of note, commands after "::", and notes after "[[".
use crate::{
    Offer, World, code,
    tok::FUNCTIONS,
    units::{small, units},
    zones,
};
use std::ops::Range;

const MOST: usize = 8;
const KINDS: &[(&str, &str)] = &[
    ("list", "A list with boxes"),
    ("math", "Every line is a sum"),
    ("sum", "Adds up its lines"),
    ("average", "The average of its lines"),
    ("count", "Counts its lines"),
    ("code", "Code in colours"),
    ("timer", "Timers and rounds"),
    ("paste", "Collects what is copied"),
];

pub struct Known<'a> {
    /// The names in the note, each with its value.
    pub names: &'a mut dyn Iterator<Item = (&'a str, String)>,
    pub commands: &'a [(String, String)],
    pub titles: &'a [String],
    /// A note of sums: names and units are offered while typing.
    pub sums: bool,
    pub code: bool,
}

fn fits(name: &str, typed: &str) -> bool {
    let mut n = name.chars().map(small);
    typed.chars().map(small).all(|c| n.next() == Some(c))
}

fn small_has(text: &str, name: &str) -> bool {
    text.chars().map(small).collect::<String>().contains(name)
}

pub fn at(text: &str, line: Range<usize>, first: bool, caret: usize, known: Known, w: &World) -> Vec<Offer> {
    let Some(before) = text.get(line.start..caret).filter(|b| b.len() < 1000) else { return vec![] };
    let mut out: Vec<Offer> = vec![];
    let from = |typed: &str| caret - typed.len()..caret;
    if let Some(i) = before.rfind("::")
        && (i == 0 || before[..i].ends_with(char::is_whitespace))
        && !before[i + 2..].contains(char::is_whitespace)
    {
        let typed = &before[i + 2..];
        out.extend(known.commands.iter().filter(|(n, _)| fits(n, typed)).take(MOST).map(|(n, about)| Offer {
            at: from(typed),
            with: n.clone(),
            shown: format!("::{n}"),
            about: about.clone(),
        }));
        return out;
    }
    if let Some(i) = before.rfind("[[")
        && !before[i..].contains("]]")
    {
        let typed = &before[i + 2..];
        out.extend(known.titles.iter().filter(|n| fits(n, typed)).take(MOST).map(|n| Offer {
            at: from(typed),
            with: format!("{n}]]"),
            shown: n.clone(),
            about: "A note".into(),
        }));
        return out;
    }
    if first {
        let typed = before.trim_start();
        if let Some(lang) = typed.strip_prefix("code ") {
            out.extend(code::names().filter(|n| fits(n, lang) && *n != lang).take(MOST).map(|n| Offer {
                at: from(lang),
                with: n.into(),
                shown: n.into(),
                about: "Code in colours".into(),
            }));
            return out;
        }
        if !typed.is_empty() && text.get(caret..line.end).is_some_and(|r| r.trim().is_empty()) {
            out.extend(KINDS.iter().filter(|(n, _)| fits(n, typed) && *n != typed).map(|(n, about)| Offer {
                at: from(typed),
                with: (*n).into(),
                shown: (*n).into(),
                about: (*about).into(),
            }));
            out.extend(w.words.iter().filter(|(n, _)| fits(n, typed) && n != typed).map(|(n, _)| Offer {
                at: from(typed),
                with: n.clone(),
                shown: n.clone(),
                about: "A kind of your own".into(),
            }));
        }
    }
    if known.code || !known.sums {
        out.truncate(MOST);
        return out;
    }
    let word =
        before.char_indices().rev().take_while(|(_, c)| c.is_alphabetic()).last().map_or("", |(i, _)| &before[i..]);
    let lead = &before[..before.len() - word.len()];
    let number = lead.trim_end().ends_with(|c: char| c.is_ascii_digit());
    let turning = ["in", "to"].iter().any(|t| {
        lead.trim_end().ends_with(t)
            && lead.ends_with(' ')
            && lead.trim_end()[..lead.trim_end().len() - 2].ends_with(' ')
    });
    if !word.is_empty() || turning {
        // A name of several words may have begun further back.
        if !number && !turning {
            let starts: Vec<&str> = before
                .char_indices()
                .filter(|(i, c)| c.is_alphabetic() && !before[..*i].ends_with(char::is_alphanumeric))
                .map(|(i, _)| &before[i..])
                .rev()
                .take(4)
                .collect();
            for (name, value) in known.names {
                if let Some(typed) = starts.iter().rev().find(|s| fits(name, s) && name.len() > s.len()) {
                    out.push(Offer { at: from(typed), with: name.into(), shown: name.into(), about: value });
                    if out.len() >= 200 {
                        break;
                    }
                }
            }
            out.sort_by(|a, b| a.with.len().cmp(&b.with.len()).then(a.with.cmp(&b.with)));
        }
        // What is a unit already is whole: "in EUR" does not ask for "euros", nor "to cm" for square ones. One letter may be any of many.
        if (number || turning) && !(word.len() > 1 && (crate::ways::money(word).is_some() || units().whole(word))) {
            let mut had: Vec<&str> = vec![];
            for u in units().all() {
                let Some(n) = [&u.many, &u.one].into_iter().find(|n| fits(n, word) && n.as_str() != word) else {
                    continue;
                };
                if !had.contains(&n.as_str()) {
                    had.push(n);
                    out.push(Offer {
                        at: from(word),
                        with: n.clone(),
                        shown: n.clone(),
                        about: crate::units::kind(u.dim).into(),
                    });
                }
            }
            // The full names, once enough is typed: "5 kilom".
            if word.len() > 2 {
                // One name for each unit: the longest, and the last of those, is the plural.
                let mut each: std::collections::HashMap<&str, (&str, _)> = std::collections::HashMap::new();
                for (n, u) in units().names().filter(|(n, _)| fits(n, word) && n.len() > word.len() && !had.contains(n))
                {
                    let e = each.entry(&u.one).or_insert((n, u));
                    if (n.len(), n) > (e.0.len(), e.0) {
                        *e = (n, u);
                    }
                }
                let mut long: Vec<(&str, _)> =
                    each.into_values().filter(|(_, u)| !had.contains(&u.many.as_str())).collect();
                long.sort_unstable_by(|a, b| a.0.len().cmp(&b.0.len()).then(a.0.cmp(b.0)));
                out.extend(long.into_iter().map(|(n, u)| Offer {
                    at: from(word),
                    with: n.into(),
                    shown: n.into(),
                    about: crate::units::kind(u.dim).into(),
                }));
            }
            // Places are offered only after a time.
            let time = lead.contains(':')
                || ["now", "am ", "pm "].iter().any(|t| lead.contains(t))
                || zones::names().any(|z| z.len() > 3 && small_has(lead, z));
            if turning && time {
                let mut z: Vec<&str> =
                    zones::names().filter(|z| word.len() > 1 && fits(z, word) && *z != word).collect();
                z.sort_unstable();
                out.extend(z.into_iter().map(|z| Offer {
                    at: from(word),
                    with: z.into(),
                    shown: z.into(),
                    about: "The time there".into(),
                }));
            }
        } else if word.len() > 1 {
            for (n, about) in [
                ("total", "All lines above"),
                ("subtotal", "The lines since the last gap"),
                ("average", "The average of the lines above"),
                ("today", "The date"),
                ("tomorrow", "The date"),
                ("days until", "Up to a date"),
                ("working days until", "Monday to Friday, up to a date"),
            ] {
                if fits(n, word) && n != word {
                    out.push(Offer { at: from(word), with: n.into(), shown: n.into(), about: about.into() });
                }
            }
            let mut f: Vec<&&str> = FUNCTIONS.iter().filter(|f| fits(f, word)).collect();
            f.sort_unstable();
            out.extend(f.into_iter().map(|f| Offer {
                at: from(word),
                with: format!("{f}("),
                shown: format!("{f}( )"),
                about: "A function".into(),
            }));
        }
    }
    out.truncate(MOST);
    out
}
