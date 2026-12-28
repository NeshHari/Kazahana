//! What somebody means who looks for a note: "milk last week", "lists", "photos since March". A word
//! for a day or for a kind of note finds the notes of that day or kind, and still those in which it
//! is written. The window and `utakata search` both ask here.
use std::{collections::HashMap, ops::Range};
use utakata_keep::{Hit, Keep, Note, Part};
use utakata_think::{First, Kind, Reader, Ways, World};

/// What it has to know besides the notes.
pub struct Now<'a> {
    pub now: u64,
    pub offset: i32,
    pub ahead: Option<fn(i64) -> i32>,
    pub words: &'a [(String, Kind)],
    pub ways: Ways,
}

#[derive(Default)]
pub struct Found {
    pub hits: Vec<Hit>,
    /// The days that were understood, in words.
    pub said: String,
    /// Words that had to be left out to find anything.
    pub without: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Sort {
    Any,
    List,
    Open,
    Sums,
    Code,
    Timer,
    Picture,
    Link,
    Table,
    Locked,
}
#[derive(Clone, Debug, PartialEq)]
enum Means {
    Days(Range<i64>),
    Sort(Sort),
    /** These words, one after the other. */
    Exact,
}
/// Some of the words typed, and what they mean if they mean something.
#[derive(Clone, Debug, PartialEq)]
struct Piece {
    words: String,
    means: Option<Means>,
}

const DAYS: [&str; 7] = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];
const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

/// Days since 1970 of a date, and back.
fn number(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let (era, m) = (y.div_euclid(400), (m + 9) % 12);
    let of = y - era * 400;
    era * 146_097 + of * 365 + of / 4 - of / 100 + (153 * m + 2) / 5 + d - 1 - 719_468
}
fn date(n: i64) -> (i64, i64, i64) {
    let n = n + 719_468;
    let era = n.div_euclid(146_097);
    let of = n - era * 146_097;
    let y = (of - of / 1460 + of / 36_524 - of / 146_096) / 365;
    let d = of - (365 * y + y / 4 - y / 100);
    let m = (5 * d + 2) / 153;
    let month = (m + 2) % 12 + 1;
    (y + era * 400 + i64::from(month <= 2), month, d - (153 * m + 2) / 5 + 1)
}
fn month(y: i64, m: i64) -> Range<i64> {
    let (y, m) = (y + (m - 1).div_euclid(12), (m - 1).rem_euclid(12) + 1);
    number(y, m, 1)..if m == 12 { number(y + 1, 1, 1) } else { number(y, m + 1, 1) }
}

fn small(w: &str) -> String {
    w.trim_matches(|c: char| ",.;?!".contains(c)).to_lowercase()
}
fn year(w: &str) -> Option<i64> {
    (w.len() == 4).then(|| w.parse().ok()).flatten().filter(|y| (1990..=2100).contains(y))
}
fn dayed(w: &str) -> Option<i64> {
    let n = w.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    (n.len() == w.len() || ["st", "nd", "rd", "th"].contains(&&w[n.len()..]))
        .then(|| n.parse().ok())
        .flatten()
        .filter(|d| (1..=31).contains(d))
}
/// A short name counts only beside a number: "mar" and "dec" alone are pieces of words.
fn monthed(w: &str, short: bool) -> Option<i64> {
    MONTHS
        .iter()
        .position(|m| *m == w || short && (w.len() == 3 && m.starts_with(w) || w == "sept" && *m == "september"))
        .map(|i| i as i64 + 1)
}

