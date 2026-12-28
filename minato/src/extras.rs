//! Smaller protocols: idle timers and inhibitors, clipboard managers, pointer constraints, drag
//! icons, activation and the bell.

use crate::Minato;
use smithay::input::{
    Seat,
    pointer::{PointerHandle, RelativeMotionEvent},
};
use smithay::utils::{Logical, Point};
use smithay::wayland::{
    compositor::{self, SurfaceAttributes, with_states},
    idle_inhibit::{IdleInhibitHandler, IdleInhibitManagerState},
    idle_notify::{IdleNotificationUserData, IdleNotifierHandler, IdleNotifierState},
    pointer_constraints::{
        PointerConstraint, PointerConstraintsHandler, PointerConstraintsState, with_pointer_constraint,
    },
    relative_pointer::RelativePointerManagerState,
    selection::{
        data_device::ClientDndGrabHandler, ext_data_control, primary_selection::PrimarySelectionState, wlr_data_control,
    },
    xdg_activation::{XdgActivationHandler, XdgActivationState, XdgActivationToken, XdgActivationTokenData},
    xdg_system_bell::{XdgSystemBellHandler, XdgSystemBellState},
};
use std::time::{Duration, Instant};
use std::{collections::HashMap, hash::Hash};
use wayland_protocols::ext::idle_notify::v1::server::{
    ext_idle_notification_v1::ExtIdleNotificationV1, ext_idle_notifier_v1::ExtIdleNotifierV1,
};
use wayland_server::{
    Client, DataInit, DisplayHandle, GlobalDispatch, New, Resource,
    protocol::{wl_data_source::WlDataSource, wl_surface::WlSurface},
};

pub struct Extras {
    idle: IdleNotifierState<Minato>,
    /// The last use, until what was kept since then is given back, and the pictures drawn a second ago.
    used: Option<Instant>,
    drawn: u32,
    /// The surfaces that ask for the screens to stay on, and by how many inhibitors each.
    awake: HashMap<WlSurface, usize>,
    wlr_clipboard: wlr_data_control::DataControlState,
    clipboard: ext_data_control::DataControlState,
    activation: XdgActivationState,
    /// The source of the drag, and its icon with the offset from the pointer.
    source: Option<WlDataSource>,
    pub drag: Option<(WlSurface, Point<i32, Logical>)>,
}

fn shift(at: i32, by: i32) -> i32 {
    at.saturating_add(by).clamp(-(1 << 20), 1 << 20)
}

impl Extras {
    pub fn new(
        dh: &DisplayHandle,
        handle: calloop::LoopHandle<'static, Minato>,
        primary: &PrimarySelectionState,
    ) -> Self {
        // These states can be dropped at once: their globals stay.
        IdleInhibitManagerState::new::<Minato>(dh);
        RelativePointerManagerState::new::<Minato>(dh);
        PointerConstraintsState::new::<Minato>(dh);
        XdgSystemBellState::new::<Minato>(dh);
        Extras {
            idle: IdleNotifierState::new(dh, handle),
            used: Some(Instant::now()),
            drawn: 0,
            awake: HashMap::new(),
            wlr_clipboard: wlr_data_control::DataControlState::new::<Minato, _>(
                dh,
                Some(primary),
                crate::door::not_boxed,
            ),
            clipboard: ext_data_control::DataControlState::new::<Minato, _>(dh, Some(primary), crate::door::not_boxed),
            activation: XdgActivationState::new::<Minato>(dh),
            drag: None,
            source: None,
        }
    }
}

impl Minato {
    /// Somebody used a key, the pointer or a finger: restarts the idle timers.
    pub fn someone_is_there(&mut self) {
        let seat = self.seat.clone();
        self.extras.idle.notify_activity(&seat);
        self.extras.used = Some(Instant::now());
    }

    /// Asked once a second. True once in every break: for a minute nobody has used anything, and
    /// nothing was drawn since the last time. A film never gets here.
    pub fn nobody_is_there(&mut self) -> bool {
        let drawn = self.heads.iter().map(|h| h.pace.frames).sum();
        let still = std::mem::replace(&mut self.extras.drawn, drawn) == drawn;
        let since = self.extras.used.is_some_and(|u| u.elapsed() > Duration::from_secs(60));
        let now = still && since && !self.moving && !self.heads.iter().any(|h| h.pace.wanted);
        self.extras.used.take_if(|_| now).is_some()
    }

    /// An idle inhibitor counts only while its surface can be seen: not on another workspace and not
    /// behind the lock.
    pub fn see_who_is_awake(&mut self) {
        self.extras.awake.retain(|s, _| s.is_alive());
        let seen = |s: &WlSurface| {
            let mut root = s.clone();
            while let Some(p) = compositor::get_parent(&root) {
                root = p;
            }
            self.river.wins.iter().any(|w| *w.top.wl_surface() == root && w.visible() && !w.look.hidden)
                || self.head_of_layer(&root).is_some()
        };
        let awake = self.lock.is_none() && self.extras.awake.keys().any(seen);
        self.extras.idle.set_is_inhibited(awake);
    }

