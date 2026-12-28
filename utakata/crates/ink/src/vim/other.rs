//! The commands that are neither a movement nor an operator: in the text, and on a selection.
use super::{
    Blind, Extent, Typed, Vim, Wait,
    go::{at_column, breaks, column, hold_in},
    operate::other_case,
    read::{Command, What},
};
use crate::{
    Act, Caret, Ink, Seen,
    keys::{Ask, Heard, Key, Mode, Press},
    list,
    walk::*,
};

impl Vim {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn other(
        &mut self,
        ink: &mut Ink,
        key: &str,
        arg: char,
        c: &Command,
        extent: Option<Extent>,
        seen: &dyn Seen,
        out: &mut Heard,
    ) {
        let n = c.count.unwrap_or(1);
        let half = |up, half| Ask::Page { up, half, select: false };
        match key {
            "\u{4}" => return out.asks.push(half(false, true)),
            "\u{15}" => return out.asks.push(half(true, true)),
            "\u{6}" => return out.asks.push(half(false, false)),
            "\u{2}" => return out.asks.push(half(true, false)),
            "zz" => return out.asks.push(Ask::Middle),
            "zt" => return out.asks.push(Ask::Top),
            "zb" => return out.asks.push(Ask::Bottom),
            _ => {}
        }
        if self.visual() || extent.is_some() {
            return self.selected(ink, key, arg, c, extent, seen, out);
        }
        let t = ink.text();
        let p = self.here;
        let (s, e) = (line_start(t, p), line_end(t, p));
        let go = |k: &str| What::Go(k.into(), String::new());
        match key {
            "x" | "X" | "D" | "C" | "s" | "S" | "Y" => {
                if s == e && matches!(key, "x" | "X" | "D") {
                    return;
                }
                let (op, what) = match key {
                    "x" => ('d', go("l")),
                    "X" => ('d', go("h")),
                    "D" => ('d', go("$")),
                    "C" => ('c', go("$")),
                    "s" => ('c', go("l")),
                    "S" => ('c', What::Lines),
                    _ => ('y', go("$")),
                };
                if s == e && (key == "s" || (key == "C" && n == 1)) {
                    return self.begin(ink, p, 1);
                }
                self.worked = false;
                self.operate(ink, op, &what, c, out);
            }
            "i" => self.begin(ink, p, n),
            "a" => {
                let q = if s == e { p } else { next(t, p) };
                self.begin(ink, q, n);
            }
            "I" => {
                let q = s + list::indent(t, s);
                self.begin(ink, q, n);
            }
            "A" => self.begin(ink, e, n),
            "o" | "O" => {
                let it = list::item(t, s).filter(|i| ink.ways.points && !t[i.head..e].trim().is_empty());
                if let Some(i) = it
                    && key == "O"
                {
                    let new = format!("{}{}\n", &t[s..i.point], list::point_after(t, &i, i.number.map(|n| n.0)));
                    let at = s + new.len() - 1;
                    out.edits.extend(ink.change(vec![(s..s, new)]));
                    out.edits.extend(ink.recount(s));
                    self.begin(ink, at, 1);
                } else if key == "o" {
                    ink.choose(&[Caret::here(e)]);
                    if list::item(ink.text(), s).is_some_and(|i| i.head >= e) {
                        out.edits.extend(ink.act_by(Act::Write("\n".into()), seen));
                    } else {
                        out.edits.extend(ink.act_by(Act::Enter, seen));
                    }
                    let at = ink.leading().at;
                    self.begin(ink, at, 1);
                } else {
                    let new = format!("{}\n", &t[s..s + list::indent(t, s)]);
                    let at = s + new.len() - 1;
                    out.edits.extend(ink.change(vec![(s..s, new)]));
                    self.begin(ink, at, 1);
                }
                (self.set_in, self.opened, self.times) = (true, true, n);
            }
            "J" => self.together(ink, s, n.max(2) - 1, out),
            "r" => {
                let mut q = p;
                for _ in 0..n {
                    if q >= e {
                        self.worked = false;
                        return;
                    }
                    q = next(t, q);
                }
                let new = if arg == '\r' { "\n".to_string() } else { arg.to_string().repeat(n) };
                let to = if arg == '\r' { p + 1 } else { p + new.len() - arg.len_utf8() };
                out.edits.extend(ink.change(vec![(p..q, new)]));
                self.stand(ink, to);
            }
            "~" => {
                let mut q = p;
                for _ in 0..n {
                    if q < e {
                        q = next(t, q);
                    }
                }
                let new = other_case(&t[p..q]);
                let to = p + new.len();
                if new != t[p..q] {
                    out.edits.extend(ink.change(vec![(p..q, new)]));
                }
                self.stand(ink, to);
            }
            "\u{1}" | "\u{18}" => {
                let b = t.as_bytes();
                let mut i = p;
                while i > s && b[i.min(b.len() - 1)].is_ascii_digit() && b[i - 1].is_ascii_digit() {
                    i -= 1;
                }
                while i < e && !b[i].is_ascii_digit() {
                    i += 1;
                }
                if i >= e {
                    return;
                }
                let mut z = i;
                while z < e && b[z].is_ascii_digit() {
                    z += 1;
                }
                let minus = i > s && b[i - 1] == b'-';
                let from = i - minus as usize;
                let Ok(was) = t[from..z].parse::<i128>() else { return };
                let now = was + if key == "\u{1}" { n as i128 } else { -(n as i128) };
                // Leading zeros stay, as many as there is room for.
                let digits = now.unsigned_abs().to_string();
                let wide = if b[i] == b'0' { z - i } else { 0 };
                let new = format!("{}{digits:0>wide$}", if now < 0 { "-" } else { "" });
                let to = from + new.len() - 1;
                out.edits.extend(ink.change(vec![(from..z, new)]));
                self.stand(ink, to);
            }
            "p" | "P" => self.fetch(
                ink,
                c.reg,
                Wait { after: key == "p", count: n, over: None, keep: false, writing: false },
                seen,
                out,
            ),
            "u" | "\u{12}" | "g-" | "g+" => {
                ink.hold(false);
                let act = match key {
                    "u" => Act::Back,
                    "g-" => Act::Earlier,
                    "g+" => Act::Later,
                    _ => Act::Again,
                };
                for _ in 0..n {
                    out.edits.extend(ink.act_by(act.clone(), seen));
                }
                let to = ink.leading().range().start;
                self.stand(ink, to);
            }
            "." => {
                let Some(mut d) = self.done.clone() else { return };
                if c.count.is_some() && d.extent.is_none() {
                    d.command.count = c.count;
                    self.done = Some(d.clone());
                }
                self.again = true;
                let seen = &Blind;
                self.run(ink, d.command, d.extent, seen, out);
                if self.mode == Mode::Insert {
                    for k in d.typed {
                        match k {
                            Typed::Key(k) => self.insert(ink, &k, seen, out),
                            Typed::Text(s) => out.edits.extend(self.write(ink, &s)),
                        }
                    }
                    self.insert(ink, &Press::new(Key::Escape), seen, out);
                }
                self.again = false;
            }
            "v" | "V" => {
                self.mode = if key == "v" { Mode::Visual } else { Mode::VisualLine };
                self.anchor = p;
                self.draw(ink);
            }
            "gv" => {
                if let Some((a, h, m)) = self.before {
                    let t = ink.text();
                    (self.anchor, self.here, self.mode) = (hold_in(t, snug(t, a)), hold_in(t, snug(t, h)), m);
                    self.draw(ink);
                }
            }
            _ => {}
        }
    }

