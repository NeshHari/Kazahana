//! Editing: a text, one or more carets, and what each act does to them. It knows nothing of windows
//! or fonts: the face passes on the keys and draws what comes back. Every position is a byte offset
//! between two whole characters.
use std::ops::Range;

mod acts;
mod clean;
mod find;
pub mod keys;
mod list;
mod merge;
mod past;
#[cfg(test)]
mod rand;
mod text;
mod vim;
mod walk;
mod web;

pub use find::{Find, Finder};
pub use keys::{Ask, Heard, Key, Keys, Mode, Press};
use past::{How, Past, Step, Turn};
use text::{Change, Text, moved};
pub use web::from_web;

/// A caret at `at`. If `from` differs, the text between the two is selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Caret {
    pub at: usize,
    pub from: usize,
}
impl Caret {
    pub fn range(self) -> Range<usize> {
        self.at.min(self.from)..self.at.max(self.from)
    }
    pub fn here(at: usize) -> Caret {
        Caret { at, from: at }
    }
    pub fn over(r: Range<usize>) -> Caret {
        Caret { at: r.end, from: r.start }
    }
    pub fn is_empty(self) -> bool {
        self.at == self.from
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum To {
    Left,
    Right,
    WordLeft,
    WordRight,
    LineStart,
    LineEnd,
    Up,
    Down,
    BlockUp,
    BlockDown,
    Start,
    End,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Write(String),
    Enter,
    Paste(String),
    /// Deletes up to there: `Left` is Backspace, `WordLeft` a word.
    Erase(To),
    Go {
        to: To,
        select: bool,
    },
    Put {
        at: usize,
        select: bool,
    },
    AddCaret(usize),
    NextSame,
    OneCaret,
    All,
    Word(usize),
    Line(usize),
    LinesUp,
    LinesDown,
    Double,
    In,
    Out,
    Tick,
    /// Puts the list item in this line, with all below it, before the line at `to`, with this wide an indent.
    Carry {
        line: usize,
        to: usize,
        wide: usize,
    },
    /// Bold, italic and so on: puts the marks round the selection, or takes them off.
    Around(&'static str),
    Back,
    Again,
    /// Adds a caret in the line above (`Up`) or below (`Down`).
    AddLine(To),
    /// Selects every place with the same text as the selection.
    AllSame,
    /// Through every version there ever was, by time, including those that were undone and then
    /// written over.
    Earlier,
    Later,
}

/// One change: the bytes `at` became `with`. Several are applied one after the other, so each
/// position counts from the text the one before it left.
#[derive(Clone, Debug, PartialEq)]
pub struct Edit {
    pub at: Range<usize>,
    pub with: String,
}

/// The part of the new text that covers all these changes.
pub fn changed(edits: &[Edit]) -> Option<Range<usize>> {
    edits.iter().fold(None, |all: Option<Range<usize>>, e| {
        let new = e.at.start..e.at.start + e.with.len();
        let Some(all) = all else { return Some(new) };
        // Where the range so far ends up after this edit.
        let shift = |p: usize| if p >= e.at.end { p - e.at.end + new.end } else { p.min(new.end) };
        Some(shift(all.start).min(new.start)..shift(all.end).max(new.end))
    })
}

/// How the text looks on the screen, where lines wrap and letters have widths. With it, `Up` and
/// `Down` keep their `x` across shorter lines.
pub trait Seen {
    fn x(&self, at: usize) -> f32;
    /// The position nearest to `x` in the line above or below; for `LineStart` and `LineEnd` that
    /// end of the wrapped line, or `None` to go to the end of the whole one.
    fn step(&self, at: usize, to: To, x: f32) -> Option<usize>;
}
struct By<'a>(&'a dyn Fn(usize, To) -> Option<usize>);
impl Seen for By<'_> {
    fn x(&self, _: usize) -> f32 {
        0.
    }
    fn step(&self, at: usize, to: To, _: f32) -> Option<usize> {
        (self.0)(at, to)
    }
}

/// How this note is edited.
#[derive(Clone, Debug, PartialEq)]
pub struct Ways {
    /// Enter, Backspace and Tab know lists. Not wanted in code.
    pub points: bool,
    /// Every line is a list item, even without a mark before it.
    pub list: bool,
    /// A ticked item moves to the end of its list, and back up when it is unticked.
    pub ticked_last: bool,
    /// How many spaces Tab inserts outside of lists.
    pub step: usize,
    /// A bracket, a quote or a mark written over a selection goes round it.
    pub around: bool,
}
impl Default for Ways {
    fn default() -> Ways {
        Ways { points: true, list: false, ticked_last: false, step: 2, around: true }
    }
}

/// Text an input method is still composing. It is not in the text yet: the face draws it at the
/// leading caret.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Preedit {
    pub text: String,
    pub caret: Option<Range<usize>>,
}

