//! Notes for the command line: finding one by its title, slot or id, and printing
//! them as lines or as JSON.
use crate::settings::Settings;
use crate::util::*;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::fs;
use utakata_keep::{Keep, Note, Rules};
use utakata_think::{Reader, World};

pub fn open(s: &Settings) -> Result<Keep, String> {
    let folder = s.folder();
    Keep::open(&folder).map_err(|e| format!("The notes in {} cannot be opened: {e}", folder.display()))
}

/// Puts old notes into the bin and empties the bin, as the settings say. The window
/// notices, as it does with any program that changes the notes.
pub fn tidy(s: &Settings, now: u64) -> Result<(), String> {
    let mut keep = open(s)?;
    let goes = (s.goes_days > 0).then(|| u64::from(s.goes_days) * 86_400_000);
    let done = keep
        .set_rules(Rules { thrown_days: Some(s.bin_days), goes_after: goes }, now)
        .and_then(|()| keep.tidy(now))
        .and_then(|_| keep.settle());
    done.map_err(|e| format!("Old notes could not be tidied: {e}"))
}

/// The first line with something in it, without its marks.
pub fn title(text: &str) -> String {
    let line = text.lines().map(|l| l.trim().trim_start_matches('#').trim()).find(|l| !l.is_empty()).unwrap_or("");
    let line = ["- [ ] ", "- [x] ", "- ", "* "].iter().find_map(|m| line.strip_prefix(m)).unwrap_or(line);
    line.chars().take(120).collect()
}
pub fn called(n: &Note) -> String {
    let t = title(&n.text);
    if t.is_empty() { "(empty)".into() } else { t }
}

/// Finds a note by its id, its slot (1 to 9), its title or a part of that. It is an
/// error if several match.
pub fn find<'a>(notes: &'a [Note], what: &str) -> Result<&'a Note, String> {
    if let Some(n) = notes.iter().find(|n| n.id == what) {
        return Ok(n);
    }
    if let Some(slot) = what.parse::<u8>().ok().filter(|n| (1..=9).contains(n))
        && let Some(n) = notes.iter().find(|n| n.slot == Some(slot))
    {
        return Ok(n);
    }
    let small = what.trim().to_lowercase();
    if small.is_empty() {
        return Err("Name a note by its title, its slot or its id".into());
    }
    let titles: Vec<(String, &Note)> = notes.iter().map(|n| (title(&n.text).to_lowercase(), n)).collect();
    let fits: [&dyn Fn(&str) -> bool; 3] = [&|t| t == small, &|t| t.starts_with(&small), &|t| t.contains(&small)];
    for fit in fits {
        let all: Vec<&Note> = titles.iter().filter(|(t, _)| fit(t)).map(|(_, n)| *n).collect();
        match all.as_slice() {
            [] => {}
            [one] => return Ok(one),
            many => {
                let some: Vec<String> = many.iter().take(6).map(|n| format!("\n  {}  {}", n.id, called(n))).collect();
                return Err(format!(
                    "{} notes match \"{what}\". Type more of the title, or an id:{}",
                    many.len(),
                    some.concat()
                ));
            }
        }
    }
    Err(format!("There is no note called \"{what}\""))
}
/// The note that was named, or the one in front.
pub fn meant<'a>(keep: &'a Keep, what: Option<&str>) -> Result<&'a Note, String> {
    match what {
        Some(w) => find(keep.notes(), w),
        None => keep.notes().first().ok_or("There are no notes yet. \"utakata new\" makes one".into()),
    }
}

pub fn json(n: &Note, whole: bool) -> Value {
    let mut v = json!({"id": n.id, "title": title(&n.text), "made": n.made, "changed": n.changed, "slot": n.slot, "locked": n.locked, "goes": n.goes, "thrown": n.thrown});
    if whole {
        v["text"] = json!(n.text);
    } else {
        // The start of the text after the title, for a list that shows it small.
        let rest: Vec<&str> = n.text.lines().map(str::trim).filter(|l| !l.is_empty()).skip(1).take(4).collect();
        v["more"] = json!(rest.join("\n").chars().take(240).collect::<String>());
    }
    v
}

pub fn line(n: &Note, now: u64) -> String {
    let slot = n.slot.map_or(" ".into(), |s| s.to_string());
    format!(
        "{slot} {:>12}  {}{}",
        when(n.thrown.unwrap_or(n.changed), now),
        called(n),
        if n.locked { "  (locked)" } else { "" }
    )
}

/// The text with `more` added on a new line.
pub fn joined(text: &str, more: &str) -> String {
    let text = if text.is_empty() || text.ends_with('\n') { text.to_string() } else { format!("{text}\n") };
    text + more.trim_end_matches('\n')
}

// --- Sums