    /// The pointer wants to move by `by`: returns how far a pointer constraint lets it go.
    pub fn held_back(&mut self, by: Point<f64, Logical>, raw: Point<f64, Logical>) -> Option<Point<f64, Logical>> {
        let p = self.pointer.clone();
        let now = p.current_location();
        let time: Duration = self.clock.now().into();
        let hit = self.under(now).surface;
        if self.river.op.is_none() {
            p.relative_motion(
                self,
                hit.clone(),
                &RelativeMotionEvent { delta: by, delta_unaccel: raw, utime: time.as_micros() as u64 },
            );
        }
        let Some((surface, corner)) = hit else { return Some(by) };
        let (mut locked, mut kept) = (false, None);
        with_pointer_constraint(&surface, &p, |c| {
            match c.as_ref().filter(|c| c.is_active()).map(|c| (&**c, c.region().cloned())) {
                Some((PointerConstraint::Locked(_), _)) => locked = true,
                Some((PointerConstraint::Confined(_), region)) => kept = Some(region),
                None => {}
            }
        });
        if locked {
            p.frame(self);
            return None;
        }
        let Some(region) = kept else { return Some(by) };
        // Slides along an edge.
        let inside = |to: Point<f64, Logical>| {
            self.under(to).surface.is_some_and(|(s, _)| s == surface)
                && region.as_ref().is_none_or(|r| r.contains((to - corner).to_i32_floor()))
        };
        [by, (by.x, 0.0).into(), (0.0, by.y).into()].into_iter().find(|b| inside(now + *b)).or(Some((0.0, 0.0).into()))
    }

    /// Activates a pointer constraint once the pointer is over its surface.
    pub fn let_hold(&mut self) {
        let p = self.pointer.clone();
        let at = p.current_location();
        let Some((surface, corner)) = self.under(at).surface.filter(|(s, _)| p.current_focus().as_ref() == Some(s))
        else {
            return;
        };
        with_pointer_constraint(&surface, &p, |c| {
            if let Some(c) =
                c.filter(|c| !c.is_active() && c.region().is_none_or(|r| r.contains((at - corner).to_i32_floor())))
            {
                c.activate();
            }
        });
    }

    /// Whether a program has locked or confined the pointer, as games do.
    pub fn pointer_is_held(&self) -> bool {
        self.pointer
            .current_focus()
            .is_some_and(|s| with_pointer_constraint(&s, &self.pointer, |c| c.is_some_and(|c| c.is_active())))
    }

    // An icon can outlive the source, or go away while the drag continues. The seat owns
    // the grab. A drag without a source, within one client, is valid.
    pub fn tidy_drag(&mut self) {
        if self.extras.drag.as_ref().is_some_and(|(s, _)| !s.is_alive())
            || self.extras.source.as_ref().is_some_and(|s| !s.is_alive())
        {
            self.extras.drag = None;
            self.extras.source = None;
            self.redraw();
        }
    }

    /// Each commit of a drag icon can move it (wl_surface.offset).
    pub fn drag_commit(&mut self, s: &WlSurface) {
        if let Some((_, off)) = self.extras.drag.as_mut().filter(|(d, _)| d == s) {
            let by = with_states(s, |st| st.cached_state.get::<SurfaceAttributes>().current().buffer_delta.take());
            let by = by.unwrap_or_default();
            *off = (shift(off.x, by.x), shift(off.y, by.y)).into();
        }
    }
}

