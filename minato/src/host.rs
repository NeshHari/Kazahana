//! The Wayland client side of the window backend (window.rs): turns the host's events into `Said`.
//! Only what must be answered at once is answered here; window.rs acts on the rest.

use smithay::backend::input::AxisSource;
use std::os::fd::OwnedFd;
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, WEnum, event_created_child,
    globals::GlobalListContents,
    protocol::{
        wl_buffer::{self, WlBuffer},
        wl_callback::{self, WlCallback},
        wl_compositor::{self, WlCompositor},
        wl_keyboard::{self, WlKeyboard},
        wl_output::{self, WlOutput},
        wl_pointer::{self, WlPointer},
        wl_registry::{self, WlRegistry},
        wl_seat::{self, WlSeat},
        wl_shm::{self, WlShm},
        wl_shm_pool::{self, WlShmPool},
        wl_surface::{self, WlSurface},
        wl_touch::{self, WlTouch},
    },
};
use wayland_protocols::{
    wp::{
        fractional_scale::v1::client::{
            wp_fractional_scale_manager_v1::{self, WpFractionalScaleManagerV1},
            wp_fractional_scale_v1::{self, WpFractionalScaleV1},
        },
        linux_dmabuf::zv1::client::{
            zwp_linux_buffer_params_v1::{self, ZwpLinuxBufferParamsV1},
            zwp_linux_dmabuf_feedback_v1::{self, ZwpLinuxDmabufFeedbackV1},
            zwp_linux_dmabuf_v1::{self, ZwpLinuxDmabufV1},
        },
        viewporter::client::{
            wp_viewport::{self, WpViewport},
            wp_viewporter::{self, WpViewporter},
        },
    },
    xdg::{
        decoration::zv1::client::{
            zxdg_decoration_manager_v1::{self, ZxdgDecorationManagerV1},
            zxdg_toplevel_decoration_v1::{self, ZxdgToplevelDecorationV1},
        },
        shell::client::{
            xdg_surface::{self, XdgSurface},
            xdg_toplevel::{self, XdgToplevel},
            xdg_wm_base::{self, XdgWmBase},
        },
    },
};

/// Positions are relative to the window, in the host's logical units.
#[derive(Debug)]
pub enum Said {
    /// Someone closed the window.
    Close,
    /// The frame callback: a good moment to draw the next frame.
    Beat,
    /// The host has released this buffer.
    Free(u64),
    /// Keyboard enter, with the keys that are down.
    Keys(Vec<u32>),
    KeysAway,
    Key(u32, bool),
    /// Caps Lock and Num Lock.
    Locks(bool, bool),
    At(f64, f64),
    PointerAway,
    Button(u32, bool),
    Wheel(Wheel),
    /// The host's seat has gained or lost a touch screen.
    Glass(bool),
    Finger(u32, f64, f64, bool),
    FingerUp(u32),
    Fingers,
    FingersLost,
}

/// The axis events of one wl_pointer.frame.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Wheel {
    /// Horizontal and vertical. 0 for axis_stop, when the fingers were lifted.
    pub by: [Option<f64>; 2],
    /// In 1/120 of a wheel notch.
    pub steps: Option<[f64; 2]>,
    pub from: Option<AxisSource>,
    pub turned: bool,
}

impl Wheel {
    fn moved(&mut self, axis: usize, by: f64) {
        *self.by[axis].get_or_insert(0.0) += by;
    }
    fn stepped(&mut self, axis: usize, by: f64) {
        self.steps.get_or_insert_default()[axis] += by;
    }
    pub fn source(&self) -> AxisSource {
        // an old host does not send the source, but only wheels have notches
        self.from.unwrap_or(if self.steps.is_some() { AxisSource::Wheel } else { AxisSource::Continuous })
    }
}

/// An output of the host.
pub struct Around {
    name: u32,
    output: WlOutput,
    /// In mHz.
    refresh: i32,
    scale: i32,
    /// The window is on it.
    on: bool,
}

/// The host's dmabuf feedback: its device and the formats it accepts.
#[derive(Default)]
pub struct Offer {
    pub device: Option<u64>,
    pub table: Option<(OwnedFd, u32)>,
    /// Indices into the format table.
    pub places: Vec<u16>,
}

