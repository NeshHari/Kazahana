//! Works out the lines that have to be, each after those it uses, and writes their answers down. It
//! also sees whether the time, the rates or other notes have changed.
use super::{
    ABOVE, ANS, BELOW, BLANK, BOUND, BUSY, CLOCK, DIRTY, NOW, OTHER, QUEUED, RATES, Reader, TABLE, VALUED,
    book::{Book, Mode, Others, Part, lock},
    hash,
    here::together,
    lines::{clock_body, kind},
    trimmed,
};
use crate::{
    Answer, Clock, Kind, Span, Style, World,
    calc::{self, Got, Look, Stop, Val},
    marks, num, say as write, timers, tok,
    units::NONE,
};
use std::{cmp::Reverse, sync::Arc};

impl Reader {
    /// Queues what depends on the minute, the exchange rates or another note, if those changed.
    pub(super) fn weather(&mut self, world: &World) {
        let mut what = 0;
        if (world.now / 60000, world.offset) != (self.minute, self.offset) {
            what |= NOW;
        }
        let rates = world.rates.iter().fold(world.rates.len() as u64, |h, (k, v)| h ^ hash((k, v.to_bits())));
        if rates != self.rates {
            what |= RATES;
        }
        (self.minute, self.offset, self.rates) = (world.now / 60000, world.offset, rates);
        if !self.inner {
            let mut o = lock(&self.others);
            if !o.texts.is_empty() && (what != 0 || o.texts.iter().any(|(t, h)| hash((world.other)(t)) != *h)) {
                *o = Others::default();
                what |= OTHER;
            }
        }
        if what == 0 {
            return;
        }
        let all: Vec<usize> = (0..self.book.len()).filter(|p| self.book.flags[*p] & what != 0).collect();
        for p in &all {
            self.wait(*p);
        }
        self.rows = all.into_iter().filter(|p| self.book.flags[*p] & TABLE != 0).collect();
    }

    /// Works out what is queued, from the top down.
    pub(super) fn settle(&mut self, text: &str, world: &World) {
        let rows = std::mem::take(&mut self.rows);
        if !rows.is_empty() {
            for p in &rows {
                self.last.lines[*p].cells = None;
                self.touched.push(*p);
            }
            self.touched.sort_unstable();
            self.tables(text, &rows, world);
        }
        while let Some(Reverse(p)) = self.queue.pop() {
            self.book.flags[p] &= !QUEUED;
            if self.book.sum(p).is_none() {
                continue;
            }
            let deep =
                self.book.below > 0 || matches!(self.solve(text, p, true, world), Err(Stop::Need(_) | Stop::Circle));
            // It may depend on a line further down: takes the slow way.
            if deep || self.queue.peek().is_some_and(|q| q.0 <= p) {
                self.queue.push(Reverse(p));
                self.slow(text, world);
                return;
            }
        }
    }
    /// Marks everything that depends on what is queued, then works it out as it is needed.
    fn slow(&mut self, text: &str, world: &World) {
        self.above_from = usize::MAX;
        let mut todo: Vec<usize> = self.queue.drain().map(|q| q.0).collect();
        for p in &todo {
            self.book.flags[*p] = self.book.flags[*p] & !QUEUED | DIRTY;
        }
        while let Some(p) = todo.pop() {
            let mut all = vec![];
            self.hang(p, true, true, &mut all);
            self.above_from = self.above_from.min(p);
            for q in all {
                if self.book.flags[q] & DIRTY == 0 && self.book.sum(q).is_some() {
                    self.book.flags[q] |= DIRTY;
                    todo.push(q);
                }
            }
        }
        self.work_down(text, world, None);
    }
    /// From the top, or `only` one line with what it needs.
    pub(super) fn work_down(&mut self, text: &str, world: &World, only: Option<usize>) {
        self.hush = true;
        for top in only.map_or(0..self.book.len(), |p| p..p + 1) {
            if self.book.flags[top] & DIRTY == 0 {
                continue;
            }
            self.book.clean = if only.is_some() { 0 } else { top };
            let mut stack = vec![top];
            while let Some(&p) = stack.last() {
                self.book.flags[p] |= BUSY;
                match self.solve(text, p, false, world) {
                    Err(Stop::Need(id)) => {
                        stack.push(self.book.at(id));
                        continue;
                    }
                    Err(Stop::Circle) if self.circle.is_some() => {
                        let from =
                            self.circle.and_then(|c| stack.iter().position(|q| *q == c)).unwrap_or(stack.len() - 1);
                        for q in stack.drain(from..) {
                            self.keep(text, q, Err(Stop::Circle), None, vec![], false);
                            self.book.flags[q] &= !(DIRTY | BUSY);
                        }
                        continue;
                    }
                    _ => {}
                }
                self.book.flags[p] &= !(DIRTY | BUSY);
                stack.pop();
            }
        }
        self.book.clean = 0;
        self.hush = false;
        // Everything that was queued has been worked out here.
        while let Some(Reverse(p)) = self.queue.pop() {
            if p < self.book.len() {
                self.book.flags[p] &= !QUEUED;
            }
        }
    }

