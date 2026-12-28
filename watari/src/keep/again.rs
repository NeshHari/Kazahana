//! What a new terminal of the same size has to be told, so that it is as the old one was.

use super::cells::*;
use super::pictures::mark;
use super::screen::*;

/// A row, and which pictures stand in it.
pub fn line(book: &Book, row: &Row, out: &mut Vec<u8>) {
    row.pictures.iter().for_each(|(x, n)| mark(*x, *n, out));
    book.write(row, out);
}

/// What is free at the end of a row, right after its text.
fn tail(a: &About, out: &mut Vec<u8>) {
    if a.tail.cells > 0 {
        order(out, a.tail.after as usize, b'C');
        Book::wear(Style { bg: a.tail.ground, ..Style::default() }, out);
        order(out, a.tail.cells as usize, b'X');
        out.extend_from_slice(b"\x1b[0m");
    }
}

fn go(out: &mut Vec<u8>, y: usize, x: usize) {
    out.extend_from_slice(b"\x1b[");
    number(out, y + 1);
    out.push(b';');
    number(out, x + 1);
    out.push(b'H');
}
fn between(out: &mut Vec<u8>, before: &[u8], what: &[u8], after: &[u8]) {
    out.extend_from_slice(before);
    out.extend_from_slice(what);
    out.extend_from_slice(after);
}

/// Lines one after the other for a terminal so many columns wide, with what the shell said
/// of them: first the text of each, then what is between it and the next one.
pub struct Lines {
    cols: usize,
    words: Vec<u8>,
    first: bool,
    /// This one goes on in the next.
    on: bool,
    /// Since this line began, each part of it was as wide as the window is.
    even: bool,
    /// Whether a new row would now be one of a prompt.
    prompt: bool,
}
impl Lines {
    pub fn new(cols: usize, words: Vec<u8>) -> Lines {
        Lines { cols, words, first: true, on: false, even: false, prompt: false }
    }
    pub fn before(&mut self, a: About, out: &mut Vec<u8>) {
        if !self.on {
            match a.mark {
                Mark::Prompt => between(out, b"\x1b]133;P;k=i", &self.words, b"\x1b\\"),
                Mark::More if self.first => out.extend_from_slice(b"\x1b]133;P;k=c\x1b\\"),
                _ => {}
            }
            self.prompt = a.mark != Mark::None;
        }
        self.first = false;
    }
    pub fn after(&mut self, a: About, then: Option<About>, out: &mut Vec<u8>) {
        let same = a.cols as usize == self.cols;
        // In a narrower window the text may end at the edge, and this would take its last character.
        if if self.on { self.even && same } else { a.cols as usize <= self.cols } {
            tail(&a, out);
        }
        self.even = same && (self.even || !self.on);
        self.on = then.is_some_and(|t| a.joins(&t));
        let within = |more: bool, out: &mut Vec<u8>| {
            out.extend_from_slice(if more { b"\x1b]133;B\x1b\\" } else { b"\x1b]133;C\x1b\\" })
        };
        match then {
            // The row that is made then has the ground of who makes it, all over. So it is made
            // without one first: by a space the text goes over, or by going down and up again.
            Some(t) if self.on && t.ground && self.even => {
                if !a.free {
                    out.extend_from_slice(b" \r");
                } else if self.prompt {
                    // Down is a new line, and that would be a prompt's.
                    within(false, out);
                    out.extend_from_slice(b"\n\x1b[A");
                    within(true, out);
                } else {
                    out.extend_from_slice(b"\n\x1b[A");
                }
            }
            Some(t) if !self.on => {
                // A new line within a prompt would be a part of it.
                let more = t.mark == Mark::More;
                if self.prompt != more {
                    within(more, out);
                }
                self.prompt = more;
                out.extend_from_slice(b"\r\n");
            }
            None if self.prompt => within(false, out),
            _ => {}
        }
    }
}

