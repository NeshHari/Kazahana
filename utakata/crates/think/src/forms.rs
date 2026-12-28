//! Whole lines that people write and that are no plain sum: a bill split between people, the tax in
//! a price, a loan, a recipe for more people, a picture's size at 300 dpi. The parts of such a line
//! are worked out by `calc`, so names, money and units mean the same as everywhere.
//!
//! A form answers only when all it needs is there and there is one way to read it.
use crate::{
    calc::{self, Around, Got, Look, Out, Q, Shown, Stop, Val, say},
    dates,
    num::{self, Num, int, ratio},
    say as write,
    tok::{T, Tok},
    units::{LENGTH, MASS, MONEY, NONE, TIME, U, once, units},
    zones,
};
use num_traits::{One, Signed, ToPrimitive, Zero};
use std::ops::Range;

/// A line without one of these words is none of the forms.
const KEYS: &[&str] = &[
    "split",
    "shared",
    "between",
    "among",
    "without",
    "vat",
    "tax",
    "gst",
    "mwst",
    "iva",
    "tva",
    "btw",
    "moms",
    "loan",
    "mortgage",
    "save",
    "saving",
    "compounded",
    "for",
    "to",
    "age",
    "born",
    "difference",
    "ratio",
    "ppi",
    "dpi",
    "megapixels",
    "megapixel",
    "mp",
    "wide",
    "high",
    "tall",
    "uptime",
    "bmi",
];
const TAXES: &[&str] = &["vat", "tax", "gst", "mwst", "iva", "tva", "btw", "moms"];
const HEADS: &[&str] =
    &["ways", "people", "persons", "friends", "adults", "parts", "servings", "portions", "guests", "of us"];
const COUNTS: &[&str] = &["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"];

type Words<'a> = [(usize, &'a str)];
fn end(w: (usize, &str)) -> usize {
    w.0 + w.1.len()
}
fn is(w: &str, any: &[&str]) -> bool {
    any.iter().any(|a| w.eq_ignore_ascii_case(a))
}
fn find(words: &Words, any: &[&str]) -> Option<usize> {
    words.iter().position(|w| is(w.1, any))
}
/// The number this text begins with, in digits or as a word up to ten.
fn count(s: &str) -> Option<(usize, Num)> {
    let n = s.bytes().take_while(|b| b.is_ascii_digit() || *b == b'.').count();
    let n = s[..n].trim_end_matches('.').len();
    if n > 0 {
        return Some((n, num::read(&s[..n])?));
    }
    let w = &s[..s.find(|c: char| !c.is_alphabetic()).unwrap_or(s.len())];
    COUNTS.iter().position(|c| w.eq_ignore_ascii_case(c)).map(|i| (w.len(), int(i as i64 + 1)))
}
fn spaces(s: &str) -> usize {
    s.len() - s.trim_start().len()
}

pub fn line(text: &str, env: &mut dyn Around) -> Option<Look> {
    let mut words: Vec<(usize, &str)> = vec![];
    let mut from = None;
    for (i, c) in text.char_indices().chain([(text.len(), ' ')]) {
        match (from, c.is_alphabetic()) {
            (None, true) => from = Some(i),
            (Some(f), false) => {
                words.push((f, &text[f..i]));
                from = None;
            }
            _ => {}
        }
    }
    if let Some(v) = network(text) {
        return Some(done(Ok(v), vec![]));
    }
    if !words.iter().any(|w| is(w.1, KEYS)) {
        return None;
    }
    let mut f = Form { text, w: &words, env, tokens: vec![] };
    for form in [
        Form::split,
        Form::tax,
        Form::loan,
        Form::save,
        Form::compound,
        Form::scale,
        Form::change,
        Form::age,
        Form::apart,
        Form::picture,
    ] {
        match form(&mut f) {
            None | Some(Err(Stop::Bad)) => f.tokens.clear(),
            Some(got) => {
                let tokens = std::mem::take(&mut f.tokens);
                return Some(done(got, tokens));
            }
        }
    }
    None
}
fn done(got: Got<Val>, mut tokens: Vec<Tok>) -> Look {
    tokens.sort_by_key(|t| t.at.start);
    Look { tokens, got: got.map(|val| Out { val, worked: true, bare: false, counted: true, shy: false }) }
}

