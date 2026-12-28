//! Movement: steps every spring to the moment of the next frame, and says where a window is then, how large and how
//! opaque. Where things are to go is decided in river/places.rs.

use super::{View, area};
use crate::Minato;
use crate::paint::Box as Area;
use crate::river::{Node, Win, kind};
use crate::spring::Spring;
use std::time::Duration;

pub(super) fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// The size a window has shrunk to when it is in the bar's strip.
pub(super) const IN_STRIP: (f64, f64) = (120.0, 30.0);

/// How far a window is out of the strip: 0 is in it, 1 is at its own place.
fn out_of_strip(w: &Win) -> f64 {
    w.motion.shown.at.max(0.0)
}

/// How large the window's content is drawn right now; 1 is its own size.
pub fn grown_to(w: &Win) -> f64 {
    let m = &w.motion;
    match m.kind {
        kind::ZOOM => mix(w.look.zoom.unwrap_or(0.0), 1.0, m.shown.at),
        kind::STRIP => mix(IN_STRIP.0 / m.w.at.max(1.0), 1.0, out_of_strip(w)),
        _ => 1.0,
    }
}

/// The window's opacity while it comes or goes.
pub fn fade_of(w: &Win) -> f32 {
    let shown = w.motion.shown.at.clamp(0.0, 1.0);
    (match w.motion.kind {
        kind::ZOOM | kind::UNROLL if w.look.zoom.is_some() => shown,
        kind::FADE => shown,
        kind::STRIP => (4.0 * shown).min(1.0),
        // `UNDER` among them: if both faded, the wallpaper would show through.
        _ => 1.0,
    }) as f32
}

/// `now_at`, plus what moves the window as a whole on a screen `tall` pixels high: sliding
/// in from above or below, or a swipe.
pub(super) fn slid(w: &Win, view: View, tall: f64, tug: f64) -> Area {
    let mut a = now_at(w, view);
    let away = 1.0 - w.motion.shown.at;
    a.loc.y += tall
        * match w.motion.kind {
            kind::BELOW => away,
            kind::ABOVE => -away,
            _ => 0.0,
        };
    if w.full_on.is_none() {
        a.loc.y += tall * tug;
    }
    a
}

/// Where a window that closes now is on a screen `tall` high, and how it goes on moving while it fades.
pub fn goes_on(w: &Win, tall: f64) -> [Spring; 4] {
    let (m, a) = (&w.motion, slid(w, View::PLAIN, tall, 0.0));
    let slides = match m.kind {
        kind::BELOW => -tall * m.shown.vel,
        kind::ABOVE => tall * m.shown.vel,
        _ if m.shown.at == 1.0 => 0.0,
        // it grows or shrinks as a whole, and stays as it is
        _ => return [a.loc.x, a.loc.y, a.size.w, a.size.h].map(Spring::still),
    };
    let on = |s: &Spring, at, more| Spring { at, vel: s.vel + more, to: s.to };
    [on(&m.x, a.loc.x, 0.0), on(&m.y, a.loc.y, slides), on(&m.w, a.size.w, 0.0), on(&m.h, a.size.h, 0.0)]
}

/// Where the window's content is right now, in the view's pixels.
pub fn now_at(w: &Win, view: View) -> Area {
    let m = &w.motion;
    let mut a = view.px(area(m.x.at, m.y.at, m.w.at, m.h.at));
    if let (kind::STRIP, Some((x, y))) = (m.kind, m.strip) {
        let (sw, sh) = IN_STRIP;
        let small = view.px(area(x - sw / 2.0, y - sh / 2.0, sw, sh));
        let t = out_of_strip(w);
        let part = |a: f64, b: f64| mix(a, b, t);
        a = area(
            part(small.loc.x, a.loc.x),
            part(small.loc.y, a.loc.y),
            part(small.size.w, a.size.w),
            part(small.size.h, a.size.h),
        );
    }
    if m.kind == kind::ZOOM && m.shown.at != 1.0 {
        let z = mix(w.look.zoom.unwrap_or(0.0), 1.0, m.shown.at);
        a = area(
            a.loc.x + a.size.w * (1.0 - z) / 2.0,
            a.loc.y + a.size.h * (1.0 - z) / 2.0,
            a.size.w * z,
            a.size.h * z,
        );
    }
    a
}

