//! The manage and render sequences, one after the other: the window manager is told what is new, says which
//! sizes it wants, hears what the windows made of that, and says where they go. What follows from its last
//! word is in places.rs.

use super::HeadRiver;
use super::nodes::{Node, Shell};
use super::places::{least, room};
use super::pointer::Op;
use super::windows::{Ask, Look, toplevel_names};
use crate::Minato;
use crate::proto::wm::{
    river_output_v1::RiverOutputV1,
    river_seat_v1::RiverSeatV1,
    river_window_manager_v1::{self, RiverWindowManagerV1},
    river_window_v1::{self, RiverWindowV1},
};
use crate::spring::{Pull, Spring};
use smithay::reexports::wayland_protocols::xdg::decoration::zv1::server::zxdg_toplevel_decoration_v1::Mode;
use smithay::utils::{Logical, Size};
use smithay::wayland::compositor;
use std::time::{Duration, Instant};
use wayland_server::{Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource, backend::ClientId};

#[derive(Debug, PartialEq, Clone, Copy)]
pub(super) enum Phase {
    Idle,
    Managing,
    Waiting(Instant),
    Rendering,
}

/// How long programs have to draw themselves in a new size before the windows move without them.
const LATE: Duration = Duration::from_millis(100);
/// The same while the next key waits: held down over slow programs, a key would go on long after it is let go.
const SOON: Duration = Duration::from_millis(16);

impl Phase {
    fn accepts(self, request: &river_window_manager_v1::Request) -> bool {
        use river_window_manager_v1::Request::*;
        match request {
            ManageFinish => self == Self::Managing,
            RenderFinish => self == Self::Rendering,
            _ => true,
        }
    }
}

/// Shut by a bound key until the window manager has acted on it. It counts rounds instead of waiting until
/// there is nothing more to tell: a program that keeps changing its title would hold up every key.
pub struct Gate {
    pub since: Instant,
    /// The current round began after the key.
    told: bool,
    /// Rounds still to wait for: the one that brings the key, and the one xmonad then asks for
    /// itself, to do what it had no time for in the first.
    rounds: u8,
}

impl Gate {
    pub(super) fn shut() -> Self {
        Gate { since: Instant::now(), told: false, rounds: 2 }
    }
    fn round_begins(&mut self) {
        self.told = true;
    }
    pub(super) fn round_ends(&mut self) {
        self.rounds -= (std::mem::take(&mut self.told) && self.rounds > 0) as u8;
    }
}

impl Minato {
    /// Runs the manage and render sequences as far as they go. Called after every round of events.
    pub fn turn(&mut self) {
        loop {
            let Some(manager) = self.river.manager.clone() else { return };
            let calm = !self.river.dirty && !self.river.dirty_sizes;
            match self.river.phase {
                Phase::Idle if self.river.gate.as_ref().is_some_and(|g| calm || g.rounds == 0) => {
                    self.river.gate = None;
                    self.swipe_answered();
                    self.release_input();
                }
                Phase::Idle if self.river.dirty => {
                    self.river.dirty = false;
                    if let Some(g) = &mut self.river.gate {
                        g.round_begins();
                    }
                    self.tell_all(&manager);
                    manager.manage_start();
                    self.river.ghosts.iter_mut().for_each(|g| g.told = true);
                    self.thinks();
                    self.river.phase = Phase::Managing;
                    return;
                }
                Phase::Idle if self.river.dirty_sizes => self.ask_places(&manager),
                Phase::Waiting(since) => {
                    // The size of a program that takes too long follows later.
                    if self.river.wins.iter().any(|w| w.waiting.is_some() && !w.late)
                        && since.elapsed() < if self.next_key_waits() { SOON } else { LATE }
                    {
                        // A window that is about to be shown can only draw its new size with a frame callback.
                        self.call_hidden(|w| w.waiting.is_some() && !w.late);
                        return;
                    }
                    self.river.wins.iter_mut().for_each(|w| w.late = w.waiting.is_some());
                    self.ask_places(&manager);
                }
                _ => return,
            }
        }
    }

    fn ask_places(&mut self, manager: &RiverWindowManagerV1) {
        self.river.dirty_sizes = false;
        for w in &mut self.river.wins {
            let Some(obj) = &w.obj else { continue };
            if w.mapped
                && w.size.w > 0
                && w.size.h > 0
                && (w.told_size != Some(w.size) || w.owes_size && w.waiting.is_none())
            {
                obj.dimensions(w.size.w, w.size.h);
                w.told_size = Some(w.size);
                w.owes_size = false;
            }
        }
        manager.render_start();
        self.river.phase = Phase::Rendering;
    }

