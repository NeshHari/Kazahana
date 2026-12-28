//! Numbers that can be held: which one is under the caret, by how much a step changes it, and how
//! it is written afterwards, in the way it was written before. Dates and times of day can be held
//! as well. And the other way round: which number leads to an answer somebody asks for.
//!
//! That other way is in `solve/back.rs`.
mod back;

use crate::{Span, Style, World, calc, dates, units::units, ways::First};
pub use back::{Way, further, pull, seek};
use std::ops::Range;

/// A number, a date or a time in a line.
#[derive(Clone, Debug, PartialEq)]
pub struct Grip {
    /// Counted from where the line begins.
    pub at: Range<usize>,
    text: String,
    what: What,
    /// An amount of money, which has no more than two decimals.
    pub money: bool,
    /// It may go below zero: it was there already, or it is a temperature.
    below: bool,
}
#[derive(Clone, Debug, PartialEq)]
enum What {
    /// All its digits as one whole number, and how many of them are decimals.
    Number { n: i128, places: u32, group: Option<&'static str>, point: char },
    /// Days since 1970. `since`: a day without a year is the last one, not the next.
    Day { n: i64, today: i64, order: First, since: bool },
    /// Seconds since midnight.
    Time(i64),
}

const GROUPS: [&str; 6] = [",", ".", " ", "\u{2009}", "\u{202f}", "'"];
fn whole(s: &str) -> usize {
    s.bytes().take_while(u8::is_ascii_digit).count()
}

/// The number this text begins with, as `tok` reads it: its length, and how it is written.
fn number(s: &str, comma: bool) -> Option<(usize, What)> {
    let n = whole(s);
    // "007" is a name and not an amount.
    if n == 0 || n > 1 && s.starts_with('0') || s[n..].starts_with(['x', 'b', 'o']) && s.starts_with('0') {
        return None;
    }
    let (mut at, mut group, mut point) = (n, None, '.');
    if n <= 3 && !s.starts_with('0') {
        for sep in GROUPS {
            let (mut end, mut groups) = (n, 0);
            while s[end..].starts_with(sep) && whole(&s[end + sep.len()..]) == 3 {
                end += sep.len() + 3;
                groups += 1;
            }
            let p = if sep == "." { ',' } else { '.' };
            let part = s[end..].starts_with(p) && whole(&s[end + 1..]) > 0;
            if groups == 0 || sep == if comma { "," } else { "." } && groups == 1 && !part {
                continue;
            }
            (at, group, point) = (end, Some(sep), p);
            break;
        }
    }
    let mut places = 0;
    for p in if group.is_some() { vec![point] } else { vec!['.', ','] } {
        let k = if s[at..].starts_with(p) { whole(&s[at + 1..]) } else { 0 };
        if k == 0 || k > 12 {
            continue;
        }
        (places, point) = (k as u32, p);
        at += 1 + k;
        break;
    }
    // Without decimals the ways of the user say how some would be written.
    if places == 0 && group.is_none() && comma {
        point = ',';
    }
    let rest = &s.as_bytes()[at..];
    if rest.first().is_some_and(|c| c | 32 == b'e')
        && rest.get(1).is_some_and(|c| c.is_ascii_digit() || matches!(c, b'-' | b'+'))
    {
        return None;
    }
    let digits: String = s[..at].chars().filter(char::is_ascii_digit).collect();
    if digits.len() > 18 {
        return None;
    }
    Some((at, What::Number { n: digits.parse().ok()?, places, group, point }))
}

fn spelt(n: i128, places: u32, group: Option<&str>, point: char) -> String {
    let s = format!("{:0>1$}", n.unsigned_abs(), places as usize + 1);
    let (a, b) = s.split_at(s.len() - places as usize);
    let mut out = String::from(if n < 0 { "-" } else { "" });
    for (i, c) in a.chars().enumerate() {
        if i > 0 && (a.len() - i) % 3 == 0 {
            out.push_str(group.unwrap_or(""));
        }
        out.push(c);
    }
    if places > 0 {
        out.push(point);
        out.push_str(b);
    }
    out
}

/// "24 Dec", "24.12.2026", "2026-12-24" and so on with another day in it.
fn dated(text: &str, old: i64, new: i64, order: First, year: bool) -> String {
    let ((_, om, od), (y, m, d)) = (dates::date(old), dates::date(new));
    // Runs of digits and of letters, with what is between them.
    let mut runs: Vec<Range<usize>> = vec![];
    let kind = |b: u8| {
        if b.is_ascii_digit() {
            1
        } else if b.is_ascii_alphabetic() {
            2
        } else {
            0
        }
    };
    for (i, b) in text.bytes().enumerate() {
        match runs.last_mut() {
            Some(r) if kind(b) > 0 && r.end == i && kind(text.as_bytes()[i - 1]) == kind(b) => r.end = i + 1,
            _ if kind(b) > 0 => runs.push(i..i + 1),
            _ => {}
        }
    }
    let of = |r: &Range<usize>| &text[r.clone()];
    let digit = |r: &Range<usize>| of(r).starts_with(|c: char| c.is_ascii_digit());
    let numbers: Vec<usize> = (0..runs.len()).filter(|i| digit(&runs[*i])).collect();
    let word = |was: &str, full: &str| {
        let s = if was.len() > 3 && was.len() != 4
            || was.eq_ignore_ascii_case("may")
            || was.len() == 4 && ["june", "july"].contains(&was.to_ascii_lowercase().as_str())
        {
            full.to_string()
        } else {
            full[..3].to_string()
        };
        if was.bytes().all(|b| b.is_ascii_lowercase()) {
            s.to_lowercase()
        } else if was.bytes().all(|b| b.is_ascii_uppercase()) {
            s.to_uppercase()
        } else {
            s
        }
    };
    let mut put: Vec<(Range<usize>, String)> = vec![];
    let named = runs.iter().position(|r| dates::month_named(&text[r.start..]).is_some() && !digit(r));
    // "end of the month" has no other day in it.
    if named.is_none() && numbers.is_empty() {
        return dates::iso(new);
    }
    let mut has_year = false;
    if let Some(k) = named {
        for (i, r) in runs.iter().enumerate() {
            if i == k {
                put.push((r.clone(), word(of(r), dates::month_name(m))));
            } else if digit(r) && r.len() == 4 {
                has_year = true;
                put.push((r.clone(), y.to_string()));
            } else if digit(r) {
                put.push((r.clone(), if of(r).starts_with('0') { format!("{d:02}") } else { d.to_string() }));
            } else if dates::weekday_named(&text[r.start..]).is_some() {
                put.push((r.clone(), word(of(r), dates::day_name(new))));
            } else if ["st", "nd", "rd", "th"].iter().any(|o| of(r).eq_ignore_ascii_case(o)) {
                put.push((
                    r.clone(),
                    match (d % 10, d) {
                        (_, 11..=13) => "th",
                        (1, _) => "st",
                        (2, _) => "nd",
                        (3, _) => "rd",
                        _ => "th",
                    }
                    .into(),
                ));
            }
        }
    } else {
        let short = numbers.iter().any(|i| runs[*i].len() == 1);
        let two = |n: i64| if short { n.to_string() } else { format!("{n:02}") };
        let first: i64 = of(&runs[numbers[0]]).parse().unwrap_or(0);
        let month_first = text.contains('/')
            && if om == od { order != First::Day } else { first == om && (od > 12 || order != First::Day) };
        let all = if runs[numbers[0]].len() == 4 {
            [y.to_string(), format!("{m:02}"), format!("{d:02}")]
        } else if month_first {
            [two(m), two(d), y.to_string()]
        } else {
            [two(d), two(m), y.to_string()]
        };
        for (i, s) in numbers.iter().zip(all) {
            let r = runs[*i].clone();
            let s = if s.len() == 4 && r.len() == 2 { s[2..].to_string() } else { s };
            put.push((r, s));
        }
        has_year = numbers.len() > 2;
    }
    let mut out = text.to_string();
    let month_first = named.is_some_and(|k| numbers.first().is_none_or(|n| *n > k));
    for (r, s) in put.into_iter().rev() {
        out.replace_range(r, &s);
    }
    if year && !has_year {
        out += &if named.is_none() {
            y.to_string()
        } else if month_first {
            format!(", {y}")
        } else {
            format!(" {y}")
        };
    }
    out
}

fn timed(text: &str, s: i64) -> String {
    let (h, m, sec) = (s / 3600, s / 60 % 60, s % 60);
    let half = text.find(|c: char| c.is_alphabetic());
    let digits = &text[..half.unwrap_or(text.len())];
    let parts = digits.matches(':').count();
    let hour = if half.is_some() { if h % 12 == 0 { 12 } else { h % 12 } } else { h };
    let mut out = if whole(text) == 2 && half.is_none() || text.starts_with('0') {
        format!("{hour:02}")
    } else {
        hour.to_string()
    };
    if parts > 0 || m > 0 || sec > 0 {
        out += &format!(":{m:02}");
    }
    if parts > 1 || sec > 0 {
        out += &format!(":{sec:02}");
    }
    if let Some(at) = half {
        let was = &text[at..];
        let is = if h < 12 { "am" } else { "pm" };
        out += &digits[digits.trim_end().len()..];
        out += &if was.starts_with(|c: char| c.is_ascii_uppercase()) { is.to_uppercase() } else { is.into() };
    }
    out
}

impl Grip {
    /// The number, date or time that `line` begins with from `from` on, up to `to` at most.
    fn read(line: &str, from: usize, to: usize, w: &World) -> Option<Grip> {
        let s = line.get(from..to)?;
        let new = |n: usize, what| Grip { at: from..from + n, text: s[..n].into(), what, money: false, below: false };
        let today = calc::today(w);
        // "Thursday 24 Dec".
        let skip =
            dates::weekday_named(s).map_or(0, |(n, _)| n + s[n..].len() - s[n..].trim_start_matches([' ', ',']).len());
        if let Some((n, d)) = dates::read(&s[skip..], today, w.ways.first) {
            let since = d.free && line[..from].to_lowercase().split(|c: char| !c.is_alphabetic()).any(|w| w == "since");
            return Some(new(
                skip + n,
                What::Day {
                    n: if since { dates::nearest(d.n, today, true) } else { d.n },
                    today,
                    order: w.ways.first,
                    since,
                },
            ));
        }
        if skip > 0 {
            return None;
        }
        if let Some((n, t)) = dates::time(s) {
            return Some(new(n, What::Time(t)));
        }
        let (n, what) = number(s, w.ways.comma())?;
        let mut g = new(n, what);
        let (before, after) = (&line[..from], line[g.at.end..].trim_start());
        // "1/2" and "1 1/2" stay as they are, and so does "7zip".
        if s[n..].contains('/')
            || s[n..].trim_start().starts_with(['½', '⅓', '⅔', '¼', '¾'])
            || before.ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '.')
        {
            return None;
        }
        g.money = units().longest(after).is_some_and(|u| u.1[0].code.is_some())
            || before.trim_end().ends_with(['$', '€', '£', '¥', '₹', '₩', '₺', '฿', '₱', '₪']);
        g.below = after.starts_with('°');
        if let Some(b) = before.strip_suffix('-')
            && (b.trim_end().is_empty() || b.trim_end().ends_with([':', '=', '(', '*', '/', '^', ',']))
        {
            g.at.start -= 1;
            g.text.insert(0, '-');
            g.below = true;
            if let What::Number { n, .. } = &mut g.what {
                *n = -*n;
            }
        }
        Some(g)
    }
    /// The one in a text of its own, such as an answer: "10 800.00 EUR".
    pub fn alone(text: &str, w: &World) -> Option<Grip> {
        (0..text.len()).filter(|i| text.is_char_boundary(*i)).find_map(|i| Grip::read(text, i, text.len(), w))
    }

