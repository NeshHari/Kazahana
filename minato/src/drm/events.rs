//! What libinput reports, turned into Minato's own `In`, and the few keys that Minato keeps for itself.

use crate::devices::Kind;
use crate::input::{Fingers, In, Pen, Pinch, Rest, Touch};
use crate::tablets::Axes;
use crate::{Minato, Screens};
use smithay::backend::{
    input::{
        AbsolutePositionEvent, Axis, AxisRelativeDirection, ButtonState, Event, GestureBeginEvent, GestureEndEvent,
        GesturePinchUpdateEvent, GestureSwipeUpdateEvent, InputEvent, KeyState, KeyboardKeyEvent, PointerAxisEvent,
        PointerButtonEvent, PointerMotionEvent, ProximityState, Switch, SwitchState, SwitchToggleEvent,
        TabletToolButtonEvent, TabletToolEvent, TabletToolProximityEvent, TabletToolTipEvent, TabletToolTipState,
        TouchEvent, TouchSlot,
    },
    libinput::LibinputInputBackend,
    session::Session,
};
use std::time::Duration;

pub(super) fn took(q: &mut Minato, event: InputEvent<LibinputInputBackend>) {
    // Events carry their own time, which is earlier than the time Minato reads them.
    let when = Duration::from_micros;
    match event {
        InputEvent::DeviceAdded { device } => q.device_came(device),
        InputEvent::DeviceRemoved { device } => q.device_went(|_, d| d == Some(&device)),
        InputEvent::Keyboard { event } => {
            let (code, down) = (event.key_code().raw() - 8, event.state() == KeyState::Pressed);
            if !for_us(q, code, down) {
                q.keyboard_used(&event.device());
                q.input(In::Key(code, down));
            }
        }
        InputEvent::PointerMotion { event } => {
            let by = event.delta();
            let raw = event.delta_unaccel();
            q.input(In::Move((by.x, by.y), (raw.x, raw.y)));
        }
        InputEvent::PointerMotionAbsolute { event } => {
            if let Some(at) =
                q.place_on(Some(&event.device()), Kind::Mouse, (event.x_transformed(1), event.y_transformed(1)))
            {
                q.input(In::MoveTo(at.x, at.y));
            }
        }
        InputEvent::PointerButton { event } => {
            q.input(In::Button(event.button_code(), event.state() == ButtonState::Pressed))
        }
        InputEvent::PointerAxis { event } => {
            let more = q.gear.devices.scroll_factor(&event.device());
            let steps = |a| event.amount_v120(a).map(|s| s * more);
            let far = |a| event.amount(a).map(|s| s * more).or_else(|| steps(a).map(|s| s * 15.0 / 120.0));
            let wheel = steps(Axis::Horizontal)
                .or(steps(Axis::Vertical))
                .map(|_| (steps(Axis::Horizontal).unwrap_or(0.0), steps(Axis::Vertical).unwrap_or(0.0)));
            let turned = event.relative_direction(Axis::Vertical) == AxisRelativeDirection::Inverted;
            q.input(In::Scroll {
                x: far(Axis::Horizontal),
                y: far(Axis::Vertical),
                steps: wheel,
                from: event.source(),
                turned,
            });
        }
        InputEvent::GestureSwipeBegin { event } => q.input(In::Swipe(Fingers::Down(event.fingers()))),
        InputEvent::GestureSwipeUpdate { event } => {
            q.input(In::Swipe(Fingers::By(event.delta_x(), event.delta_y(), when(event.time()))))
        }
        InputEvent::GestureSwipeEnd { event } => q.input(In::Swipe(Fingers::Up(event.cancelled(), when(event.time())))),
        InputEvent::GesturePinchBegin { event } => q.input(In::Pinch(Pinch::Down(event.fingers()))),
        InputEvent::GesturePinchUpdate { event } => q.input(In::Pinch(Pinch::By {
            x: event.delta_x(),
            y: event.delta_y(),
            scale: event.scale(),
            turn: event.rotation(),
        })),
        InputEvent::GesturePinchEnd { event } => q.input(In::Pinch(Pinch::Up(event.cancelled()))),
        InputEvent::GestureHoldBegin { event } => q.input(In::Rest(Rest::Down(event.fingers()))),
        InputEvent::GestureHoldEnd { event } => q.input(In::Rest(Rest::Up(event.cancelled()))),
        InputEvent::TouchDown { event } => {
            if let Some(at) =
                q.place_on(Some(&event.device()), Kind::Touch, (event.x_transformed(1), event.y_transformed(1)))
            {
                q.input(In::Touch(finger(event.slot()), Touch::Down(at)));
            }
        }
        InputEvent::TouchMotion { event } => {
            if let Some(at) =
                q.place_on(Some(&event.device()), Kind::Touch, (event.x_transformed(1), event.y_transformed(1)))
            {
                q.input(In::Touch(finger(event.slot()), Touch::By(at)));
            }
        }
        InputEvent::TouchUp { event } => q.input(In::Touch(finger(event.slot()), Touch::Up)),
        InputEvent::TouchFrame { .. } => q.input(In::Touch(0, Touch::Frame)),
        InputEvent::TouchCancel { .. } => q.input(In::TouchLost),
        InputEvent::TabletToolProximity { event } => {
            let what = if event.state() == ProximityState::In { Pen::There } else { Pen::Away };
            pen(q, &event, what);
        }
        InputEvent::TabletToolAxis { event } => pen(q, &event, Pen::There),
        InputEvent::TabletToolTip { event } => {
            pen(q, &event, Pen::Tip(TabletToolTipEvent::tip_state(&event) == TabletToolTipState::Down))
        }
        InputEvent::TabletToolButton { event } => pen(
            q,
            &event,
            Pen::Button(event.button(), TabletToolButtonEvent::button_state(&event) == ButtonState::Pressed),
        ),
        InputEvent::SwitchToggle { event } if SwitchToggleEvent::switch(&event) == Some(Switch::Lid) => {
            q.lid_moves(SwitchToggleEvent::state(&event) == SwitchState::On)
        }
        _ => {}
    }
}

