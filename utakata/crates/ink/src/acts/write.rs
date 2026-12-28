//! Typing, Enter, deleting, marks around words and pasting: what changes the text at the carets.
use super::{Part, wide};
use crate::{
    Caret, Ink, Seen, To, clean,
    list::{self, Count, blank, item, lines},
    text::{Change, moved},
    walk::*,
};
use std::ops::Range;

/// The pair that goes round a selection when one of them is typed over it.
fn pair(s: &str) -> Option<(&'static str, &'static str)> {
    Some(match s {
        "(" => ("(", ")"),
        "[" => ("[", "]"),
        "{" => ("{", "}"),
        "\"" => ("\"", "\""),
        "'" => ("'", "'"),
        "`" => ("`", "`"),
        "“" => ("“", "”"),
        "‘" => ("‘", "’"),
        "«" => ("«", "»"),
        "„" => ("„", "“"),
        "*" => ("*", "*"),
        "_" => ("_", "_"),
        "~" => ("~", "~"),
        _ => return None,
    })
}

impl Ink {
    pub(super) fn write(&mut self, s: String) {
        if self.ways.around
            && self.carets.iter().any(|c| !c.is_empty())
            && let Some((a, z)) = pair(&s)
        {
            let t = self.text();
            let parts = self
                .carets
                .iter()
                .map(|c| {
                    let r = c.range();
                    let inner = (a.len(), a.len() + r.len());
                    let with = format!("{a}{}{z}", &t[r.clone()]);
                    Part { at: r, with, caret: if c.at < c.from { inner } else { (inner.1, inner.0) } }
                })
                .collect();
            return self.parts(parts);
        }
        self.parts(
            self.carets
                .iter()
                .map(|c| {
                    self.closing(c, &s).or_else(|| self.boxed(c, &s)).unwrap_or_else(|| Part::new(c.range(), s.clone()))
                })
                .collect(),
        );
        self.count_after_loss();
    }

    /// In code, a closing bracket that begins its line stands under the line that opened it.
    fn closing(&self, c: &Caret, s: &str) -> Option<Part> {
        let open = match s {
            "}" => '{',
            ")" => '(',
            "]" => '[',
            _ => return None,
        };
        let (t, r) = (self.text(), c.range());
        let line = line_start(t, r.start);
        if self.ways.points || !r.is_empty() || r.start == line || !blank(&t[..r.start], line) {
            return None;
        }
        let (here, mut above) = (wide(t, line), line);
        while above > 0 {
            above = line_start(t, above - 1);
            if blank(t, above) || wide(t, above) >= here {
                continue;
            }
            let end = line_end(t, above);
            let lead = above..above + list::indent(t, above);
            return t[above..end]
                .trim_end()
                .ends_with(open)
                .then(|| Part::new(line..r.start, format!("{}{s}", &t[lead])));
        }
        None
    }

    /// "[]" and a space at the beginning of a line is a box, as many write it.
    fn boxed(&self, c: &Caret, s: &str) -> Option<Part> {
        let (t, r) = (self.text(), c.range());
        if s != " " || !self.ways.points || !r.is_empty() {
            return None;
        }
        let line = line_start(t, r.start);
        let point = line + list::indent(t, line);
        let before = t.get(point..r.start)?.strip_suffix("[]")?;
        let bare = before.is_empty();
        if !bare && item(&t[..r.start - 2], line).is_none_or(|i| i.head != r.start - 2) {
            return None;
        }
        Some(Part::new(r.start - 2..r.start, if bare { "- [ ] " } else { "[ ] " }.into()))
    }

