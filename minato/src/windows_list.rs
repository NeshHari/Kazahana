//! The window lists for other programs. ext-foreign-toplevel-list is for picking a window: grim -T,
//! the portal's chooser, lswt. wlr-foreign-toplevel-management adds states and actions for docks and
//! wlrctl. Actions are the window manager's business: it is asked where River's protocols have an
//! event for them, and the others are refused, with a line in the log.

pub use self::{dock::ZwlrForeignToplevelManagerV1, list::ExtForeignToplevelListV1};
use crate::Minato;
use crate::proto::looks::minato_looks_v1::Call;
use crate::river::{Ask, Win, kind};
use smithay::output::Output;
use smithay::wayland::{compositor::with_states, shell::xdg::XdgToplevelSurfaceData};
use std::collections::HashSet;
use wayland_protocols::ext::foreign_toplevel_list::v1::server::{
    ext_foreign_toplevel_handle_v1::{self as handle, ExtForeignToplevelHandleV1},
    ext_foreign_toplevel_list_v1 as list,
};
use wayland_protocols::xdg::shell::server::xdg_toplevel::State;
use wayland_protocols_wlr::foreign_toplevel::v1::server::{
    zwlr_foreign_toplevel_handle_v1::{self as dock_handle, ZwlrForeignToplevelHandleV1},
    zwlr_foreign_toplevel_manager_v1 as dock,
};
use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
    backend::{ClientId, ObjectId},
    protocol::{wl_output::WlOutput, wl_surface::WlSurface},
};

#[derive(Default)]
pub struct Lists {
    lists: Vec<List>,
    /// One for each handle that programs have.
    told: Vec<Told>,
    /// What was refused already, to log each only once.
    refused: HashSet<&'static str>,
}

struct List {
    obj: ListOf,
    /// The windows it was told of. A destroyed handle is not made again.
    known: Vec<u64>,
}

#[derive(PartialEq)]
enum ListOf {
    Names(ExtForeignToplevelListV1),
    Dock(ZwlrForeignToplevelManagerV1),
}

#[derive(PartialEq)]
enum Handle {
    Name(ExtForeignToplevelHandleV1),
    Dock(ZwlrForeignToplevelHandleV1),
}

struct Told {
    obj: Handle,
    list: ObjectId,
    id: u64,
    /// Nothing was sent on it yet.
    fresh: bool,
    about: About,
    on: Vec<WlOutput>,
}

/// What a handle says of its window.
#[derive(Clone, Default, PartialEq)]
struct About {
    title: String,
    app: String,
    /// Maximized, minimized, activated and fullscreen, in the order of the protocol's numbers.
    states: [bool; 4],
    parent: Option<u64>,
}

impl About {
    fn of(w: &Win, wins: &[Win]) -> About {
        let (title, app) = names(w.top.wl_surface());
        let states = &w.top.current_state().states;
        // River has no state for a minimised window: here it is one that went into the bar, not one
        // on another workspace.
        let away = w.look.hidden && w.motion.kind == kind::STRIP;
        About {
            title,
            app,
            states: [
                states.contains(State::Maximized),
                away,
                w.focused,
                w.full_on.is_some() || states.contains(State::Fullscreen),
            ],
            parent: w
                .top
                .parent()
                .and_then(|p| wins.iter().find(|w| w.mapped && *w.top.wl_surface() == p))
                .map(|w| w.id),
        }
    }
}

/// The states as the array that is sent. Version 1 has no fullscreen.
fn in_bytes(states: [bool; 4], version: u32) -> Vec<u8> {
    let known = if version >= 2 { 4 } else { 3 };
    (0..known).filter(|n| states[*n as usize]).flat_map(u32::to_ne_bytes).collect()
}

