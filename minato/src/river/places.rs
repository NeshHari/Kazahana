//! The end of a render sequence: every window and bar gets its place and look, and is set moving there, or has moved
//! with the hand already. A window that is larger than its tile is cut. The steps of the
//! movement are in scene/moves.rs.

use super::nodes::Node;
use super::pointer::LAST_STEPS;
use super::turn::Phase;
use super::units::LARGE;
use super::windows::kind;
use crate::Minato;
use crate::spring::Spring;
use smithay::utils::{Logical, Point, Rectangle, Size};
use smithay::wayland::compositor;
use std::collections::HashMap;
use wayland_server::protocol::wl_surface::WlSurface;

/// The smallest size its program says the window can have. 0 where it says nothing.
pub(super) fn least(s: &WlSurface) -> Size<i32, Logical> {
    compositor::with_states(s, |st| {
        st.cached_state.get::<smithay::wayland::shell::xdg::SurfaceCachedState>().current().min_size
    })
}

/// Whether a window that has grown from `was` to `is` has to be cut: it lies over one of `all` now, and
/// lay over none of `below` before. A dialog that floats over the tiles lies over them anyway, and
/// is seen whole.
fn in_the_way(
    was: Rectangle<i32, Logical>,
    is: Rectangle<i32, Logical>,
    below: &[Rectangle<i32, Logical>],
    all: &[Rectangle<i32, Logical>],
) -> bool {
    let over = |a: Rectangle<i32, Logical>, b: &Rectangle<i32, Logical>| {
        a.intersection(*b).is_some_and(|i| i.size.w > 4 && i.size.h > 4)
    };
    !below.iter().any(|b| over(was, b)) && all.iter().any(|b| over(is, b))
}

/// How much of a window is shown, if its program says it cannot be smaller than `least`.
pub(super) fn room(least: Size<i32, Logical>, given: Option<Size<i32, Logical>>) -> Size<i32, Logical> {
    let one = |least, given: Option<i32>| given.filter(|g| *g < least).unwrap_or(LARGE);
    (one(least.w, given.map(|g| g.w)), one(least.h, given.map(|g| g.h))).into()
}

/// The middle of the bar's strip on a screen: from the bars' exclusive zones, else from what the
/// window manager said of its bar, else where one would be.
fn middle_of_strip(all: Rectangle<i32, Logical>, free: Rectangle<i32, Logical>, strip: (f64, f64)) -> (f64, f64) {
    let (all, free) = (all.to_f64(), free.to_f64());
    let mut kept = (free.loc.y - all.loc.y, free.loc.x - all.loc.x);
    if kept == (0.0, 0.0) {
        kept = strip;
    }
    let (top, side) = kept;
    if side > top {
        return (all.loc.x + side / 2.0, all.loc.y + all.size.h / 2.0);
    }
    (all.loc.x + all.size.w / 2.0, all.loc.y + if top > 0.0 { top / 2.0 } else { 24.0 })
}

impl Minato {
    /// A program may say how small its window can be only after it was asked for a smaller size. The
    /// window manager has nothing new to ask then, so the window is cut here.
    fn cut_what_grew(&mut self) {
        let r = &self.river;
        let mut cuts = vec![];
        for w in r.wins.iter().filter(|w| w.mapped && !w.next.hidden) {
            let Some(given) = w.given.filter(|g| w.shown_size().w > g.w || w.shown_size().h > g.h) else { continue };
            let room = room(least(w.top.wl_surface()), w.given);
            if room == w.room {
                continue;
            }
            // Each where it belongs: the next tile may have grown as well.
            let place = |id: &u64| {
                r.win(*id)
                    .filter(|o| o.id != w.id && o.mapped && !o.next.hidden)
                    .map(|o| Rectangle::new(o.next.at, o.given.unwrap_or(o.size)))
            };
            let ids: Vec<u64> =
                r.order.iter().filter_map(|n| if let Node::Win(id) = n { Some(*id) } else { None }).collect();
            let below: Vec<_> = ids.iter().take_while(|id| **id != w.id).filter_map(place).collect();
            let all: Vec<_> = ids.iter().filter_map(place).collect();
            if in_the_way(Rectangle::new(w.next.at, given), Rectangle::new(w.next.at, w.shown_size()), &below, &all) {
                cuts.push((w.id, room));
            }
        }
        for (id, room) in cuts {
            self.river.win_mut(id).into_iter().for_each(|w| w.room = room);
        }
    }

