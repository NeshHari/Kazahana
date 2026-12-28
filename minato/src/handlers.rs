//! Handlers for the usual Wayland protocols, which Smithay implements.

use crate::{ClientState, Minato};
use smithay::backend::allocator::dmabuf::Dmabuf;
use smithay::backend::renderer::{ImportDma, utils::on_commit_buffer_handler};
use smithay::desktop::{
    LayerSurface, PopupKind, WindowSurfaceType, find_popup_root_surface, get_popup_toplevel_coords,
    layer_map_for_output,
};
use smithay::input::{Seat, SeatHandler, SeatState, pointer::CursorImageStatus};
use smithay::output::Output;
use smithay::reexports::wayland_protocols::xdg::{
    decoration::zv1::server::zxdg_toplevel_decoration_v1::Mode, shell::server::xdg_toplevel,
};
use smithay::utils::Serial;
use smithay::wayland::{
    buffer::BufferHandler,
    compositor::{
        CompositorClientState, CompositorHandler, CompositorState, add_pre_commit_hook, get_parent, get_role,
        is_sync_subsurface, with_states,
    },
    dmabuf::{DmabufGlobal, DmabufHandler, DmabufState, ImportNotifier},
    fractional_scale::{FractionalScaleHandler, with_fractional_scale},
    output::OutputHandler,
    selection::{
        SelectionHandler,
        data_device::{DataDeviceHandler, DataDeviceState, ServerDndGrabHandler, set_data_device_focus},
        primary_selection::{PrimarySelectionHandler, PrimarySelectionState, set_primary_focus},
    },
    shell::{
        wlr_layer::{self, Layer, LayerSurfaceConfigure, WlrLayerShellHandler, WlrLayerShellState},
        xdg::{
            Configure, PopupSurface, PositionerState, ToplevelSurface, XdgShellHandler, XdgShellState,
            decoration::XdgDecorationHandler,
        },
    },
    shm::{ShmHandler, ShmState},
    tablet_manager::TabletSeatHandler,
};
use wayland_server::{
    Client, Resource,
    protocol::{wl_buffer::WlBuffer, wl_output::WlOutput, wl_seat::WlSeat, wl_surface::WlSurface},
};

// The most surfaces one client may have. Only live ones count, so short-lived menus do not use up
// the limit.
const SURFACES: usize = 4096;

fn room_for_surface<T>(slots: &mut Vec<T>, alive: impl FnMut(&T) -> bool) -> bool {
    if slots.len() >= SURFACES {
        slots.retain(alive);
    }
    slots.len() < SURFACES
}

impl CompositorHandler for Minato {
    fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.compositor
    }
    fn client_compositor_state<'a>(&self, client: &'a Client) -> &'a CompositorClientState {
        &client.get_data::<ClientState>().unwrap().compositor
    }
    fn new_surface(&mut self, surface: &WlSurface) {
        if let Some(client) = surface.client()
            && let Some(state) = client.get_data::<ClientState>()
        {
            let mut slots = state.surfaces.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if !room_for_surface(&mut slots, |s| s.upgrade().is_ok()) {
                drop(slots);
                client.kill(
                    &self.dh,
                    wayland_server::backend::protocol::ProtocolError {
                        code: 2,
                        object_id: 1,
                        object_interface: "wl_display".into(),
                        message: "too many live surfaces".into(),
                    },
                );
                return;
            }
            slots.push(surface.downgrade());
        }
        // Smithay goes on checking a layer surface's size at each commit after the layer role object
        // is destroyed, and would disconnect the client for it. Such a surface is given a size that
        // passes. This hook runs before Smithay's because it is added first.
        add_pre_commit_hook::<Self, _>(surface, |q, _, surface| {
            if get_role(surface) != Some(wlr_layer::LAYER_SURFACE_ROLE)
                || q.layer_shell.layer_surfaces().any(|l| l.wl_surface() == surface)
            {
                return;
            }
            with_states(surface, |s| {
                s.cached_state.get::<wlr_layer::LayerSurfaceCachedState>().pending().size = (1, 1).into()
            });
        });
    }
    fn commit(&mut self, surface: &WlSurface) {
        on_commit_buffer_handler::<Self>(surface);
        self.popups.commit(surface);
        if is_sync_subsurface(surface) {
            return;
        }
        self.shown_anew = true;
        let mut root = surface.clone();
        while let Some(p) = get_parent(&root) {
            root = p;
        }
        if let Some(PopupKind::Xdg(p)) = self.popups.find_popup(&root) {
            if !p.is_initial_configure_sent() {
                let _ = p.send_configure();
            }
        } else if self.river.by_surface(&root).is_some() {
            self.window_commit(&root);
            if let Some(w) = self.river.by_surface(&root).filter(|w| !w.unseen()) {
                // The whole surface tree, shadow included.
                let mut around = w.goal();
                let all = smithay::desktop::utils::bbox_from_surface_tree(&root, around.loc);
                around = around.merge(all);
                self.redraw_at(around);
            }
            return;
        } else if let Some(n) = self.head_of_layer(&root) {
            self.layer_commit(n, &root);
            self.heads[n].pace.wanted = true;
            return;
        } else {
            self.method_shows(&root);
            self.lock_commit(&root);
            self.drag_commit(&root);
        }
        self.redraw();
    }
}

