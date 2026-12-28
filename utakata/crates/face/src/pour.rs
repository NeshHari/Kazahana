//! The sheet under everything that opens over a note: the menu, the palette, the settings, the
//! find bar, the completions. It grows out of what was pressed and goes back into it, as the
//! island's panels do. When one replaces another the sheet stays, flows to the new place, and
//! only its content changes.
//!
//! Only the sheet moves. Its content is in its final place from the first frame, and takes
//! clicks and keys at once.
use crate::{
    app::{App, HEAD},
    look::Tone,
    paint::Rect,
    pen::Pen,
    view,
    water::{self, Feel, Spring},
};
use std::ops::Deref;

/// A sudden change larger than this, in pixels, is a leap.
const LEAP: f64 = 6.0;
/// Too small to see, in pixels.
const FINE: f64 = 0.2;

pub(crate) struct Pour {
    /// 0: closed. 1: open.
    open: Spring,
    /// How visible its content is after it replaced another sheet; and how dark the note is behind it.
    said: Spring,
    veil: Spring,
    /// What it came out of. None if it comes out of the edge above its own place.
    home: Option<Rect>,
    /// Where it belongs, how far it still is from there apart from its opening, and for how many
    /// frames its place has been the same.
    place: Option<Rect>,
    off: [Spring; 4],
    calm: u8,
    /// Where it is drawn, or was when another took it over.
    pub now: Rect,
    /// It has taken over the sheet of another; another has taken over its sheet.
    after: bool,
    taken: bool,
    /// Whether the note behind it is darkened. Not behind a menu.
    dark: bool,
}
/// It is as far as it is open.
impl Deref for Pour {
    type Target = Spring;
    fn deref(&self) -> &Spring {
        &self.open
    }
}

fn four(r: Rect) -> [f64; 4] {
    [r.x as f64, r.y as f64, r.w as f64, r.h as f64]
}

impl Pour {
    pub fn new(home: Option<Rect>, feel: Feel) -> Pour {
        let still = |v, feel| Spring::new(v, feel, 0.002);
        Pour {
            open: still(0.0, feel),
            said: still(1.0, feel),
            veil: still(0.0, feel),
            home,
            place: None,
            off: [Spring::new(0.0, feel, FINE); 4],
            calm: 9,
            now: Rect::default(),
            after: false,
            taken: false,
            dark: false,
        }
    }
    /// A new one that takes over this sheet, from where it is now.
    fn over(&mut self, feel: Feel) -> Pour {
        self.taken = true;
        self.said.go(0.0);
        let mut new = Pour::new(self.home, feel);
        (new.open.value, new.open.velocity, new.veil.value, new.said.value, new.now, new.after) =
            (self.open.value, self.open.velocity, if self.dark { self.veil.value } else { 0.0 }, 0.0, self.now, true);
        new
    }
    pub fn go(&mut self, to: f64) {
        for s in [&mut self.open, &mut self.said, &mut self.veil] {
            s.go(to);
        }
        if !self.after {
            self.said.put(1.0);
        }
    }
    pub fn still(&self) -> bool {
        self.open.still() && self.veil.still() && self.said.still() && self.off.iter().all(Spring::still)
    }
    pub fn gone(&self) -> bool {
        self.open.goal == 0.0 && if self.taken { self.said.value < 0.5 } else { self.open.still() }
    }
    pub fn tick(&mut self, dt: f64) {
        for s in [&mut self.open, &mut self.said, &mut self.veil] {
            s.tick(dt);
        }
        for s in &mut self.off {
            s.tick(dt);
        }
        self.calm = self.calm.saturating_add(1);
    }
    /// Sets where it belongs. If that leaps, as when a list gets shorter, it flows there from
    /// where it is. `goes`: it moves with something, such as the caret, and only its size flows.
    /// Returns where its content lies. A closing one keeps its last layout.
    pub fn to(&mut self, goal: Rect, goes: bool) -> Rect {
        let goal = self.place.filter(|_| self.open.goal == 0.0).unwrap_or(goal);
        if self.taken {
            return goal;
        }
        let home = *self.home.get_or_insert(Rect::new(goal.x, goal.y, goal.w, 0.0));
        let was = match self.place {
            Some(g) => Some(four(g)),
            None if self.after => Some(four(self.now)),
            None => None,
        };
        if let Some(was) = was {
            // From where the other one was, less what opening covers by itself.
            let to = if self.place.is_some() { four(goal) } else { four(home.towards(goal, self.open.value as f32)) };
            let (first, calm) = (self.place.is_none(), self.calm > 2);
            for i in if goes && !first { 2..4 } else { 0..4 } {
                let by = was[i] - to[i];
                if first || water::leapt(by, calm, LEAP) {
                    self.off[i].value += by;
                }
                // One that moves with something is never larger than its content: the text beside it is being read.
                if goes && !first && by > 0.0 {
                    self.off[i].value = self.off[i].value.min(0.0);
                }
                if by != 0.0 {
                    self.calm = 0;
                }
            }
        }
        self.place = Some(goal);
        let r = home.towards(goal, self.open.value as f32);
        let off = self.off.map(|s| s.value as f32);
        self.now = Rect::new(r.x + off[0], r.y + off[1], (r.w + off[2]).max(1.0), (r.h + off[3]).max(1.0));
        goal
    }
    /// Sets what it goes back into, when that moves.
    pub fn from(&mut self, home: Rect) {
        self.home = Some(home);
    }
    /// Darkens the note behind it. If another took over the sheet, that one does it.
    pub fn veil(&mut self, pen: &mut Pen, all: Rect) {
        self.dark = true;
        if !self.taken {
            pen.fill(all, 0.0, Tone::Ground, 0.45 * self.veil.value.clamp(0.0, 1.0) as f32);
        }
    }
    /// Draws the sheet, and `f` on it.
    pub fn draw(&self, pen: &mut Pen, round: f32, light: bool, f: impl FnOnce(&mut Pen)) {
        let (ground, words) = view::two(self.open.value as f32);
        if !self.taken {
            pen.inside(0.0, 0.0, None, ground, |pen| view::sheet(pen, self.now, round, light));
        }
        // The old content fades out before the new fades in, so that texts never overlap.
        let said = self.said.value as f32;
        let words = if self.taken {
            1.0 - 2.2 * (1.0 - said)
        } else if self.after {
            words.min((said - 0.35) / 0.65)
        } else {
            words
        };
        pen.inside(0.0, 0.0, Some(self.now), words, f);
    }
}