/// The days the words from here on mean, and how many words that takes. Days are past ones: "march"
/// is the last March there was.
fn days(w: &[String], today: i64) -> Option<(usize, Range<i64>)> {
    let at = |i: usize| w.get(i).map_or("", String::as_str);
    let ((y, m, _), week) = (date(today), today - (today + 3).rem_euclid(7));
    let one = |n: i64| n..n + 1;
    match at(0) {
        "today" => return Some((1, one(today))),
        "yesterday" => return Some((1, one(today - 1))),
        // From then until now, or until then.
        "since" | "after" => {
            let (n, r) = days(w.get(1..)?, today)?;
            return Some((n + 1, if at(0) == "since" { r.start } else { r.end }..i64::MAX));
        }
        "before" | "until" => {
            let (n, r) = days(w.get(1..)?, today)?;
            return Some((n + 1, i64::MIN..if at(0) == "before" { r.start } else { r.end }));
        }
        "in" | "on" | "from" | "during" | "of" => return days(w.get(1..)?, today).map(|(n, r)| (n + 1, r)),
        "this" => {
            return Some((
                2,
                match at(1) {
                    "week" => week..week + 7,
                    "month" => month(y, m),
                    "year" => number(y, 1, 1)..number(y + 1, 1, 1),
                    _ => return None,
                },
            ));
        }
        "last" | "past" => {
            if let Some(d) = DAYS.iter().position(|d| *d == at(1)) {
                return Some((2, one(today - 1 - (today - 1 - d as i64 + 3).rem_euclid(7))));
            }
            if let Some(n) = at(1).parse::<i64>().ok().filter(|n| (1..1000).contains(n)) {
                return Some((
                    3,
                    match at(2) {
                        "day" | "days" => today - n + 1..today + 1,
                        "week" | "weeks" => today - 7 * n + 1..today + 1,
                        "month" | "months" => {
                            let (_, _, d) = date(today);
                            (month(y, m - n).start + d - 1).min(month(y, m - n).end - 1)..today + 1
                        }
                        _ => return None,
                    },
                ));
            }
            return Some((
                2,
                match at(1) {
                    "week" => week - 7..week,
                    "month" => month(y, m - 1),
                    "year" => number(y - 1, 1, 1)..number(y, 1, 1),
                    _ => return None,
                },
            ));
        }
        _ => {}
    }
    if let Some(d) = DAYS.iter().position(|d| *d == at(0)) {
        return Some((1, one(today - (today - d as i64 + 3).rem_euclid(7))));
    }
    if let Some(n) = at(0).parse::<i64>().ok().filter(|n| (1..1000).contains(n))
        && at(2) == "ago"
    {
        return Some((
            3,
            match at(1) {
                "day" | "days" => one(today - n),
                "week" | "weeks" => week - 7 * n..week - 7 * n + 7,
                "month" | "months" => month(y, m - n),
                "year" | "years" => number(y - n, 1, 1)..number(y - n + 1, 1, 1),
                _ => return None,
            },
        ));
    }
    if let [y, m, d] = at(0).split('-').collect::<Vec<_>>()[..]
        && let (Some(y), Some(m), Some(d)) = (year(y), dayed(m).filter(|m| *m < 13), dayed(d))
    {
        return real(y, m, d).map(|n| (1, one(n)));
    }
    // "12 March", "March 12", "March 2025", "March".
    let named = match (dayed(at(0)), monthed(at(1), true)) {
        (Some(d), Some(n)) => Some((2, n, Some(d))),
        _ => match (monthed(at(0), true), dayed(at(1))) {
            (Some(n), Some(d)) => Some((2, n, Some(d))),
            _ => monthed(at(0), year(at(1)).is_some()).map(|n| (1, n, None)),
        },
    };
    if let Some((k, n, d)) = named {
        let of = |y: i64| match d {
            Some(d) => real(y, n, d).map(one),
            None => Some(month(y, n)),
        };
        if let Some(y) = year(at(k)) {
            return of(y).map(|r| (k + 1, r));
        }
        return (y - 8..=y).rev().filter_map(of).find(|r| r.start <= today).map(|r| (k, r));
    }
    year(at(0)).map(|y| (1, number(y, 1, 1)..number(y + 1, 1, 1)))
}
fn real(y: i64, m: i64, d: i64) -> Option<i64> {
    let n = number(y, m, d);
    (date(n) == (y, m, d)).then_some(n)
}

fn sort(w: &str) -> Option<Sort> {
    Some(match w {
        "list" | "lists" | "checklist" | "checklists" => Sort::List,
        "todo" | "todos" | "to-do" | "to-dos" | "undone" | "unfinished" | "unticked" => Sort::Open,
        "hamon" | "math" | "maths" | "sum" | "sums" => Sort::Sums,
        "code" => Sort::Code,
        "timer" | "timers" => Sort::Timer,
        "picture" | "pictures" | "photo" | "photos" | "image" | "images" => Sort::Picture,
        "link" | "links" => Sort::Link,
        "table" | "tables" => Sort::Table,
        "locked" => Sort::Locked,
        "note" | "notes" => Sort::Any,
        _ => return None,
    })
}