fn names(s: &WlSurface) -> (String, String) {
    with_states(s, |st| {
        let about = st
            .data_map
            .get::<XdgToplevelSurfaceData>()
            .map(|d| d.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
        about.map(|a| (a.title.clone().unwrap_or_default(), a.app_id.clone().unwrap_or_default())).unwrap_or_default()
    })
}

impl Minato {
    /// The identifier of a window in every protocol: the window manager gets the same one in
    /// river_window_v1.identifier, as that protocol asks.
    pub fn name_of(&self, id: u64) -> String {
        format!("{:x}-{id:x}", self.start_stamp)
    }

    /// Sends whatever changed since the last time.
    pub fn tell_lists(&mut self) {
        if self.lists.lists.is_empty() && self.lists.told.is_empty() {
            return;
        }
        let mut l = std::mem::take(&mut self.lists);
        let wins = &self.river.wins;
        l.told.retain(|t| {
            let there = wins.iter().any(|w| w.id == t.id && w.mapped);
            if !there {
                match &t.obj {
                    Handle::Name(o) => o.closed(),
                    Handle::Dock(o) => o.closed(),
                }
            }
            there
        });
        for list in &mut l.lists {
            list.known.retain(|id| wins.iter().any(|w| w.id == *id));
            for w in wins.iter().filter(|w| w.mapped) {
                if list.known.contains(&w.id) {
                    continue;
                }
                let (obj, of) = match &list.obj {
                    ListOf::Names(o) => {
                        let Some(new) = o.client().and_then(|c| {
                            c.create_resource::<ExtForeignToplevelHandleV1, u64, Minato>(&self.dh, 1, w.id).ok()
                        }) else {
                            continue;
                        };
                        o.toplevel(&new);
                        new.identifier(self.name_of(w.id));
                        (Handle::Name(new), o.id())
                    }
                    ListOf::Dock(o) => {
                        let Some(new) = o.client().and_then(|c| {
                            c.create_resource::<ZwlrForeignToplevelHandleV1, u64, Minato>(&self.dh, o.version(), w.id)
                                .ok()
                        }) else {
                            continue;
                        };
                        o.toplevel(&new);
                        (Handle::Dock(new), o.id())
                    }
                };
                list.known.push(w.id);
                l.told.push(Told { obj, list: of, id: w.id, fresh: true, about: About::default(), on: vec![] });
            }
        }
        let about: Vec<(u64, About)> = wins.iter().filter(|w| w.mapped).map(|w| (w.id, About::of(w, wins))).collect();
        let handles: Vec<(ObjectId, u64, ZwlrForeignToplevelHandleV1)> = l
            .told
            .iter()
            .filter_map(|t| match &t.obj {
                Handle::Dock(o) => Some((t.list.clone(), t.id, o.clone())),
                Handle::Name(_) => None,
            })
            .collect();
        for t in &mut l.told {
            let now = &about.iter().find(|a| a.0 == t.id).unwrap().1;
            let (title, app) = (t.fresh || t.about.title != now.title, t.fresh || t.about.app != now.app);
            match &t.obj {
                Handle::Name(o) => {
                    if title {
                        o.title(now.title.clone());
                    }
                    if app {
                        o.app_id(now.app.clone());
                    }
                    if title || app {
                        o.done();
                    }
                }
                Handle::Dock(o) => {
                    let mut some = title || app;
                    if title {
                        o.title(now.title.clone());
                    }
                    if app {
                        o.app_id(now.app.clone());
                    }
                    let on = self.seen_on(t.id, o);
                    // one the program has released needs no output_leave
                    t.on.retain(|s| s.is_alive());
                    for s in t.on.iter().filter(|s| !on.contains(s)) {
                        o.output_leave(s);
                        some = true;
                    }
                    for s in on.iter().filter(|s| !t.on.contains(s)) {
                        o.output_enter(s);
                        some = true;
                    }
                    t.on = on;
                    if t.fresh || t.about.states != now.states {
                        o.state(in_bytes(now.states, o.version()));
                        some = true;
                    }
                    if t.about.parent != now.parent && o.version() >= 3 {
                        o.parent(
                            handles
                                .iter()
                                .find(|(list, id, _)| *list == t.list && Some(*id) == now.parent)
                                .map(|h| &h.2),
                        );
                        some = true;
                    }
                    if some {
                        o.done();
                    }
                }
            }
            (t.fresh, t.about) = (false, now.clone());
        }
        self.lists = l;
    }

    /// The outputs a window can be seen on, as the client of `o` has bound them. None for a window on
    /// another workspace.
    fn seen_on(&self, id: u64, o: &ZwlrForeignToplevelHandleV1) -> Vec<WlOutput> {
        let (Some(w), Some(client)) = (self.river.win(id).filter(|w| !w.look.hidden), o.client()) else {
            return vec![];
        };
        self.heads
            .iter()
            .filter(|h| h.area().overlaps(w.goal()))
            .flat_map(|h| h.output.client_outputs(&client).collect::<Vec<_>>())
            .collect()
    }

    fn turn_down(&mut self, what: &'static str, why: &str) {
        if self.lists.refused.insert(what) {
            eprintln!("minato: refused from another program, {what}: {why}");
        }
    }

    /// A program asks something of another program's window. The window manager is told as if the
    /// window itself had asked.
    fn dock_asks(&mut self, id: u64, req: dock_handle::Request) {
        use dock_handle::Request::*;
        const NO_WORD: &str = "River's protocols have no event that tells the window manager";
        let (what, ask) = match req {
            SetMaximized => ("maximize a window", Ask::Maximize(true)),
            UnsetMaximized => ("unmaximize a window", Ask::Maximize(false)),
            SetMinimized => ("minimize a window", Ask::Minimize),
            SetFullscreen { output } => {
                let on = output
                    .and_then(|o| Output::from_resource(&o))
                    .and_then(|o| self.head_of_output(&o))
                    .map(|n| self.heads[n].id);
                ("make a window fullscreen", Ask::Full(on))
            }
            UnsetFullscreen => ("end a window's fullscreen", Ask::NotFull),
            Activate { .. } => {
                // minato_looks_v1 has an event for that: a person wants this window.
                if !self.river.attention(id, Call::Person) {
                    self.turn_down("activate a window", "no window manager listens for that");
                }
                return;
            }
            UnsetMinimized => return self.turn_down("unminimize a window", NO_WORD),
            Close => return self.turn_down("close a window", NO_WORD),
            // set_rectangle, where a minimised window flies to, is only a hint, and the bar has set it already
            _ => return,
        };
        let Some(w) = self.river.win(id) else { return };
        if w.obj.is_none() {
            return self.turn_down(what, "there is no window manager");
        }
        let s = w.top.wl_surface().clone();
        self.window_asks(&s, ask);
    }
}

impl GlobalDispatch<ExtForeignToplevelListV1, ()> for Minato {
    fn bind(
        q: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        new: New<ExtForeignToplevelListV1>,
        _: &(),
        init: &mut DataInit<'_, Self>,
    ) {
        let obj = ListOf::Names(init.init(new, ()));
        q.lists.lists.push(List { obj, known: vec![] });
        // After one roundtrip a program may count on having them all.
        q.tell_lists();
    }
    crate::not_for_the_boxed!(());
}
impl Dispatch<ExtForeignToplevelListV1, ()> for Minato {
    fn request(
        q: &mut Self,
        _: &Client,
        obj: &ExtForeignToplevelListV1,
        req: list::Request,
        _: &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        if let list::Request::Stop = req {
            q.lists.lists.retain(|l| l.obj != ListOf::Names(obj.clone()));
            obj.finished();
        }
    }
    fn destroyed(q: &mut Self, _: ClientId, obj: &ExtForeignToplevelListV1, _: &()) {
        q.lists.lists.retain(|l| l.obj != ListOf::Names(obj.clone()));
    }
}
impl Dispatch<ExtForeignToplevelHandleV1, u64> for Minato {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &ExtForeignToplevelHandleV1,
        _: handle::Request,
        _: &u64,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
    }
    fn destroyed(q: &mut Self, _: ClientId, obj: &ExtForeignToplevelHandleV1, _: &u64) {
        q.lists.told.retain(|t| t.obj != Handle::Name(obj.clone()));
    }
}

