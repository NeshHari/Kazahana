//! What each act does. Every act works out its changes from the text as it is, applies them at
//! once, and says where the carets are afterwards.
//!
//! This file passes each act on, moves the carets and applies changes. What is written, deleted and
//! moved is in `acts/`.
mod lines;
mod write;

use crate::{
    Act, Caret, Ink, Seen, To,
    list::{self, Count, item, width},
    text::Change,
    walk::*,
};
use std::ops::Range;

/// What one caret does: the text it replaces, and where the caret ends up in the new text.
pub(crate) struct Part {
    at: Range<usize>,
    with: String,
    caret: (usize, usize),
}
impl Part {
    pub fn new(at: Range<usize>, with: String) -> Part {
        let n = with.len();
        Part { at, with, caret: (n, n) }
    }
}
fn wide(t: &str, line: usize) -> usize {
    width(&t[line..line + list::indent(t, line)])
}

impl Ink {
    pub(crate) fn run(&mut self, act: Act, seen: &dyn Seen) {
        match act {
            Act::Write(s) => self.write(s),
            Act::Enter => self.enter(),
            Act::Paste(s) => self.paste(&s),
            Act::Erase(to) => self.erase(to, seen),
            Act::Go { to, select } => self.go(to, select, seen),
            Act::Put { at, select } => {
                let c = self.leading();
                self.carets = vec![if select { Caret { at, from: c.from } } else { Caret::here(at) }];
            }
            Act::AddCaret(at) => {
                self.carets.push(Caret::here(at));
                self.lead = self.carets.len() - 1;
            }
            Act::AddLine(to) => self.add_line(to, seen),
            Act::NextSame => self.next_same(),
            Act::AllSame => self.all_same(),
            Act::OneCaret => {
                let c = self.leading();
                self.carets = vec![if self.carets.len() == 1 { Caret::here(c.at) } else { c }];
            }
            Act::All => self.carets = vec![Caret::over(0..self.text().len())],
            Act::Word(at) => {
                let t = self.text();
                self.carets = vec![Caret::over(word_at(t, snug(t, at)))];
            }
            Act::Line(at) => {
                let t = self.text();
                let at = snug(t, at);
                self.carets = vec![Caret::over(line_start(t, at)..line_after(t, at))];
            }
            Act::LinesUp => self.move_lines(true),
            Act::LinesDown => self.move_lines(false),
            Act::Carry { line, to, wide } => self.carry(line, to, wide),
            Act::Double => self.double(),
            Act::In => self.set_lines_in(),
            Act::Out => self.set_lines_out(),
            Act::Tick => self.tick(),
            Act::Around(mark) => self.around(mark),
            Act::Back | Act::Again | Act::Earlier | Act::Later => {}
        }
    }

    /// Does what every caret wants. Where two want to delete the same text, it is deleted once.
    pub(crate) fn parts(&mut self, mut parts: Vec<Part>) {
        // A later caret may reach back over those before it.
        for n in (1..parts.len()).rev() {
            parts[n - 1].at.start = parts[n - 1].at.start.min(parts[n].at.start);
        }
        let mut turn: Vec<Change> = Vec::with_capacity(parts.len());
        let mut carets = Vec::with_capacity(parts.len());
        let t = self.text();
        let mut by = 0isize;
        for p in parts {
            match turn.last_mut() {
                Some(l) if p.at.start < l.at + l.old.len() => {
                    let end = l.at + l.old.len();
                    if p.at.end > end {
                        l.old.push_str(&t[end..p.at.end]);
                        by -= (p.at.end - end) as isize;
                    }
                    l.new.push_str(&p.with);
                    by += p.with.len() as isize;
                    let start = (l.at + l.old.len()) as isize + by - p.with.len() as isize;
                    carets.push(Caret { at: start as usize + p.caret.0, from: start as usize + p.caret.1 });
                }
                _ => {
                    let start = (p.at.start as isize + by) as usize;
                    carets.push(Caret { at: start + p.caret.0, from: start + p.caret.1 });
                    by += p.with.len() as isize - p.at.len() as isize;
                    turn.push(Change { at: p.at.start, old: t[p.at].into(), new: p.with });
                }
            }
        }
        self.carets = carets;
        self.put(turn);
    }

    /// Renumbers the lists from these lines on.
    pub(crate) fn count(&mut self, spots: Vec<Count>) {
        if spots.is_empty() {
            return;
        }
        let turn = list::count(self.text(), &spots);
        self.put_and_carry(turn);
    }

    /// Lines of a numbered list may be gone: renumbers what comes after them.
    pub(crate) fn count_after_loss(&mut self) {
        if !self.ways.points {
            return;
        }
        let Some(turn) = self.turns.last() else { return };
        let (t, mut by, mut spots) = (self.text(), 0isize, vec![]);
        for c in turn {
            let at = (c.at as isize + by) as usize;
            by += c.new.len() as isize - c.old.len() as isize;
            if !c.old.contains('\n') {
                continue;
            }
            let here = line_start(t, at);
            let line = if here == at && c.new.is_empty() { at } else { line_after(t, at + c.new.len()) };
            if line >= t.len() {
                continue;
            }
            let Some(it) = item(t, line).filter(|i| i.number.is_some()) else { continue };
            // Only if one of the same list was among what went.
            let mut l = if here == at { 0 } else { line_after(&c.old, 0) };
            let mut gone = None;
            while l < c.old.len() && gone.is_none() {
                gone = item(&c.old, l).filter(|i| wide(&c.old, i.line) == wide(t, it.line)).and_then(|i| i.number);
                l = line_after(&c.old, l);
            }
            let Some((first, _)) = gone else { continue };
            let first = if list::sibling_before(t, line).is_some() { None } else { Some(first) };
            spots.push(Count { line, first, until: line });
        }
        self.count(spots);
    }

