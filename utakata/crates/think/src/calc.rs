//! Works a line out. The text is never run as code: the pieces from `tok` are parsed by the rules
//! in `calc/parse.rs`, and a value stays what it is (a length, money, a day) all the way.
//!
//! This file takes a whole line and finds the sum in it, strictly or among other words. The rules
//! and the quantities are in `calc/`.
mod amounts;
mod call;
mod parse;
mod turn;

use crate::{
    World,
    dates::{self, Day},
    forms,
    num::int,
    tok::{self, Names, T, Tok},
    units::{LENGTH, MONEY, NONE, U, usual},
};
pub use amounts::{Q, Shown, differ, in_money, nought, rate};

#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    Q(Q),
    Day(Day),
    Clock(i64),
    /// An answer in words, as it is shown and as it is copied: "16:9". Nothing can be added to it.
    Text(String, String),
}

/// Why there is no answer.
#[derive(Clone, Debug, PartialEq)]
pub enum Stop {
    /// Not a sum, or not a complete one yet.
    Bad,
    /// A sum, but it cannot be worked out: the text says why.
    Say(String),
    /// This line has to be worked out first.
    Need(u32),
    /// It depends on itself.
    Circle,
}
pub type Got<T> = Result<T, Stop>;
pub fn say<T>(what: impl Into<String>) -> Got<T> {
    Err(Stop::Say(what.into()))
}