impl GlobalDispatch<ZwlrForeignToplevelManagerV1, ()> for Minato {
    fn bind(
        q: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        new: New<ZwlrForeignToplevelManagerV1>,
        _: &(),
        init: &mut DataInit<'_, Self>,
    ) {
        let obj = ListOf::Dock(init.init(new, ()));
        q.lists.lists.push(List { obj, known: vec![] });
        q.tell_lists();
    }
    crate::not_for_the_boxed!(());
}
impl Dispatch<ZwlrForeignToplevelManagerV1, ()> for Minato {
    fn request(
        q: &mut Self,
        _: &Client,
        obj: &ZwlrForeignToplevelManagerV1,
        req: dock::Request,
        _: &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        if let dock::Request::Stop = req {
            q.lists.lists.retain(|l| l.obj != ListOf::Dock(obj.clone()));
            obj.finished();
        }
    }
    fn destroyed(q: &mut Self, _: ClientId, obj: &ZwlrForeignToplevelManagerV1, _: &()) {
        q.lists.lists.retain(|l| l.obj != ListOf::Dock(obj.clone()));
    }
}
impl Dispatch<ZwlrForeignToplevelHandleV1, u64> for Minato {
    fn request(
        q: &mut Self,
        _: &Client,
        obj: &ZwlrForeignToplevelHandleV1,
        req: dock_handle::Request,
        id: &u64,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        if let dock_handle::Request::SetRectangle { width, height, .. } = req {
            if width < 0 || height < 0 {
                obj.post_error(dock_handle::Error::InvalidRectangle, "a size below zero");
            }
            return;
        }
        // the window may be gone already
        if q.river.win(*id).is_some() {
            q.dock_asks(*id, req);
        }
    }
    fn destroyed(q: &mut Self, _: ClientId, obj: &ZwlrForeignToplevelHandleV1, _: &u64) {
        q.lists.told.retain(|t| t.obj != Handle::Dock(obj.clone()));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn states_go_by_their_numbers() {
        let sent = |s, v| {
            super::in_bytes(s, v).chunks(4).map(|c| u32::from_ne_bytes(c.try_into().unwrap())).collect::<Vec<_>>()
        };
        assert_eq!(sent([true, false, true, true], 3), [0, 2, 3]);
        assert_eq!(sent([false, true, false, true], 1), [1], "version 1 has no fullscreen");
        assert!(sent([false; 4], 3).is_empty());
    }
}
