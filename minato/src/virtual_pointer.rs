//! Virtual pointers, zwlr_virtual_pointer_manager_v1: remote desktops, programs that put the pointer
//! somewhere, and checks. Any program outside a sandbox may use one, as with
//! zwp_virtual_keyboard_manager_v1. Its events take the path of a real mouse, so the lock and the
//! window manager have the same say.

pub use self::manager::ZwlrVirtualPointerManagerV1;
use crate::Minato;
use crate::input::{BUTTONS, In};
use smithay::backend::input::AxisSource;
use smithay::output::Output;
use smithay::utils::{Logical, Rectangle};
use std::sync::Mutex;
use wayland_protocols_wlr::virtual_pointer::v1::server::{
    zwlr_virtual_pointer_manager_v1 as manager,
    zwlr_virtual_pointer_v1::{self as pointer, ZwlrVirtualPointerV1},
};
use wayland_server::protocol::wl_pointer::{self, AxisSource as Source, ButtonState};
use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource, WEnum, backend::ClientId,
};

/// User data of a virtual pointer.
#[derive(Default)]
pub struct Made {
    /// The screen it is for. If that is gone, or none was named, it is for all of them.
    on: Option<Output>,
    held: Vec<u32>,
    scroll: Scroll,
}

/// The scrolling since the last frame. The source may come after the values it belongs to.
#[derive(Default, Debug, PartialEq)]
struct Scroll {
    source: Option<AxisSource>,
    /// Horizontal and vertical.
    by: [Option<f64>; 2],
    steps: [i32; 2],
    stop: [bool; 2],
}

impl Scroll {
    fn add(&mut self, across: bool, value: f64, steps: i32) {
        let n = !across as usize;
        self.by[n] = Some(self.by[n].unwrap_or(0.0) + value);
        self.steps[n] = self.steps[n].saturating_add(steps);
    }

    /// All of it, as a mouse or a touchpad would send it.
    fn take(&mut self) -> Vec<In> {
        let Scroll { source, by, steps, stop } = std::mem::take(self);
        // a program that names no source means a wheel
        let from = source.unwrap_or(AxisSource::Wheel);
        let mut out = vec![];
        if by.iter().flatten().any(|b| *b != 0.0) {
            // a notch is 120 (axis_value120)
            let turns = steps.map(|s| s.saturating_mul(120) as f64);
            out.push(In::Scroll {
                x: by[0].filter(|b| *b != 0.0),
                y: by[1].filter(|b| *b != 0.0),
                steps: (steps != [0, 0]).then_some((turns[0], turns[1])),
                from,
                turned: false,
            });
        }
        if stop != [false; 2] && from != AxisSource::Wheel {
            let end = |n: usize| stop[n].then_some(0.0);
            out.push(In::Scroll { x: end(0), y: end(1), steps: None, from, turned: false });
        }
        out
    }
}

/// `at` of `of`, somewhere in `area`. Multiplied first, so that whole pixels stay whole.
fn across(area: Rectangle<i32, Logical>, at: (u32, u32), of: (u32, u32)) -> Option<(f64, f64)> {
    let part = |at: u32, of: u32, long: i32| (of > 0).then(|| at.min(of) as f64 * long as f64 / of as f64);
    Some((area.loc.x as f64 + part(at.0, of.0, area.size.w)?, area.loc.y as f64 + part(at.1, of.1, area.size.h)?))
}

impl GlobalDispatch<ZwlrVirtualPointerManagerV1, ()> for Minato {
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        new: New<ZwlrVirtualPointerManagerV1>,
        _: &(),
        init: &mut DataInit<'_, Self>,
    ) {
        init.init(new, ());
    }
    crate::not_for_the_boxed!(());
}
impl Dispatch<ZwlrVirtualPointerManagerV1, ()> for Minato {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &ZwlrVirtualPointerManagerV1,
        req: manager::Request,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        // There is one seat, whichever they name.
        let (id, on) = match req {
            manager::Request::CreateVirtualPointer { id, .. } => (id, None),
            manager::Request::CreateVirtualPointerWithOutput { id, output, .. } => {
                (id, output.and_then(|o| Output::from_resource(&o)))
            }
            _ => return,
        };
        init.init(id, Mutex::new(Made { on, ..Default::default() }));
    }
}

