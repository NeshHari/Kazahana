//! Dates and times of day as people write them. Days count from 1 January 1970.
use crate::{
    units::{letter, small},
    ways::{First, Ways},
};

/// A day, with a time if one was given.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Day {
    pub n: i64,
    pub second: Option<i64>,
    /// Given without a year: the one that fits is taken.
    pub free: bool,
    /// Day and month could be the other way round. The answer says how it was read.
    pub unsure: bool,
}
impl Day {
    pub fn on(n: i64) -> Day {
        Day { n, second: None, free: false, unsure: false }
    }
}

/// No dates further away than this many days.
pub const FAR: i64 = 3_000_000;
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

/// The number of a calendar date (after Howard Hinnant's "days from civil").
pub fn number(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
}
pub fn date(n: i64) -> (i64, i64, i64) {
    let z = n + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}
fn long(y: i64, m: i64) -> i64 {
    if m == 12 { 31 } else { number(y, m + 1, 1) - number(y, m, 1) }
}
fn real(y: i64, m: i64, d: i64) -> Option<i64> {
    ((1..=12).contains(&m) && d >= 1 && d <= long(y, m)).then(|| number(y, m, d))
}

/// Monday is 0.
pub fn weekday(n: i64) -> i64 {
    (n + 3).rem_euclid(7)
}

/// The same day in another month, or that month's last day if it is shorter.
pub fn months(n: i64, by: i64) -> i64 {
    let (y, m, d) = date(n);
    let k = y * 12 + m - 1 + by;
    let (y, m) = (k.div_euclid(12), k.rem_euclid(12) + 1);
    number(y, m, d.min(long(y, m)))
}

/// Counts Monday to Friday. Holidays differ from place to place and are not known here.
pub fn working(n: i64, by: i64) -> i64 {
    if by == 0 {
        return n;
    }
    let step = by.signum();
    let mut at = n;
    // From a weekend, counting forward starts at the Friday before, and counting back at the Monday
    // after.
    while weekday(at) > 4 {
        at -= step;
    }
    at += by / 5 * 7;
    for _ in 0..by.abs() % 5 {
        at += step;
        while weekday(at) > 4 {
            at += step;
        }
    }
    at
}
/// How many working days there are after `a`, up to and including `b`.
pub fn working_between(a: i64, b: i64) -> i64 {
    if b < a {
        return -working_between(b, a);
    }
    let upto = |n: i64| {
        let w = n + 3;
        w.div_euclid(7) * 5 + (w.rem_euclid(7) + 1).min(5)
    };
    upto(b) - upto(a)
}

pub fn month_name(m: i64) -> &'static str {
    MONTHS[(m - 1).rem_euclid(12) as usize]
}
pub fn day_name(n: i64) -> &'static str {
    DAYS[weekday(n) as usize]
}
/// "Friday 8 January", with the year if it is not this one.
pub fn say(n: i64, today: i64, w: &Ways) -> String {
    let (y, m, d) = date(n);
    let same = y == date(today).0;
    let year = |before: &str| if same { String::new() } else { format!("{before}{y}") };
    match w.first {
        First::Day => format!("{} {d} {}{}", day_name(n), month_name(m), year(" ")),
        First::Month => format!("{}, {} {d}{}", day_name(n), month_name(m), year(", ")),
        First::Year => format!("{} {}", day_name(n), iso(n)),
    }
}
pub fn iso(n: i64) -> String {
    let (y, m, d) = date(n);
    format!("{y:04}-{m:02}-{d:02}")
}
pub fn clock(second: i64, half: bool) -> String {
    let s = second.rem_euclid(86400);
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if half {
        let (h, half) = (if h % 12 == 0 { 12 } else { h % 12 }, if h < 12 { "am" } else { "pm" });
        return if s == 0 { format!("{h}:{m:02} {half}") } else { format!("{h}:{m:02}:{s:02} {half}") };
    }
    if s == 0 { format!("{h:02}:{m:02}") } else { format!("{h:02}:{m:02}:{s:02}") }
}

/// Without a year: the next time this date comes, today included.
fn coming(m: i64, d: i64, today: i64) -> Option<i64> {
    let y = date(today).0;
    (y..y + 9).filter_map(|y| real(y, m, d)).find(|n| *n >= today)
}
/// The same day and month in another year: the last one before `than`, or the first one after it.
pub fn nearest(n: i64, than: i64, before: bool) -> i64 {
    let ((_, m, d), y) = (date(n), date(than).0);
    let years: Vec<i64> = if before { (y - 8..=y).rev().collect() } else { (y..=y + 8).collect() };
    years.into_iter().filter_map(|y| real(y, m, d)).find(|k| if before { *k <= than } else { *k >= than }).unwrap_or(n)
}

