//! Splits a line into pieces: numbers, units, names, signs, dates. Strictly, each piece has to mean
//! something. Loosely, words without a meaning are skipped, so that "2 nights at 95 EUR" is a sum.
use crate::{
    Span, Style,
    dates::{self, Day},
    num::{self, Num, int, ratio},
    units::{self, U, letter, small, units},
    ways::Ways,
    zones::{self, Place},
};
use std::{ops::Range, sync::Arc};

#[derive(Clone, Debug, PartialEq)]
pub enum T {
    Num(Num),
    Const(Num),
    /// Everything it may mean: "c" is Celsius or a cup.
    Unit(&'static [U]),
    Fun(&'static str),
    Op(&'static str),
    Name(Arc<str>),
    /// The total, subtotal, average or count of the lines above.
    Lines(&'static str),
    Ans,
    Line(usize),
    Note(Arc<str>, Arc<str>),
    Day(Day),
    Clock(i64),
    Place(Place),
    Word(&'static str),
    Base(&'static str),
    /// A time somebody took, in seconds, as in "5 km in 24:30". `true`: it had only two parts.
    Lap(i64, bool),
    /// Worked out already.
    Done(Box<crate::calc::Val>),
    Unknown,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Tok {
    pub t: T,
    pub at: Range<usize>,
    /// Something without a meaning stood before it, so it does not belong to the piece before.
    pub gap: bool,
}

pub const FUNCTIONS: &[&str] = &[
    "average", "median", "round", "floor", "log10", "sqrt", "cbrt", "root", "fact", "asin", "acos", "atan", "log2",
    "mean", "ceil", "sin", "cos", "tan", "exp", "log", "min", "max", "sum", "avg", "abs", "gcd", "lcm", "ln",
];
const WORDS: &[(&str, &str)] = &[
    ("multiplied by", "*"),
    ("to the power of", "^"),
    ("squared", "²"),
    ("cubed", "³"),
    ("increased by", "+"),
    ("decreased by", "-"),
    ("reduced by", "-"),
    ("divided by", "/"),
    ("per cent", "%"),
    ("percent", "%"),
    ("plus", "+"),
    ("minus", "-"),
    ("times", "*"),
    ("over", "/"),
    ("less", "-"),
    ("sets of", "*"),
    ("into", "to"),
    ("mod", "mod"),
    ("off", "off"),
    ("and", "and"),
    ("per", "/"),
    ("of", "of"),
    ("on", "on"),
    ("in", "in"),
    ("to", "to"),
    ("as", "as"),
    ("at", "at"),
    ("à", "at"),
    ("x", "*"),
];
const CONSTANTS: &[(&str, &str)] = &[
    ("pi", PI),
    ("π", PI),
    ("tau", "6.28318530717958647692528676655900576839433879875021"),
    ("e", "2.71828182845904523536028747135266249775724709369996"),
];
const PI: &str = "3.14159265358979323846264338327950288419716939937510";
const PHRASES: &[(&str, &str)] = &[
    ("until", "until"),
    ("till", "until"),
    ("since", "since"),
    ("between", "between"),
    ("from", "from"),
    ("after", "after"),
    ("before", "before"),
    ("ago", "ago"),
    ("what", "what"),
    ("is", "is"),
    ("time is it", "time"),
    ("time", "time"),
    ("a", "a"),
];
const BASES: &[(&str, &str)] = &[
    ("hexadecimal", "hex"),
    ("hex", "hex"),
    ("binary", "binary"),
    ("bin", "binary"),
    ("octal", "octal"),
    ("oct", "octal"),
    ("fraction", "fraction"),
    ("percentage", "%"),
    ("decimal", "decimal"),
];
const LINES: &[(&str, &str)] = &[
    ("subtotal", "subtotal"),
    ("sub total", "subtotal"),
    ("total", "total"),
    ("sum", "total"),
    ("average", "average"),
    ("avg", "average"),
    ("mean", "average"),
    ("count", "count"),
];
/// "half of 90": the factor for each.
const SHARES: &[(&str, i64, i64)] = &[
    ("half of", 1, 2),
    ("a half of", 1, 2),
    ("a third of", 1, 3),
    ("two thirds of", 2, 3),
    ("a quarter of", 1, 4),
    ("three quarters of", 3, 4),
    ("a tenth of", 1, 10),
    ("twice", 2, 1),
    ("double", 2, 1),
];
const LARGE: &[(&str, i64)] = &[
    ("thousand", 1000),
    ("million", 1_000_000),
    ("mio", 1_000_000),
    ("billion", 1_000_000_000),
    ("bn", 1_000_000_000),
    ("trillion", 1_000_000_000_000),
    ("dozen", 12),
    ("k", 1000),
];
const HALVES: &[(char, i64, i64)] = &[
    ('½', 1, 2),
    ('⅓', 1, 3),
    ('⅔', 2, 3),
    ('¼', 1, 4),
    ('¾', 3, 4),
    ('⅕', 1, 5),
    ('⅖', 2, 5),
    ('⅗', 3, 5),
    ('⅘', 4, 5),
    ('⅙', 1, 6),
    ('⅚', 5, 6),
    ('⅛', 1, 8),
    ('⅜', 3, 8),
    ('⅝', 5, 8),
    ('⅞', 7, 8),
];
const OPENERS: &[&str] = &[
    "what day is ",
    "which day is ",
    "what is ",
    "what's ",
    "whats ",
    "what ",
    "how much is ",
    "how many is ",
    "how much ",
    "how many ",
    "how long is ",
    "how long ",
];

/// Whether `text` begins with this whole word.
pub fn begins(text: &str, word: &str) -> bool {
    text.get(..word.len()).is_some_and(|t| t.eq_ignore_ascii_case(word))
        && !text[word.len()..].starts_with(|c: char| letter(c) || c == '_')
}
fn one_of(text: &str, all: &[(&str, &'static str)]) -> Option<(usize, &'static str)> {
    all.iter().find(|(w, _)| begins(text, w)).map(|(w, m)| (w.len(), *m))
}
fn whole(text: &str) -> usize {
    text.bytes().take_while(u8::is_ascii_digit).count()
}

/// The number this text begins with, and its length. Inside the brackets of a function a comma
/// separates two numbers.
fn number(s: &str, inside: bool, comma: bool) -> Option<(usize, Num)> {
    let b = s.as_bytes();
    if b.len() > 2 && b[0] == b'0' {
        for (c, base) in [(b'x', 16), (b'b', 2), (b'o', 8)] {
            if b[1] | 32 == c {
                let n = s[2..].bytes().take_while(|c| (*c as char).is_digit(base)).count();
                if n > 0 && n <= 256 {
                    return Some((2 + n, Num::from_integer(num_bigint::BigInt::parse_bytes(&b[2..2 + n], base)?)));
                }
            }
        }
    }
    let n = whole(s);
    // 1,200,000.5 and 1.200.000,5 and 1 200 000 and 1'200: always in groups of three digits. Never
    // after a leading zero: 0,125 is an eighth.
    if (1..=3).contains(&n) && b[0] != b'0' {
        for (sep, point) in
            [(",", "."), (".", ","), (" ", "."), ("\u{2009}", "."), ("\u{202f}", "."), ("'", "."), ("’", ".")]
        {
            if inside && sep == "," {
                continue;
            }
            let mut at = n;
            let mut groups = 0;
            while s[at..].starts_with(sep) && whole(&s[at + sep.len()..]) == 3 {
                at += sep.len() + 3;
                groups += 1;
            }
            if groups == 0 {
                continue;
            }
            // After spaces it may be either: "1 234.56" and "1 234,56".
            let point = if point == "." && sep != "," && s[at..].starts_with(',') { "," } else { point };
            let part = if s[at..].starts_with(point) && !(inside && point == ",") { whole(&s[at + 1..]) } else { 0 };
            // "1.200" alone is 1.2; only what follows can make it a thousand. For those who write
            // decimals with a comma it is the other way round.
            if sep == if comma { "," } else { "." } && groups == 1 && part == 0 {
                continue;
            }
            if part == 0
                && s[at..].starts_with(sep)
                && sep != " "
                && s[at + sep.len()..].starts_with(|c: char| c.is_ascii_digit())
            {
                continue;
            }
            let mut said: String = s[..at].replace(sep, "");
            if part > 0 {
                said.push('.');
                said.push_str(&s[at + 1..at + 1 + part]);
                at += 1 + part;
            }
            return Some((at, num::read(&said)?));
        }
    }
    let mut at = n;
    let mut said = s[..n].to_string();
    if b.get(n) == Some(&b'.') && b.get(n + 1) != Some(&b'.') {
        let part = whole(&s[n + 1..]);
        if n + part == 0 {
            return None;
        }
        said = s[..n + 1 + part].trim_end_matches('.').to_string();
        at = n + 1 + part;
    } else if n > 0 && !inside && b.get(n) == Some(&b',') {
        let part = whole(&s[n + 1..]);
        if part > 0 && !(b.get(n + 1 + part) == Some(&b',') && b.get(n + 2 + part).is_some_and(u8::is_ascii_digit)) {
            said = format!("{}.{}", &s[..n], &s[n + 1..n + 1 + part]);
            at = n + 1 + part;
        }
    }
    if at == 0 {
        return None;
    }
    if b.get(at).is_some_and(|c| c | 32 == b'e') {
        let sign = usize::from(matches!(b.get(at + 1), Some(b'+' | b'-')));
        let k = whole(&s[at + 1 + sign..]);
        if k > 0 {
            let end = at + 1 + sign + k;
            let n = num::read(&format!("{said}e{}", s[at + 1..end].trim_start_matches('+')))?;
            return Some((end, n));
        }
    }
    Some((at, num::read(&said)?))
}
fn half(s: &str) -> Option<(usize, Num)> {
    let c = s.chars().next()?;
    HALVES.iter().find(|h| h.0 == c).map(|h| (c.len_utf8(), ratio(h.1, h.2)))
}
/// "1/2" without spaces.
fn fraction(s: &str) -> Option<(usize, Num)> {
    let n = whole(s);
    if !(1..=4).contains(&n) || s.as_bytes().get(n) != Some(&b'/') {
        return None;
    }
    let k = whole(&s[n + 1..]);
    let (a, b): (i64, i64) = (s[..n].parse().ok()?, s.get(n + 1..n + 1 + k)?.parse().ok()?);
    ((1..=4).contains(&k) && b > 0 && !s[n + 1 + k..].starts_with(['/', '.', ','])).then(|| (n + 1 + k, ratio(a, b)))
}

/// "24:30", "3:45:00": how long something took, in seconds, and whether it has two parts only.
fn lap(s: &str) -> Option<(usize, i64, bool)> {
    let n = whole(s);
    let part = |at: usize| {
        s[at..].strip_prefix(':').filter(|r| whole(r) == 2).and_then(|r| r[..2].parse::<i64>().ok()).filter(|v| *v < 60)
    };
    let a: i64 = s.get(..n).filter(|_| (1..=3).contains(&n))?.parse().ok()?;
    let b = part(n)?;
    let (at, v, short) = match part(n + 3) {
        Some(c) => (n + 6, a * 3600 + b * 60 + c, false),
        None => (n + 3, a * 60 + b, true),
    };
    (!s[at..].starts_with(|c: char| c == ':' || c.is_ascii_digit())).then_some((at, v, short))
}
/// "/km", " per mile".
fn pace(s: &str) -> bool {
    let s = s.trim_start();
    let Some(r) = s.strip_prefix('/').or_else(|| s.strip_prefix("per ")) else { return false };
    ["km", "mile", "mi", "kilometre", "kilometer"].iter().any(|u| begins(r.trim_start(), u))
}
/// After a distance: " in 55:00", " at 5:30/km".
fn raced(s: &str) -> bool {
    let s = s.trim_start();
    s.get(..3).is_some_and(|w| w.eq_ignore_ascii_case("in ") || w.eq_ignore_ascii_case("at "))
        && lap(s[3..].trim_start()).is_some()
}
/// "20% tip", "20% off": what is added to a price or taken off it. "With 20% cream" is neither.
fn share_ahead(s: &str) -> bool {
    let s = s.trim_start();
    let n = s.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ','))).unwrap_or(s.len());
    n > 0
        && s[n..].trim_start().strip_prefix('%').is_some_and(|r| {
            ["tip", "off", "discount", "vat", "tax", "service", "fee", "surcharge"]
                .iter()
                .any(|w| begins(r.trim_start(), w))
        })
}

/// Knows the names that hold at this line.
pub trait Names {
    /// The longest name this text begins with.
    fn known(&mut self, text: &str) -> Option<(usize, Arc<str>)>;
    /// The longest name of another note this text begins with.
    fn inside(&mut self, _title: &str, _text: &str) -> Option<(usize, String)> {
        None
    }
}

pub fn split(line: &str, today: i64, now: i64, loose: bool, ways: Ways, names: &mut dyn Names) -> Option<Vec<Tok>> {
    let mut out: Vec<Tok> = vec![];
    // For every open bracket, whether it belongs to a function.
    let mut calls: Vec<bool> = vec![];
    // The last piece with a meaning was a "%".
    let mut share = false;
    let mut at = line.len() - line.trim_start().len();
    if line[at..].starts_with('=') {
        at += 1;
    }
    for o in OPENERS {
        if line[at..].get(..o.len()).is_some_and(|t| t.eq_ignore_ascii_case(o)) {
            at += o.len();
            break;
        }
    }
    while at < line.len() {
        let rest = &line[at..];
        let c = rest.chars().next()?;
        if c.is_whitespace() {
            at += c.len_utf8();
            continue;
        }
        // The number itself does not matter here.
        let last = out.last().map(|t: &Tok| match &t.t {
            T::Num(_) => T::Num(Num::new_raw(0.into(), 0.into())),
            T::Const(_) => T::Unknown,
            t => t.clone(),
        });
        let last = last.as_ref();
        share = match last {
            Some(T::Unknown) => share,
            l => l == Some(&T::Op("%")),
        };
        let after_number = matches!(last, Some(T::Num(_)));
        let start = out.is_empty();
        // What stands before the last piece.
        let (over, gone) = match out.len().checked_sub(2).map(|k| &out[k].t) {
            Some(T::Op("/")) => (true, false),
            Some(T::Unit(u)) => (false, u[0].dim == units::LENGTH),
            _ => (false, false),
        };
        let mut push = |t: T, n: usize| {
            out.push(Tok { t, at: at..at + n, gap: false });
            n
        };
        if c.is_ascii_digit() || c == '.' && whole(&rest[1..]) > 0 {
            if let Some((n, d)) = dates::read(rest, today, ways.first) {
                at += push(T::Day(d), n);
                continue;
            }
            if last == Some(&T::Op("in"))
                && gone
                && let Some((n, s, short)) = lap(rest)
            {
                at += push(T::Lap(s, short), n);
                continue;
            }
            // "5:30/km": minutes and seconds.
            if let Some((n, s, true)) = lap(rest)
                && pace(&rest[n..])
                && let Some(min) = units().every("minute")
            {
                out.push(Tok { t: T::Num(ratio(s, 60)), at: at..at + n, gap: false });
                out.push(Tok { t: T::Unit(min), at: at + n..at + n, gap: false });
                at += n;
                continue;
            }
            if let Some((n, s)) = dates::time(rest) {
                at += push(T::Clock(s), n);
                continue;
            }
            // Those who write 1,5 separate the arguments of a function with ";": then the comma is
            // a decimal sign.
            let inside = calls.last() == Some(&true) && !(ways.comma() && line.contains(';'));
            let measured = |n: usize| {
                let r = rest[n..].trim_start();
                units().longest(r).is_some() || begins(r, "of")
            };
            if let Some((n, v)) = fraction(rest)
                && !matches!(last, Some(T::Op("/" | "^" | "%")))
                && measured(n)
            {
                at += push(T::Num(v), n);
                continue;
            }
            let Some((mut n, mut v)) = number(rest, inside, ways.comma()) else {
                if loose {
                    at += push(T::Unknown, whole(rest).max(1));
                    continue;
                }
                return None;
            };
            if v.is_integer() {
                // "1 1/2" and "1½".
                let gap = rest[n..].len() - rest[n..].trim_start_matches(' ').len();
                if let Some((k, h)) = half(&rest[n + gap..]) {
                    v += h;
                    n += gap + k;
                } else if gap == 1
                    && let Some((k, h)) = fraction(&rest[n + 1..])
                    && h < int(1)
                {
                    v += h;
                    n += 1 + k;
                }
            }
            let gap = rest[n..].len() - rest[n..].trim_start().len();
            let word = &rest[n + gap..];
            // "10k in 55:00" and "10k at 5:30/km" are kilometres.
            if word.starts_with(['k', 'K'])
                && gap == 0
                && raced(&word[1..])
                && let Some(km) = units().every("km")
            {
                out.push(Tok { t: T::Num(v), at: at..at + n, gap: false });
                out.push(Tok { t: T::Unit(km), at: at + n..at + n + 1, gap: false });
                at += n + 1;
                continue;
            }
            if let Some((w, by)) = LARGE.iter().find(|(w, _)| {
                word.starts_with(w)
                    && !word[w.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '/' || c == '\'')
            }) {
                v *= int(*by);
                n += gap + w.len();
            }
            // A word glued to the digits before it ("7zip") is not a sum.
            let glued = rest[n..].chars().next().filter(|c| letter(*c));
            // "17時30分 + 1 h" and "2026年12月27日 + 1 day": without the time the rest would be a wrong answer.
            if glued.is_some_and(|c| "年月日時时点點分秒년월일시분초".contains(c)) {
                return None;
            }
            if loose && glued.is_some_and(|c| small(c) != 'x') && units().longest(&rest[n..]).is_none() {
                n += rest[n..].find(|c: char| !c.is_alphanumeric()).unwrap_or(rest.len() - n);
                at += push(T::Unknown, n);
                continue;
            }
            at += push(T::Num(v), n);
            continue;
        }
        if let Some((n, v)) = half(rest) {
            at += push(T::Num(v), n);
            continue;
        }
        if let Some(inner) = rest.strip_prefix("[[")
            && let Some(end) = inner.find("]]")
        {
            let title = inner[..end].trim();
            let mut n = end + 4;
            let mut name = String::new();
            // "[[Trip]] total", "[[Trip]] hotel".
            let r = rest[n..].trim_start_matches(' ');
            if r.len() < rest[n..].len()
                && r.starts_with(char::is_alphabetic)
                && let Some((k, said)) = names.inside(title, r)
            {
                name = said;
                n = rest.len() - r.len() + k;
            }
            if let Some(r) = rest[n..].strip_prefix('.') {
                let k = r.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(r.len());
                if k > 0 {
                    name = r[..k].to_lowercase();
                    n += 1 + k;
                }
            }
            at += push(T::Note(title.into(), name.into()), n);
            continue;
        }
        let word = letter(c);
        // After a number a unit comes before a name in the note: "3 h" is always three hours.
        let unit = units().longest(rest);
        // "$" means the user's own dollar.
        let unit = ways.own(rest).filter(|o| unit.is_none_or(|u| o.0 >= u.0)).or(unit);
        // "won 3 - 2" is no money.
        let unit = unit.filter(|_| after_number || last == Some(&T::Op("in")) || !begins(rest, "won"));
        let op = one_of(rest, WORDS)
            .or_else(|| (small(c) == 'x' && rest[1..].starts_with(|c: char| c.is_ascii_digit())).then_some((1, "*")));
        // "x" is a sign after a value. Where a value begins it can be a name, if there is one.
        let x = op == Some((1, "*"))
            && !matches!(last, Some(T::Num(_) | T::Unit(_) | T::Name(_) | T::Op(")") | T::Unknown));
        if word
            && (op.is_none() || x)
            && let Some((n, name)) = names.known(rest)
            && !(after_number && unit.is_some_and(|u| u.0 >= n))
        {
            at += push(T::Name(name), n);
            continue;
        }
        if word {
            // "a month" after an amount is "per month", and after "in" or "for" it is one.
            if let Some(n) = ["a ", "an ", "each ", "every "]
                .iter()
                .find(|a| rest.get(..a.len()).is_some_and(|r| r.eq_ignore_ascii_case(a)))
                .map(|a| a.len())
                && let Some((k, u)) = units().longest(&rest[n..])
                && u[0].dim == units::TIME
                && k > 2
            {
                let more = rest[n + k..].trim_start();
                let one = c.eq_ignore_ascii_case(&'a') && matches!(last, Some(T::Op("in") | T::Word("for")));
                let each = (matches!(last, Some(T::Num(_) | T::Unit(_) | T::Name(_)))
                    || loose && last == Some(&T::Unknown))
                    && (over && more.is_empty()
                        || more.starts_with(['*', '/', '×'])
                        || ["per", "in", "for", "is how much", "to", "as", "a", "x"].iter().any(|w| begins(more, w)));
                if one || each {
                    at += push(if one { T::Num(int(1)) } else { T::Op("/") }, n - 1);
                    continue;
                }
            }
            if begins(rest, "is how much") && matches!(last, Some(T::Unit(_))) {
                at += 11;
                continue;
            }
            // Two rates, or a power, and then how long: "1250 EUR a month for 18 months", "120 W for 6 h".
            if begins(rest, "for")
                && rest[3..].trim_start().starts_with(|c: char| c.is_ascii_digit() || c == 'a')
                && let Some(T::Unit(u)) = last
                && (u[0].dim[1] < 0 || u[0].dim == units::TIME && over)
            {
                at += push(T::Word("for"), 3);
                continue;
            }
            if begins(rest, "with") && share_ahead(&rest[4..]) && last != Some(&T::Unknown) {
                // "80 EUR with 20% discount". "20% off" sees to its own sign, below.
                let less = ["discount", "rebate"]
                    .iter()
                    .any(|w| rest[4..].split_once('%').is_some_and(|r| begins(r.1.trim_start(), w)));
                at += push(T::Op(if less { "-" } else { "+" }), 4);
                continue;
            }
            if begins(rest, "pace") && (start || rest[4..].trim().is_empty()) {
                at += 4;
                continue;
            }
            if let Some((w, long)) =
                [("half marathon", 210_975), ("marathon", 421_950)].iter().find(|w| begins(rest, w.0))
                && raced(&rest[w.len()..])
                && let Some(km) = units().every("km")
            {
                out.push(Tok { t: T::Num(ratio(*long, 10_000)), at: at..at + w.len(), gap: false });
                out.push(Tok { t: T::Unit(km), at: at + w.len()..at + w.len(), gap: false });
                at += w.len();
                continue;
            }
            if let Some((n, d)) = dates::read(rest, today, ways.first) {
                at += push(T::Day(d), n);
                continue;
            }
            if begins(rest, "line") {
                let r = rest[4..].trim_start();
                let n = whole(r);
                if n > 0 && n < 8 {
                    at += push(T::Line(r[..n].parse().unwrap_or(0)), rest.len() - r.len() + n);
                    continue;
                }
            }
            if begins(rest, "ans") {
                at += push(T::Ans, 3);
                continue;
            }
            // "Double espresso 3 EUR" is one coffee, so this is only for strict reading.
            if !loose {
                if let Some((w, a, b)) = SHARES.iter().find(|w| begins(rest, w.0)) {
                    at += push(T::Num(ratio(*a, *b)), w.len());
                    out.push(Tok { t: T::Op("*"), at: at..at, gap: false });
                    continue;
                }
                if let Some((w, f)) =
                    [("square root of", "sqrt"), ("cube root of", "cbrt")].iter().find(|w| begins(rest, w.0))
                {
                    at += push(T::Fun(f), w.len());
                    continue;
                }
            }
            let called = |n: usize| rest[n..].trim_start().starts_with(|c: char| c == '(' || c.is_ascii_digit());
            if let Some((n, l)) = one_of(rest, LINES)
                && !called(n)
            {
                at += push(T::Lines(l), n);
                continue;
            }
            if let Some(f) = FUNCTIONS.iter().find(|f| begins(rest, f))
                && (rest[f.len()..].trim_start().starts_with('(')
                    || !loose && (*f == "sum" || units().named(f).is_none())
                    || loose && called(f.len()))
            {
                at += push(T::Fun(f), f.len());
                continue;
            }
            let near = |t: &str| {
                ["next ", "last ", "this ", "on "]
                    .iter()
                    .find(|w| t.get(..w.len()).is_some_and(|t| t.eq_ignore_ascii_case(w)))
                    .map(|w| w.len())
            };
            let lead = near(rest);
            let r = &rest[lead.unwrap_or(0)..];
            let day = |n: i64| T::Day(Day::on(n));
            if let Some((n, w)) = dates::weekday_named(r) {
                let ahead = (w - dates::weekday(today)).rem_euclid(7);
                let d = match rest.as_bytes()[0] | 32 {
                    b'n' if lead.is_some() => {
                        if ahead == 0 {
                            7
                        } else {
                            ahead
                        }
                    }
                    b'l' if lead.is_some() => ahead - 7,
                    _ => ahead,
                };
                at += push(day(today + d), lead.unwrap_or(0) + n);
                continue;
            }
            if lead == Some(5)
                && let Some((w, days)) = [("week", 0), ("month", 1), ("year", 12)].iter().find(|w| begins(r, w.0))
            {
                let by = match rest.as_bytes()[0] | 32 {
                    b'n' => 1,
                    b'l' => -1,
                    _ => 0,
                };
                at += push(day(if *days == 0 { today + 7 * by } else { dates::months(today, days * by) }), 5 + w.len());
                continue;
            }
            if let Some((w, d)) = [("today", 0), ("tomorrow", 1), ("yesterday", -1)].iter().find(|w| begins(rest, w.0))
            {
                at += push(day(today + d), w.len());
                continue;
            }
            if begins(rest, "now") {
                at += push(T::Day(Day { second: Some(now), ..Day::on(today) }), 3);
                continue;
            }
            if begins(rest, "noon") {
                at += push(T::Clock(43200), 4);
                continue;
            }
            if begins(rest, "midnight") {
                at += push(T::Clock(0), 8);
                continue;
            }
            if matches!(last, Some(T::Op("in" | "to" | "as")))
                && let Some((n, b)) = one_of(rest, BASES)
            {
                at += push(T::Base(b), n);
                continue;
            }
        }
        // If a word can be a unit or a sign, the longer one wins, and "in" is an inch only where
        // one fits.
        if let Some((n, all)) = unit
            && !op.is_some_and(|o| o.0 >= n)
        {
            let follows = after_number
                || matches!(last, Some(T::Op("in" | "to" | "as" | "/")))
                || all[0].code.is_some() && rest[n..].trim_start().starts_with(|c: char| c.is_ascii_digit());
            let mark = matches!(c, '"' | '\'' | '″' | '′');
            if if loose { follows } else { !mark || after_number } {
                at += push(T::Unit(all), n);
                continue;
            }
            // "days until", "working days between".
            if all[0].dim == units::TIME || all[0].dim == units::WORKDAYS {
                let r = rest[n..].trim_start();
                if ["until", "till", "since", "between", "from", "to"].iter().any(|w| begins(r, w)) {
                    at += push(T::Unit(all), n);
                    continue;
                }
            }
        }
        if word {
            if let Some((n, o)) = op {
                // A word that is not always a sign has to stand where a sign can.
                let fits = match o {
                    "on" | "off" => share,
                    "*" if n == 1 => last.is_some(),
                    "of" => matches!(last, Some(T::Num(_) | T::Op("%"))),
                    _ => true,
                };
                if !loose || fits {
                    at += push(T::Op(o), n);
                    continue;
                }
            }
            if let Some((n, w)) = one_of(rest, PHRASES)
                && (!loose || w != "a")
            {
                at += push(T::Word(w), n);
                continue;
            }
            if let Some((n, p)) = zones::longest(rest)
                && (!loose || matches!(last, Some(T::Clock(_) | T::Op("in" | "to"))))
            {
                at += push(T::Place(p), n);
                continue;
            }
            if let Some((name, v)) = CONSTANTS
                .iter()
                .find(|(name, _)| begins(rest, name) && (!loose || *name != "e" || matches!(last, Some(T::Op(_)))))
            {
                at += push(T::Const(num::read(v)?), name.len());
                continue;
            }
            if !loose {
                return None;
            }
            let n = rest
                .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '\'' || c == '’'))
                .unwrap_or(rest.len())
                .max(c.len_utf8());
            out.push(Tok { t: T::Unknown, at: at..at + n, gap: false });
            at += n;
            continue;
        }
        // "25:00" is no time, and no 25 divided by 0 either.
        if rest.starts_with(":0") && after_number && line[..at].ends_with(|c: char| c.is_ascii_digit()) {
            return None;
        }
        let (n, o) = if rest.starts_with("**") {
            (2, "^")
        } else if rest.starts_with("->") || rest.starts_with("=>") {
            (2, "to")
        } else {
            (
                c.len_utf8(),
                match c {
                    '+' => "+",
                    '-' | '−' | '–' => "-",
                    '*' | '×' | '·' => "*",
                    '/' | '÷' | ':' => "/",
                    '^' => "^",
                    '%' => "%",
                    '(' => "(",
                    ')' => ")",
                    ',' | ';' => ",",
                    '!' => "!",
                    '²' => "²",
                    '³' => "³",
                    '→' => "to",
                    '@' if loose => "at",
                    '√' => {
                        at += push(T::Fun("sqrt"), c.len_utf8());
                        continue;
                    }
                    _ => {
                        if loose {
                            ""
                        } else {
                            return None;
                        }
                    }
                },
            )
        };
        if o == "(" {
            calls.push(matches!(last, Some(T::Fun(_))));
        } else if o == ")" {
            calls.pop();
        }
        let aside = loose && (o.is_empty() || o == "," && calls.last() != Some(&true) || o == "!" || c == ':');
        at += push(if aside { T::Unknown } else { T::Op(o) }, n);
    }
    // "7 in" is inches, unless a unit or the like follows to turn it into.
    for i in 1..out.len() {
        let turned = matches!(
            out.get(i + 1).map(|t| &t.t),
            Some(T::Unit(_) | T::Base(_) | T::Op("%") | T::Place(_) | T::Unknown)
        );
        if out[i].t == T::Op("in")
            && !turned
            && matches!(out[i - 1].t, T::Num(_))
            && let Some((_, all)) = units().longest("in")
        {
            out[i].t = T::Unit(all);
        }
    }
    // "89.90 20% off" takes a part off what stands before.
    for i in (2..out.len()).rev() {
        let ends = out.get(i + 1).is_none_or(|t| {
            !matches!(
                t.t,
                T::Num(_) | T::Unit(_) | T::Name(_) | T::Op("(") | T::Note(..) | T::Lines(_) | T::Ans | T::Line(_)
            )
        });
        if out[i].t != T::Op("off")
            || out[i - 1].t != T::Op("%")
            || !matches!(out[i - 2].t, T::Num(_))
            || !ends
            || i < 3
        {
            continue;
        }
        let from = out[i - 2].at.start;
        let less = Tok { t: T::Op("-"), at: from..from, gap: false };
        match out[i - 3].t {
            T::Op("+" | "-") if i > 3 => {
                out[i - 3].t = T::Op("-");
                out.remove(i);
            }
            T::Num(_) | T::Unit(_) | T::Name(_) | T::Op(")") => {
                out.remove(i);
                out.insert(i - 2, less);
            }
            _ => {}
        }
    }
    // "Thursday 24 Dec" is one day, and the date decides.
    let mut i = 1;
    while i < out.len() {
        if let (T::Day(a), T::Day(b)) = (&out[i - 1].t, &out[i].t)
            && a.second.is_none()
            && !a.free
            && b.second.is_none()
        {
            let (from, t) = (out[i - 1].at.start, out[i].clone());
            out[i - 1] = Tok { at: from..t.at.end, ..t };
            out.remove(i);
        } else {
            i += 1;
        }
    }
    Some(out)
}

/// Drops what has no meaning, with the signs that belong to it.
pub fn sift(mut all: Vec<Tok>) -> Vec<Tok> {
    // "200 requests/s per day": what is counted does not matter to the sum.
    let counts = |w: &[Tok]| matches!(w, [Tok { t: T::Num(_), .. }, Tok { t: T::Unknown, .. }, Tok { t: T::Op("/"), .. }, Tok { t: T::Unit(u), .. }, Tok { t: T::Op("/") | T::Word("for"), .. }, ..] if u[0].dim == units::TIME);
    if let Some(k) = all.windows(5).position(counts) {
        all.remove(k + 1);
    }
    let unknown = |t: Option<&Tok>| t.is_none_or(|t| t.t == T::Unknown);
    for i in 0..all.len() {
        // "250 ml milk in cups": the unit at the end of the line is the one that is wanted.
        let wanted = matches!(all.get(i + 1).map(|t| &t.t), Some(T::Unit(_) | T::Base(_) | T::Place(_)))
            && all.len() == i + 2
            && all[..i].iter().any(|t| matches!(t.t, T::Num(_) | T::Name(_) | T::Clock(_)));
        // "20% tip on 45 EUR" is a part of it, "20% discount off 45 EUR" is what is left.
        if let T::Op(o @ ("on" | "off" | "of")) = all[i].t
            && i > 0
            && all[i - 1].t == T::Unknown
            && !unknown(all.get(i + 1))
            && all[..i].iter().rev().find(|t| t.t != T::Unknown).is_some_and(|t| t.t == T::Op("%"))
        {
            all[i].t = T::Op(if o == "off" { "off" } else { "of" });
            continue;
        }
        // "tip 15% on 48" is the tip alone, as in "15% tip on 48".
        if all[i].t == T::Op("on")
            && i > 2
            && all[i - 1].t == T::Op("%")
            && all[i - 3].t == T::Unknown
            && !unknown(all.get(i + 1))
        {
            all[i].t = T::Op("of");
            continue;
        }
        let T::Op(o) = all[i].t else { continue };
        let (before, after) = (unknown(i.checked_sub(1).map(|k| &all[k])), unknown(all.get(i + 1)));
        let aside = match o {
            "in" | "to" | "as" if wanted => false,
            "of" | "on" | "off" | "in" | "to" | "as" | "/" | "," => before || after,
            // "lunch 12 EUR and taxi 20 EUR" adds up, "bread and butter 3 EUR" does not.
            "and" => {
                before
                    || !all[i + 1..]
                        .iter()
                        .find(|t| t.t != T::Unknown)
                        .is_some_and(|t| matches!(t.t, T::Num(_) | T::Name(_)))
            }
            "-" => i > 0 && before || after,
            "at" => before && !all[..i].iter().any(|t| matches!(t.t, T::Num(_) | T::Name(_))),
            ")" => {
                i > 0 && before && all[..i].iter().rev().find(|t| t.t != T::Unknown).is_none_or(|t| t.t == T::Op("("))
            }
            _ => false,
        };
        if aside {
            if o == ")"
                && let Some(k) = all[..i].iter().rposition(|t| t.t == T::Op("("))
            {
                all[k].t = T::Unknown;
            }
            all[i].t = T::Unknown;
        }
    }
    let mut gap = false;
    all.retain_mut(|t| {
        if t.t == T::Unknown {
            gap = true;
            return false;
        }
        t.gap = std::mem::take(&mut gap);
        true
    });
    all
}

pub fn spans(all: &[Tok], from: usize, out: &mut Vec<Span>) {
    for t in all.iter().filter(|t| !t.at.is_empty()) {
        let style = match t.t {
            T::Num(_) | T::Const(_) => Style::Number,
            T::Unit(_) | T::Base(_) => Style::Unit,
            T::Name(_) | T::Lines(_) | T::Ans | T::Line(_) | T::Note(..) => Style::Name,
            T::Fun(_) | T::Op(_) | T::Word(_) => Style::Sign,
            T::Day(_) | T::Clock(_) | T::Place(_) | T::Lap(..) => Style::Date,
            T::Unknown | T::Done(_) => continue,
        };
        out.push(Span { at: from + t.at.start..from + t.at.end, style });
    }
}