    pub(super) fn enter(&mut self) {
        let t = self.text();
        let mut numbered = vec![false; self.carets.len()];
        let parts = self
            .carets
            .iter()
            .zip(&mut numbered)
            .map(|(c, numbered)| {
                let r = c.range();
                let line = line_start(t, r.start);
                let end = line_end(t, r.end);
                let lead = list::indent(t, line);
                let Some(it) = item(t, line).filter(|i| self.ways.points && r.start >= i.head) else {
                    // In a note that is a list, an empty line goes one step out first.
                    if self.ways.list && r.is_empty() && lead > 0 && r.start == end && blank(t, line) {
                        return Part::new(line..end, " ".repeat(wide(t, line).saturating_sub(self.ways.step.max(1))));
                    }
                    // Keeps the indent of this line.
                    return Part::new(r.clone(), format!("\n{}", &t[line..(line + lead).min(r.start)]));
                };
                if t[it.head..end].trim().is_empty() && r.is_empty() {
                    // Enter in an empty item ends the list, or outdents it one step.
                    let with = match list::parent(t, line).filter(|_| lead > 0) {
                        Some(p) => {
                            *numbered = p.number.is_some();
                            format!("{}{}", &t[p.line..p.point], list::point_after(t, &p, None))
                        }
                        None => String::new(),
                    };
                    return Part::new(line..end, with);
                }
                let at = r.start..r.end + t[r.end..end].bytes().take_while(|b| *b == b' ').count();
                // If it has nested items, the new one is the first of them.
                let next = line_after(t, r.end);
                let under = (at.end == end && next < t.len() && !blank(t, next) && wide(t, next) > wide(t, line))
                    .then(|| item(t, next))
                    .flatten();
                let like = under.as_ref().unwrap_or(&it);
                *numbered = like.number.is_some();
                let mut number = under.as_ref().and_then(|u| u.number).map(|n| n.0);
                if under.is_none()
                    && let (Some((n, _)), Some(Some((m, _)))) =
                        (it.number, list::sibling_after(t, line).map(|i| i.number))
                    && n == m
                {
                    // Some write 1. 1. 1. and let the renderer count.
                    (*numbered, number) = (false, Some(n));
                }
                let new = format!("\n{}{}", &t[like.line..like.point], list::point_after(t, like, number));
                // Before the first word it makes room above: the tick goes along with the words.
                if let Some((p, true)) = it.tick.filter(|_| r.is_empty() && r.start == it.head) {
                    return Part::new(p..at.end, format!(" ] {}", new.replacen("[ ]", "[x]", 1)));
                }
                Part::new(at, new)
            })
            .collect();
        self.parts(parts);
        self.count_after_loss();
        let t = self.text();
        let spots = self
            .carets
            .iter()
            .zip(&numbered)
            .filter(|n| *n.1)
            .filter_map(|(c, _)| {
                let line = line_start(t, c.at);
                Some(Count { line, first: Some(item(t, line)?.number?.0), until: line })
            })
            .collect::<Vec<_>>();
        // Several new items in one list follow each other.
        let spots =
            spots.iter().enumerate().map(|(i, s)| Count { first: if i == 0 { s.first } else { None }, ..*s }).collect();
        self.count(spots);
    }

    pub(super) fn erase(&mut self, to: To, seen: &dyn Seen) {
        let t = self.text();
        // Backspace right behind a nested bullet or number, or in front of the number, sets the item out one step,
        // with all below it, and it gets the number that is its turn there.
        let nested = |c: &Caret| {
            item(t, line_start(t, c.at)).is_some_and(|i| {
                (i.head == c.at || i.number.is_some() && i.tick.is_none() && i.point == c.at)
                    && i.point > i.line
                    && list::parent(t, i.line).is_some()
            })
        };
        if to == To::Left && self.ways.points && self.carets.iter().all(|c| c.is_empty() && nested(c)) {
            return self.set_lines_out();
        }
        let parts = self
            .carets
            .iter()
            .map(|c| {
                let r = c.range();
                if !r.is_empty() {
                    return Part::new(r, String::new());
                }
                let p = r.start;
                // Right behind a bullet, Backspace removes the bullet or outdents it one step.
                if to == To::Left
                    && self.ways.points
                    && let Some(i) = item(t, line_start(t, p))
                    && i.head == p
                {
                    return match list::parent(t, i.line).filter(|_| i.point > i.line) {
                        Some(up) => {
                            Part::new(i.line..i.point, t[up.line..up.point].to_string()).behind(&t[i.point..i.head])
                        }
                        None => Part::new(i.point..i.head, String::new()),
                    };
                }
                // In a list without bullets the indent is not seen: it goes one step at a time.
                if to == To::Left
                    && self.ways.list
                    && self.unseen(line_start(t, p)).is_some_and(|u| u.end == p)
                    && item(t, line_start(t, p)).is_none()
                {
                    let line = line_start(t, p);
                    return Part::new(line..p, " ".repeat(wide(t, line).saturating_sub(self.ways.step.max(1))));
                }
                // At the end of a line, the words of the next one come up without their bullet.
                if matches!(to, To::Right | To::WordRight | To::LineEnd)
                    && self.ways.points
                    && p < t.len()
                    && line_end(t, p) == p
                    && !blank(t, line_start(t, p))
                {
                    let next = line_after(t, p);
                    if let Some(i) = item(t, next) {
                        return Part::new(p..i.head, String::new());
                    }
                }
                let q = match to {
                    To::WordLeft => erase_left(t, p),
                    To::WordRight => erase_right(t, p),
                    // At the start or end of the line only the line break is left to delete.
                    To::LineStart if line_start(t, p) == p => prev(t, p),
                    To::LineEnd if line_end(t, p) == p => next(t, p),
                    _ => self.target(p, to, seen, if matches!(to, To::Up | To::Down) { seen.x(p) } else { 0. }),
                };
                Part::new(p.min(q)..p.max(q), String::new())
            })
            .collect::<Vec<_>>();
        self.parts(parts);
        self.count_after_loss();
    }