struct Form<'a, 'e> {
    text: &'a str,
    w: &'a Words<'a>,
    env: &'e mut dyn Around,
    tokens: Vec<Tok>,
}

impl Form<'_, '_> {
    fn value(&mut self, r: Range<usize>, loose: bool) -> Got<Val> {
        let part = self.text.get(r.clone()).ok_or(Stop::Bad)?;
        let at = r.start + spaces(part);
        let part = part.trim().trim_end_matches([',', ':']);
        if part.is_empty() {
            return Err(Stop::Bad);
        }
        let mut look = calc::strict(part, false, self.env);
        if look.got == Err(Stop::Bad) && loose {
            look = calc::loose(part, self.env);
            // Of several amounts nobody can say which one is meant.
            if look.got.as_ref().is_ok_and(|o| !o.worked)
                && part
                    .split(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ',' | '\'')))
                    .filter(|s| s.contains(|c: char| c.is_ascii_digit()))
                    .count()
                    > 1
            {
                return Err(Stop::Bad);
            }
        }
        let got = look.got?;
        self.tokens.extend(look.tokens.into_iter().map(|t| Tok { at: t.at.start + at..t.at.end + at, ..t }));
        Ok(got.val)
    }
    fn amount(&mut self, r: Range<usize>, loose: bool) -> Got<Q> {
        if let Val::Q(q) = self.value(r, loose)? { Ok(q) } else { Err(Stop::Bad) }
    }
    /// Money or a plain number.
    fn sum(&mut self, r: Range<usize>) -> Got<Q> {
        let q = self.amount(r, true)?;
        if (q.dim == MONEY || q.dim == NONE) && !q.share { Ok(q) } else { Err(Stop::Bad) }
    }
    fn percent(&mut self, r: Range<usize>) -> Got<Num> {
        let q = self.amount(r, true)?;
        if q.share && !q.n.is_negative() { Ok(q.n) } else { Err(Stop::Bad) }
    }
    /// What stands after the form: "+ 20% tip", "in USD". Words alone say nothing.
    fn then(&mut self, v: Val, from: usize) -> Got<Val> {
        let tail = &self.text[from..];
        if !tail.contains(|c: char| c.is_alphanumeric()) {
            return Ok(v);
        }
        let look = calc::after(v.clone(), tail, self.env);
        match look.got {
            Ok(o) => {
                self.tokens.extend(
                    look.tokens
                        .into_iter()
                        .filter(|t| !t.at.is_empty())
                        .map(|t| Tok { at: t.at.start + from..t.at.end + from, ..t }),
                );
                Ok(o.val)
            }
            Err(Stop::Bad)
                if !tail.contains(|c: char| c.is_ascii_digit())
                    && !["in ", "to "].iter().any(|w| tail.trim_start().starts_with(w)) =>
            {
                Ok(v)
            }
            Err(e) => Err(e),
        }
    }
    /// Skips "ways", "people", "of us".
    fn heads(&self, at: usize) -> usize {
        let r = self.text[at..].trim_start();
        HEADS.iter().find(|h| crate::tok::begins(r, h)).map_or(at, |h| self.text.len() - r.len() + h.len())
    }
    /// The words from `at` on, without these.
    fn past(&self, mut at: usize, skip: &[&str]) -> usize {
        loop {
            at += spaces(&self.text[at..]);
            let Some(w) = self.w.iter().find(|w| w.0 == at).filter(|w| is(w.1, skip)) else { return at };
            at = end(*w);
        }
    }
    fn say(&self, q: Q) -> (String, String) {
        let s = write::result(
            &Out { val: Val::Q(q), worked: true, bare: false, counted: true, shy: false },
            false,
            self.env.world(),
        );
        (s.shown, s.plain)
    }

    /// "86.40 split 4 ways", "132 EUR between 5 people", "240 split 60/40", "split 90 EUR 3 ways".
    fn split(&mut self) -> Option<Got<Val>> {
        let k = find(self.w, &["split", "shared"]).or_else(|| find(self.w, &["between", "among"]))?;
        let sure = is(self.w[k].1, &["split", "shared"]);
        let (mut of, mut at) =
            (0..self.w[k].0, self.past(end(self.w[k]), &["equally", "evenly", "by", "between", "among", "into", "in"]));
        if self.text[of.clone()].trim().is_empty() {
            if !sure {
                return None;
            }
            // The amount stands behind the word: up to "between", or to the number before "ways".
            (of.end, at) = match find(self.w, &["between", "among", "by", "into"]) {
                Some(j) => (self.w[j].0, self.past(end(self.w[j]), &[])),
                None => {
                    let ways = self.w[find(self.w, &["ways"])?].0;
                    let n = self.text[..ways].trim_end().rfind(' ')? + 1;
                    (n, n)
                }
            };
            of.start = end(self.w[k]);
        }
        let (n, by) = count(&self.text[at..])?;
        let mut to = at + n;
        let mut all = vec![by];
        while sure
            && self.text[to..].starts_with(['/', ':'])
            && let Some((n, v)) = count(&self.text[to + 1..])
        {
            all.push(v);
            to += 1 + n;
        }
        let after = self.heads(to);
        // "between 5 and 7" is no bill.
        if !sure && after == to {
            return None;
        }
        let q = match self.amount(of, true) {
            Ok(q) => q,
            Err(e) => return Some(Err(e)),
        };
        if q.share {
            return None;
        }
        self.tokens.push(Tok { t: T::Num(all[0].clone()), at: at..to, gap: false });
        let sum: Num = all.iter().sum();
        if sum.is_zero() {
            return Some(say("Nothing can be divided by 0"));
        }
        if all.len() == 1 {
            return Some(if all[0].is_integer() {
                let v = Val::Q(q.times(&all[0].recip()));
                self.then(v, after)
            } else {
                Err(Stop::Bad)
            });
        }
        if self.text[after..].contains(|c: char| c.is_ascii_digit()) {
            return None;
        }
        let mut parts: Vec<_> = all.iter().map(|p| self.say(q.times(&(p / &sum)))).collect();
        // "144.00 and 96.00 EUR": one name is enough, and it fits a narrow window.
        if q.dim == MONEY
            && let Some(name) = parts
                .last()
                .and_then(|p| p.0.rfind(char::is_whitespace).map(|k| p.0[k..].to_string()))
                .filter(|n| n.chars().all(|c| !c.is_ascii_digit()))
        {
            let n = parts.len() - 1;
            for p in &mut parts[..n] {
                if let Some(k) = p.0.strip_suffix(&name).map(str::len) {
                    p.0.truncate(k);
                }
            }
        }
        let list = |of: Vec<&str>| {
            let (last, first) = of.split_last().map_or(("", &[][..]), |(l, f)| (*l, f));
            format!("{} and {last}", first.join(", "))
        };
        Some(Ok(Val::Text(
            list(parts.iter().map(|p| &p.0[..]).collect()),
            list(parts.iter().map(|p| &p.1[..]).collect()),
        )))
    }

    /// "19% VAT in 119 EUR", "VAT in 119 EUR at 19%", "119 EUR without 19% VAT". What "including"
    /// asks for nobody can tell.
    fn tax(&mut self) -> Option<Got<Val>> {
        let k = find(self.w, TAXES)?;
        let before = |s: &Self| s.text[..s.w[k].0].trim_end().ends_with('%');
        if let Some(o) = find(self.w, &["without"]).filter(|o| *o < k) {
            if !before(self) {
                return None;
            }
            return Some((|| {
                let (q, p) = (self.sum(0..self.w[o].0)?, self.percent(end(self.w[o])..self.w[k].0)?);
                self.then(Val::Q(q.times(&(Num::one() + p).recip())), end(self.w[k]))
            })());
        }
        if !self.w.get(k + 1).is_some_and(|w| is(w.1, &["in"])) {
            return None;
        }
        let from = end(self.w[k + 1]);
        let (sum, share) = if before(self) {
            (from..self.text.len(), 0..self.w[k].0)
        } else {
            let a = self.w.iter().rev().find(|w| is(w.1, &["at"]) && w.0 > from)?;
            (from..a.0, end(*a)..self.text.len())
        };
        Some((|| {
            let (q, p) = (self.sum(sum)?, self.percent(share)?);
            Ok(Val::Q(q.times(&(&p / (Num::one() + &p)))))
        })())
    }

    /// What follows this word, up to the next one that begins a part of a loan or of savings.
    fn part(&self, any: &[&str], from: usize) -> Option<Range<usize>> {
        let k = from + find(&self.w[from..], any)?;
        let to = self.w[k + 1..]
            .iter()
            .find(|w| is(w.1, &["at", "over", "for", "until", "compounded"]))
            .map_or(self.text.len(), |w| w.0);
        Some(end(self.w[k])..to)
    }
    /// A time of whole months: "30 years", "18 months".
    fn months(&mut self, r: Range<usize>) -> Got<i64> {
        let q = self.amount(r, true)?;
        let n = &q.n / &unit("month")?.size;
        if q.dim != TIME || !n.is_integer() {
            return Err(Stop::Bad);
        }
        n.to_i64().filter(|n| (1..=1200).contains(n)).ok_or(Stop::Bad)
    }
    /// "loan 200000 EUR at 4% over 30 years": the same amount every month, a twelfth of the year's
    /// rate on what is left.
    fn loan(&mut self) -> Option<Got<Val>> {
        let k = find(self.w, &["loan", "mortgage"])?;
        let (rate, time) = (self.part(&["at"], k)?, self.part(&["over", "for"], k)?);
        let first = rate.start.min(time.start);
        let first = self.w.iter().rev().find(|w| end(**w) <= first)?.0;
        let named = self.past(end(self.w[k]), &["of", "a"]);
        Some((|| {
            // The amount after the word, or before it, or the word is a name in the note.
            let q = if named < first {
                self.sum(named..first)?
            } else if self.text[..self.w[k].0].contains(|c: char| c.is_ascii_digit()) {
                self.sum(0..self.w[k].0)?
            } else {
                self.sum(self.w[k].0..end(self.w[k]))?
            };
            let (i, n) = (self.percent(rate)? / int(12), self.months(time)?);
            let by = if i.is_zero() {
                ratio(1, n)
            } else {
                let i = num::float(&i);
                num::rough(i / (1. - (1. + i).powi(-(n as i32)))).ok_or(Stop::Bad)?
            };
            each(q.times(&by), unit("month")?).map(Val::Q)
        })())
    }
    /// "save 200 EUR a month for 10 years at 5%", "save 300 a month until 10000". Each amount is
    /// put away at the end of its month, and earns a twelfth of the year's rate.
    fn save(&mut self) -> Option<Got<Val>> {
        let k = find(self.w, &["save", "saving"])?;
        // "save 10% on 80 EUR": what is saved, not 10% more.
        if let Some(o) = find(&self.w[k..], &["on"]).map(|o| self.w[k + o])
            && self.text[..o.0].trim_end().ends_with('%')
        {
            return Some((|| {
                let (p, q) = (self.percent(end(self.w[k])..o.0)?, self.sum(end(o)..self.text.len())?);
                Ok(Val::Q(q.times(&p)))
            })());
        }
        let m = find(self.w, &["month", "monthly"])?;
        let first = if is(self.w[m].1, &["monthly"]) {
            m
        } else {
            m.checked_sub(1).filter(|a| is(self.w[*a].1, &["a", "per", "each", "every"]))?
        };
        let from = self.past(end(self.w[k]), &["of"]);
        let (rate, time, until) = (self.part(&["at"], m), self.part(&["for", "over"], m), self.part(&["until"], m));
        Some((|| {
            let q = self.sum(from..self.w[first].0)?;
            let i = rate.map_or(Ok(Num::zero()), |r| self.percent(r))? / int(12);
            let f = num::float(&i);
            match (time, until) {
                (Some(t), None) => {
                    let n = self.months(t)?;
                    let by = if i.is_zero() {
                        int(n)
                    } else {
                        num::rough(((1. + f).powi(n as i32) - 1.) / f).ok_or(Stop::Bad)?
                    };
                    Ok(Val::Q(q.times(&by)))
                }
                (None, Some(u)) => {
                    let goal = self.sum(u)?;
                    if goal.dim != q.dim {
                        return Err(Stop::Bad);
                    }
                    let (goal, q) = (calc::in_money(goal, q.code, self.env)?, q);
                    if !q.n.is_positive() || !goal.n.is_positive() {
                        return Err(Stop::Bad);
                    }
                    let n = goal.n / q.n;
                    // It is there with the first month that reaches it.
                    let n = if i.is_zero() {
                        n.ceil()
                    } else {
                        num::rough(((1. + num::float(&n) * f).ln() / f.ln_1p() - 1e-9).ceil()).ok_or(Stop::Bad)?
                    };
                    Ok(Val::Q(Q { asked: true, ..Q::of(n, unit("month")?) }))
                }
                _ => Err(Stop::Bad),
            }
        })())
    }
    /// "5000 EUR at 4% compounded for 10 years": once a year, or monthly if it says so.
    fn compound(&mut self) -> Option<Got<Val>> {
        let c = find(self.w, &["compounded"])?;
        let (rate, time) = (self.part(&["at"], 0)?, self.part(&["for", "over"], 0)?);
        let a = find(self.w, &["at"])?;
        let times = match self.w.get(c + 1).map(|w| w.1) {
            Some(w) if is(w, &["monthly"]) => 12,
            Some(w) if is(w, &["daily", "weekly", "quarterly"]) => return None,
            _ => 1,
        };
        Some((|| {
            let q = self.sum(0..self.w[a].0)?;
            let p = self.percent(rate)? / int(times);
            let n = self.months(time)? * times;
            if n % 12 != 0 {
                return Err(Stop::Bad);
            }
            Ok(Val::Q(q.times(&num::power(&(Num::one() + p), &int(n / 12)).ok_or(Stop::Bad)?)))
        })())
    }

    /// "250 g flour for 4, for 6".
    fn scale(&mut self) -> Option<Got<Val>> {
        let mut all = self.w.iter().filter(|w| is(w.1, &["for"])).filter_map(|w| {
            let at = end(*w) + spaces(&self.text[end(*w)..]);
            let (n, v) = count(&self.text[at..])?;
            Some((w.0, at, self.heads(at + n), v))
        });
        let (a, b) = (all.next()?, all.next()?);
        if all.next().is_some()
            || self.text[b.2..].contains(char::is_alphanumeric)
            || self.text[a.2..b.0].contains(char::is_alphanumeric)
            || a.3.is_zero()
        {
            return None;
        }
        Some((|| {
            let q = self.amount(0..a.0, true)?;
            if q.share || q.dim == TIME {
                return Err(Stop::Bad);
            }
            Ok(Val::Q(q.times(&(b.3 / a.3))))
        })())
    }
    /// "80 to 92 in %", "from 80 to 92 in %".
    fn change(&mut self) -> Option<Got<Val>> {
        let t = self.text.trim_end();
        let end_ = ["in %", "in percent", "as %"].iter().find_map(|e| {
            t.len().checked_sub(e.len()).filter(|k| t.get(*k..).is_some_and(|x| x.eq_ignore_ascii_case(e)))
        })?;
        let k = find(self.w, &["to"]).filter(|k| self.w[*k].0 < end_)?;
        let from = self.past(0, &["change", "from"]);
        Some((|| {
            let (a, b) = (self.amount(from..self.w[k].0, false)?, self.amount(end(self.w[k])..end_, false)?);
            if a.dim != b.dim || a.share || b.share || a.dim == crate::units::HEAT {
                return Err(Stop::Bad);
            }
            let b = calc::in_money(b, a.code, self.env)?;
            if a.n.is_zero() {
                return say("Nothing can be divided by 0");
            }
            Ok(Val::Q(Q { share: true, form: Some("%"), ..Q::number((b.n - &a.n) / a.n) }))
        })())
    }
    /// "born 14 May 1988", "age 14 May 1988": whole years.
    fn age(&mut self) -> Option<Got<Val>> {
        let k = self
            .w
            .iter()
            .rposition(|w| is(w.1, &["age", "born"]) && self.text[w.0..].contains(|c: char| c.is_ascii_digit()))?;
        let from = self.past(end(self.w[k]), &["of", "on", "in"]);
        let to = self.w.last().filter(|w| is(w.1, &["age"])).map_or(self.text.len(), |w| w.0);
        (from < to).then(|| {
            let Val::Day(d) = self.value(from..to, false)? else { return Err(Stop::Bad) };
            self.env.clock();
            let today = calc::today(self.env.world());
            if d.free || d.unsure || d.second.is_some() || d.n > today {
                return Err(Stop::Bad);
            }
            let ((a, am, ad), (b, bm, bd)) = (dates::date(d.n), dates::date(today));
            Ok(Val::Q(Q { asked: true, ..Q::of(int(b - a - i64::from((bm, bd) < (am, ad))), unit("year")?) }))
        })
    }
    /// "time difference Berlin Tokyo".
    fn apart(&mut self) -> Option<Got<Val>> {
        let k = find(self.w, &["difference"]).filter(|k| *k > 0 && is(self.w[*k - 1].1, &["time"]))?;
        let from = self.past(end(self.w[k]), &["between", "from", "in"]);
        let (n, a) = zones::longest(&self.text[from..])?;
        let to = self.past(from + n, &["and", "to"]);
        let to = to + self.text[to..].len() - self.text[to..].trim_start_matches(['-', '–', ',', ' ']).len();
        let (m, b) = zones::longest(&self.text[to..])?;
        if self.text[to + m..].contains(char::is_alphanumeric) {
            return None;
        }
        for (at, p) in [(from..from + n, a), (to..to + m, b)] {
            self.tokens.push(Tok { t: T::Place(p), at, gap: false });
        }
        self.env.clock();
        let at = (self.env.world().now / 1000) as i64;
        let by = zones::offset(b, at)? - zones::offset(a, at)?;
        let b = &self.text[to..to + m];
        let (h, m) = (by.abs() / 3600, by.abs() / 60 % 60);
        let long = [(h, "h"), (m, "min")]
            .iter()
            .filter(|x| x.0 > 0)
            .map(|x| format!("{} {}", x.0, x.1))
            .collect::<Vec<_>>()
            .join(" ");
        let s = if by == 0 {
            "The same time in both".into()
        } else {
            format!("{b} is {long} {}", if by > 0 { "ahead" } else { "behind" })
        };
        Some(Ok(Val::Text(s, num::plain(&ratio(by, 3600), num::How::Sum))))
    }

    /// Screens, pictures and paper, "99.9% uptime", "bmi 72 kg 178 cm".
    fn picture(&mut self) -> Option<Got<Val>> {
        let low = self.text.to_lowercase();
        let all = pieces(&low)?;
        let has = |w: &str| all.iter().any(|p| matches!(p, P::W(x) if *x == w));
        let whole = |n: &Num| num::places(&num::round(n, 0), 0);
        let ways = self.env.world().ways;
        let text = |shown: String| {
            let plain = shown.clone();
            Some(Ok(Val::Text(shown, plain)))
        };
        // Without the words that only join.
        let bare: Vec<P> = all
            .iter()
            .filter(|p| !matches!(p, P::W("at" | "of" | "the" | "what" | "is" | "for" | "on") | P::S(',' | '@' | '?')))
            .copied()
            .collect();
        let nums: Vec<Num> = bare
            .iter()
            .filter_map(|p| if let P::N(n) = p { Some(num::read(&n.replace(',', "."))) } else { None })
            .collect::<Option<_>>()?;
        for n in &nums {
            if !n.is_positive() {
                return None;
            }
        }
        for (i, _) in self
            .text
            .char_indices()
            .filter(|(i, c)| c.is_ascii_digit() && !self.text[..*i].ends_with(|c: char| c.is_ascii_digit() || c == '.'))
        {
            let n = self.text[i..].find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(self.text.len() - i);
            self.tokens.push(Tok { t: T::Num(Num::zero()), at: i..i + n, gap: false });
        }
        let px = |w: &&str| matches!(*w, "px" | "pixel" | "pixels");
        let bare: Vec<P> =
            if has("dpi") { bare } else { bare.into_iter().filter(|p| !matches!(p, P::W(w) if px(w))).collect() };
        match bare[..] {
            [P::N(_), P::S('%'), P::W("uptime"), ref time @ ..] if nums[0] <= int(100) => {
                let of = match time {
                    [] => "month",
                    [P::W("a" | "per"), P::W(t @ ("day" | "week" | "month" | "year"))] => t,
                    _ => return None,
                };
                let q = Q::of((int(100) - &nums[0]) / int(6000) * &units().named(of)?.size, unit("minute").ok()?);
                text(format!("Down {} a {of}", self.say(q).0))
            }
            [P::W("bmi"), ref rest @ ..] | [ref rest @ .., P::W("bmi")] => {
                let (mut kg, mut m) = (Num::zero(), Num::zero());
                for p in rest.chunks(2) {
                    let [P::N(n), P::W(u)] = p else { return None };
                    let u = units().named(u)?;
                    let n = num::read(&n.replace(',', "."))? * &u.size;
                    if u.dim == MASS {
                        kg += n;
                    } else if u.dim == LENGTH {
                        m += n;
                    } else {
                        return None;
                    }
                }
                if !kg.is_positive() || !m.is_positive() {
                    return None;
                }
                Some(Ok(Val::Q(Q::number(num::round(&(kg / (&m * &m)), 1)))))
            }
            [P::N(_), P::W("x"), P::N(_), P::W("aspect"), P::W("ratio")]
            | [P::N(_), P::W("x"), P::N(_), P::W("ratio")]
            | [P::W("aspect"), P::W("ratio"), P::N(_), P::W("x"), P::N(_)] => {
                if !nums.iter().all(Num::is_integer) {
                    return None;
                }
                let r = &nums[0] / &nums[1];
                // Screens of 8:5 are called 16:10.
                let k = if r == ratio(8, 5) { 2 } else { 1 };
                let own = format!("{}:{}", r.numer() * k, r.denom() * k);
                let near = [(16, 9), (16, 10), (4, 3), (3, 2), (21, 9)].iter().find(|(a, b)| {
                    let k = num::float(&(&r / ratio(*a, *b)));
                    k != 1. && (k - 1.).abs() < 0.02
                });
                text(match near {
                    Some((a, b)) if own.len() > 5 => format!("{own}, about {a}:{b}"),
                    _ => own,
                })
            }
            [P::N(_), P::W("x"), P::N(_), P::W("megapixels" | "megapixel" | "mp")]
            | [P::N(_), P::W("x"), P::N(_), P::W("in"), P::W("megapixels" | "megapixel" | "mp")] => {
                let n = &nums[0] * &nums[1] / int(1_000_000);
                Some(Ok(Val::Text(format!("{} MP", ways.pointed(&num::short(&n, 2))), num::short(&n, 2))))
            }
            [P::N(_), P::S(':'), P::N(_), P::N(_), P::W(side @ ("wide" | "high" | "tall"))] => {
                let r = &nums[1] / &nums[0];
                Some(Ok(Val::Q(Q::number(if side == "wide" { &nums[2] * r } else { &nums[2] / r }))))
            }
            [P::N(_), P::W("x"), P::N(_), P::N(_), P::W("inch" | "inches" | "in") | P::S('"' | '″'), ref rest @ ..]
                if matches!(rest, [P::W("ppi" | "dpi")] | [P::W("in"), P::W("ppi" | "dpi")]) =>
            {
                let n =
                    num::rough(num::float(&(&nums[0] * &nums[0] + &nums[1] * &nums[1])).sqrt() / num::float(&nums[2]))?;
                Some(Ok(Val::Text(format!("{} ppi", ways.pointed(&num::short(&n, 1))), num::short(&n, 2))))
            }
            [P::W(paper), ref rest @ ..] if let Some((w, h, rest)) = sheet(paper, rest) => {
                let [P::N(_), P::W("dpi")] = rest else { return None };
                let dpi = nums.last()? / ratio(254, 10);
                text(format!("{} × {} px", whole(&(w * &dpi)), whole(&(h * dpi))))
            }
            [ref size @ .., P::N(_), P::W("dpi")] | [ref size @ .., P::N(_), P::W("dpi"), P::W("in"), P::W(_)] => {
                let to = if let [.., P::W("dpi"), P::W("in"), P::W(u)] = bare[..] {
                    Some(units().named(u).filter(|u| u.dim == LENGTH)?)
                } else {
                    None
                };
                let (sides, u) = match size {
                    [P::N(_), P::W(u)] => (1, u),
                    [P::N(_), P::W("x"), P::N(_), P::W(u)] => (2, u),
                    _ => return None,
                };
                let dpi = &nums[sides];
                let sides = &nums[..sides];
                if px(u) {
                    let to = to.or_else(|| units().named(if ways.imperial { "inch" } else { "cm" }))?;
                    let long = |n: &Num| n / dpi * ratio(254, 10000);
                    if let [n] = sides {
                        return Some(Ok(Val::Q(Q { asked: true, ..Q::of(long(n) / &to.size, to) })));
                    }
                    let of = |n: &Num| ways.pointed(&num::short(&(long(n) / &to.size), 2));
                    return text(format!("{} × {} {}", of(&sides[0]), of(&sides[1]), to.many));
                }
                let u = units().named(u).filter(|u| u.dim == LENGTH)?;
                if to.is_some() {
                    return None;
                }
                let dots = sides.iter().map(|n| whole(&(n * &u.size / ratio(254, 10000) * dpi))).collect::<Vec<_>>();
                Some(Ok(Val::Text(format!("{} px", dots.join(" × ")), dots.join(" x "))))
            }
            _ => None,
        }
    }
}

