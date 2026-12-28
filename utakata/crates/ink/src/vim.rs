//! The Vim set of keys. It does what Vim does: `tests/vim.txt` holds the answers of a real one,
//! asked by `tests/vim.py`, and the tests compare. Where Neovim has other defaults (the column
//! stays, `Y` copies to the end of the line) we follow Neovim. In lists `o`, `>`, `<` and the
//! renumbering follow our own rules for lists.
//!
//! Not here: blocks (`Ctrl-V`), sentences, tags, marks, macros, numbered registers, `:`.
//!
//! This file holds what is remembered from key to key, and leads from a key to the command that is
//! run. What the commands do is in `vim/`.
mod go;
mod insert;
mod object;
mod operate;
mod other;
mod read;
mod registers;

use crate::{
    Act, Caret, Ink, Seen, To,
    find::Finder,
    keys::{Heard, Key, Mode, Press},
    walk::*,
};
use go::hold_in;
use read::{Command, Read, What, read};
use std::{collections::HashMap, ops::Range};

/// The most bytes a count before a command may produce. More would be a slip of the finger, and
/// could use up all memory.
const MOST: usize = 10 << 20;

/// For a repeated command: what the face shows belongs to the text before it.
struct Blind;
impl Seen for Blind {
    fn x(&self, _: usize) -> f32 {
        0.
    }
    fn step(&self, _: usize, _: To, _: f32) -> Option<usize> {
        None
    }
}

#[derive(Clone, Debug)]
enum Typed {
    Key(Press),
    Text(String),
}

/// How much a repeated command covers if it was a selection the first time.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Extent {
    lines: usize,
    letters: usize,
    whole: bool,
}

#[derive(Clone, Debug)]
struct Done {
    command: Command,
    extent: Option<Extent>,
    typed: Vec<Typed>,
}

/// A paste that waits for the clipboard.
#[derive(Clone, Debug)]
struct Wait {
    after: bool,
    count: usize,
    over: Option<(Range<usize>, bool)>,
    keep: bool,
    writing: bool,
}

pub(crate) struct Vim {
    pub mode: Mode,
    pub pending: String,
    anchor: usize,
    here: usize,
    /// The column that up and down keep to; the largest number means the end of the line.
    column: Option<usize>,
    found: Option<(char, String)>,
    search: Option<(Finder, bool)>,
    named: HashMap<char, (String, bool)>,
    own: (String, bool),
    done: Option<Done>,
    now: Option<Done>,
    times: usize,
    wait: Option<Wait>,
    line: Vec<Press>,
    /// The line was indented by itself and nothing is written in it yet.
    set_in: bool,
    /// The operator had something to work on; otherwise it is not repeated.
    worked: bool,
    /// A line was opened, so with a count each copy gets a line of its own.
    opened: bool,
    before: Option<(usize, usize, Mode)>,
    again: bool,
}
impl Default for Vim {
    fn default() -> Vim {
        Vim {
            mode: Mode::Normal,
            pending: String::new(),
            anchor: 0,
            here: 0,
            column: None,
            found: None,
            search: None,
            named: HashMap::new(),
            own: Default::default(),
            done: None,
            now: None,
            times: 1,
            wait: None,
            line: vec![],
            set_in: false,
            worked: true,
            opened: false,
            before: None,
            again: false,
        }
    }
}

impl Vim {
    pub fn at(&self, ink: &Ink) -> usize {
        // The position may be from the note that was in front before, or from before somebody else
        // changed the text.
        if matches!(self.mode, Mode::Visual | Mode::VisualLine) {
            ink.text().floor_char_boundary(self.here)
        } else {
            ink.leading().at
        }
    }

    pub fn leave(&mut self, ink: &mut Ink) {
        ink.hold(false);
        if self.mode == Mode::Insert {
            self.done = self.now.take();
        }
        (self.mode, self.wait, self.now, self.column) = (Mode::Normal, None, None, None);
        self.pending.clear();
        self.line.clear();
    }

