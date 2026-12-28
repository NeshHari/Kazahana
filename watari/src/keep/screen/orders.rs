//! The orders that programs send between the letters, from ESC to their end, and what each does.

use super::*;

/// Questions of programs that wait for the next window.
const QUESTIONS: usize = 1 << 16;

/// The numbers of an order; those after a colon belong to the one before.
struct Numbers {
    n: [usize; 32],
    sub: u32,
    len: usize,
}
impl Numbers {
    fn read(text: &[u8]) -> Numbers {
        let mut a = Numbers { n: [0; 32], sub: 0, len: 1 };
        for b in text {
            match b {
                b'0'..=b'9' if a.len <= 32 => a.n[a.len - 1] = (a.n[a.len - 1] * 10 + (b - b'0') as usize).min(65535),
                b';' | b':' => {
                    a.len += 1;
                    if *b == b':' && a.len <= 32 {
                        a.sub |= 1 << (a.len - 1);
                    }
                }
                _ => {}
            }
        }
        a.len = a.len.min(32);
        a
    }
    fn at(&self, i: usize) -> usize {
        if i < self.len { self.n[i] } else { 0 }
    }
    /// 0 and nothing both say 1.
    fn one(&self, i: usize) -> usize {
        self.at(i).max(1)
    }
    fn all(&self) -> &[usize] {
        &self.n[..self.len]
    }
}

impl Screen {
    pub(super) fn after_escape(&mut self, c: u8) {
        if (0x20..0x30).contains(&c) {
            return;
        }
        let next = match (self.raw.len(), c) {
            (2, b'[') => State::Order,
            (2, b']') => State::Words,
            (2, b'P' | b'X' | b'^' | b'_') => State::Data,
            _ => State::Ground,
        };
        self.state = next;
        if next != State::Ground {
            return;
        }
        let raw = std::mem::take(&mut self.raw);
        self.cut = false;
        match &raw[1..] {
            b"7" => self.save(),
            b"8" => self.restore(),
            b"D" => self.line_down(),
            b"E" => {
                self.line_down();
                self.back();
            }
            b"H" => {
                let x = self.grid().x;
                self.tabs[x] = true;
            }
            b"M" => self.index_back(),
            b"n" => self.set = 2,
            b"o" => self.set = 3,
            b"c" => self.anew(),
            b"=" => drop(self.modes.insert((true, 66), true)),
            b">" => drop(self.modes.insert((true, 66), false)),
            b"#8" => {
                (self.top, self.bottom, self.left, self.right) = (0, self.rows - 1, 0, self.cols - 1);
                let cols = self.cols;
                let g = self.g();
                (g.x, g.y, g.pending) = (0, 0, false);
                for row in &mut g.rows {
                    *row = Row::new(cols);
                    row.cells.fill(Cell { what: b'E' as u32, style: 0 });
                }
            }
            [which @ b'('..=b'+', set] => {
                self.sets[(which - b'(') as usize] = match set {
                    b'0' => 1,
                    b'A' => 2,
                    _ => 0,
                }
            }
            _ => {}
        }
        self.reuse(raw);
    }
    fn anew(&mut self) {
        let past = std::mem::replace(&mut self.past, Past::new(0));
        let mut new = Screen::new(self.cols, self.rows, past);
        new.past.clear();
        (new.dots, new.asked, new.own) = (self.dots, self.asked.take(), self.own);
        (new.title, new.folder) = (self.title.take(), self.folder.take());
        *self = new;
    }
    fn save(&mut self) {
        let (origin, sets, set) = (self.dec(6, false), self.sets, self.set);
        let g = self.g();
        g.saved = Some(Saved { x: g.x, y: g.y, pending: g.pending, pen: g.pen, origin, sets, set });
    }
    fn restore(&mut self) {
        let s = self.grid().saved.clone().unwrap_or_default();
        if s.origin || self.dec(6, false) {
            self.modes.insert((true, 6), s.origin);
        }
        (self.sets, self.set, self.worn) = (s.sets, s.set, None);
        let (cols, rows) = (self.cols, self.rows);
        let g = self.g();
        (g.x, g.y, g.pen) = (s.x.min(cols - 1), s.y.min(rows - 1), s.pen);
        g.pending = s.pending && s.x == g.x;
    }
    fn other(&mut self, mode: u16, on: bool) {
        if !on && mode == 1047 && self.on_alt {
            let rows = self.rows;
            self.wipe_rows(0, rows);
        }
        if on && mode == 1049 {
            self.save();
        }
        let changed = on != self.on_alt;
        let (x, y, pending, pen) = (self.grid().x, self.grid().y, self.grid().pending, self.grid().pen);
        self.on_alt = on;
        self.worn = None;
        if changed && (on || mode != 1049) {
            let g = self.g();
            (g.x, g.y, g.pending, g.pen) = (x, y, pending, pen);
        }
        if on && mode == 1049 {
            let rows = self.rows;
            self.wipe_rows(0, rows);
        }
        if !on && mode == 1049 {
            self.restore();
            // Who comes next with this order begins with an empty one.
            self.alt = Grid::new(self.cols, self.rows);
            self.pictures.leave();
        }
    }
    fn mode(&mut self, dec: bool, n: u16, on: bool) {
        match (dec, n) {
            (true, 47 | 1047 | 1049) => return self.other(n, on),
            (true, 1048) => return if on { self.save() } else { self.restore() },
            // 132 columns: no window does that.
            (true, 3) => return,
            _ => {}
        }
        self.modes.insert((dec, n), on);
        match (dec, n) {
            (true, 7) => self.wraps = on,
            (false, 4) => self.inserts = on,
            (false, 20) => self.returns = on,
            (true, 6) => self.go(1, 1),
            (true, 69) => (self.left, self.right) = (0, self.cols - 1),
            _ => {}
        }
    }