#[derive(Default)]
pub struct Ear {
    pub said: Vec<Said>,
    /// The size from the last toplevel configure; 0 where the host leaves it to us.
    pub size: (i32, i32),
    /// The serial of the last configure, until it is acknowledged.
    pub asked: Option<u32>,
    /// In 1/120, if the host has wp_fractional_scale.
    pub fine_scale: Option<u32>,
    pub scale: Option<i32>,
    pub around: Vec<Around>,
    pub offer: Offer,
    /// The result of the trial dmabuf: the buffer, or `Some(None)` if the host refused it.
    pub tried: Option<Option<WlBuffer>>,
    keyboard: Option<WlKeyboard>,
    /// The next modifiers event is the first since keyboard enter.
    locks: bool,
    pointer: Option<WlPointer>,
    wheel: Wheel,
    touch: Option<WlTouch>,
}

impl Ear {
    pub fn host_scale(&self) -> i32 {
        self.scale.or_else(|| self.around.iter().filter(|a| a.on).map(|a| a.scale).max()).unwrap_or(1).max(1)
    }
    /// The refresh rate in mHz of the output the window is on; the highest, if it is on several.
    pub fn refresh(&self) -> i32 {
        let on = self.around.iter().filter(|a| a.on).map(|a| a.refresh).max();
        let only = if let [a] = &self.around[..] { Some(a.refresh) } else { None };
        on.or(only).filter(|r| *r > 0).unwrap_or(60_000)
    }
    pub fn add_screen(&mut self, registry: &WlRegistry, qh: &QueueHandle<Ear>, name: u32, version: u32) {
        let output = registry.bind(name, version.min(4), qh, ());
        self.around.push(Around { name, output, refresh: 0, scale: 1, on: false });
    }
    fn wheel_done(&mut self) {
        let w = std::mem::take(&mut self.wheel);
        if w.by != [None, None] {
            self.said.push(Said::Wheel(w));
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for Ear {
    fn event(
        e: &mut Self,
        registry: &WlRegistry,
        event: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        match event {
            wl_registry::Event::Global { name, interface, version } if interface == WlOutput::interface().name => {
                e.add_screen(registry, qh, name, version)
            }
            wl_registry::Event::GlobalRemove { name } => e.around.retain(|a| a.name != name),
            _ => {}
        }
    }
}

impl Dispatch<WlOutput, ()> for Ear {
    fn event(e: &mut Self, output: &WlOutput, event: wl_output::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        let Some(a) = e.around.iter_mut().find(|a| a.output == *output) else { return };
        match event {
            wl_output::Event::Mode { flags: WEnum::Value(f), refresh, .. } if f.contains(wl_output::Mode::Current) => {
                a.refresh = refresh
            }
            wl_output::Event::Scale { factor } => a.scale = factor,
            _ => {}
        }
    }
}

impl Dispatch<WlSurface, ()> for Ear {
    fn event(e: &mut Self, _: &WlSurface, event: wl_surface::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        let mut is_on =
            |output: WlOutput, on| e.around.iter_mut().filter(|a| a.output == output).for_each(|a| a.on = on);
        match event {
            wl_surface::Event::Enter { output } => is_on(output, true),
            wl_surface::Event::Leave { output } => is_on(output, false),
            wl_surface::Event::PreferredBufferScale { factor } => e.scale = Some(factor),
            _ => {}
        }
    }
}

impl Dispatch<WpFractionalScaleV1, ()> for Ear {
    fn event(
        e: &mut Self,
        _: &WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event {
            e.fine_scale = Some(scale).filter(|s| *s > 0);
        }
    }
}

impl Dispatch<XdgWmBase, ()> for Ear {
    fn event(_: &mut Self, base: &XdgWmBase, event: xdg_wm_base::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            base.pong(serial);
        }
    }
}
impl Dispatch<XdgToplevel, ()> for Ear {
    fn event(e: &mut Self, _: &XdgToplevel, event: xdg_toplevel::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            xdg_toplevel::Event::Configure { width, height, .. } => e.size = (width, height),
            xdg_toplevel::Event::Close => e.said.push(Said::Close),
            _ => {}
        }
    }
}
impl Dispatch<XdgSurface, ()> for Ear {
    fn event(e: &mut Self, _: &XdgSurface, event: xdg_surface::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let xdg_surface::Event::Configure { serial } = event {
            e.asked = Some(serial);
        }
    }
}

impl Dispatch<WlCallback, ()> for Ear {
    fn event(e: &mut Self, _: &WlCallback, event: wl_callback::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wl_callback::Event::Done { .. } = event {
            e.said.push(Said::Beat);
        }
    }
}
impl Dispatch<WlBuffer, u64> for Ear {
    fn event(e: &mut Self, _: &WlBuffer, event: wl_buffer::Event, id: &u64, _: &Connection, _: &QueueHandle<Self>) {
        if let wl_buffer::Event::Release = event {
            e.said.push(Said::Free(*id));
        }
    }
}

impl Dispatch<WlSeat, ()> for Ear {
    fn event(e: &mut Self, seat: &WlSeat, event: wl_seat::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        let wl_seat::Event::Capabilities { capabilities: WEnum::Value(has) } = event else { return };
        let old = seat.version() < 3; // release requests came with version 3
        if !has.contains(wl_seat::Capability::Keyboard) {
            if let Some(k) = e.keyboard.take() {
                e.said.push(Said::KeysAway);
                (!old).then(|| k.release());
            }
        } else if e.keyboard.is_none() {
            e.keyboard = Some(seat.get_keyboard(qh, ()));
        }
        if !has.contains(wl_seat::Capability::Pointer) {
            if let Some(p) = e.pointer.take() {
                e.said.push(Said::PointerAway);
                (!old).then(|| p.release());
            }
        } else if e.pointer.is_none() {
            e.pointer = Some(seat.get_pointer(qh, ()));
        }
        if !has.contains(wl_seat::Capability::Touch) {
            if let Some(t) = e.touch.take() {
                e.said.extend([Said::FingersLost, Said::Glass(false)]);
                (!old).then(|| t.release());
            }
        } else if e.touch.is_none() {
            e.touch = Some(seat.get_touch(qh, ()));
            e.said.push(Said::Glass(true));
        }
    }
}

/// The host's keymap and key repeat are ignored: only key codes are taken, and Minato applies its
/// own keymap and repeat rate.
impl Dispatch<WlKeyboard, ()> for Ear {
    fn event(e: &mut Self, _: &WlKeyboard, event: wl_keyboard::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            wl_keyboard::Event::Enter { keys, .. } => {
                e.locks = true;
                e.said.push(Said::Keys(numbers(&keys)));
            }
            wl_keyboard::Event::Leave { .. } => e.said.push(Said::KeysAway),
            // a repeat sent by the host has a third state and is ignored
            wl_keyboard::Event::Key { key, state: WEnum::Value(wl_keyboard::KeyState::Pressed), .. } => {
                e.said.push(Said::Key(key, true))
            }
            wl_keyboard::Event::Key { key, state: WEnum::Value(wl_keyboard::KeyState::Released), .. } => {
                e.said.push(Said::Key(key, false))
            }
            // Lock is bit 1 and Mod2 bit 4 in every keymap. After the first event the locks
            // follow from the keys.
            wl_keyboard::Event::Modifiers { mods_locked, .. } if std::mem::take(&mut e.locks) => {
                e.said.push(Said::Locks(mods_locked & 1 << 1 != 0, mods_locked & 1 << 4 != 0));
            }
            _ => {}
        }
    }
}

