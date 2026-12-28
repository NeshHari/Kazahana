//! Which notes are in front: opening, going from one to the next, making, throwing away and
//! bringing back, and two beside each other.
use super::{App, Beside, FOOT, HEAD, WELCOME, titled, with_world, world};
use crate::{
    Wish,
    keys::{self, Do},
    page::Page,
    teach::GUIDE,
    water::{self, Spring},
};
use utakata_ink::{Act, To};
use utakata_keep::Id;
use utakata_think::has_money;

impl App {
    /// A page that is not among the app's own.
    pub(crate) fn fresh(&self, id: &str, text: &str) -> Page {
        let mut p = with_world!(self, |w| Page::new(id, text, w));
        self.size_page(&mut p, self.right);
        p
    }
    fn size_page(&self, p: &mut Page, right: bool) {
        let zoom = self.taste.size;
        // Where the window may grow, nothing has to scroll for the caret.
        p.view = (self.room.unwrap_or(self.h) - HEAD - FOOT) / zoom;
        p.widen(self.column(right).1 / zoom);
    }
    /// Whether somebody wrote about money. The guide has a sum with money too, but that one is ours, so nothing is
    /// asked of the network for it.
    pub(super) fn money(text: &str) -> bool {
        let ours = |l: &str| {
            let (a, b) = WELCOME.split_once("EUR").unwrap_or_default();
            let (a, b) = (a.rsplit('\n').next().unwrap_or(a), b.split('\n').next().unwrap_or(b));
            l.strip_prefix(a).and_then(|l| l.strip_suffix(b)).is_some_and(|code| code.len() == 3)
        };
        if utakata_keep::title(text) != GUIDE {
            has_money(text)
        } else {
            text.lines().any(|l| !ours(l) && has_money(l))
        }
    }
    /// Asks for the exchange rates if there is `money`. How old the ones that are here are is looked at by whoever gets
    /// them; here it only waits a while, so that not every key asks where there is no network.
    pub(super) fn ask_rates(&mut self, money: impl FnOnce(&App) -> bool) {
        if self.t >= self.rates_at && money(self) {
            self.rates_at = self.t + if self.taste.rates.is_empty() { 600.0 } else { 3600.0 };
            let _ = self.wishes.send(Wish::Rates);
        }
    }
    pub(crate) fn open(&mut self, id: &str) {
        let right = self.beside.as_ref().is_some_and(|b| b.id == id);
        let mut p = match self.pages.remove(id) {
            Some(p) => p,
            None => {
                let Some(n) = self.keep.note(id) else { return };
                let text = n.text.clone();
                self.ask_rates(|_| App::money(&text));
                self.learn(&text);
                let mut p = with_world!(self, |w| Page::new(id, &text, w));
                self.size_page(&mut p, right);
                // It opens at the top. If it is only a little longer than the window, at the caret.
                let near = |p: &Page| p.height() - (p.view as f64) < 60.0;
                if near(&p) {
                    let w = p.width();
                    for i in 0..p.lines() {
                        p.lay(&mut self.words, i, w, false);
                    }
                }
                if near(&p) {
                    p.follow(&mut self.words);
                    p.top.put(p.top.goal);
                }
                p
            }
        };
        self.size_page(&mut p, right);
        self.pages.insert(id.into(), p);
    }