impl Screen {
    /// What was said with the last prompt, but for which kind it is.
    pub fn prompt_words(&self) -> Vec<u8> {
        let words = self.prompt.split(|c| *c == b';').filter(|w| !w.is_empty() && !w.starts_with(b"k="));
        words.flat_map(|w| [b";", w].concat()).collect()
    }
    /// The one of the cursor if it is one, or the last one.
    fn prompt_row(&self, g: &Grid) -> usize {
        let marked = |y: &usize| g.rows[*y].mark != Mark::None;
        Some(g.y).filter(marked).or_else(|| (0..self.rows).rev().find(marked)).unwrap_or(g.y)
    }
    /// What a program has drawn on the other screen.
    fn drawn(&self, to: &mut Vec<u8>) {
        self.send_pictures(true, to);
        let mut one = vec![];
        for (y, row) in self.alt.rows.iter().enumerate() {
            one.clear();
            line(&self.book, row, &mut one);
            tail(&about(&self.book, row), &mut one);
            if !one.is_empty() {
                go(to, y, 0);
                if row.pictures.is_empty() { to.extend_from_slice(&one) } else { self.with_pictures(&one, to) }
            }
        }
    }
    /// The whole of it. Shown at once: the new window draws when all is there.
    pub fn again(&mut self) -> Vec<u8> {
        self.forget_places();
        // The shell is at its prompt, and that is in none of these rows: it is in this one now.
        if self.shell != Shell::Output && self.grid().rows.iter().all(|r| r.mark == Mark::None) {
            let g = self.g();
            g.rows[g.y].mark = Mark::More;
        }
        // A row goes on only in one that has something to go on with.
        let all: Vec<About> = self.main.rows.iter().map(|r| about(&self.book, r)).collect();
        if self.past.lines().last().is_some_and(|l| !l.1.joins(&all[0])) {
            self.past.break_off();
        }
        for (y, row) in self.main.rows.iter_mut().enumerate() {
            row.on &= all.get(y + 1).is_some_and(|next| all[y].joins(next));
        }
        self.alt.rows.iter_mut().for_each(|r| r.on = false);
        // A place laid by within a region, and the region is another one since.
        for s in [&mut self.main.saved, &mut self.alt.saved].into_iter().flatten().filter(|s| s.origin) {
            let to = (s.x.clamp(self.left, self.right), s.y.clamp(self.top, self.bottom));
            s.pending &= to == (s.x, s.y);
            (s.x, s.y) = to;
        }
        // A line that waits for its next character needs one it can be told by.
        for (g, seen) in [(&mut self.main, true), (&mut self.alt, self.on_alt)] {
            let (x, y) = (g.x, g.y);
            let laid = g.saved.as_ref().filter(|s| s.pending).map(|s| (s.x, s.y));
            for (x, y) in (g.pending && seen).then_some((x, y)).into_iter().chain(laid) {
                let cell = &mut g.rows[y].cells[x];
                if cell.what & !LEFT_FREE == 0 {
                    cell.what = b' ' as u32;
                }
            }
        }
        // Prompts on the screen of programs are nothing to jump to: only the one there is.
        let y = if self.shell == Shell::Output { self.rows } else { self.prompt_row(&self.alt) };
        self.alt.rows.iter_mut().enumerate().filter(|(i, _)| *i != y).for_each(|(_, r)| r.mark = Mark::None);
        let mut out = vec![];
        let to = &mut out;
        to.extend_from_slice(b"\x1b[?2026h");
        for (n, on) in &self.laid_by {
            to.extend_from_slice(b"\x1b[?");
            number(to, *n as usize);
            between(to, if *on { b"h" } else { b"l" }, b"\x1b[?", b"");
            number(to, *n as usize);
            to.push(b's');
            // As it was, for the lines that follow.
            if matches!(n, 6 | 7 | 69) {
                between(to, b"\x1b[?", n.to_string().as_bytes(), if *n == 7 { b"h" } else { b"l" });
            }
        }
        for n in [6u16, 69] {
            if self.modes.get(&(true, n)) == Some(&false) {
                between(to, b"\x1b[?", n.to_string().as_bytes(), b"l");
            }
        }
        for (i, how) in &self.colours {
            to.extend_from_slice(b"\x1b]");
            if *i < 256 {
                to.extend_from_slice(b"4;");
                number(to, *i as usize);
            } else {
                number(to, *i as usize - 256);
            }
            between(to, b";", how, b"\x1b\\");
        }
        self.send_pictures(false, to);
        let rows: Vec<Vec<u8>> = self
            .main
            .rows
            .iter()
            .map(|row| {
                let mut one = vec![];
                line(&self.book, row, &mut one);
                one
            })
            .collect();
        let mut all = self
            .past
            .lines()
            .chain(rows.iter().map(|r| &r[..]).zip(self.main.rows.iter().map(|r| about(&self.book, r))))
            .peekable();
        let mut lines = Lines::new(self.cols, self.prompt_words());
        while let Some((bytes, about)) = all.next() {
            lines.before(about, to);
            if about.pictures {
                self.with_pictures(bytes, to)
            } else {
                to.extend_from_slice(bytes)
            }
            lines.after(about, all.peek().map(|n| n.1), to);
        }
        drop(all);
        // Both screens are filled before there is a region that would be in the way. A program may
        // have gone away from its own for a moment, to come back.
        let mut sets = ([0; 4], 0);
        let fresh = |r: &Row| r.cells.iter().all(|c| *c == Cell::default()) && r.pictures.is_empty();
        let other = self.on_alt || self.alt.saved.is_some() || self.alt.keys != [0] || !self.alt.rows.iter().all(fresh);
        // Whichever of the three orders it was, these only show the other screen.
        let (there, back) = (b"\x1b[?47h", b"\x1b[?47l");
        if other {
            to.extend_from_slice(there);
            self.drawn(to);
            to.extend_from_slice(back);
        }
        self.bounds(to);
        if other && !self.on_alt {
            to.extend_from_slice(there);
            self.stand_in(&self.alt, false, &mut sets, to);
            to.extend_from_slice(back);
        }
        self.stand_in(&self.main, !self.on_alt, &mut sets, to);
        if self.on_alt {
            to.extend_from_slice(there);
            self.stand_in(&self.alt, true, &mut sets, to);
        }
        for (name, what) in
            [(&b"2"[..], &self.title), (b"7", &self.folder), (b"9", &self.progress), (b"22", &self.pointer)]
        {
            if let Some(what) = what {
                between(to, b"\x1b]", name, b";");
                between(to, b"", what, b"\x1b\\");
            }
        }
        for how in [&self.cursor, &self.other_keys].into_iter().flatten() {
            to.extend_from_slice(how);
        }
        for ((dec, n), on) in &self.modes {
            // Said already, or last of all.
            if *dec && matches!(n, 6 | 69 | 2026) {
                continue;
            }
            between(to, b"\x1b[", if *dec { b"?" } else { b"" }, b"");
            number(to, *n as usize);
            to.push(if *on { b'h' } else { b'l' });
        }
        if !self.dec(2026, false) {
            to.extend_from_slice(b"\x1b[?2026l");
        }
        to.extend_from_slice(self.begun().unwrap_or_default());
        self.now_here();
        out
    }