    pub(super) fn around(&mut self, mark: &'static str) {
        let t = self.text();
        let n = mark.len();
        let Some(sign) = mark.bytes().next() else { return };
        // Three stars are one and two.
        let has = |left: usize, right: usize| {
            let n_same = left.min(right);
            if matches!(sign, b'*' | b'_') {
                if n == 1 { n_same == 1 || n_same == 3 } else { n_same >= n }
            } else {
                n_same >= n
            }
        };
        let before = |p: usize| t.as_bytes()[..p].iter().rev().take(3).take_while(|b| **b == sign).count();
        let behind = |p: usize| t.as_bytes()[p..].iter().take(3).take_while(|b| **b == sign).count();
        let mut pieces: Vec<Range<usize>> = vec![];
        for c in &self.carets {
            let r = c.range();
            if r.is_empty() {
                pieces.push(word_at(t, r.start));
                continue;
            }
            for l in lines(t, r.clone()) {
                let head = if self.ways.points { item(t, l).map_or(l, |i| i.head) } else { l };
                let (s, e) = (r.start.max(head), r.end.min(line_end(t, l)));
                if s >= e {
                    continue;
                }
                let words = &t[s..e];
                let s = s + words.len() - words.trim_start().len();
                pieces.push(s..(s + words.trim().len()));
            }
        }
        pieces.dedup();
        let is_space = |r: &Range<usize>| t[r.clone()].trim().is_empty();
        let inside = |r: &Range<usize>| r.len() > 2 * n && has(behind(r.start), before(r.end));
        let outside = |r: &Range<usize>| has(before(r.start), behind(r.end));
        let off = !pieces.is_empty() && pieces.iter().all(|r| inside(r) || outside(r));
        let mut turn: Vec<Change> = vec![];
        let mut between = vec![];
        for r in &pieces {
            let r = &if is_space(r) {
                let p = self.carets.iter().map(|c| c.at).find(|p| r.start <= *p && *p <= r.end).unwrap_or(r.start);
                p..p
            } else {
                r.clone()
            };
            let mut take = |at: usize, new: bool| {
                turn.push(if new {
                    Change { at, old: String::new(), new: mark.into() }
                } else {
                    Change { at, old: t[at..at + n].into(), new: String::new() }
                })
            };
            if off {
                if inside(r) {
                    take(r.start, false);
                    take(r.end - n, false);
                } else {
                    take(r.start - n, false);
                    take(r.end, false);
                }
            } else if !(inside(r) || outside(r)) {
                if r.is_empty() {
                    between.push(r.start);
                    turn.push(Change { at: r.start, old: String::new(), new: mark.repeat(2) });
                } else {
                    take(r.start, true);
                    take(r.end, true);
                }
            }
        }
        turn.sort_by_key(|c| c.at);
        let mut end = 0;
        turn.retain(|c| {
            let ok = c.at >= end;
            if ok {
                end = c.at + c.old.len();
            }
            ok
        });
        let starts: Vec<usize> = pieces.iter().map(|r| r.start).collect();
        for c in &mut self.carets {
            let r = c.range();
            let to = |p: usize, after: bool| moved(&turn, p, after);
            if r.is_empty() {
                let p = if between.contains(&r.start) {
                    to(r.start, false) + n
                } else {
                    to(r.start, starts.contains(&r.start))
                };
                *c = Caret::here(p);
            } else {
                let (s, e) = (to(r.start, true), to(r.end, false));
                *c = if c.at < c.from { Caret { at: s, from: e } } else { Caret { at: e, from: s } };
            }
        }
        self.put(turn);
    }

