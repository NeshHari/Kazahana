//! The mouse, as the window manager hears of it: what it is over, what was clicked, and dragging a window. Also the
//! requests of river_seat_v1, which ask for the focus, the pointer's place and shape, and a drag.

use super::Target;
use super::bindings::ButtonBind;
use super::nodes::Node;
use super::units::spot;
use crate::Minato;
use crate::proto::wm::river_seat_v1::{self, RiverSeatV1};
use smithay::input::pointer::MotionEvent;
use smithay::utils::{Logical, Point, SERIAL_COUNTER};
use std::time::{Duration, Instant};
use wayland_server::{Client, DataInit, Dispatch, DisplayHandle, Resource, protocol::wl_surface::WlSurface};

pub struct Op {
    pub from: Point<f64, Logical>,
    pub(super) told: (i32, i32),
    /// How much of `told` the window has followed. The window manager may be a few steps behind.
    pub(super) done: (f64, f64),
    /// The window under the pointer when the drag began.
    pub(super) held: Option<u64>,
    /// When the button was let go. From then on the window may also move by itself.
    pub(super) off: Option<Instant>,
}

/// How long after a drag the window manager's answers to its last steps may still arrive.
pub(super) const LAST_STEPS: Duration = Duration::from_millis(300);

impl Op {
    /// Whether a move and resize by `way` (x, y, width, height) belongs to the drag, and so happens
    /// without a spring. If it does, it counts as done. `id` is None for a bar.
    pub(super) fn takes(&mut self, id: Option<u64>, way: &[f64; 4]) -> bool {
        let left = (self.told.0 as f64 - self.done.0, self.told.1 as f64 - self.done.1);
        let near = |way: f64, left: f64| way.abs() <= left.abs() + 1.0;
        let near = near(way[0], left.0) && near(way[2], left.0) && near(way[1], left.1) && near(way[3], left.1);
        let (Some(held), Some(id)) = (self.held, id) else { return near };
        let takes = held == id && (near || self.off.is_none());
        if takes {
            // when the left or top edge is dragged, the size changes by the opposite of the pointer's movement
            let most = |place: f64, size: f64| if place != 0.0 { place } else { size };
            self.done.0 += most(way[0], way[2]);
            self.done.1 += most(way[1], way[3]);
        }
        takes
    }
}

impl Minato {
    pub fn op_moved(&mut self, at: Point<f64, Logical>) {
        let Some(op) = &mut self.river.op else { return };
        let d = ((at.x - op.from.x).round() as i32, (at.y - op.from.y).round() as i32);
        if d != op.told {
            op.told = d;
            if let Some(s) = &self.river.seat {
                s.op_delta(d.0, d.1);
                self.river.dirty = true;
            }
        }
    }

    pub fn op_released(&mut self) {
        if self.river.op.is_some()
            && let Some(s) = &self.river.seat
        {
            s.op_release();
            self.river.dirty = true;
        }
    }

    pub fn pointer_over(&mut self, id: Option<u64>) {
        if self.river.over == id {
            return;
        }
        let Some(seat) = self.river.seat.clone() else { return };
        if self.river.over.take().is_some() {
            seat.pointer_leave();
        }
        if let Some(obj) = id.and_then(|i| self.river.win(i)).and_then(|w| w.obj.clone()) {
            seat.pointer_enter(&obj);
            self.river.over = id;
        }
        self.river.dirty = true;
    }

    pub fn pressed_on(&mut self, node: Option<Node>, layer: Option<WlSurface>) {
        let Some(seat) = self.river.seat.clone() else { return };
        match node {
            Some(Node::Win(id)) => {
                if let Some(obj) = self.river.win(id).and_then(|w| w.obj.as_ref()) {
                    seat.window_interaction(obj);
                    self.river.dirty = true;
                }
            }
            Some(Node::Shell(id)) => {
                if let Some(s) = self.river.shells.iter().find(|s| s.id == id) {
                    seat.shell_surface_interaction(&s.obj);
                    self.river.dirty = true;
                }
            }
            _ => {}
        }
        if let Some(s) = layer
            && self.river.layer_focus.is_none()
        {
            self.river.layer_focus = Some((s, false));
            self.river.dirty = true;
        }
    }