    /// Works out one line. `down`: going from the top down, when nothing below may be used.
    fn solve(&mut self, text: &str, p: usize, down: bool, world: &World) -> Got<()> {
        let id = self.book.ids[p] as usize;
        let Some(s) = self.book.recs[id].sum.as_deref() else { return Ok(()) };
        let line = &text[self.last.lines[p].at.clone()];
        let (mode, body, label) = (s.mode, s.body.clone(), s.label.is_some());
        let math = self.last.kind == Kind::Math;
        let said = line.get(body.clone()).unwrap_or("");
        let mut env = self.here(p, &self.last.lines, world);
        env.down = down;
        let mut look = Look { tokens: vec![], got: Err(Stop::Bad) };
        let mut from = body.start;
        // "+ 5" goes on from the line before; in a list "- 5" is an item.
        let start = line.len() - line.trim_start().len();
        if !label && math && calc::goes_on(&line[start..]) && start < body.end {
            look = calc::strict(&line[start..body.end], true, &mut env);
            from = start;
        }
        if look.got == Err(Stop::Bad) {
            look = calc::strict(said, false, &mut env);
            from = body.start;
        }
        let mut firm = true;
        if look.got == Err(Stop::Bad) {
            look = calc::loose(said, &mut env);
            firm = false;
        }
        if mode != Mode::Ask && matches!(&look.got, Ok(o) if o.shy) {
            look = Look { tokens: vec![], got: Err(Stop::Bad) };
        }
        let (looked, uses, asked, mut flags, circle) = (env.looked, env.uses, env.asked, env.flags, env.circle);
        self.circle = circle;
        // What it used is recorded even if it has to wait, so that a change there finds it.
        if flags & BOUND != 0 && flags & ABOVE == 0 {
            flags &= !BOUND;
        }
        self.link(p, looked, uses, asked, flags);
        if let Err(e @ (Stop::Need(_) | Stop::Circle)) = &look.got
            && (matches!(e, Stop::Need(_)) || self.circle.is_some())
        {
            return Err(e.clone());
        }
        let mut spans = vec![];
        let shown = match &look.got {
            Ok(o) => {
                tok::spans(&look.tokens, from, &mut spans);
                // An amount in another currency is turned into the user's own; other units stay as
                // they are.
                let turn = matches!(&o.val, calc::Val::Q(q) if q.code.is_some() && world.ways.money.is_some_and(|m| q.code != Some(m)));
                // Among words that are not understood a single amount is no answer: "100 € nach USD =".
                (mode == Mode::Ask && firm || mode != Mode::Quiet && (o.worked || o.bare && turn))
                    .then(|| write::result(o, turn, world).answer())
            }
            Err(Stop::Say(why)) if firm || mode == Mode::Ask || why.ends_with("not known here") => {
                tok::spans(&look.tokens, from, &mut spans);
                (mode != Mode::Quiet).then(|| write::wrong(why.clone()).answer())
            }
            _ => None,
        };
        // "flights + hotel" adds nothing to a total: its parts are counted where they stand.
        let own = !look.tokens.iter().any(|t| matches!(t.t, tok::T::Name(_) | tok::T::Line(_)))
            || look.tokens.iter().any(|t| matches!(t.t, tok::T::Num(_)));
        let val = look.got.map(|o| o.val);
        // "Note: call at 5" makes 5 a name's value, but not an amount.
        let own = own && (firm || mode != Mode::Quiet || !matches!(&val, Ok(Val::Q(q)) if q.dim == NONE));
        self.keep(text, p, val, shown, spans, own);
        Ok(())
    }

    /// Records what a line has used.
    fn link(&mut self, p: usize, looked: Vec<Arc<str>>, uses: Vec<Arc<str>>, lines: Vec<usize>, flags: u16) {
        const ASKED: u16 = ANS | ABOVE | NOW | RATES | OTHER | BELOW;
        let id = self.book.ids[p];
        let was = self.book.flags[p];
        self.book.below = self.book.below + usize::from(flags & BELOW != 0) - usize::from(was & BELOW != 0);
        let bound = if flags & ABOVE != 0 || was & ABOVE != 0 { BOUND } else { 0 };
        self.book.flags[p] = was & !(ASKED | bound) | flags & (ASKED | bound);
        if (was ^ self.book.flags[p]) & BOUND != 0 {
            self.follow(p, true, true);
        }
        let Some(mut s) = self.book.recs[id as usize].sum.take() else { return };
        if s.looked != looked || s.uses != uses || s.lines != lines {
            self.book.unlink(id, &mut s);
            for w in &looked {
                Book::into(&self.book.pos, self.book.looked.entry(w.clone()).or_default(), id);
            }
            for w in &uses {
                Book::into(&self.book.pos, self.book.uses.entry(w.clone()).or_default(), id);
            }
            for n in &lines {
                Book::into(&self.book.pos, self.book.by_line.entry(*n).or_default(), id);
            }
            (s.looked, s.uses, s.lines) = (looked, uses, lines);
        }
        self.book.recs[id as usize].sum = Some(s);
    }

