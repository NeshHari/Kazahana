//! Reads a note; after a key it reads again only what that key changed.
//!
//! Every line has an id that stays when lines move, so the lists of who uses what need no change
//! then. A changed line is read again. If its value is different, the lines that use it follow,
//! always downwards. Only a line that uses something below it can close a circle. If there is one,
//! everything that depends on the change is marked first (`slow`), and then worked out as it is
//! needed.
//!
//! This file holds the reader, takes in what changed and marks what has to be worked out again. The
//! rest is in `reader/`.
mod book;
mod here;
mod lines;
mod settle;

use crate::{
    Kind, Line, Offer, Reading, World,
    calc::{self, Stop},
    code, offers, say as write,
    units::small,
};
use book::{Book, Rec, Shared};
use here::Here;
pub use here::{name_in, value_in};
use lines::kind;
use std::{
    cmp::Reverse,
    collections::BinaryHeap,
    hash::{DefaultHasher, Hash, Hasher},
    ops::Range,
    sync::Arc,
};

// What is known about a line, one bit each.
const VALUED: u16 = 1; // Has a value that "ans" can go on from.
const DIRTY: u16 = 2; // Has to be worked out again.
const BUSY: u16 = 4; // Is being worked out, and waits for another line.
const ANS: u16 = 8; // Uses the value before it.
const ABOVE: u16 = 16; // Uses all lines above it, like "total".
const BOUND: u16 = 32; // Subtotals start again after it.
const BLANK: u16 = 64;
const FENCE: u16 = 128;
const TABLE: u16 = 256;
const NOW: u16 = 512;
const RATES: u16 = 1024;
const OTHER: u16 = 2048;
const CLOCK: u16 = 4096;
const BELOW: u16 = 8192; // Uses something further down.
const ITEM: u16 = 16384; // Counts as one item when lines are counted.
const QUEUED: u16 = 32768;
/// The bits that come from the text of the line, not from its value.
const TEXTUAL: u16 = BLANK | FENCE | TABLE;

/// Keeps the last reading, so that a key in a long note costs a line and not the whole note.
#[derive(Default)]
pub struct Reader {
    last: Reading,
    book: Book,
    len: usize,
    started: bool,
    head: bool,
    lang: u8,
    minute: u64,
    offset: i32,
    rates: u64,
    words: u64,
    others: Shared,
    /// This one reads for another note, whose reader looks after `others`.
    inner: bool,
    queue: BinaryHeap<Reverse<usize>>,
    /// Everything that could need a change is marked already, so nothing is queued.
    hush: bool,
    /// All lines from here on that use everything above them are queued already.
    above_from: usize,
    touched: Vec<usize>,
    /// Table rows that depend on something that changed outside the note.
    rows: Vec<usize>,
    circle: Option<usize>,
    commands: Vec<(String, String)>,
    titles: Vec<String>,
}

fn hash(x: impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    x.hash(&mut h);
    h.finish()
}
fn first_word(s: &str) -> &str {
    &s[..s.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(s.len())]
}
fn lower(s: &str) -> String {
    s.chars().map(small).collect()
}

impl Reader {
    /// What the text cannot tell: the program's commands (name and description) and the titles of
    /// all notes. Only `offers` uses them.
    pub fn knows(&mut self, commands: Vec<(String, String)>, titles: Vec<String>) {
        self.commands = commands;
        self.titles = titles;
    }

    /// `changed` is the range of the new text that differs from the last call; the first time, all
    /// of it. If it is empty, only changes outside the text are looked for: call it like this once
    /// a minute while the note is shown.
    pub fn read(&mut self, text: &str, changed: Range<usize>, world: &World) -> &Reading {
        self.touched.clear();
        self.above_from = usize::MAX;
        let words = hash(format!("{:?}{:?}", world.words, world.ways));
        let same = self.started && words == self.words && self.change(text, &changed, world).is_some();
        self.words = words;
        if !same {
            self.anew(text, world);
        }
        self.weather(world);
        self.settle(text, world);
        self.finish(text, world);
        self.len = text.len();
        &self.last
    }
    pub fn last(&self) -> &Reading {
        &self.last
    }

    fn here<'a>(&'a self, p: usize, lines: &'a [Line], world: &'a World<'a>) -> Here<'a> {
        Here {
            book: &self.book,
            lines,
            world,
            others: &self.others,
            p,
            down: false,
            looked: vec![],
            uses: vec![],
            asked: vec![],
            flags: 0,
            circle: None,
        }
    }