/// Reads a wl_array of 32-bit numbers.
fn numbers(bytes: &[u8]) -> Vec<u32> {
    bytes.chunks_exact(4).map(|b| u32::from_ne_bytes([b[0], b[1], b[2], b[3]])).collect()
}

impl Dispatch<WlPointer, ()> for Ear {
    fn event(
        e: &mut Self,
        pointer: &WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use wl_pointer::{Axis, AxisRelativeDirection, AxisSource as Source, ButtonState, Event};
        let which = |a: WEnum<Axis>| (a == WEnum::Value(Axis::VerticalScroll)) as usize;
        match event {
            Event::Enter { serial, surface_x, surface_y, .. } => {
                // Minato draws its own pointer
                pointer.set_cursor(serial, None, 0, 0);
                e.said.push(Said::At(surface_x, surface_y));
            }
            Event::Leave { .. } => e.said.push(Said::PointerAway),
            Event::Motion { surface_x, surface_y, .. } => e.said.push(Said::At(surface_x, surface_y)),
            Event::Button { button, state: WEnum::Value(s), .. } => {
                e.said.push(Said::Button(button, s == ButtonState::Pressed))
            }
            Event::Axis { axis, value, .. } => {
                e.wheel.moved(which(axis), value);
                if pointer.version() < 5 {
                    e.wheel_done(); // no frame events before version 5
                }
            }
            Event::AxisSource { axis_source: WEnum::Value(s) } => {
                e.wheel.from = match s {
                    Source::Wheel => Some(AxisSource::Wheel),
                    Source::Finger => Some(AxisSource::Finger),
                    Source::Continuous => Some(AxisSource::Continuous),
                    Source::WheelTilt => Some(AxisSource::WheelTilt),
                    _ => None,
                }
            }
            Event::AxisStop { axis, .. } => e.wheel.moved(which(axis), 0.0),
            Event::AxisDiscrete { axis, discrete } => e.wheel.stepped(which(axis), discrete as f64 * 120.0),
            Event::AxisValue120 { axis, value120 } => e.wheel.stepped(which(axis), value120 as f64),
            Event::AxisRelativeDirection { direction, .. } => {
                e.wheel.turned = direction == WEnum::Value(AxisRelativeDirection::Inverted)
            }
            Event::Frame => e.wheel_done(),
            _ => {}
        }
    }
}