fn unit(name: &str) -> Got<U> {
    units().named(name).ok_or(Stop::Bad)
}
/// So much for each of `u`: "954.83 EUR/month".
fn each(q: Q, u: U) -> Got<Q> {
    let a = q
        .unit
        .filter(|u| u.b.is_none())
        .map(|u| u.a)
        .or_else(|| q.code.and_then(|c| units().named(c)))
        .unwrap_or_else(once);
    let mut dim = q.dim;
    dim[1] -= 1;
    Ok(Q { n: q.n / &u.size, dim, unit: Some(Shown { a, b: Some(u) }), ..q })
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum P<'a> {
    N(&'a str),
    W(&'a str),
    S(char),
}
/// Numbers, words and signs, however close they stand: "1920x1080".
fn pieces(s: &str) -> Option<Vec<P<'_>>> {
    let mut out = vec![];
    let mut at = 0;
    while let Some(c) = s[at..].chars().next() {
        let run = |f: &dyn Fn(char) -> bool| s[at..].find(|c: char| !f(c)).unwrap_or(s.len() - at);
        if c.is_whitespace() {
            at += c.len_utf8();
            continue;
        }
        if c.is_ascii_digit() {
            let mut n = s[at..at + run(&|c| c.is_ascii_digit() || c == '.')].trim_end_matches('.').len();
            // "99,9" and "1,78" are one number.
            if let Some(r) = s[at + n..].strip_prefix(',') {
                let k = r.bytes().take_while(u8::is_ascii_digit).count();
                if k == 1 || k == 2 {
                    n += 1 + k;
                }
            }
            out.push(P::N(&s[at..at + n]));
            at += n;
        } else if c == '×' {
            out.push(P::W("x"));
            at += c.len_utf8();
        } else if c.is_alphabetic() {
            let n = run(&|c: char| c.is_alphabetic());
            out.push(P::W(&s[at..at + n]));
            at += n;
        } else {
            out.push(P::S(c));
            at += c.len_utf8();
        }
        if out.len() > 16 {
            return None;
        }
    }
    Some(out)
}
/// A sheet of paper in millimetres, and what stands after it.
fn sheet<'a, 'b>(name: &str, rest: &'b [P<'a>]) -> Option<(Num, Num, &'b [P<'a>])> {
    let (w, h, k) = match (name, rest.first()) {
        ("letter", _) => (2159, 2794, 0),
        ("legal", _) => (2159, 3556, 0),
        ("a", Some(P::N(n))) => {
            let (w, h) =
                *[(8410, 11890), (5940, 8410), (4200, 5940), (2970, 4200), (2100, 2970), (1480, 2100), (1050, 1480)]
                    .get(n.parse::<usize>().ok()?)?;
            (w, h, 1)
        }
        _ => return None,
    };
    Some((ratio(w, 10), ratio(h, 10), &rest[k..]))
}
/// "10.0.0.0/22": how many addresses can be given out, and the last one.
fn network(text: &str) -> Option<Val> {
    let t = text.trim();
    if !t.as_bytes().first()?.is_ascii_digit() {
        return None;
    }
    let (ip, rest) = t.split_once('/')?;
    let ip: std::net::Ipv4Addr = ip.trim().parse().ok()?;
    let (n, more) = rest.split_at(rest.bytes().take_while(u8::is_ascii_digit).count());
    let n: u32 = n.parse().ok().filter(|n| *n <= 32)?;
    if !is(more.trim(), &["", "hosts", "addresses", "range"]) {
        return None;
    }
    let mask = u32::MAX.checked_shl(32 - n).unwrap_or(0);
    let (a, b) = (u32::from(ip) & mask, u32::from(ip) | !mask);
    let all = u64::from(b - a) + 1;
    // The first and the last are the network's own, but not in a pair or alone.
    let (hosts, last) = if n < 31 { (all - 2, b - 1) } else { (all, b) };
    Some(Val::Text(
        format!("{hosts} {}, up to {}", if hosts == 1 { "host" } else { "hosts" }, std::net::Ipv4Addr::from(last)),
        hosts.to_string(),
    ))
}