fn pieces(typed: &str, today: i64) -> Vec<Piece> {
    let all: Vec<&str> = typed.split_whitespace().collect();
    let low: Vec<String> = all.iter().map(|w| small(w)).collect();
    let (mut out, mut i): (Vec<Piece>, usize) = (vec![], 0);
    while i < all.len() {
        // In quotes the words are only these words, next to each other.
        if let Some(rest) = all[i].strip_prefix('"') {
            let end = if rest.ends_with('"') {
                i
            } else {
                (i + 1..all.len()).find(|j| all[*j].ends_with('"')).unwrap_or(all.len() - 1)
            };
            out.push(Piece { words: all[i..=end].join(" ").trim_matches('"').into(), means: Some(Means::Exact) });
            if out.last().is_some_and(|p| p.words.trim().is_empty()) {
                out.pop();
            }
            i = end + 1;
            continue;
        }
        let (n, means) = match days(&low[i..], today) {
            Some((n, r)) => (n, Some(Means::Days(r))),
            None => (1, sort(&low[i]).map(Means::Sort)),
        };
        // "notes" alone looks for the word. Beside something else it is only how people speak.
        let means = means.filter(|m| *m != Means::Sort(Sort::Any) || all.len() > 1);
        out.push(Piece { words: all[i..i + n].join(" "), means });
        i += n;
    }
    out
}

/// The kind of a note, by its first line. Most lines cannot begin one, which is seen quickly.
fn kind(text: &str, w: &World) -> Kind {
    let line = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim();
    let first = line.split(|c: char| c.is_whitespace() || c == ':').next().unwrap_or("");
    const KNOWN: [&str; 14] = [
        "list",
        "todo",
        "checklist",
        "hamon",
        "math",
        "maths",
        "sum",
        "avg",
        "average",
        "count",
        "code",
        "paste",
        "timer",
        "timers",
    ];
    let may = KNOWN.iter().any(|k| k.eq_ignore_ascii_case(first))
        || w.words.iter().any(|(n, _)| line.get(..n.len()).is_some_and(|l| l.eq_ignore_ascii_case(n)));
    if !may || line.len() > 200 {
        return Kind::Plain;
    }
    Reader::default().read(line, 0..line.len(), w).kind.clone()
}
fn is(n: &Note, s: Sort, w: &World) -> bool {
    let line = |begins: &[&str]| {
        n.text.lines().any(|l| {
            let l = l.trim_start();
            begins.iter().any(|b| l.starts_with(b))
        })
    };
    match s {
        Sort::Any => true,
        Sort::Locked => n.locked,
        Sort::List => n.text.contains("[ ]") || n.text.contains("[x]") || kind(&n.text, w) == Kind::List,
        // In a list a line needs no box to be one.
        Sort::Open => {
            line(&["- [ ]", "* [ ]", "+ [ ]", "[ ]"])
                || kind(&n.text, w) == Kind::List
                    && n.text.trim().lines().skip(1).any(|l| {
                        let l = l.trim();
                        !l.is_empty()
                            && !l.starts_with('#')
                            && !l.trim_start_matches(['-', '*', '+', ' ']).starts_with(['[', '✓'])
                    })
        }
        Sort::Sums => matches!(kind(&n.text, w), Kind::Math | Kind::Sum | Kind::Average),
        Sort::Code => n.text.contains("```") || matches!(kind(&n.text, w), Kind::Code(_)),
        Sort::Timer => kind(&n.text, w) == Kind::Timer || line(&["timer "]),
        Sort::Picture => n.text.contains("!["),
        Sort::Link => n.text.contains("://") || n.text.contains("[["),
        Sort::Table => line(&["|"]),
    }
}