    fn anew(&mut self, text: &str, world: &World) {
        self.lay(text, world);
        self.work_down(text, world, None);
        self.above_from = usize::MAX;
    }
    /// Reads every line without working anything out yet.
    fn lay(&mut self, text: &str, world: &World) {
        self.book = Book::default();
        self.queue.clear();
        self.last = Reading::default();
        self.started = true;
        self.set_head(text.split('\n').next().unwrap_or(""), world);
        let mut at = 0;
        self.last.lines = text
            .split('\n')
            .map(|l| {
                let from = at;
                at += l.len() + 1;
                Line { at: from..from + l.len(), ..Line::default() }
            })
            .collect();
        let n = self.last.lines.len();
        self.book.ids = (0..n as u32).collect();
        self.book.pos = (0..n as u32).collect();
        self.book.flags = vec![0; n];
        self.book.flows = vec![0; n];
        self.book.recs.resize_with(n, Rec::default);
        self.book.resize(0, 0, n);
        self.hush = true;
        self.look(text, 0..n, true, world);
        self.hush = false;
        // Everything is new: works from the top, and gets what is further down when it is needed.
        self.queue.clear();
        for p in 0..n {
            self.book.flags[p] &= !QUEUED;
            if self.book.sum(p).is_some() {
                self.book.flags[p] |= DIRTY;
            }
        }
    }

    /// Reads the word in the first line. True if that makes it another kind of note.
    fn set_head(&mut self, line: &str, world: &World) -> bool {
        let k = kind(line, world);
        let head = k.is_some();
        let kind = k.map_or(Kind::Plain, |k| k.0);
        let lang = if let Kind::Code(l) = &kind { code::named(l) } else { 0 };
        let new = kind != self.last.kind || head != self.head || lang != self.lang;
        (self.last.kind, self.head, self.lang) = (kind, head, lang);
        new
    }

    /// Reads only the lines that `changed` touches. `None` if the range cannot be right.
    fn change(&mut self, text: &str, changed: &Range<usize>, world: &World) -> Option<()> {
        if changed.is_empty() && self.len == text.len() {
            return Some(());
        }
        if changed.start > changed.end || changed.end > text.len() || changed.start == 0 && changed.end == text.len() {
            return None;
        }
        let old_end = (self.len + changed.end).checked_sub(text.len()).filter(|e| *e >= changed.start)?;
        let lines = &self.last.lines;
        let a = lines.partition_point(|l| l.at.start <= changed.start).checked_sub(1)?;
        let b = lines.partition_point(|l| l.at.start <= old_end).checked_sub(1)?;
        let (start, old) = (lines[a].at.start, lines[b].at.end);
        let end = (old + text.len()).checked_sub(self.len)?;
        // The range has to begin and end at whole lines in the new text too.
        if end < start
            || start > 0 && text.as_bytes().get(start - 1) != Some(&b'\n')
            || end < text.len() && text.as_bytes()[end] != b'\n'
            || end > text.len()
        {
            return None;
        }
        let part = &text[start..end];
        if a == 0 && self.set_head(part.split('\n').next().unwrap_or(""), world) {
            return None;
        }
        let mut at = start;
        let mut new: Vec<Line> = part
            .split('\n')
            .map(|l| {
                let from = at;
                at += l.len() + 1;
                Line { at: from..from + l.len(), ..Line::default() }
            })
            .collect();
        let (had, has) = (b - a + 1, new.len());
        let keep = had.min(has);
        let fence = self.book.flags[a..=b].iter().any(|f| f & (FENCE | TABLE) != 0);
        let mut gone: Vec<Arc<str>> = vec![];
        let mut valued = false;
        // Lines that are gone.
        for p in a + keep..=b {
            let id = self.book.ids[p];
            if self.book.flags[p] & BELOW != 0 {
                self.book.below -= 1;
            }
            if self.book.flags[p] & CLOCK != 0 {
                self.book.clocks -= 1;
            }
            valued |= self.book.flags[p] & (VALUED | BOUND | BLANK) != 0;
            let mut rec = std::mem::take(&mut self.book.recs[id as usize]);
            if let Some(mut s) = rec.sum.take() {
                valued |= s.val == Err(Stop::Circle);
                self.book.unlink(id, &mut s);
                if let Some((n, _)) = &s.label {
                    self.book.drop_label(id, n);
                    gone.push(n.clone());
                }
            }
            self.book.free.push(id);
        }
        let by = text.len() as isize - self.len as isize;
        if by != 0 {
            for l in &mut self.last.lines[b + 1..] {
                l.at = l.at.start.wrapping_add_signed(by)..l.at.end.wrapping_add_signed(by);
            }
        }
        for (k, l) in new.drain(..keep).enumerate() {
            self.last.lines[a + k] = Line { tick: self.last.lines[a + k].tick, ..l };
        }
        if had != has {
            let ids: Vec<u32> = (keep..has)
                .map(|_| {
                    self.book.free.pop().unwrap_or_else(|| {
                        self.book.recs.push(Rec::default());
                        self.book.pos.push(0);
                        self.book.recs.len() as u32 - 1
                    })
                })
                .collect();
            self.last.lines.splice(a + keep..a + had, new);
            self.book.ids.splice(a + keep..a + had, ids);
            self.book.flags.splice(a + keep..a + had, vec![0; has - keep]);
            self.book.flows.splice(a + keep..a + had, vec![u32::MAX; has - keep]);
            for p in a + keep..self.book.ids.len() {
                let id = self.book.ids[p];
                self.book.pos[id as usize] = p as u32;
            }
            self.book.resize(a + keep, had - keep, has - keep);
            // "line 7" is another line now.
            let mut all = vec![];
            for list in self.book.by_line.values() {
                all.extend(list.iter().map(|id| self.book.at(*id)));
            }
            for p in all {
                self.wait(p);
            }
            if valued {
                self.follow(a + keep, false, true);
            }
            for n in gone {
                self.renamed(&n, a + keep, false);
            }
        }
        self.look(text, a..a + has, fence, world);
        Some(())
    }