impl XdgSystemBellHandler for Minato {
    fn ring(&mut self, s: Option<WlSurface>) {
        if let Some(id) = s.and_then(|s| self.river.by_surface(&s).map(|w| w.id)) {
            self.river.attention(id, crate::proto::looks::minato_looks_v1::Call::Bell);
        }
    }
}
impl IdleNotifierHandler for Minato {
    fn idle_notifier_state(&mut self) -> &mut IdleNotifierState<Self> {
        &mut self.extras.idle
    }
}
/// Smithay's, but not for a sandbox: it must not learn when the user is at the computer.
impl GlobalDispatch<ExtIdleNotifierV1, ()> for Minato {
    fn bind(
        q: &mut Self,
        dh: &DisplayHandle,
        who: &Client,
        new: New<ExtIdleNotifierV1>,
        data: &(),
        init: &mut DataInit<'_, Self>,
    ) {
        <IdleNotifierState<Minato> as GlobalDispatch<ExtIdleNotifierV1, (), Minato>>::bind(q, dh, who, new, data, init)
    }
    crate::not_for_the_boxed!(());
}
wayland_server::delegate_dispatch!(Minato: [ExtIdleNotifierV1: ()] => IdleNotifierState<Minato>);
wayland_server::delegate_dispatch!(Minato: [ExtIdleNotificationV1: IdleNotificationUserData] => IdleNotifierState<Minato>);
fn one_more<K: Eq + Hash>(counts: &mut HashMap<K, usize>, of: K) {
    *counts.entry(of).or_default() += 1;
}
fn one_less<K: Eq + Hash>(counts: &mut HashMap<K, usize>, of: &K) {
    if let Some(n) = counts.get_mut(of) {
        *n -= 1;
        if *n == 0 {
            counts.remove(of);
        }
    }
}
impl IdleInhibitHandler for Minato {
    fn inhibit(&mut self, s: WlSurface) {
        one_more(&mut self.extras.awake, s);
        self.see_who_is_awake();
    }
    fn uninhibit(&mut self, s: WlSurface) {
        one_less(&mut self.extras.awake, &s);
        self.see_who_is_awake();
    }
}
impl PointerConstraintsHandler for Minato {
    fn new_constraint(&mut self, _: &WlSurface, _: &PointerHandle<Self>) {
        self.let_hold();
    }
    fn cursor_position_hint(&mut self, s: &WlSurface, p: &PointerHandle<Self>, at: Point<f64, Logical>) {
        // Where the program wants the pointer to be once it is unlocked.
        let active = with_pointer_constraint(s, p, |c| c.is_some_and(|c| c.is_active()));
        if let Some((_, corner)) = self.under(p.current_location()).surface.filter(|(o, _)| active && o == s) {
            p.set_location(corner + at);
        }
    }
}
impl wlr_data_control::DataControlHandler for Minato {
    fn data_control_state(&self) -> &wlr_data_control::DataControlState {
        &self.extras.wlr_clipboard
    }
}
impl ext_data_control::DataControlHandler for Minato {
    fn data_control_state(&self) -> &ext_data_control::DataControlState {
        &self.extras.clipboard
    }
}
impl ClientDndGrabHandler for Minato {
    fn started(&mut self, source: Option<WlDataSource>, icon: Option<WlSurface>, _: Seat<Self>) {
        self.extras.source = source;
        self.extras.drag = icon.map(|s| (s, Default::default()));
        self.redraw();
    }
    fn dropped(&mut self, _: Option<WlSurface>, _: bool, _: Seat<Self>) {
        self.extras.drag = None;
        self.extras.source = None;
        self.redraw();
    }
}
impl XdgActivationHandler for Minato {
    fn activation_state(&mut self) -> &mut XdgActivationState {
        &mut self.extras.activation
    }
    fn token_created(&mut self, _: XdgActivationToken, _: XdgActivationTokenData) -> bool {
        // Most tokens are never used.
        self.extras.activation.retain_tokens(|_, t| t.timestamp.elapsed() < Duration::from_secs(60));
        true
    }
    fn request_activation(&mut self, token: XdgActivationToken, about: XdgActivationTokenData, s: WlSurface) {
        use crate::proto::looks::minato_looks_v1::Call;
        self.extras.activation.remove_token(&token);
        self.extras.activation.retain_tokens(|_, t| t.timestamp.elapsed() < Duration::from_secs(60));
        let fresh = about.timestamp.elapsed() < Duration::from_secs(60);
        if let Some(id) = self.river.by_surface(&s).map(|w| w.id).filter(|_| fresh) {
            // What to do about it is the window manager's business.
            self.river.attention(id, if about.serial.is_some() { Call::Person } else { Call::Itself });
        }
    }
}

smithay::delegate_idle_inhibit!(Minato);
smithay::delegate_relative_pointer!(Minato);
smithay::delegate_pointer_constraints!(Minato);
smithay::delegate_data_control!(Minato);
smithay::delegate_ext_data_control!(Minato);
smithay::delegate_xdg_activation!(Minato);
smithay::delegate_xdg_system_bell!(Minato);

#[cfg(test)]
mod drag_tests {
    use super::*;

    #[test]
    fn drag_offsets_do_not_wrap() {
        assert_eq!(shift(20, -5), 15);
        assert_eq!(shift(20, i32::MAX), 1 << 20);
        assert_eq!(shift(-20, i32::MIN), -(1 << 20));
    }
}

#[test]
fn the_last_inhibitor_of_a_surface_ends_it() {
    let mut awake = HashMap::new();
    ["film", "film", "page"].into_iter().for_each(|s| one_more(&mut awake, s));
    one_less(&mut awake, &"film");
    assert_eq!(awake, HashMap::from([("film", 1), ("page", 1)]));
    one_less(&mut awake, &"film");
    // the surface may be gone before its inhibitor
    one_less(&mut awake, &"film");
    assert_eq!(awake, HashMap::from([("page", 1)]));
}