/// One update from an input method, in the order the parts apply.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Composed {
    /// Bytes to delete before and after the caret.
    pub before: usize,
    pub after: usize,
    pub commit: Option<String>,
    pub preedit: Preedit,
}

/// One step of the undo history, to be shown.
#[derive(Clone, Debug, PartialEq)]
pub struct Stage {
    /// The step it follows.
    pub up: usize,
    pub when: u64,
    /// The text is as this step left it.
    pub now: bool,
    /// Another machine or another program made this change.
    pub outside: bool,
    /// The beginning of what was added and of what was deleted.
    pub put: String,
    pub took: String,
}

pub struct Ink {
    text: Text,
    carets: Vec<Caret>,
    lead: usize,
    /// The `x` each caret keeps to while it goes up and down.
    goals: Vec<f32>,
    pub ways: Ways,
    /// Only `renew` can change the text; carets still move and select.
    pub locked: bool,
    past: Past,
    clock: u64,
    preedit: Preedit,
    // What the running act has done so far.
    turns: Vec<Turn>,
    said: Vec<Edit>,
}

impl Ink {
    pub fn new(text: &str) -> Ink {
        Ink {
            text: Text::new(text),
            carets: vec![Caret::here(text.len())],
            lead: 0,
            goals: vec![],
            ways: Ways::default(),
            locked: false,
            past: Past::new(),
            clock: 0,
            preedit: Preedit::default(),
            turns: vec![],
            said: vec![],
        }
    }
    pub fn text(&self) -> &str {
        self.text.as_str()
    }
    /// In order, never overlapping. The last one added leads.
    pub fn carets(&self) -> &[Caret] {
        &self.carets
    }
    /// The leading caret: the one to keep in sight.
    pub fn lead(&self) -> usize {
        self.lead
    }
    pub fn leading(&self) -> Caret {
        self.carets[self.lead]
    }

    /// `seen` gives the position in the wrapped line above or below the given one, or `None` at the
    /// first and last line.
    pub fn act(&mut self, act: Act, seen: &dyn Fn(usize, To) -> Option<usize>) -> Vec<Edit> {
        self.act_by(act, &By(seen))
    }

    /// The same with letter widths, so `Up` and `Down` remember the `x` they began at.
    pub fn act_by(&mut self, act: Act, seen: &dyn Seen) -> Vec<Edit> {
        if self.locked
            && !matches!(
                act,
                Act::Go { .. }
                    | Act::Put { .. }
                    | Act::AddCaret(_)
                    | Act::AddLine(_)
                    | Act::NextSame
                    | Act::AllSame
                    | Act::OneCaret
                    | Act::All
                    | Act::Word(_)
                    | Act::Line(_)
            )
        {
            return vec![];
        }
        match act {
            Act::Back => return self.back(),
            Act::Again => return self.again(),
            Act::Earlier => return if self.past.now > 0 { self.go_step(self.past.now - 1) } else { vec![] },
            Act::Later => return self.go_step(self.past.now + 1),
            _ => {}
        }
        let how = match act {
            Act::Write(_) => How::Write,
            Act::Erase(_) => How::Erase,
            _ => How::Other,
        };
        let vertical = matches!(act, Act::Go { to: To::Up | To::Down, .. });
        let before = self.carets.clone();
        self.run(act, seen);
        if !vertical {
            self.goals.clear();
        }
        self.finish(before, how)
    }

    /// Selects these; the last one leads.
    pub fn choose(&mut self, carets: &[Caret]) {
        if carets.is_empty() {
            return;
        }
        let before = std::mem::replace(&mut self.carets, carets.to_vec());
        self.lead = carets.len() - 1;
        self.goals.clear();
        self.finish(before, How::Other);
    }

    /// Another program changed the text. The carets stay with the words they were at. Undo still
    /// takes back what was done here and leaves the other change alone, unless both touched the
    /// same words.
    pub fn renew(&mut self, text: &str) {
        self.take_in(text);
    }