    pub(super) fn order(&mut self, raw: &[u8]) {
        let end = raw.len() - 1;
        let (mut from, mut to) = (2, end);
        let kind = if (b'<'..=b'?').contains(&raw[2]) { raw[2] } else { 0 };
        from += (kind != 0) as usize;
        while to > from && (0x20..0x30).contains(&raw[to - 1]) {
            to -= 1;
        }
        let n = Numbers::read(&raw[from.min(to)..to]);
        let (rows, cols) = (self.rows, self.cols);
        match (kind, &raw[to..end], raw[end]) {
            (0, b"", c) => match c {
                b'm' => self.looks(&n),
                b'@' => {
                    self.push_right(n.one(0));
                    let g = self.g();
                    g.rows[g.y].on = false;
                }
                b'A' => self.step(-(n.one(0) as isize), 0),
                b'B' | b'e' => self.step(n.one(0) as isize, 0),
                b'C' | b'a' => self.step(0, n.one(0) as isize),
                b'D' => self.step(0, -(n.one(0) as isize)),
                b'E' | b'F' => {
                    self.step(if c == b'E' { n.one(0) as isize } else { -(n.one(0) as isize) }, 0);
                    self.back();
                }
                b'G' | b'`' => {
                    let y = self.grid().y + 1 - if self.dec(6, false) { self.top } else { 0 };
                    self.go(y, n.at(0));
                }
                b'd' => {
                    let x = self.grid().x + 1 - if self.dec(6, false) { self.left } else { 0 };
                    self.go(n.at(0), x);
                }
                b'H' | b'f' => self.go(n.at(0), n.at(1)),
                b'I' => self.tab(n.one(0)),
                b'Z' => self.tab_back(n.one(0)),
                b'J' => self.erase(n.at(0)),
                b'K' => {
                    let (x, y) = (self.grid().x, self.grid().y);
                    match n.at(0) {
                        0 => self.wipe(y, x, cols),
                        1 => self.wipe(y, 0, x + 1),
                        2 => self.wipe(y, 0, cols),
                        _ => return,
                    }
                    self.g().pending = false;
                }
                b'X' => {
                    let (x, y) = (self.grid().x, self.grid().y);
                    self.wipe(y, x, (x + n.one(0)).min(cols));
                    let g = self.g();
                    (g.pending, g.rows[y].on) = (false, false);
                }
                b'P' => self.pull_left(n.one(0)),
                b'L' | b'M' => {
                    let (x, y, left) = (self.grid().x, self.grid().y, self.left);
                    if (self.top..=self.bottom).contains(&y) && (left..=self.right).contains(&x) {
                        if c == b'L' {
                            self.down(y, n.one(0))
                        } else {
                            self.up(y, n.one(0), false)
                        }
                        let g = self.g();
                        (g.x, g.pending) = (left, false);
                    }
                }
                b'S' => self.up(self.top, n.one(0), true),
                b'T' if n.len < 2 => self.down(self.top, n.one(0)),
                b'b' => {
                    let c = self.last;
                    if c != '\0' {
                        let plain = c.is_ascii();
                        for _ in 0..n.one(0).min(rows * cols) {
                            if plain { self.text(&[c as u8]) } else { self.place(c as u32, width(c)) }
                        }
                    }
                }
                b'g' => match n.at(0) {
                    0 => {
                        let x = self.grid().x;
                        self.tabs[x] = false;
                    }
                    3 => self.tabs.fill(false),
                    _ => {}
                },
                b'h' | b'l' => n.all().iter().for_each(|m| self.mode(false, *m as u16, c == b'h')),
                b'r' => {
                    let (top, bottom) = (n.one(0), if n.at(1) == 0 { rows } else { n.at(1).min(rows) });
                    if top < bottom {
                        (self.top, self.bottom) = (top - 1, bottom - 1);
                        self.go(1, 1);
                    }
                }
                b's' if self.dec(69, false) => {
                    let (left, right) = (n.one(0), if n.at(1) == 0 { cols } else { n.at(1).min(cols) });
                    if left < right {
                        (self.left, self.right) = (left - 1, right - 1);
                        self.go(1, 1);
                    }
                }
                b's' => self.save(),
                b'u' => self.restore(),
                b'c' | b'n' => self.ask(raw),
                b't' if matches!(n.at(0), 11 | 13..=16 | 18..=21) => self.ask(raw),
                _ => {}
            },
            (b'?', b"", c) => match c {
                b'h' | b'l' => n.all().iter().for_each(|m| self.mode(true, *m as u16, c == b'h')),
                b's' => {
                    for m in n.all() {
                        let m = *m as u16;
                        if let Some(is) = self.modes.get(&(true, m)) {
                            self.laid_by.insert(m, *is);
                        }
                    }
                }
                b'r' => {
                    for m in n.all() {
                        if let Some(was) = self.laid_by.get(&(*m as u16)).copied() {
                            self.mode(true, *m as u16, was);
                        }
                    }
                }
                b'J' => self.erase(n.at(0)),
                b'K' => {
                    let (x, y) = (self.grid().x, self.grid().y);
                    let (from, to) = match n.at(0) {
                        0 => (x, cols),
                        1 => (0, x + 1),
                        _ => (0, cols),
                    };
                    self.wipe(y, from, to);
                }
                b'W' if n.at(0) == 5 => self.tabs = tabs(cols),
                b'u' | b'n' => self.ask(raw),
                _ => {}
            },
            (b'>', b"", b'u') => {
                let keys = &mut self.g().keys;
                if keys.len() == 8 {
                    keys.remove(0);
                }
                keys.push(n.at(0) as u8 & 31);
            }
            (b'<', b"", b'u') => {
                let keys = &mut self.g().keys;
                let left = keys.len().saturating_sub(n.one(0));
                keys.truncate(left);
                if keys.is_empty() {
                    keys.push(0);
                }
            }
            (b'=', b"", b'u') => {
                let with = n.at(0) as u8 & 31;
                if let Some(now) = self.g().keys.last_mut() {
                    *now = match n.at(1) {
                        0 | 1 => with,
                        2 => *now | with,
                        3 => *now & !with,
                        _ => *now,
                    };
                }
            }
            (b'>', b"", b'm') if n.at(0) == 4 => self.other_keys = (n.len > 1).then(|| raw.to_vec()),
            (b'>', b"", b'n') if n.at(0) == 4 => self.other_keys = None,
            (b'>' | b'=', b"", b'c') | (b'>', b"", b'q') | (0 | b'?', b"$", b'p') => self.ask(raw),
            (0, b" ", b'q') => self.cursor = Some(raw.to_vec()),
            _ => {}
        }
    }