    /// Its own steps, counted in its last digit, in days or in seconds: 900 by 10, 4.5 by 0.1.
    fn step(&self) -> i128 {
        match &self.what {
            What::Day { .. } => 1,
            What::Time(s) => match s {
                s if s % 60 != 0 => 1,
                s if s % 900 == 0 => 900,
                s if s % 300 == 0 => 300,
                _ => 60,
            },
            What::Number { n, places, .. } => {
                let n = n.abs();
                if n == 0 {
                    return if *places == 2 { 10 } else { 1 };
                }
                // A price such as 39.99 keeps its end.
                if *places == 2 && matches!(n % 100, 95 | 99) {
                    return 100;
                }
                let digits = n.to_string().len() as u32;
                if digits < 3 {
                    return 1;
                }
                let most = 10i128.pow((digits - 3).max(1));
                let mut step = 1;
                while step < most && n % (step * 10) == 0 {
                    step *= 10;
                }
                if step == 1 && n % 5 == 0 { 5 } else { step }
            }
        }
    }
    /// How many steps a big one is: ten, a week, an hour.
    pub fn big(&self) -> i64 {
        match &self.what {
            What::Day { .. } => 7,
            What::Time(_) => (3600 / self.step().max(60)) as i64,
            What::Number { .. } => 10,
        }
    }
    /// As many of these steps as there is room for: an amount stops at zero, a time at midnight.
    pub fn room(&self, steps: i64) -> i64 {
        let step = self.step();
        let fit = |low: i128, high: i128, n: i128| (steps as i128).clamp(-((n - low) / step), (high - n) / step) as i64;
        match &self.what {
            What::Day { n, .. } => {
                fit(dates::number(1900, 1, 1) as i128, dates::number(2100, 12, 31) as i128, *n as i128)
            }
            What::Time(s) => fit(0, 86399, *s as i128),
            What::Number { n, .. } => {
                let most = 10i128.pow(17);
                fit(if self.below { -most } else { 0 }, most, *n)
            }
        }
    }
    /// How it is written so many steps further.
    pub fn moved(&self, steps: i64) -> String {
        if steps == 0 {
            return self.text.clone();
        }
        let by = self.step() * steps as i128;
        match &self.what {
            What::Number { n, places, .. } => self.with(n + by, *places),
            What::Day { n, .. } => self.with(*n as i128 + by, 0),
            What::Time(s) => self.with(*s as i128 + by, 0),
        }
    }
    /// With another value: all its digits, of which `places` are decimals; or a day, or a second.
    fn with(&self, to: i128, places: u32) -> String {
        match &self.what {
            What::Number { group, point, .. } => spelt(to, places, *group, *point),
            What::Time(_) => timed(&self.text, to.clamp(0, 86399) as i64),
            What::Day { n, today, order, since } => {
                let to = to.clamp(-(1 << 40), 1 << 40) as i64;
                let reads = |s: &str| {
                    let skip = dates::weekday_named(s)
                        .map_or(0, |(n, _)| n + s[n..].len() - s[n..].trim_start_matches([' ', ',']).len());
                    dates::read(&s[skip..], *today, *order).is_some_and(|(k, d)| {
                        k + skip == s.len()
                            && to == if d.free && *since { dates::nearest(d.n, *today, true) } else { d.n }
                    })
                };
                // Without its year it can mean the same day a year later. Then it gets one.
                let all = [dated(&self.text, *n, to, *order, false), dated(&self.text, *n, to, *order, true)];
                all.into_iter().find(|s| reads(s)).unwrap_or_else(|| dates::iso(to))
            }
        }
    }
    pub fn text(&self) -> &str {
        &self.text
    }
}

