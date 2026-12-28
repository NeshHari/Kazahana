//! Letters on the screen: where the next one goes, how wide it is, and which signs belong to the one
//! before.

use super::*;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// What stands for ` to ~ in the set for drawing lines.
const DRAWING: [char; 31] = [
    '◆', '▒', '␉', '␌', '␍', '␊', '°', '±', '␤', '␋', '┘', '┐', '┌', '└', '┼', '⎺', '⎻', '─', '⎼', '⎽', '├', '┤', '┴',
    '┬', '│', '≤', '≥', 'π', '≠', '£', '·',
];

fn regional(c: char) -> bool {
    ('\u{1f1e6}'..='\u{1f1ff}').contains(&c)
}
pub(super) fn width(c: char) -> usize {
    if regional(c) { 2 } else { c.width().unwrap_or(0).min(2) }
}
/// Whether it can belong to the character before it. Most cannot, and that is cheap to say.
fn may_join(c: char, wide: usize) -> bool {
    wide == 0
        || regional(c)
        || matches!(c,
            '\u{1f3fb}'..='\u{1f3ff}' | '\u{900}'..='\u{11ff}' | '\u{1700}'..='\u{1cff}' | '\u{a800}'..='\u{abff}'
            | '\u{11000}'..='\u{11fff}' | '\u{d7b0}'..='\u{d7ff}')
}

