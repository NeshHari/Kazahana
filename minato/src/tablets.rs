//! Drawing tablets. A program that uses the tablet protocol gets the pen with its pressure, tilt
//! and buttons. To every other program, and to the window manager, it is a pointer whose left
//! button is the tip.

use crate::Minato;
use crate::input::Pen;
use smithay::backend::input::{ButtonState, TabletToolDescriptor};
use smithay::input::pointer::CursorImageStatus;
use smithay::reexports::wayland_protocols::wp::tablet::zv2::server::{
    zwp_tablet_manager_v2::{self, ZwpTabletManagerV2},
    zwp_tablet_seat_v2::{self, ZwpTabletSeatV2},
    zwp_tablet_tool_v2::ZwpTabletToolV2,
    zwp_tablet_v2::ZwpTabletV2,
};
use smithay::utils::{Logical, Point, SERIAL_COUNTER};
use smithay::wayland::tablet_manager::{
    TabletDescriptor, TabletManagerState, TabletSeatTrait, TabletSeatUserData, TabletToolUserData, TabletUserData,
};
use std::collections::HashMap;
use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, Resource, backend::ClientId, protocol::wl_surface::WlSurface,
};

const LEFT: u32 = 0x110;
const RIGHT: u32 = 0x111;
const MIDDLE: u32 = 0x112;
/// The two buttons on the side of a pen.
const LOWER: u32 = 0x14b;
const UPPER: u32 = 0x14c;

/// The mouse button that stands for a pen's.
fn as_mouse(button: u32) -> u32 {
    match button {
        LOWER => RIGHT,
        UPPER => MIDDLE,
        b => b,
    }
}

/// A pen's axes apart from its position. Only those that changed are set.
#[derive(Debug, Clone, Default)]
pub struct Axes {
    pub pressure: Option<f64>,
    pub distance: Option<f64>,
    pub tilt: Option<(f64, f64)>,
    pub turn: Option<f64>,
    pub slider: Option<f64>,
    pub wheel: Option<(f64, i32)>,
}

#[derive(Default)]
pub struct Pens {
    /// The clients that have asked for a tablet seat, and how often.
    know: HashMap<ClientId, usize>,
    near: Option<Near>,
}

/// The pen in proximity of a tablet. A second one at the same time is ignored.
struct Near {
    tool: TabletToolDescriptor,
    tablet: TabletDescriptor,
    /// The buttons that are pressed, LEFT for the tip, and whether a program was sent each as a
    /// pen event.
    pressed: Vec<(u32, bool)>,
    /// The surface that gets the pen while something is pressed.
    held: Option<(WlSurface, Point<f64, Logical>)>,
    /// The surface that gets pen events.
    told: Option<WlSurface>,
    /// The pointer's image, kept here while a program gets the pen and shows its own.
    cursor: Option<CursorImageStatus>,
}

/// Keeps the pointer's image while a program gets the pen (`pen`), and shows it again once none does.
fn exchange(shown: &mut CursorImageStatus, kept: &mut Option<CursorImageStatus>, pen: bool) {
    if !pen {
        kept.take().into_iter().for_each(|k| *shown = k);
    } else if kept.is_none() {
        *kept = Some(std::mem::replace(shown, CursorImageStatus::default_named()));
    }
}

impl Pens {
    pub fn there(&self) -> bool {
        self.near.is_some()
    }
}

impl Minato {
    fn knows_pens(&self, s: &WlSurface) -> bool {
        s.client().is_some_and(|c| self.gear.pens.know.contains_key(&c.id()))
    }