    pub fn press(&mut self, ink: &mut Ink, press: &Press, seen: &dyn Seen) -> Heard {
        let mut out = Heard { used: true, ..Heard::default() };
        // Keys pressed before the clipboard has answered wait for their turn.
        if self.wait.is_some() {
            self.line.push(press.clone());
            return out;
        }
        if self.mode == Mode::Insert {
            self.insert(ink, press, seen, &mut out);
            return out;
        }

        // The mouse may have put the caret elsewhere or selected something.
        let c = ink.leading();
        if self.mode == Mode::Normal {
            if !c.is_empty() {
                let t = ink.text();
                self.mode = Mode::Visual;
                let (a, z) = (c.range().start, prev(t, c.range().end));
                (self.anchor, self.here) = if c.at < c.from { (z, a) } else { (a, z) };
            } else {
                let p = hold_in(ink.text(), c.at);
                if p != self.here {
                    self.column = None;
                }
                self.here = p;
            }
        } else if c != self.drawn(ink) {
            (self.mode, self.here) = (Mode::Normal, hold_in(ink.text(), c.at));
            if !c.is_empty() {
                return self.press(ink, press, seen);
            }
        }
        let searching = self.pending.contains(['/', '?'])
            && matches!(read(&self.pending, self.visual()), Read::More)
            && !self.pending.ends_with(['f', 't', 'F', 'T', 'r', '"']);
        let key = match press.key {
            _ if press.logo || press.alt => {
                out.used = false;
                return out;
            }
            Key::Escape => '\u{1b}',
            Key::Char('[') if press.ctrl => '\u{1b}',
            Key::Char(c) if press.ctrl => match c.to_ascii_lowercase() {
                c @ ('a' | 'x' | 'd' | 'u' | 'f' | 'b' | 'r') => (c as u8 & 31) as char,
                'e' | 'y' | 'v' | 'w' | 'o' | 'i' | 'c' if !searching => {
                    out.used = c == 'c';
                    if c == 'c' {
                        '\u{1b}'
                    } else {
                        return out;
                    }
                }
                _ => {
                    out.used = false;
                    return out;
                }
            },
            _ if press.ctrl => {
                out.used = false;
                return out;
            }
            Key::Char(_) => match press.text.chars().next() {
                Some(c) => c,
                None => return out,
            },
            Key::Enter => '\r',
            Key::Backspace => '\u{8}',
            Key::Left => 'h',
            Key::Right => 'l',
            Key::Up => 'k',
            Key::Down => 'j',
            Key::Home => '0',
            Key::End => '$',
            Key::Delete => 'x',
            Key::PageUp => '\u{2}',
            Key::PageDown => '\u{6}',
            Key::Insert => 'i',
            Key::Tab => {
                out.used = false;
                return out;
            }
        };
        if key == '\u{1b}' {
            let idle = self.pending.is_empty() && self.mode == Mode::Normal;
            self.pending.clear();
            if self.visual() {
                self.leave_visual(ink);
            } else if ink.carets().len() > 1 {
                ink.act_by(Act::OneCaret, seen);
            } else if idle {
                out.used = false;
            }
            return out;
        }
        if searching && key == '\u{8}' {
            self.pending.pop();
            return out;
        }
        if searching && !matches!(press.key, Key::Char(_) | Key::Enter) {
            return out;
        }
        self.pending.push(key);
        if searching && key != '\r' {
            self.pending.pop();
            self.pending.push_str(&press.text);
            return out;
        }
        match read(&self.pending, self.visual()) {
            Read::More => {}
            Read::No => self.pending.clear(),
            Read::Yes(c) => {
                self.pending.clear();
                self.run(ink, c, None, seen, &mut out);
            }
        }
        out
    }

