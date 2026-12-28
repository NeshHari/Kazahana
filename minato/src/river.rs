//! The window manager's side: windows, their places and looks, and the
//! manage and render sequences River's protocol runs them in.
//!
//! Written from the protocol files alone. River itself is GPL, and none of its
//! source was read for this.
//!
//! Here is only what is known at any moment (`River`), and who may change it. Each file has the requests
//! of the protocol that change what it is about:
//!
//! - `turn.rs` runs the sequences, `windows.rs` has the windows and `nodes.rs` how they and the bars are stacked.
//! - `places.rs` sets windows moving at the end of a render sequence, `ghosts.rs` lets closed ones fade.
//! - `focus.rs` is who has the keyboard, `pointer.rs` the mouse and dragging, `bindings.rs` keys and buttons.
//! - `looks.rs` is corners, blur, shadows and movement, `units.rs` the numbers all these requests come in.

/// A global that does no more than this when a client binds it.
macro_rules! global {
    ($t:ty, |$q:ident, $obj:ident, $client:ident| $body:block) => {
        impl GlobalDispatch<$t, ()> for Minato {
            fn bind(
                $q: &mut Self,
                _: &DisplayHandle,
                $client: &Client,
                new: New<$t>,
                _: &(),
                init: &mut DataInit<'_, Self>,
            ) {
                let $obj = init.init(new, ());
                $body
            }
            crate::not_for_the_boxed!(());
        }
    };
}

mod bindings;
mod focus;
mod ghosts;
mod looks;
mod nodes;
mod places;
mod pointer;
mod turn;
mod units;
mod windows;

pub use ghosts::{Dress, Ghost};
pub use nodes::{Node, Shell};
pub use windows::{Ask, Win, kind, window_geometry};

use crate::Minato;
use crate::paint::Frost;
use crate::proto::{
    keys::river_xkb_bindings_seat_v1::RiverXkbBindingsSeatV1,
    layers::{river_layer_shell_output_v1::RiverLayerShellOutputV1, river_layer_shell_seat_v1::RiverLayerShellSeatV1},
    looks::minato_looks_v1::{self, MinatoLooksV1},
    wm::{
        river_output_v1::{self, RiverOutputV1},
        river_seat_v1::RiverSeatV1,
        river_window_manager_v1::RiverWindowManagerV1,
    },
};
use crate::spring::Spring;
use crate::typing::Key;
use bindings::{ButtonBind, KeyBind};
use looks::LayerLook;
use pointer::Op;
use smithay::utils::{Logical, Point, Rectangle};
use std::collections::HashMap;
use turn::{Gate, Phase};
use wayland_server::{Client, DataInit, Dispatch, DisplayHandle, Resource, protocol::wl_surface::WlSurface};

pub enum Target {
    Win(u64),
    Shell(u64),
    None,
}

/// What the window manager has been told about a screen.
#[derive(Default)]
pub struct HeadRiver {
    pub obj: Option<RiverOutputV1>,
    layer: Option<RiverLayerShellOutputV1>,
    told_place: Option<Rectangle<i32, Logical>>,
    told_area: Option<Rectangle<i32, Logical>>,
}

pub struct River {
    manager: Option<RiverWindowManagerV1>,
    told_locked: bool,
    seat: Option<RiverSeatV1>,
    layer_global: bool,
    layer_seat: Option<RiverLayerShellSeatV1>,
    keys_seat: Option<RiverXkbBindingsSeatV1>,
    looks: Vec<MinatoLooksV1>,
    phase: Phase,
    /// Render sequences finished since `minato/try` last asked for the number.
    pub rounds: u64,
    dirty: bool,
    dirty_sizes: bool,
    pub wins: Vec<Win>,
    pub shells: Vec<Shell>,
    pub order: Vec<Node>,
    pub next_order: Vec<Node>,
    pub ghosts: Vec<Ghost>,
    /// How far a swipe past the last workspace pulls every window, in screen heights.
    pub tug: Spring,
    last_id: u64,
    keys: Vec<KeyBind>,
    buttons: Vec<ButtonBind>,
    eat_next: bool,
    eaten: Option<Key>,
    watch: u32,
    pub mods: u32,
    /// Those that the window manager knows of. While the screen is locked it is told of none.
    told_mods: u32,
    focus: Option<Target>,
    warp: Option<Point<i32, Logical>>,
    start_op: bool,
    end_op: bool,
    pub op: Option<Op>,
    /// The last drag, for `LAST_STEPS` after its end.
    op_over: Option<Op>,
    /// For a bar without an exclusive zone: its height at the top and its width on the left.
    strip: (f64, f64),
    pub over: Option<u64>,
    told_pointer: (i32, i32),
    pub layer_focus: Option<(WlSurface, bool)>,
    told_layer_focus: u8,
    pub layer_looks: HashMap<String, LayerLook>,
    pub popup_blur: (f32, f64),
    pub frost: Frost,
    frost_by: Option<MinatoLooksV1>,
    popup_by: Option<MinatoLooksV1>,
    strip_by: Option<MinatoLooksV1>,
    /// While there is one, input that came after a bound key waits for the window manager's answer.
    pub gate: Option<Gate>,
    pub focused: Target,
}

