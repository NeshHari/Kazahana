//! What a sum can ask for from its place in the note: names, the value before it, other lines, all
//! lines above it, and values in other notes.
use super::{
    ABOVE, ANS, BELOW, BOUND, BUSY, DIRTY, NOW, OTHER, RATES, Reader, VALUED,
    book::{All, Book, Shared, lock},
    first_word, hash,
    lines::{clock_body, label},
    lower,
};
use crate::{
    Kind, Line, World,
    calc::{self, Around, Got, Q, Stop, Val, say},
    num::{self, int},
    tok::{self, Names},
    units::{MONEY, NONE, letter, small},
};
use std::{ops::Range, sync::Arc};

/// All parts as one: only the money if there is any, else everything.
pub(super) fn together(all: &All, what: &str, env: &mut dyn Around) -> Got<Q> {
    let money = all.parts.iter().any(|p| p.0.key.0 == MONEY);
    let (mut sum, mut n): (Option<Q>, u32) = (None, 0);
    // Different currencies are added up in the user's own.
    let first = all.parts.iter().find_map(|p| p.0.code);
    let own = env.world().ways.money.filter(|_| all.parts.iter().any(|p| p.0.code.is_some() && p.0.code != first));
    for (p, k) in &all.parts {
        let dim = p.key.0;
        if money && dim != MONEY && dim != NONE {
            continue;
        }
        let q = Q { n: num::unfixed(&p.n), dim, unit: p.unit, code: p.code, share: false, form: None, asked: false };
        let q = calc::in_money(q, own, env)?;
        n += k;
        sum = Some(match sum {
            None => q,
            Some(s) if s.dim != q.dim => return say(calc::differ(&s, &q)),
            Some(s) => {
                let q = calc::in_money(q, s.code, env)?;
                Q { n: s.n + q.n, ..s }
            }
        });
    }
    let q = sum.unwrap_or_else(|| Q::number(int(0)));
    let q = if what == "average" && n > 0 { Q { n: q.n / int(n.into()), ..q } } else { q };
    let zero = calc::nought(&q);
    num::tame(q.n.clone() + zero).map_or_else(|| say("That is too large a number"), |n| Ok(Q { n, ..q }))
}

