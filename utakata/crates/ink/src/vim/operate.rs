//! The operators, which take a movement or an object: copying, deleting, changing, indenting and
//! the case of letters.
use super::{
    Vim,
    go::{Kind, at_column, breaks, column, first_word},
    read::{Command, What},
};
use crate::{Act, Caret, Ink, keys::Heard, list, walk::*};
use std::ops::Range;

impl Vim {
    pub(super) fn operate(&mut self, ink: &mut Ink, op: char, what: &What, c: &Command, out: &mut Heard) {
        let t = ink.text();
        let p = self.here;
        let (r, whole) = match what {
            _ if matches!(what, What::Lines) || matches!(what, What::Go(k, _) if k == "_") => {
                let mut l = line_start(t, p);
                for i in 1..c.count.unwrap_or(1) {
                    let m = line_after(t, l);
                    if m >= t.len() && !(t.ends_with('\n') && l < t.len()) {
                        if i == 1 {
                            return;
                        }
                        break;
                    }
                    l = m;
                }
                let s = if op == 'y' || c.count.is_some_and(|n| n > 1) { p } else { p.min(first_word(t, p)) };
                (s..l.max(s), true)
            }
            What::Object(how, o) => match self.object(t, p, *how, *o, c.count.unwrap_or(1)) {
                Some(r) => r,
                None => return,
            },
            What::Go(key, arg) => {
                let Some((q, kind)) = self.go(t, p, key, arg, c.count, Some(op)) else { return };
                let (s, mut e) = (p.min(q), p.max(q));
                match kind {
                    Kind::Lines => (s..e, true),
                    Kind::On => {
                        if !breaks(t, e) {
                            e = next(t, e);
                        }
                        self.wider(t, op, s..e)
                    }
                    // Up to the beginning of a line means up to the end of the one before it.
                    Kind::Before if e > s && line_start(t, e) == e && t[s..e].contains('\n') => {
                        let last = line_end(t, e - 1);
                        if t[line_start(t, s)..s].trim().is_empty() {
                            (s..line_start(t, e - 1), true)
                        } else {
                            self.wider(t, op, s..last.max(s))
                        }
                    }
                    Kind::Before => self.wider(t, op, s..e),
                }
            }
            What::Lines | What::Other(..) => return,
        };
        // Indenting with `$`, `g_` or `|` keeps their column for the next step up or down.
        let kept = matches!(what, What::Go(k, _) if matches!(k.as_str(), "$" | "g_" | "|")) && matches!(op, '>' | '<');
        self.column = self.column.filter(|_| kept);
        self.worked = true;
        self.apply(ink, op, r, whole, c.reg, 1, out);
    }
    /// Deleting more than one line with nothing left beside it deletes the lines themselves.
    fn wider(&self, t: &str, op: char, r: Range<usize>) -> (Range<usize>, bool) {
        let lines = op == 'd'
            && t[r.clone()].contains('\n')
            && t[line_start(t, r.start)..r.start].trim().is_empty()
            && t[r.end..line_end(t, r.end)].trim().is_empty();
        if lines {
            (r.start..if line_start(t, r.end) == r.end { r.end } else { prev(t, r.end) }, true)
        } else {
            (r, false)
        }
    }

    /// With `whole`, everything from the line where `r` begins to the line where it ends.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply(
        &mut self,
        ink: &mut Ink,
        op: char,
        r: Range<usize>,
        whole: bool,
        reg: Option<char>,
        times: usize,
        out: &mut Heard,
    ) {
        let t = ink.text();
        let full = if whole { line_start(t, r.start)..line_after(t, r.end) } else { r.clone() };
        let mut text = t[full.clone()].to_string();
        let last = whole && line_end(t, r.end) == t.len();
        if last {
            text.push('\n');
        }
        let col =
            if whole || matches!(op, '>' | '<') { self.column.unwrap_or_else(|| column(t, self.here)) } else { 0 };
        match op {
            'y' => {
                if !text.is_empty() {
                    self.keep(reg, text, whole, out);
                }
                self.stand(ink, r.start);
            }
            'd' => {
                if full.is_empty() && !(last && full.start > 0) {
                    return;
                }
                self.keep(reg, text, whole, out);
                let cut = if last && full.start > 0 { full.start - 1..full.end } else { full.clone() };
                out.edits.extend(ink.change(vec![(cut, String::new())]));
                let t = ink.text();
                let to = if whole {
                    let l = line_start(t, full.start.min(t.len()));
                    at_column(t, l, col)
                } else {
                    full.start
                };
                self.stand(ink, to);
            }
            'c' => {
                let cut = if whole {
                    let s = full.start;
                    s + list::indent(t, s)..line_end(t, r.end)
                } else {
                    full
                };
                let at = cut.start;
                if !text.is_empty() {
                    self.keep(reg, text, whole, out);
                }
                if !cut.is_empty() {
                    out.edits.extend(ink.change(vec![(cut, String::new())]));
                }
                self.begin(ink, at, 1);
                self.set_in = whole;
            }
            '>' | '<' => {
                let s = line_start(t, r.start);
                let left = t.len() - line_end(t, r.end);
                // A slip in the count should not indent a note by miles.
                for _ in 0..times.min(100) {
                    let t = ink.text();
                    let e = (t.len() - left).max(s);
                    // Empty lines are not indented.
                    if t[s..e].trim().is_empty() {
                        break;
                    }
                    ink.choose(&[Caret::over(s..e)]);
                    let edits = ink.act(if op == '>' { Act::In } else { Act::Out }, &|_, _| None);
                    if edits.is_empty() {
                        break;
                    }
                    out.edits.extend(edits);
                }
                let t = ink.text();
                let to = at_column(t, line_start(t, s), col);
                self.stand(ink, to);
            }
            'u' | 'U' | '~' => {
                let new: String = match op {
                    'u' => text_of(t, &full).to_lowercase(),
                    'U' => text_of(t, &full).to_uppercase(),
                    _ => other_case(text_of(t, &full)),
                };
                let to = r.start;
                if new != t[full.clone()] {
                    out.edits.extend(ink.change(vec![(full, new)]));
                }
                self.stand(ink, to);
            }
            _ => {}
        }
    }
}

fn text_of<'a>(t: &'a str, r: &Range<usize>) -> &'a str {
    &t[r.clone()]
}
pub(super) fn other_case(s: &str) -> String {
    s.chars()
        .flat_map(|c| -> Vec<char> {
            if c.is_uppercase() { c.to_lowercase().collect() } else { c.to_uppercase().collect() }
        })
        .collect()
}
