//! What is known about every line, and who uses whose value. Totals over many lines are kept by
//! blocks, so that one changed line does not mean adding all of them up again.
use super::{ITEM, first_word, lines::Flow};
use crate::{
    Line,
    calc::{Got, Shown, Val},
    table,
};
use num_bigint::BigInt;
use std::{
    collections::HashMap,
    hash::Hash,
    ops::Range,
    sync::{Arc, Mutex},
};

/// How a line is worked out.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Mode {
    /// It ends in "=" and gets an answer.
    Ask,
    /// In a `math`, `sum` or `average` note every line that can be a sum is one.
    Full,
    /// It only names a value and shows no answer.
    Quiet,
}

type Key = (crate::units::Dim, &'static str);
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Part {
    pub(super) key: Key,
    pub(super) n: BigInt,
    pub(super) unit: Option<Shown>,
    pub(super) code: Option<&'static str>,
}

pub(super) struct Sum {
    pub(super) mode: Mode,
    /// Where the sum is in the line.
    pub(super) body: Range<usize>,
    pub(super) label: Option<(Arc<str>, Range<usize>)>,
    pub(super) val: Got<Val>,
    pub(super) part: Option<Part>,
    /// Every word that could have been a name, found or not.
    pub(super) looked: Vec<Arc<str>>,
    pub(super) uses: Vec<Arc<str>>,
    pub(super) lines: Vec<usize>,
}
#[derive(Default)]
pub(super) struct Rec {
    pub(super) sum: Option<Box<Sum>>,
    pub(super) row: Option<Box<table::Row>>,
}

/// The total of many lines, kept for every few hundred of them, so that a note of a hundred
/// thousand is not added up again at every key.
#[derive(Clone, Debug, Default)]
pub(super) struct All {
    pub(super) parts: Vec<(Part, u32)>,
    pub(super) items: u32,
    pub(super) ticks: u32,
    pub(super) ticked: u32,
}
impl All {
    fn add(&mut self, p: &Part, n: u32) {
        match self.parts.iter_mut().find(|x| x.0.key == p.key) {
            Some(x) => {
                x.0.n += &p.n;
                x.1 += n;
            }
            None => self.parts.push((p.clone(), n)),
        }
    }
    fn join(&mut self, o: &All) {
        for (p, n) in &o.parts {
            self.add(p, *n);
        }
        self.items += o.items;
        self.ticks += o.ticks;
        self.ticked += o.ticked;
    }
}
struct Block {
    len: usize,
    all: Option<All>,
}
const BLOCK: usize = 512;

/// Values from other notes, by title and name, kept until one of those notes changes. `None` while
/// one is being worked out. The empty name is the whole note.
#[derive(Default)]
pub(super) struct Others {
    pub(super) texts: HashMap<String, u64>,
    pub(super) known: HashMap<(String, String), Option<Got<Val>>>,
}
pub(super) type Shared = Arc<Mutex<Others>>;

#[derive(Default)]
pub(super) struct Book {
    pub(super) ids: Vec<u32>,
    pub(super) pos: Vec<u32>,
    pub(super) flags: Vec<u16>,
    pub(super) flows: Vec<Flow>,
    pub(super) recs: Vec<Rec>,
    pub(super) free: Vec<u32>,
    /// The ids in all of these are in the order of the lines.
    pub(super) defs: HashMap<Arc<str>, Vec<u32>>,
    pub(super) firsts: HashMap<Arc<str>, usize>,
    pub(super) looked: HashMap<Arc<str>, Vec<u32>>,
    pub(super) uses: HashMap<Arc<str>, Vec<u32>>,
    pub(super) by_line: HashMap<usize, Vec<u32>>,
    blocks: Mutex<Vec<Block>>,
    /// Everything above a line, from the last time it was needed.
    above: Mutex<Option<(usize, All)>>,
    pub(super) below: usize,
    pub(super) clocks: usize,
    /// Everything before this line is worked out.
    pub(super) clean: usize,
}

impl Book {
    pub(super) fn len(&self) -> usize {
        self.ids.len()
    }
    pub(super) fn at(&self, id: u32) -> usize {
        self.pos[id as usize] as usize
    }
    pub(super) fn sum(&self, p: usize) -> Option<&Sum> {
        self.recs[self.ids[p] as usize].sum.as_deref()
    }
    pub(super) fn into(pos: &[u32], list: &mut Vec<u32>, id: u32) {
        let p = pos[id as usize];
        if list.last().is_none_or(|l| pos[*l as usize] < p) {
            list.push(id);
            return;
        }
        let i = list.partition_point(|x| pos[*x as usize] < p);
        if list.get(i) != Some(&id) {
            list.insert(i, id);
        }
    }
    fn out_of<K: Hash + Eq + Clone>(pos: &[u32], map: &mut HashMap<K, Vec<u32>>, key: &K, id: u32) {
        let Some(list) = map.get_mut(key) else { return };
        let i = list.partition_point(|x| pos[*x as usize] < pos[id as usize]);
        if list.get(i) == Some(&id) {
            list.remove(i);
        }
        if list.is_empty() {
            map.remove(key);
        }
    }
    pub(super) fn set_label(&mut self, id: u32, name: &Arc<str>) {
        Book::into(&self.pos, self.defs.entry(name.clone()).or_default(), id);
        *self.firsts.entry(first_word(name).into()).or_default() += 1;
    }
    pub(super) fn drop_label(&mut self, id: u32, name: &Arc<str>) {
        Book::out_of(&self.pos, &mut self.defs, name, id);
        if let Some(n) = self.firsts.get_mut(first_word(name)) {
            *n -= 1;
            if *n == 0 {
                self.firsts.remove(first_word(name));
            }
        }
    }
    pub(super) fn unlink(&mut self, id: u32, s: &mut Sum) {
        for w in s.looked.drain(..) {
            Book::out_of(&self.pos, &mut self.looked, &w, id);
        }
        for w in s.uses.drain(..) {
            Book::out_of(&self.pos, &mut self.uses, &w, id);
        }
        for n in s.lines.drain(..) {
            Book::out_of(&self.pos, &mut self.by_line, &n, id);
        }
    }
    /// The line a name means at `p`: the nearest above, else the first below.
    pub(super) fn means(&self, name: &str, p: usize) -> Option<usize> {
        let list = self.defs.get(name)?;
        let i = list.partition_point(|x| self.at(*x) < p);
        if i > 0 {
            return Some(self.at(list[i - 1]));
        }
        list.iter().map(|x| self.at(*x)).find(|q| *q != p)
    }
    /// The lines a name at `p` can matter to when it comes, goes or changes. `here`: it is there
    /// now.
    fn reach(&self, name: &str, p: usize, here: bool) -> Range<usize> {
        let (mut from, mut to) = (0, self.len());
        if let Some(list) = self.defs.get(name) {
            let i = list.partition_point(|x| self.at(*x) < p);
            if i > 0 {
                from = if here { p + 1 } else { p };
            }
            if let Some(next) = list[i..].iter().map(|x| self.at(*x)).find(|q| *q != p || !here) {
                to = next + 1;
            }
        }
        from..to
    }
    /// All of `map` that a name at `p` matters to. The first line with a name looks for the same
    /// name below it, so the second one matters to the first.
    pub(super) fn users(
        &self,
        map: &HashMap<Arc<str>, Vec<u32>>,
        key: &str,
        name: &str,
        p: usize,
        here: bool,
        out: &mut Vec<usize>,
    ) {
        if let Some(first) =
            self.defs.get(name).filter(|l| l.partition_point(|x| self.at(*x) < p) == 1).map(|l| self.at(l[0]))
        {
            self.within(map.get(key), first..first + 1, out);
        }
        self.within(map.get(key), self.reach(name, p, here), out);
    }
    pub(super) fn within(&self, list: Option<&Vec<u32>>, r: Range<usize>, out: &mut Vec<usize>) {
        let Some(list) = list else { return };
        let i = list.partition_point(|x| self.at(*x) < r.start);
        out.extend(list[i..].iter().map(|x| self.at(*x)).take_while(|p| *p < r.end));
    }

    pub(super) fn stale(&self, p: usize) {
        let mut blocks = lock(&self.blocks);
        let mut at = 0;
        for b in blocks.iter_mut() {
            at += b.len;
            if p < at {
                b.all = None;
                break;
            }
        }
        let mut above = lock(&self.above);
        if above.as_ref().is_some_and(|a| a.0 > p) {
            *above = None;
        }
    }
    pub(super) fn resize(&self, at: usize, gone: usize, new: usize) {
        *lock(&self.above) = None;
        let mut blocks = lock(&self.blocks);
        let (mut from, mut left) = (0, gone);
        for b in blocks.iter_mut() {
            if left == 0 {
                break;
            }
            let end = from + b.len;
            if at < end {
                let n = left.min(end - at);
                b.len -= n;
                b.all = None;
                left -= n;
                from = end - n;
            } else {
                from = end;
            }
        }
        let mut from = 0;
        let mut place = blocks.len();
        for (i, b) in blocks.iter().enumerate() {
            if at <= from + b.len {
                place = i;
                break;
            }
            from += b.len;
        }
        if new > 0 {
            if new <= BLOCK
                && let Some(b) = blocks.get_mut(place)
            {
                b.len += new;
                b.all = None;
            } else {
                blocks.splice(
                    place..place,
                    (0..new.div_ceil(BLOCK)).map(|k| Block { len: BLOCK.min(new - k * BLOCK), all: None }),
                );
                if from != at && place > 0 {
                    *blocks = (0..self.len().div_ceil(BLOCK))
                        .map(|k| Block { len: BLOCK.min(self.len() - k * BLOCK), all: None })
                        .collect();
                }
            }
        }
        blocks.retain(|b| b.len > 0);
        if let Some(i) = blocks.iter().position(|b| b.len > 2 * BLOCK) {
            let half = blocks[i].len / 2;
            blocks[i].len -= half;
            blocks[i].all = None;
            blocks.insert(i + 1, Block { len: half, all: None });
        }
        // When a block was split, the lines of a new note are not all counted: starts over.
        if blocks.iter().map(|b| b.len).sum::<usize>() != self.len() {
            *blocks = (0..self.len().div_ceil(BLOCK))
                .map(|k| Block { len: BLOCK.min(self.len() - k * BLOCK), all: None })
                .collect();
        }
    }
    fn count(&self, r: Range<usize>, lines: &[Line], all: &mut All) {
        for p in r {
            if self.flags[p] & ITEM != 0 {
                all.items += 1;
            }
            if let Some(Line { tick: Some(t), .. }) = lines.get(p) {
                all.ticks += 1;
                all.ticked += u32::from(*t);
            }
            if let Some(part) = self.sum(p).and_then(|s| s.part.as_ref()) {
                all.add(part, 1);
            }
        }
    }
    /// The total of the lines `r`.
    pub(super) fn over(&self, r: Range<usize>, lines: &[Line]) -> All {
        let mut all = All::default();
        let mut blocks = lock(&self.blocks);
        let mut at = 0;
        for b in blocks.iter_mut() {
            let (from, to) = (at, at + b.len);
            at = to;
            if to <= r.start {
                continue;
            }
            if from >= r.end {
                break;
            }
            if from >= r.start && to <= r.end {
                if b.all.is_none() {
                    let mut x = All::default();
                    self.count(from..to, lines, &mut x);
                    b.all = Some(x);
                }
                if let Some(x) = &b.all {
                    all.join(x);
                }
            } else {
                self.count(from.max(r.start)..to.min(r.end), lines, &mut all);
            }
        }
        all
    }
    pub(super) fn above(&self, p: usize, lines: &[Line]) -> All {
        let mut had = lock(&self.above);
        if let Some((at, all)) = had.as_mut()
            && *at <= p
            && p - *at < 2 * BLOCK
        {
            self.count(*at..p, lines, all);
            *at = p;
            return all.clone();
        }
        let all = self.over(0..p, lines);
        *had = Some((p, all.clone()));
        all
    }
}
pub(super) fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