/// The note as one of its lines sees it.
pub(super) struct Here<'a> {
    pub(super) book: &'a Book,
    pub(super) lines: &'a [Line],
    pub(super) world: &'a World<'a>,
    pub(super) others: &'a Shared,
    pub(super) p: usize,
    /// Values from below cannot be used yet: they may need this line.
    pub(super) down: bool,
    pub(super) looked: Vec<Arc<str>>,
    pub(super) uses: Vec<Arc<str>>,
    pub(super) asked: Vec<usize>,
    pub(super) flags: u16,
    /// The line at which a circle closed.
    pub(super) circle: Option<usize>,
}
impl Here<'_> {
    fn value(&mut self, q: usize, name: &str) -> Got<Val> {
        if q == self.p {
            self.circle = Some(q);
            self.flags |= BELOW;
            return Err(Stop::Circle);
        }
        if q > self.p {
            self.flags |= BELOW;
            if self.down {
                return Err(Stop::Need(self.book.ids[q]));
            }
        }
        let f = self.book.flags[q];
        if f & BUSY != 0 {
            self.circle = Some(q);
            return Err(Stop::Circle);
        }
        if f & DIRTY != 0 {
            return Err(Stop::Need(self.book.ids[q]));
        }
        match self.book.sum(q).map(|s| &s.val) {
            Some(Ok(v)) => Ok(v.clone()),
            Some(Err(Stop::Circle)) => Err(Stop::Circle),
            _ => say(format!("{name} has no value")),
        }
    }
    /// Makes sure that everything in `r` is worked out before it is added up.
    fn ready(&mut self, r: Range<usize>) -> Got<()> {
        if self.down {
            return Ok(());
        }
        let from = r.start.max(self.book.clean);
        for q in from..r.end {
            let f = self.book.flags[q];
            if f & BUSY != 0 {
                self.circle = Some(q);
                return Err(Stop::Circle);
            }
            if f & DIRTY != 0 {
                return Err(Stop::Need(self.book.ids[q]));
            }
        }
        Ok(())
    }
}
impl Names for Here<'_> {
    fn known(&mut self, text: &str) -> Option<(usize, Arc<str>)> {
        let word = first_word(text);
        let key = lower(word);
        if !self.looked.iter().any(|l| **l == *key) {
            self.looked.push(
                self.book.looked.get_key_value(key.as_str()).map_or_else(|| key.as_str().into(), |k| k.0.clone()),
            );
        }
        self.book.firsts.get(key.as_str())?;
        let mut name = key;
        let mut at = word.len();
        let mut found = self.book.defs.get_key_value(name.as_str()).map(|k| (at, k.0.clone()));
        for _ in 0..5 {
            let rest = &text[at..];
            let space = rest.len() - rest.trim_start_matches(' ').len();
            let join = if space > 0 {
                space
            } else {
                rest.chars().next().filter(|c| matches!(c, '-' | '\'' | '.' | '&' | '’')).map_or(0, char::len_utf8)
            };
            let next = first_word(&rest[join..]);
            if join == 0 || next.is_empty() || name.len() > 60 {
                break;
            }
            if space > 0 {
                name.push(' ');
            } else {
                name.push_str(&rest[..join]);
            }
            name.extend(next.chars().map(small));
            at += join + next.len();
            if let Some(k) = self.book.defs.get_key_value(name.as_str()) {
                found = Some((at, k.0.clone()));
            }
        }
        found
    }
    fn inside(&mut self, title: &str, text: &str) -> Option<(usize, String)> {
        self.flags |= OTHER;
        name_in(title, text, self.world)
    }
}
impl Around for Here<'_> {
    fn world(&self) -> &World<'_> {
        self.world
    }
    fn rates(&mut self) {
        self.flags |= RATES;
    }
    fn clock(&mut self) {
        self.flags |= NOW;
    }
    fn name(&mut self, name: &str) -> Got<Val> {
        if !self.uses.iter().any(|u| **u == *name) {
            self.uses.push(self.book.defs.get_key_value(name).map_or_else(|| name.into(), |k| k.0.clone()));
        }
        let q = self.book.means(name, self.p).unwrap_or(self.p);
        self.value(q, name)
    }
    fn before(&mut self) -> Got<Val> {
        self.flags |= ANS;
        for q in (0..self.p).rev() {
            let f = self.book.flags[q];
            if !self.down && f & BUSY != 0 {
                self.circle = Some(q);
                return Err(Stop::Circle);
            }
            if !self.down && f & DIRTY != 0 {
                return Err(Stop::Need(self.book.ids[q]));
            }
            if f & VALUED != 0 {
                return self.value(q, "That");
            }
        }
        Err(Stop::Bad)
    }
    fn line(&mut self, n: usize) -> Got<Val> {
        if !self.asked.contains(&n) {
            self.asked.push(n);
        }
        if n == 0 || n > self.book.len() {
            return say(format!("There is no line {n}"));
        }
        self.value(n - 1, &format!("Line {n}"))
    }
    fn lines(&mut self, what: &'static str) -> Got<Val> {
        self.flags |= ABOVE;
        let mut from = 0;
        if what == "subtotal" {
            self.flags |= BOUND;
            from = (0..self.p).rev().find(|q| self.book.flags[*q] & BOUND != 0).map_or(0, |q| q + 1);
            // A line that is not worked out yet could be a subtotal too.
            if !self.down {
                self.ready(0..self.p)?;
            }
        }
        self.ready(from..self.p)?;
        let all = if from > 0 { self.book.over(from..self.p, self.lines) } else { self.book.above(self.p, self.lines) };
        if what == "count" {
            return Ok(Val::Q(Q::number(int(all.parts.iter().map(|p| i64::from(p.1)).sum()))));
        }
        // No line above has an amount of its own: 0 would look like one.
        if all.parts.is_empty() {
            return Err(Stop::Bad);
        }
        together(&all, what, self).map(Val::Q)
    }
    fn note(&mut self, title: &str, name: &str) -> Got<Val> {
        self.flags |= OTHER;
        ask(self.others, title, name, self.world)
    }
}