    /// The same, and returns the differences.
    pub fn take_in(&mut self, text: &str) -> Vec<Edit> {
        let turn = merge::difference(self.text(), text);
        if turn.is_empty() {
            return vec![];
        }
        let carry = |carets: &[Caret], turn: &[Change]| {
            carets
                .iter()
                .map(|c| {
                    // A caret exactly where text is inserted stays before it: it does not follow what
                    // others type.
                    Caret { at: moved(turn, c.at, false), from: moved(turn, c.from, false) }
                })
                .collect::<Vec<_>>()
        };
        let (from, open) = (self.past.now, self.past.open);
        let before = self.carets.clone();
        self.do_turn(&turn);
        self.carets = carry(&before, &turn);

        // Our own steps are put on top of the other change, as far back as the two do not touch, so
        // that undo takes back our own.
        let steps = &self.past.steps;
        let fits = |n: usize, size: usize| n < 400 && size < 1 << 18;
        let (mut base, mut theirs, mut mine, mut size) = (from, turn.clone(), vec![], 0);
        while base > 0 && fits(mine.len(), size) {
            let s = &steps[base];
            let mut under = theirs.clone();
            let mut turns = vec![];
            let ok = s.turns.iter().rev().all(|t| {
                merge::pass(t, &under)
                    .map(|(u, t)| {
                        under = u;
                        turns.push(t);
                    })
                    .is_some()
            });
            if !ok {
                break;
            }
            turns.reverse();
            size += s.size();
            mine.push(Step {
                up: 0,
                last: None,
                before: carry(&s.before, &under),
                after: carry(&s.after, &theirs),
                turns,
                when: s.when,
                how: s.how,
            });
            (base, theirs) = (s.up, under);
        }
        // The same for steps that were undone and can be redone.
        let (mut again, mut at, mut over) = (vec![], from, turn);
        while let Some(next) = steps[at].last
            && fits(again.len(), size)
        {
            let s = &steps[next];
            let mut on = over.clone();
            let mut turns = vec![];
            let ok = s.turns.iter().all(|t| {
                merge::pass(&text::turned(t), &on)
                    .map(|(o, t)| {
                        on = o;
                        turns.push(text::turned(&t));
                    })
                    .is_some()
            });
            if !ok {
                break;
            }
            size += s.size();
            again.push(Step {
                up: 0,
                last: None,
                before: carry(&s.before, &over),
                after: carry(&s.after, &on),
                turns,
                when: s.when,
                how: s.how,
            });
            (at, over) = (next, on);
        }
        let there = if base == from { before.clone() } else { steps[base].after.clone() };
        self.past.now = base;
        self.past.add(Step {
            up: base,
            last: None,
            after: carry(&there, &theirs),
            before: there,
            turns: vec![theirs],
            when: self.clock,
            how: How::Outside,
        });
        for s in mine.into_iter().rev() {
            let up = self.past.now;
            self.past.add(Step { up, ..s });
        }
        let now = self.past.now;
        let more = !again.is_empty();
        for s in again {
            let up = self.past.now;
            self.past.add(Step { up, ..s });
        }
        self.past.now = now;
        self.past.open = open && base != from && !more;
        self.past.apart(base == from || more);

        self.goals.clear();
        self.settle();
        std::mem::take(&mut self.said)
    }

    /// Where an item and all below it ends, if there is one in this line.
    pub fn item(&self, line: usize) -> Option<usize> {
        self.own_item(line)
    }
    /// How wide the indent of this line is.
    pub fn indent(&self, line: usize) -> usize {
        self.wide_at(line)
    }
    /// The depths that the item in `line` may have before the line at `to`, from the outermost on, and the indent
    /// for each, for `Act::Carry`.
    pub fn rungs(&self, line: usize, to: usize) -> Vec<(usize, usize)> {
        self.rungs_at(line, to)
    }