impl Screen {
    fn wearing(&mut self) -> u32 {
        match self.worn {
            Some(id) => id,
            None => {
                let pen = self.grid().pen;
                let id = self.book.style(pen);
                self.worn = Some(id);
                self.ground = Cell {
                    what: 0,
                    style: if pen.bg == 0 { 0 } else { self.book.style(Style { bg: pen.bg, ..Style::default() }) },
                };
                id
            }
        }
    }
    /// What is left behind where something is taken away: the ground the pen has now.
    pub fn bare(&mut self) -> Cell {
        self.wearing();
        self.ground
    }
    /// The last column for one who writes here.
    pub(super) fn edge(&self) -> usize {
        if self.grid().x > self.right { self.cols - 1 } else { self.right }
    }
    pub(super) fn text(&mut self, mut s: &[u8]) {
        self.last = s[s.len() - 1] as char;
        if self.sets[self.set] != 0 {
            return s.iter().for_each(|c| self.sign(*c as char));
        }
        let style = self.wearing();
        let (wraps, insert) = (self.wraps, self.inserts);
        while !s.is_empty() {
            if self.grid().pending && wraps {
                self.wrap();
            }
            let edge = self.edge();
            let x = self.grid().x;
            let n = s.len().min(edge - x + 1);
            if insert {
                self.push_right(n);
            }
            let bare = self.ground;
            let g = self.g();
            let cells = &mut g.rows[g.y].cells;
            part(cells, x, bare);
            part(cells, x + n, bare);
            for (cell, c) in cells[x..x + n].iter_mut().zip(s) {
                *cell = Cell { what: *c as u32, style };
            }
            g.pending = x + n > edge;
            g.x = if g.pending { edge } else { x + n };
            s = &s[n..];
            if g.pending && !wraps && !s.is_empty() {
                // Each of the rest is written over the last one.
                s = &s[s.len() - 1..];
            }
        }
    }
    fn wrap(&mut self) {
        let whole = self.right == self.cols - 1 && self.left == 0;
        let left = self.left;
        let g = self.g();
        g.pending = false;
        g.rows[g.y].on = whole;
        self.index();
        self.g().x = left;
    }
    /// One character that is not plain ASCII, or is drawn as another.
    pub(super) fn sign(&mut self, mut c: char) {
        match self.sets[self.set] {
            1 if ('`'..='~').contains(&c) => c = DRAWING[c as usize - '`' as usize],
            2 if c == '#' => c = '£',
            _ => {}
        }
        let wide = width(c);
        if (c as u32) >= 0x300 && self.joined(c, wide) || wide == 0 {
            return;
        }
        self.last = c;
        self.place(c as u32, wide);
    }
    pub(super) fn place(&mut self, what: u32, wide: usize) {
        let wraps = self.wraps;
        if self.grid().pending && wraps {
            self.wrap();
        }
        let edge = self.edge();
        if wide == 2 && self.grid().x == edge {
            if !wraps || edge == self.left {
                return;
            }
            let whole = edge == self.cols - 1;
            let bare = self.bare();
            let g = self.g();
            let x = g.x;
            let row = &mut g.rows[g.y].cells;
            part(row, x, bare);
            part(row, x + 1, bare);
            row[x] = if whole { Cell { what: LEFT_FREE, style: 0 } } else { bare };
            self.wrap();
        }
        if self.inserts {
            self.push_right(wide);
        }
        let (style, bare, edge) = (self.wearing(), self.bare(), self.edge());
        let g = self.g();
        let x = g.x;
        let row = &mut g.rows[g.y].cells;
        part(row, x, bare);
        part(row, x + wide, bare);
        row[x] = Cell { what: what | if wide == 2 { WIDE } else { 0 }, style };
        if wide == 2 {
            row[x + 1] = Cell { what: SECOND, style };
        }
        g.pending = x + wide > edge;
        g.x = if g.pending { edge } else { x + wide };
    }
    /// A sign that belongs to the character before: an accent, a colour of skin, the
    /// second half of a flag.
    fn joined(&mut self, c: char, wide: usize) -> bool {
        let g = self.grid();
        let row = &g.rows[g.y].cells;
        let Some(mut at) = (if g.pending { Some(g.x) } else { g.x.checked_sub(1) }) else { return false };
        if row[at].what & SECOND != 0 && at > 0 {
            at -= 1;
        }
        let before = row[at];
        if !before.shows() || !may_join(c, wide) && before.what & CLUSTER == 0 {
            return false;
        }
        let mut text = String::new();
        self.book.text(before, &mut text);
        if !may_join(c, wide) && !text.ends_with('\u{200d}') {
            return false;
        }
        let two = before.what & WIDE != 0;
        text.push(c);
        if text.graphemes(true).nth(1).is_some() {
            return false;
        }
        // Somebody who puts accents upon accents gets the first few.
        if text.len() > 256 {
            return true;
        }
        let becomes = match c {
            '\u{fe0f}' if text.width() == 2 => true,
            '\u{fe0e}' if two && text.chars().count() == 2 && emoji_or_text(&text) => false,
            '\u{fe0e}' | '\u{fe0f}' => return true,
            _ => two,
        };
        let (edge, bare) = (self.right.max(at), self.bare());
        let wraps = self.wraps;
        if !two && becomes && at >= edge && !wraps {
            // It would grow, and there is no room: it stays as it was.
            return true;
        }
        let what = self.book.cluster(&text);
        let g = self.g();
        let y = g.y;
        let row = &mut g.rows[y].cells;
        row[at].what = what | row[at].what & WIDE;
        match (two, becomes) {
            (false, true) if at < edge => {
                part(row, at + 2, bare);
                row[at].what |= WIDE;
                row[at + 1] = Cell { what: SECOND, style: row[at].style };
                g.pending = at + 1 == edge;
                g.x = if g.pending { edge } else { at + 2 };
            }
            (false, true) => {
                // It has grown, and there is no room for it here.
                let style = row[at].style;
                row[at] = Cell { what: LEFT_FREE, style: 0 };
                self.wrap();
                let worn = self.worn.replace(style);
                self.place(what, 2);
                self.worn = worn;
            }
            (true, false) => {
                row[at].what &= !WIDE;
                row[at + 1] = Cell::default();
                (g.x, g.pending) = (at + 1, false);
            }
            _ => {}
        }
        true
    }
}

/// A sign that is a picture or a letter, as one says.
fn emoji_or_text(text: &str) -> bool {
    let mut picture = String::from(text.chars().next().unwrap_or(' '));
    let bare = picture.width();
    picture.push('\u{fe0e}');
    picture.width() < bare
}

/// Nothing may be left of a wide character that is cut between these two cells.
pub(super) fn part(row: &mut [Cell], at: usize, bare: Cell) {
    if at > 0 && at < row.len() && row[at].what & SECOND != 0 {
        row[at - 1] = bare;
        row[at] = bare;
    }
}
