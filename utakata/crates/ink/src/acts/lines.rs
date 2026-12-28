//! Acts on whole lines and list items, with what belongs under them: moving, doubling, setting in
//! and out, carrying and ticking.
use super::{Part, wide};
use crate::{
    Caret, Ink,
    list::{self, Count, blank, item, lines, width},
    text::{Change, moved},
    walk::*,
};
use std::ops::Range;

/// A change that indents or outdents a line to this width, keeping as much of its tabs and spaces
/// as fits.
fn set_in(t: &str, line: usize, wide: usize, tabs: bool) -> Change {
    let old = &t[line..line + list::indent(t, line)];
    let mut keep = 0;
    while keep < old.len() && width(&old[..keep + 1]) <= wide {
        keep += 1;
    }
    let (mut new, mut w) = (String::new(), width(&old[..keep]));
    while tabs && w / 4 * 4 + 4 <= wide {
        new.push('\t');
        w = w / 4 * 4 + 4;
    }
    new.extend(std::iter::repeat_n(' ', wide - w));
    Change { at: line + keep, old: old[keep..].into(), new }
}
fn tabs(t: &str, line: usize) -> bool {
    let has = |l: usize| t[l..l + list::indent(t, l)].contains('\t');
    has(line) || (line > 0 && has(line_start(t, line - 1))) || has(line_after(t, line))
}

impl Ink {
    /// All lines the carets are in, each once.
    fn touched(&self) -> Vec<usize> {
        let mut all: Vec<usize> = self.carets.iter().flat_map(|c| lines(self.text(), c.range())).collect();
        all.dedup();
        all
    }

    /// Swaps two neighbouring blocks of lines, `s..m` and `m..e`. Returns where a position went.
    fn swap_lines(&mut self, s: usize, m: usize, e: usize) -> impl Fn(usize) -> usize + use<> {
        let t = self.text();
        let (a, b) = (&t[s..m], &t[m..e]);
        // The last line may have no line break; then it takes the one of the other block.
        let bare = !b.ends_with('\n');
        let turn = if a.len() <= b.len() {
            let new = if bare { format!("\n{}", &a[..a.len() - 1]) } else { a.to_string() };
            vec![Change { at: s, old: a.into(), new: String::new() }, Change { at: e, old: String::new(), new }]
        } else {
            let new = if bare { format!("{b}\n") } else { b.to_string() };
            let from = m - bare as usize;
            vec![
                Change { at: s, old: String::new(), new },
                Change { at: from, old: t[from..e].into(), new: String::new() },
            ]
        };
        let (la, lb, len) = (m - s, e - m + bare as usize, e);
        let to = move |p: usize| {
            if p < s || p > len || (p == len && !bare) {
                p
            } else if p < m {
                (p + lb).min(len)
            } else {
                p - la
            }
        };
        let numbers = |l: usize| item(t, l).and_then(|i| i.number).map(|n| (n.0, wide(t, l)));
        let (x, y) = (numbers(s), numbers(m));
        for c in &mut self.carets {
            // A selection up to the start of the next lines ends with its own.
            let r = c.range();
            let (x, y) = if r.is_empty() {
                (to(r.start), to(r.start))
            } else {
                let last = r.end - 1;
                (to(r.start), (to(last) + 1).min(len))
            };
            *c = if c.at < c.from { Caret { at: x, from: y } } else { Caret { at: y, from: x } };
        }
        self.put(turn);
        let mut spots = vec![];
        match (x, y) {
            (Some((n, w)), Some((_, v))) if w == v => spots.push(Count { line: s, first: Some(n), until: e }),
            _ => {
                // They move to another place in the tree: each counts on from what is before it.
                if y.is_some() {
                    spots.push(Count { line: s, first: None, until: s });
                }
                if x.is_some() {
                    spots.push(Count { line: to(s), first: None, until: s });
                }
                if e < self.text().len() {
                    spots.push(Count { line: e, first: None, until: e });
                }
            }
        }
        let before = self.turns.len();
        if self.ways.points {
            self.count(spots);
        }
        // Numbers that got longer or shorter move what is behind them.
        let counted = self.turns[before..].concat();
        move |p: usize| moved(&counted, to(p), false)
    }