fn digits(b: &[u8]) -> usize {
    b.iter().take_while(|c| c.is_ascii_digit()).count()
}
fn value(b: &[u8]) -> i64 {
    b.iter().fold(0, |n, c| n * 10 + i64::from(c - b'0'))
}
/// The day or month this text begins with: whole, or its first three letters (four for some).
fn named(text: &str, names: &[&str]) -> Option<(usize, usize)> {
    let n = text.bytes().take_while(u8::is_ascii_alphabetic).count();
    if n < 3 || text[n..].chars().next().is_some_and(letter) {
        return None;
    }
    let i = names.iter().position(|m| {
        text[..n].eq_ignore_ascii_case(m)
            || (n == 3 || n == 4 && m.len() > 5) && m.as_bytes()[..n].eq_ignore_ascii_case(&text.as_bytes()[..n])
    })?;
    Some((n, i))
}
/// Friday, Fri: 4. A short one only with a capital letter, since "sun" and "sat" are words.
pub fn weekday_named(text: &str) -> Option<(usize, i64)> {
    let (n, i) = named(text, &DAYS)?;
    (n > 4 || text.starts_with(|c: char| c.is_ascii_uppercase())).then_some((n, i as i64))
}
pub fn month_named(text: &str) -> Option<(usize, i64)> {
    named(text, &MONTHS).map(|(n, i)| (n, i as i64 + 1))
}

/// " 2026" or ", 2026" after a month.
fn year(b: &[u8]) -> Option<(usize, i64)> {
    let gap = b.iter().take_while(|c| matches!(c, b' ' | b',')).count();
    let n = digits(&b[gap..]);
    (gap > 0 && gap < 3 && n == 4)
        .then(|| value(&b[gap..gap + 4]))
        .filter(|y| (1900..=2100).contains(y))
        .map(|y| (gap + 4, y))
}
fn ordinal(b: &[u8]) -> usize {
    if b.len() >= 2 && [b"st", b"nd", b"rd", b"th"].iter().any(|o| b[..2].eq_ignore_ascii_case(*o)) { 2 } else { 0 }
}
fn full(y: i64, digits: usize) -> i64 {
    if digits == 2 { 2000 + y } else { y }
}

/// "end of January 2027", "end of the month", "last Friday of January", "week 12 of 2027".
fn phrase(text: &str, today: i64) -> Option<(usize, Day)> {
    // Most words end here.
    if !matches!(text.as_bytes().first()? | 32, b'b' | b'e' | b's' | b'f' | b't' | b'l' | b'w') {
        return None;
    }
    let mut at = 0;
    let next = |at: &mut usize| -> Option<String> {
        let from = *at + text[*at..].len() - text[*at..].trim_start_matches(' ').len();
        let to = text[from..].find(|c: char| !c.is_ascii_alphanumeric()).map_or(text.len(), |n| from + n);
        *at = to;
        (to > from).then(|| text[from..to].to_ascii_lowercase())
    };
    let first = next(&mut at)?;
    if first == "week" {
        let n: i64 = next(&mut at)?.parse().ok()?;
        let mut y = next(&mut at)?;
        if y == "of" {
            y = next(&mut at)?;
        }
        let y: i64 = y.parse().ok().filter(|y| (1900..=2100).contains(y))?;
        // The first week is the one with 4 January in it.
        let start = |y: i64| {
            let n = number(y, 1, 4);
            n - weekday(n)
        };
        let day = start(y) + 7 * (n - 1);
        return (n >= 1 && day < start(y + 1)).then(|| (at, Day::on(day)));
    }
    let edge = match &first[..] {
        "end" => Some(true),
        "start" | "beginning" => Some(false),
        _ => None,
    };
    let nth = match &first[..] {
        "first" => 0,
        "second" => 1,
        "third" => 2,
        "fourth" => 3,
        "last" => -1,
        _ if edge.is_some() => 0,
        _ => return None,
    };
    let day = if edge.is_none() {
        at += text[at..].len() - text[at..].trim_start_matches(' ').len();
        let (n, d) = named(&text[at..], &DAYS)?;
        at += n;
        d as i64
    } else {
        0
    };
    if next(&mut at)? != "of" {
        return None;
    }
    let mut word = next(&mut at)?;
    if word == "the" {
        word = next(&mut at)?;
    }
    let by = match &word[..] {
        "next" => 1,
        "last" => -1,
        _ => 0,
    };
    if by != 0 || word == "this" {
        word = next(&mut at)?;
    } else if let Some((_, m)) = month_named(&word) {
        let (y, tm, _) = date(today);
        // Without a year it is the next one that has not passed.
        let (n, y) = year(&text.as_bytes()[at..]).unwrap_or((0, y + i64::from(m < tm)));
        return Some((at + n, Day::on(within(y, m, 1, edge, nth, day)?)));
    }
    let (y, m, _) = date(today);
    let k = y * 12 + m - 1 + by;
    let n = match &word[..] {
        "month" => within(k.div_euclid(12), k.rem_euclid(12) + 1, 1, edge, nth, day)?,
        "year" => within(y + by, 1, 12, edge, nth, day)?,
        _ => return None,
    };
    Some((at, Day::on(n)))
}
/// The edge of so many months, or their n-th such weekday (-1 is the last).
fn within(y: i64, m: i64, many: i64, end: Option<bool>, nth: i64, day: i64) -> Option<i64> {
    let from = number(y, m, 1);
    let to = months(from, many) - 1;
    match end {
        Some(true) => return Some(to),
        Some(false) => return Some(from),
        None => {}
    }
    if nth < 0 {
        return Some(to - (weekday(to) - day).rem_euclid(7));
    }
    Some(from + (day - weekday(from)).rem_euclid(7) + 7 * nth).filter(|n| *n <= to)
}