impl Minato {
    fn layer_commit(&mut self, n: usize, s: &WlSurface) {
        let output = self.heads[n].output.clone();
        let mut map = layer_map_for_output(&output);
        let Some(layer) = map.layer_for_surface(s, WindowSurfaceType::TOPLEVEL).cloned() else { return };
        let before = map.non_exclusive_zone();
        output.enter(s);
        crate::head::tell_scale(s, &output);
        map.arrange();
        let sent = with_states(s, |st| {
            st.data_map
                .get::<wlr_layer::LayerSurfaceData>()
                .unwrap()
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .initial_configure_sent
        });
        if !sent {
            layer.layer_surface().send_configure();
        }
        let changed = before != map.non_exclusive_zone();
        drop(map);
        if self.layer_takes_keys() || changed {
            self.river.touch();
        }
    }

    fn unconstrain(&self, popup: &PopupSurface) {
        let kind = PopupKind::Xdg(popup.clone());
        let Ok(root) = find_popup_root_surface(&kind) else { return };
        let window = self
            .river
            .wins
            .iter()
            .find(|w| *w.top.wl_surface() == root)
            .map(|w| (self.head_of(w.goal()), w.goal().loc));
        let Some((n, at)) = window.or_else(|| {
            let n = self.head_of_layer(&root)?;
            let map = layer_map_for_output(&self.heads[n].output);
            let l = map.layer_for_surface(&root, WindowSurfaceType::TOPLEVEL)?;
            map.layer_geometry(l).map(|g| (n, g.loc + self.heads[n].output.current_location()))
        }) else {
            return;
        };
        let Some(head) = self.heads.get(n) else { return };
        let mut room = head.area();
        room.loc -= get_popup_toplevel_coords(&kind) + at;
        popup.with_pending_state(|s| s.geometry = s.positioner.get_unconstrained_geometry(room));
    }
}

impl BufferHandler for Minato {
    fn buffer_destroyed(&mut self, _: &WlBuffer) {}
}
impl ShmHandler for Minato {
    fn shm_state(&self) -> &ShmState {
        &self.shm
    }
}
impl DmabufHandler for Minato {
    fn dmabuf_state(&mut self) -> &mut DmabufState {
        &mut self.dmabuf
    }
    fn dmabuf_imported(&mut self, _: &DmabufGlobal, buf: Dmabuf, note: ImportNotifier) {
        // `failed` ends most programs. While the graphics context is lost nothing can be tested, so
        // the answer is yes: a buffer that turns out to be unusable is just not drawn.
        let fine = self.gpu.as_mut().is_none_or(|g| g.renderer.import_dmabuf(&buf, None).is_ok());
        if fine {
            let _ = note.successful::<Minato>();
        } else {
            note.failed();
        }
    }
}