    /// All matches, ignoring case unless `exact`.
    pub fn find(&self, words: &str, exact: bool) -> Vec<Range<usize>> {
        Find { exact, ..Find::plain(words) }.ready().map(|f| f.all(self.text()).collect()).unwrap_or_default()
    }
    /// The next match after the leading caret, or the one before it; goes round at the ends.
    pub fn next(&self, find: &Finder, back: bool) -> Option<Range<usize>> {
        let (t, here) = (self.text(), self.leading().range());
        if back {
            let mut all = find.all(t).peekable();
            let first_is_after = all.peek()?.end > here.start;
            return if first_is_after { all.last() } else { all.take_while(|r| r.end <= here.start).last() };
        }
        // A match right at the caret is the next one, unless it is already selected.
        let from = if here.is_empty() { here.start } else { here.end };
        find.from(t, from).next().or_else(|| find.all(t).next())
    }
    /// Replaces each of these places with the same text, in one step.
    pub fn replace(&mut self, at: &[Range<usize>], with: &str) -> Vec<Edit> {
        self.change(at.iter().map(|r| (r.clone(), with.to_string())).collect())
    }
    /// Replaces each place with a text of its own, in one step. Places that overlap or lie outside
    /// the text are left out.
    pub fn change(&mut self, mut all: Vec<(Range<usize>, String)>) -> Vec<Edit> {
        if self.locked {
            return vec![];
        }
        let before = self.carets.clone();
        all.sort_by_key(|a| (a.0.start, a.0.end));
        let (t, mut end, mut turn) = (self.text(), 0, vec![]);
        for (r, new) in all {
            if r.start < end || r.start > r.end || r.end > t.len() || !walk::whole(t, r.start) || !walk::whole(t, r.end)
            {
                continue;
            }
            end = r.end;
            turn.push(Change { at: r.start, old: t[r].into(), new });
        }
        self.put_and_carry(turn);
        self.count_after_loss();
        self.goals.clear();
        self.finish(before, How::Other)
    }
    /// Renumbers the list from this line on.
    pub(crate) fn recount(&mut self, line: usize) -> Vec<Edit> {
        let before = self.carets.clone();
        let n = list::item(self.text(), line).and_then(|i| i.number).map(|n| n.0);
        if n.is_some() {
            self.count(vec![list::Count { line, first: n, until: line }]);
        }
        self.finish(before, How::Other)
    }

    // ---- Undo history ----

    /// Tells it the time in milliseconds. After a second without an act, the next typing is a new
    /// undo step.
    pub fn clock(&mut self, now: u64) {
        if now.saturating_sub(self.clock) > 1000 {
            self.past.open = false;
        }
        self.clock = now;
    }
    /// The next typing begins a new undo step.
    pub fn pause(&mut self) {
        self.past.open = false;
    }
    /// Everything until `hold(false)` is one undo step.
    pub fn hold(&mut self, held: bool) {
        self.past.hold(held);
    }

    fn back(&mut self) -> Vec<Edit> {
        let now = self.past.now;
        if now == 0 {
            return vec![];
        }
        self.go_step(self.past.steps[now].up)
    }
    fn again(&mut self) -> Vec<Edit> {
        match self.past.steps[self.past.now].last {
            Some(next) => self.go_step(next),
            None => vec![],
        }
    }
    /// Every step ever made, the oldest first. The first is the text as it was opened.
    pub fn steps(&self) -> Vec<Stage> {
        let some = |s: &Step, new: bool| {
            let all = s.turns.iter().flatten().map(|c| if new { &c.new } else { &c.old });
            all.flat_map(|s| s.chars()).take(80).collect::<String>()
        };
        self.past
            .steps
            .iter()
            .enumerate()
            .map(|(i, s)| Stage {
                up: s.up,
                when: s.when,
                now: i == self.past.now,
                outside: s.how == How::Outside,
                put: some(s, true),
                took: some(s, false),
            })
            .collect()
    }
    /// The text as that step left it, on any branch.
    pub fn go_step(&mut self, to: usize) -> Vec<Edit> {
        if self.locked || to >= self.past.steps.len() || to == self.past.now {
            return vec![];
        }
        let (back, forth) = self.past.way(to);
        let (last_back, last_forth) = (back.last().copied(), forth.last().copied());
        for i in back {
            let s = &self.past.steps[i];
            let (up, turns) = (s.up, s.turned());
            if !self.redo(turns) {
                return self.forget();
            }
            self.past.steps[up].last = Some(i);
            self.past.now = up;
        }
        for i in forth {
            let turns = self.past.steps[i].turns.clone();
            if !self.redo(turns) {
                return self.forget();
            }
            let up = self.past.steps[i].up;
            self.past.steps[up].last = Some(i);
            self.past.now = i;
        }
        let carets = match (last_forth, last_back) {
            (Some(i), _) => &self.past.steps[i].after,
            (_, Some(i)) => &self.past.steps[i].before,
            _ => return vec![],
        };
        if !carets.is_empty() {
            self.carets = carets.clone();
        }
        self.lead = self.carets.len() - 1;
        self.goals.clear();
        self.past.open = false;
        self.settle();
        std::mem::take(&mut self.said)
    }
    fn redo(&mut self, turns: Vec<Turn>) -> bool {
        for t in turns {
            if !self.text.fits(&t) {
                return false;
            }
            self.do_turn(&t);
        }
        true
    }
    /// If the history does not fit the text: starts a new one and keeps the text.
    fn forget(&mut self) -> Vec<Edit> {
        self.past = Past::new();
        self.settle();
        std::mem::take(&mut self.said)
    }

    // ---- Input methods ----

