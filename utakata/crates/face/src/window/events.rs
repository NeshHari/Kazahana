//! What the compositor says, one piece for each protocol: it is passed on to the app or noted in
//! `Win`. What we say to the compositor is in `window`.
use super::{Mine, Pasted, Win};
use crate::hand::Shape;
use smithay_client_toolkit::{
    compositor::CompositorHandler,
    data_device_manager::{
        WritePipe,
        data_device::DataDeviceHandler,
        data_offer::{DataOfferHandler, DragOffer},
        data_source::DataSourceHandler,
    },
    delegate_dispatch2, delegate_registry,
    dispatch2::Dispatch2,
    output::{OutputHandler, OutputState},
    primary_selection::device::PrimarySelectionDeviceHandler,
    reexports::{
        client::{
            Connection, Proxy, QueueHandle,
            protocol::{
                wl_data_device::WlDataDevice, wl_data_device_manager::DndAction, wl_data_source::WlDataSource,
                wl_keyboard, wl_output, wl_pointer, wl_seat, wl_surface,
            },
        },
        protocols::wp::{
            fractional_scale::v1::client::{
                wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
                wp_fractional_scale_v1::{self, WpFractionalScaleV1},
            },
            pointer_gestures::zv1::client::{
                zwp_pointer_gesture_pinch_v1::{self, ZwpPointerGesturePinchV1},
                zwp_pointer_gestures_v1::ZwpPointerGesturesV1,
            },
            primary_selection::zv1::client::zwp_primary_selection_device_v1::ZwpPrimarySelectionDeviceV1,
            text_input::zv3::client::{
                zwp_text_input_manager_v3::ZwpTextInputManagerV3,
                zwp_text_input_v3::{self, ChangeCause, ContentHint, ContentPurpose, ZwpTextInputV3},
            },
            viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
        },
        protocols::xdg::toplevel_tag::v1::client::xdg_toplevel_tag_manager_v1::XdgToplevelTagManagerV1,
    },
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        Capability, SeatHandler, SeatState,
        keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers},
        pointer::{CursorIcon, PointerEvent, PointerEventKind, PointerHandler, ThemeSpec},
    },
    shell::{
        WaylandSurface,
        xdg::window::{Window, WindowConfigure, WindowHandler},
    },
    shm::{Shm, ShmHandler},
};
use std::time::Instant;
use utakata_ink::{Composed, Preedit};

pub(super) fn text_kind(all: &[String]) -> Option<String> {
    ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain", "STRING", "TEXT"]
        .iter()
        .find(|k| all.iter().any(|a| a == *k))
        .map(|k| k.to_string())
}

impl CompositorHandler for Win {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, s: &wl_surface::WlSurface, new: i32) {
        if self.fractions.is_none() && self.mine(s) {
            self.scale = new.max(1) as u32 * 120;
            self.dirty = true;
        }
    }
    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: wl_output::Transform,
    ) {
    }
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, s: &wl_surface::WlSurface, _: u32) {
        if self.mine(s) {
            self.waiting = false;
        }
    }
    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
}
impl OutputHandler for Win {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {
        self.screens = Instant::now();
    }
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {
        self.screens = Instant::now();
    }
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}
impl WindowHandler for Win {
    fn request_close(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &Window) {
        self.hide();
    }
    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, w: &Window, c: WindowConfigure, _: u32) {
        if !self.mine(w.wl_surface()) {
            return;
        }
        let new = (c.new_size.0.map(|v| v.get()), c.new_size.1.map(|v| v.get()));
        self.place.told(
            new,
            c.is_resizing(),
            (c.is_tiled() || c.is_maximized(), c.is_fullscreen()),
            self.screens.elapsed().as_secs() >= 2,
        );
        if self.timing {
            eprintln!(
                "offered {new:?}{}{}, room {:?}",
                if c.is_resizing() { ", by hand" } else { "" },
                if c.is_tiled() || c.is_maximized() { ", tiled" } else { "" },
                self.place.room()
            );
        }
        if let Some(s) = &mut self.shown {
            s.ready = true;
            s.offered = new.1.unwrap_or(0);
        }
        self.dirty = true;
    }
}
impl SeatHandler for Win {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat, c: Capability) {
        if self.clipboard.is_none() {
            self.clipboard = Some(self.clipboards.get_data_device(qh, &seat));
        }
        if self.selection.is_none() {
            self.selection = self.selections.as_ref().map(|s| s.get_selection_device(qh, &seat));
        }
        if self.input.is_none() {
            self.input = self.inputs.as_ref().map(|i| i.get_text_input(&seat, qh, Mine));
        }
        if c == Capability::Keyboard && self.keyboard.is_none() {
            self.keyboard = self
                .seats
                .get_keyboard_with_repeat(
                    qh,
                    &seat,
                    None,
                    self.handle.clone(),
                    Box::new(|w: &mut Win, _, e| w.typed(e)),
                )
                .map_err(|e| eprintln!("utakata: no keyboard: {e}"))
                .ok();
        }
        if c == Capability::Pointer && self.pointer.is_none() {
            let surface = self.compositor.create_surface(qh);
            self.pointer = self
                .seats
                .get_pointer_with_theme::<Win, ()>(qh, &seat, self.shm.wl_shm(), surface, ThemeSpec::System)
                .map_err(|e| eprintln!("utakata: no pointer: {e}"))
                .ok();
            self.pinch = self
                .gestures
                .as_ref()
                .zip(self.pointer.as_ref())
                .map(|(g, p)| g.get_pinch_gesture(p.pointer(), qh, Mine));
        }
    }
    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat, c: Capability) {
        if c == Capability::Keyboard
            && let Some(k) = self.keyboard.take()
        {
            k.release();
        }
        if c == Capability::Pointer {
            if let Some(p) = self.pinch.take() {
                p.destroy();
            }
            self.pointer = None;
        }
    }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}