    fn sets_now(&self, sets: &[u8; 4], set: usize, was: &mut ([u8; 4], usize), out: &mut Vec<u8>) {
        for i in 0..4 {
            if sets[i] != was.0[i] {
                out.extend_from_slice(&[0x1b, b'(' + i as u8, b"B0A"[sets[i] as usize]]);
            }
        }
        if set != was.1 {
            out.extend_from_slice([&b"\x0f"[..], b"\x0e", b"\x1bn", b"\x1bo"][set]);
        }
        *was = (*sets, set);
    }
    fn pen(&self, p: Style, out: &mut Vec<u8>) {
        Book::wear(p, out);
        if p.link != 0 {
            self.book.open(p.link, out);
        }
    }
    /// Where rows move up, and where tabs end: for both screens.
    fn bounds(&self, to: &mut Vec<u8>) {
        if (self.top, self.bottom) != (0, self.rows - 1) {
            to.extend_from_slice(b"\x1b[");
            number(to, self.top + 1);
            to.push(b';');
            number(to, self.bottom + 1);
            to.push(b'r');
        }
        if self.dec(69, false) {
            to.extend_from_slice(b"\x1b[?69h\x1b[");
            number(to, self.left + 1);
            to.push(b';');
            number(to, self.right + 1);
            to.push(b's');
        }
        if self.shifted_tabs() {
            to.extend_from_slice(b"\x1b[3g");
            for x in (0..self.cols).filter(|x| self.tabs[*x]) {
                go(to, 0, x);
                to.extend_from_slice(b"\x1bH");
            }
        }
    }
    /// The keyboard as the programs on this screen want it.
    fn keys(&self, g: &Grid, to: &mut Vec<u8>) {
        for (i, keys) in g.keys.iter().enumerate() {
            if i == 0 && *keys == 0 {
                continue;
            }
            to.extend_from_slice(if i == 0 { b"\x1b[=" } else { b"\x1b[>" });
            number(to, *keys as usize);
            to.push(b'u');
        }
    }
    /// The place a program laid by.
    fn lay(&self, g: &Grid, s: &Saved, sets: &mut ([u8; 4], usize), to: &mut Vec<u8>) {
        let mut base = (0, 0);
        if s.origin {
            to.extend_from_slice(b"\x1b[?6h");
            base = (self.top, self.left);
        }
        self.put(g, s.x.min(self.cols - 1), s.y.min(self.rows - 1), s.pending, base, to);
        self.pen(s.pen, to);
        self.sets_now(&s.sets, s.set, sets, to);
        to.extend_from_slice(b"\x1b7\x1b[0m");
        if s.pen.link != 0 {
            self.book.open(0, to);
        }
        if s.origin {
            to.extend_from_slice(b"\x1b[?6l");
        }
        self.sets_now(&[0; 4], 0, sets, to);
    }
    /// The cursor of one screen, the one it laid by, and its keys; for the one that is `seen`
    /// also what is for both.
    fn stand_in(&self, g: &Grid, seen: bool, sets: &mut ([u8; 4], usize), to: &mut Vec<u8>) {
        if let Some(s) = &g.saved {
            self.lay(g, s, sets, to);
        }
        self.keys(g, to);
        if !seen {
            return self.put(g, g.x, g.y, g.pending, (0, 0), to);
        }
        if self.shell != Shell::Output {
            // Said in a row of the prompt, as it would make one of any other.
            let y = self.prompt_row(g);
            go(to, y, 0);
            match g.rows[y].mark {
                Mark::Prompt => between(to, b"\x1b]133;P;k=i", &self.prompt_words(), b"\x1b\\"),
                _ => between(to, b"\x1b]133;P;k=c", &self.prompt_words(), b"\x1b\\"),
            }
            if self.shell == Shell::Input {
                to.extend_from_slice(b"\x1b]133;B\x1b\\");
            }
        }
        let mut base = (0, 0);
        if self.dec(6, false) {
            to.extend_from_slice(b"\x1b[?6h");
            base = (self.top, self.left);
        }
        // A line that waits for its next character has its last one written again.
        self.put(g, g.x, g.y, g.pending, base, to);
        self.pen(g.pen, to);
        self.sets_now(&self.sets, self.set, sets, to);
    }
    fn put(&self, g: &Grid, x: usize, y: usize, pending: bool, base: (usize, usize), to: &mut Vec<u8>) {
        let (row, col) = (y.saturating_sub(base.0), x.saturating_sub(base.1));
        let cells = &g.rows[y].cells;
        let from = x.saturating_sub((cells[x].what & SECOND != 0) as usize);
        if pending && cells[from].shows() {
            go(to, row, col - (x - from));
            self.book.write_one(cells[from], to);
        } else {
            go(to, row, col);
        }
    }
}