    pub fn preedit(&self) -> &Preedit {
        &self.preedit
    }
    pub fn compose(&mut self, said: Composed) -> Vec<Edit> {
        let before = self.carets.clone();
        self.preedit = said.preedit;
        let write = said.commit.unwrap_or_default();
        if self.locked || (said.before + said.after == 0 && write.is_empty()) {
            return vec![];
        }
        let t = self.text();
        let parts = self
            .carets
            .iter()
            .map(|c| {
                let r = c.range();
                let mut from = r.start.saturating_sub(said.before);
                while !walk::whole(t, from) {
                    from -= 1;
                }
                let to = walk::snug(t, (r.end + said.after).min(t.len()));
                // Only the bytes it names are deleted; a selection goes when text is written.
                acts::Part::new(from..to, write.clone())
            })
            .collect();
        self.parts(parts);
        self.goals.clear();
        self.finish(before, How::Write)
    }
    /// The text round the leading caret for the input method, and where in it the caret and the
    /// other end of the selection are.
    pub fn surrounding(&self) -> (&str, usize, usize) {
        let (t, c) = (self.text(), self.leading());
        let r = c.range();
        // The protocol allows at most 4000 bytes.
        let r = if r.len() > 1000 { c.at..c.at } else { r };
        let mut from = r.start.saturating_sub(1500);
        let mut to = (r.end + 1500).min(t.len());
        while !walk::whole(t, from) {
            from -= 1;
        }
        while !walk::whole(t, to) {
            to += 1;
        }
        (&t[from..to], c.at - from, if r.is_empty() { c.at } else { c.from } - from)
    }

    // ---- What every act is made of ----

    fn do_turn(&mut self, turn: &Turn) {
        self.text.change(turn);
        // Last to first, so that each position holds both in the text before the whole turn and in
        // the text between two of its changes.
        self.said.extend(turn.iter().rev().map(|c| Edit { at: c.range(), with: c.new.clone() }));
    }
    fn put(&mut self, mut turn: Turn) {
        turn.retain(|c| c.old != c.new);
        if turn.is_empty() {
            return;
        }
        self.do_turn(&turn);
        self.turns.push(turn);
    }
    /// The same, and the carets move with the letters they are at.
    fn put_and_carry(&mut self, turn: Turn) {
        for c in &mut self.carets {
            let r = c.range();
            let (s, e) = if r.is_empty() {
                let p = moved(&turn, r.start, true);
                (p, p)
            } else {
                (moved(&turn, r.start, false), moved(&turn, r.end, true))
            };
            *c = if c.at < c.from { Caret { at: s, from: e } } else { Caret { at: e, from: s } };
        }
        self.put(turn);
    }
    fn finish(&mut self, before: Vec<Caret>, how: How) -> Vec<Edit> {
        self.settle();
        let turns = std::mem::take(&mut self.turns);
        if !turns.is_empty() {
            self.past.record(turns, before, &self.carets, how, self.clock);
        } else if before != self.carets {
            self.past.open = false;
        }
        std::mem::take(&mut self.said)
    }
    /// In order, between whole characters, never overlapping.
    fn settle(&mut self) {
        let t = self.text.as_str();
        for c in &mut self.carets {
            *c = Caret { at: walk::snug(t, c.at), from: walk::snug(t, c.from) };
        }
        if self.carets.len() == 1 {
            self.lead = 0;
            return;
        }
        let lead = self.lead;
        let mut all: Vec<(Caret, bool)> = self.carets.iter().enumerate().map(|(i, c)| (*c, i == lead)).collect();
        all.sort_by_key(|(c, _)| (c.range().start, c.range().end));
        let mut out: Vec<(Caret, bool)> = Vec::with_capacity(all.len());
        for (c, leads) in all {
            let r = c.range();
            match out.last_mut() {
                Some((l, l_leads))
                    if {
                        let q = l.range();
                        r.start < q.end || (r.start == q.end && (r.is_empty() || q.is_empty()))
                    } =>
                {
                    let all = l.range().start..l.range().end.max(r.end);
                    let backwards = if leads || l.is_empty() { c.at < c.from } else { l.at < l.from };
                    *l = if backwards { Caret { at: all.start, from: all.end } } else { Caret::over(all) };
                    *l_leads |= leads;
                }
                _ => out.push((c, leads)),
            }
        }
        if out.len() != self.goals.len() {
            self.goals.clear();
        }
        self.lead = out.iter().position(|c| c.1).unwrap_or(out.len() - 1);
        self.carets = out.into_iter().map(|c| c.0).collect();
    }
}

#[cfg(test)]
mod tests;