type Is<'a> = Box<dyn Fn(&Note) -> bool + 'a>;
/// The notes that are meant, the best first. Nothing typed finds nothing.
pub fn seek(keep: &Keep, typed: &str, now: &Now) -> Found {
    meant(typed, now, &|parts| keep.search_by(parts))
}
/// How many notes that finds.
pub(crate) fn count(keep: &Keep, typed: &str, now: &Now) -> usize {
    meant(typed, now, &|parts| keep.found_by(parts)).hits.len()
}
fn meant(typed: &str, now: &Now, search: &dyn Fn(&[Part]) -> Vec<Hit>) -> Found {
    let day = |ms: u64| {
        let s = ms as i64 / 1000;
        (s + now.ahead.map_or(now.offset, |a| a(s)) as i64).div_euclid(86_400)
    };
    let today = day(now.now);
    let (rates, other) = (HashMap::new(), |_: &str| None);
    let world = World {
        now: now.now,
        offset: now.offset,
        ahead: now.ahead,
        rates: &rates,
        other: &other,
        words: now.words,
        ways: now.ways,
    };
    let all = pieces(typed, today);
    let found = |all: &[&Piece]| {
        let is: Vec<Option<Is>> = all
            .iter()
            .map(|p| {
                p.means.clone().map(|m| -> Is {
                    let (day, world) = (&day, &world);
                    match m {
                        Means::Days(r) => {
                            Box::new(move |n: &Note| r.contains(&day(n.changed)) || r.contains(&day(n.made)))
                        }
                        Means::Exact => Box::new(|_: &Note| false),
                        Means::Sort(s) => Box::new(move |n: &Note| is(n, s, world)),
                    }
                })
            })
            .collect();
        search(&all.iter().zip(&is).map(|(p, is)| Part { words: &p.words, is: is.as_deref() }).collect::<Vec<_>>())
    };
    let mut out = Found { hits: found(&all.iter().collect::<Vec<_>>()), ..Found::default() };
    if out.hits.is_empty() && all.len() > 1 {
        // Not all of it is in one note: what is in none goes first, then a day or a kind, which is
        // remembered worse than a word, then whatever stands in the way most.
        let mut left: Vec<&Piece> = all
            .iter()
            .filter(|p| {
                let there = !found(&[p]).is_empty();
                if !there {
                    out.without.push(p.words.clone());
                }
                there
            })
            .collect();
        while !left.is_empty() {
            out.hits = found(&left);
            if !out.hits.is_empty() {
                break;
            }
            let most = (0..left.len())
                .max_by_key(|i| {
                    let mut some = left.clone();
                    some.remove(*i);
                    (!matches!(left[*i].means, None | Some(Means::Exact)), found(&some).len(), *i)
                })
                .unwrap_or(0);
            out.without.push(left.remove(most).words.clone());
        }
    }
    let said: Vec<String> = all
        .iter()
        .filter(|p| !out.without.contains(&p.words))
        .filter_map(|p| if let Some(Means::Days(r)) = &p.means { Some(span(r, today, &now.ways)) } else { None })
        .collect();
    out.said = said.join(", ");
    out
}

/// "24 December", "14 to 20 December", "since 1 March".
fn span(r: &Range<i64>, today: i64, ways: &Ways) -> String {
    let this = date(today).0;
    let say = |n: i64, whole: bool| {
        let (y, m, d) = date(n);
        let name = {
            let m = MONTHS[m as usize - 1];
            m[..1].to_uppercase() + &m[1..]
        };
        let year = if y == this || !whole { String::new() } else { format!(" {y}") };
        match ways.first {
            First::Month => format!("{name} {d}{}", if year.is_empty() { year } else { format!(",{year}") }),
            First::Year => format!("{y:04}-{m:02}-{d:02}"),
            First::Day => format!("{d} {name}{year}"),
        }
    };
    if r.start == i64::MIN {
        return format!("before {}", say(r.end, true));
    }
    if r.end == i64::MAX {
        return format!("since {}", say(r.start, true));
    }
    let (a, b) = (r.start, r.end - 1);
    if a == b {
        return say(a, true);
    }
    let ((ya, ma, da), (yb, mb, _)) = (date(a), date(b));
    if (ya, ma) == (yb, mb) && ways.first == First::Day {
        return format!("{da} to {}", say(b, true));
    }
    format!("{} to {}", say(a, ya != yb), say(b, true))
}