    fn looks(&mut self, n: &Numbers) {
        let mut p = self.grid().pen;
        let mut i = 0;
        while i < n.len {
            let mut subs = 0;
            while i + 1 + subs < n.len && n.sub >> (i + 1 + subs) & 1 == 1 {
                subs += 1;
            }
            let c = n.at(i);
            let set = |p: &mut Style, flag: u16, on: bool| p.looks = if on { p.looks | flag } else { p.looks & !flag };
            let under = |p: &mut Style, which: u16| p.looks = p.looks % UNDER | which * UNDER;
            match c {
                0 => p = Style { link: p.link, ..Style::default() },
                1 => set(&mut p, BOLD, true),
                2 => set(&mut p, FAINT, true),
                3 => set(&mut p, ITALIC, true),
                4 => under(&mut p, if subs > 0 { n.at(i + 1).min(5) as u16 } else { 1 }),
                5 | 6 => set(&mut p, BLINK, true),
                7 => set(&mut p, INVERSE, true),
                8 => set(&mut p, HIDDEN, true),
                9 => set(&mut p, STRUCK, true),
                21 => under(&mut p, 2),
                22 => set(&mut p, BOLD | FAINT, false),
                23 => set(&mut p, ITALIC, false),
                24 => under(&mut p, 0),
                25 => set(&mut p, BLINK, false),
                27 => set(&mut p, INVERSE, false),
                28 => set(&mut p, HIDDEN, false),
                29 => set(&mut p, STRUCK, false),
                30..=37 => p.fg = PALETTE | (c as u32 - 30),
                40..=47 => p.bg = PALETTE | (c as u32 - 40),
                90..=97 => p.fg = PALETTE | (c as u32 - 82),
                100..=107 => p.bg = PALETTE | (c as u32 - 92),
                39 => p.fg = 0,
                49 => p.bg = 0,
                59 => p.under = 0,
                53 => set(&mut p, OVERLINE, true),
                55 => set(&mut p, OVERLINE, false),
                38 | 48 | 58 => {
                    let mix = |r: usize, g: usize, b: usize| {
                        MIXED | (r as u32 & 255) << 16 | (g as u32 & 255) << 8 | b as u32 & 255
                    };
                    let mut colour = None;
                    if subs > 0 {
                        // 2:r:g:b, or with the colour space nobody names in between.
                        let at = i + if subs >= 5 { 3 } else { 2 };
                        colour = match n.at(i + 1) {
                            2 if subs >= 4 => Some(mix(n.at(at), n.at(at + 1), n.at(at + 2))),
                            5 if subs >= 2 => Some(PALETTE | n.at(i + 2) as u32 & 255),
                            _ => None,
                        };
                    } else if n.at(i + 1) == 2 && i + 4 < n.len {
                        colour = Some(mix(n.at(i + 2), n.at(i + 3), n.at(i + 4)));
                        i += 4;
                    } else if n.at(i + 1) == 5 && i + 2 < n.len {
                        colour = Some(PALETTE | n.at(i + 2) as u32 & 255);
                        i += 2;
                    }
                    if let Some(colour) = colour {
                        *match c {
                            38 => &mut p.fg,
                            48 => &mut p.bg,
                            _ => &mut p.under,
                        } = colour;
                    }
                }
                _ => {}
            }
            i += 1 + subs;
        }
        self.g().pen = p;
        self.worn = None;
    }