pub fn rates_kept() -> (Value, HashMap<String, f64>) {
    let v: Value = fs::read(states().join("watari/rates.json"))
        .ok()
        .and_then(|t| serde_json::from_slice(&t).ok())
        .unwrap_or_default();
    let all =
        v["rates"].as_object().into_iter().flatten().filter_map(|(k, r)| Some((k.clone(), r.as_f64()?))).collect();
    (v, all)
}
/// Has watari ask for the rates if the last answer is more than a day old.
pub fn ask_rates() -> Result<(), String> {
    let age = rates_kept().0["asked"].as_u64().and_then(|t| now().checked_sub(t));
    if age.is_none_or(|a| a > 86_400_000) {
        ask("watari", &["rates"], b"")?;
    }
    Ok(())
}
/// The rates, asked for once a day and only when they are needed.
pub fn rates(text: &str) -> HashMap<String, f64> {
    if utakata_think::has_money(text) {
        // Without an answer those that are here have to do.
        let _ = ask_rates();
    }
    rates_kept().1
}

/// Reads a text as the window does, sums and all.
pub fn reading<T>(text: &str, notes: &[Note], s: &Settings, with: impl FnOnce(&utakata_think::Reading) -> T) -> T {
    let rates = rates(text);
    let now = now();
    let other = |t: &str| find(notes, t).ok().map(|n| n.text.clone());
    let world = World {
        now,
        offset: moment(now).offset,
        ahead: Some(ahead),
        rates: &rates,
        other: &other,
        words: &s.words,
        ways: s.ways,
    };
    with(Reader::default().read(text, 0..text.len(), &world))
}

/// Each line and its answer.
pub fn sums(text: &str, notes: &[Note], s: &Settings) -> Vec<(String, Option<utakata_think::Answer>)> {
    // In a math note a line needs no = to be a sum.
    let all = format!("math\n{text}");
    reading(&all, notes, s, |r| {
        r.lines
            .iter()
            .skip(1)
            .filter(|l| !all[l.at.clone()].trim().is_empty())
            .map(|l| (all[l.at.clone()].trim().to_string(), l.answer.clone()))
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn note(id: &str, text: &str, slot: Option<u8>) -> Note {
        Note { id: id.into(), text: text.into(), made: 0, changed: 0, slot, locked: false, goes: None, thrown: None }
    }
    #[test]
    fn found_by_what_one_calls_it() {
        let all = [
            note("a1", "# Shopping list\nmilk", None),
            note("b2", "Rent\n900", Some(3)),
            note("c3", "Rent of the car", None),
            note("d4", "", None),
            note("e5", "Shop hours", None),
        ];
        let id = |w: &str| find(&all, w).map(|n| n.id.as_str());
        assert_eq!(
            [id("c3"), id("3"), id("rent"), id("CAR"), id("shopping")],
            [Ok("c3"), Ok("b2"), Ok("b2"), Ok("c3"), Ok("a1")]
        );
        assert!(id("shop").unwrap_err().starts_with("2 notes"));
        assert!(id("4").is_err() && id("").is_err() && id("tea").is_err());
    }
    #[test]
    fn titles() {
        assert_eq!(title("\n\n## Plan ##\nx"), "Plan ##");
        assert_eq!(title("- [ ] milk"), "milk");
        assert_eq!(title("é".repeat(200).as_str()).chars().count(), 120);
        assert_eq!(title(" \n"), "");
    }
    #[test]
    fn what_has_had_its_time() {
        const DAY: u64 = 86_400_000;
        let folder = std::env::temp_dir().join(format!("utakata-tidy-{}", std::process::id()));
        let s = Settings { folder: Some(folder.clone()), bin_days: 30, goes_days: 7, ..Settings::default() };
        let start = 1_800_000_000_000;
        {
            let mut k = open(&s).unwrap();
            k.make("goes by itself", start).unwrap();
            let slot = k.make("stays", start).unwrap();
            k.slot(&slot, Some(1)).unwrap();
            let id = k.make("thrown", start).unwrap();
            k.throw(&id, start).unwrap();
            k.settle().unwrap();
        }
        let left = || {
            let k = open(&s).unwrap();
            (k.notes().len(), k.thrown().len())
        };
        tidy(&s, start).unwrap();
        assert_eq!(left(), (2, 1));
        tidy(&s, start + 8 * DAY).unwrap();
        assert_eq!(left(), (1, 2));
        tidy(&s, start + 31 * DAY).unwrap();
        assert_eq!(left(), (1, 1));
        let _ = fs::remove_dir_all(folder);
    }
    #[test]
    fn at_the_end() {
        assert_eq!(joined("a", "b\n"), "a\nb");
        assert_eq!(joined("a\n", "b"), "a\nb");
        assert_eq!(joined("", "b\n\n"), "b");
    }
}
