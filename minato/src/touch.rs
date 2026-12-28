//! Touch screens. A finger belongs to the surface it came down on until it is lifted, wherever it
//! goes. To the window manager touching a window is the same as clicking on it. The pointer is
//! hidden meanwhile and stays where it was.

use crate::Minato;
use crate::input::Touch;
use smithay::backend::input::TouchSlot;
use smithay::input::pointer::CursorImageStatus;
use smithay::input::touch::{
    DownEvent, GrabStartData, MotionEvent, OrientationEvent, ShapeEvent, TouchGrab, TouchInnerHandle, UpEvent,
};
use smithay::utils::{Logical, Point, SERIAL_COUNTER, Serial};
use wayland_server::protocol::wl_surface::WlSurface;

type At = Point<f64, Logical>;

#[derive(Default)]
pub struct Touches {
    /// The fingers that are down, the first one first.
    down: Vec<(TouchSlot, At)>,
    /// The pointer's image, kept while the first finger drags something or moves a window.
    leads: Option<CursorImageStatus>,
    /// Where a finger last came down.
    last: At,
}

impl Minato {
    pub fn touching(&mut self, slot: u32, what: Touch) {
        let Some(touch) = self.seat.get_touch() else { return };
        let (time, serial) = (self.clock.now().as_millis(), SERIAL_COUNTER.next_serial());
        let slot = TouchSlot::from(Some(slot));
        let which = self.gear.touches.down.iter().position(|d| d.0 == slot);
        match what {
            Touch::Down(..) if which.is_some() => {}
            Touch::Down(at) => {
                self.pointer_shown = false;
                self.redraw();
                self.gear.touches.down.push((slot, at));
                self.gear.touches.last = at;
                if self.river.op.is_some() {
                    return;
                }
                let under = self.under(at);
                self.touched(&under);
                touch.down(self, under.surface, &DownEvent { slot, location: at, serial, time });
                // Smithay's own grab would send every finger to the first one's surface.
                if let Some(start) = touch.grab_start_data().filter(|_| self.gear.touches.down.len() == 1) {
                    touch.set_grab(self, Each { start, fingers: 1 }, serial);
                }
            }
            Touch::By(at) => {
                let Some(n) = which else { return };
                self.gear.touches.down[n].1 = at;
                if n == 0 && (self.river.op.is_some() || self.extras.drag.is_some()) {
                    self.finger_leads();
                }
                if self.river.op.is_some() {
                    if n == 0 {
                        self.op_moved(at);
                    }
                    return;
                }
                let over = self.under(at).surface;
                touch.motion(self, over, &MotionEvent { slot, location: at, time });
            }
            Touch::Up => {
                let Some(n) = which else { return };
                self.gear.touches.down.remove(n);
                if n == 0 {
                    self.op_released();
                }
                touch.up(self, &UpEvent { slot, serial, time });
                if n == 0 {
                    self.finger_led();
                }
            }
            Touch::Frame => touch.frame(self),
        }
    }

    /// The first finger moves a window or drags something: the pointer goes along with it, since
    /// both follow the pointer.
    pub fn finger_leads(&mut self) {
        let Some((_, at)) = self.gear.touches.down.first().copied().filter(|_| !self.pointer.is_grabbed()) else {
            return;
        };
        self.pointer.set_location(at);
        if self.gear.touches.leads.is_none() {
            self.gear.touches.leads = Some(std::mem::replace(&mut self.cursor, CursorImageStatus::Hidden));
        }
        (self.pointer_shown, self.pointer_used) = (true, true);
        self.redraw();
    }

    pub fn say_touched(&self) {
        let at = self.gear.touches.last;
        println!("touched {} {}", at.x.round(), at.y.round());
    }

    fn finger_led(&mut self) {
        if let Some(cursor) = self.gear.touches.leads.take() {
            (self.cursor, self.pointer_shown) = (cursor, false);
            self.redraw();
        }
    }

    /// Cancels every touch.
    pub fn fingers_away(&mut self) {
        let down = std::mem::take(&mut self.gear.touches.down);
        self.finger_led();
        let Some(touch) = self.seat.get_touch().filter(|_| !down.is_empty()) else { return };
        let time = self.clock.now().as_millis();
        for (slot, location) in down {
            // Smithay cancels only the ones that moved since the last frame
            touch.motion(self, None, &MotionEvent { slot, location, time });
        }
        touch.cancel(self);
        touch.unset_grab(self);
    }
}

/// Keeps every finger on the surface it came down on.
struct Each {
    start: GrabStartData<Minato>,
    fingers: usize,
}

type Hand<'a, 'b> = &'a mut TouchInnerHandle<'b, Minato>;
type Focus = Option<(WlSurface, At)>;

impl TouchGrab<Minato> for Each {
    fn down(&mut self, q: &mut Minato, h: Hand, focus: Focus, e: &DownEvent, seq: Serial) {
        self.fingers += 1;
        h.down(q, focus, e, seq);
    }
    fn up(&mut self, q: &mut Minato, h: Hand, e: &UpEvent, seq: Serial) {
        h.up(q, e, seq);
        self.fingers = self.fingers.saturating_sub(1);
        if self.fingers == 0 {
            h.unset_grab(self, q);
        }
    }
    fn motion(&mut self, q: &mut Minato, h: Hand, focus: Focus, e: &MotionEvent, seq: Serial) {
        h.motion(q, focus, e, seq);
    }
    fn frame(&mut self, q: &mut Minato, h: Hand, seq: Serial) {
        h.frame(q, seq);
    }
    fn cancel(&mut self, q: &mut Minato, h: Hand, seq: Serial) {
        h.cancel(q, seq);
        h.unset_grab(self, q);
    }
    fn shape(&mut self, q: &mut Minato, h: Hand, e: &ShapeEvent, seq: Serial) {
        h.shape(q, e, seq);
    }
    fn orientation(&mut self, q: &mut Minato, h: Hand, e: &OrientationEvent, seq: Serial) {
        h.orientation(q, e, seq);
    }
    fn start_data(&self) -> &GrabStartData<Minato> {
        &self.start
    }
    fn unset(&mut self, _: &mut Minato) {}
}