    pub(super) fn render_finish(&mut self) {
        debug_assert_eq!(self.river.phase, Phase::Rendering);
        self.river.phase = Phase::Idle;
        self.river.rounds += 1;
        if let Some(g) = &mut self.river.gate {
            g.round_ends();
        }
        self.has_answered();
        self.river.keep_over();
        self.river.order = self.river.next_order.clone();
        self.cut_what_grew();
        self.river.ghosts.iter_mut().filter(|g| g.told).for_each(|g| g.age = g.age.or(Some(0.0)));
        let places = self.same_places();
        let strips: Vec<(f64, f64)> = self.river.wins.iter().map(|w| self.strip_of(self.head_of(w.goal()))).collect();
        let mut slides = vec![];
        let corners: Vec<(u32, Point<i32, Logical>)> =
            self.heads.iter().map(|h| (h.id, h.output.current_location())).collect();
        self.river.op_over.take_if(|op| op.off.is_some_and(|off| off.elapsed() > LAST_STEPS));
        let fingers = self.swipe.is_some();
        let mut hand = self.river.op.as_mut().or(self.river.op_over.as_mut());
        for (w, strip) in self.river.wins.iter_mut().zip(strips) {
            if w.told_size.is_none() {
                continue;
            }
            let was = std::mem::replace(&mut w.look, w.next.clone());
            let same_paint = (
                was.border,
                was.border_color,
                was.border_runs,
                was.shadow_color,
                was.shadow.to_bits(),
                was.radius.to_bits(),
            ) == (
                w.look.border,
                w.look.border_color,
                w.look.border_runs,
                w.look.shadow_color,
                w.look.shadow.to_bits(),
                w.look.radius.to_bits(),
            );
            if !same_paint {
                w.looks_commit.increment();
            }
            if w.full_on.is_some_and(|on| !corners.iter().any(|(id, _)| *id == on)) {
                // its screen is gone
                w.full_on = None;
            }
            if let Some((_, at)) = corners.iter().find(|(id, _)| Some(*id) == w.full_on) {
                w.look.at = *at;
            }
            let still = w.look.pull.stiffness <= 0.0 || w.look.clip.is_some();
            let goal = w.goal().to_f64();
            let goal = [goal.loc.x, goal.loc.y, goal.size.w, goal.size.h];
            let m = &mut w.motion;
            let first = !std::mem::replace(&mut m.placed, true);
            let shows = !w.look.hidden;
            let appears = shows && (first || was.hidden || !w.ready);
            // What is dragged moves exactly as far as the pointer. If it was still moving, it keeps
            // its speed and the distance it had left.
            let mut springs = [&mut m.x, &mut m.y, &mut m.w, &mut m.h];
            let way = [0, 1, 2, 3].map(|n| goal[n] - springs[n].to);
            let carried = !first && !still && hand.as_mut().is_some_and(|h| h.takes(Some(w.id), &way));
            if carried {
                springs.iter_mut().zip(&way).for_each(|(s, by)| s.shift(*by));
            }
            // Without a spring only if resize_fade is set, and not before the previous fade is over.
            let leads = std::mem::take(&mut w.leads) && !still;
            if leads {
                // The old content belongs to an earlier step.
                m.old.clear();
                m.old_left.jump(0.0);
                m.w.jump(goal[2]);
                m.h.jump(goal[3]);
            }
            let fades = !still || w.look.resize_fade > 0.0 && m.old_left.at <= 0.0;
            let resized = (m.w.to, m.h.to) != (goal[2], goal[3]) && !first && !w.last.is_empty() && m.shown.at > 0.0;
            // One that shrinks again on the way keeps the content that still fills it, or it would have a hole.
            if resized && fades && !m.needs_old(&w.last, w.last_scale) {
                m.old_lasts = if still { w.look.resize_fade } else { 0.0 };
                m.old = w.last.clone();
                m.old_scale = w.last_scale;
                m.old_left = Spring { at: 1.0, vel: 0.0, to: 0.0 };
            }
            if appears && m.shown.at <= 0.0 || still || first {
                // nowhere to come from: it starts in its place
                for (s, to) in [&mut m.x, &mut m.y, &mut m.w, &mut m.h].into_iter().zip(goal) {
                    s.jump(to);
                }
            } else {
                for (s, to) in [&mut m.x, &mut m.y, &mut m.w, &mut m.h].into_iter().zip(goal) {
                    s.to = to;
                }
            }
            if appears {
                // What went into the strip comes out of it again.
                m.takes(if m.strip.is_some() {
                    kind::STRIP
                } else {
                    places.get(&w.id).copied().unwrap_or(w.look.show)
                });
                m.shown.to = 1.0;
            } else if !shows && !was.hidden {
                if w.look.hide == kind::UNROLL {
                    (m.strip, m.kind) = (Some(strip), kind::STRIP);
                } else {
                    m.takes(places.get(&w.id).copied().unwrap_or(w.look.hide));
                    m.strip.take_if(|_| m.kind != kind::STRIP);
                }
                m.shown.to = 0.0;
            }
            let slides_by = (appears || !shows && !was.hidden) && matches!(m.kind, kind::BELOW | kind::ABOVE);
            // A swipe also moves windows without a spring. Once let go, they are in place at once.
            if (still && !(slides_by && fingers)) || m.kind == 0 {
                m.shown.jump(m.shown.to);
            } else if slides_by {
                slides.push((w.id, appears));
            }
            let dark = w.look.shadow_color[3] as f64;
            let shadow = [w.look.shadow, w.look.shadow_at.0, w.look.shadow_at.1, dark];
            for (s, to) in m.shadow.iter_mut().zip(shadow) {
                s.to = to;
                if first || appears || w.look.pull.stiffness <= 0.0 {
                    s.jump(to);
                }
            }
            let edge = w.look.border > 0 && w.look.border_edges != 0;
            if edge {
                m.edge = w.look.border_runs.unwrap_or([w.look.border_color; 2]);
            }
            let full = w.full_on.is_some();
            for (s, to) in [
                (&mut m.border, if edge { w.look.border as f64 } else { 0.0 }),
                (&mut m.radius, w.look.radius),
                (&mut m.black, full as u8 as f64),
            ] {
                s.to = to;
                if first || appears || still {
                    s.jump(to);
                }
            }
            m.over_bars |= full;
            w.ready = true;
            w.held = false;
        }
        for s in &mut self.river.shells {
            s.at = s.next_at;
            let (x, y) = (s.at.x as f64, s.at.y as f64);
            let way = [x - s.x.to, y - s.y.to, 0.0, 0.0];
            if !std::mem::replace(&mut s.placed, true) || s.pull.stiffness <= 0.0 {
                s.x.jump(x);
                s.y.jump(y);
            } else if hand.as_mut().is_some_and(|h| h.takes(None, &way)) {
                s.x.shift(way[0]);
                s.y.shift(way[1]);
            } else {
                (s.x.to, s.y.to) = (x, y);
            }
        }
        self.swipe_leads(slides);
        self.surfaces_on_heads();
        self.see_who_is_awake();
        self.pointer_focus_again();
        self.redraw();
    }