    /// Returns early if the window manager dies halfway: `manager_gone` comes next.
    fn tell_all(&mut self, manager: &RiverWindowManagerV1) {
        let dh = self.dh.clone();
        let Some(client) = manager.client() else { return };
        let version = manager.version();
        let locked = self.lock.is_some();
        if std::mem::replace(&mut self.river.told_locked, locked) != locked {
            // What is let go on the lock would otherwise count as held afterwards.
            self.river.tell_modifiers(locked);
            if locked {
                manager.session_locked();
            } else {
                manager.session_unlocked();
            }
        }
        for h in &mut self.heads {
            let (id, place) = (h.id, h.area());
            if h.river.obj.is_none() {
                let Ok(obj) = client.create_resource::<RiverOutputV1, u32, Minato>(&dh, version, id) else { return };
                manager.output(&obj);
                let global = h.global.clone().and_then(|g| dh.backend_handle().global_name(g, client.id()));
                obj.wl_output(global.unwrap_or(0));
                h.river = HeadRiver { obj: Some(obj), ..Default::default() };
            }
            let Some(obj) = &h.river.obj else { continue };
            let was = h.river.told_place.replace(place);
            if was.map(|w| w.loc) != Some(place.loc) {
                obj.position(place.loc.x, place.loc.y);
            }
            if was.map(|w| w.size) != Some(place.size) {
                obj.dimensions(place.size.w, place.size.h);
            }
        }
        if self.river.seat.is_none() {
            let Ok(obj) = client.create_resource::<RiverSeatV1, (), Minato>(&dh, version, ()) else { return };
            manager.seat(&obj);
            obj.wl_seat(self.seat.global().and_then(|g| dh.backend_handle().global_name(g, client.id())).unwrap_or(0));
            self.river.seat = Some(obj);
        }
        for n in 0..self.river.wins.len() {
            let w = &mut self.river.wins[n];
            if !w.announced {
                continue;
            }
            let fresh = w.obj.is_none();
            if fresh {
                let Ok(obj) = client.create_resource::<RiverWindowV1, u64, Minato>(&dh, version, w.id) else { return };
                manager.window(&obj);
                if version >= 2 {
                    let pid = w.top.wl_surface().client().and_then(|c| c.get_credentials(&dh).ok()).map(|c| c.pid);
                    obj.unreliable_pid(pid.unwrap_or(0));
                }
                if version >= 4 {
                    obj.identifier(format!("{:x}-{:x}", self.start_stamp, w.id));
                }
                w.obj = Some(obj);
                w.node = None;
                w.next = Look::default();
                w.told_size = None;
                let node = Node::Win(w.id);
                if !self.river.next_order.contains(&node) {
                    self.river.next_order.push(node);
                }
            }
            let w = &mut self.river.wins[n];
            let Some(obj) = w.obj.clone() else { continue };
            let (title, app) = toplevel_names(w.top.wl_surface());
            if fresh || w.told_app.as_ref() != Some(&app) {
                obj.app_id(app.clone());
                w.told_app = Some(app);
            }
            if fresh || w.told_title.as_ref() != Some(&title) {
                obj.title(title.clone());
                w.told_title = Some(title);
            }
            let (min, max) = compositor::with_states(w.top.wl_surface(), |st| {
                let mut c = st.cached_state.get::<smithay::wayland::shell::xdg::SurfaceCachedState>();
                (c.current().min_size, c.current().max_size)
            });
            let hint = (min.w, min.h, max.w, max.h);
            if fresh && hint != (0, 0, 0, 0) || w.told_hint.is_some_and(|h| h != hint) {
                obj.dimensions_hint(min.w, min.h, max.w, max.h);
            }
            w.told_hint = Some(hint);
            if fresh || !w.told_deco {
                w.told_deco = true;
                obj.decoration_hint(match w.deco {
                    None => river_window_v1::DecorationHint::OnlySupportsCsd,
                    Some(Mode::ClientSide) => river_window_v1::DecorationHint::PrefersCsd,
                    Some(_) => river_window_v1::DecorationHint::PrefersSsd,
                });
            }
            let parent = w.top.parent();
            let told = w.told_parent;
            let parent =
                parent.and_then(|p| self.river.wins.iter().find(|w| *w.top.wl_surface() == p && w.obj.is_some()));
            if parent.map(|p| p.id) != told {
                obj.parent(parent.and_then(|p| p.obj.as_ref()));
                let id = parent.map(|p| p.id);
                self.river.wins[n].told_parent = id;
            }
            match self.river.wins[n].early.take() {
                Some(Ask::Full(on)) => {
                    obj.fullscreen_requested(on.and_then(|id| self.head(id)).and_then(|h| h.river.obj.as_ref()))
                }
                Some(Ask::Maximize(true)) => obj.maximize_requested(),
                _ => {}
            }
        }
        for h in &mut self.heads {
            let zone = h.free_area();
            if let Some(lo) = h.river.layer.as_ref().filter(|_| h.river.told_area != Some(zone)) {
                lo.non_exclusive_area(zone.loc.x, zone.loc.y, zone.size.w, zone.size.h);
                h.river.told_area = Some(zone);
            }
        }
        self.river.layer_focus = self.layer_that_has_keys();
        if let Some(ls) = &self.river.layer_seat {
            let state = match &self.river.layer_focus {
                None => 0,
                Some((_, false)) => 1,
                Some((_, true)) => 2,
            };
            if self.river.told_layer_focus != state {
                match state {
                    0 => ls.focus_none(),
                    1 => ls.focus_non_exclusive(),
                    _ => ls.focus_exclusive(),
                }
                self.river.told_layer_focus = state;
            }
        }
        let p = self.pointer.current_location().to_i32_floor::<i32>();
        if let Some(seat) = &self.river.seat
            && version >= 2
            && self.river.told_pointer != (p.x, p.y)
        {
            self.river.told_pointer = (p.x, p.y);
            seat.pointer_position(p.x, p.y);
        }
    }