    fn visual(&self) -> bool {
        matches!(self.mode, Mode::Visual | Mode::VisualLine)
    }
    /// The selection as the text shows it, with the character the caret stands on.
    fn drawn(&self, ink: &Ink) -> Caret {
        let t = ink.text();
        let (a, h) = (self.anchor.min(t.len()), self.here.min(t.len()));
        let (s, e) = (a.min(h), a.max(h));
        let r = if self.mode == Mode::VisualLine { line_start(t, s)..line_after(t, e) } else { s..next(t, e) };
        if h < a { Caret { at: r.start, from: r.end } } else { Caret::over(r) }
    }
    fn draw(&mut self, ink: &mut Ink) {
        let c = self.drawn(ink);
        ink.choose(&[c]);
    }
    fn leave_visual(&mut self, ink: &mut Ink) {
        self.before = Some((self.anchor, self.here, self.mode));
        self.mode = Mode::Normal;
        self.stand(ink, self.here);
    }
    fn stand(&mut self, ink: &mut Ink, p: usize) {
        self.here = hold_in(ink.text(), snug(ink.text(), p));
        ink.choose(&[Caret::here(self.here)]);
    }

    fn run(&mut self, ink: &mut Ink, c: Command, extent: Option<Extent>, seen: &dyn Seen, out: &mut Heard) {
        // With several carets, commands follow the leading one.
        if ink.carets().len() > 1 {
            let c = ink.leading();
            ink.choose(&[c]);
        }
        ink.hold(true);
        let changes = c.op.is_some_and(|o| o != 'y')
            || matches!(&c.what, What::Other(o, _) if (o == "u" && self.visual()) || !matches!(o.as_str(), "u" | "\u{12}" | "." | "Y" | "v" | "V" | "gv" | "g-" | "g+" | "zz" | "zt" | "zb" | "\u{4}" | "\u{15}" | "\u{6}" | "\u{2}" | "y" | "o") || (o == "o" && !self.visual()));
        if changes && ink.locked {
            ink.hold(false);
            if self.visual() {
                self.leave_visual(ink);
            }
            return;
        }
        if changes && !self.again {
            let extent = extent.or_else(|| self.visual().then(|| self.extent(ink)));
            self.now = Some(Done { command: c.clone(), extent, typed: vec![] });
        }
        self.times = 1;
        self.worked = c.op.is_none();
        match (c.op, &c.what) {
            (Some(op), what) => self.operate(ink, op, what, &c, out),
            (None, What::Go(key, arg)) => {
                let t = ink.text();
                if matches!(key.as_str(), "gj" | "gk") {
                    let to = if key == "gj" { To::Down } else { To::Up };
                    let x = seen.x(self.here);
                    let mut p = self.here;
                    for _ in 0..c.count.unwrap_or(1) {
                        p = seen.step(p, to, x).unwrap_or(p);
                    }
                    self.here = hold_in(t, p);
                } else if let Some((p, _)) = self.go(t, self.here, key, arg, c.count, None) {
                    // A selection may include the line break. Without one the caret stays on a letter.
                    self.here = if self.visual() { if key == "$" { line_end(t, p) } else { p } } else { hold_in(t, p) };
                }
                if self.visual() {
                    self.draw(ink);
                } else {
                    self.stand(ink, self.here);
                }
            }
            (None, What::Object(how, o)) => {
                let t = ink.text();
                let found = self.object(t, self.here, *how, *o, c.count.unwrap_or(1));
                let (a, h) = (self.anchor.min(self.here), self.anchor.max(self.here));
                let same =
                    |r: &(Range<usize>, bool)| r.0.start >= a && if r.1 { r.0.end <= h } else { prev(t, r.0.end) <= h };
                let found = if a != h && found.as_ref().is_some_and(same) {
                    // Pressed again, it adds the next one, or takes the one around it.
                    if matches!(o, 'w' | 'W' | 'p') {
                        self.object(t, next(t, h), *how, *o, c.count.unwrap_or(1)).map(|r| (a..r.0.end, r.1))
                    } else {
                        self.object(t, self.here, *how, *o, c.count.unwrap_or(1) + 1)
                    }
                } else {
                    found
                };
                if let Some((r, whole)) = found
                    && (whole || r.start < r.end)
                {
                    (self.anchor, self.here) = (r.start, if whole { r.end } else { prev(t, r.end) });
                    self.mode = if whole { Mode::VisualLine } else { Mode::Visual };
                    self.draw(ink);
                }
            }
            (None, What::Lines) => {}
            (None, What::Other(key, arg)) => self.other(ink, key, *arg, &c, extent, seen, out),
        }
        if !matches!(&c.what, What::Go(k, _) if matches!(k.as_str(), "j" | "k" | "$") ) {
            self.column = None;
        }
        if self.mode != Mode::Insert && self.wait.is_none() {
            ink.hold(false);
            if !self.again
                && let Some(d) = self.now.take()
                && self.worked
            {
                self.done = Some(d);
            }
        }
    }

