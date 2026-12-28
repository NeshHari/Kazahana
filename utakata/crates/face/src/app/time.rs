//! What goes on by itself: the movements from one frame to the next, and when to wake up again.
use super::{App, titled, with_world, world};
use crate::{choose::Choose, fall::Fall, look, panel::Palette, pour::Pour, water};

impl App {
    /// Whether the last frame was painted in other colours than now.
    pub fn fading(&self) -> bool {
        self.tones != self.painted
    }
    pub fn painted(&mut self) {
        self.painted = self.tones;
    }

    pub fn moving(&self) -> bool {
        if !self.grid_still()
            || self.palette.as_ref().is_some_and(|p| !p.still())
            || self.choose.as_ref().is_some_and(|c| !c.still())
            || self.was.is_some()
            || self.fade.is_some()
            || self.said.as_ref().is_some_and(|s| !s.2.still())
        {
            return true;
        }
        if self
            .menu
            .as_ref()
            .map(|m| &m.open)
            .into_iter()
            .chain(self.live.aim.as_ref().map(|a| &a.open))
            .any(|o| !o.still() || o.gone())
        {
            return true;
        }
        if !self.teach.still() || self.lift.as_ref().is_some_and(|l| !l.still()) {
            return true;
        }
        if self.fall.is_some() {
            return true;
        }
        // The cards hide the note.
        if self.grid.is_some() {
            return !self.edge.still();
        }
        !self.edge.still()
            || self.hands.value != self.hands_goal()
            || self.pulls()
            || !self.flow.still()
            || (!self.offered.still() || self.offered.goal != if self.offers.is_some() { 1.0 } else { 0.0 })
            || self.offers.as_ref().is_some_and(|o| !o.roll.still())
            || self.feet.values().any(|f| !f.still())
            || !self.past_still()
            || self.find.as_ref().is_some_and(|f| !f.open.still())
            || self.links.peek.as_ref().is_some_and(|p| !p.open.still() || p.open.gone())
            || self.pages.get(&self.current).is_some_and(|p| !p.still())
            || self
                .beside
                .as_ref()
                .is_some_and(|b| !b.part.still() || self.pages.get(&b.id).is_some_and(|p| !p.still()))
    }
    /// Moves everything on by this many seconds.
    pub fn tick(&mut self, dt: f64) {
        // Reduced motion: a step long enough for every spring to arrive.
        self.pull(dt.min(0.05));
        let dt = if self.taste.still { 60.0 } else { dt };
        self.edge.tick(dt);
        self.teach.tick(dt);
        if let Some(l) = &mut self.lift {
            l.tick(dt);
        }
        self.hands.go(self.hands_goal());
        self.hands.tick(dt);
        if let Some(m) = &mut self.menu {
            m.open.tick(dt);
        }
        if self.menu.as_ref().is_some_and(|m| m.open.gone()) {
            self.menu = None;
        }
        if let Some(a) = &mut self.live.aim {
            a.open.tick(dt);
        }
        if self.live.aim.as_ref().is_some_and(|a| a.open.gone()) {
            self.live.aim = None;
        }
        if self.swipe.as_ref().and_then(|s| s.sideways) != Some(true) {
            self.flow.tick(dt);
        }
        if self.flow.still() {
            self.detour = None;
        }
        if let Some((from, s)) = &mut self.fade {
            s.tick(dt);
            self.tones = look::between(from, &self.look.tones, s.value);
            if s.still() {
                self.tones = self.look.tones;
                self.fade = None;
            }
        }
        if let Some(s) = &mut self.said {
            s.2.tick(dt);
        }
        if let Some(f) = &mut self.fall {
            f.tick(dt);
        }
        if self.fall.as_ref().is_some_and(Fall::still) || self.grid.is_some() || self.beside.is_some() {
            self.fall = None;
        }
        if self.said.as_ref().is_some_and(|s| s.2.still() && s.2.goal == 0.0) {
            self.said = None;
        }
        if let Some(p) = self.pages.get_mut(&self.current) {
            p.tick(dt);
        }
        if let Some(b) = &mut self.beside {
            b.part.tick(dt);
            if let Some(p) = self.pages.get_mut(&b.id) {
                p.tick(dt);
            }
        }
        if self.beside.as_ref().is_some_and(|b| b.part.still() && b.part.goal == 0.0) {
            self.beside = None;
            self.right = false;
        }
        self.grid_tick(dt);
        self.past_tick(dt);
        if let Some(p) = &mut self.palette {
            p.tick(dt);
        }
        if self.palette.as_ref().is_some_and(Palette::gone) {
            self.palette = None;
        }
        if let Some(c) = &mut self.choose {
            c.tick(dt);
        }
        if self.choose.as_ref().is_some_and(Choose::gone) {
            self.choose = None;
        }
        if let Some(w) = &mut self.was {
            w.1.tick(dt);
        }
        if self.was.as_ref().is_some_and(|w| w.1.still()) {
            self.was = None;
        }
        self.offered.go(if self.offers.is_some() { 1.0 } else { 0.0 });
        self.offered.tick(dt);
        if self.offered.gone() {
            self.offers_were = None;
            self.offered = Pour::new(None, water::SNAP);
        }
        if let Some(o) = &mut self.offers {
            o.roll.tick(dt);
        }
        for f in self.feet.values_mut() {
            f.tick(dt);
        }
        if let Some(f) = &mut self.find {
            f.open.tick(dt);
        }
        if let Some(p) = &mut self.links.peek {
            p.open.tick(dt);
        }
        if self.links.peek.as_ref().is_some_and(|p| p.open.gone()) {
            self.links.peek = None;
        }
    }
    /// When it has to wake by itself, in the seconds of `time`.
    pub fn wake_at(&self) -> Option<f64> {
        let said = self.said.as_ref().filter(|s| s.2.goal > 0.0).map(|s| s.1);
        let seen = self.away.is_none();
        let count = (self.count.is_none() && seen)
            .then_some(self.count_at())
            .filter(|_| self.pages.contains_key(&self.front()));
        let second = if seen { self.next_second() } else { None };
        // Notes show the time in minutes.
        let minute = seen.then(|| self.t + (60_000 - self.now % 60_000) as f64 / 1000.0 + 0.01);
        [
            minute,
            self.teach.wake_at().filter(|_| seen),
            said,
            self.copied.map(|c| c.2.unwrap_or(c.1)),
            count,
            second,
            self.offers_at.as_ref().filter(|_| seen).map(|o| o.0),
            self.links.soon.as_ref().filter(|_| seen).map(|s| s.0),
        ]
        .into_iter()
        .flatten()
        .reduce(f64::min)
    }
    /// Does what was due. Returns whether to draw again.
    pub fn wake(&mut self) -> bool {
        // Four times a second, as a timer can start at any part of one.
        let quarter = self.now / 250;
        let mut new = self.away.is_none() && self.seconds != quarter && self.runs.iter().any(|r| r.held.is_none());
        self.seconds = quarter;
        if self.away.is_none() && self.minute != self.now / 60_000 {
            self.minute = self.now / 60_000;
            new = true;
            for id in [Some(self.current.clone()), self.beside.as_ref().map(|b| b.id.clone())].into_iter().flatten() {
                if let Some(p) = self.pages.get_mut(&id) {
                    with_world!(self, |w| p.read_again(w));
                }
            }
        }
        new |= self.teach_wake();
        if let Some(s) = &mut self.said
            && s.1 <= self.t
            && s.2.goal > 0.0
        {
            s.2.go(0.0);
            new = true;
        }
        if self.copied.is_some_and(|c| c.1 <= self.t) {
            self.copied = None;
            new = true;
        }
        if let Some(c) = self.copied.as_mut().filter(|c| c.2.is_some_and(|from| from <= self.t)) {
            c.2 = None;
            new = true;
        }
        if self.offers_at.as_ref().is_some_and(|o| o.0 <= self.t) {
            new |= self.offer_now();
        }
        new |= self.peek_now();
        if self.count.is_none() && self.away.is_none() && self.count_at() <= self.t {
            self.page();
            self.count_words(usize::MAX);
            self.count = self.counted.clone();
            self.count_links();
            new = true;
        }
        new
    }
    /// Waits until everything is on the disk. While typing, `keep` saves in its own thread.
    pub fn settle_now(&mut self) {
        let r = self.keep.settle();
        self.failed(r, "This is not saved yet");
    }
}