    /// Windows that take each other's place, as tabs do, neither shrink nor grow: the upper
    /// one fades over the lower one, which stays until that is done.
    fn same_places(&self) -> HashMap<u64, u32> {
        let all: Vec<_> = self.river.wins.iter().filter(|w| w.told_size.is_some()).collect();
        let height = |id: u64| self.river.next_order.iter().position(|n| *n == Node::Win(id));
        let mut places = HashMap::new();
        for new in all.iter().filter(|w| {
            !w.next.hidden && (w.look.hidden || !w.ready) && w.next.show == kind::ZOOM && w.full_on.is_none()
        }) {
            let at = Rectangle::new(new.next.at, new.size);
            for old in all.iter().filter(|w| w.next.hidden && !w.look.hidden && w.ready && w.goal() == at) {
                let above = height(new.id) > height(old.id);
                if old.next.hide == kind::UNROLL {
                    // the old one goes into the bar, above the new one
                    places.insert(new.id, kind::UNDER);
                } else if old.next.hide == kind::ZOOM {
                    places.insert(new.id, if above { kind::FADE } else { kind::UNDER });
                    // One that had not quite come itself fades out again: laid under the new one it would be whole at once.
                    let half = old.motion.kind == kind::FADE && !old.motion.arrived() && !new.visible();
                    places.insert(old.id, if above && !half { kind::UNDER } else { kind::FADE });
                }
            }
        }
        places
    }