    fn extent(&self, ink: &Ink) -> Extent {
        let t = ink.text();
        let r = self.drawn(ink).range();
        let last = self.anchor.max(self.here).min(t.len());
        let lines = t[r.start..last].matches('\n').count();
        let whole = self.mode == Mode::VisualLine;
        let from = if lines == 0 { r.start } else { line_start(t, last) };
        let (mut p, mut letters) = (from, 0);
        while p < r.end {
            p = next(t, p);
            letters += 1;
        }
        Extent { lines, letters, whole }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        go::{at_column, column},
        *,
    };
    use crate::Ask;

    struct Lines(String);
    impl Seen for Lines {
        fn x(&self, p: usize) -> f32 {
            column(&self.0, p) as f32
        }
        fn step(&self, p: usize, to: To, x: f32) -> Option<usize> {
            let l = line_start(&self.0, p);
            let l = if to == To::Up {
                line_start(&self.0, l.checked_sub(1)?)
            } else {
                let m = line_after(&self.0, l);
                if m >= self.0.len() {
                    return None;
                }
                m
            };
            Some(at_column(&self.0, l, x as usize))
        }
    }
    /// Presses all of it; `^X` is Ctrl and X, `\e` and `\r` as usual. The clipboard answers at once.
    fn play(k: &mut crate::Keys, i: &mut Ink, clip: &mut String, keys: &str) {
        for c in keys.chars() {
            let p = match c {
                '\u{1b}' => Press::new(Key::Escape),
                '\r' => Press::new(Key::Enter),
                '\u{8}' => Press::new(Key::Backspace),
                c if (c as u32) < 27 => Press { ctrl: true, ..Press::new(Key::Char((c as u8 + 96) as char)) },
                c => Press::new(Key::Char(c)),
            };
            let seen = Lines(i.text().into());
            let mut h = k.press(i, &p, &seen);
            while !h.asks.is_empty() {
                let mut paste = false;
                for a in h.asks.drain(..) {
                    match a {
                        Ask::Copy(s) => *clip = s,
                        Ask::Paste => paste = true,
                        _ => {}
                    }
                }
                if paste {
                    h = k.given(i, clip, &seen);
                }
            }
        }
    }

