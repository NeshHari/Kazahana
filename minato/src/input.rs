//! Input: keys, the pointer, touch and pens, from real devices or from orders written to a pipe (`orders.rs`).

mod orders;

pub use orders::listen_for_orders;

use crate::Minato;
use crate::devices::Devices;
use crate::gestures::Whose;
use crate::holding::Holding;
use crate::hyper::{CAPS, Hyper};
use crate::methods::Methods;
use crate::river::Node;
use crate::tablets::{Axes, Pens};
use crate::touch::Touches;
use crate::typing::{Hands, Key, REAL, Typed};
use calloop::{
    RegistrationToken,
    timer::{TimeoutAction, Timer},
};
use smithay::backend::input::{Axis, AxisRelativeDirection, AxisSource, ButtonState, TabletToolDescriptor};
use smithay::desktop::{
    PopupKind, PopupManager, WindowSurfaceType, layer_map_for_output, utils::under_from_surface_tree,
};
use smithay::input::pointer::{AxisFrame, ButtonEvent, MotionEvent};
use smithay::utils::{Logical, Point, SERIAL_COUNTER};
use smithay::wayland::selection::data_device::DnDGrab;
use smithay::wayland::shell::wlr_layer::Layer;
use smithay::wayland::tablet_manager::{TabletDescriptor, TabletManagerState};
use std::collections::{HashMap, HashSet};
use std::time::Duration;
use wayland_server::protocol::wl_surface::WlSurface;

#[derive(Debug)]
pub enum In {
    Key(u32, bool),
    /// The delta, and the delta without acceleration.
    Move((f64, f64), (f64, f64)),
    MoveTo(f64, f64),
    Button(u32, bool),
    /// None for an axis that did not scroll, 0 for one whose fingers were lifted (axis_stop).
    Scroll {
        x: Option<f64>,
        y: Option<f64>,
        steps: Option<(f64, f64)>,
        from: AxisSource,
        turned: bool,
    },
    /// Fingers on a touchpad.
    Swipe(Fingers),
    Pinch(Pinch),
    Rest(Rest),
    /// The keys that follow are from this keyboard.
    From(u32),
    /// The id of a virtual keyboard, and what its program did on it.
    Typed(u32, Typed),
    /// A finger on a screen.
    Touch(u32, Touch),
    TouchLost,
    Pen(Box<(TabletToolDescriptor, TabletDescriptor, Point<f64, Logical>, Axes, Pen)>),
    /// Not input: a window that opened while earlier input was still held back.
    Opened(u64),
}

#[derive(Debug, Clone)]
pub enum Fingers {
    /// The number of fingers.
    Down(u32),
    By(f64, f64, Duration),
    /// Lifted; true if the gesture was cancelled.
    Up(bool, Duration),
}

#[derive(Debug, Clone)]
pub enum Pinch {
    Down(u32),
    /// The scale counts from the start, the turn in degrees from the last event.
    By {
        x: f64,
        y: f64,
        scale: f64,
        turn: f64,
    },
    Up(bool),
}

/// Fingers resting on a touchpad: a hold gesture.
#[derive(Debug, Clone)]
pub enum Rest {
    Down(u32),
    Up(bool),
}