/// What a line can ask the note around it.
pub trait Around: Names {
    fn world(&self) -> &World<'_>;
    fn rates(&mut self);
    fn clock(&mut self);
    fn name(&mut self, name: &str) -> Got<Val>;
    fn before(&mut self) -> Got<Val>;
    fn line(&mut self, n: usize) -> Got<Val>;
    fn lines(&mut self, what: &'static str) -> Got<Val>;
    fn note(&mut self, title: &str, name: &str) -> Got<Val>;
}
pub fn today(w: &World) -> i64 {
    local(w).div_euclid(86400).clamp(-dates::FAR, dates::FAR)
}
/// The local time's distance from UTC at a moment, both in seconds.
pub fn ahead(w: &World, at: i64) -> i64 {
    i64::from(w.ahead.map_or(w.offset, |f| f(at)))
}
/// The moment when the clock here shows this (in seconds, as `local` counts them). An hour that
/// comes twice means the first; a time that is skipped counts on from before the change.
pub fn moment(w: &World, local: i64) -> i64 {
    let (before, after) = (ahead(w, local - 86400), ahead(w, local + 86400));
    [before, after]
        .into_iter()
        .map(|o| (local - o, o))
        .find(|(at, o)| ahead(w, *at) == *o)
        .map_or(local - before, |(at, _)| at)
}
pub fn local(w: &World) -> i64 {
    (w.now / 1000).min(1 << 45) as i64 + i64::from(w.offset)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Out {
    pub val: Val,
    /// There was something to work out, so the answer says more than the line.
    pub worked: bool,
    /// A number with a unit and nothing else.
    pub bare: bool,
    pub counted: bool,
    /// It could as well be no sum: "pages 12-15". It counts only if the line asks for an answer.
    pub shy: bool,
}

/// The longest line that is worked out, in bytes.
pub const LONGEST: usize = 400;

/// The pieces of a line, and the result.
pub struct Look {
    pub tokens: Vec<Tok>,
    pub got: Got<Out>,
}

fn needs_clock(all: &[Tok]) -> bool {
    // "in 3 h" counts from now.
    matches!(all.first(), Some(Tok { t: T::Op("in"), .. }))
        || all.iter().any(|t| {
            matches!(t.t, T::Day(_) | T::Clock(_) | T::Place(_))
                || matches!(t.t, T::Word(w) if !matches!(w, "a" | "is" | "what" | "for"))
        })
}

/// "+ 5" and "- 2" go on from the answer before; "-2" is a number.
pub fn goes_on(text: &str) -> bool {
    text.starts_with(['+', '*', '/', '×', '÷', '^']) || text.starts_with("- ")
}

/// Every piece has to mean something.
pub fn strict(text: &str, on: bool, env: &mut dyn Around) -> Look {
    if text.len() > LONGEST {
        return Look { tokens: vec![], got: Err(Stop::Bad) };
    }
    if !on && let Some(look) = forms::line(text, env) {
        return look;
    }
    let (day, now) = (today(env.world()), local(env.world()).rem_euclid(86400));
    let Some(mut tokens) = tok::split(text, day, now, false, env.world().ways, env) else {
        return Look { tokens: vec![], got: Err(Stop::Bad) };
    };
    if needs_clock(&tokens) {
        env.clock();
    }
    if on && !tokens.is_empty() {
        tokens.insert(0, Tok { t: T::Ans, at: 0..0, gap: false });
    }
    if doubtful(text, &tokens) {
        return Look { tokens: vec![], got: Err(Stop::Bad) };
    }
    let mut got = work(&tokens, env);
    // "5 - 10 min" and "5 - 10 Jan" are from the one to the other. Nobody has to be told that they do not add up.
    if let ([Tok { t: a, .. }, Tok { t: T::Op("-" | "to"), .. }, Tok { t: b, .. }, rest @ ..], Err(Stop::Say(_))) =
        (&tokens[..], &got)
        && matches!((a, b), (T::Num(_), T::Num(_) | T::Day(_)) | (T::Day(_), T::Num(_)))
        && rest.iter().all(|t| matches!(t.t, T::Unit(_)))
    {
        got = Err(Stop::Bad);
    }
    // It is worth saying which day "next Friday" is, and when "3pm London" is here.
    if matches!(
        tokens[..],
        [Tok { t: T::Day(_), .. }]
            | [Tok { t: T::Day(_), .. }, Tok { t: T::Clock(_), .. }, Tok { t: T::Place(_), .. }]
            | [Tok { t: T::Clock(_), .. }, Tok { t: T::Place(_), .. }]
    ) && let Ok(o) = &mut got
    {
        o.worked = true;
    }
    if matches!(&got, Ok(o) if strange(&o.val)) {
        got = Err(Stop::Bad);
    }
    Look { tokens, got }
}

/// In a unit that nobody uses, as "450 km at 6.5 l" is in m⁴ while one still writes "/100km": a power above three, or
/// several units multiplied that have no name together.
fn strange(v: &Val) -> bool {
    let Val::Q(q) = v else { return false };
    let many = |s: i8| q.dim.iter().filter(|d| **d * s > 0).count() > 1;
    q.unit.is_none()
        && crate::units::usual(q.dim).is_empty()
        && (many(1) || many(-1) || q.dim.iter().any(|d| d.abs() > 3))
}

/// Goes on from a value with the text behind it: "+ 20% tip", "in USD".
pub fn after(v: Val, text: &str, env: &mut dyn Around) -> Look {
    let (day, now) = (today(env.world()), local(env.world()).rem_euclid(86400));
    let Some(mut tokens) = tok::split(text, day, now, true, env.world().ways, env) else {
        return Look { tokens: vec![], got: Err(Stop::Bad) };
    };
    tokens.insert(0, Tok { t: T::Done(Box::new(v)), at: 0..0, gap: false });
    let tokens = tok::sift(tokens);
    let got = work(&tokens, env);
    Look { tokens, got }
}

/// What can be read in two ways, of which one is far off. Money in thousands or with three decimals: "1.200 EUR" is
/// 1200 to many, and only prices of fuel have a third decimal, "1.749 EUR". And "3 x 4 m" is an area as well as three
/// times four metres.
fn doubtful(text: &str, all: &[Tok]) -> bool {
    let money = |t: Option<&Tok>| matches!(t, Some(Tok { t: T::Unit(u), gap: false, .. }) if u[0].code.is_some());
    let digits = |s: &str| s.bytes().all(|c| c.is_ascii_digit());
    all.iter().enumerate().any(|(i, t)| {
        let T::Num(n) = &t.t else { return false };
        let before = i.checked_sub(1).map(|k| &all[k]);
        let thousands = *n < int(1000)
            && text[t.at.clone()].split_once(['.', ',']).is_some_and(|(a, b)| {
                digits(a) && digits(b) && b.len() == 3 && !a.starts_with('0') && (a.len() > 1 || b.ends_with('0'))
            });
        let side = before.is_some_and(|x| x.t == T::Op("*") && text[x.at.clone()].eq_ignore_ascii_case("x"))
            && i > 1
            && matches!(all[i - 2].t, T::Num(_))
            && matches!(all.get(i + 1), Some(Tok { t: T::Unit(u), gap: false, .. })
                if u[0].dim == LENGTH && u[0].size <= int(1))
            && !matches!(all.get(i + 2).map(|t| &t.t), Some(T::Op("²" | "³" | "^")));
        thousands && (money(all.get(i + 1)) || money(before)) || side
    })
}

/// A sign of money, known here or not.
fn is_money(c: char) -> bool {
    matches!(c, '¢'..='¥' | '֏' | '؋' | '৳' | '฿' | '៛' | '\u{20a0}'..='\u{20cf}' | '円' | '元' | '圆' | '원')
}
/// Words were left out that would have made it another sum: "50 ₽ * 2", "5 Stunden + 30 Minuten", "half the rent".
fn muddled(text: &str, all: &[Tok]) -> bool {
    let word = |i: usize| all.get(i).filter(|t| t.t == T::Unknown).map(|t| &text[t.at.clone()]);
    let is = |i: usize, any: &[&str]| word(i).is_some_and(|w| any.iter().any(|a| w.eq_ignore_ascii_case(a)));
    let number = |i: Option<usize>| i.and_then(|i| all.get(i)).is_some_and(|t| matches!(t.t, T::Num(_)));
    let same = |a: &str, b: &str| {
        let (a, b) = (a.to_lowercase(), b.to_lowercase());
        a.starts_with(&b) || b.starts_with(&a)
    };
    (0..all.len()).any(|i| match &all[i].t {
        T::Unknown => {
            text[all[i].at.clone()].starts_with(is_money) && (number(i.checked_sub(1)) || number(Some(i + 1)))
                || is(i, &["half", "third", "quarter", "twice", "thrice", "double", "triple"])
                    && (is(i + 1, &["the", "my", "our", "your", "this", "that"])
                        || matches!(all.get(i + 1), Some(Tok { t: T::Name(_), .. })))
        }
        // What is counted before the plus is something else than what is counted behind it.
        T::Op("+") => {
            let from = (0..i).rev().take_while(|k| word(*k).is_some()).last();
            let to = (i + 2..all.len()).take_while(|k| word(*k).is_some()).last();
            matches!((from, to), (Some(from), Some(to)) if number(from.checked_sub(1))
                && number(Some(i + 1))
                && !(from..i).any(|a| (i + 2..=to).any(|b| word(a).zip(word(b)).is_some_and(|(a, b)| same(a, b)))))
        }
        // "flight LH 432 200 EUR" is not 432 200 EUR.
        T::Num(_) => {
            text[all[i].at.clone()].contains(' ')
                && i.checked_sub(1)
                    .and_then(word)
                    .is_some_and(|w| (2..5).contains(&w.len()) && w.bytes().all(|c| c.is_ascii_uppercase()))
        }
        // "80 EUR + 10% discount" says two things.
        T::Op("%") => is(i + 1, &["discount", "rebate"]) && i > 1 && all[i - 2].t == T::Op("+"),
        _ => false,
    })
}

/// What stands before a number that is a name and no amount: "page 5", "ISO 9001".
const NAMED: &[&str] = &[
    "page", "pages", "p", "pp", "chapter", "chapters", "ch", "section", "sections", "verse", "verses", "version", "v",
    "iso", "din", "rfc", "score", "po", "no", "nr", "gate", "gates", "size", "sizes", "issue", "issues", "ticket",
    "episode", "episodes", "season", "seasons", "step", "steps", "level", "grade", "grades", "part", "parts", "call",
    "tel", "phone", "fax", "won", "lost", "#", "§", "№",
];
/// Whether a sum among other words is more likely none: "pages 12-15", "open 24/7", "step 2 of 5". `all` has the
/// words, `sum` is what is left without them.
fn shy(text: &str, all: &[Tok], sum: &[Tok]) -> bool {
    let named = all.iter().enumerate().any(|(i, t)| {
        let said = &text[t.at.clone()];
        matches!(t.t, T::Num(_))
            && (said.len() > 1 && said.starts_with('0') && said.bytes().all(|c| c.is_ascii_digit())
                || i > 0
                    && all[i - 1].t == T::Unknown
                    && NAMED.iter().any(|n| text[all[i - 1].at.clone()].eq_ignore_ascii_case(n))
                    && !matches!(all.get(i + 1), Some(Tok { t: T::Unit(_), .. })))
    });
    let [Tok { t: T::Num(a), at: x, .. }, sign, Tok { t: T::Num(b), at: y, .. }, rest @ ..] = sum else { return named };
    let glued = x.end == sign.at.start && sign.at.end == y.start;
    let alone = rest.is_empty();
    named
        || match sign.t {
            T::Op("-") => rest.iter().all(|t| matches!(t.t, T::Unit(_))) && (glued || a < b),
            T::Op("/") => alone && (a <= b || glued && (a, b) == (&int(24), &int(7))),
            T::Op("*") => alone && glued && (a, b) == (&int(4), &int(4)),
            T::Op("of" | "and") => alone,
            _ => false,
        }
}

/// Skips words that mean nothing. If the rest is not a single sum, the amount in it counts: money
/// first, then a measure, then the last number.
pub fn loose(text: &str, env: &mut dyn Around) -> Look {
    if text.len() > LONGEST {
        return Look { tokens: vec![], got: Err(Stop::Bad) };
    }
    let (day, now) = (today(env.world()), local(env.world()).rem_euclid(86400));
    let Some(all) = tok::split(text, day, now, true, env.world().ways, env) else {
        return Look { tokens: vec![], got: Err(Stop::Bad) };
    };
    if needs_clock(&all) {
        env.clock();
    }
    if muddled(text, &all) {
        return Look { tokens: vec![], got: Err(Stop::Bad) };
    }
    // "rent * 12", but no line says what rent is.
    let missing = all
        .iter()
        .any(|t| matches!(t.t, T::Num(_) | T::Name(_)))
        .then(|| {
            all.iter().enumerate().find(|(i, t)| {
                // "50+ people", "2x daily" and "M8 x 40" are no sums.
                let sign = |t: Option<&Tok>| {
                    t.is_some_and(|t| {
                        let (a, b) = (&text[..t.at.start], &text[t.at.end..]);
                        matches!(t.t, T::Op("*" | "+" | "^"))
                            && (a.is_empty() || b.is_empty() || a.ends_with(' ') == b.starts_with(' '))
                    })
                };
                let by = all.get(i + 1).is_some_and(|x| text[x.at.clone()].eq_ignore_ascii_case("x"));
                t.t == T::Unknown
                    // "C++ 17".
                    && !matches!(all.get(i + 2), Some(Tok { t: T::Op("+" | "*"), .. }))
                    && !(by && text[t.at.clone()].contains(|c: char| c.is_ascii_digit()))
                    && text[t.at.clone()].starts_with(char::is_alphabetic)
                    && (sign(all.get(i + 1)) && (*i == 0 || sign(all.get(i - 1)))
                        || *i > 0 && sign(all.get(i - 1)) && (i + 1 == all.len() || sign(all.get(i + 1))))
            })
        })
        .flatten()
        .map(|(_, t)| text[t.at.clone()].to_string());
    let words = all.iter().any(|t| t.t == T::Unknown);
    // "3pm IST to London": IST is several times, and without it the answer would be a wrong one.
    if let Some(k) = all.windows(2).position(|p| {
        matches!(p[0].t, T::Clock(_))
            && p[1].t == T::Unknown
            && (2..6).contains(&p[1].at.len())
            && text[p[1].at.clone()].bytes().all(|b| b.is_ascii_uppercase())
    }) && all[k..].iter().any(|t| matches!(t.t, T::Place(_)))
    {
        let name = &text[all[k + 1].at.clone()];
        return Look { got: say(format!("As a time, {name} is not known here")), tokens: vec![] };
    }
    // "Week 60 of 2027" is no share of a number.
    let of_year = words
        && all.windows(2).any(|p| {
            p[0].t == T::Op("of")
                && matches!(&p[1].t, T::Num(n) if n.is_integer() && *n >= int(1900) && *n <= int(2100))
        });
    let whole = all.clone();
    let mut tokens = tok::sift(all);
    if doubtful(text, &tokens) {
        return Look { tokens: vec![], got: Err(Stop::Bad) };
    }
    let got = work(&tokens, env)
        .map(|o| Out { shy: tokens.len() < whole.len() && o.worked && shy(text, &whole, &tokens), ..o });
    // A year in a sentence is not an amount.
    let year = |o: &Out| {
        words && !o.worked && matches!(&o.val, Val::Q(q) if q.dim == NONE && q.n >= int(1900) && q.n <= int(2100))
    };
    // Words were left out, and what is left is a kind of quantity without a name: "time² per
    // length" is not what was meant.
    let odd = |o: &Out| {
        of_year
            || words
                && matches!(&o.val, Val::Q(q) if q.unit.is_none() && q.dim != NONE && q.dim != MONEY && usual(q.dim).is_empty())
    };
    let got = if got.as_ref().is_ok_and(|o| year(o) || odd(o)) { Err(Stop::Bad) } else { got };
    if matches!(got, Ok(_) | Err(Stop::Need(_) | Stop::Circle)) {
        return Look { tokens, got };
    }
    if let Some(name) = missing {
        return Look { tokens, got: say(format!("{name} is not known here")) };
    }
    let mut best: Option<(u8, usize, usize, Out)> = None;
    let mut from = 0;
    while from < tokens.len() {
        let to = (from + 1..tokens.len()).find(|k| tokens[*k].gap).unwrap_or(tokens.len());
        let mut part = tokens[from..to].to_vec();
        part[0].gap = false;
        match work(&part, env) {
            Err(e @ (Stop::Need(_) | Stop::Circle)) => return Look { tokens, got: Err(e) },
            Ok(out) if out.counted || out.worked => {
                let worth = match &out.val {
                    Val::Q(q) if q.dim == MONEY => 4,
                    Val::Q(q) if q.dim != NONE => 3,
                    Val::Q(_) => {
                        if year(&out) {
                            0
                        } else {
                            2
                        }
                    }
                    _ => 1,
                };
                if worth > 0 && best.as_ref().is_none_or(|b| worth >= b.0) {
                    best = Some((worth, from, to, out));
                }
            }
            _ => {}
        }
        from = to;
    }
    match best {
        // "20% von 80": 80 is not the amount either. Money is, "20% wool, 45 EUR".
        Some((worth, from, to, _))
            if worth < 4 && tokens[..from].iter().chain(&tokens[to..]).any(|t| t.t == T::Op("%")) =>
        {
            Look { tokens, got: Err(Stop::Bad) }
        }
        Some((_, from, to, mut out)) => {
            out.worked = false;
            tokens.truncate(to);
            tokens.drain(..from);
            Look { tokens, got: Ok(out) }
        }
        None => Look { tokens, got: Err(Stop::Bad) },
    }
}

fn work(tokens: &[Tok], env: &mut dyn Around) -> Got<Out> {
    if tokens.is_empty() {
        return Err(Stop::Bad);
    }
    // Tries every meaning of the ambiguous units, the likely ones first.
    let open: Vec<(usize, &'static [U])> = tokens
        .iter()
        .enumerate()
        .filter_map(|(i, t)| match t.t {
            T::Unit(all) if all.len() > 1 => Some((i, all)),
            _ => None,
        })
        .take(5)
        .collect();
    let total: usize = open.iter().map(|o| o.1.len()).product();
    let mut why = Stop::Bad;
    for k in 0..total {
        let mut r = k;
        let pick: Vec<(usize, U)> = open
            .iter()
            .map(|(i, all)| {
                let u = all[r % all.len()];
                r /= all.len();
                (*i, u)
            })
            .collect();
        let mut p = Work { t: tokens, i: 0, pick: &pick, env, deep: 0, end: tokens.len() };
        match p.all() {
            Ok(val) => {
                let unit = tokens.iter().any(|t| matches!(t.t, T::Unit(_)));
                let bare = unit
                    && tokens
                        .iter()
                        .enumerate()
                        .all(|(i, t)| matches!(t.t, T::Unit(_) | T::Num(_)) || i == 0 && t.t == T::Op("-"));
                let worked = tokens.iter().enumerate().any(|(i, t)| match t.t {
                    T::Num(_) | T::Unit(_) | T::Day(_) | T::Clock(_) | T::Place(_) => false,
                    T::Op("-") => i > 0,
                    T::Op("%") => i + 1 < tokens.len(),
                    T::Op("and") => !matches!(tokens[i.max(1) - 1].t, T::Unit(u) if u[0].code.is_none()),
                    // "80 EUR/h" is one measure, "80 EUR/h per day" a sum.
                    T::Op("/") => {
                        i > 1 && tokens[i - 2].t == T::Op("/")
                            || !(i > 0
                                && matches!(tokens[i - 1].t, T::Unit(_))
                                && matches!(tokens.get(i + 1), Some(Tok { t: T::Unit(_), .. })))
                    }
                    _ => true,
                });
                let counted = tokens.iter().any(|t| matches!(t.t, T::Num(_)));
                // A unit alone is probably just a word.
                if bare && !counted {
                    return Err(Stop::Bad);
                }
                // The other meaning failed: "20 c * 5" is not five cups.
                if why != Stop::Bad
                    && matches!(&val, Val::Q(q) if q.unit.is_none() && q.dim != NONE && q.dim != MONEY && usual(q.dim).is_empty())
                {
                    continue;
                }
                return Ok(Out { val, worked, bare, counted, shy: false });
            }
            Err(e @ (Stop::Need(_) | Stop::Circle)) => return Err(e),
            Err(e @ Stop::Say(_)) => {
                if why == Stop::Bad {
                    // "50c" may be cents, so it is not tried as cups.
                    if e == Stop::Say(parse::NO_HEAT.into()) {
                        return Err(e);
                    }
                    why = e
                }
            }
            Err(Stop::Bad) => {}
        }
    }
    Err(why)
}

struct Work<'a, 'e> {
    t: &'a [Tok],
    i: usize,
    end: usize,
    pick: &'a [(usize, U)],
    env: &'e mut dyn Around,
    deep: u32,
}

impl Work<'_, '_> {
    fn peek(&self) -> Option<&T> {
        if self.i < self.end { self.t.get(self.i).map(|t| &t.t) } else { None }
    }
    fn next_is(&self, by: usize) -> Option<&T> {
        if self.i + by < self.end { self.t.get(self.i + by).map(|t| &t.t) } else { None }
    }
    fn is(&self, o: &str) -> bool {
        matches!(self.peek(), Some(T::Op(x)) if *x == o)
    }
    fn take(&mut self, o: &str) -> bool {
        let is = self.is(o);
        if is {
            self.i += 1;
        }
        is
    }
    fn word(&mut self, w: &str) -> bool {
        let is = matches!(self.peek(), Some(T::Word(x)) if *x == w);
        if is {
            self.i += 1;
        }
        is
    }
    fn unit(&self, i: usize) -> Got<U> {
        match self.t[i].t {
            T::Unit(all) => Ok(self.pick.iter().find(|p| p.0 == i).map_or(all[0], |p| p.1)),
            _ => Err(Stop::Bad),
        }
    }
    fn today(&self) -> i64 {
        today(self.env.world())
    }
    fn now(&self) -> i64 {
        local(self.env.world())
    }
}