#[cfg(test)]
mod tests {
    use super::*;
    const DAY: u64 = 86_400_000;
    /// Wednesday 23 December 2026, 04:26.
    const NOW: u64 = 1_798_000_000_000;
    fn when(typed: &str) -> String {
        let today = (NOW / DAY) as i64;
        pieces(typed, today)
            .iter()
            .map(|p| match &p.means {
                Some(Means::Days(r)) => format!("<{}>", span(r, today, &Ways::default())),
                Some(Means::Sort(s)) => format!("<{s:?}>"),
                Some(Means::Exact) => format!("\"{}\"", p.words),
                None => p.words.clone(),
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
    #[test]
    fn dates_go_there_and_back() {
        for n in [-800_000, -1, 0, 59, 60, 11_016, 20_810, 47_540] {
            let (y, m, d) = date(n);
            assert_eq!(number(y, m, d), n);
        }
        assert_eq!(date(20_810), (2026, 12, 23));
    }
    #[test]
    fn days_are_understood() {
        for (typed, means) in [
            ("milk today", "milk <23 December>"),
            ("yesterday", "<22 December>"),
            ("last week", "<14 to 20 December>"),
            ("this week", "<21 to 27 December>"),
            ("notes from last week", "<Any> <14 to 20 December>"),
            ("last month", "<1 to 30 November>"),
            ("Friday", "<18 December>"),
            ("wednesday", "<23 December>"),
            ("last wednesday", "<16 December>"),
            ("march", "<1 to 31 March>"),
            ("rent in March 2025", "rent <1 to 31 March 2025>"),
            ("2025", "<1 January to 31 December 2025>"),
            ("12 march", "<12 March>"),
            ("mar 12", "<12 March>"),
            ("24 december", "<24 December 2025>"),
            ("3 days ago", "<20 December>"),
            ("last 3 days", "<21 to 23 December>"),
            ("since monday", "<since 21 December>"),
            ("before march", "<before 1 March>"),
            ("photos since 1 March", "<Picture> <since 1 March>"),
            ("2026-12-20", "<20 December>"),
            ("last 2 months", "<23 October to 23 December>"),
            // Only words.
            ("mar", "mar"),
            ("the last one", "the last one"),
            ("\"last week\" milk", "\"last week\" milk"),
            ("notes", "notes"),
            ("since when", "since when"),
            ("31 february", "31 <1 to 28 February>"),
            ("this", "this"),
            ("last 5 eggs", "last 5 eggs"),
        ] {
            assert_eq!(when(typed), means, "{typed}");
        }
    }
    #[test]
    fn found_by_day_and_kind() {
        let folder = std::env::temp_dir().join(format!("utakata-seek-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let mut k = Keep::open_as(&folder, "a").unwrap();
        let all = [
            ("Milk run\nas we did last week", 0),
            ("list: Market\nmilk\nbread", 5),
            ("Trip\n- [x] tickets\n![](files/a.png)", 6),
            ("code rust\nfn main() {}", 40),
            ("math\n3 * 4", 400),
            ("Done\n- [x] all", 401),
        ];
        for (t, ago) in all.iter().rev() {
            k.make(t, NOW - ago * DAY).unwrap();
        }
        let ask = |q: &str| {
            let f = seek(&k, q, &Now { now: NOW, offset: 0, ahead: None, words: &[], ways: Ways::default() });
            (
                f.hits
                    .iter()
                    .map(|h| all.iter().position(|a| a.0 == k.note(&h.id).unwrap().text).unwrap())
                    .collect::<Vec<_>>(),
                f.without,
            )
        };
        for (q, want) in [
            ("last week", vec![0, 1, 2]),
            ("milk last week", vec![0, 1]),
            ("last week milk", vec![0, 1]),
            ("list", vec![1, 2, 5]),
            ("todo", vec![1]),
            ("photos", vec![2]),
            ("code", vec![3]),
            ("sums", vec![4]),
            ("lists last week", vec![1, 2]),
            ("2025", vec![4, 5]),
            ("market", vec![1]),
            ("\"last week\"", vec![0]),
            ("\"week last\"", vec![]),
            ("\"", vec![]),
            ("", vec![]),
        ] {
            let mut got = ask(q);
            if q != "milk last week" && q != "last week" {
                got.0.sort();
            }
            assert_eq!(got, (want, vec![]), "{q}");
        }
        // Not all of it anywhere: the rest, and what is missing.
        assert_eq!(ask("milk zebra"), (vec![0, 1], vec!["zebra".into()]));
        assert_eq!(ask("tickets rust"), (vec![2], vec!["rust".into()]));
        // The day was remembered wrongly.
        assert_eq!(ask("market yesterday"), (vec![1], vec!["yesterday".into()]));
        assert_eq!(ask("zebra lion"), (vec![], vec!["zebra".into(), "lion".into()]));
        drop(k);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
