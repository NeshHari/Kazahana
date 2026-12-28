//! Keys. The usual set is the table here, the Vim set is in `vim.rs`. The face passes in each press
//! and gets back the edits, and what only the face can do.
use crate::{Act, Caret, Edit, Ink, Seen, To, vim::Vim, walk};

/// A key by its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// Any key that writes something: its letter without Ctrl, Alt or Shift.
    Char(char),
    Enter,
    Tab,
    Escape,
    Backspace,
    Delete,
    Insert,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Press {
    pub key: Key,
    /// The text it writes, after Shift, AltGr and dead keys.
    pub text: String,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub logo: bool,
}
impl Press {
    pub fn new(key: Key) -> Press {
        Press {
            key,
            text: if let Key::Char(c) = key { c.to_string() } else { String::new() },
            ctrl: false,
            alt: false,
            shift: false,
            logo: false,
        }
    }
    pub(crate) fn writes(&self) -> Option<&str> {
        (!self.ctrl && !self.alt && !self.logo && !self.text.is_empty() && !self.text.chars().any(char::is_control))
            .then_some(&self.text)
    }
}

/// What only the face can do.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    Copy(String),
    /// Send the clipboard to `Keys::given`, also when it is empty.
    Paste,
    /// Find the place a page or half a page up or down, then `Act::Put` the caret there.
    Page {
        up: bool,
        half: bool,
        select: bool,
    },
    /// Scroll so that the caret's line is in the middle, at the top or at the bottom.
    Middle,
    Top,
    Bottom,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Heard {
    /// If false, the key means nothing here and the face may use it.
    pub used: bool,
    pub edits: Vec<Edit>,
    pub asks: Vec<Ask>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Usual,
    Normal,
    Insert,
    Visual,
    VisualLine,
}

/// What a key of the usual set does.
#[derive(Clone, Debug, PartialEq)]
pub enum Does {
    Act(Act),
    Go(To),
    Copy,
    Cut,
    Paste,
    Page { up: bool },
}

pub struct Bind {
    pub keys: &'static [&'static str],
    pub does: Does,
}
const fn a(keys: &'static [&'static str], act: Act) -> Bind {
    Bind { keys, does: Does::Act(act) }
}
const fn go(keys: &'static [&'static str], to: To) -> Bind {
    Bind { keys, does: Does::Go(to) }
}

/// The usual set. With Shift, every movement selects.
pub static USUAL: &[Bind] = &[
    go(&["Left"], To::Left),
    go(&["Right"], To::Right),
    go(&["Up"], To::Up),
    go(&["Down"], To::Down),
    go(&["Ctrl+Left"], To::WordLeft),
    go(&["Ctrl+Right"], To::WordRight),
    go(&["Home"], To::LineStart),
    go(&["End"], To::LineEnd),
    go(&["Ctrl+Up"], To::BlockUp),
    go(&["Ctrl+Down"], To::BlockDown),
    go(&["Ctrl+Home"], To::Start),
    go(&["Ctrl+End"], To::End),
    Bind { keys: &["PageUp"], does: Does::Page { up: true } },
    Bind { keys: &["PageDown"], does: Does::Page { up: false } },
    a(&["Enter", "Shift+Enter"], Act::Enter),
    a(&["Backspace", "Shift+Backspace"], Act::Erase(To::Left)),
    a(&["Delete"], Act::Erase(To::Right)),
    a(&["Ctrl+Backspace"], Act::Erase(To::WordLeft)),
    a(&["Ctrl+Delete"], Act::Erase(To::WordRight)),
    a(&["Ctrl+Shift+Backspace"], Act::Erase(To::LineStart)),
    a(&["Ctrl+Shift+Delete"], Act::Erase(To::LineEnd)),
    a(&["Tab", "Ctrl+]"], Act::In),
    a(&["Shift+Tab", "Ctrl+["], Act::Out),
    a(&["Ctrl+Enter"], Act::Tick),
    a(&["Alt+Up"], Act::LinesUp),
    a(&["Alt+Down"], Act::LinesDown),
    a(&["Ctrl+Shift+D"], Act::Double),
    a(&["Ctrl+B"], Act::Around("**")),
    a(&["Ctrl+I"], Act::Around("*")),
    a(&["Ctrl+Shift+X"], Act::Around("~~")),
    a(&["Ctrl+E"], Act::Around("`")),
    a(&["Ctrl+Shift+H"], Act::Around("==")),
    a(&["Ctrl+A"], Act::All),
    a(&["Ctrl+D"], Act::NextSame),
    a(&["Ctrl+Shift+L"], Act::AllSame),
    a(&["Ctrl+Alt+Up"], Act::AddLine(To::Up)),
    a(&["Ctrl+Alt+Down"], Act::AddLine(To::Down)),
    a(&["Ctrl+Z"], Act::Back),
    a(&["Ctrl+Shift+Z", "Ctrl+Y"], Act::Again),
    a(&["Ctrl+Alt+Z"], Act::Earlier),
    a(&["Ctrl+Alt+Shift+Z"], Act::Later),
    Bind { keys: &["Ctrl+C", "Ctrl+Insert"], does: Does::Copy },
    Bind { keys: &["Ctrl+X", "Shift+Delete"], does: Does::Cut },
    Bind { keys: &["Ctrl+V", "Shift+Insert"], does: Does::Paste },
];