impl XdgShellHandler for Minato {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.xdg
    }
    fn new_toplevel(&mut self, t: ToplevelSurface) {
        self.new_window(t);
    }
    fn toplevel_destroyed(&mut self, t: ToplevelSurface) {
        self.window_destroyed(&t);
    }
    fn ack_configure(&mut self, s: WlSurface, c: Configure) {
        if let Configure::Toplevel(c) = c {
            self.window_acked(&s, c.serial);
        }
    }
    fn new_popup(&mut self, p: PopupSurface, _: PositionerState) {
        self.unconstrain(&p);
        let _ = self.popups.track_popup(PopupKind::Xdg(p));
    }
    fn reposition_request(&mut self, p: PopupSurface, positioner: PositionerState, token: u32) {
        p.with_pending_state(|s| {
            s.geometry = positioner.get_geometry();
            s.positioner = positioner;
        });
        self.unconstrain(&p);
        p.send_repositioned(token);
    }
    fn grab(&mut self, _: PopupSurface, _: WlSeat, _: Serial) {}
    fn title_changed(&mut self, _: ToplevelSurface) {
        self.river.touch();
    }
    fn app_id_changed(&mut self, _: ToplevelSurface) {
        self.river.touch();
    }
    fn parent_changed(&mut self, _: ToplevelSurface) {
        self.river.touch();
    }
    fn move_request(&mut self, t: ToplevelSurface, _: WlSeat, _: Serial) {
        self.finger_leads();
        self.window_asks(t.wl_surface(), crate::river::Ask::Move);
    }
    fn resize_request(&mut self, t: ToplevelSurface, _: WlSeat, _: Serial, edges: xdg_toplevel::ResizeEdge) {
        self.finger_leads();
        self.window_asks(t.wl_surface(), crate::river::Ask::Resize(edges as u32));
    }
    fn maximize_request(&mut self, t: ToplevelSurface) {
        self.window_asks(t.wl_surface(), crate::river::Ask::Maximize(true));
    }
    fn unmaximize_request(&mut self, t: ToplevelSurface) {
        self.window_asks(t.wl_surface(), crate::river::Ask::Maximize(false));
    }
    fn fullscreen_request(&mut self, t: ToplevelSurface, on: Option<WlOutput>) {
        let on =
            on.and_then(|o| Output::from_resource(&o)).and_then(|o| self.head_of_output(&o)).map(|n| self.heads[n].id);
        self.window_asks(t.wl_surface(), crate::river::Ask::Full(on));
    }
    fn unfullscreen_request(&mut self, t: ToplevelSurface) {
        self.window_asks(t.wl_surface(), crate::river::Ask::NotFull);
    }
    fn minimize_request(&mut self, t: ToplevelSurface) {
        self.window_asks(t.wl_surface(), crate::river::Ask::Minimize);
    }
}

impl XdgDecorationHandler for Minato {
    fn new_decoration(&mut self, t: ToplevelSurface) {
        self.request_mode(t, Mode::ServerSide);
    }
    fn request_mode(&mut self, t: ToplevelSurface, mode: Mode) {
        if let Some(w) = self.river.by_surface(t.wl_surface()) {
            w.deco = Some(mode);
        }
        self.river.touch();
    }
    fn unset_mode(&mut self, t: ToplevelSurface) {
        self.request_mode(t, Mode::ServerSide);
    }
}

