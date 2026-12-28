//! What was copied and deleted, by register, and how it is put into the text again. The unnamed
//! register is the clipboard, so putting may have to wait for it.
use super::{
    MOST, Typed, Vim, Wait,
    go::{breaks, first_word},
};
use crate::{
    Act, Ink, Seen,
    keys::{Ask, Heard, Mode},
    walk::*,
};

impl Vim {
    pub(super) fn keep(&mut self, reg: Option<char>, text: String, whole: bool, out: &mut Heard) {
        match reg {
            Some('_') => {}
            Some(c) if c.is_ascii_uppercase() => {
                let r = self.named.entry(c.to_ascii_lowercase()).or_default();
                if whole && !r.1 && !r.0.is_empty() {
                    r.0.push('\n');
                }
                r.0.push_str(&text);
                if r.1 && !whole {
                    r.0.push('\n');
                }
                r.1 |= whole;
            }
            Some(c) if c.is_ascii_lowercase() => {
                self.named.insert(c, (text, whole));
            }
            // The unnamed register, + and * are all the clipboard.
            _ => {
                self.own = (text.clone(), whole);
                out.asks.push(Ask::Copy(text));
            }
        }
    }

    pub(super) fn fetch(&mut self, ink: &mut Ink, reg: Option<char>, wait: Wait, seen: &dyn Seen, out: &mut Heard) {
        match reg {
            Some(c) if c.is_ascii_alphabetic() => {
                let (s, whole) = self.named.get(&c.to_ascii_lowercase()).cloned().unwrap_or_default();
                self.put(ink, &s, whole, wait, seen, out);
            }
            Some('_') => {}
            _ => {
                self.wait = Some(wait);
                out.asks.push(Ask::Paste);
            }
        }
    }

    pub fn given(&mut self, ink: &mut Ink, text: &str, seen: &dyn Seen) -> Heard {
        let mut out = Heard { used: true, ..Heard::default() };
        let Some(wait) = self.wait.take() else {
            // No command is waiting: the face pasted with its own key.
            out.edits = if self.mode == Mode::Insert {
                self.note(Typed::Text(text.into()));
                ink.act_by(Act::Paste(text.into()), seen)
            } else {
                let e = ink.act_by(Act::Paste(text.into()), seen);
                self.mode = Mode::Normal;
                let at = ink.leading().at;
                self.stand(ink, at);
                e
            };
            return out;
        };
        // For what was copied here we know whether it was whole lines; the clipboard cannot say.
        let text = if text == self.own.0 { text.to_string() } else { crate::clean::plain(text) };
        let whole = if text == self.own.0 { self.own.1 } else { text.ends_with('\n') };
        let writing = wait.writing;
        self.put(ink, &text, whole, wait, seen, &mut out);
        if !writing && self.mode != Mode::Insert {
            ink.hold(false);
            if let Some(d) = self.now.take() {
                self.done = Some(d);
            }
        }
        for k in std::mem::take(&mut self.line) {
            let more = self.press(ink, &k, seen);
            out.edits.extend(more.edits);
            out.asks.extend(more.asks);
        }
        out
    }

    fn put(&mut self, ink: &mut Ink, text: &str, whole: bool, wait: Wait, seen: &dyn Seen, out: &mut Heard) {
        if text.is_empty() || ink.locked {
            return;
        }
        if wait.writing {
            self.note(Typed::Text(text.into()));
            return out.edits.extend(ink.act_by(Act::Write(text.into()), seen));
        }
        let t = ink.text();
        let many = text.repeat(wait.count.min((MOST / text.len()).max(1)));
        let (at, new, to) = match wait.over {
            Some((r, lines)) => {
                let was = t[r.clone()].to_string();
                let (new, to) = match (whole, lines) {
                    (true, false) => (format!("\n{many}"), 1),
                    (false, true) => (if was.ends_with('\n') { format!("{many}\n") } else { many.clone() }, 0),
                    (true, true) => {
                        (if was.ends_with('\n') { many.clone() } else { many.trim_end_matches('\n').to_string() }, 0)
                    }
                    _ => {
                        let to = if many.contains('\n') { 0 } else { prev(&many, many.len()) };
                        (many.clone(), to)
                    }
                };
                if wait.keep {
                    let was = if lines && !was.ends_with('\n') { was + "\n" } else { was };
                    self.keep(None, was, lines, out);
                }
                (r, new, to)
            }
            None if whole => {
                let l = if wait.after { line_after(t, self.here) } else { line_start(t, self.here) };
                // The last line has no break after it, so the new one goes in front.
                if wait.after && line_end(t, self.here) == t.len() {
                    (l..l, format!("\n{}", &many[..many.len() - 1]), 1)
                } else {
                    (l..l, many, 0)
                }
            }
            None => {
                let l = if wait.after && !breaks(t, self.here) { next(t, self.here) } else { self.here };
                let to = if text.contains('\n') { 0 } else { prev(&many, many.len()) };
                (l..l, many, to)
            }
        };
        let to = at.start + to;
        out.edits.extend(ink.change(vec![(at, new)]));
        let t = ink.text();
        let to = if whole { first_word(t, to) } else { to };
        self.stand(ink, to);
    }
}