    pub(super) fn move_lines(&mut self, up: bool) {
        let t = self.text();
        let mut runs: Vec<Range<usize>> = vec![];
        for l in self.touched() {
            let e = self.end_of(l);
            match runs.last_mut() {
                Some(r) if l <= r.end && l != t.len() => r.end = r.end.max(e),
                _ => runs.push(l..e),
            }
        }
        // The empty line after the last line break cannot be moved.
        runs.retain(|r| r.start < r.end);
        if up {
            let mut top = 0;
            for n in 0..runs.len() {
                let (t, s, e) = (self.text(), runs[n].start, runs[n].end);
                if s <= top {
                    top = e;
                    continue;
                }
                let mut to = line_start(t, s - 1);
                let is = |l: usize| self.ways.points && item(t, l).is_some();
                if is(s)
                    && wide(t, to) > wide(t, s)
                    && let Some(b) = list::sibling_before(t, s)
                {
                    to = b.line;
                }
                let to = to.max(top);
                let place = self.swap_lines(to, s, e);
                // What was above begins now where these end.
                top = place(to);
                for r in &mut runs[n + 1..] {
                    *r = place(r.start)..place(r.end);
                }
            }
        } else {
            let mut bottom = None;
            for r in runs.into_iter().rev() {
                let t = self.text();
                let floor = bottom.unwrap_or(t.len());
                if r.end >= floor {
                    bottom = Some(r.start);
                    continue;
                }
                let own = self.ways.points && item(t, r.start).is_some() && wide(t, r.end) == wide(t, r.start);
                let to = if own { list::below(t, r.end) } else { line_after(t, r.end) }.min(floor);
                if t[r.end..to].is_empty() {
                    bottom = Some(r.start);
                    continue;
                }
                bottom = Some(self.swap_lines(r.start, r.end, to)(r.start));
            }
        }
    }

    pub(super) fn double(&mut self) {
        let t = self.text();
        if self.carets.iter().any(|c| !c.is_empty()) {
            let parts = self
                .carets
                .iter()
                .map(|c| {
                    let r = c.range();
                    let s = t[r.clone()].to_string();
                    let caret = if c.at < c.from { (0, s.len()) } else { (s.len(), 0) };
                    Part { at: r.end..r.end, with: s, caret }
                })
                .collect();
            return self.parts(parts);
        }
        let turn: Vec<_> = self
            .touched()
            .into_iter()
            .map(|l| {
                let e = line_after(t, l);
                let s = &t[l..e];
                Change { at: l, old: String::new(), new: if s.ends_with('\n') { s.into() } else { format!("{s}\n") } }
            })
            .collect();
        self.put_and_carry(turn);
        if self.ways.points {
            let t = self.text();
            let spots = self
                .touched()
                .into_iter()
                .filter(|l| item(t, *l).is_some_and(|i| i.number.is_some()))
                .map(|line| Count { line, first: None, until: line })
                .collect();
            self.count(spots);
        }
    }

    /// Each touched line with everything nested below it, without the lines another one already
    /// covers.
    fn tops(&self) -> Vec<Range<usize>> {
        let mut out: Vec<Range<usize>> = vec![];
        for l in self.touched() {
            if out.last().is_some_and(|r| l < r.end) {
                continue;
            }
            out.push(l..self.end_of(l));
        }
        out
    }
    /// Whether this line is an item. In a note that is a list, every line is one but the first.
    fn is_item(&self, l: usize) -> bool {
        let t = self.text();
        self.ways.points && (item(t, l).is_some() || self.ways.list && l > 0)
    }
    pub(crate) fn wide_at(&self, l: usize) -> usize {
        wide(self.text(), l)
    }
    pub(crate) fn own_item(&self, l: usize) -> Option<usize> {
        (self.is_item(l) && !blank(self.text(), l)).then(|| self.end_of(l))
    }
    /// The end of the line and all that is nested below it.
    fn end_of(&self, l: usize) -> usize {
        let t = self.text();
        if self.is_item(l) { list::deeper(t, l) } else { line_after(t, l) }
    }