impl WlrLayerShellHandler for Minato {
    fn shell_state(&mut self) -> &mut WlrLayerShellState {
        &mut self.layer_shell
    }
    fn new_layer_surface(&mut self, s: wlr_layer::LayerSurface, on: Option<WlOutput>, _: Layer, namespace: String) {
        with_states(s.wl_surface(), |s| {
            s.cached_state.get::<wlr_layer::LayerSurfaceCachedState>().pending().size = (0, 0).into()
        });
        // Without a window manager nobody places layer surfaces yet. Only Watari's curtain, a picture
        // of the last desktop (watari/src/still.rs), is let in: it covers everything in any case.
        if !self.river.takes_layers() && namespace != crate::unseen::CURTAIN {
            s.send_close();
            return;
        }
        let asked = on.map(|o| Output::from_resource(&o).and_then(|o| self.head_of_output(&o)));
        let n = match asked {
            // the screen it was meant for is gone
            Some(None) => return s.send_close(),
            Some(Some(n)) => n,
            None => self
                .heads
                .iter()
                .position(|h| h.id == self.default_head)
                .unwrap_or_else(|| self.head_at(self.pointer.current_location())),
        };
        let curtain = namespace == crate::unseen::CURTAIN;
        let _ = layer_map_for_output(&self.heads[n].output).map_layer(&LayerSurface::new(s, namespace));
        if curtain {
            self.beneath_may_draw();
        }
    }
    fn new_popup(&mut self, _: wlr_layer::LayerSurface, p: PopupSurface) {
        self.unconstrain(&p);
    }
    fn ack_configure(&mut self, _: WlSurface, _: LayerSurfaceConfigure) {}
    fn layer_destroyed(&mut self, s: wlr_layer::LayerSurface) {
        self.shown_anew = true;
        for h in &self.heads {
            let mut map = layer_map_for_output(&h.output);
            let gone = map.layers().find(|l| *l.layer_surface() == s).cloned();
            if let Some(l) = gone {
                map.unmap_layer(&l);
            }
        }
        self.layer_takes_keys();
        self.river.touch();
        self.redraw();
    }
}

impl SeatHandler for Minato {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;
    fn seat_state(&mut self) -> &mut SeatState<Self> {
        &mut self.seats
    }
    fn focus_changed(&mut self, seat: &Seat<Self>, to: Option<&WlSurface>) {
        let client = to.and_then(|s| s.client());
        set_data_device_focus(&self.dh, seat, client.clone());
        set_primary_focus(&self.dh, seat, client);
        self.caret_away();
        self.gear.hands.forget();
    }
    fn led_state_changed(&mut self, _: &Seat<Self>, leds: smithay::input::keyboard::LedState) {
        // a virtual keyboard has no LEDs
        if self.gear.hands.real() {
            self.gear.devices.lights(leds);
        }
    }
    fn cursor_image(&mut self, _: &Seat<Self>, image: CursorImageStatus) {
        if self.picture_waits(&image) {
            return;
        }
        self.cursor = image;
        self.redraw();
    }
}
impl TabletSeatHandler for Minato {
    fn tablet_tool_image(&mut self, _: &smithay::backend::input::TabletToolDescriptor, image: CursorImageStatus) {
        self.pen_picture(image);
    }
}
impl OutputHandler for Minato {}
impl SelectionHandler for Minato {
    type SelectionUserData = ();
}
impl DataDeviceHandler for Minato {
    fn data_device_state(&self) -> &DataDeviceState {
        &self.data_device
    }
}
impl ServerDndGrabHandler for Minato {}
impl PrimarySelectionHandler for Minato {
    fn primary_selection_state(&self) -> &PrimarySelectionState {
        &self.primary
    }
}
impl FractionalScaleHandler for Minato {
    fn new_fractional_scale(&mut self, s: WlSurface) {
        let scale = self.heads.get(self.head_at(self.pointer.current_location())).map_or(1.0, |h| h.scale());
        with_states(&s, |st| with_fractional_scale(st, |f| f.set_preferred_scale(scale)));
    }
}

smithay::delegate_compositor!(Minato);
smithay::delegate_shm!(Minato);
smithay::delegate_dmabuf!(Minato);
smithay::delegate_xdg_shell!(Minato);
smithay::delegate_xdg_decoration!(Minato);
smithay::delegate_layer_shell!(Minato);
smithay::delegate_seat!(Minato);
smithay::delegate_output!(Minato);
smithay::delegate_data_device!(Minato);
smithay::delegate_primary_selection!(Minato);
smithay::delegate_viewporter!(Minato);
smithay::delegate_fractional_scale!(Minato);
smithay::delegate_cursor_shape!(Minato);
smithay::delegate_single_pixel_buffer!(Minato);
smithay::delegate_presentation!(Minato);

#[cfg(test)]
mod surface_tests {
    use super::*;

    #[test]
    fn the_limit_counts_live_surfaces_only() {
        let mut slots = vec![true; SURFACES];
        assert!(!room_for_surface(&mut slots, |live| *live));
        slots[0] = false;
        assert!(room_for_surface(&mut slots, |live| *live));
        assert_eq!(slots.len(), SURFACES - 1);
    }
}