impl Minato {
    /// Moves every spring on by `dt` seconds. True while something moves.
    fn move_on(&mut self, dt: f64) -> bool {
        let mut moving = false;
        let screen_h = self.heads.iter().map(|h| h.size().h).max().unwrap_or(1) as f64;
        // Half a pixel is the last step anyone could see.
        let near = 0.5 / self.heads.iter().map(|h| h.scale()).fold(1.0, f64::max);
        let led: Vec<u64> = self.swipe.iter().flat_map(|s| s.led.iter().map(|l| l.id)).collect();
        for w in &mut self.river.wins {
            let pull = w.look.pull;
            let m = &mut w.motion;
            for s in [&mut m.x, &mut m.y, &mut m.w, &mut m.h] {
                moving |= s.step(dt, pull, near);
            }
            let fine = near / screen_h.max(1.0);
            if !led.contains(&w.id) {
                moving |= m.shown.step(
                    dt,
                    pull,
                    if matches!(m.kind, kind::BELOW | kind::ABOVE | kind::STRIP) { fine } else { 0.002 },
                );
            }
            if m.shown.at >= 1.0 && m.shown.to == m.shown.at {
                m.strip = None;
            }
            m.over_bars &= w.full_on.is_some() || !m.arrived();
            if m.shadow.iter().any(|s| s.at != s.to) {
                // to a hundredth of a pixel, and of the opacity
                m.shadow.iter_mut().for_each(|s| moving |= s.step(dt, pull, 0.01));
            }
            for s in [&mut m.border, &mut m.radius, &mut m.black].into_iter().filter(|s| s.at != s.to) {
                moving |= s.step(dt, pull, 0.01);
            }
            moving |= m.old_goes(dt, pull);
            // Until then the old content fills the part that the new one does not reach.
            if m.old_left.at <= 0.0 && m.w.at <= m.w.to + near && m.h.at <= m.h.to + near {
                m.old.clear();
            }
            if !w.visible() {
                // It would hold back a buffer of the program that nobody sees.
                (w.last, w.motion.old) = (vec![], vec![]);
            }
        }
        for n in 0..self.river.shells.len() {
            let s = &mut self.river.shells[n];
            moving |= s.x.step(dt, s.pull, near) | s.y.step(dt, s.pull, near);
            if smithay::backend::renderer::utils::with_renderer_surface_state(&s.surface, |s| s.buffer().is_some())
                .unwrap_or(false)
            {
                s.shown.to = 1.0;
                moving |= s.shown.step(dt, s.fades, 0.002);
            } else if !s.last.is_empty() {
                self.bar_fades(n);
            }
        }
        moving |= self.arrows.breathe(dt) | self.yutori.fade(dt);
        let river = &mut self.river;
        for g in &mut river.ghosts {
            g.age = g.age.map(|a| a + dt);
            g.place.iter_mut().for_each(|s| moving |= s.step(dt, g.pull, near));
        }
        river.ghosts.retain(|g| g.age.is_none_or(|a| a < g.lasts));
        moving | river.ghosts.iter().any(|g| g.age.is_some())
    }

    /// MINATO_TRACE: where every window is on this step, for tests/check/windows.py.
    fn say_step(&self) {
        let tall = |a| self.heads[self.head_of(a)].size().h as f64;
        let mut line = format!("fx {} {}", Duration::from(self.clock.now()).as_micros(), (self.moved * 1e6) as u64);
        for w in self.river.wins.iter().filter(|w| w.visible()) {
            let a = slid(w, View::PLAIN, tall(w.goal()), self.river.tug.at);
            let name = w.title().split_whitespace().collect::<String>();
            let m = &w.motion;
            line += &format!(
                " {name}:{:.2},{:.2},{:.2},{:.2},{:.3},{:.2}",
                a.loc.x,
                a.loc.y,
                a.size.w,
                a.size.h,
                fade_of(w),
                m.shadow[0].at
            );
            // border width, corner radius and the black behind it, which windows.py does not read
            line += &format!(",{:.2},{:.2},{:.3}", m.border.at, m.radius.at, m.black.at);
        }
        for g in self.river.ghosts.iter().filter(|g| !g.bar) {
            let (left, area) = (g.left(), g.area());
            // its shadow and border shrink in the trace as they fade
            let (shadow, border) = g.dress.as_ref().map_or((0.0, 0.0), |d| (d.shadow[0] * left, d.border * left));
            line += &format!(
                " closed:{:.2},{:.2},{:.2},{:.2},{left:.3},{shadow:.2},{border:.3}",
                area.loc.x, area.loc.y, area.size.w, area.size.h
            );
        }
        println!("{line}");
    }

    /// Moves everything to where it is at `at`, when screen `n` shows its next frame. All
    /// screens share the same springs, so whichever draws first steps them.
    pub fn advance(&mut self, n: usize, at: Duration, refresh: Duration) {
        let was = self.moving;
        let dt = match self.moved_to {
            Some(l) if was => at.saturating_sub(l).as_secs_f64().min(0.25),
            _ => refresh.as_secs_f64(),
        };
        if dt > 0.0 {
            self.moving = self.move_on(dt * self.speed);
            // slow motion does not slow the fingers
            self.moving |= self.swipe_moves(dt);
            self.moved_to = Some(at);
            self.moved += dt * self.speed;
            if self.trace && (was || self.moving) {
                self.say_step();
            }
            self.swipe_goes_on();
        }
        let river = &mut self.river;
        let gone = |n: &Node| matches!(n, Node::Ghost(id) if !river.ghosts.iter().any(|g| g.id == *id));
        river.order.retain(|n| !gone(n));
        river.next_order.retain(|n| !gone(n));
        let still = !river.busy() && river.gate.is_none();
        let pace = &mut self.heads[n].pace;
        pace.moving = self.moving;
        pace.answer(still);
        // The other screens have to show it too, and its last step.
        for (o, h) in self.heads.iter_mut().enumerate() {
            h.pace.wanted |= self.moving || was && o != n;
        }
    }
}
