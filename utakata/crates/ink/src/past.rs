//! The undo history, kept as a tree: undoing something and then writing something else begins a new
//! branch. The old one stays, so nothing typed is ever lost.
use crate::{
    Caret,
    text::{Change, turned},
};

/// Changes made at once.
pub(crate) type Turn = Vec<Change>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum How {
    Write,
    Erase,
    Other,
    Outside,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Step {
    pub up: usize,
    /// Where redo goes from here.
    pub last: Option<usize>,
    pub turns: Vec<Turn>,
    pub before: Vec<Caret>,
    pub after: Vec<Caret>,
    pub when: u64,
    pub how: How,
}
impl Step {
    fn root() -> Step {
        Step { up: 0, last: None, turns: vec![], before: vec![], after: vec![], when: 0, how: How::Other }
    }
    pub fn size(&self) -> usize {
        self.turns.iter().flatten().map(|c| c.old.len() + c.new.len() + 16).sum::<usize>()
            + 16 * (self.before.len() + self.after.len())
            + 32
    }
    pub fn turned(&self) -> Vec<Turn> {
        self.turns.iter().rev().map(|t| turned(t)).collect()
    }
}

pub(crate) struct Past {
    /// In the order they were made; the first is the text as it was opened.
    pub steps: Vec<Step>,
    pub now: usize,
    /// The current step may still grow.
    pub open: bool,
    /// Everything goes into one step until this is released.
    pub held: bool,
    began: bool,
}

/// A new word after a space begins a new step.
fn goes_on(was: &str, more: &str) -> bool {
    let space = |c: Option<char>| c.is_some_and(char::is_whitespace);
    !(space(was.chars().next_back()) && !space(more.chars().next()))
}

impl Past {
    pub fn new() -> Past {
        Past { steps: vec![Step::root()], now: 0, open: false, held: false, began: false }
    }

    pub fn hold(&mut self, held: bool) {
        self.held = held;
        self.began = false;
        self.open = false;
    }

    /// If the step before was made by somebody else, a held step goes on as a new one.
    pub fn apart(&mut self, apart: bool) {
        if apart {
            self.began = false;
        }
    }

    pub fn record(&mut self, turns: Vec<Turn>, before: Vec<Caret>, after: &[Caret], how: How, when: u64) {
        let now = self.now;
        // Only the newest step may grow: after an undo, another branch follows.
        let newest = now > 0 && now + 1 == self.steps.len() && self.steps[now].last.is_none();
        if self.held && self.began && newest {
            let step = &mut self.steps[now];
            for t in turns {
                if !join(&mut step.turns, &t, true) {
                    step.turns.push(t);
                }
            }
            step.after = after.to_vec();
            step.when = when;
            return;
        }
        if self.open
            && newest
            && self.steps[now].how == how
            && turns.len() == 1
            && matches!(how, How::Write | How::Erase)
        {
            let step = &mut self.steps[now];
            if join(&mut step.turns, &turns[0], false) {
                step.after = after.to_vec();
                step.when = when;
                return;
            }
        }
        self.add(Step { up: now, last: None, turns, before, after: after.to_vec(), when, how });
        self.open = true;
        self.began = self.held;
    }

    pub fn add(&mut self, step: Step) {
        let (up, me) = (step.up, self.steps.len());
        self.steps.push(step);
        self.steps[up].last = Some(me);
        self.now = me;
    }

    /// The steps to undo and then to redo to get to that one.
    pub fn way(&self, to: usize) -> (Vec<usize>, Vec<usize>) {
        let (mut back, mut forth, mut a, mut b) = (vec![], vec![], self.now, to);
        // A step is always newer than the one it follows.
        while a != b {
            if a > b {
                back.push(a);
                a = self.steps[a].up;
            } else {
                forth.push(b);
                b = self.steps[b].up;
            }
        }
        forth.reverse();
        (back, forth)
    }
}

/// Joins typing right behind the last typing into that step, at one caret or at many.
fn join(turns: &mut [Turn], more: &Turn, any: bool) -> bool {
    let Some(last) = turns.last_mut() else { return false };
    if last.len() != more.len() {
        return false;
    }
    // Where the last changes ended up, which is where the new ones begin.
    let (mut by, mut kind) = (0isize, None);
    for (l, m) in last.iter().zip(more) {
        let at = (l.at as isize + by) as usize;
        by += l.new.len() as isize - l.old.len() as isize;
        let this =
            if m.old.is_empty() && m.at == at + l.new.len() && !l.new.is_empty() && (any || goes_on(&l.new, &m.new)) {
                0
            } else if m.new.is_empty()
                && l.new.is_empty()
                && m.at + m.old.len() == at
                && (any || goes_on(&turned_text(&l.old), &turned_text(&m.old)))
            {
                1
            } else if m.new.is_empty() && l.new.is_empty() && m.at == at && (any || goes_on(&l.old, &m.old)) {
                2
            } else {
                return false;
            };
        if *kind.get_or_insert(this) != this {
            return false;
        }
    }
    // Two changes that grew into each other cannot be told apart any more.
    let mut end = 0;
    for (l, m) in last.iter_mut().zip(more) {
        match kind {
            Some(0) => l.new.push_str(&m.new),
            Some(1) => {
                l.at -= m.old.len();
                l.old.insert_str(0, &m.old);
            }
            _ => l.old.push_str(&m.old),
        }
        debug_assert!(l.at >= end);
        end = l.at + l.old.len();
    }
    true
}
fn turned_text(s: &str) -> String {
    s.chars().rev().collect()
}
