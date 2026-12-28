//! Gestures on a touchpad. Three fingers up or down are Minato's (swipe.rs), and a gesture that begins
//! while a window is being moved is ignored. Everything else goes to the program under the pointer:
//! pinches, holds, swipes with another number of fingers, and three fingers sideways, once it is clear
//! that they go there. Whoever gets the beginning of a gesture gets all of it.

use crate::Minato;
use crate::input::{Fingers, Gear, Pinch, Rest};
use smithay::input::pointer::{
    GestureHoldBeginEvent, GestureHoldEndEvent, GesturePinchBeginEvent, GesturePinchEndEvent, GesturePinchUpdateEvent,
    GestureSwipeBeginEvent, GestureSwipeEndEvent, GestureSwipeUpdateEvent,
};
use smithay::utils::SERIAL_COUNTER;
use smithay::wayland::pointer_gestures::PointerGesturesState;

#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub enum Whose {
    #[default]
    Nobodys,
    Minatos,
    Programs,
}

impl Minato {
    /// Whether a gesture that begins now goes to a program. If so, it is the one under the pointer
    /// now, even if windows have moved since the pointer did.
    fn begins(&mut self) -> bool {
        self.pointer_is_true();
        self.gear.gesture = if self.river.op.is_none() { Whose::Programs } else { Whose::Nobodys };
        self.river.op.is_none()
    }

    pub fn swiping(&mut self, what: Fingers) {
        let (time, serial) = (self.clock.now().as_millis(), SERIAL_COUNTER.next_serial());
        let p = self.pointer.clone();
        match (what, self.gear.gesture) {
            // At the lock there is no workspace to go to, so there it is a gesture like any other.
            (Fingers::Down(3), _) if self.lock.is_none() => {
                self.gear.gesture = Whose::Minatos;
                self.swipe_began();
            }
            (Fingers::Down(fingers), _) => {
                if self.begins() {
                    p.gesture_swipe_begin(self, &GestureSwipeBeginEvent { serial, time, fingers });
                }
            }
            (Fingers::By(x, y, at), Whose::Minatos) => {
                if let Some(so_far) = self.swiped(x, y, at)
                    && self.begins()
                {
                    p.gesture_swipe_begin(self, &GestureSwipeBeginEvent { serial, time, fingers: 3 });
                    p.gesture_swipe_update(self, &GestureSwipeUpdateEvent { time, delta: so_far.into() });
                }
            }
            (Fingers::By(x, y, _), Whose::Programs) => {
                p.gesture_swipe_update(self, &GestureSwipeUpdateEvent { time, delta: (x, y).into() })
            }
            (Fingers::Up(cancelled, at), whose) => {
                self.gear.gesture = Whose::Nobodys;
                match whose {
                    Whose::Minatos => self.swipe_over(cancelled, at),
                    Whose::Programs => p.gesture_swipe_end(self, &GestureSwipeEndEvent { serial, time, cancelled }),
                    Whose::Nobodys => {}
                }
            }
            (Fingers::By(..), Whose::Nobodys) => {}
        }
    }

    pub fn pinching(&mut self, what: Pinch) {
        let (time, serial) = (self.clock.now().as_millis(), SERIAL_COUNTER.next_serial());
        let p = self.pointer.clone();
        match what {
            Pinch::Down(fingers) => {
                if self.begins() {
                    p.gesture_pinch_begin(self, &GesturePinchBeginEvent { serial, time, fingers });
                }
            }
            Pinch::By { x, y, scale, turn } if self.gear.gesture == Whose::Programs => {
                p.gesture_pinch_update(
                    self,
                    &GesturePinchUpdateEvent { time, delta: (x, y).into(), scale, rotation: turn },
                );
            }
            Pinch::By { .. } => {}
            Pinch::Up(cancelled) => {
                if std::mem::take(&mut self.gear.gesture) == Whose::Programs {
                    p.gesture_pinch_end(self, &GesturePinchEndEvent { serial, time, cancelled });
                }
            }
        }
    }

    pub fn resting(&mut self, what: Rest) {
        let (time, serial) = (self.clock.now().as_millis(), SERIAL_COUNTER.next_serial());
        let p = self.pointer.clone();
        match what {
            Rest::Down(fingers) => {
                if self.begins() {
                    p.gesture_hold_begin(self, &GestureHoldBeginEvent { serial, time, fingers });
                }
            }
            Rest::Up(cancelled) => {
                if std::mem::take(&mut self.gear.gesture) == Whose::Programs {
                    p.gesture_hold_end(self, &GestureHoldEndEvent { serial, time, cancelled });
                }
            }
        }
    }

    /// Cancels the gesture. What the fingers still do is ignored.
    pub fn gesture_away(&mut self) {
        self.swipe = None;
        if std::mem::take(&mut self.gear.gesture) != Whose::Programs {
            return;
        }
        // Smithay sends only the end of the one that was going on.
        let (time, serial, cancelled) = (self.clock.now().as_millis(), SERIAL_COUNTER.next_serial(), true);
        let p = self.pointer.clone();
        p.gesture_swipe_end(self, &GestureSwipeEndEvent { serial, time, cancelled });
        p.gesture_pinch_end(self, &GesturePinchEndEvent { serial, time, cancelled });
        p.gesture_hold_end(self, &GestureHoldEndEvent { serial, time, cancelled });
    }
}

impl Gear {
    pub fn offer_gestures(dh: &wayland_server::DisplayHandle) {
        PointerGesturesState::new::<Minato>(dh);
    }
}

smithay::delegate_pointer_gestures!(Minato);