    pub(crate) fn paste(&mut self, s: &str) {
        let s = clean::plain(s);
        if s.is_empty() {
            return;
        }
        let t = self.text();
        // As many lines as carets: one for each.
        let many = self.carets.len();
        if many > 1 && s.trim_end_matches('\n').split('\n').count() == many {
            let parts = self.carets.iter().zip(s.split('\n')).map(|(c, l)| Part::new(c.range(), l.into())).collect();
            self.parts(parts);
            return self.count_after_loss();
        }
        if let Some(link) = clean::link(&s) {
            let named = |c: &Caret| {
                let w = &t[c.range()];
                !w.trim().is_empty() && !w.contains('\n') && clean::link(w).is_none()
            };
            let parts = self
                .carets
                .iter()
                .map(|c| {
                    Part::new(
                        c.range(),
                        if named(c) { format!("[{}]({link})", &t[c.range()]) } else { s.trim().into() },
                    )
                })
                .collect();
            return self.parts(parts);
        }
        let Some(items) = clean::list(&s).filter(|_| self.ways.points) else {
            self.parts(self.carets.iter().map(|c| Part::new(c.range(), s.clone())).collect());
            return self.count_after_loss();
        };
        let mut spots = vec![];
        let parts = self
            .carets
            .iter()
            .map(|c| {
                let r = c.range();
                let line = line_start(t, r.start);
                let end = line_end(t, r.end);
                let rest = !t[r.end..end].trim().is_empty();
                let write = |base: &str, like: Option<&list::Item>, first: bool| {
                    let mut out = String::new();
                    for (i, (w, point, words)) in items.iter().enumerate() {
                        if i > 0 || first {
                            out.push_str(base);
                            out.extend(std::iter::repeat_n(' ', *w));
                        }
                        match like.filter(|_| *w == 0) {
                            Some(l) => {
                                let own = list::point_after(t, l, None);
                                let (bare, boxed) = (own.trim_end_matches("[ ] "), l.tick.is_some());
                                let theirs = point.find('[').map(|b| &point[b..]);
                                out.push_str(bare);
                                out.push_str(theirs.unwrap_or(if boxed { "[ ] " } else { "" }));
                            }
                            None => out.push_str(point),
                        }
                        out.push_str(words);
                        if i + 1 < items.len() {
                            out.push('\n');
                        }
                    }
                    out
                };
                if t[line..r.start].trim().is_empty() {
                    let mut with = write(&t[line..r.start], None, false);
                    if rest {
                        with.push('\n');
                    }
                    return Part::new(r, with);
                }
                match item(t, line).filter(|i| r.start >= i.head) {
                    Some(i) if t[i.head..r.start].trim().is_empty() && !rest => {
                        // The empty item at the caret takes the first of them.
                        let with = write(&t[line..i.point], Some(&i), true);
                        if let Some((n, _)) = i.number {
                            spots.push((Some(n), 0));
                        }
                        Part::new(line..r.end, with)
                    }
                    Some(i) if !rest => {
                        if i.number.is_some() {
                            spots.push((None, 1));
                        }
                        Part::new(r, format!("\n{}", write(&t[line..i.point], Some(&i), true)))
                    }
                    // In the middle of words there is no place for a new item.
                    _ if items.len() == 1 => Part::new(r, items[0].2.clone()),
                    _ => Part::new(r, s.clone()),
                }
            })
            .collect::<Vec<_>>();
        let starts: Vec<usize> = parts.iter().map(|p| p.with.len()).collect();
        self.parts(parts);
        self.count_after_loss();
        if spots.is_empty() || self.carets.len() != 1 {
            return;
        }
        let (first, skip) = spots[0];
        let (t, until) = (self.text(), self.carets[0].at);
        let line = line_start(t, until - starts[0] + skip);
        self.count(vec![Count { line, first, until }]);
    }
}

impl Part {
    /// Puts the caret after `rest`, which follows and stays.
    fn behind(mut self, rest: &str) -> Part {
        self.caret.0 += rest.len();
        self.caret.1 += rest.len();
        self
    }
}