    pub fn pen(
        &mut self,
        tool: TabletToolDescriptor,
        tablet: TabletDescriptor,
        at: Point<f64, Logical>,
        axes: Axes,
        what: Pen,
    ) {
        if self.gear.pens.near.as_ref().is_some_and(|n| n.tool != tool) {
            return;
        }
        if what == Pen::Away {
            return self.pen_away();
        }
        let seat = self.seat.tablet_seat();
        let dh = self.dh.clone();
        let handle = seat.add_tool::<Minato>(self, &dh, &tool);
        // One made up by an order has not been announced as a device.
        let on = seat.add_tablet::<Minato>(&dh, &tablet);
        if self.gear.pens.near.is_none() {
            self.gear.pens.near = Some(Near { tool, tablet, pressed: vec![], held: None, told: None, cursor: None });
        }
        let (time, serial) = (self.clock.now().as_millis(), SERIAL_COUNTER.next_serial());
        (self.pointer_shown, self.pointer_used) = (true, true);
        let held = self.gear.pens.near.as_ref().and_then(|n| n.held.clone()).filter(|_| self.river.op.is_none());
        let under = self.under(at);
        let over = held.or(under.surface.clone());
        let to_pen = over.clone().filter(|(s, _)| self.river.op.is_none() && self.knows_pens(s));

        axes.pressure.into_iter().for_each(|p| handle.pressure(p));
        axes.distance.into_iter().for_each(|d| handle.distance(d));
        axes.tilt.into_iter().for_each(|t| handle.tilt(t));
        axes.turn.into_iter().for_each(|t| handle.rotation(t));
        axes.slider.into_iter().for_each(|s| handle.slider_position(s));
        axes.wheel.into_iter().for_each(|(d, n)| handle.wheel(d, n));

        let new = to_pen.as_ref().map(|t| t.0.clone());
        let told = self.gear.pens.near.as_mut().map(|n| {
            exchange(&mut self.cursor, &mut n.cursor, new.is_some());
            std::mem::replace(&mut n.told, new.clone())
        });
        let elsewhere = told != Some(new);
        // The position comes first, then what is pressed there.
        if to_pen.is_some() {
            self.pointer.set_location(at);
            self.redraw();
        } else {
            self.move_pointer(at);
        }
        let press = match what {
            Pen::Tip(down) => Some((LEFT, down)),
            Pen::Button(b, down) => Some((b, down)),
            _ => None,
        };
        // For a tip press the motion, with the pressure, follows tip_down below.
        if press.is_none_or(|p| p != (LEFT, true)) || elsewhere {
            handle.motion(at, to_pen.clone(), &on, serial, time);
        }
        let Some((button, down)) = press else { return };
        if down {
            // a button bound by the window manager is not for the program
            let took = self.button_bound(as_mouse(button), true);
            if !took {
                self.touched(&under);
            }
            let pen = to_pen.is_some() && !took;
            if let Some(n) = &mut self.gear.pens.near {
                n.pressed.push((button, pen));
                n.held = over.filter(|_| !took);
            }
            match pen {
                true if button == LEFT => {
                    handle.tip_down(serial, time);
                    handle.motion(at, to_pen, &on, serial, time);
                }
                true => handle.button(button, ButtonState::Pressed, serial, time),
                false if !took => self.pointer_button(as_mouse(button), true),
                false => {}
            }
        } else {
            let mut pen = None;
            if let Some(n) = &mut self.gear.pens.near {
                pen = n.pressed.iter().position(|p| p.0 == button).map(|i| n.pressed.remove(i).1);
                if n.pressed.is_empty() {
                    n.held = None;
                }
            }
            let took = self.button_bound(as_mouse(button), false);
            match pen {
                Some(true) if button == LEFT => handle.tip_up(time),
                Some(true) => handle.button(button, ButtonState::Released, serial, time),
                Some(false) if !took => self.pointer_button(as_mouse(button), false),
                _ => {}
            }
            self.op_released();
        }
    }

