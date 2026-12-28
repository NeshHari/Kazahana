//! Writing: how it begins, the keys while it lasts, and what is remembered of it for `.`.
use super::{
    Blind, Done, MOST, Typed, Vim, Wait,
    read::{Command, What},
};
use crate::{
    Act, Caret, Edit, Ink, Seen, To,
    keys::{Ask, Heard, Key, Mode, Press, usual},
    walk::*,
};

impl Vim {
    pub(super) fn begin(&mut self, ink: &mut Ink, at: usize, times: usize) {
        self.mode = Mode::Insert;
        self.times = times;
        (self.set_in, self.opened) = (false, false);
        ink.choose(&[Caret::here(at)]);
    }

    pub(super) fn note(&mut self, t: Typed) {
        if !self.again
            && let Some(d) = &mut self.now
        {
            d.typed.push(t);
        }
    }

    pub fn write(&mut self, ink: &mut Ink, text: &str) -> Vec<Edit> {
        if self.mode != Mode::Insert {
            return vec![];
        }
        self.note(Typed::Text(text.into()));
        ink.act(Act::Write(text.into()), &|_, _| None)
    }

    pub(super) fn insert(&mut self, ink: &mut Ink, press: &Press, seen: &dyn Seen, out: &mut Heard) {
        let ctrl = |c: char| press.ctrl && !press.alt && !press.logo && !press.shift && press.key == Key::Char(c);
        if self.pending == "\u{12}" {
            // Ctrl-R and a letter: inserts that register.
            self.pending.clear();
            if let Some(c) = press.writes().and_then(|s| s.chars().next()) {
                self.fetch(
                    ink,
                    Some(c),
                    Wait { after: false, count: 1, over: None, keep: false, writing: true },
                    seen,
                    out,
                );
            }
            return;
        }
        if press.key == Key::Escape || ctrl('[') || ctrl('c') {
            let t = ink.text();
            let (s, e) = (line_start(t, ink.leading().at), line_end(t, ink.leading().at));
            if self.set_in && s < e && t[s..e].trim().is_empty() {
                out.edits.extend(ink.change(vec![(s..e, String::new())]));
            }
            if self.times > 1 {
                let typed = if self.again { self.done.as_ref() } else { self.now.as_ref() }
                    .map(|d| d.typed.clone())
                    .unwrap_or_default();
                let was = std::mem::replace(&mut self.again, true);
                let most = ink.text().len() + MOST;
                for _ in 1..std::mem::replace(&mut self.times, 1) {
                    if ink.text().len() > most {
                        break;
                    }
                    if self.opened {
                        let e = line_end(ink.text(), ink.leading().at);
                        ink.choose(&[Caret::here(e)]);
                        out.edits.extend(ink.act_by(Act::Enter, &Blind));
                    }
                    for k in &typed {
                        match k {
                            Typed::Key(k) => self.insert(ink, k, &Blind, out),
                            Typed::Text(s) => out.edits.extend(ink.act(Act::Write(s.clone()), &|_, _| None)),
                        }
                    }
                }
                self.again = was;
            }
            ink.hold(false);
            if !self.again
                && let Some(d) = self.now.take()
            {
                self.done = Some(d);
            }
            self.mode = Mode::Normal;
            self.column = None;
            let (t, at) = (ink.text(), ink.leading().at);
            let to = if line_start(t, at) < at { prev(t, at) } else { at };
            if ink.carets().len() == 1 {
                self.stand(ink, to);
            } else {
                self.here = to;
            }
            return;
        }
        if ctrl('r') {
            self.pending = "\u{12}".into();
            return;
        }
        let act = if ctrl('w') {
            Act::Erase(To::WordLeft)
        } else if ctrl('u') {
            Act::Erase(To::LineStart)
        } else if ctrl('h') {
            Act::Erase(To::Left)
        } else if ctrl('t') {
            Act::In
        } else if ctrl('d') {
            Act::Out
        } else if ctrl('j') || ctrl('m') {
            Act::Enter
        } else {
            let moves = matches!(
                press.key,
                Key::Left | Key::Right | Key::Up | Key::Down | Key::Home | Key::End | Key::PageUp | Key::PageDown
            ) && !press.alt;
            if moves {
                // What is written after moving elsewhere is a new change.
                ink.hold(false);
                ink.hold(true);
                self.times = 1;
                if !self.again
                    && let Some(d) = &mut self.now
                {
                    *d = Done {
                        command: Command { reg: None, count: None, op: None, what: What::Other("i".into(), ' ') },
                        extent: None,
                        typed: vec![],
                    };
                }
            }
            if ctrl('v') || (press.shift && press.key == Key::Insert) {
                self.wait = None;
                out.asks.push(Ask::Paste);
                return;
            }
            self.set_in = press.key == Key::Enter;
            if self.set_in {
                // As with every line indented by itself, no spaces are left behind.
                let (t, at) = (ink.text(), ink.leading().at);
                let white = t[at..].bytes().take_while(|b| matches!(b, b' ' | b'\t')).count();
                if white > 0 && ink.carets().len() == 1 {
                    out.edits.extend(ink.change(vec![(at..at + white, String::new())]));
                }
            }
            let h = usual(ink, press, seen);
            if h.used && !moves {
                self.note(Typed::Key(press.clone()));
            }
            out.used = h.used;
            out.edits.extend(h.edits);
            out.asks.extend(h.asks);
            return;
        };
        self.note(Typed::Key(press.clone()));
        self.set_in = act == Act::Enter;
        out.edits.extend(ink.act_by(act, seen));
    }
}
