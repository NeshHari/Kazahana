//! How windows, bars and ghosts lie over each other, and the bars: surfaces of the window manager's own.

use super::River;
use super::units::spot;
use crate::Minato;
use crate::paint::Item;
use crate::proto::wm::{
    river_node_v1::{self, RiverNodeV1},
    river_shell_surface_v1::{self, RiverShellSurfaceV1},
};
use crate::spring::{Pull, Spring};
use smithay::utils::{Logical, Point};
use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, Resource, backend::ClientId, protocol::wl_surface::WlSurface,
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Node {
    Win(u64),
    Shell(u64),
    Ghost(u64),
}

/// The window manager's own surface, such as a tab bar or a frame round a window.
pub struct Shell {
    pub id: u64,
    pub surface: WlSurface,
    pub(super) obj: RiverShellSurfaceV1,
    pub(super) node: Option<RiverNodeV1>,
    pub(super) next_at: Point<i32, Logical>,
    pub at: Point<i32, Logical>,
    pub x: Spring,
    pub y: Spring,
    pub pull: Pull,
    pub(super) placed: bool,
    /// 1 when it has faded in. `fades` is the spring for that: the last one the bar had, because
    /// the window manager takes the spring away from a bar that is about to go.
    pub shown: Spring,
    pub fades: Pull,
    /// The bar as last drawn, relative to its corner, and the scale it was drawn at.
    pub last: Vec<Item>,
    pub last_scale: f64,
}

impl River {
    fn place(&mut self, node: Node, how: Option<(Node, bool)>, top: bool) {
        self.next_order.retain(|n| *n != node);
        let at = match how {
            Some((other, above)) => match self.next_order.iter().position(|n| *n == other) {
                Some(p) => p + above as usize,
                None => self.next_order.len(),
            },
            None if top => self.next_order.len(),
            None => 0,
        };
        self.next_order.insert(at, node);
    }
}

/// An object gets one node in its lifetime. False if it already has one.
pub(super) fn first_node<T>(slot: &mut Option<T>, node: T) -> bool {
    if slot.is_some() {
        return false;
    }
    *slot = Some(node);
    true
}

impl Dispatch<RiverNodeV1, Option<Node>> for Minato {
    fn request(
        q: &mut Self,
        _: &Client,
        _: &RiverNodeV1,
        req: river_node_v1::Request,
        node: &Option<Node>,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        use river_node_v1::Request::*;
        let Some(node) = *node else { return };
        let alive = match node {
            Node::Win(id) => q.river.win(id).is_some(),
            Node::Shell(id) => q.river.shells.iter().any(|s| s.id == id),
            Node::Ghost(_) => false,
        };
        if !alive {
            return;
        }
        let of = |n: &RiverNodeV1| n.data::<Option<Node>>().copied().flatten().filter(|o| *o != node);
        match req {
            SetPosition { x, y } => match node {
                Node::Win(id) => q.river.win_mut(id).into_iter().for_each(|w| w.next.at = spot(x, y)),
                Node::Shell(id) => {
                    q.river.shells.iter_mut().filter(|s| s.id == id).for_each(|s| s.next_at = spot(x, y))
                }
                Node::Ghost(_) => {}
            },
            PlaceTop => q.river.place(node, None, true),
            PlaceBottom => q.river.place(node, None, false),
            PlaceAbove { other } => {
                if let Some(o) = of(&other) {
                    q.river.place(node, Some((o, true)), true)
                }
            }
            PlaceBelow { other } => {
                if let Some(o) = of(&other) {
                    q.river.place(node, Some((o, false)), true)
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<RiverShellSurfaceV1, u64> for Minato {
    fn request(
        q: &mut Self,
        _: &Client,
        obj: &RiverShellSurfaceV1,
        req: river_shell_surface_v1::Request,
        id: &u64,
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        if let river_shell_surface_v1::Request::GetNode { id: new } = req {
            let node = init.init(new, Some(Node::Shell(*id)));
            if let Some(s) = q.river.shells.iter_mut().find(|s| s.id == *id)
                && !first_node(&mut s.node, node)
            {
                obj.post_error(river_shell_surface_v1::Error::NodeExists, "this shell surface already has a node");
            }
        }
    }
    fn destroyed(q: &mut Self, _: ClientId, _: &RiverShellSurfaceV1, id: &u64) {
        if let Some(n) = q.river.shells.iter().position(|s| s.id == *id) {
            q.bar_fades(n);
        }
        q.river.shells.retain(|s| s.id != *id);
        q.river.order.retain(|n| *n != Node::Shell(*id));
        q.river.next_order.retain(|n| *n != Node::Shell(*id));
        // The pointer may be over it and would keep its cursor.
        q.shown_anew = true;
        q.redraw();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_node_stays() {
        let mut slot = None;
        assert!(first_node(&mut slot, 1));
        assert!(!first_node(&mut slot, 2));
        assert_eq!(slot, Some(1));
    }
}