/// A value of another note. Only the line that is asked for and what it needs are worked out: two
/// notes may refer to each other, as long as no value depends on itself.
fn ask(others: &Shared, title: &str, name: &str, w: &World) -> Got<Val> {
    let name = name.replace('_', " ");
    let note = title.to_string();
    let key = (note.clone(), name.clone());
    let deep = {
        let o = lock(others);
        match o.known.get(&key) {
            Some(Some(v)) => return v.clone(),
            Some(None) => return Err(Stop::Circle),
            None => {}
        }
        o.known.values().filter(|k| k.is_none()).count()
    };
    let text = (w.other)(title);
    lock(others).texts.insert(title.into(), hash(&text));
    let Some(text) = text else { return say(format!("There is no note called {title}")) };
    if deep > 16 {
        return say("Too many notes refer to each other");
    }
    lock(others).known.insert(key.clone(), None);
    let mut r = Reader { others: others.clone(), inner: true, ..Reader::default() };
    r.lay(&text, w);
    // A note that refers to no other is worked out once for all its names.
    if !text.contains("[[") {
        r.work_down(&text, w, None);
        let mut o = lock(others);
        for (n, list) in &r.book.defs {
            if let Some(s) = list.last().and_then(|id| r.book.sum(r.book.at(*id))) {
                o.known.insert((note.clone(), n.to_string()), Some(named_value(&s.val, n, title)));
            }
        }
    }
    let line = r.book.defs.get(name.as_str()).and_then(|l| l.last()).map(|id| r.book.at(*id));
    let val = if let (Some(p), false) = (line, name.is_empty()) {
        r.work_down(&text, w, Some(p));
        r.book.sum(p).map_or(Err(Stop::Bad), |s| named_value(&s.val, &name, title))
    } else if name.is_empty() || name == "total" {
        r.work_down(&text, w, None);
        let all = r.book.over(0..r.book.len(), &r.last.lines);
        let what = if r.last.kind == Kind::Average { "average" } else { "total" };
        let circle = (0..r.book.len()).any(|p| r.book.sum(p).is_some_and(|s| s.val == Err(Stop::Circle)));
        if circle { Err(Stop::Circle) } else { together(&all, what, &mut r.here(0, &r.last.lines, w)).map(Val::Q) }
    } else {
        say(format!("There is no {name} in {title}"))
    };
    lock(others).known.insert(key, Some(val.clone()));
    val
}
/// The longest name of that note which `text` begins with, for "[[Trip]] train ride".
pub fn name_in(title: &str, text: &str, w: &World) -> Option<(usize, String)> {
    if tok::begins(text, "total") {
        return Some((5, "total".into()));
    }
    let note = (w.other)(title)?;
    note.lines()
        .filter_map(|l| label(l, l.len() - clock_body(l).len().min(l.len())..l.len()))
        .filter_map(|(n, ..)| {
            // The name is kept in small letters, which may be shorter than those in the text.
            let mut rest = text.chars();
            n.chars().all(|c| rest.next().map(small) == Some(c)).then_some(())?;
            let rest = rest.as_str();
            (!rest.starts_with(|c: char| letter(c) || c == '_')).then(|| (text.len() - rest.len(), n.to_string()))
        })
        .max()
}
fn named_value(v: &Got<Val>, name: &str, title: &str) -> Got<Val> {
    match v {
        Ok(v) => Ok(v.clone()),
        Err(Stop::Circle) => Err(Stop::Circle),
        Err(_) => say(format!("{name} has no value in {title}")),
    }
}
/// The same for a line outside of any note.
pub fn value_in(title: &str, name: &str, w: &World) -> Got<Val> {
    ask(&Shared::default(), title, name, w)
}
