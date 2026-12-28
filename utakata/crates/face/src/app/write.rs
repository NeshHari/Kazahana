//! What goes into a note and out of it: every change to its text, what is typed, pasted and
//! composed, and what is copied. Which key does what is not here.
use super::{App, HEAD, titled, with_world, world};
use crate::{
    Wish,
    keys::{self, Do, Key},
    page::Page,
    paint::Rect,
    panel::Field,
    water::{self, Spring},
};
use smithay_client_toolkit::seat::keyboard::Keysym;
use utakata_ink::{Act, Composed, Edit, To};
use utakata_think::{Kind, has_money};

/// The words of a note up to this long are counted with each letter, which takes less than a millisecond.
const QUICK: usize = 100_000;

impl App {
    pub(crate) fn typed_at(&self) -> f64 {
        self.typed
    }
    pub(crate) fn written(&mut self) {
        self.count = None;
        self.typed = self.t;
        self.count_words(QUICK);
        // Whoever writes in the note that comes back sees all of it.
        if self.fall.as_ref().is_some_and(|f| f.back) {
            self.fall = None;
        }
    }
    /// When there is a pause in the writing. What takes longer waits for it: looking for links, and the words of a very long note.
    pub(super) fn count_at(&self) -> f64 {
        self.typed + 0.35
    }
    /// Counts the words of the note in front if it is not longer than `most` bytes.
    pub(super) fn count_words(&mut self, most: usize) {
        let id = self.front();
        let Some(text) = self.pages.get(&id).map(|p| p.text()).filter(|t| t.len() <= most) else { return };
        let n = utakata_think::word_count(text);
        self.counted = Some((id, n));
    }
    pub fn act(&mut self, act: Act) {
        let id = self.front();
        self.act_in(&id, act);
    }
    pub(crate) fn may_change(&mut self, id: &str) -> bool {
        let locked = self.keep.note(id).is_some_and(|n| n.locked);
        if locked {
            self.say_do(format!("This note is locked. {} unlocks it", keys::written(Do::Lock)), Do::Lock);
        }
        !locked
    }
    pub(crate) fn act_in(&mut self, id: &str, act: Act) {
        let moves = matches!(
            act,
            Act::Go { .. }
                | Act::Put { .. }
                | Act::AddCaret(_)
                | Act::NextSame
                | Act::OneCaret
                | Act::All
                | Act::Word(_)
                | Act::Line(_)
        );
        if !moves && !self.may_change(id) {
            return;
        }
        self.hold_end();
        self.open(id);
        let typing = matches!(act, Act::Write(_) | Act::Erase(To::Left));
        let ticked = act == Act::Tick;
        let there = self.offers.take().is_some();
        let Some(p) = self.pages.get_mut(id) else { return };
        p.ways(self.taste.sink);
        p.ink.clock(self.now);
        let edits = with_world!(self, |w| p.act(&mut self.words, act, w));
        p.ticked = ticked && p.reading().lines.get(p.line_of(p.lead())).is_some_and(|l| l.tick == Some(true));
        if ticked {
            for e in &edits {
                let line = p.line_of(e.at.start);
                let Some(on) = p.reading().lines.get(line).and_then(|l| l.tick) else { continue };
                let mut s = Spring::new(if on { 0.0 } else { 1.0 }, if on { water::DROP } else { water::OPEN }, 0.004);
                let mut glow = Spring::new(if on { 1.0 } else { 0.0 }, (1.5, 0.0), 0.004);
                glow.go(0.0);
                s.go(if on { 1.0 } else { 0.0 });
                p.ticks.retain(|t| t.0 != line);
                p.ticks.push((line, s, glow));
            }
        }
        self.changed(id, &edits);
        if typing && !edits.is_empty() && *id == self.front() {
            self.offer_soon(there);
        }
        if !edits.is_empty() {
            self.teach_soon();
        }
    }
    /// Any other change to the note in front, such as replacing.
    pub(crate) fn change(&mut self, f: impl FnOnce(&mut Page) -> Vec<Edit>) {
        let id = self.front();
        if !self.may_change(&id) {
            return;
        }
        self.open(&id);
        let Some(p) = self.pages.get_mut(&id) else { return };
        let edits = f(p);
        self.edited(&id, &edits);
    }
    /// Takes changes that `ink` made by itself into the page and saves them.
    pub(crate) fn edited(&mut self, id: &str, edits: &[Edit]) {
        let Some(p) = self.pages.get_mut(id) else { return };
        with_world!(self, |w| p.edited(edits, w));
        self.changed(id, edits);
    }
    /// Saves what was written.
    fn changed(&mut self, id: &str, edits: &[Edit]) {
        let Some(p) = self.pages.get_mut(id) else { return };
        let around = |e: &Edit| {
            let a = p.at(p.line_of(e.at.start.min(p.text().len()))).start;
            let b = p.at(p.line_of((e.at.start + e.with.len()).min(p.text().len()))).end;
            p.text()[a..b.max(a)].to_string()
        };
        // The line may name a picture now.
        let lines: Vec<String> =
            edits.iter().filter(|e| e.with.contains([')', '!', '['])).take(50).map(around).collect();
        // After whole words: "Franc" may become France.
        let ends = |e: &&Edit| e.with.contains(|c: char| !c.is_alphanumeric());
        let money = self.rates_at <= self.t && edits.iter().filter(ends).take(50).any(|e| has_money(&around(e)));
        self.ask_rates(|_| money);
        for l in &lines {
            self.learn(l);
        }
        let Some(p) = self.pages.get_mut(id) else { return };
        p.follow(&mut self.words);
        if edits.is_empty() {
            return;
        }
        p.boxes();
        // Many edits, as when a long list is renumbered, are saved as one.
        let r = if edits.len() > 16 {
            self.keep.write(id, p.text(), self.now)
        } else {
            edits.iter().try_for_each(|e| self.keep.edit(id, e.at.clone(), &e.with, self.now))
        };
        // If the two ever differ, the page is right.
        let r = if r.is_ok() && self.keep.note(id).is_some_and(|n| n.text.len() == p.text().len()) {
            r
        } else {
            self.keep.write(id, p.text(), self.now)
        };
        self.failed(r, "This is not saved yet");
        self.written();
        self.copied = None;
        if self.find.as_ref().is_some_and(|f| f.open.goal == 1.0) {
            self.find_again(false);
        } else if let Some(p) = self.pages.get_mut(id) {
            p.found.clear();
            p.meant = None;
        }
    }
    /// The text of a note was changed outside its page.
    pub(crate) fn renew(&mut self, id: &str, text: &str) {
        let Some(p) = self.pages.get_mut(id) else { return };
        if p.text() == text {
            return;
        }
        self.learn(text);
        let Some(p) = self.pages.get_mut(id) else { return };
        with_world!(self, |w| p.renew(text, w));
        p.found.clear();
        p.glide(&mut self.words);
        self.count = None;
    }
    /// The selection, or else the line.
    pub(super) fn picked(&mut self) -> String {
        let p = self.page();
        let all: Vec<&str> = p.ink.carets().iter().map(|c| &p.text()[c.range()]).filter(|s| !s.is_empty()).collect();
        if all.is_empty() { p.text()[p.at(p.line_of(p.lead()))].to_string() } else { all.join("\n") }
    }
    pub(crate) fn copy(&mut self, text: String) {
        if !text.is_empty() {
            let _ = self.wishes.send(Wish::Copy(text));
        }
    }
    pub(crate) fn copy_answer(&mut self, line: usize) {
        let Some(a) = self.page().reading().lines.get(line).and_then(|l| l.answer.clone()).filter(|a| a.good) else {
            self.say("There is no answer in this line");
            return;
        };
        self.copy(self.taste.ways.copied(&a.plain));
        self.copied = Some((line, self.t + 1.1, None));
    }