impl App {
    /// A new sheet: from the one that is just closing, from what was pressed, or from the caret.
    pub(crate) fn poured(&mut self, feel: Feel) -> Pour {
        let mut new = self.going(feel).unwrap_or_else(|| {
            let home = self.origin();
            Pour::new(Some(home), feel)
        });
        new.go(1.0);
        new
    }
    /// Takes over the sheet of one that is just closing.
    pub(crate) fn going(&mut self, feel: Feel) -> Option<Pour> {
        let all = [
            self.menu.as_mut().map(|m| &mut m.open),
            self.palette.as_mut().map(|p| &mut p.open),
            self.choose.as_mut().map(|c| &mut c.open),
        ];
        all.into_iter()
            .flatten()
            .filter(|p| p.goal == 0.0 && p.value > 0.2 && !p.taken)
            .max_by(|a, b| a.value.total_cmp(&b.value))
            .map(|p| p.over(feel))
    }
    fn origin(&mut self) -> Rect {
        if let Some(r) = self.pressed {
            return r;
        }
        // Among the cards there is no caret.
        if self.grid.is_none() {
            let c = self.caret_place();
            if c.y >= HEAD - 4.0 && c.y + c.h <= self.h {
                return Rect::new(c.x - 5.0, c.y, 10.0, c.h);
            }
        }
        Rect::new(self.w / 2.0 - 30.0, 10.0, 60.0, 26.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const A: Rect = Rect::new(400.0, 10.0, 26.0, 26.0);
    const B: Rect = Rect::new(60.0, 54.0, 480.0, 364.0);
    const C: Rect = Rect::new(40.0, 54.0, 560.0, 500.0);
    fn near(a: Rect, b: Rect) {
        for (x, y) in four(a).into_iter().zip(four(b)) {
            assert!((x - y).abs() < 0.5, "{a:?} is not {b:?}");
        }
    }
    fn run(p: &mut Pour, goal: Rect, n: usize) {
        for _ in 0..n {
            p.tick(1.0 / 60.0);
            p.to(goal, false);
        }
    }
    #[test]
    fn it_grows_out_of_what_was_pressed_and_goes_back() {
        let mut p = Pour::new(Some(A), water::OPEN);
        p.go(1.0);
        p.to(B, false);
        near(p.now, A);
        run(&mut p, B, 5);
        let half = p.now;
        assert!(half.w > 60.0 && half.w < 470.0);
        // Closed halfway, it does not leap.
        p.go(0.0);
        p.to(B, false);
        near(p.now, half);
        run(&mut p, B, 60);
        near(p.now, A);
        assert!(p.gone() && p.still());
    }
    #[test]
    fn one_flows_into_the_other() {
        let mut p = Pour::new(Some(A), water::OPEN);
        p.go(1.0);
        p.to(B, false);
        run(&mut p, B, 7);
        p.go(0.0);
        let was = p.now;
        let mut q = p.over(water::OPEN);
        q.go(1.0);
        q.to(C, false);
        near(q.now, was);
        run(&mut p, B, 30);
        near(p.now, was);
        assert!(p.gone());
        run(&mut q, C, 90);
        near(q.now, C);
        assert!(q.still() && !q.gone());
        q.go(0.0);
        run(&mut q, C, 90);
        near(q.now, A);
    }
    #[test]
    fn a_list_that_gets_shorter_leaves_no_empty_box() {
        let mut p = Pour::new(Some(A), water::SNAP);
        p.go(1.0);
        p.to(C, true);
        for _ in 0..90 {
            p.tick(1.0 / 60.0);
            p.to(C, true);
        }
        let short = Rect::new(C.x, C.y, 300.0, 38.0);
        p.to(short, true);
        near(p.now, short);
        // It grows again, and can be closed on the way too.
        p.to(C, true);
        assert!(p.now.h < 40.0);
        for _ in 0..3 {
            p.tick(1.0 / 60.0);
            p.to(C, true);
        }
        p.to(short, true);
        assert!(p.now.h <= 38.0 && p.now.w <= 300.0);
    }
    #[test]
    fn a_leap_flows_and_a_step_is_followed() {
        let mut p = Pour::new(Some(A), water::OPEN);
        p.go(1.0);
        p.to(B, false);
        run(&mut p, B, 90);
        let low = Rect::new(B.x, B.y, B.w, 92.0);
        p.to(low, false);
        near(p.now, B);
        run(&mut p, low, 90);
        near(p.now, low);
        p.to(Rect::new(B.x + 3.0, B.y, B.w, 92.0), false);
        near(p.now, Rect::new(B.x + 3.0, B.y, B.w, 92.0));
        // It moves with the caret at once.
        p.to(Rect::new(B.x + 90.0, B.y, B.w, 92.0), true);
        near(p.now, Rect::new(B.x + 90.0, B.y, B.w, 92.0));
    }
}