/// A touch screen for one finger sends no slot number.
fn finger(slot: TouchSlot) -> u32 {
    i32::from(slot).max(0) as u32
}

fn pen<E: TabletToolEvent<LibinputInputBackend> + Event<LibinputInputBackend>>(q: &mut Minato, e: &E, what: Pen) {
    let device = e.device();
    let Some(at) = q.place_on(Some(&device), Kind::Tablet, (e.x_transformed(1), e.y_transformed(1))) else { return };
    let axes = Axes {
        pressure: e.pressure_has_changed().then(|| e.pressure()),
        distance: e.distance_has_changed().then(|| e.distance()),
        tilt: (e.tilt_x_has_changed() || e.tilt_y_has_changed()).then(|| (e.tilt_x(), e.tilt_y())),
        turn: e.rotation_has_changed().then(|| e.rotation()),
        slider: e.slider_has_changed().then(|| e.slider_position()),
        wheel: e.wheel_has_changed().then(|| (e.wheel_delta(), e.wheel_delta_discrete())),
    };
    q.input(In::Pen(Box::new((e.tool(), crate::devices::about_tablet(&device), at, axes, what))));
}

/// Keys that Minato handles itself, whatever the window manager binds: Ctrl+Alt+F1 to F12
/// switch the console, and Ctrl+Alt+Backspace ends Minato.
fn for_us(q: &mut Minato, code: u32, down: bool) -> bool {
    let locked = q.lock.is_some();
    let Screens::Drm(d) = &mut q.screens else { return false };
    match code {
        29 | 97 => d.held.0 = down,
        56 | 100 => d.held.1 = down,
        _ if !down || d.held != (true, true) => {}
        // not from a locked screen: there may be a logged-in console behind Minato
        14 if locked => {}
        14 => {
            q.end("ctrl+alt+backspace");
            return true;
        }
        59..=68 | 87 | 88 => {
            let console = if code >= 87 { code - 76 } else { code - 58 };
            let _ = d.session.change_vt(console as i32);
            return true;
        }
        _ => {}
    }
    false
}
