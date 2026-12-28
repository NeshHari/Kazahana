//! Who has the keyboard: the lock, a layer surface such as a launcher, or what the window manager focused.

use super::Target;
use super::may;
use crate::Minato;
use crate::proto::layers::{
    river_layer_shell_output_v1::{self, RiverLayerShellOutputV1},
    river_layer_shell_seat_v1::{self, RiverLayerShellSeatV1},
    river_layer_shell_v1::{self, RiverLayerShellV1},
};
use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel;
use smithay::utils::SERIAL_COUNTER;
use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource, protocol::wl_surface::WlSurface,
};

impl Minato {
    /// True if another layer surface wants the keyboard now, or the one that has it no longer does.
    /// Exclusive focus is given and taken back at once: the window manager has no say in it and
    /// hears of it in the next manage sequence.
    pub fn layer_takes_keys(&mut self) -> bool {
        let now = self.layer_that_has_keys();
        if now == self.river.layer_focus {
            return false;
        }
        if [&now, &self.river.layer_focus].into_iter().flatten().any(|(_, only)| *only) {
            self.river.layer_focus = now;
            self.keyboard_again();
            self.held_for_it();
        }
        true
    }

    /// The layer surface that gets the keyboard, and whether it asked for it exclusively.
    pub(super) fn layer_that_has_keys(&self) -> Option<(WlSurface, bool)> {
        use smithay::wayland::shell::wlr_layer::{KeyboardInteractivity, Layer};
        let maps: Vec<_> = self.heads.iter().map(|h| smithay::desktop::layer_map_for_output(&h.output)).collect();
        let wants = |l: &smithay::desktop::LayerSurface| l.cached_state().keyboard_interactivity;
        let mapped = |l: &smithay::desktop::LayerSurface| l.bbox().size.w > 0;
        let exclusive = [Layer::Overlay, Layer::Top].iter().find_map(|on| {
            maps.iter().find_map(|m| {
                m.layers_on(*on)
                    .rev()
                    .find(|l| mapped(l) && wants(l) == KeyboardInteractivity::Exclusive)
                    .map(|l| l.wl_surface().clone())
            })
        });
        let old = self.river.layer_focus.clone();
        exclusive.map(|s| (s, true)).or_else(|| {
            old.filter(|(s, only)| {
                !only
                    && s.is_alive()
                    && maps
                        .iter()
                        .flat_map(|m| m.layers())
                        .any(|l| l.wl_surface() == s && mapped(l) && wants(l) != KeyboardInteractivity::None)
            })
        })
    }

    pub(super) fn give_focus(&mut self) {
        let asked = self.river.focus.take();
        if self.river.told_layer_focus == 1 && asked.is_some() && !matches!(self.river.layer_focus, Some((_, true))) {
            // the window manager took the keyboard back; it cannot take it from an exclusive surface
            self.river.layer_focus = None;
            self.river.dirty = true;
        }
        if let Some(t) = asked {
            self.river.focused = t;
        }
        self.keyboard_again();
    }

    /// The keyboard goes to the lock, else to a layer surface that wants it, else to what the window
    /// manager focused.
    pub fn keyboard_again(&mut self) {
        if self.lock.is_some() {
            let kb = self.keyboard.clone();
            let face = self.lock_focus();
            if kb.current_focus() != face {
                kb.set_focus(self, face, SERIAL_COUNTER.next_serial());
            }
            self.caret_if_none();
            return;
        }
        let layer = self.river.layer_focus.as_ref().map(|(s, _)| s.clone());
        let win = match self.river.focused {
            Target::Win(id) if layer.is_none() => Some(id),
            _ => None,
        };
        let surface = layer.or_else(|| match self.river.focused {
            Target::Win(id) => self.river.win(id).map(|w| w.top.wl_surface().clone()),
            Target::Shell(id) => self.river.shells.iter().find(|s| s.id == id).map(|s| s.surface.clone()),
            Target::None => None,
        });
        for w in &mut self.river.wins {
            let on = win == Some(w.id);
            if w.focused != on {
                w.focused = on;
                w.top.with_pending_state(|s| {
                    if on {
                        s.states.set(xdg_toplevel::State::Activated)
                    } else {
                        s.states.unset(xdg_toplevel::State::Activated)
                    }
                });
                if w.configured {
                    w.top.send_pending_configure();
                }
            }
        }
        let kb = self.keyboard.clone();
        if kb.current_focus() != surface {
            kb.set_focus(self, surface, SERIAL_COUNTER.next_serial());
        }
        self.caret_if_none();
    }

    /// Smithay reports when the focus moves to another surface, but not when it moves to none.
    fn caret_if_none(&mut self) {
        if self.keyboard.current_focus().is_none() {
            self.caret_away();
        }
    }
}
global!(RiverLayerShellV1, |q, _obj, _c| {
    q.river.layer_global = true;
});

impl Dispatch<RiverLayerShellV1, ()> for Minato {
    fn request(
        q: &mut Self,
        c: &Client,
        _: &RiverLayerShellV1,
        req: river_layer_shell_v1::Request,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        use river_layer_shell_v1::Request::*;
        match req {
            GetOutput { id, output } => {
                let n = output.data::<u32>().copied().unwrap_or(0); // no screen has 0
                let obj = init.init(id, n);
                if !may(q, c) {
                    return;
                }
                if let Some(h) = q.head_mut(n) {
                    h.river.layer = Some(obj);
                    h.river.told_area = None;
                }
                q.river.dirty = true;
            }
            GetSeat { id, .. } => {
                let obj = init.init(id, ());
                if !may(q, c) {
                    return;
                }
                q.river.layer_seat = Some(obj);
                q.river.told_layer_focus = 0;
                q.river.dirty = true;
            }
            _ => {}
        }
    }
}
impl Dispatch<RiverLayerShellOutputV1, u32> for Minato {
    fn request(
        q: &mut Self,
        c: &Client,
        _: &RiverLayerShellOutputV1,
        req: river_layer_shell_output_v1::Request,
        head: &u32,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        if let (river_layer_shell_output_v1::Request::SetDefault, true) = (req, may(q, c)) {
            q.default_head = *head;
        }
    }
}
impl Dispatch<RiverLayerShellSeatV1, ()> for Minato {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &RiverLayerShellSeatV1,
        _: river_layer_shell_seat_v1::Request,
        _: &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
    }
}
