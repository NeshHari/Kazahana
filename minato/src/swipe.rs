//! Three fingers up or down a touchpad lead to the next workspace or the one before, and its windows
//! follow them.
//!
//! Only the window manager knows which windows are on it. So once the direction is clear, Minato
//! presses a key bound to that, XF86ScrollDown or XF86ScrollUp, and moves the windows that come and
//! go with the fingers instead of the springs. If the fingers are lifted before half way, the other
//! key is pressed and the springs bring everything back.

use crate::Minato;
use crate::spring::{Pull, Spring};
use std::collections::VecDeque;
use std::time::Duration;

const NEXT: u32 = 0x1008_ff79;
const BEFORE: u32 = 0x1008_ff78;
/// How far the fingers move for a whole workspace, in the touchpad's units.
const WHOLE: f64 = 420.0;
/// And how far until the direction is clear.
const CLEAR: f64 = 12.0;
/// The windows follow the fingers on a stiff spring, which smooths reports that do not come in step
/// with the frames. `BEHIND` is its lag in seconds (damping / stiffness), and is added in front.
const TIGHT: Pull = Pull { stiffness: 4900.0, damping: 140.0 };
const BEHIND: f64 = 2.0 / 70.0;
/// A window that was elsewhere when the fingers took hold of it, still on its way or because they had
/// gone on while the window manager worked, is drawn to them by this, in about 0.15 s.
const CATCH: Pull = Pull { stiffness: 900.0, damping: 56.0 };

/// A window that follows the fingers.
pub struct Led {
    pub id: u64,
    comes: bool,
    /// How far it is from where the fingers would have it.
    off: Spring,
}

impl Led {
    /// Where it has to be, and how fast, with the fingers `part` of the way there at `speed`.
    fn goal(&self, part: f64, speed: f64) -> (f64, f64) {
        if self.comes { (part, speed) } else { (1.0 - part, -speed) }
    }
    fn caught(id: u64, comes: bool, shown: Spring, part: f64, speed: f64) -> Led {
        let mut l = Led { id, comes, off: Spring::default() };
        let (at, vel) = l.goal(part, speed);
        l.off = Spring { at: shown.at - at, vel: shown.vel - vel, to: 0.0 };
        l
    }
}

/// Why a key was pressed that the window manager has not handled yet.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Asked {
    /// The next workspace, led by the fingers.
    Lead,
    /// Back to the start: the fingers went past it, and on in the other direction.
    Turn,
    /// Back, on the springs.
    Back,
}

#[derive(Default)]
pub struct Swipe {
    aside: f64,
    /// The fingers' position in workspaces, counted from the start: up is more.
    at: f64,
    told: VecDeque<(Duration, f64)>,
    /// The windows' position.
    seen: Spring,
    /// The workspace it leaves, and the direction, 1 or -1; 0 until that is clear.
    from: f64,
    way: f64,
    asked: Option<Asked>,
    pub led: Vec<Led>,
    /// There is no workspace further on.
    end: bool,
    lifted: Option<bool>,
}

impl Swipe {
    /// Workspaces per second, from the last few reports.
    fn speed(&self, now: Duration) -> f64 {
        let (Some(a), Some(b)) = (self.told.front(), self.told.back()) else { return 0.0 };
        let dt = b.0.saturating_sub(a.0).as_secs_f64();
        // Fingers that lie still send no reports.
        if dt <= 0.0 || now.saturating_sub(b.0) > Duration::from_millis(35) {
            return 0.0;
        }
        (b.1 - a.1) / dt
    }

    fn report(&mut self, now: Duration, dy: f64) {
        self.at -= dy / WHOLE;
        self.told.push_back((now, self.at));
        while self.told.front().is_some_and(|t| now.saturating_sub(t.0) > Duration::from_millis(50)) {
            self.told.pop_front();
        }
    }

    /// How far it is on the way to the other workspace, which is at 1.
    fn done(&self) -> f64 {
        (self.seen.at - self.from) * self.way
    }

    /// The part of the way and the speed that the windows are to have now.
    fn leads(&self) -> (f64, f64) {
        (self.done().clamp(0.0, 1.0), self.seen.vel * self.way)
    }

    /// Whether fingers lifted here, at this speed, complete the swipe.
    fn goes_on(&self, speed: f64) -> bool {
        // goes by the fingers: the windows may lag behind
        (self.at - self.from) * self.way + speed * self.way * 0.15 > 0.5
    }