    pub fn move_pointer(&mut self, to: Point<f64, Logical>) {
        let Some(a) = self.heads.get(self.head_at(to)).map(|h| h.area().to_f64()) else { return };
        let to: Point<f64, Logical> =
            (to.x.clamp(a.loc.x, a.loc.x + a.size.w - 1.0), to.y.clamp(a.loc.y, a.loc.y + a.size.h - 1.0)).into();
        let under = if self.pointer_used { self.under(to) } else { Default::default() };
        let time = self.clock.now().as_millis();
        let p = self.pointer.clone();
        let focus = if self.river.op.is_some() { None } else { under.surface };
        p.motion(self, focus, &MotionEvent { location: to, serial: SERIAL_COUNTER.next_serial(), time });
        p.frame(self);
        if self.river.op.is_none() {
            let over = match under.node {
                Some(Node::Win(id)) => Some(id),
                _ => None,
            };
            self.pointer_over(over);
        }
        self.op_moved(to);
        self.let_hold();
        self.redraw();
    }

    pub fn pointer_focus_again(&mut self) {
        self.move_pointer(self.pointer.current_location());
    }
}

impl Dispatch<RiverSeatV1, ()> for Minato {
    fn request(
        q: &mut Self,
        _: &Client,
        _: &RiverSeatV1,
        req: river_seat_v1::Request,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        use river_seat_v1::Request::*;
        match req {
            FocusWindow { window } => q.river.focus = window.data::<u64>().map(|id| Target::Win(*id)),
            FocusShellSurface { shell_surface } => {
                q.river.focus = shell_surface.data::<u64>().map(|id| Target::Shell(*id))
            }
            ClearFocus => q.river.focus = Some(Target::None),
            OpStartPointer => q.river.start_op = true,
            OpEnd => q.river.end_op = true,
            SetXcursorTheme { name, size } => {
                // Show the new pointer, even if the key that changed it had just hidden the old one.
                if q.arrows.set_theme(name, size) && q.pointer_used {
                    q.pointer_is_back();
                }
                q.redraw();
            }
            PointerWarp { x, y } => q.river.warp = Some(spot(x, y)),
            GetPointerBinding { id, button, modifiers } => {
                let obj = init.init(id, ());
                let mods = modifiers.into_result().ok().map_or(0, |m: river_seat_v1::Modifiers| m.bits());
                q.river.buttons.push(ButtonBind { obj, button, mods, on: false, down: false });
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hand_takes_what_it_holds() {
        let hand =
            |off: Option<Instant>| Op { from: (0.0, 0.0).into(), told: (12, -3), done: (0.0, 0.0), held: Some(7), off };
        let let_go = Some(Instant::now());
        assert!(hand(None).takes(Some(7), &[12.0, -3.0, 0.0, 0.0]));
        assert!(!hand(None).takes(Some(8), &[12.0, -3.0, 0.0, 0.0]));
        // a corner that is grabbed first jumps a little further, to the pointer
        assert!(hand(None).takes(Some(7), &[0.0, 0.0, 90.0, 40.0]));
        // dropped at the edge of the screen, it moves into its place by itself
        assert!(!hand(let_go).takes(Some(7), &[-400.0, 0.0, 200.0, 0.0]));
        // late steps still belong to the drag, but only until it is caught up
        let mut late = hand(let_go);
        assert!(late.takes(Some(7), &[8.0, -3.0, 0.0, 0.0]) && late.takes(Some(7), &[4.0, 0.0, 0.0, 0.0]));
        assert!(!late.takes(Some(7), &[4.0, 0.0, 0.0, 0.0]));
    }
}