    /// Sets the value of a line, and queues the lines that depend on it if it changed. `own`: it
    /// holds an amount of its own, not only those of other lines.
    fn keep(&mut self, text: &str, p: usize, val: Got<Val>, answer: Option<Answer>, more: Vec<Span>, own: bool) {
        let id = self.book.ids[p] as usize;
        let above = self.book.flags[p] & ABOVE != 0;
        let part = match &val {
            // A line that adds up others would count twice, and "19%" alone is not an amount.
            Ok(Val::Q(q)) if !above && own && !q.share => {
                let n = &q.n - calc::nought(q);
                Some(Part { key: (q.dim, q.code.unwrap_or("")), n: num::fixed(&n), unit: q.unit, code: q.code })
            }
            _ => None,
        };
        let circle = val == Err(Stop::Circle);
        let Some(s) = self.book.recs[id].sum.as_deref_mut() else { return };
        // A total in the same circle has to be worked out again too.
        let (new, parts) = (s.val != val, s.part != part || circle != (s.val == Err(Stop::Circle)));
        let label = s.label.as_ref().map(|l| l.1.clone());
        let quiet = s.mode == Mode::Quiet;
        let firm = val.is_ok();
        let f = &mut self.book.flags[p];
        *f = if firm { *f | VALUED } else { *f & !VALUED };
        (s.val, s.part) = (val, part);
        if parts {
            self.book.stale(p);
        }
        if new || parts {
            self.follow(p, true, parts);
        }
        let line = &text[self.last.lines[p].at.clone()];
        // A star between two numbers is a sign, so its Markdown marks go.
        let worked = !more.is_empty();
        let m = marks::read(line, !worked);
        let l = &mut self.last.lines[p];
        l.spans = m.spans;
        // In "- 5" that goes on from the line before, the "-" is a sign and not a bullet.
        if let Some(first) = more.first().map(|s| s.at.start) {
            l.spans.retain(|s| s.style != Style::Mark || s.at.start != first);
        }
        if worked {
            if let Some(at) = label
                && !quiet
            {
                l.spans.push(Span { at, style: Style::Name });
            }
            l.spans.extend(more);
            l.spans.sort_by(|a, b| a.at.start.cmp(&b.at.start).then(b.at.end.cmp(&a.at.end)));
        }
        l.answer = if circle { Some(write::wrong("This goes round in a circle".into()).answer()) } else { answer };
        self.touched.push(p);
    }

    pub(super) fn finish(&mut self, text: &str, world: &World) {
        let n = self.book.len();
        let lines = std::mem::take(&mut self.last.lines);
        let kind = self.last.kind.clone();
        let all = self.book.over(0..n, &lines);
        self.last.foot = match kind {
            Kind::Sum | Kind::Average => (!all.parts.is_empty()).then(|| {
                let mut env = self.here(n, &lines, world);
                match together(&all, if kind == Kind::Sum { "total" } else { "average" }, &mut env) {
                    Ok(q) => write::foot(&q, world),
                    Err(Stop::Say(why)) => write::wrong(why).answer(),
                    Err(_) => write::count(0, world),
                }
            }),
            Kind::Count => Some(write::count(all.items as usize, world)),
            _ => (all.ticks > 0).then(|| Answer {
                shown: format!("{} of {}", all.ticked, all.ticks),
                plain: all.ticked.to_string(),
                good: true,
            }),
        };
        self.last.clocks.clear();
        if self.book.clocks > 0 {
            for p in (0..n).filter(|p| self.book.flags[*p] & CLOCK != 0) {
                if let Some((name, what)) =
                    timers::read(clock_body(&text[lines[p].at.clone()]), kind != Kind::Timer, world)
                {
                    self.last.clocks.push(Clock { at: lines[p].at.clone(), name, what });
                }
            }
        }
        self.last.title = None;
        let first = if self.head {
            let at = &lines[0].at;
            let rest = self::kind(&text[at.clone()], world).map_or(at.end, |k| at.start + k.2);
            if text[rest..at.end].trim().is_empty() {
                1
            } else {
                self.last.title = Some(trimmed(text, rest..at.end));
                n
            }
        } else {
            0
        };
        if let Some(p) = (first..n).find(|p| self.book.flags[*p] & BLANK == 0) {
            let l = &text[lines[p].at.clone()];
            let from = if self.book.flows[p] == 0 {
                let m = marks::read(marks::upto(l, 400), false);
                if m.body < l.len() { m.body } else { 0 }
            } else {
                0
            };
            self.last.title = Some(trimmed(text, lines[p].at.start + from..lines[p].at.end));
        }
        self.last.lines = lines;
        self.touched.sort_unstable();
        self.touched.dedup();
        self.last.fresh.clear();
        for &p in &self.touched {
            match self.last.fresh.last_mut() {
                Some(r) if r.end == p => r.end += 1,
                _ => self.last.fresh.push(p..p + 1),
            }
        }
    }
}