    /// Joins the line at `s` with that many after it.
    fn together(&mut self, ink: &mut Ink, s: usize, more: usize, out: &mut Heard) {
        let t = ink.text();
        let (mut all, mut l, mut at) = (vec![], s, None);
        let mut by = 0isize;
        for _ in 0..more {
            let e = line_end(t, l);
            let m = line_after(t, l);
            if m <= e {
                break;
            }
            let words = m + list::indent(t, m);
            let nothing = t[..e].ends_with([' ', '\t'])
                || breaks(t, words)
                || t[words..].starts_with(')')
                || (e == l && all.is_empty());
            let new = if nothing { "" } else { " " };
            at = Some((e as isize + by) as usize);
            by += new.len() as isize - (words - e) as isize;
            all.push((e..words, new.to_string()));
            l = m;
        }
        let Some(at) = at else {
            self.worked = false;
            if more > 1 {
                self.stand(ink, s);
            } else {
                self.stand(ink, self.here);
            }
            return;
        };
        out.edits.extend(ink.change(all));
        self.stand(ink, at);
    }

    /// A command on the selection, or on as much as was selected when it is repeated.
    #[allow(clippy::too_many_arguments)]
    fn selected(
        &mut self,
        ink: &mut Ink,
        key: &str,
        arg: char,
        c: &Command,
        extent: Option<Extent>,
        seen: &dyn Seen,
        out: &mut Heard,
    ) {
        let t = ink.text();
        if self.visual() {
            match key {
                "v" | "V" => {
                    let to = if key == "v" { Mode::Visual } else { Mode::VisualLine };
                    if self.mode == to {
                        return self.leave_visual(ink);
                    }
                    self.mode = to;
                    return self.draw(ink);
                }
                "o" => {
                    std::mem::swap(&mut self.anchor, &mut self.here);
                    return self.draw(ink);
                }
                _ => {}
            }
        }
        let (r, mut whole, last) = match extent.filter(|_| !self.visual()) {
            Some(x) => {
                let s = if x.whole { line_start(t, self.here) } else { self.here };
                let mut l = s;
                for _ in 0..x.lines {
                    let m = line_after(t, l);
                    if m >= t.len() && !t.ends_with('\n') {
                        break;
                    }
                    l = m;
                }
                let mut e = l;
                if x.whole {
                    e = line_after(t, l);
                } else {
                    for _ in 0..x.letters {
                        let end = breaks(t, e);
                        e = next(t, e);
                        if end {
                            break;
                        }
                    }
                }
                // In whole lines a change of case begins at the caret, everything else at the line's start.
                (
                    if x.whole && matches!(key, "~" | "u" | "U" | "g~" | "gu" | "gU") { self.here } else { s }
                        ..e.max(s),
                    x.whole,
                    if x.whole { line_end(t, l) } else { prev(t, e).max(s) },
                )
            }
            None => (self.drawn(ink).range(), self.mode == Mode::VisualLine, self.anchor.max(self.here).min(t.len())),
        };
        if self.visual() {
            self.before = Some((self.anchor, self.here, self.mode));
        }
        self.mode = Mode::Normal;
        // Whole lines, and these keys, leave the caret in its column.
        self.here = if whole || matches!(key, ">" | "<" | "D" | "X") {
            at_column(t, line_start(t, r.start), column(t, self.here))
        } else {
            r.start
        };
        let op = match key {
            "d" | "x" => 'd',
            "c" | "s" => 'c',
            "y" => 'y',
            "u" | "gu" => 'u',
            "U" | "gU" => 'U',
            "~" | "g~" => '~',
            ">" => '>',
            "<" => '<',
            "D" | "X" => {
                whole = true;
                'd'
            }
            "C" | "S" | "R" => {
                whole = true;
                'c'
            }
            "Y" => {
                whole = true;
                'y'
            }
            "J" => {
                let lines = t[r.start..last].matches('\n').count();
                let s = line_start(t, r.start);
                self.here = r.start;
                return self.together(ink, s, lines.max(1), out);
            }
            "r" => {
                let new: String = if arg == '\r' {
                    t[r.clone()].to_string()
                } else {
                    let mut s = String::new();
                    let mut q = r.start;
                    while q < r.end {
                        if breaks(t, q) {
                            s.push_str(&t[q..next(t, q)]);
                        } else {
                            s.push(arg);
                        }
                        q = next(t, q);
                    }
                    s
                };
                let at = r.start;
                if new != t[r.clone()] {
                    out.edits.extend(ink.change(vec![(r, new)]));
                }
                return self.stand(ink, at);
            }
            "p" | "P" => {
                return self.fetch(
                    ink,
                    c.reg,
                    Wait {
                        after: false,
                        count: c.count.unwrap_or(1),
                        over: Some((r, whole)),
                        keep: key == "p",
                        writing: false,
                    },
                    seen,
                    out,
                );
            }
            _ => {
                let at = r.start;
                return self.stand(ink, at);
            }
        };
        self.apply(
            ink,
            op,
            if whole || matches!(op, '>' | '<') { r.start..last.max(r.start) } else { r },
            whole,
            c.reg,
            c.count.unwrap_or(1),
            out,
        );
    }
}