    /// While nobody is there who could answer, a question waits.
    fn ask(&mut self, raw: &[u8]) {
        if let Some(all) = &mut self.asked
            && all.len() + raw.len() < QUESTIONS
        {
            all.extend_from_slice(raw);
            if matches!(raw[1], b']' | b'P' | b'_') {
                all.extend_from_slice(b"\x1b\\");
            }
        }
    }

    pub(super) fn words(&mut self, raw: &[u8]) {
        let all = &raw[2..];
        let (name, rest) = all.iter().position(|c| *c == b';').map_or((all, &b""[..]), |i| (&all[..i], &all[i + 1..]));
        let Some(name) = std::str::from_utf8(name).ok().and_then(|n| n.parse::<u16>().ok()) else { return };
        let some = |b: &[u8]| (!b.is_empty()).then(|| b.to_vec());
        match name {
            0 | 2 => (self.title, self.titled) = (Some(rest.to_vec()), true),
            4 => {
                let mut parts = rest.split(|c| *c == b';');
                while let (Some(which), Some(how)) = (parts.next(), parts.next()) {
                    if how == b"?" {
                        return self.ask(raw);
                    }
                    if let Some(i) =
                        std::str::from_utf8(which).ok().and_then(|w| w.parse::<u16>().ok()).filter(|i| *i < 256)
                    {
                        self.colours.insert(i, how.to_vec());
                    }
                }
            }
            104 if rest.is_empty() => self.colours.retain(|i, _| *i > 255),
            104 => rest.split(|c| *c == b';').filter_map(|w| std::str::from_utf8(w).ok()?.parse().ok()).for_each(
                |i: u16| {
                    if i < 256 {
                        self.colours.remove(&i);
                    }
                },
            ),
            10..=19 => {
                for (i, how) in rest.split(|c| *c == b';').enumerate() {
                    if how == b"?" {
                        return self.ask(raw);
                    }
                    if name + (i as u16) < 20 && !how.is_empty() {
                        self.colours.insert(256 + name + i as u16, how.to_vec());
                    }
                }
            }
            110..=119 => drop(self.colours.remove(&(256 + name - 100))),
            7 => self.folder = some(rest),
            8 => {
                let id = if rest.is_empty() || rest.ends_with(b";") && rest.iter().filter(|c| **c == b';').count() == 1
                {
                    0
                } else {
                    self.book.link(rest)
                };
                self.g().pen.link = id;
                self.worn = None;
            }
            9 if rest.starts_with(b"4;") => self.progress = some(rest).filter(|r| !r.starts_with(b"4;0")),
            22 => self.pointer = some(rest),
            52 if rest.ends_with(b";?") => self.ask(raw),
            133 => self.shell_says(rest),
            _ => {}
        }
    }
    fn shell_says(&mut self, what: &[u8]) {
        let kind = |k: &[u8]| what.windows(k.len()).any(|w| w == k);
        match what.first() {
            Some(b'A' | b'N' | b'P' | b'L') => {
                if what[0] != b'P' && self.grid().x > 0 {
                    self.index();
                    self.back();
                }
                if what[0] == b'L' {
                    return;
                }
                let more = kind(b";k=c") || kind(b";k=s");
                self.shell = Shell::Prompt;
                self.prompt = what[1..].to_vec();
                let g = self.g();
                g.rows[g.y].mark = if more { Mark::More } else { Mark::Prompt };
            }
            Some(b'B' | b'I') => self.shell = Shell::Input,
            Some(b'C' | b'D') => self.shell = Shell::Output,
            _ => {}
        }
    }
    pub(super) fn data(&mut self, raw: &[u8]) {
        match &raw[1..] {
            #[cfg(test)]
            b"_fall" => panic!("a mistake, for the test of one"),
            [b'P', b'+' | b'$', b'q', ..] => self.ask(raw),
            [b'_', b'G', rest @ ..] => self.picture(raw, rest),
            [b'_', b'w', n @ ..] if self.own => {
                let mut parts = n
                    .split(|c| *c == b';')
                    .map(|n| n.iter().fold(0u32, |n, c| n.wrapping_mul(10).wrapping_add((c & 15) as u32)));
                let (x, n) = (parts.next().unwrap_or(0) as u16, parts.next().unwrap_or(0));
                let g = self.g();
                g.rows[g.y].pictures.push((x, n));
            }
            _ => {}
        }
    }
    /// A question about a picture; those that change something are in pictures.rs.
    pub fn ask_picture(&mut self, raw: &[u8]) {
        self.ask(raw);
    }

    /// The cursor goes below or beside something of so many cells, as after a picture.
    pub fn past_it(&mut self, wide: usize, high: usize) {
        for _ in 1..high {
            self.index();
        }
        let end = self.cols - 1;
        let g = self.g();
        g.pending = false;
        g.x = (g.x + wide).min(end);
    }
}