impl Dispatch<WlTouch, ()> for Ear {
    fn event(e: &mut Self, _: &WlTouch, event: wl_touch::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        use wl_touch::Event;
        match event {
            Event::Down { id, x, y, .. } => e.said.push(Said::Finger(id as u32, x, y, true)),
            Event::Motion { id, x, y, .. } => e.said.push(Said::Finger(id as u32, x, y, false)),
            Event::Up { id, .. } => e.said.push(Said::FingerUp(id as u32)),
            Event::Frame => e.said.push(Said::Fingers),
            Event::Cancel => e.said.push(Said::FingersLost),
            _ => {}
        }
    }
}

impl Dispatch<ZwpLinuxDmabufFeedbackV1, ()> for Ear {
    fn event(
        e: &mut Self,
        _: &ZwpLinuxDmabufFeedbackV1,
        event: zwp_linux_dmabuf_feedback_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use zwp_linux_dmabuf_feedback_v1::Event;
        match event {
            Event::FormatTable { fd, size } => e.offer.table = Some((fd, size)),
            Event::MainDevice { device } => e.offer.device = device.try_into().ok().map(u64::from_ne_bytes),
            Event::TrancheFormats { indices } => {
                e.offer.places.extend(indices.chunks_exact(2).map(|b| u16::from_ne_bytes([b[0], b[1]])))
            }
            _ => {}
        }
    }
}
impl Dispatch<ZwpLinuxBufferParamsV1, ()> for Ear {
    fn event(
        e: &mut Self,
        _: &ZwpLinuxBufferParamsV1,
        event: zwp_linux_buffer_params_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwp_linux_buffer_params_v1::Event::Created { buffer } => e.tried = Some(Some(buffer)),
            zwp_linux_buffer_params_v1::Event::Failed => e.tried = Some(None),
            _ => {}
        }
    }
    event_created_child!(Ear, ZwpLinuxBufferParamsV1, [
        zwp_linux_buffer_params_v1::EVT_CREATED_OPCODE => (WlBuffer, 0),
    ]);
}

/// Objects without events, or with none that matter here.
macro_rules! silent {
    ($($what:ty: $event:ty),* $(,)?) => {$(
        impl Dispatch<$what, ()> for Ear {
            fn event(_: &mut Self, _: &$what, _: $event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
        }
    )*};
}
silent! {
    WlCompositor: wl_compositor::Event, WlShm: wl_shm::Event, WlShmPool: wl_shm_pool::Event, ZwpLinuxDmabufV1: zwp_linux_dmabuf_v1::Event,
    WpViewporter: wp_viewporter::Event, WpViewport: wp_viewport::Event, WpFractionalScaleManagerV1: wp_fractional_scale_manager_v1::Event,
    ZxdgDecorationManagerV1: zxdg_decoration_manager_v1::Event, ZxdgToplevelDecorationV1: zxdg_toplevel_decoration_v1::Event,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wheel_is_summed_up_to_the_end_of_its_message() {
        let mut e = Ear::default();
        e.wheel_done();
        assert!(e.said.is_empty(), "nothing was scrolled");
        (e.wheel.moved(1, 10.0), e.wheel.moved(1, 5.0), e.wheel.stepped(1, 120.0));
        e.wheel_done();
        e.wheel.moved(0, 0.0);
        e.wheel_done();
        let all: Vec<Wheel> =
            e.said.into_iter().map(|s| if let Said::Wheel(w) = s { w } else { panic!("{s:?}") }).collect();
        assert_eq!(
            (all[0].by, all[0].steps, all[0].source()),
            ([None, Some(15.0)], Some([0.0, 120.0]), AxisSource::Wheel)
        );
        assert_eq!((all[1].by, all[1].steps), ([Some(0.0), None], None));
    }

    #[test]
    fn keys_come_as_numbers() {
        assert_eq!(numbers(&[30u32.to_ne_bytes(), 125u32.to_ne_bytes()].concat()), [30, 125]);
    }
}