impl Dispatch<ZwlrVirtualPointerV1, Mutex<Made>> for Minato {
    fn request(
        q: &mut Self,
        _: &Client,
        obj: &ZwlrVirtualPointerV1,
        req: pointer::Request,
        made: &Mutex<Made>,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        use pointer::Request::*;
        let mut m = made.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        // True for horizontal.
        let which = |a: WEnum<wl_pointer::Axis>| match a {
            WEnum::Value(wl_pointer::Axis::HorizontalScroll) => Some(true),
            WEnum::Value(wl_pointer::Axis::VerticalScroll) => Some(false),
            _ => {
                obj.post_error(pointer::Error::InvalidAxis, "there is no such axis");
                None
            }
        };
        match req {
            Motion { dx, dy, .. } => q.input(In::Move((dx, dy), (dx, dy))),
            MotionAbsolute { x, y, x_extent, y_extent, .. } => {
                let screen = m.on.as_ref().and_then(|o| q.head_of_output(o)).map(|n| q.heads[n].area());
                let all = screen.or_else(|| q.heads.iter().map(|h| h.area()).reduce(|a, b| a.merge(b)));
                if let Some((x, y)) = all.and_then(|a| across(a, (x, y), (x_extent, y_extent))) {
                    q.input(In::MoveTo(x, y));
                }
            }
            // Keys share their count of what is held with buttons: a program must not release a key of a
            // real keyboard by calling it a button.
            Button { button, state, .. } if BUTTONS.contains(&button) => {
                let down = matches!(state, WEnum::Value(ButtonState::Pressed));
                // A second press or release is ignored.
                if down == m.held.contains(&button) {
                    return;
                }
                if down {
                    m.held.push(button);
                } else {
                    m.held.retain(|b| *b != button);
                }
                q.input(In::Button(button, down));
            }
            Axis { axis, value, .. } => {
                if let Some(across) = which(axis) {
                    m.scroll.add(across, value, 0);
                }
            }
            AxisDiscrete { axis, value, discrete, .. } => {
                if let Some(across) = which(axis) {
                    m.scroll.add(across, value, discrete);
                }
            }
            AxisStop { axis, .. } => {
                if let Some(across) = which(axis) {
                    m.scroll.stop[!across as usize] = true;
                }
            }
            AxisSource { axis_source } => match axis_source {
                WEnum::Value(Source::Wheel) => m.scroll.source = Some(self::AxisSource::Wheel),
                WEnum::Value(Source::Finger) => m.scroll.source = Some(self::AxisSource::Finger),
                WEnum::Value(Source::Continuous) => m.scroll.source = Some(self::AxisSource::Continuous),
                WEnum::Value(Source::WheelTilt) => m.scroll.source = Some(self::AxisSource::WheelTilt),
                _ => obj.post_error(pointer::Error::InvalidAxisSource, "there is no such source"),
            },
            Frame => m.scroll.take().into_iter().for_each(|i| q.input(i)),
            _ => {}
        }
    }

    /// Destroyed, or its program is gone: nobody else would release its buttons.
    fn destroyed(q: &mut Self, _: ClientId, _: &ZwlrVirtualPointerV1, made: &Mutex<Made>) {
        let held = std::mem::take(&mut made.lock().unwrap_or_else(std::sync::PoisonError::into_inner).held);
        held.into_iter().for_each(|b| q.input(In::Button(b, false)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wheel_and_fingers_scroll_as_real_ones_do() {
        // a notch as vinput says it: the source comes last
        let mut s = Scroll::default();
        s.add(false, 15.0, 1);
        s.source = Some(AxisSource::Wheel);
        let said = s.take();
        assert!(
            matches!(
                said[..],
                [In::Scroll {
                    x: None,
                    y: Some(15.0),
                    steps: Some((0.0, 120.0)),
                    from: AxisSource::Wheel,
                    turned: false
                }]
            ),
            "{said:?}"
        );
        assert!(s.take().is_empty(), "a notch counts once");
        // two and one across in one frame
        s.add(false, -15.0, -1);
        s.add(false, -15.0, -1);
        s.add(true, 15.0, 1);
        let said = s.take();
        assert!(
            matches!(said[..], [In::Scroll { x: Some(15.0), y: Some(-30.0), steps: Some((120.0, -240.0)), .. }]),
            "{said:?}"
        );
        // fingers, and how they are lifted
        s.add(false, 8.5, 0);
        s.source = Some(AxisSource::Finger);
        s.stop = [false, true];
        let said = s.take();
        assert!(
            matches!(
                said[..],
                [
                    In::Scroll { x: None, y: Some(8.5), steps: None, from: AxisSource::Finger, .. },
                    In::Scroll { x: None, y: Some(0.0), steps: None, .. }
                ]
            ),
            "{said:?}"
        );
    }

    #[test]
    fn a_place_is_a_part_of_the_screens() {
        let all = Rectangle::new((0, 0).into(), (2133, 720).into());
        assert_eq!(across(all, (1500, 300), (2133, 720)), Some((1500.0, 300.0)), "to the pixel");
        let second = Rectangle::new((1280, 0).into(), (853, 480).into());
        assert_eq!(across(second, (32, 64), (64, 64)), Some((1706.5, 480.0)));
        assert_eq!(across(second, (9, 9), (3, 3)), Some((2133.0, 480.0)), "not beyond it");
        assert_eq!(across(second, (1, 1), (0, 5)), None);
    }
}