    /// The indents that an item may get if it is put before the line at `to`, from the outermost on.
    pub(crate) fn rungs_at(&self, line: usize, to: usize) -> Vec<(usize, usize)> {
        let (t, end) = (self.text(), self.end_of(line));
        // The lines above and below, as if the item were gone.
        let full = |l: &usize| !(line..end).contains(l) && !blank(t, *l);
        let mut above = to;
        let above = loop {
            if above == 0 {
                break None;
            }
            above = line_start(t, above - 1);
            if full(&above) {
                break Some(above);
            }
        };
        let mut next = to;
        while next < t.len() && !full(&next) {
            next = line_after(t, next);
        }
        let least = if next < t.len() && self.is_item(next) { wide(t, next) } else { 0 };
        let Some(above) = above.filter(|l| self.is_item(*l)) else { return vec![(0, 0)] };
        let mut all = vec![item(t, above).map_or(wide(t, above) + self.ways.step.max(1), |i| i.inner), wide(t, above)];
        let mut l = above;
        while wide(t, l) > 0 && l > 0 {
            l = line_start(t, l - 1);
            if !blank(t, l) && self.is_item(l) && wide(t, l) < all[all.len() - 1] {
                all.push(wide(t, l));
            }
        }
        // What is below must not lose the item it belongs to.
        let mut all: Vec<(usize, usize)> = all.into_iter().rev().enumerate().collect();
        let deepest = all[all.len() - 1];
        all.retain(|r| r.1 >= least);
        if all.is_empty() {
            all.push(deepest);
        }
        all
    }
    /// Puts an item and all below it before the line at `to`, this far in.
    pub(super) fn carry(&mut self, line: usize, to: usize, inner: usize) {
        let t = self.text();
        let (line, end) = (line_start(t, snug(t, line)), self.end_of(line_start(t, snug(t, line))));
        let to = if to >= t.len() { t.len() } else { line_start(t, snug(t, to)) };
        if line >= end || !self.is_item(line) {
            return;
        }
        let line = if to < line {
            let place = self.swap_lines(to, line, end);
            place(line)
        } else if to > end {
            let place = self.swap_lines(line, end, to);
            place(line)
        } else {
            line
        };
        let (t, was) = (self.text(), wide(self.text(), line));
        if was == inner {
            return;
        }
        let r = line..self.end_of(line);
        let mut turn = vec![];
        self.each_line(r.clone(), |l, w| turn.push(set_in(t, l, (w + inner).saturating_sub(was), false)));
        self.put_and_count(turn, vec![r]);
    }

    pub(super) fn set_lines_in(&mut self) {
        let t = self.text();
        let is = |l: usize| self.is_item(l);
        if self.carets.iter().all(|c| c.is_empty() && !is(line_start(t, c.at))) {
            let step = self.ways.step.max(1);
            let parts = self
                .carets
                .iter()
                .map(|c| {
                    let line = line_start(t, c.at);
                    if tabs(t, line) && t[line..c.at].trim().is_empty() {
                        return Part::new(c.range(), "\t".into());
                    }
                    Part::new(c.range(), " ".repeat(step - t[line..c.at].chars().count() % step))
                })
                .collect();
            return self.parts(parts);
        }
        let mut turn: Vec<Change> = vec![];
        let mut spots = vec![];
        // Neighbours are indented together, under the same item above.
        let mut last: Option<(usize, usize, usize)> = None;
        for r in self.tops() {
            if blank(t, r.start) && !is(r.start) {
                continue;
            }
            let w = wide(t, r.start);
            let by = match last {
                Some((end, was, by)) if end == r.start && was == w => by,
                _ if !is(r.start) => self.ways.step.max(1),
                _ => list::sibling_before(t, r.start).map_or(self.ways.step.max(1), |b| b.inner - w),
            };
            let tabbed = tabs(t, r.start);
            let by = if tabbed { by.max(4) } else { by };
            last = Some((r.end, w, by));
            self.each_line(r.clone(), |l, w| turn.push(set_in(t, l, w + by, tabbed)));
            if is(r.start) {
                spots.push(r);
            }
        }
        self.put_and_count(turn, spots);
    }