    /// Goes to a note. One far away comes in from its side at once, without all those between.
    pub fn go_to(&mut self, id: &str) {
        if self.two() && self.beside.as_ref().is_some_and(|b| b.id == id) {
            self.right = true;
            self.count = None;
            return;
        }
        let Some(i) = self.index(id) else { return };
        self.right = false;
        if id == self.current && self.flow.goal == i as f64 {
            return;
        }
        let was = self.flow.value;
        self.flow.feel = water::FLOW;
        if (i as f64 - was).abs() > 1.6 {
            let side = (i as f64 - was).signum();
            let old = was.round() as i64;
            let from = self.keep.notes().get(old.max(0) as usize).map(|n| n.id.clone());
            let place = i as i64 - side as i64;
            self.flow.value = place as f64 + (was - old as f64);
            self.detour = from.map(|f| (f, place));
        }
        self.flow.go(i as f64);
        self.show(id.into());
    }
    pub(crate) fn show(&mut self, id: Id) {
        if id == self.current {
            return;
        }
        self.offers = None;
        self.live.aim = None;
        self.lift = None;
        self.teach.leave();
        self.fall = None;
        self.find_leave();
        self.slide = None;
        let left = std::mem::replace(&mut self.current, id.clone());
        // Never the same note twice: the two swap places.
        if let Some(b) = &mut self.beside
            && b.id == id
        {
            b.id = left.clone();
        }
        self.count = None;
        self.copied = None;
        self.drag = None;
        self.open(&id);
        if let Some(p) = self.pages.get_mut(&id) {
            p.ticked = false;
        }
        self.leave(&left);
    }
    /// Throws away an empty note when it is left.
    fn leave(&mut self, id: &str) {
        if self.beside.as_ref().is_some_and(|b| b.id == id) {
            return;
        }
        let blank = self.bare(id);
        self.begun.remove(id);
        self.feet.remove(id);
        let Some(i) = self.index(id) else { return };
        if !blank || self.keep.notes().len() < 2 || self.keep.note(id).is_some_and(|n| n.slot.is_some() || n.locked) {
            return;
        }
        self.gone(id, i);
    }
    /// Takes a note out of the row. The others close up while it goes.
    fn gone(&mut self, id: &str, i: usize) {
        let r = self.keep.throw(id, self.now);
        self.failed(r, "It could not be thrown away");
        if self.index(id).is_some() {
            return;
        }
        if (i as f64) < self.flow.goal {
            self.flow.shift(-1.0);
            // It stays where it was, which is now one place further to the left.
            self.detour = Some((id.into(), i as i64 - 1));
        } else if (self.flow.value - i as f64).abs() < 1.0 {
            self.detour = Some((id.into(), i as i64));
        }
    }
    pub(crate) fn step(&mut self, by: i64) {
        self.right = false;
        let i = self.here() as i64 + by;
        if i < 0 {
            self.make("");
            return;
        }
        match self.keep.notes().get(i as usize).map(|n| n.id.clone()) {
            Some(id) if self.two() && self.beside.as_ref().is_some_and(|b| b.id == id) => {
                let far = self
                    .keep
                    .notes()
                    .get((i + by).max(0) as usize)
                    .map(|n| n.id.clone())
                    .filter(|f| *f != self.current && *f != id);
                if let Some(f) = far {
                    self.go_to(&f);
                }
            }
            Some(id) => self.go_to(&id),
            // The end of the row gives a little.
            None => {
                self.flow.feel = water::FLOW;
                self.flow.velocity += 1.6;
                self.flow.value += 0.0005;
            }
        }
    }
    /// Whether nothing was written in it yet, apart from what it began with.
    pub(crate) fn bare(&self, id: &str) -> bool {
        let text = self
            .pages
            .get(id)
            .map(Page::text)
            .or_else(|| self.keep.note(id).map(|n| n.text.as_str()))
            .unwrap_or("")
            .trim();
        text.is_empty() || self.begun.get(id).is_some_and(|b| b.trim() == text)
    }
    /// A new note, with what the settings want it to begin with.
    pub(crate) fn make_new(&mut self) -> std::io::Result<Id> {
        let text = utakata_think::begun(&self.taste.start, self.now, self.taste.offset, &self.taste.ways);
        let id = self.keep.make(&text, self.now)?;
        if !text.is_empty() {
            self.begun.insert(id.clone(), text);
        }
        Ok(id)
    }
    pub fn make(&mut self, text: &str) {
        self.right = false;
        let front = self.front();
        if text.is_empty() && self.bare(&front) && self.here() == 0 {
            self.flow.feel = water::FLOW;
            self.flow.velocity -= 1.6;
            self.flow.value -= 0.0005;
            return;
        }
        let made = if text.is_empty() { self.make_new() } else { self.keep.make(text, self.now) };
        match made {
            Ok(id) => {
                self.flow.shift(1.0);
                if let Some(d) = &mut self.detour {
                    d.1 += 1;
                }
                self.written();
                self.go_to(&id);
                self.at_beginning(&id);
            }
            Err(e) => self.say(format!("The note could not be made: {e}")),
        }
    }
    /// As long as nothing more is written in it, the note counts as empty.
    pub(crate) fn begins(&mut self, id: &str) {
        if let Some(n) = self.keep.note(id) {
            self.begun.insert(id.into(), n.text.clone());
        }
        self.at_beginning(id);
    }
    /// Puts the caret after what a new note begins with.
    pub(crate) fn at_beginning(&mut self, id: &str) {
        if self.begun.contains_key(id) {
            self.act_in(id, Act::Go { to: To::End, select: false });
            if let Some(p) = self.pages.get_mut(id) {
                p.caret = None;
            }
        }
    }
    pub(super) fn throw(&mut self) {
        let id = self.front();
        if !self.may_change(&id) {
            return;
        }
        self.offers = None;
        self.find_leave();
        self.slide = None;
        let done = format!("Thrown away. {} brings it back", keys::written(Do::BringBack));
        if self.right {
            let r = self.keep.throw(&id, self.now);
            self.failed(r, "It could not be thrown away");
            if self.index(&id).is_some() {
                return;
            }
            (self.beside, self.right) = (None, false);
            let i = self.here() as f64;
            self.flow.put(i);
            self.detour = None;
            return self.say_do(done, Do::BringBack);
        }
        if self.keep.notes().len() < 2 {
            if self.bare(&id) {
                return;
            }
            if let Err(e) = self.make_new() {
                return self.say(format!("It could not be thrown away: {e}"));
            }
        }
        let i = self.here();
        let beside = self.beside.as_ref().map(|b| b.id.clone());
        let next = self.keep.notes()[i + 1..]
            .iter()
            .chain(self.keep.notes()[..i].iter().rev())
            .find(|n| Some(&n.id) != beside.as_ref())
            .map(|n| n.id.clone());
        let next = match next {
            Some(n) => n,
            // Only the one beside it is left, and gets the whole window.
            None => {
                let Some(b) = self.beside.take() else { return };
                b.id
            }
        };
        let falls = self.falls();
        let r = self.keep.throw(&id, self.now);
        if r.is_err() {
            self.fall = None;
            return self.failed(r, "It could not be thrown away");
        }
        self.current = next.clone();
        self.count = None;
        self.copied = None;
        self.open(&next);
        let to = self.here();
        self.say_do(done, Do::BringBack);
        if falls {
            self.flow.put(to as f64);
            self.detour = None;
            return;
        }
        // The next one comes in from its side, the one thrown away goes out on the other.
        let side = if to >= i { 1.0 } else { -1.0 };
        self.flow.feel = water::FLOW;
        self.flow.value = to as f64 - side;
        self.flow.go(to as f64);
        self.detour = Some((id, to as i64 - side as i64));
    }
    /// Brings back the note thrown away last, and returns its id.
    pub(crate) fn bring_back(&mut self) -> Option<Id> {
        let Some(id) = self
            .keep
            .thrown()
            .iter()
            .filter(|n| !n.text.trim().is_empty())
            .max_by_key(|n| n.thrown)
            .map(|n| n.id.clone())
        else {
            self.say("There is nothing to bring back");
            return None;
        };
        self.said_done(Do::BringBack);
        let n = self.keep.notes().len();
        let r = self.keep.bring_back(&id);
        self.failed(r, "It could not be brought back");
        if self.keep.notes().len() > n && self.index(&id).is_some_and(|i| i as f64 <= self.flow.goal) {
            self.flow.shift(1.0);
        }
        self.detour = None;
        self.index(&id).map(|_| id)
    }
    pub(super) fn side_by_side(&mut self) {
        self.offers = None;
        self.find_leave();
        self.past_leave();
        self.count = None;
        if self.two() {
            let i = self.here();
            self.remember();
            let right = self.right;
            let Some(b) = &mut self.beside else { return };
            b.part.go(0.0);
            b.over = right;
            // The note that has the keys is the one that stays.
            if self.right {
                self.right = false;
                std::mem::swap(&mut b.id, &mut self.current);
                let n = self.here();
                if n != i {
                    self.flow.put(n as f64);
                    self.detour = None;
                }
            }
            return;
        }
        let i = self.here();
        let next =
            self.keep.notes().get(i + 1).or_else(|| self.keep.notes().get(i.wrapping_sub(1))).map(|n| n.id.clone());
        let next = match next {
            Some(n) => n,
            None if self.bare(&self.front()) => return self.say("There is only this one note"),
            None => match self.make_new() {
                Ok(id) => {
                    self.flow.shift(1.0);
                    id
                }
                Err(e) => return self.say(format!("The note could not be made: {e}")),
            },
        };
        self.remember();
        let mut part =
            Spring::new(self.beside.as_ref().filter(|b| !b.over).map_or(0.0, |b| b.part.value), water::OPEN, 0.0008);
        part.go(1.0);
        self.beside = Some(Beside { id: next.clone(), part, over: false });
        self.right = true;
        self.open(&next);
        self.at_beginning(&next);
    }
}