#[derive(Debug, Clone)]
pub enum Touch {
    Down(Point<f64, Logical>),
    By(Point<f64, Logical>),
    Up,
    Frame,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Pen {
    /// It came near, moved, or one of its axes changed.
    There,
    Tip(bool),
    Button(u32, bool),
    Away,
}

/// The input devices, and the state of what is being done with them.
pub struct Gear {
    pub devices: Devices,
    pub gesture: Whose,
    pub touches: Touches,
    pub pens: Pens,
    pub methods: Methods,
    pub hands: Hands,
    /// Keys held back for a layer surface that is about to open.
    pub holding: Option<Holding>,
    /// Keys that a program saw pressed and not released yet, modifiers left out.
    pub letters: HashSet<Key>,
    /// The names that made the keymap in use.
    pub map: Option<[String; 6]>,
    /// Set if Caps Lock is Hyper.
    pub hyper: Option<Hyper>,
    /// Every key and button that is down, and on how many devices. Virtual keyboards do not count.
    held: HashMap<u32, u32>,
    /// The time of the last report from a made-up touchpad.
    beat: Duration,
    /// When the pointer last moved, and the timer that hides it if it stays still.
    moved: Duration,
    rests: Option<RegistrationToken>,
}

/// The evdev codes of buttons. They lie between those of keys.
pub const BUTTONS: std::ops::Range<u32> = 0x100..0x160;
/// One of the desktop's own keys hides the pointer once it has been still for this long.
const RESTS: Duration = Duration::from_secs(2);

impl Gear {
    pub fn new(dh: &wayland_server::DisplayHandle) -> Self {
        Gear::offer_gestures(dh);
        TabletManagerState::new::<Minato>(dh);
        Gear {
            devices: Devices::default(),
            gesture: Whose::default(),
            touches: Touches::default(),
            pens: Pens::default(),
            methods: Methods::new(dh),
            hands: Hands::default(),
            holding: None,
            letters: HashSet::new(),
            map: None,
            hyper: None,
            held: HashMap::new(),
            beat: Duration::ZERO,
            moved: Duration::ZERO,
            rests: None,
        }
    }

    /// Whether to pass this on. Not if the same key is down on another device as well, nor a release
    /// without a press.
    fn counts(&mut self, code: u32, down: bool) -> bool {
        let n = self.held.entry(code).or_default();
        let was = *n;
        *n = if down { was + 1 } else { was.saturating_sub(1) };
        let now = *n;
        if now == 0 {
            self.held.remove(&code);
        }
        (was == 0) != (now == 0)
    }
}

#[derive(Default)]
pub struct Under {
    pub surface: Option<(WlSurface, Point<f64, Logical>)>,
    pub node: Option<Node>,
    pub layer: Option<WlSurface>,
}

impl Minato {
    /// What is at a point, going by where the windows belong, not by where the springs draw them on
    /// their way there.
    pub fn under(&self, at: Point<f64, Logical>) -> Under {
        let all = WindowSurfaceType::ALL;
        let Some(head) = self.heads.get(self.head_at(at)) else { return Under::default() };
        let corner = head.output.current_location();
        if self.lock.is_some() {
            let hit = self.lock_face(&head.output).and_then(|s| under_from_surface_tree(&s, at, corner, all));
            return Under { surface: hit.map(|(s, o)| (s, o.to_f64())), node: None, layer: None };
        }
        let map = layer_map_for_output(&head.output);
        let layers = |on: Layer| {
            map.layers_on(on).rev().find_map(|l| {
                let mut g = map.layer_geometry(l)?;
                g.loc += corner;
                let (s, off) = l.surface_under(at - g.loc.to_f64(), all)?;
                Some(Under {
                    surface: Some((s, (off + g.loc).to_f64())),
                    node: None,
                    layer: Some(l.wl_surface().clone()),
                })
            })
        };
        let window = |id: u64| {
            let w = self.river.win(id).filter(|w| w.visible() && !w.look.hidden)?;
            let g = w.goal();
            let s = w.top.wl_surface();
            for (p, off) in PopupManager::popups_for_surface(s) {
                let corner = g.loc + off - p.geometry().loc;
                if let Some((s, o)) = under_from_surface_tree(p.wl_surface(), at, corner, all) {
                    return Some(Under { surface: Some((s, o.to_f64())), node: Some(Node::Win(id)), layer: None });
                }
            }
            if g.to_f64().contains(at) {
                let inner = crate::river::window_geometry(s);
                let hit = under_from_surface_tree(s, at, g.loc - inner.loc, all);
                return Some(Under {
                    surface: hit.map(|(s, o)| (s, o.to_f64())),
                    node: Some(Node::Win(id)),
                    layer: None,
                });
            }
            let mut edge = g;
            let b = w.look.border;
            edge.loc -= (b, b).into();
            edge.size += (2 * b, 2 * b).into();
            edge.to_f64().contains(at).then_some(Under { surface: None, node: Some(Node::Win(id)), layer: None })
        };
        let full = self.river.order.iter().rev().find_map(|n| match n {
            Node::Win(id) if self.river.win(*id).is_some_and(|w| w.full_on == Some(head.id) && w.visible()) => {
                Some(*id)
            }
            _ => None,
        });
        layers(Layer::Overlay)
            .or_else(|| full.and_then(window))
            .or_else(|| layers(Layer::Top))
            .or_else(|| {
                self.river.order.iter().rev().find_map(|n| match n {
                    Node::Win(id) => window(*id),
                    Node::Shell(id) => {
                        let s = self.river.shells.iter().find(|s| s.id == *id)?;
                        let (hit, o) = under_from_surface_tree(&s.surface, at, s.at, all)?;
                        Some(Under { surface: Some((hit, o.to_f64())), node: Some(*n), layer: None })
                    }
                    Node::Ghost(_) => None,
                })
            })
            .or_else(|| layers(Layer::Bottom))
            .or_else(|| layers(Layer::Background))
            .unwrap_or_default()
    }