/// The date this text begins with, and its length.
pub fn read(text: &str, today: i64, order: First) -> Option<(usize, Day)> {
    let b = text.as_bytes();
    let ends = |at: usize| !b.get(at).is_some_and(u8::is_ascii_alphanumeric);
    let sure = |at: usize, n: i64| Some((at, Day::on(n)));
    let n = digits(b);
    if n == 4 && b.get(4) == Some(&b'-') {
        if b.len() >= 10 && digits(&b[5..]) == 2 && b[7] == b'-' && digits(&b[8..]) == 2 && ends(10) {
            return sure(10, real(value(&b[..4]), value(&b[5..7]), value(&b[8..10]))?);
        }
        return None;
    }
    if n == 1 || n == 2 {
        let first = value(&b[..n]);
        if let Some(sep @ (b'.' | b'/')) = b.get(n) {
            let k = digits(&b[n + 1..]);
            let at = n + 1 + k;
            if !(1..=2).contains(&k) || b.get(at) != Some(sep) {
                return None;
            }
            let second = value(&b[n + 1..at]);
            let l = digits(&b[at + 1..]);
            if l == 2 || l == 4 {
                if !ends(at + 1 + l) || b.get(at + 1 + l) == Some(sep) {
                    return None;
                }
                let y = full(value(&b[at + 1..at + 1 + l]), l);
                if *sep == b'/' && first <= 12 {
                    if second > 12 {
                        return sure(at + 1 + l, real(y, first, second)?);
                    }
                    return Some((
                        at + 1 + l,
                        Day {
                            unsure: first != second,
                            ..Day::on(if order == First::Day {
                                real(y, second, first)
                            } else {
                                real(y, first, second)
                            }?)
                        },
                    ));
                }
                return sure(at + 1 + l, real(y, second, first)?);
            }
            if *sep == b'.' && l == 0 && k == 2 && ends(at + 1) {
                return Some((at + 1, Day { free: true, ..Day::on(coming(second, first, today)?) }));
            }
            return None;
        }
        let mut at = n + ordinal(&b[n..]);
        at += b[at..].iter().take_while(|c| **c == b' ').count();
        if b[at..].len() > 3 && b[at..at + 3].eq_ignore_ascii_case(b"of ") {
            at += 3;
        }
        let (k, m) = month_named(text.get(at..)?)?;
        at += k;
        if b.get(at) == Some(&b'.') && k < 5 {
            at += 1;
        }
        if let Some((k, y)) = year(&b[at..]) {
            return sure(at + k, real(y, m, first)?);
        }
        return Some((at, Day { free: true, ..Day::on(coming(m, first, today)?) }));
    }
    if let Some(found) = phrase(text, today) {
        return Some(found);
    }
    let (mut at, m) = month_named(text)?;
    let gap = b[at..].iter().take_while(|c| **c == b' ').count();
    let k = digits(&b[at + gap..]);
    if gap == 0 || !(1..=2).contains(&k) {
        return None;
    }
    let d = value(&b[at + gap..at + gap + k]);
    at += gap + k;
    at += ordinal(&b[at..]);
    if !ends(at) || matches!(b.get(at), Some(b':' | b'.')) && b.get(at + 1).is_some_and(u8::is_ascii_digit) {
        return None;
    }
    if let Some((k, y)) = year(&b[at..]) {
        return sure(at + k, real(y, m, d)?);
    }
    Some((at, Day { free: true, ..Day::on(coming(m, d, today)?) }))
}