    fn manage_finish(&mut self) {
        debug_assert_eq!(self.river.phase, Phase::Managing);
        let sizes: Vec<(u32, Size<i32, Logical>)> = self.heads.iter().map(|h| (h.id, h.size())).collect();
        let mut waits = false;
        for w in &mut self.river.wins {
            let full = w.full_on.and_then(|on| sizes.iter().find(|(id, _)| *id == on)).map(|(_, s)| *s);
            let asked = w.proposed.take();
            // A fullscreen window follows the size of its screen.
            let want = match full {
                Some(size) => (asked.is_some() || w.size != size).then_some(size),
                None => asked,
            };
            let Some(want) = want else {
                if w.configured {
                    w.top.send_pending_configure();
                }
                continue;
            };
            let size = (want.w > 0 && want.h > 0).then_some(want);
            w.given = if full.is_some() { None } else { size };
            w.room = room(least(w.top.wl_surface()), w.given);
            let other = w.top.with_pending_state(|s| std::mem::replace(&mut s.size, size) != size);
            w.owes_size = true;
            let serial = if w.configured { w.top.send_pending_configure() } else { Some(w.top.send_configure()) };
            w.configured = true;
            if other {
                (w.asks, w.aims) = (serial, size);
            }
            // no serial, no change, nothing to wait for
            (w.waiting, w.late) = (serial, false);
            waits |= serial.is_some() && w.mapped || !w.mapped;
        }
        if let Some(p) = self.river.warp.take() {
            self.move_pointer(p.to_f64());
        }
        if std::mem::take(&mut self.river.start_op) && self.river.op.is_none() {
            self.river.op = Some(Op {
                from: self.pointer.current_location(),
                told: (0, 0),
                done: (0.0, 0.0),
                held: self.river.over,
                off: None,
            });
            self.river.op_over = None;
            self.pointer_focus_again();
        }
        if std::mem::take(&mut self.river.end_op) && self.river.op.is_some() {
            self.river.op_over = self.river.op.take().map(|op| Op { off: Some(Instant::now()), ..op });
            self.pointer_focus_again();
        }
        self.give_focus();
        self.river.phase = if waits {
            Phase::Waiting(Instant::now())
        } else {
            Phase::Waiting(Instant::now() - Duration::from_secs(1))
        };
        if waits {
            // The frame callback of a hidden window comes with a frame, and none may be due.
            self.redraw();
            // look again when the time is up, even if nothing happens
            for limit in [SOON, LATE] {
                let _ = self.handle.insert_source(
                    calloop::timer::Timer::from_duration(limit + Duration::from_millis(1)),
                    |_, _, q: &mut Minato| {
                        q.turn();
                        calloop::timer::TimeoutAction::Drop
                    },
                );
            }
        }
    }

