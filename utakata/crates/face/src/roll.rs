//! What the lists share: the mark on the current row, and scrolling. And texts that change.
use crate::{
    digits::Digits,
    water::{self, Hand, Spring},
};

/// The front edge of the mark moves fast and the back edge follows more slowly, so that it
/// stretches on a long way and is itself again when it arrives.
#[derive(Clone)]
pub struct Roll {
    head: Spring,
    tail: Spring,
    pub top: Spring,
    hand: Hand,
    pulled: f64,
}

const LATE: water::Feel = (0.3, 0.0);
/// The mark never stretches by more than this.
const LONG: f64 = 46.0;

impl Default for Roll {
    fn default() -> Roll {
        let s = |feel| Spring::new(0.0, feel, 0.02);
        Roll { head: s(water::SNAP), tail: s(water::SNAP), top: s(water::SNAP), hand: Hand::default(), pulled: 0.0 }
    }
}
impl Roll {
    /// Puts the mark there at once and scrolls to the top.
    pub fn put(&mut self, y: f32, h: f32) {
        self.head.put(y as f64);
        self.tail.put((y + h) as f64);
        self.top.put(0.0);
    }
    /// Goes to a row, and scrolls so that all of it is in view with `room` round it.
    pub fn to(&mut self, y: f32, h: f32, room: f32, view: f32, whole: f32) {
        let (y, h) = (y as f64, h as f64);
        let down = y > self.head.goal || y == self.head.goal && y + h > self.tail.goal;
        (self.head.feel, self.tail.feel) = if down { (LATE, water::SNAP) } else { (water::SNAP, LATE) };
        self.head.go(y);
        self.tail.go(y + h);
        let most = (whole - view).max(0.0) as f64;
        self.top.feel = water::SNAP;
        let to = self.top.goal.min(y - room as f64).max(y + h + room as f64 - view as f64).clamp(0.0, most);
        self.top.go(to);
    }
    /// Where the mark is in the list, and its height.
    pub fn mark(&self) -> (f32, f32) {
        let (a, b, h) = (self.head.value, self.tail.value, self.tail.goal - self.head.goal);
        let (a, b) = (a.min(b - 4.0), b.max(a + 4.0));
        let over = (b - a - h - LONG).max(0.0);
        // If it is too long, the back edge is brought closer.
        if self.head.feel == LATE {
            ((a + over) as f32, (b - a - over) as f32)
        } else {
            (a as f32, (b - a - over) as f32)
        }
    }
    pub fn wheel(&mut self, dy: f64, view: f32, whole: f32) {
        let most = (whole - view).max(0.0) as f64;
        self.top.feel = water::SNAP;
        let to = (self.top.goal + dy).clamp(0.0, most);
        self.top.go(to);
    }
    /// Fingers on the touchpad: the list moves with them, and gives a little past its ends.
    pub fn fingers(&mut self, dy: f64, view: f32, whole: f32, t: f64) {
        self.pulled += dy;
        self.hand.touched(self.pulled, t);
        let to = water::between(self.top.value + dy, 0.0, (whole - view).max(0.0) as f64, 60.0);
        self.top.put(to);
    }
    pub fn let_go(&mut self, view: f32, whole: f32, t: f64) {
        let speed = std::mem::take(&mut self.hand).speed(t);
        let to = (self.top.value + water::glide(speed)).clamp(0.0, (whole - view).max(0.0) as f64);
        self.top.feel = (if speed.abs() > 100.0 { 0.9 } else { 0.3 }, 0.0);
        self.top.velocity = speed;
        self.top.go(to);
        if (self.top.value - to).abs() < 0.05 {
            self.top.put(to);
        }
    }
    pub fn still(&self) -> bool {
        self.head.still() && self.tail.still() && self.top.still()
    }
    pub fn tick(&mut self, dt: f64) {
        for s in [&mut self.head, &mut self.tail, &mut self.top] {
            s.tick(dt);
        }
    }
}

/// A text on its way out, from how it was seen when it was told to go: its digits may still have been rolling, and it may
/// not have been there wholly yet. `part` is also how far the new text has come.
#[derive(Clone, Debug)]
pub struct Fade {
    pub text: String,
    pub kind: u8,
    pub digits: Option<Digits>,
    alpha: f32,
    y: f32,
    pub part: Spring,
}
impl Fade {
    /// How well the old text is seen, and how far it is from its place.
    pub fn old(&self) -> (f32, f32) {
        let p = self.part.value as f32;
        (self.alpha * (1.0 - 1.9 * p).max(0.0), self.y - 7.0 * p)
    }
    /// The same of the new one.
    pub fn new(&self) -> (f32, f32) {
        let p = self.part.value as f32;
        (if self.text.is_empty() { p } else { ((p - 0.2) / 0.8).max(0.0) }, 7.0 * (1.0 - p))
    }
}