    pub(super) fn set_lines_out(&mut self) {
        let t = self.text();
        let is = |l: usize| self.is_item(l);
        let (mut turn, mut spots) = (vec![], vec![]);
        let mut last: Option<(usize, usize, usize)> = None;
        for r in self.tops() {
            let w = wide(t, r.start);
            if w == 0 {
                continue;
            }
            let to = match last {
                Some((end, was, to)) if end == r.start && was == w => to,
                _ if item(t, r.start).is_some() && self.ways.points => {
                    list::parent(t, r.start).map_or(0, |p| wide(t, p.line))
                }
                _ => w.saturating_sub(if t[r.start..].starts_with('\t') { 4 } else { self.ways.step.max(1) }),
            };
            last = Some((r.end, w, to));
            let tabbed = tabs(t, r.start);
            self.each_line(r.clone(), |l, v| turn.push(set_in(t, l, v.saturating_sub(w - to), tabbed)));
            if is(r.start) {
                spots.push(r);
            }
        }
        self.put_and_count(turn, spots);
    }

    fn each_line(&self, r: Range<usize>, mut f: impl FnMut(usize, usize)) {
        let t = self.text();
        let mut l = r.start;
        while l < r.end {
            if !blank(t, l) || l == r.start {
                f(l, wide(t, l));
            }
            l = line_after(t, l);
        }
    }

    /// These lines and what follows them are at another place in the list now: renumbers both.
    fn put_and_count(&mut self, turn: Vec<Change>, tops: Vec<Range<usize>>) {
        let to = |p: usize| moved(&turn, p, false);
        let spots = tops
            .iter()
            .flat_map(|r| [to(r.start), to(r.end)])
            .map(|line| Count { line, first: None, until: line })
            .collect();
        self.put_and_carry(turn);
        self.count(spots);
    }

    pub(super) fn tick(&mut self) {
        let t = self.text();
        let mut all = self.touched();
        if all.len() > 1 {
            all.retain(|l| !blank(t, *l));
        }
        let state = |l: usize| item(t, l).and_then(|i| i.tick);
        let missing = all.iter().any(|l| state(*l).is_none()) && !self.ways.list;
        let to = !all.iter().all(|l| state(*l).is_some_and(|s| s.1));
        let mut turn = vec![];
        for l in &all {
            let sign = if to && !missing { "x" } else { " " };
            match item(t, *l) {
                Some(i) if i.tick.is_some() => {
                    if !missing && let Some((p, _)) = i.tick {
                        turn.push(Change { at: p, old: t[p..p + 1].into(), new: sign.into() });
                    }
                }
                Some(i) => turn.push(Change { at: i.head, old: String::new(), new: format!("[{sign}] ") }),
                None => {
                    turn.push(Change { at: l + list::indent(t, *l), old: String::new(), new: format!("- [{sign}] ") })
                }
            }
        }
        let mut at: Vec<usize> = all.iter().map(|l| moved(&turn, *l, false)).collect();
        self.put_and_carry(turn);
        if !self.ways.ticked_last || missing {
            return;
        }
        for i in 0..at.len() {
            let (t, l) = (self.text(), at[i]);
            let ticked = |i: &list::Item| i.tick.is_some_and(|k| k.1);
            let end = list::below(t, l);
            let (s, m, e) = if to {
                let mut last = l;
                while let Some(n) = list::sibling_after(t, last) {
                    last = n.line;
                }
                (l, end, list::below(t, last))
            } else {
                let mut first = l;
                while let Some(b) = list::sibling_before(t, first).filter(ticked) {
                    first = b.line;
                }
                (first, l, end)
            };
            if s >= m || m >= e {
                continue;
            }
            let to = self.swap_lines(s, m, e);
            for p in &mut at {
                *p = to(*p);
            }
        }
    }
}