    pub fn input(&mut self, what: In) {
        self.someone_is_there();
        self.lock_used();
        let now = self.clock.now().into();
        self.heads.iter_mut().for_each(|h| _ = h.pace.asked.get_or_insert(now));
        if self.river.gate.is_some() && self.lets_go_of_a_letter(&what) {
            return self.take(what);
        }
        self.waiting_input.push_back(what);
        self.release_input();
    }

    /// Whether this releases a key that a program saw pressed before a bound one came. It need not wait
    /// for the window manager, and until it arrives the program repeats the letter.
    fn lets_go_of_a_letter(&self, what: &In) -> bool {
        let of = |w: &In| match w {
            In::Key(code, down) => Some(((REAL, *code), *down)),
            In::Typed(hand, Typed::Key(code, down)) => Some(((*hand, *code), *down)),
            _ => None,
        };
        let Some((key, false)) = of(what) else { return false };
        self.gear.letters.contains(&key) && !self.waiting_input.iter().any(|w| of(w).is_some_and(|(k, _)| k == key))
    }

    /// Whether another key was pressed since the bound one that the window manager is busy with.
    pub fn next_key_waits(&self) -> bool {
        self.waiting_input.iter().any(|w| matches!(w, In::Key(_, true) | In::Typed(_, Typed::Key(_, true))))
    }

    /// Passes on queued input up to the next bound key. What follows that has to wait for the window
    /// manager.
    pub fn release_input(&mut self) {
        while self.river.gate.is_none() {
            let Some(what) = self.waiting_input.pop_front() else { return };
            self.take(what);
        }
    }