    /// At the last workspace the windows give way a little, and less the further the fingers go.
    fn give(&self) -> f64 {
        if self.end { -self.way * 0.12 * (1.0 - (-1.5 * self.done().max(0.0)).exp()) } else { 0.0 }
    }
}

impl Minato {
    pub fn swipe_began(&mut self) {
        // A swipe that still waits for an answer comes to its end first.
        if self.lock.is_none() && self.river.op.is_none() && self.swipe.is_none() {
            self.swipe = Some(Swipe::default());
        }
    }

    /// `now` is the touchpad's own time: a busy Minato may hear of it later. A swipe that turns
    /// out to go sideways is not Minato's: then this returns how far the fingers have gone.
    pub fn swiped(&mut self, dx: f64, dy: f64, now: Duration) -> Option<(f64, f64)> {
        let s = self.swipe.as_mut().filter(|s| s.lifted.is_none())?;
        s.aside += dx;
        s.report(now, dy);
        if s.way == 0.0 {
            if s.at.abs().max(s.aside.abs() / WHOLE) < CLEAR / WHOLE {
                return None;
            }
            if s.aside.abs() / WHOLE > s.at.abs() {
                let so_far = (s.aside, -s.at * WHOLE);
                self.swipe = None;
                return Some(so_far);
            }
            s.way = s.at.signum();
            // counts from here on, so that nothing jumps
            s.at = 0.0;
            s.told.clear();
            self.swipe_asks(Asked::Lead);
        }
        self.redraw();
        None
    }

    pub fn swipe_over(&mut self, cancelled: bool, now: Duration) {
        let Some(s) = self.swipe.as_mut().filter(|s| s.lifted.is_none()) else { return };
        if s.way == 0.0 {
            self.swipe = None;
            return;
        }
        s.lifted = Some(!cancelled && s.goes_on(s.speed(now)));
        self.swipe_goes_on();
        self.redraw();
    }

    fn swipe_asks(&mut self, what: Asked) {
        let Some(s) = &mut self.swipe else { return };
        let forth = (s.way > 0.0) == (what == Asked::Lead);
        s.asked = Some(what);
        if !self.press_for(if forth { NEXT } else { BEFORE }) {
            // The key is not bound to anything.
            self.swipe = None;
        }
    }

    /// Moves the windows with the fingers, for a frame that is seen `dt` after the last one.
    pub fn swipe_moves(&mut self, dt: f64) -> bool {
        let now: Duration = self.clock.now().into();
        let mut moving = false;
        if let Some(s) = &mut self.swipe {
            if s.lifted.is_none() {
                s.seen.to = s.at + s.speed(now) * BEHIND;
                moving = s.seen.step(dt, TIGHT, 0.0003);
            }
            let (part, speed) = s.leads();
            for l in &mut s.led {
                if let Some(w) = self.river.wins.iter_mut().find(|w| w.id == l.id) {
                    let catch = if w.look.pull.stiffness <= 0.0 { Pull::default() } else { CATCH };
                    moving |= l.off.step(dt, catch, 0.0003);
                    let (at, vel) = l.goal(part, speed);
                    (w.motion.shown.at, w.motion.shown.vel) = (at + l.off.at, vel + l.off.vel);
                }
            }
        }
        // Windows pulled past the last workspace spring back, or are back at once if springs are off.
        let still = self.river.wins.iter().all(|w| w.look.pull.stiffness <= 0.0);
        let pulled = self.swipe.as_ref().filter(|s| s.end && s.lifted.is_none()).map(|s| s.give());
        self.river.tug.to = pulled.unwrap_or(0.0);
        let pull = match pulled {
            _ if still => Pull::default(),
            Some(_) => TIGHT,
            None => Pull { stiffness: 300.0, damping: 34.0 },
        };
        moving | self.river.tug.step(dt, pull, 0.0003)
    }

    /// Presses the next key that the fingers' position calls for, or ends the swipe.
    pub fn swipe_goes_on(&mut self) {
        let Some(s) = &mut self.swipe else { return };
        if s.asked.is_some() || s.way == 0.0 {
            return;
        }
        match s.lifted {
            Some(goes) if goes || s.end || s.led.is_empty() => {
                self.swipe = None;
                self.redraw();
            }
            Some(_) => self.swipe_asks(Asked::Back),
            None if s.done() < 0.0 && s.end => {
                (s.end, s.way) = (false, -s.way);
                self.swipe_asks(Asked::Lead);
            }
            // Until the window manager has answered they are held where they began.
            None if s.done() < 0.0 => self.swipe_asks(Asked::Turn),
            None if s.done() > 1.0 && !s.end => {
                s.from += s.way;
                // There, or nearly: the springs bring them to rest.
                s.led.clear();
                self.swipe_asks(Asked::Lead);
            }
            None => {}
        }
    }