    /// The pen has left, or no program may see it any more.
    pub fn pen_away(&mut self) {
        let Some(mut near) = self.gear.pens.near.take() else { return };
        exchange(&mut self.cursor, &mut near.cursor, false);
        let (time, serial) = (self.clock.now().as_millis(), SERIAL_COUNTER.next_serial());
        let tool = self.seat.tablet_seat().get_tool(&near.tool);
        for (button, pen) in near.pressed {
            match (&tool, pen) {
                (Some(t), true) if button != LEFT => t.button(button, ButtonState::Released, serial, time),
                (_, false)
                    // one that a binding took is released there: no program saw it pressed
                    if !self.button_bound(as_mouse(button), false) => {
                        self.pointer_button(as_mouse(button), false);
                    }
                // proximity_out lifts the tip
                _ => {}
            }
        }
        if let Some(t) = tool {
            t.proximity_out(time);
        }
        self.op_released();
        self.pointer_focus_again();
    }

    /// While a pen is on a surface its own image is shown, and the pointer's is kept for later.
    pub fn picture_waits(&mut self, image: &CursorImageStatus) -> bool {
        let Some(kept) = self.gear.pens.near.as_mut().and_then(|n| n.cursor.as_mut()) else { return false };
        *kept = image.clone();
        true
    }
    pub fn pen_picture(&mut self, image: CursorImageStatus) {
        if self.gear.pens.near.is_some() {
            self.cursor = image;
            self.redraw();
        }
    }

    pub fn say_pen(&self) {
        let near = self.gear.pens.near.as_ref();
        println!("pen {:?} pressed {:?}", near.map(|n| &n.tablet.name), near.map_or(vec![], |n| n.pressed.clone()));
    }
}

impl Dispatch<ZwpTabletManagerV2, ()> for Minato {
    fn request(
        q: &mut Self,
        client: &Client,
        obj: &ZwpTabletManagerV2,
        req: zwp_tablet_manager_v2::Request,
        data: &(),
        dh: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        if matches!(req, zwp_tablet_manager_v2::Request::GetTabletSeat { .. }) {
            *q.gear.pens.know.entry(client.id()).or_default() += 1;
        }
        <TabletManagerState as Dispatch<ZwpTabletManagerV2, (), Minato>>::request(q, client, obj, req, data, dh, init);
    }
}
impl Dispatch<ZwpTabletSeatV2, TabletSeatUserData> for Minato {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &ZwpTabletSeatV2,
        _: zwp_tablet_seat_v2::Request,
        _: &TabletSeatUserData,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
    }
    fn destroyed(q: &mut Self, client: ClientId, obj: &ZwpTabletSeatV2, data: &TabletSeatUserData) {
        if let Some(n) = q.gear.pens.know.get_mut(&client) {
            *n -= 1;
            if *n == 0 {
                q.gear.pens.know.remove(&client);
            }
        }
        <TabletManagerState as Dispatch<ZwpTabletSeatV2, TabletSeatUserData, Minato>>::destroyed(q, client, obj, data);
    }
}
smithay::reexports::wayland_server::delegate_global_dispatch!(Minato: [ZwpTabletManagerV2: ()] => TabletManagerState);
smithay::reexports::wayland_server::delegate_dispatch!(Minato: [ZwpTabletToolV2: TabletToolUserData] => TabletManagerState);
smithay::reexports::wayland_server::delegate_dispatch!(Minato: [ZwpTabletV2: TabletUserData] => TabletManagerState);

#[test]
fn the_pointer_keeps_the_image_it_was_given_last() {
    use smithay::input::pointer::CursorIcon::{Crosshair, Default, Pointer, Text};
    let image = CursorImageStatus::Named;
    let (mut shown, mut kept) = (image(Pointer), None);
    // over a program that knows no pens the pointer goes along, and gets that program's image
    exchange(&mut shown, &mut kept, false);
    assert_eq!((&shown, &kept), (&image(Pointer), &None));
    shown = image(Text);
    // over one that does, the pen has its own
    exchange(&mut shown, &mut kept, true);
    assert_eq!((&shown, &kept), (&image(Default), &Some(image(Text))));
    shown = image(Crosshair);
    exchange(&mut shown, &mut kept, true);
    assert_eq!((&shown, &kept), (&image(Crosshair), &Some(image(Text))));
    // and away again
    exchange(&mut shown, &mut kept, false);
    assert_eq!((&shown, &kept), (&image(Text), &None));
}