    fn take(&mut self, what: In) {
        let time = self.clock.now().as_millis();
        match what {
            In::From(keyboard) => self.type_on(keyboard),
            In::Opened(id) => self.river.announce(id),
            In::Typed(hand, what) => self.typed(hand, what),
            In::Key(code, down) if self.gear.counts(code, down) => {
                self.use_hand(REAL);
                self.hyper_sees(code, down);
                self.key(REAL, code, down);
                if !down && code == CAPS {
                    self.hyper_up();
                }
            }
            In::Key(..) => {}
            In::Move(by, raw) => {
                self.pointer_is_back();
                if let Some(by) = self.held_back(by.into(), raw.into()) {
                    self.move_pointer(self.pointer.current_location() + by);
                }
            }
            In::MoveTo(x, y) => {
                self.pointer_is_back();
                self.move_pointer((x, y).into())
            }
            In::Button(button, down) if self.gear.counts(button, down) => {
                self.hyper_sees(button, down);
                if down && self.pointer_used {
                    self.pointer_is_back();
                    self.redraw();
                }
                let took = self.button_bound(button, down);
                let under = down.then(|| {
                    self.pointer_is_true();
                    self.under(self.pointer.current_location())
                });
                under.iter().for_each(|u| self.menus_away(u));
                // While a window is moved, programs get no buttons. But one that saw this button pressed
                // must see the release, or its grab keeps the pointer until the next click.
                if !took && (self.river.op.is_none() || !down && self.pointer.is_grabbed()) {
                    self.pointer_button(button, down);
                }
                // After the button itself: by then the window manager knows which one it was.
                under.iter().for_each(|u| self.pressed(u));
                if !down {
                    self.op_released();
                }
            }
            In::Button(..) => {}
            In::Scroll { x, y, steps, from, turned } => {
                self.pointer_is_true();
                let mut f = AxisFrame::new(time).source(from);
                for (axis, by, step) in
                    [(Axis::Horizontal, x, steps.map(|s| s.0)), (Axis::Vertical, y, steps.map(|s| s.1))]
                {
                    if turned {
                        f = f.relative_direction(axis, AxisRelativeDirection::Inverted);
                    }
                    match by {
                        Some(0.0) if from != AxisSource::Wheel => f = f.stop(axis),
                        Some(by) if by != 0.0 => {
                            f = f.value(axis, by);
                            if let Some(s) = step {
                                f = f.v120(axis, s as i32);
                            }
                        }
                        _ => {}
                    }
                }
                let p = self.pointer.clone();
                p.axis(self, f);
                p.frame(self);
            }
            In::Swipe(what) => self.swiping(what),
            In::Pinch(what) => self.pinching(what),
            In::Rest(what) => self.resting(what),
            In::Touch(slot, what) => self.touching(slot, what),
            In::TouchLost => self.fingers_away(),
            In::Pen(p) => {
                let (tool, tablet, at, axes, what) = *p;
                self.pen(tool, tablet, at, axes, what);
            }
        }
    }

    /// The mouse is used: shows the pointer again, where it was all along.
    pub fn pointer_is_back(&mut self) {
        (self.pointer_shown, self.pointer_used) = (true, true);
        self.gear.moved = self.clock.now().into();
        self.gear.rests.take().into_iter().for_each(|t| self.handle.remove(t));
    }

    /// A key was pressed. An unused pointer only covers what one looks at, so it is hidden: at once
    /// while typing, and after one of the desktop's own keys if it has been still for a while. Only
    /// its image goes. The surface below it keeps the pointer focus.
    pub fn key_was_used(&mut self, typed: bool) {
        if !self.pointer_shown {
            return;
        }
        let still = if typed { Duration::ZERO } else { RESTS };
        let left = (self.gear.moved + still).saturating_sub(self.clock.now().into());
        if left.is_zero() {
            self.gear.rests.take().into_iter().for_each(|t| self.handle.remove(t));
            return self.pointer_out_of_the_way();
        }
        if self.gear.rests.is_none() {
            self.gear.rests = self
                .handle
                .insert_source(Timer::from_duration(left), |_, _, q: &mut Minato| {
                    q.gear.rests = None;
                    q.pointer_out_of_the_way();
                    TimeoutAction::Drop
                })
                .ok();
        }
    }

    /// Not while it is in use: a button is down, something is dragged, a pen is near, or a game has
    /// locked it.
    fn pointer_out_of_the_way(&mut self) {
        let button = self.gear.held.keys().any(|code| BUTTONS.contains(code));
        if button
            || self.river.op.is_some()
            || self.extras.drag.is_some()
            || self.gear.pens.there()
            || self.pointer_is_held()
        {
            return;
        }
        self.pointer_shown = false;
        self.redraw();
    }

    pub fn pointer_button(&mut self, button: u32, down: bool) {
        let p = self.pointer.clone();
        let state = if down { ButtonState::Pressed } else { ButtonState::Released };
        p.button(
            self,
            &ButtonEvent { serial: SERIAL_COUNTER.next_serial(), time: self.clock.now().as_millis(), button, state },
        );
        p.frame(self);
    }