/// "17:30", "5:30 pm", "5pm", "9:15:20": in seconds since midnight. "24:00" is the end of the day.
pub fn time(text: &str) -> Option<(usize, i64)> {
    let b = text.as_bytes();
    let n = digits(b);
    if !(1..=2).contains(&n) {
        return None;
    }
    let (mut h, mut m, mut s, mut at) = (value(&b[..n]), 0, 0, n);
    let part = |at: usize| {
        (b.get(at) == Some(&b':') && digits(&b[at + 1..]) == 2).then(|| value(&b[at + 1..at + 3])).filter(|v| *v < 60)
    };
    let mut said = false;
    if let Some(v) = part(at) {
        m = v;
        at += 3;
        said = true;
        if let Some(v) = part(at) {
            s = v;
            at += 3;
        }
    }
    if b.get(at) == Some(&b':') {
        return None;
    }
    let gap = b[at..].iter().take_while(|c| **c == b' ').count();
    let word: String = text[at + gap..].chars().take(3).map(small).collect();
    if (word.starts_with("am") || word.starts_with("pm")) && !word.chars().nth(2).is_some_and(|c| c.is_alphanumeric()) {
        if !(1..=12).contains(&h) {
            return None;
        }
        h = h % 12 + if word.starts_with('p') { 12 } else { 0 };
        at += gap + 2;
        said = true;
    }
    (said && (h < 24 || (h, m, s) == (24, 0, 0))).then_some((at, h * 3600 + m * 60 + s))
}

#[cfg(test)]
mod tests {
    use super::*;
    const TODAY: i64 = 20809; // Tuesday 22 December 2026
    fn d(s: &str) -> String {
        read(s, TODAY, First::Day)
            .map_or("none".into(), |(n, d)| format!("{} {}{}", iso(d.n), &s[n..], if d.unsure { "?" } else { "" }))
    }
    #[test]
    fn there_and_back() {
        for n in (-FAR..FAR).step_by(37) {
            let (y, m, d) = date(n);
            assert_eq!(number(y, m, d), n);
        }
        let of = |first, half_day| Ways { first, half_day, ..Ways::default() };
        assert_eq!(say(TODAY, TODAY, &of(First::Day, false)), "Tuesday 22 December");
        assert_eq!(say(TODAY, TODAY, &of(First::Month, false)), "Tuesday, December 22");
        assert_eq!(say(TODAY + 30, TODAY, &of(First::Month, false)), "Thursday, January 21, 2027");
        assert_eq!(say(TODAY, TODAY, &of(First::Year, false)), "Tuesday 2026-12-22");
        // What is written is read again as the same day.
        for first in [First::Day, First::Month, First::Year] {
            for n in TODAY..TODAY + 400 {
                let s = say(n, TODAY, &of(first, false));
                let s = &s[s.find(' ').unwrap() + 1..];
                assert_eq!(read(s, TODAY, first).map(|r| r.1.n), Some(n), "{s}");
            }
        }
        assert_eq!([0, 43200, 63000, 3661].map(|s| clock(s, true)), ["12:00 am", "12:00 pm", "5:30 pm", "1:01:01 am"]);
    }
    #[test]
    fn as_people_write_them() {
        for (s, is) in [
            ("24 Dec", "2026-12-24 "),
            ("24th of December 2027 x", "2027-12-24  x"),
            ("Dec 24, 2025", "2025-12-24 "),
            ("1 Mar + 2", "2027-03-01  + 2"),
            ("24.12.2026", "2026-12-24 "),
            ("24.12. x", "2026-12-24  x"),
            ("03/04/2026", "2026-04-03 ?"),
            ("12/24/2026", "2026-12-24 "),
            ("24/12/26", "2026-12-24 "),
            ("2026-02-30", "none"),
            ("31 Feb", "none"),
            ("1.200.000", "none"),
            ("3 maybe", "none"),
            ("29 Feb", "2028-02-29 "),
            ("May 5", "2027-05-05 "),
            ("5/5/2026", "2026-05-05 "),
        ] {
            assert_eq!(d(s), is, "{s}");
        }
    }
    #[test]
    fn working_days() {
        assert_eq!(working(TODAY, 3), TODAY + 3);
        assert_eq!(working(TODAY, 4), TODAY + 6);
        assert_eq!(working(TODAY, -2), TODAY - 4);
        for a in TODAY..TODAY + 9 {
            for k in 0..30 {
                let b = a + k;
                assert_eq!(working_between(a, b), (a + 1..=b).filter(|n| weekday(*n) < 5).count() as i64, "{a} {b}");
            }
        }
        for k in 1..30 {
            assert_eq!(working_between(TODAY, working(TODAY, k)), k);
            assert_eq!(working_between(TODAY + 4, working(TODAY + 4, k)), k);
            assert!(weekday(working(TODAY + 5, -k)) < 5);
        }
    }
    #[test]
    fn times() {
        assert_eq!(time("17:30 x"), Some((5, 63000)));
        assert_eq!(time("5:30 pm"), Some((7, 63000)));
        assert_eq!(time("12am"), Some((4, 0)));
        for s in ["25:00", "13pm", "9:5", "12", "5 pma", "10:75"] {
            assert_eq!(time(s), None, "{s}");
        }
    }
}