    /// The window manager has just sent these windows in or out by the height of the screen. If a
    /// swipe asked for that, they follow the fingers.
    pub fn swipe_leads(&mut self, changed: Vec<(u64, bool)>) {
        let Some(s) = &mut self.swipe else { return };
        match s.asked {
            Some(Asked::Lead) => {
                let (part, speed) = s.leads();
                for (id, comes) in changed {
                    if let Some(w) = self.river.wins.iter().find(|w| w.id == id) {
                        s.led.push(Led::caught(id, comes, w.motion.shown, part, speed));
                    }
                }
            }
            // The springs take over, at the speed of the fingers.
            Some(Asked::Turn | Asked::Back) => s.led.clear(),
            None => {}
        }
    }

    /// The window manager has handled the key.
    pub fn swipe_answered(&mut self) {
        let Some(s) = &mut self.swipe else { return };
        match s.asked.take() {
            // Nothing came or went: it was the last one, or both are empty.
            Some(Asked::Lead) => s.end = s.led.is_empty(),
            Some(Asked::Turn) => {
                s.way = -s.way;
                return self.swipe_asks(Asked::Lead);
            }
            Some(Asked::Back) => {
                self.swipe = None;
                return;
            }
            None => {}
        }
        self.swipe_goes_on();
        self.redraw();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    /// An even pace, a report every 8 ms, a frame every 16.7 ms.
    #[test]
    fn the_picture_is_even_and_under_the_fingers() {
        let mut s = Swipe { way: 1.0, ..Default::default() };
        let (mut steps, mut last, mut told) = (vec![], 0.0, 0);
        for frame in 1..40u64 {
            let now = Duration::from_micros(frame * 16_667);
            while ms(told + 8) <= now {
                told += 8;
                s.report(ms(told), -4.0);
            }
            s.seen.to = s.at + s.speed(now) * BEHIND;
            s.seen.step(0.016_667, TIGHT, 0.0);
            steps.push(s.seen.at - last);
            last = s.seen.at;
        }
        let late = &steps[15..];
        let even = 4.0 / WHOLE * 16.667 / 8.0;
        assert!(late.iter().all(|d| (d - even).abs() < even * 0.2), "{even} {late:?}");
        assert!((s.seen.at - s.at).abs() * WHOLE < 5.0, "{} {}", s.seen.at, s.at);
    }

    #[test]
    fn fingers_that_rest_do_not_drift() {
        let mut s = Swipe { way: 1.0, ..Default::default() };
        (1..20).for_each(|n| s.report(ms(n * 8), -6.0));
        assert!(s.speed(ms(155)) > 1.0);
        assert_eq!(s.speed(ms(300)), 0.0);
    }

    #[test]
    fn half_way_or_a_flick_goes_on() {
        let at = |to: f64| Swipe { way: -1.0, at: to, ..Default::default() };
        assert!(at(-0.6).goes_on(0.0) && !at(-0.4).goes_on(0.0));
        assert!(at(-0.2).goes_on(-3.0) && !at(-0.7).goes_on(3.0));
    }

    #[test]
    fn at_the_end_windows_give_way_less_and_less() {
        let at = |to: f64| Swipe { way: 1.0, end: true, seen: Spring::still(to), ..Default::default() }.give();
        assert!(at(0.5) < 0.0 && at(1.0) < at(0.5) && at(9.0) > -0.13);
        assert!((at(0.5) - at(0.0)).abs() > (at(1.0) - at(0.5)).abs());
    }

    #[test]
    fn fingers_catch_a_window_where_it_is() {
        for comes in [true, false] {
            let shown = Spring { at: 0.8, vel: -3.0, to: 0.0 };
            let mut l = Led::caught(1, comes, shown, 0.1, 1.5);
            let (at, vel) = l.goal(0.1, 1.5);
            assert!((at + l.off.at - shown.at).abs() < 1e-9 && (vel + l.off.vel - shown.vel).abs() < 1e-9);
            // and has it soon
            (0..18).for_each(|_| _ = l.off.step(0.016_667, CATCH, 0.0));
            assert!(l.off.at.abs() < 0.02, "{}", l.off.at);
        }
    }
}