    /// What is not seen at the beginning of a list item: its indent, its bullet and its box. A number is seen,
    /// but not the indent before it.
    fn unseen(&self, p: usize) -> Option<Range<usize>> {
        if !self.ways.points {
            return None;
        }
        let t = self.text();
        let line = line_start(t, p);
        let head = match item(t, line) {
            Some(i) if i.number.is_none() || i.tick.is_some() => i.head,
            Some(i) => i.point,
            None if self.ways.list && line > 0 => line + list::indent(t, line),
            _ => return None,
        };
        (p < head).then_some(line..head)
    }
    /// A caret never stops among those: every press of a key moves it as far as one can see.
    fn seen_place(&self, from: usize, at: usize, to: To) -> usize {
        let Some(r) = self.unseen(at) else { return at };
        // From the first word on, back is the end of the line above.
        if matches!(to, To::Left | To::WordLeft) && from <= r.end {
            if r.start == 0 { r.end } else { prev(self.text(), r.start) }
        } else {
            r.end
        }
    }

    fn target(&self, from: usize, to: To, seen: &dyn Seen, x: f32) -> usize {
        let t = self.text();
        match to {
            To::Left => prev(t, from),
            To::Right => next(t, from),
            To::WordLeft => word_left(t, from),
            To::WordRight => word_right(t, from),
            To::LineStart => {
                let s = line_start(t, from);
                seen.step(from, to, x).filter(|p| (s..=from).contains(p)).unwrap_or(s)
            }
            To::LineEnd => {
                let e = line_end(t, from);
                seen.step(from, to, x).filter(|p| (from..=e).contains(p)).unwrap_or(e)
            }
            To::Up => seen.step(from, to, x).unwrap_or(0),
            To::Down => seen.step(from, to, x).unwrap_or(t.len()),
            To::BlockUp => block_up(t, from),
            To::BlockDown => block_down(t, from),
            To::Start => 0,
            To::End => t.len(),
        }
    }

    fn go(&mut self, to: To, select: bool, seen: &dyn Seen) {
        let vertical = matches!(to, To::Up | To::Down);
        if vertical && self.goals.len() != self.carets.len() {
            self.goals = self.carets.iter().map(|c| seen.x(c.at)).collect();
        }
        let carets = self
            .carets
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let r = c.range();
                let at = match to {
                    // Leaving a selection goes to that side of it.
                    To::Left if !select && !r.is_empty() => r.start,
                    To::Right if !select && !r.is_empty() => r.end,
                    _ => {
                        let from = match to {
                            To::Up if !select => r.start,
                            To::Down if !select => r.end,
                            _ => c.at,
                        };
                        self.target(from, to, seen, self.goals.get(i).copied().unwrap_or(0.))
                    }
                };
                let at = if matches!(to, To::Start | To::End) { at } else { self.seen_place(c.at, at, to) };
                Caret { at, from: if select { c.from } else { at } }
            })
            .collect();
        self.carets = carets;
    }

    fn add_line(&mut self, to: To, seen: &dyn Seen) {
        let up = matches!(to, To::Up | To::Left | To::Start | To::LineStart | To::WordLeft | To::BlockUp);
        let c = if up { self.carets[0] } else { self.carets[self.carets.len() - 1] };
        if let Some(at) = seen.step(c.at, if up { To::Up } else { To::Down }, seen.x(self.leading().at)) {
            self.carets.push(Caret::here(at));
            self.lead = self.carets.len() - 1;
        }
    }

    fn next_same(&mut self) {
        let (t, c) = (self.text(), self.leading());
        if c.is_empty() {
            self.carets[self.lead] = Caret::over(word_at(t, c.at));
            return;
        }
        let what = memchr::memmem::Finder::new(&t[c.range()]);
        let taken = |r: &Range<usize>| {
            self.carets.iter().any(|c| {
                let q = c.range();
                q.start < r.end && r.start < q.end
            })
        };
        let look = |from: usize, to: usize| {
            let mut from = from;
            while let Some(i) = what.find(&t.as_bytes()[from..to]) {
                let r = from + i..from + i + c.range().len();
                if whole(t, r.start) && whole(t, r.end) && !taken(&r) {
                    return Some(r);
                }
                from = r.start + 1;
            }
            None
        };
        let Some(r) = look(c.range().end, t.len()).or_else(|| look(0, c.range().start)) else { return };
        self.carets.push(Caret::over(r));
        self.lead = self.carets.len() - 1;
    }

    fn all_same(&mut self) {
        let (t, c) = (self.text(), self.leading());
        let c = if c.is_empty() { Caret::over(word_at(t, c.at)) } else { c };
        if c.is_empty() {
            return;
        }
        let all: Vec<_> = memchr::memmem::find_iter(t.as_bytes(), &t[c.range()])
            .map(|i| i..i + c.range().len())
            .filter(|r| whole(t, r.start) && whole(t, r.end))
            .collect();
        self.lead = all.iter().position(|r| *r == c.range()).unwrap_or(0);
        self.carets = all.into_iter().map(Caret::over).collect();
        if self.carets.is_empty() {
            self.carets = vec![c];
        }
    }
}