/// A text that changes into another. If only its numbers differ, their digits roll. Otherwise the end
/// both share stays, the old part goes up and the new one comes from below, readable from the first frame on.
///
/// To use it: keep one for each place, tell it the text with `to` whenever you draw, call `tick` with
/// each frame, and draw it with `view::turning`. It may be told of a new text at any time.
#[derive(Clone, Debug)]
pub struct Turn {
    pub old: String,
    pub new: String,
    /** What sort of text each is; only of one sort something stays. */
    pub kind: (u8, u8),
    pub part: Spring,
    pub digits: Option<Digits>,
    /** The text before, while it goes. */
    pub fade: Option<Fade>,
    /** A comma stands before the decimals. */
    pub comma: bool,
}
impl Turn {
    pub fn new(text: &str, kind: u8) -> Turn {
        Turn {
            old: text.into(),
            new: text.into(),
            kind: (kind, kind),
            part: Spring::new(1.0, water::SNAP, 0.004),
            digits: None,
            fade: None,
            comma: false,
        }
    }
    /// Returns whether the text has changed.
    pub fn to(&mut self, text: &str, kind: u8) -> bool {
        if self.new == text && self.kind.1 == kind {
            return false;
        }
        let rolling = self.digits.take();
        if self.kind.1 == kind {
            self.digits = Digits::new(&self.new, text, self.comma, rolling.as_ref());
        }
        if self.digits.is_none() {
            self.fades(text, rolling);
        }
        // Changed again halfway, it goes on from whichever text is more visible.
        if self.part.value > 0.4 || self.digits.is_some() {
            self.old = std::mem::take(&mut self.new);
            self.kind.0 = self.kind.1;
        }
        self.new = text.into();
        self.kind.1 = kind;
        self.part =
            Spring::new(0.0, if self.old.is_empty() || text.is_empty() { water::OPEN } else { water::SNAP }, 0.004);
        self.part.go(1.0);
        true
    }
    /// The text goes and another comes. `rolling`: its digits, if they are not at rest yet.
    fn fades(&mut self, text: &str, rolling: Option<Digits>) {
        let part = self.fade.as_ref().map_or(1.0, |f| f.part.value);
        // One text comes in place of another that is only coming: the old one goes on going.
        if part < 0.95 && !self.new.is_empty() && !text.is_empty() {
            return;
        }
        let (alpha, y) = self.fade.as_ref().map_or((1.0, 0.0), Fade::new);
        let now = Spring::new(0.0, water::SNAP, 0.004);
        let mut f = match self.fade.take() {
            Some(f) if part <= 0.4 => {
                let (alpha, y) = f.old();
                Fade { alpha, y, part: now, ..f }
            }
            _ => Fade { text: self.new.clone(), kind: self.kind.1, digits: rolling, alpha, y, part: now },
        };
        if f.text.is_empty() || text.is_empty() {
            f.part.feel = water::OPEN;
        }
        f.part.go(1.0);
        self.fade = Some(f);
    }
    pub fn tick(&mut self, dt: f64) {
        self.part.tick(dt);
        if let Some(f) = &mut self.fade {
            f.part.tick(dt);
            if let Some(d) = &mut f.digits {
                d.tick(dt);
            }
            if f.part.still() {
                self.fade = None;
            }
        }
        if let Some(d) = &mut self.digits {
            d.tick(dt);
            if d.still() && self.part.still() {
                self.digits = None;
            }
        }
    }
    pub fn still(&self) -> bool {
        self.part.still() && self.digits.is_none() && self.fade.is_none()
    }
    /// Shows the new text at once, for less motion.
    pub fn rest(&mut self) {
        self.part.put(1.0);
        (self.digits, self.fade) = (None, None);
    }
    /// How many bytes both share at the end, never cutting a number in two.
    pub fn shared(&self) -> usize {
        // Only a text that stood there whole can keep its end.
        let Some(f) = self.fade.as_ref().filter(|f| f.kind == self.kind.1 && f.digits.is_none() && f.alpha == 1.0)
        else {
            return 0;
        };
        if self.digits.is_some() {
            return 0;
        }
        let mut n = 0;
        for (a, b) in f.text.chars().rev().zip(self.new.chars().rev()) {
            if a != b {
                break;
            }
            n += a.len_utf8();
        }
        let tail = &self.new[self.new.len() - n..];
        // From the first character that is not part of a number: " EUR" and not "0 EUR".
        n - tail.len()
            + tail.find(|c: char| !c.is_ascii_digit() && !".,'\u{2009}".contains(c)).map_or(0, |i| tail.len() - i)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rest(r: &mut Roll) -> f32 {
        let mut long = 0f32;
        for _ in 0..200 {
            r.tick(1.0 / 60.0);
            long = long.max(r.mark().1);
            assert!(r.mark().1 >= 3.9);
            if r.still() {
                return long;
            }
        }
        panic!("no rest")
    }
    #[test]
    fn the_mark_stretches_and_is_itself_again() {
        let mut r = Roll::default();
        r.put(0.0, 34.0);
        r.to(34.0, 34.0, 0.0, 300.0, 1000.0);
        assert!((38.0..70.0).contains(&rest(&mut r)));
        assert_eq!(r.mark(), (34.0, 34.0));
        r.to(900.0, 48.0, 0.0, 300.0, 1000.0);
        assert!(rest(&mut r) <= 48.0 + LONG as f32 + 0.1);
        assert_eq!((r.mark(), r.top.value), ((900.0, 48.0), 648.0));
        r.to(0.0, 34.0, 0.0, 300.0, 1000.0);
        rest(&mut r);
        assert_eq!((r.mark(), r.top.value), ((0.0, 34.0), 0.0));
    }
    #[test]
    fn it_gives_past_its_end_and_comes_back() {
        let mut r = Roll::default();
        for i in 0..20 {
            r.fingers(-20.0, 300.0, 1000.0, i as f64 / 60.0);
        }
        assert!(r.top.value < -10.0 && r.top.value > -60.0);
        r.let_go(300.0, 1000.0, 1.0);
        rest(&mut r);
        assert_eq!(r.top.value, 0.0);
    }
    #[test]
    fn changed_halfway_a_text_goes_on_from_what_is_seen() {
        let mut t = Turn::new("64", 1);
        t.to("173.97", 1);
        for _ in 0..3 {
            t.tick(1.0 / 60.0);
        }
        // Rolling still, it goes as it is.
        let was = t.digits.clone().unwrap();
        t.to("64.00 EUR", 1);
        let f = t.fade.as_ref().unwrap();
        assert_eq!((f.text.as_str(), f.old()), ("173.97", (1.0, 0.0)));
        assert_eq!(f.digits.as_ref().unwrap().by[0].value, was.by[0].value);
        // It comes, and other digits come with it: neither starts again.
        for _ in 0..4 {
            t.tick(1.0 / 60.0);
        }
        let seen = t.fade.as_ref().unwrap().old();
        t.to("64.50 EUR", 1);
        assert!(t.digits.is_some() && t.fade.as_ref().unwrap().old() == seen);
        t.to("Monday", 1);
        assert_eq!(t.fade.as_ref().unwrap().old(), seen);
        // Told to go while it is hardly there, it does not come first.
        let seen = t.fade.as_ref().unwrap().new();
        t.to("", 1);
        assert!(t.fade.as_ref().unwrap().old().0 <= seen.0.max(0.25));
        // A new one with every frame is seen all the same.
        let mut best = 0f32;
        for i in 0..60 {
            t.to(&format!("{} days", "x".repeat(i % 7 + 1)), 1);
            t.tick(1.0 / 60.0);
            best = best.max(t.fade.as_ref().map_or(1.0, |f| f.new().0));
        }
        assert!(best > 0.9, "{best}");
        for _ in 0..200 {
            t.tick(1.0 / 60.0);
        }
        assert!(t.still());
    }
    #[test]
    fn what_stays_of_a_text() {
        let of = |a: &str, b: &str| {
            let mut t = Turn::new(a, 1);
            t.to(b, 1);
            t.new[t.new.len() - t.shared()..].to_string()
        };
        assert_eq!(
            [
                of("-5 EUR", "5 EUR"),
                of("9 h 5 m²", "10 h 10 m²"),
                of("", "4"),
                of("5 km", "5 kg"),
                // Here the digits roll.
                of("285.00 EUR", "380.00 EUR")
            ],
            [" EUR", " m²", "", "", ""]
        );
    }
}