/// Everything in a line that counts in its sum and can be held.
pub fn grips(line: &str, spans: &[Span], w: &World) -> Vec<Grip> {
    spans
        .iter()
        .filter(|s| matches!(s.style, Style::Number | Style::Date) && s.at.end <= line.len())
        .filter_map(|s| Grip::read(line, s.at.start, s.at.end, w))
        .collect()
}
/// The one at the caret, or else the nearest in the line. Where nothing is worked out any number will do.
pub fn grip(line: &str, spans: &[Span], at: usize, w: &World) -> Option<Grip> {
    let mut all = grips(line, spans, w);
    if all.is_empty() {
        let mut from = 0;
        while from < line.len() {
            match line.is_char_boundary(from).then(|| Grip::read(line, from, line.len(), w)).flatten() {
                Some(g) => {
                    from = g.at.end.max(from + 1);
                    all.push(g);
                }
                None => from += line[from..].bytes().take_while(u8::is_ascii_digit).count().max(1),
            }
        }
    }
    let far = |g: &Grip| if at < g.at.start { g.at.start - at } else { at.saturating_sub(g.at.end) };
    // At a number that cannot be held no other one is meant.
    let digit = |b: Option<&u8>| b.is_some_and(u8::is_ascii_digit);
    let on = digit(line.as_bytes().get(at)) || at > 0 && digit(line.as_bytes().get(at - 1));
    all.into_iter().min_by_key(far).filter(|g| !on || far(g) == 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Digits, Reader, Ways};
    use std::collections::HashMap;
    /// The line after so many steps of the number at the "|", where today is 22 December 2026.
    fn step(typed: &str, steps: i64, ways: Ways) -> String {
        let rates = HashMap::new();
        let w = World {
            now: 1_797_941_100_000,
            offset: 3600,
            ahead: None,
            rates: &rates,
            other: &|_| None,
            words: &[],
            ways,
        };
        let at = typed.find('|').unwrap();
        let line = typed.replace('|', "");
        let note = format!("math\n{line}");
        let mut r = Reader::default();
        let spans = r.read(&note, 0..note.len(), &w).lines[1].spans.clone();
        let g = grip(&line, &spans, at, &w).unwrap_or_else(|| panic!("nothing to hold in {line}"));
        let mut out = line.clone();
        out.replace_range(g.at.clone(), &g.moved(g.room(steps)));
        out
    }
    #[test]
    fn steps_that_fit() {
        for (typed, n, is) in [
            ("rent: 9|00 EUR", 1, "rent: 910 EUR"),
            ("rent: |900 EUR", -90, "rent: 0 EUR"),
            ("rent: 900| EUR", 11, "rent: 1010 EUR"),
            ("4|.5 h * 2", 1, "4.6 h * 2"),
            ("20|% off 80 EUR", 1, "21% off 80 EUR"),
            ("20% off 8|0 EUR", -1, "20% off 79 EUR"),
            ("2 x 14,1|20 JPY", 1, "2 x 14,130 JPY"),
            ("9|90 + 1", 1, "1000 + 1"),
            ("9,9|90 EUR", 1, "10,000 EUR"),
            ("1 2|00 EUR", -30, "900 EUR"),
            ("3|9.99 EUR", 1, "40.99 EUR"),
            ("4.5|0 EUR", 1, "4.60 EUR"),
            ("84.|50 EUR", -1, "84.40 EUR"),
            ("250|000 / 12", 1, "251000 / 12"),
            ("145| EUR", 1, "150 EUR"),
            ("$9|00 * 2", 1, "$910 * 2"),
            ("t: |3 °C", -5, "t: -2 °C"),
            ("(-|5) * 2", 7, "(2) * 2"),
            ("0.0|5 * 2", 1, "0.06 * 2"),
            ("10| - 3", -99, "0 - 3"),
            ("5 mil|lion / 3", 1, "6 million / 3"),
            ("3 nights at 95 EUR|", 1, "3 nights at 96 EUR"),
        ] {
            assert_eq!(step(typed, n, Ways::default()), is, "{typed} by {n}");
        }
        let comma = Ways { digits: Digits::Point, ..Ways::default() };
        assert_eq!([step("4,|5 * 2", 1, comma), step("1.2|00 * 2", 1, comma)], ["4,6 * 2", "1.210 * 2"]);
    }
    #[test]
    fn days_and_times() {
        for (typed, n, is) in [
            ("days until 2|4 Dec", 1, "days until 25 Dec"),
            ("days until 24 De|c", 8, "days until 1 Jan"),
            ("24 De|c + 2 weeks", -3, "21 Dec 2026 + 2 weeks"),
            ("days since 1 Ma|rch", -1, "days since 28 February"),
            ("days since 20 De|c", 1, "days since 21 Dec"),
            ("24.12.20|26 + 1 day", 8, "01.01.2027 + 1 day"),
            ("2026-12-3|1 + 1 day", 1, "2027-01-01 + 1 day"),
            ("Dec 3|1, 2026 + 1 day", 1, "Jan 1, 2027 + 1 day"),
            ("1s|t of January + 2 days", 1, "2nd of January + 2 days"),
            ("12/2|4/2026 + 1 day", 1, "12/25/2026 + 1 day"),
            ("12/2|4/2026 + 1 day", -14, "2026-12-10 + 1 day"),
            ("9:3|0 + 3 h", 1, "9:45 + 3 h"),
            ("17:|30 + 3 h", 4, "18:30 + 3 h"),
            ("5|pm London", 1, "5:15pm London"),
            ("11:4|5 am + 1 h", 1, "12:00 pm + 1 h"),
            ("23:5|5 + 1 h", 3, "23:55 + 1 h"),
            ("0|9:10 + 1 h", 1, "09:15 + 1 h"),
            ("end of the mon|th + 1 day", 1, "2027-01-01 + 1 day"),
            ("start of the y|ear + 1 day", 1, "2026-01-02 + 1 day"),
        ] {
            assert_eq!(step(typed, n, Ways::default()), is, "{typed} by {n}");
        }
    }
    #[test]
    fn what_cannot_be_held() {
        let rates = HashMap::new();
        let w = World {
            now: 0,
            offset: 0,
            ahead: None,
            rates: &rates,
            other: &|_| None,
            words: &[],
            ways: Ways::default(),
        };
        for line in ["007", "0171 5550", "0xff", "1e5", "7", "B12", "three"] {
            assert_eq!(grip(line, &[], 0, &w).is_some(), line == "7", "{line}");
        }
        // There and back is what it was.
        for line in ["900", "1,234.50", "24 Dec 2026", "17:30", "3 Mar", "01/02/2027"] {
            let g = grip(line, &[], 0, &w).unwrap();
            assert_eq!((g.moved(0), g.at.clone()), (line.to_string(), 0..line.len()));
            for n in [-3, 1, 40] {
                let to = g.moved(n);
                let h = grip(&to, &[], 0, &w).unwrap();
                assert_eq!(h.at, 0..to.len(), "{line} by {n}: {to}");
            }
        }
    }
}