    /// A click or a touch on what is there.
    pub fn touched(&mut self, under: &Under) {
        self.menus_away(under);
        self.pressed(under);
    }

    /// A click outside an open menu closes it.
    fn menus_away(&mut self, under: &Under) {
        if !under.surface.as_ref().is_some_and(|(s, _)| self.popups.find_popup(s).is_some()) {
            self.close_popups();
        }
    }

    fn pressed(&mut self, under: &Under) {
        if self.lock.is_none() {
            self.pressed_on(under.node, under.layer.clone());
        }
    }

    /// A surface that opens or closes under a still pointer leaves the pointer focus out of date.
    /// This puts it right before a click, a scroll or a gesture.
    pub fn pointer_is_true(&mut self) {
        if self.over_another().is_some() {
            self.pointer_focus_again();
        }
    }

    /// The same after every change, but only for the programs. Nobody pointed at the window that is
    /// under the pointer now, so the window manager is not told.
    pub fn pointer_lies_still(&mut self) {
        let Some(under) = self.over_another() else { return };
        let p = self.pointer.clone();
        let time = self.clock.now().as_millis();
        p.motion(
            self,
            under.surface,
            &MotionEvent { location: p.current_location(), serial: SERIAL_COUNTER.next_serial(), time },
        );
        p.frame(self);
        self.redraw();
    }

    fn over_another(&mut self) -> Option<Under> {
        if !self.pointer_used || self.pointer.is_grabbed() || self.river.op.is_some() {
            return None;
        }
        let under = self.under(self.pointer.current_location());
        (under.surface.as_ref().map(|s| &s.0) != self.pointer.current_focus().as_ref()).then_some(under)
    }

    /// Another console has the devices now, and what is released there is not reported here.
    pub fn everything_up(&mut self) {
        // Cancels a drag first: its button was not really released, so nothing may be dropped.
        let p = self.pointer.clone();
        if p.with_grab(|_, g| g.is::<DnDGrab<Minato>>()) == Some(true) {
            p.unset_grab(self, SERIAL_COUNTER.next_serial(), self.clock.now().as_millis());
        }
        self.hyper_is_no_tap();
        for (code, times) in self.gear.held.clone() {
            let button = BUTTONS.contains(&code);
            (0..times).for_each(|_| self.input(if button { In::Button(code, false) } else { In::Key(code, false) }));
        }
        self.fingers_away();
        self.pen_away();
        self.gesture_away();
    }

    /// The lock takes over: ends every grab and gesture, and drops keys that were held back. Input that
    /// waits behind a bound key goes on with `release_input`, once nothing but the lock can get it.
    pub fn let_go(&mut self) {
        let p = self.pointer.clone();
        if p.is_grabbed() {
            p.unset_grab(self, SERIAL_COUNTER.next_serial(), self.clock.now().as_millis());
        }
        self.op_released();
        self.river.op = None;
        self.river.gate = None;
        self.held_is_dropped();
        self.gesture_away();
        self.fingers_away();
        self.pen_away();
        self.method_away();
    }

    pub fn close_popups(&mut self) {
        let parents: Vec<WlSurface> = self
            .river
            .wins
            .iter()
            .map(|w| w.top.wl_surface().clone())
            .chain(self.heads.iter().flat_map(|h| {
                layer_map_for_output(&h.output).layers().map(|l| l.wl_surface().clone()).collect::<Vec<_>>()
            }))
            .collect();
        for p in parents {
            // an input method closes its popup itself
            for (popup, _) in
                PopupManager::popups_for_surface(&p).filter(|p| matches!(p.0, PopupKind::Xdg(_))).collect::<Vec<_>>()
            {
                let _ = PopupManager::dismiss_popup(&p, &popup);
            }
        }
    }
}