    /// Each case: the text, where the caret is, the keys, and what Vim made of it.
    #[test]
    fn as_vim_does_it() {
        let all = include_str!("../tests/vim.txt");
        // The cases where we differ on purpose, with the reasons.
        let not: Vec<&str> = include_str!("../tests/vim-not.txt").lines().collect();
        let un = |s: &str| {
            s.replace("\\n", "\n")
                .replace("\\e", "\u{1b}")
                .replace("\\r", "\r")
                .replace("\\b", "\u{8}")
                .replace("^A", "\u{1}")
                .replace("^X", "\u{18}")
        };
        let (mut wrong, mut count) = (vec![], 0);
        for case in all.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let part: Vec<&str> = case.split('\t').collect();
            let [text, at, keys, end, stood] = part[..] else { panic!("{case}") };
            count += 1;
            if not.contains(&format!("{text}\t{at}\t{keys}").as_str()) {
                continue;
            }
            let ours = std::panic::catch_unwind(|| {
                let mut i = Ink::new(&un(text));
                i.ways.points = false;
                i.choose(&[Caret::here(at.parse().unwrap())]);
                let (mut k, mut clip) = (crate::Keys::new(true), "zz".to_string());
                play(&mut k, &mut i, &mut clip, &format!("{}\u{1b}", un(keys)));
                (i.text().replace('\n', "\\n"), k.at(&i).to_string())
            })
            .unwrap_or(("broken".into(), "".into()));
            if ours != (end.to_string(), stood.to_string()) {
                wrong.push((
                    keys.len(),
                    format!("{text:?} at {at}: {keys}\n   vim  {end:?} {stood}\n   ours {:?} {}", ours.0, ours.1),
                ));
            }
        }
        assert!(count > 1000, "only {count} cases");
        wrong.sort();
        let wrong: Vec<_> = wrong.into_iter().map(|w| w.1).collect();
        assert!(
            wrong.is_empty(),
            "{} of {count} are not as in Vim:\n{}",
            wrong.len(),
            wrong[..wrong.len().min(400)].join("\n")
        );
    }

    fn after(text: &str, at: usize, keys: &str) -> (String, usize) {
        let mut i = Ink::new(text);
        i.choose(&[Caret::here(at)]);
        let mut k = crate::Keys::new(true);
        play(&mut k, &mut i, &mut String::new(), keys);
        let at = k.at(&i);
        (i.text().into(), at)
    }
    #[test]
    fn lists_and_one_step() {
        assert_eq!(after("1. a\n2. b", 0, "onew\u{1b}").0, "1. a\n2. new\n3. b");
        assert_eq!(after("1. a\n2. b", 5, "Onew\u{1b}").0, "1. a\n2. new\n3. b");
        assert_eq!(after("1. a\n2. b\n3. c", 5, "dd").0, "1. a\n2. c");
        assert_eq!(after("- a\n- b\n  - c", 4, ">>").0, "- a\n  - b\n    - c");
        // All that is written between i and Escape is taken back at once.
        assert_eq!(after("x", 0, "Aone two three\u{1b}u"), ("x".into(), 0));
        assert_eq!(after("one two", 0, "cwa b c\u{1b}u").0, "one two");
        assert_eq!(after("one two", 0, "\"adw\"ap").0, "tone wo");
    }
    #[test]
    fn a_slip_in_the_number_ends_soon() {
        let all = "- a\n  - b\n- c\n1. d\nword word\n".repeat(20);
        let number = if cfg!(debug_assertions) { 9999 } else { 99_999 };
        for keys in ["V", "Vj", "ggVG", ""] {
            for what in [
                ">",
                "<",
                "J",
                "p",
                "P",
                "x",
                "ohello\u{1b}",
                "ihello\r\u{1b}",
                "Aa b\u{8}\u{1b}",
                "~",
                "rx",
                "\u{1}",
                "u",
                "w",
                "}",
                "dw",
                "cwx\u{1b}",
                ".",
            ] {
                let began = std::time::Instant::now();
                let (mut k, mut i, mut clip) = (crate::Keys::new(true), Ink::new(&all), "x".repeat(1 << 16));
                play(&mut k, &mut i, &mut clip, &format!("yyx{keys}{number}{what}\u{1b}"));
                assert!(i.text().len() < 40 << 20, "{keys} {what}: {}", i.text().len());
                let took = began.elapsed();
                if took.as_millis() > 300 {
                    println!("{number}{what} after {keys:?}: {took:?}");
                }
                assert!(took.as_secs() < 20, "{number}{what} after {keys:?}: {took:?}");
            }
        }
    }
    #[test]
    fn what_is_waiting_is_shown() {
        let (mut k, mut i, mut clip) = (crate::Keys::new(true), Ink::new("one two"), String::new());
        play(&mut k, &mut i, &mut clip, "2d");
        assert_eq!(k.waiting(), "2d");
        play(&mut k, &mut i, &mut clip, "\u{1b}/tw");
        assert_eq!(k.waiting(), "/tw");
        play(&mut k, &mut i, &mut clip, "\r");
        assert_eq!((k.waiting(), k.mode()), ("", Mode::Normal));
        i.locked = true;
        play(&mut k, &mut i, &mut clip, "ddix");
        assert_eq!((i.text(), k.mode()), ("one two", Mode::Normal));
    }
}