    /// The window manager is gone: windows stay where they are for the next one.
    fn manager_gone(&mut self) {
        self.heads.iter_mut().for_each(|h| h.river = Default::default());
        self.default_head = 0;
        let r = &mut self.river;
        r.manager = None;
        r.told_locked = false;
        r.told_mods = 0;
        r.seat = None;
        r.layer_seat = None;
        r.keys_seat = None;
        r.told_layer_focus = 0;
        r.keys.clear();
        r.buttons.clear();
        r.op = None;
        r.op_over = None;
        r.gate = None;
        r.phase = Phase::Idle;
        // The next one must not inherit what this one asked for, and has not heard where the pointer is.
        (r.focus, r.warp, r.start_op, r.end_op, r.eat_next, r.watch) = (None, None, false, false, false, 0);
        (r.over, r.told_pointer) = (None, (i32::MIN, 0));
        for w in &mut r.wins {
            w.obj = None;
            w.node = None;
            w.told_parent = None;
            w.waiting = None;
        }
        r.shells.clear();
        r.ghosts.iter_mut().for_each(|g| g.age = g.age.or(Some(0.0)));
        self.swipe = None;
        r.tug = Spring::default();
        r.order.retain(|n| !matches!(n, Node::Shell(_)));
        r.next_order.retain(|n| !matches!(n, Node::Shell(_)));
        r.dirty = true;
        self.shown_anew = true;
        self.redraw();
        self.release_input();
    }
}

global!(RiverWindowManagerV1, |q, obj, _c| {
    if q.river.manager.is_some() {
        obj.unavailable();
    } else {
        q.river.manager = Some(obj);
        q.river.dirty = true;
    }
});

impl Dispatch<RiverWindowManagerV1, ()> for Minato {
    fn request(
        q: &mut Self,
        _: &Client,
        obj: &RiverWindowManagerV1,
        req: river_window_manager_v1::Request,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        use river_window_manager_v1::Request::*;
        let ours = q.river.manager.as_ref() == Some(obj);
        if ours && !q.river.phase.accepts(&req) {
            obj.post_error(river_window_manager_v1::Error::SequenceOrder, "finish outside its sequence");
            return;
        }
        match req {
            // An unavailable or finished object has already had its last event.
            Stop if ours => {
                obj.finished();
                q.manager_gone();
            }
            GetShellSurface { id, surface } => {
                let n = q.river.id();
                let new = init.init(id, n);
                if compositor::give_role(&surface, "river_shell_surface_v1").is_err() {
                    obj.post_error(river_window_manager_v1::Error::Role, "the surface has a role already");
                    return;
                }
                if !ours {
                    return;
                }
                q.river.shells.push(Shell {
                    id: n,
                    surface,
                    obj: new,
                    node: None,
                    next_at: (0, 0).into(),
                    at: (0, 0).into(),
                    x: Spring::default(),
                    y: Spring::default(),
                    pull: Pull::default(),
                    placed: false,
                    shown: Spring::default(),
                    fades: Pull::default(),
                    last: vec![],
                    last_scale: 1.0,
                });
                q.river.next_order.push(Node::Shell(n));
            }
            ManageFinish if ours => q.manage_finish(),
            ManageDirty if ours => q.river.dirty = true,
            RenderFinish if ours => q.render_finish(),
            // what is behind a locked Minato may be an open console
            ExitSession if ours && q.lock.is_none() => q.end("the window manager asked for it"),
            _ => {}
        }
    }
    fn destroyed(q: &mut Self, _: ClientId, obj: &RiverWindowManagerV1, _: &()) {
        if q.river.manager.as_ref() == Some(obj) {
            q.manager_gone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_finish_the_sequence_that_started() {
        use river_window_manager_v1::Request::*;
        for phase in [Phase::Idle, Phase::Managing, Phase::Waiting(Instant::now()), Phase::Rendering] {
            assert_eq!(phase.accepts(&ManageFinish), phase == Phase::Managing);
            assert_eq!(phase.accepts(&RenderFinish), phase == Phase::Rendering);
            assert!(phase.accepts(&Stop));
        }
    }

    #[test]
    fn a_gate_waits_for_two_rounds_that_began_after_its_key() {
        let mut g = Gate::shut();
        g.round_ends(); // it had begun before the key
        assert_eq!(g.rounds, 2);
        for left in [1, 0, 0] {
            g.round_begins();
            g.round_ends();
            assert_eq!(g.rounds, left);
        }
    }
}