    /// The field that has the keys, if it is not a note.
    pub(crate) fn field(&mut self) -> Option<&mut Field> {
        if self.palette.as_ref().is_some_and(|p| p.open.goal == 1.0) {
            return self.palette.as_mut().map(|p| &mut p.field);
        }
        if self.choosing() {
            return self.choose_field();
        }
        if self.aiming() {
            return self.live.aim.as_mut().map(|a| &mut a.field);
        }
        if let Some(g) = self.grid.as_mut().filter(|g| g.open.goal == 1.0) {
            return Some(&mut g.field);
        }
        self.find.as_mut().filter(|f| f.open.goal == 1.0).map(|f| if f.second { &mut f.with } else { &mut f.field })
    }
    /// Handled like typing, so that the field reacts as it does to letters.
    fn typed_in(&mut self, text: String) {
        self.key(&Key { text: Some(text), sym: Keysym::NoSymbol, ..Key::default() });
    }
    /// What was copied from a web page: as Markdown, and as plain text for a place that takes no more.
    pub fn paste_web(&mut self, marked: &str, text: &str) {
        if self.field().is_some() || self.modal() || matches!(self.page().kind, Kind::Code(_)) {
            return self.paste(text);
        }
        self.paste(marked);
        self.hint("plain", format!("{} pastes only the words", keys::written(Do::Read)));
    }
    pub fn paste(&mut self, text: &str) {
        if self.slide.is_some() {
            return;
        }
        if self.modal() && self.field().is_none() {
            return self.modal_paste(text);
        }
        if text.is_empty() {
            return;
        }
        if self.field().is_none() {
            self.act(Act::Paste(text.into()));
        } else {
            self.typed_in(text.split_whitespace().collect::<Vec<_>>().join(" "));
        }
    }
    /// What an input method sends: text to delete, text to write, and the unfinished word.
    pub fn compose(&mut self, mut said: Composed) {
        if let Some(f) = self.field() {
            let done = said.commit.take().unwrap_or_default();
            f.compose(said);
            if !done.is_empty() {
                self.typed_in(done);
            }
            return;
        }
        if let Some(said) = self.modal_compose(said) {
            self.composed(said);
        }
    }
    pub(crate) fn composed(&mut self, said: Composed) {
        let id = self.front();
        let writes = said.commit.is_some() || said.before + said.after > 0 || !said.preedit.text.is_empty();
        if self.slide.is_some() || (writes && !self.may_change(&id)) {
            return;
        }
        self.open(&id);
        let there = self.offers.take().is_some();
        let Some(p) = self.pages.get_mut(&id) else { return };
        let done = said.commit.is_some();
        p.ways(self.taste.sink);
        // An input method also speaks up when there is nothing to write.
        p.ticked &= !writes;
        p.ink.clock(self.now);
        let edits = with_world!(self, |w| p.compose(said, w));
        self.changed(&id, &edits);
        if done {
            self.offer_soon(there);
        }
    }
    /// The text round the caret for the input method, and where in it the caret and the other end of the selection are.
    pub fn surrounding(&mut self) -> (String, usize, usize) {
        if self.field().is_some() {
            return Default::default();
        }
        let (t, at, from) = self.page().ink.surrounding();
        // A NUL cannot be sent: the connection's own code would end the program over it.
        (t.replace('\0', " "), at, from)
    }
    /// Where what is typed goes, for the input method's own list.
    pub fn caret_seen(&mut self) -> Rect {
        match self.field().and_then(|f| f.caret()) {
            Some(r) => r,
            None => self.caret_place(),
        }
    }
    /// Where the note's caret is in the window.
    pub fn caret_place(&mut self) -> Rect {
        let (x0, _) = self.column(self.right);
        let z = self.taste.size;
        let id = self.front();
        let Some(p) = self.pages.get_mut(&id) else { return Rect::default() };
        let (x, y, h) = p.spot(&mut self.words, p.lead());
        Rect::new(x0 + x * z, HEAD + (y - p.top.goal) as f32 * z, 1.0, h * z)
    }
}