impl KeyboardHandler for Win {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        s: &wl_surface::WlSurface,
        _: u32,
        _: &[u32],
        _: &[Keysym],
    ) {
        if self.mine(s) {
            self.app.active = true;
            self.dirty = true;
        }
    }
    fn leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        s: &wl_surface::WlSurface,
        _: u32,
    ) {
        if self.mine(s) {
            self.app.active = false;
            self.dirty = true;
        }
    }
    fn press_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, e: KeyEvent) {
        self.typed(e);
    }
    fn repeat_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, e: KeyEvent) {
        self.typed(e);
    }
    fn release_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, _: KeyEvent) {
    }
    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        m: Modifiers,
        _: RawModifiers,
        _: u32,
    ) {
        self.mods = m;
    }
}
impl PointerHandler for Win {
    fn pointer_frame(
        &mut self,
        conn: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_pointer::WlPointer,
        events: &[PointerEvent],
    ) {
        self.clock();
        for e in events {
            if !self.mine(&e.surface) {
                continue;
            }
            let (x, y) = (e.position.0 as f32, e.position.1 as f32);
            match &e.kind {
                PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => {
                    if matches!(e.kind, PointerEventKind::Enter { .. }) {
                        self.cursor = None;
                    }
                    let icon = match self.app.point(x, y) {
                        Shape::Hand => CursorIcon::Pointer,
                        Shape::Text => CursorIcon::Text,
                        Shape::Sideways => CursorIcon::EwResize,
                        Shape::Plain => CursorIcon::Default,
                    };
                    self.point_with(conn, icon);
                }
                PointerEventKind::Leave { .. } => self.app.left(),
                PointerEventKind::Press { button: 0x110, .. } => {
                    self.app.press(x, y, self.mods.shift, self.mods.alt, self.mods.ctrl)
                }
                PointerEventKind::Press { button: 0x111, .. } => self.app.menu_at(x, y),
                PointerEventKind::Press { button: 0x112, .. } => {
                    let Some(offer) = self.selection.as_ref().and_then(|s| s.data().selection_offer()) else {
                        continue;
                    };
                    self.app.press(x, y, false, false, false);
                    self.app.release();
                    if let Some(m) = offer.with_mime_types(text_kind)
                        && let Ok(p) = offer.receive(m)
                    {
                        self.read(p, Pasted::text);
                    }
                }
                PointerEventKind::Release { button: 0x110, .. } => self.app.release(),
                PointerEventKind::Press { .. } | PointerEventKind::Release { .. } => continue,
                PointerEventKind::Axis { horizontal, vertical, source, .. } => match source {
                    Some(wl_pointer::AxisSource::Finger | wl_pointer::AxisSource::Continuous) => {
                        if horizontal.absolute != 0.0 || vertical.absolute != 0.0 {
                            self.app.fingers(horizontal.absolute, vertical.absolute);
                        }
                        if horizontal.stop || vertical.stop {
                            self.app.fingers_up();
                        }
                    }
                    _ => {
                        let of = |a: &smithay_client_toolkit::seat::pointer::AxisScroll| {
                            if a.value120 != 0 { a.value120 as f64 / 120.0 * 75.0 } else { a.absolute * 5.0 }
                        };
                        self.app.wheel(of(horizontal), of(vertical));
                    }
                },
            }
            self.dirty = true;
        }
    }
}
impl ShmHandler for Win {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl DataDeviceHandler for Win {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlDataDevice,
        _: f64,
        _: f64,
        _: &wl_surface::WlSurface,
    ) {
        if let Some(o) = self.clipboard.as_ref().and_then(|c| c.data().drag_offer()) {
            let kind = o.with_mime_types(text_kind);
            o.accept_mime_type(o.serial, kind);
            o.set_actions(DndAction::Copy, DndAction::Copy);
        }
    }
    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {}
    fn motion(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice, x: f64, y: f64) {
        self.app.point(x as f32, y as f32);
    }
    fn selection(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {}
    fn drop_performed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {
        let Some(o) = self.clipboard.as_ref().and_then(|c| c.data().drag_offer()) else { return };
        self.clock();
        self.app.press(o.x as f32, o.y as f32, false, false, false);
        self.app.release();
        if let Some(m) = o.with_mime_types(text_kind)
            && let Ok(p) = o.receive(m)
        {
            self.read(p, Pasted::text);
        }
        o.finish();
        o.destroy();
        self.dirty = true;
    }
}
impl DataOfferHandler for Win {
    fn source_actions(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &mut DragOffer, _: DndAction) {}
    fn selected_action(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &mut DragOffer, _: DndAction) {}
}
impl DataSourceHandler for Win {
    fn accept_mime(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: Option<String>) {}
    fn send_request(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: String, _: WritePipe) {}
    fn cancelled(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}
    fn dnd_dropped(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}
    fn dnd_finished(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}
    fn action(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: DndAction) {}
}
impl PrimarySelectionDeviceHandler for Win {
    fn selection(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &ZwpPrimarySelectionDeviceV1) {}
}

impl Dispatch2<WpFractionalScaleV1, Win> for Mine {
    fn event(
        &self,
        w: &mut Win,
        _: &WpFractionalScaleV1,
        e: wp_fractional_scale_v1::Event,
        _: &Connection,
        _: &QueueHandle<Win>,
    ) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = e
            && scale > 0
            && scale != w.scale
        {
            w.scale = scale;
            w.dirty = true;
        }
    }
}
impl Dispatch2<ZwpTextInputV3, Win> for Mine {
    fn event(
        &self,
        w: &mut Win,
        i: &ZwpTextInputV3,
        e: zwp_text_input_v3::Event,
        _: &Connection,
        _: &QueueHandle<Win>,
    ) {
        use zwp_text_input_v3::Event::*;
        match e {
            Enter { .. } => {
                i.enable();
                i.set_content_type(ContentHint::Multiline, ContentPurpose::Normal);
                i.set_text_change_cause(ChangeCause::Other);
                i.commit();
                w.tell_input();
            }
            Leave { .. } => {
                i.disable();
                i.commit();
                w.app.compose(Composed::default());
            }
            PreeditString { text, cursor_begin, cursor_end } => {
                let text = text.unwrap_or_default();
                let place = |n: i32| usize::try_from(n).ok().filter(|n| text.is_char_boundary(*n));
                let caret = place(cursor_begin).zip(place(cursor_end)).filter(|c| c.0 <= c.1).map(|c| c.0..c.1);
                w.composed.preedit = Preedit { text, caret };
            }
            CommitString { text } => w.composed.commit = text,
            DeleteSurroundingText { before_length, after_length } => {
                (w.composed.before, w.composed.after) = (before_length as usize, after_length as usize)
            }
            Done { .. } => {
                w.clock();
                let said = std::mem::take(&mut w.composed);
                w.app.compose(said);
                w.dirty = true;
            }
            _ => {}
        }
    }
}
impl Dispatch2<ZwpPointerGesturePinchV1, Win> for Mine {
    fn event(
        &self,
        w: &mut Win,
        _: &ZwpPointerGesturePinchV1,
        e: zwp_pointer_gesture_pinch_v1::Event,
        _: &Connection,
        _: &QueueHandle<Win>,
    ) {
        w.clock();
        match e {
            zwp_pointer_gesture_pinch_v1::Event::Update { scale, .. } => w.app.pinch(scale),
            zwp_pointer_gesture_pinch_v1::Event::End { .. } => w.app.pinched(),
            _ => {}
        }
        w.dirty = true;
    }
}
macro_rules! silent { ($($t:ty),*) => { $(impl Dispatch2<$t, Win> for Mine { fn event(&self, _: &mut Win, _: &$t, _: <$t as Proxy>::Event, _: &Connection, _: &QueueHandle<Win>) {} })* } }
silent!(
    WpFractionalScaleManagerV1,
    XdgToplevelTagManagerV1,
    WpViewporter,
    WpViewport,
    ZwpTextInputManagerV3,
    ZwpPointerGesturesV1
);

delegate_registry!(Win);
impl ProvidesRegistryState for Win {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState, SeatState];
}
delegate_dispatch2!(Win);
