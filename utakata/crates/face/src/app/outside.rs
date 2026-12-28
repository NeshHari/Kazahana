//! What comes from outside: orders from the rest of Utakata, the window shown and hidden, a new
//! look or new settings, and notes that other programs have changed.
use super::{App, Ask, titled, with_world, world};
use crate::{
    Order, Taste,
    look::Look,
    panel::Field,
    room::Fit,
    water::{self, Spring},
};
use std::ops::Range;
use utakata_ink::{Act, Keys, To};
use utakata_keep::{Change, Id};

impl App {
    pub fn order(&mut self, o: Order) {
        match o {
            Order::New(text) => {
                self.near_again();
                self.make(&text);
                if !text.is_empty() {
                    self.act(Act::Go { to: To::End, select: false });
                }
            }
            Order::Open(id) => {
                self.look_round();
                if self.index(&id).is_none() {
                    return self.say("That note is gone");
                }
                self.near_again();
                self.go_to(&id);
            }
            Order::Append(text) => {
                let id = self.front();
                // Whoever sent it was told that it is in the note in front.
                if self.keep.note(&id).is_some_and(|n| n.locked) {
                    self.order(Order::New(text));
                    return self.say("The note in front is locked, so this is a new one");
                }
                self.act_in(&id, Act::Go { to: To::End, select: false });
                let p = self.page();
                let line = p.text().is_empty() || p.text().ends_with('\n');
                self.act_in(&id, Act::Write(if line { text } else { format!("\n{text}") }));
            }
            Order::Search(words) => {
                self.palette = None;
                self.choose = None;
                self.grid_open();
                if let Some(g) = &mut self.grid {
                    g.field = Field::new("");
                }
                self.grid_fill();
                self.paste(&words);
            }
            Order::Say(text) => self.say(text),
            Order::Came { note, given, at, text } => self.came(&note, &given, &at, &text),
            Order::Put { note, text } => {
                if self.still_here(&note) {
                    self.open(&note);
                    // Beside what is selected, not in its place.
                    let at = self.pages.get(&note).map(|p| p.ink.leading().range()).filter(|r| !r.is_empty());
                    if let Some(r) = at {
                        self.act_in(&note, Act::Put { at: r.end, select: false });
                    }
                    self.act_in(&note, Act::Write(text));
                }
            }
            Order::Kept => self.kept(),
            Order::Settings => {
                self.near_again();
                if !self.choosing() {
                    self.settings();
                }
            }
            Order::Collecting(on) => self.collecting = on,
            Order::Rang { note, name } => self.rang(&note, &name),
            Order::Quit => {
                let r = self.keep.settle();
                self.failed(r, "Not everything was saved");
                self.asks.push(Ask::Quit);
            }
            Order::Show | Order::Hide | Order::Toggle | Order::Changed => {}
        }
    }
    /// Puts what a command printed in the place of what it was given, if that is still there.
    fn came(&mut self, id: &str, given: &str, at: &[Range<usize>], text: &str) {
        if !self.still_here(id) || !self.may_change(id) {
            return;
        }
        self.hold_end();
        self.open(id);
        self.offers = None;
        let Some(p) = self.pages.get_mut(id) else { return };
        let whole = 0..p.text().len();
        let places = if at.is_empty() { std::slice::from_ref(&whole) } else { at };
        let now: Option<Vec<&str>> = places.iter().map(|r| p.text().get(r.clone())).collect();
        if now.is_none_or(|n| n.join("\n") != given) {
            return self.say("The note changed while the command ran, so it stays as it is");
        }
        // Where each selection was one line, each gets its own back. Otherwise all goes to the first.
        let lines: Vec<&str> = text.lines().collect();
        let each = places.len() == lines.len() && places.len() == given.lines().count();
        let new = |i: usize| match i {
            _ if each && places.len() > 1 => lines[i],
            0 => text,
            _ => "",
        };
        let all = places.iter().enumerate().map(|(i, r)| (r.clone(), new(i).to_string())).collect();
        p.ink.clock(self.now);
        let edits = p.ink.change(all);
        let end = if at.is_empty() { p.text().len() } else { p.ink.leading().range().end };
        self.edited(id, &edits);
        self.act_in(id, Act::Put { at: end, select: false });
    }
    fn still_here(&mut self, id: &str) -> bool {
        let here = self.index(id).is_some();
        if !here {
            self.say("The note is gone");
        }
        here
    }
    /// Closes everything that lies over the note.
    fn near_again(&mut self) {
        (self.menu, self.held, self.drag, self.bar) = (None, None, None, None);
        self.lift = None;
        self.teach.forget();
        self.grid = None;
        self.palette = None;
        self.choose = None;
        self.was = None;
        self.offers = None;
        self.live.aim = None;
        self.slide = None;
        self.links.peek = None;
        self.links.soon = None;
        self.find_leave();
    }
    pub fn shown(&mut self) {
        // After a while away it opens with a new note, if the settings say so.
        let long = self.taste.fresh > 0
            && self.away.is_some_and(|a| self.now.saturating_sub(a) > self.taste.fresh as u64 * 60_000);
        self.away = None;
        if long {
            self.near_again();
            self.make("");
        }
        // Since yesterday the rates are old.
        self.ask_rates(|a| a.pages.values().any(|p| App::money(p.text())));
    }
    /// The window was put away. The next time only the note is open.
    pub fn hidden(&mut self) {
        self.near_again();
        (self.find, self.said, self.detour, self.fall) = (None, None, None, None);
        self.away = Some(self.now);
        let i = self.here() as f64;
        self.flow.put(i);
        self.previews.clear();
        self.marks.clear();
        self.sought.clear();
        self.words.rest();
        self.fit = Fit::default();
        self.settle_now();
    }
    /// The desktop's colours or fonts, or the settings, have changed.
    pub fn dress(&mut self, look: Look, taste: Taste) {
        let mut look = look;
        let missing = self.words.wear(&mut look, taste.font.as_deref());
        if let Some(m) = missing.filter(|_| taste.font != self.taste.font) {
            self.say(m);
        }
        // Keys may have changed the text size for now. A new size in the settings wins.
        let size = if taste.size == self.given { self.taste.size } else { taste.size };
        self.given = taste.size;
        let other = size != self.taste.size || look.text != self.look.text || taste.ways != self.taste.ways;
        if other && look.tones == self.look.tones {
            self.remember();
        }
        let fonts = look.text != self.look.text
            || look.display != self.look.display
            || look.figures != self.look.figures
            || look.mono != self.look.mono
            || look.weight != self.look.weight
            || (look.body, look.grow, look.spacing) != (self.look.body, self.look.grow, self.look.spacing)
            || look.axes != self.look.axes;
        if fonts {
            self.words.dress(&look);
        }
        if look.tones != self.look.tones {
            let mut s = Spring::new(0.0, water::STILL, 0.004);
            s.go(1.0);
            self.fade = Some((self.tones, s));
        }
        self.look = look;
        self.words.pictures.forget();
        // With other colours alone no note reads otherwise, and all cards stay laid out.
        let zone = |t: &Taste| t.ahead.map(|a| [0, 183].map(|d| a((self.now / 1000) as i64 + d * 86_400)));
        let reads = other
            || fonts
            || (&taste.rates, &taste.words, taste.offset, zone(&taste))
                != (&self.taste.rates, &self.taste.words, self.taste.offset, zone(&self.taste));
        if taste.keys != self.taste.keys {
            (self.modes, self.keyed) = (Keys::new(taste.keys == "vim"), Id::new());
        }
        let was = std::mem::take(&mut self.taste.settings);
        self.taste = Taste { size, ..taste };
        self.choose_again(was);
        if !reads {
            return;
        }
        self.previews.clear();
        let ids: Vec<Id> = self.pages.keys().cloned().collect();
        for id in ids {
            if let Some(p) = self.pages.get_mut(&id) {
                with_world!(self, |w| p.read_again(w));
                if other {
                    p.settled();
                }
            }
        }
        if other {
            let id = self.front();
            self.open(&id);
            if let Some(p) = self.pages.get_mut(&id) {
                p.follow(&mut self.words);
                p.top.put(p.top.goal);
                p.caret = None;
            }
        }
    }
    /// Takes in what other programs changed in the folder.
    pub fn look_round(&mut self) {
        let changes = match self.keep.look() {
            Ok(c) => c,
            Err(e) => return self.say(format!("The notes cannot be read: {e}")),
        };
        if let Some(t) = self.keep.trouble() {
            self.say(t);
        }
        let unread = self.keep.unread();
        if let Some(n) = unread.iter().find(|n| !self.unread.contains(n)) {
            self.say(format!("{n} cannot be read. The file was left alone"));
        }
        self.unread = unread;
        if changes.is_empty() {
            return;
        }
        for c in changes {
            match c {
                Change::Text(id) => {
                    let text = self.keep.note(&id).filter(|_| self.pages.contains_key(&id)).map(|n| n.text.clone());
                    if let Some(t) = text {
                        self.renew(&id, &t);
                    }
                }
                Change::Made(_) | Change::Gone(_) => {}
            }
        }
        // The row may have changed.
        if self.beside.as_ref().is_some_and(|b| self.index(&b.id).is_none()) {
            self.beside = None;
            self.right = false;
        }
        if self.index(&self.current).is_none() {
            if self.keep.notes().is_empty() {
                let r = self.make_new().map(|_| ());
                self.failed(r, "The note could not be made");
            }
            let beside = self.beside.as_ref().map(|b| b.id.clone());
            let next = self.keep.notes().iter().find(|n| Some(&n.id) != beside.as_ref()).map(|n| n.id.clone());
            match (next, beside) {
                (Some(n), _) => self.current = n,
                (None, Some(b)) => {
                    self.beside = None;
                    self.right = false;
                    self.current = b;
                }
                _ => {}
            }
            self.slide = None;
        }
        let i = self.here() as f64;
        if self.flow.goal != i {
            let by = i - self.flow.goal;
            self.flow.shift(by);
            self.detour = None;
        }
        if self.grid.is_some() {
            self.grid_fill();
        }
    }
}