/// Whether this press is the key written like this: `Ctrl+Shift+Left`.
pub fn is(press: &Press, mut written: &str) -> bool {
    let (mut ctrl, mut alt, mut shift) = (false, false, false);
    loop {
        if let Some(r) = written.strip_prefix("Ctrl+") {
            (ctrl, written) = (true, r);
        } else if let Some(r) = written.strip_prefix("Alt+") {
            (alt, written) = (true, r);
        } else if let Some(r) = written.strip_prefix("Shift+") {
            (shift, written) = (true, r);
        } else {
            break;
        }
    }
    let same = match press.key {
        Key::Char(c) => {
            let mut w = written.chars();
            w.next().is_some_and(|w| w.to_lowercase().eq(c.to_lowercase())) && w.next().is_none()
        }
        Key::Enter => written == "Enter",
        Key::Tab => written == "Tab",
        Key::Escape => written == "Escape",
        Key::Backspace => written == "Backspace",
        Key::Delete => written == "Delete",
        Key::Insert => written == "Insert",
        Key::Left => written == "Left",
        Key::Right => written == "Right",
        Key::Up => written == "Up",
        Key::Down => written == "Down",
        Key::Home => written == "Home",
        Key::End => written == "End",
        Key::PageUp => written == "PageUp",
        Key::PageDown => written == "PageDown",
    };
    same && press.ctrl == ctrl && press.alt == alt && press.shift == shift && !press.logo
}

/// Turns keys into acts. One for all notes, so that what was copied and what `.` repeats go along.
#[derive(Default)]
pub struct Keys {
    vim: Option<Vim>,
}

impl Keys {
    pub fn new(vim: bool) -> Keys {
        Keys { vim: vim.then(Vim::default) }
    }
    pub fn mode(&self) -> Mode {
        self.vim.as_ref().map_or(Mode::Usual, |v| v.mode)
    }
    /// The unfinished command so far, to be shown: `2d`, `/word`.
    pub fn waiting(&self) -> &str {
        self.vim.as_ref().map_or("", |v| &v.pending)
    }
    /// Where to draw the caret: in a Vim selection it stands on the last character.
    pub fn at(&self, ink: &Ink) -> usize {
        match &self.vim {
            Some(v) => v.at(ink),
            None => ink.leading().at,
        }
    }
    /// Another note is in front: drops what was begun in this one.
    pub fn leave(&mut self, ink: &mut Ink) {
        if let Some(v) = &mut self.vim {
            v.leave(ink);
        }
    }

    /// While an input method is composing, the keys are for it and must not come here.
    pub fn press(&mut self, ink: &mut Ink, press: &Press, seen: &dyn Seen) -> Heard {
        if let Some(v) = &mut self.vim {
            return v.press(ink, press, seen);
        }
        usual(ink, press, seen)
    }
    /// Text from an input method rather than a key.
    pub fn write(&mut self, ink: &mut Ink, text: &str) -> Vec<Edit> {
        match &mut self.vim {
            Some(v) => v.write(ink, text),
            None => ink.act(Act::Write(text.into()), &|_, _| None),
        }
    }
    /// The clipboard, in answer to `Ask::Paste`.
    pub fn given(&mut self, ink: &mut Ink, text: &str, seen: &dyn Seen) -> Heard {
        if let Some(v) = &mut self.vim {
            return v.given(ink, text, seen);
        }
        Heard { used: true, edits: ink.act_by(Act::Paste(text.into()), seen), asks: vec![] }
    }
}