    fn wait(&mut self, p: usize) {
        if p < self.book.len() && self.book.flags[p] & QUEUED == 0 && self.book.sum(p).is_some() {
            self.book.flags[p] |= QUEUED;
            self.queue.push(Reverse(p));
        }
    }

    /// A name came or went at `p`: queues the lines that contain its first word.
    fn renamed(&mut self, name: &str, p: usize, here: bool) {
        if self.hush {
            return;
        }
        let mut all = vec![];
        self.book.users(&self.book.looked, first_word(name), name, p, here, &mut all);
        for q in all {
            self.wait(q);
        }
    }

    /// The value of `p` changed: queues the lines that depend on it.
    fn follow(&mut self, p: usize, here: bool, parts: bool) {
        if self.hush {
            return;
        }
        let mut all = vec![];
        self.hang(p, here, parts, &mut all);
        if parts {
            self.above_from = self.above_from.min(p);
        }
        for q in all {
            self.wait(q);
        }
    }
    /// `parts`: what it adds to a total changed too.
    fn hang(&self, p: usize, here: bool, parts: bool, all: &mut Vec<usize>) {
        let b = &self.book;
        if here {
            if let Some((name, _)) = b.sum(p).and_then(|s| s.label.as_ref()) {
                b.users(&b.uses, name, name, p, true, all);
            }
            if !b.by_line.is_empty() {
                b.within(b.by_line.get(&(p + 1)), 0..b.len(), all);
            }
        }
        let from = if here { p + 1 } else { p };
        for (q, &f) in b.flags.iter().enumerate().take(b.len()).skip(from) {
            if f & ANS != 0 {
                all.push(q);
            }
            // A line with a value of its own ends the search, unless that value is in question as
            // well.
            if f & VALUED != 0 && f & (ANS | DIRTY | QUEUED) == 0 {
                break;
            }
        }
        if parts && p < self.above_from {
            all.extend((from..b.len().min(self.above_from)).filter(|q| b.flags[*q] & ABOVE != 0));
        }
    }

    pub fn offers(&self, text: &str, caret: usize, world: &World) -> Vec<Offer> {
        let p = self.last.lines.partition_point(|l| l.at.start <= caret).saturating_sub(1);
        let Some(line) = self
            .last
            .lines
            .get(p)
            .map(|l| l.at.clone())
            .filter(|l| l.end <= text.len() && caret <= l.end && text.is_char_boundary(l.start))
        else {
            return vec![];
        };
        let mut names = self.book.defs.iter().filter_map(|(n, list)| {
            let i = list.partition_point(|x| self.book.at(*x) < p);
            let id = if i > 0 { list[i - 1] } else { *list.first()? };
            let value = match &self.book.sum(self.book.at(id))?.val {
                Ok(v) => {
                    write::result(
                        &calc::Out { val: v.clone(), worked: true, bare: false, counted: true, shy: false },
                        false,
                        world,
                    )
                    .shown
                }
                Err(_) => return None,
            };
            (self.book.at(id) != p).then_some((&**n, value))
        });
        let known = offers::Known {
            names: &mut names,
            commands: &self.commands,
            titles: &self.titles,
            sums: matches!(self.last.kind, Kind::Math | Kind::Sum | Kind::Average)
                || self.book.sum(p).is_some()
                || text.get(line.start..caret).is_some_and(|b| b.bytes().any(|b| b.is_ascii_digit())),
            code: self.book.flows.get(p).is_some_and(|f| *f != 0),
        };
        offers::at(text, line, p == 0, caret, known, world)
    }
}
fn trimmed(text: &str, r: Range<usize>) -> Range<usize> {
    let s = &text[r.clone()];
    let a = r.start + (s.len() - s.trim_start().len());
    a..a + s.trim().len()
}