    /// The middle of the room the bars have on screen `n`, where the island is.
    fn strip_of(&self, n: usize) -> (f64, f64) {
        let Some(h) = self.heads.get(n) else { return (0.0, 0.0) };
        middle_of_strip(h.area(), h.free_area(), self.river.strip)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_larger_than_its_tile_is_cut() {
        // Ghostty never gets smaller than 360 by 200.
        let all: Size<i32, Logical> = (LARGE, LARGE).into();
        assert_eq!(room((360, 200).into(), Some((608, 152).into())), (LARGE, 152).into());
        assert_eq!(room((360, 200).into(), Some((300, 152).into())), (300, 152).into());
        assert_eq!(
            (
                room((360, 200).into(), Some((360, 200).into())),
                room((0, 0).into(), Some((10, 10).into())),
                room((360, 200).into(), None)
            ),
            (all, all, all)
        );
    }
    #[test]
    fn a_tile_that_grows_is_cut_and_a_dialog_is_not() {
        let at = |x, w, h| Rectangle::new((x, 0).into(), (w, h).into());
        let (left, right) = (at(0, 600, 800), at(610, 600, 800));
        // above or below the next tile, it is in its way
        assert!(in_the_way(left, at(0, 900, 800), &[], &[right]));
        assert!(in_the_way(left, at(0, 900, 800), &[right], &[right]));
        // a dialog over the left tile that now reaches the right one
        assert!(!in_the_way(at(100, 400, 300), at(100, 900, 700), &[left, right], &[left, right]));
        // a tile under that dialog is still a tile
        assert!(in_the_way(left, at(0, 900, 800), &[], &[right, at(100, 400, 300)]));
        // nothing is beside it
        assert!(!in_the_way(right, at(610, 900, 800), &[left], &[left]));
    }

    #[test]
    fn what_is_put_away_goes_to_the_bar() {
        let screen = Rectangle::new((1000, 0).into(), (1600, 900).into());
        let below = |top, left| Rectangle::new((1000 + left, top).into(), (1600 - left, 900 - top).into());
        // the place of the bar is unknown; the window manager gives it, at the top and at the side; a bar gives it
        assert_eq!(middle_of_strip(screen, screen, (0.0, 0.0)), (1800.0, 24.0));
        assert_eq!(middle_of_strip(screen, screen, (60.0, 0.0)), (1800.0, 30.0));
        assert_eq!(middle_of_strip(screen, screen, (0.0, 50.0)), (1025.0, 450.0));
        assert_eq!(middle_of_strip(screen, below(40, 0), (60.0, 0.0)), (1800.0, 20.0));
        assert_eq!(middle_of_strip(screen, below(0, 44), (60.0, 0.0)), (1022.0, 450.0));
    }
}