/// The selection, or the whole lines if nothing is selected.
fn picked(ink: &Ink) -> (String, Option<Vec<Caret>>) {
    let t = ink.text();
    let all: Vec<&str> = ink.carets().iter().filter(|c| !c.is_empty()).map(|c| &t[c.range()]).collect();
    if !all.is_empty() {
        return (all.join("\n"), None);
    }
    let mut lines: Vec<Caret> =
        ink.carets().iter().map(|c| Caret::over(walk::line_start(t, c.at)..walk::line_after(t, c.at))).collect();
    lines.dedup();
    let mut s: String = lines.iter().map(|l| &t[l.range()]).collect();
    if !s.is_empty() && !s.ends_with('\n') {
        s.push('\n');
    }
    (s, Some(lines))
}

pub(crate) fn usual(ink: &mut Ink, press: &Press, seen: &dyn Seen) -> Heard {
    let mut out = Heard { used: true, ..Heard::default() };
    if press.key == Key::Escape && (ink.carets().len() > 1 || !ink.leading().is_empty()) {
        ink.act_by(Act::OneCaret, seen);
        return out;
    }
    let mut plain = press.clone();
    plain.shift = false;
    let find = |p: &Press| USUAL.iter().find(|b| b.keys.iter().any(|k| is(p, k)));
    let bind = find(press).map(|b| (b, false)).or_else(|| {
        find(&plain).filter(|b| press.shift && matches!(b.does, Does::Go(_) | Does::Page { .. })).map(|b| (b, true))
    });
    match bind {
        Some((b, select)) => match &b.does {
            Does::Act(a) => out.edits = ink.act_by(a.clone(), seen),
            Does::Go(to) => out.edits = ink.act_by(Act::Go { to: *to, select }, seen),
            Does::Page { up } => out.asks.push(Ask::Page { up: *up, half: false, select }),
            Does::Paste => out.asks.push(Ask::Paste),
            Does::Copy => {
                let (s, _) = picked(ink);
                if !s.is_empty() {
                    out.asks.push(Ask::Copy(s));
                }
            }
            Does::Cut => {
                let (s, lines) = picked(ink);
                if !s.is_empty() {
                    out.asks.push(Ask::Copy(s));
                    // The clipboard has it, so it can be deleted; not in a locked note.
                    if !ink.locked {
                        if let Some(l) = lines {
                            ink.choose(&l);
                        }
                        out.edits = ink.act_by(Act::Erase(To::Right), seen);
                    }
                }
            }
        },
        None => match press.writes() {
            Some(s) => out.edits = ink.act_by(Act::Write(s.into()), seen),
            None => out.used = false,
        },
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Flat;
    impl Seen for Flat {
        fn x(&self, _: usize) -> f32 {
            0.
        }
        fn step(&self, _: usize, _: To, _: f32) -> Option<usize> {
            None
        }
    }
    fn press(written: &str) -> Press {
        let last = written.rsplit('+').next().unwrap();
        let named = [
            ("Enter", Key::Enter),
            ("Tab", Key::Tab),
            ("Escape", Key::Escape),
            ("Backspace", Key::Backspace),
            ("Delete", Key::Delete),
            ("Insert", Key::Insert),
            ("Left", Key::Left),
            ("Right", Key::Right),
            ("End", Key::End),
        ];
        let key = named.iter().find(|n| n.0 == last).map_or_else(|| Key::Char(last.chars().next().unwrap()), |n| n.1);
        Press {
            ctrl: written.contains("Ctrl+"),
            alt: written.contains("Alt+"),
            shift: written.contains("Shift+"),
            ..Press::new(key)
        }
    }
    #[test]
    fn no_key_means_two_things() {
        let mut all: Vec<_> = USUAL.iter().flat_map(|b| b.keys).collect();
        let n = all.len();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), n);
    }
    #[test]
    fn the_usual_keys() {
        let (mut k, mut i) = (Keys::new(false), Ink::new("one two"));
        let mut hit = |i: &mut Ink, w: &str| k.press(i, &press(w), &Flat);
        hit(&mut i, "Ctrl+Shift+Left");
        assert_eq!(i.leading(), Caret { at: 4, from: 7 });
        assert_eq!(hit(&mut i, "Ctrl+C").asks, [Ask::Copy("two".into())]);
        hit(&mut i, "Ctrl+B");
        assert_eq!(i.text(), "one **two**");
        hit(&mut i, "Escape");
        assert!(i.leading().is_empty());
        assert!(!hit(&mut i, "Escape").used && !hit(&mut i, "Ctrl+N").used);
        let h = hit(&mut i, "Ctrl+X");
        assert_eq!((h.asks, i.text()), (vec![Ask::Copy("one **two**\n".into())], ""));
        hit(&mut i, "Ctrl+Z");
        assert_eq!(i.text(), "one **two**");
        i.locked = true;
        hit(&mut i, "Ctrl+X");
        hit(&mut i, "x");
        assert_eq!(i.text(), "one **two**");
    }
}