impl River {
    pub fn new() -> Self {
        River {
            manager: None,
            told_locked: false,
            seat: None,
            layer_global: false,
            layer_seat: None,
            keys_seat: None,
            looks: vec![],
            phase: Phase::Idle,
            rounds: 0,
            dirty: false,
            dirty_sizes: false,
            wins: vec![],
            shells: vec![],
            order: vec![],
            next_order: vec![],
            ghosts: vec![],
            tug: Spring::default(),
            last_id: 0,
            keys: vec![],
            buttons: vec![],
            eat_next: false,
            eaten: None,
            watch: 0,
            mods: 0,
            told_mods: 0,
            focus: None,
            warp: None,
            start_op: false,
            end_op: false,
            op: None,
            op_over: None,
            strip: (0.0, 0.0),
            over: None,
            told_pointer: (i32::MIN, 0),
            layer_focus: None,
            told_layer_focus: 0,
            layer_looks: HashMap::new(),
            popup_blur: (0.0, 0.0),
            frost: Frost::default(),
            frost_by: None,
            popup_by: None,
            strip_by: None,
            gate: None,
            focused: Target::None,
        }
    }

    pub fn takes_layers(&self) -> bool {
        self.layer_global
    }

    pub fn id(&mut self) -> u64 {
        self.last_id += 1;
        self.last_id
    }

    pub fn win(&self, id: u64) -> Option<&Win> {
        self.wins.iter().find(|w| w.id == id)
    }
    pub fn win_mut(&mut self, id: u64) -> Option<&mut Win> {
        self.wins.iter_mut().find(|w| w.id == id)
    }
    pub fn by_surface(&mut self, s: &WlSurface) -> Option<&mut Win> {
        self.wins.iter_mut().find(|w| w.top.wl_surface() == s)
    }

    pub fn touch(&mut self) {
        self.dirty = true;
    }

    /// The window manager hears of a new window in the next manage sequence.
    pub fn announce(&mut self, id: u64) {
        if let Some(w) = self.wins.iter_mut().find(|w| w.id == id) {
            w.announced = true;
            self.dirty = true;
        }
    }

    /// The window manager has something to answer or still to hear.
    pub fn busy(&self) -> bool {
        self.phase != Phase::Idle || self.dirty || self.dirty_sizes
    }

    /// False if no window manager hears it.
    pub fn attention(&self, id: u64, call: minato_looks_v1::Call) -> bool {
        let Some(obj) = self.win(id).and_then(|w| w.obj.as_ref()) else { return false };
        // Only to the client that the window was announced to: no other knows the object.
        let hears = self.looks.iter().filter(|f| f.id().same_client_as(&obj.id()));
        hears.map(|f| f.attention(obj, call)).count() > 0
    }

    /// Tells where the text cursor is, or that there is none.
    pub fn caret(&self, at: Option<Rectangle<i32, Logical>>) {
        self.looks.iter().for_each(|f| match at {
            Some(a) => f.caret(a.loc.x, a.loc.y, a.size.w, a.size.h),
            None => f.no_caret(),
        });
    }
}
/// Only the window manager may bind keys and set positions. While there is none, any client may:
/// it may be about to become it.
fn may(q: &Minato, c: &Client) -> bool {
    q.river.manager.as_ref().is_none_or(|m| m.client().is_some_and(|m| m.id() == c.id()))
}
/// The same for requests that have nothing to do with windows. xmonad sends them on a second
/// connection, so this compares processes.
pub fn may_apart(q: &Minato, c: &Client) -> bool {
    let of = |c: &Client| c.get_credentials(&q.dh).ok().map(|c| c.pid);
    may(q, c) || q.river.manager.as_ref().and_then(|m| m.client()).is_some_and(|m| of(&m).is_some() && of(&m) == of(c))
}

impl Dispatch<RiverOutputV1, u32> for Minato {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &RiverOutputV1,
        _: river_output_v1::Request,
        _: &u32,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
    }
}
