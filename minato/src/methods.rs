//! Input methods, for Chinese, Japanese and the like: a program such as fcitx5 gets the keys while a
//! text field has the focus, shows candidates beside the text, and commits what is written. The
//! window manager's bindings still come first, and the lock is out of its reach.
//!
//! Also shortcut inhibitors, for programs that want every key, such as remote desktops: the window
//! manager gets none then. Logo+Shift+Escape turns that off, and on again.
//!
//! Smithay speaks the protocols. Some requests are kept from it: those that would make it panic, a
//! second input method, which would silence the first, and grabs and text fields while locked.

use crate::Minato;
use crate::typing::Key;
use smithay::desktop::{
    PopupKind, PopupManager, WindowSurfaceType, layer_map_for_output, utils::bbox_from_surface_tree,
};
use smithay::input::keyboard::{KeysymHandle, ModifiersState};
use smithay::reexports::wayland_protocols::wp::text_input::zv3::server::{
    zwp_text_input_manager_v3::ZwpTextInputManagerV3,
    zwp_text_input_v3::{self as text, ZwpTextInputV3},
};
use smithay::reexports::wayland_protocols_misc::zwp_input_method_v2::server::{
    zwp_input_method_keyboard_grab_v2::{self as grab, ZwpInputMethodKeyboardGrabV2},
    zwp_input_method_manager_v2::{self as manager, ZwpInputMethodManagerV2},
    zwp_input_method_v2::{self as method, ZwpInputMethodV2},
    zwp_input_popup_surface_v2::{self as popup, ZwpInputPopupSurfaceV2},
};
use smithay::utils::{Logical, Point, Rectangle, Serial};
use smithay::wayland::{
    compositor::{get_parent, get_role},
    input_method::{
        INPUT_POPUP_SURFACE_ROLE, InputMethodHandler, InputMethodKeyboardUserData, InputMethodManagerGlobalData,
        InputMethodManagerState, InputMethodPopupSurfaceUserData, InputMethodUserData, PopupSurface,
    },
    keyboard_shortcuts_inhibit::{
        KeyboardShortcutsInhibitHandler, KeyboardShortcutsInhibitState, KeyboardShortcutsInhibitor,
        KeyboardShortcutsInhibitorSeat,
    },
    text_input::{TextInputManagerState, TextInputUserData},
};
use std::collections::{HashMap, HashSet};
use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, Resource,
    backend::{ClientId, ObjectId},
    delegate_dispatch, delegate_global_dispatch,
    protocol::{wl_keyboard::KeyState, wl_surface::WlSurface},
};

pub struct Methods {
    /// There is an input method, and it has grabbed the keyboard.
    there: bool,
    has_keys: bool,
    /// The client of the input method, once it has grabbed the keyboard.
    who: Option<ClientId>,
    /// Keys that a program saw pressed, and those Minato kept for itself (Logo+Shift+Escape).
    given: HashSet<Key>,
    ours: HashSet<Key>,
    inhibit: KeyboardShortcutsInhibitState,
    fields: HashMap<ObjectId, Field>,
    /// The active text field, and its cursor rectangle on the desktop.
    caret: Option<(ObjectId, Rectangle<i32, Logical>)>,
}

/// The state of a text field. What `next_*` holds counts from the next commit on.
#[derive(Default)]
struct Field {
    on: bool,
    at: Option<Rectangle<i32, Logical>>,
    next_on: Option<bool>,
    next_at: Option<Rectangle<i32, Logical>>,
}

impl Field {
    /// Applies the pending state. Returns the cursor rectangle on the surface, if the field is
    /// enabled and has set one.
    fn commit(&mut self) -> Option<Rectangle<i32, Logical>> {
        if let Some(on) = self.next_on.take() {
            // each enable starts without a rectangle
            (self.on, self.at) = (on, None);
        }
        self.at = self.next_at.take().or(self.at);
        self.at.filter(|_| self.on)
    }
}

impl Methods {
    pub fn new(dh: &DisplayHandle) -> Self {
        InputMethodManagerState::new::<Minato, _>(dh, crate::door::not_boxed);
        TextInputManagerState::new::<Minato>(dh);
        Methods {
            there: false,
            has_keys: false,
            who: None,
            given: HashSet::new(),
            ours: HashSet::new(),
            inhibit: KeyboardShortcutsInhibitState::new::<Minato>(dh),
            fields: HashMap::new(),
            caret: None,
        }
    }
}

impl Minato {
    fn wants_all_keys(&self) -> Option<KeyboardShortcutsInhibitor> {
        let mut s = self.keyboard.current_focus().filter(|_| self.lock.is_none())?;
        loop {
            if let Some(i) = self.seat.keyboard_shortcuts_inhibitor_for_surface(&s) {
                return Some(i);
            }
            s = get_parent(&s)?;
        }
    }

    /// Whether this key goes to a program that inhibits shortcuts. Releases still reach a binding
    /// that is held, and the window manager always sees modifiers.
    pub fn all_keys_for_it(&self, down: bool, sym: &KeysymHandle<'_>) -> bool {
        down && !sym.modified_sym().is_modifier_key() && self.wants_all_keys().is_some_and(|i| i.is_active())
    }

    /// Logo+Shift+Escape turns the inhibitor off and on. True if this was it.
    pub fn way_out(&mut self, key: Key, down: bool, escape: bool, mods: &ModifiersState) -> bool {
        if !down {
            return self.gear.methods.ours.remove(&key);
        }
        if !escape || !mods.logo || !mods.shift || mods.ctrl || mods.alt {
            return false;
        }
        let Some(i) = self.wants_all_keys() else { return false };
        if i.is_active() {
            i.inactivate()
        } else {
            i.activate()
        }
        self.gear.methods.ours.insert(key)
    }

    /// A key that is no binding was passed to the program or the input method. A program that saw
    /// the press also has to see the release, or it repeats the key for ever.
    pub fn key_went_on(&mut self, key: Key, down: bool, serial: Serial, time: u32) {
        let grabbed = self.keyboard.is_grabbed();
        if down && !grabbed {
            self.gear.methods.given.insert(key);
        }
        if !down
            && self.gear.methods.given.remove(&key)
            && grabbed
            && let Some(client) = self.keyboard.current_focus().and_then(|f| f.client())
        {
            self.keyboard.client_keyboards(&client).for_each(|k| k.key(serial.into(), time, key.1, KeyState::Released));
        }
    }

    /// The release of a key that the focused program never saw pressed.
    pub fn key_forgotten(&mut self, key: Key) {
        self.gear.methods.given.remove(&key);
    }

    /// Whether this client is the input method, giving back keys that it was given. An on-screen
    /// keyboard that never grabbed the keys types like any other program.
    pub fn gives_keys_back(&self, client: &ClientId) -> bool {
        self.gear.methods.who.as_ref() == Some(client)
    }

    /// Ends the input method's grab: the lock needs the keys, or the input method is gone.
    pub fn method_away(&mut self) {
        self.caret_away();
        if self.gear.methods.has_keys {
            let kb = self.keyboard.clone();
            kb.unset_grab(self);
        }
    }

    /// The input method's popup has another size, or its first.
    pub fn method_shows(&mut self, s: &WlSurface) {
        if get_role(s) != Some(INPUT_POPUP_SURFACE_ROLE) {
            return;
        }
        if let Some(PopupKind::InputMethod(p)) = self.popups.find_popup(s) {
            self.beside_the_text(&p);
        }
    }

    /// Takes in what a text field said. The window manager hears where its cursor is (text_cursor).
    fn field_says(
        &mut self,
        obj: &ZwpTextInputV3,
        on: Option<bool>,
        at: Option<Rectangle<i32, Logical>>,
        commit: bool,
    ) {
        let f = self.gear.methods.fields.entry(obj.id()).or_default();
        (f.next_on, f.next_at) = (on.or(f.next_on), at.or(f.next_at));
        if !commit {
            return;
        }
        let line = f.commit();
        let surface = self.keyboard.current_focus().filter(|s| s.id().same_client_as(&obj.id()));
        let line = line.zip(surface.and_then(|s| self.corner_of(&s))).map(|(line, corner)| {
            let far = |a: i32, b: i32| a.saturating_add(b);
            Rectangle::new((far(line.loc.x, corner.x), far(line.loc.y, corner.y)).into(), line.size)
        });
        match (line, &self.gear.methods.caret) {
            // one field at a time, as for the input method
            (_, Some((id, _))) if *id != obj.id() => {}
            (Some(line), _) => self.caret_is(Some((obj.id(), line))),
            (None, _) => self.caret_is(None),
        }
    }

    fn caret_is(&mut self, now: Option<(ObjectId, Rectangle<i32, Logical>)>) {
        let was = std::mem::replace(&mut self.gear.methods.caret, now).map(|c| c.1);
        if was != self.caret() {
            self.river.caret(self.caret());
        }
    }

    pub fn caret(&self) -> Option<Rectangle<i32, Logical>> {
        self.gear.methods.caret.as_ref().map(|c| c.1)
    }

    /// The keyboard focus moved. A field in the new window has to enable itself.
    pub fn caret_away(&mut self) {
        self.gear.methods.fields.values_mut().for_each(|f| *f = Field::default());
        self.caret_is(None);
    }

    /// Where the origin of a surface is on the desktop.
    fn corner_of(&self, s: &WlSurface) -> Option<Point<i32, Logical>> {
        if let Some(w) = self.river.wins.iter().find(|w| w.top.wl_surface() == s) {
            return Some(w.goal().loc - crate::river::window_geometry(s).loc);
        }
        if let Some(s) = self.river.shells.iter().find(|x| x.surface == *s) {
            return Some(s.at);
        }
        let h = &self.heads[self.head_of_layer(s)?];
        let map = layer_map_for_output(&h.output);
        let l = map.layer_for_surface(s, WindowSurfaceType::TOPLEVEL)?;
        Some(map.layer_geometry(l)?.loc + h.output.current_location())
    }

    /// Places the popup under the text cursor, or over it where there is no room, and never beyond
    /// the edge of the screen.
    fn beside_the_text(&mut self, p: &PopupSurface) {
        let Some(corner) = p.get_parent().and_then(|p| self.corner_of(&p.surface)) else { return };
        let mut line = p.text_input_rectangle();
        line.loc += corner;
        let Some(h) = self.heads.get(self.head_at(line.loc.to_f64())) else { return };
        let size = bbox_from_surface_tree(p.wl_surface(), (0, 0)).size;
        h.output.enter(p.wl_surface());
        crate::head::tell_scale(p.wl_surface(), &h.output);
        p.set_location(beside(line, size, h.area()) - corner);
        self.redraw();
    }
}

fn beside(
    line: Rectangle<i32, Logical>,
    size: smithay::utils::Size<i32, Logical>,
    room: Rectangle<i32, Logical>,
) -> Point<i32, Logical> {
    let (right, bottom) = (room.loc.x + room.size.w, room.loc.y + room.size.h);
    let under = line.loc.y + line.size.h;
    let y = if under + size.h <= bottom { under } else { line.loc.y - size.h };
    (line.loc.x.min(right - size.w).max(room.loc.x), y.max(room.loc.y)).into()
}

/// Smithay may hold its lock on the input method during these calls: asking for it would deadlock.
impl InputMethodHandler for Minato {
    fn new_popup(&mut self, p: PopupSurface) {
        let _ = self.popups.track_popup(PopupKind::from(p.clone()));
        // Smithay sends the rectangle only the next time the text cursor moves
        let line = p.text_input_rectangle();
        p.surface_role.text_input_rectangle(line.loc.x, line.loc.y, line.size.w, line.size.h);
        self.beside_the_text(&p);
    }
    fn dismiss_popup(&mut self, p: PopupSurface) {
        if let Some(parent) = p.get_parent().map(|p| p.surface.clone()) {
            let _ = PopupManager::dismiss_popup(&parent, &PopupKind::from(p));
        }
        self.redraw();
    }
    fn popup_repositioned(&mut self, p: PopupSurface) {
        self.beside_the_text(&p);
    }
    fn parent_geometry(&self, parent: &WlSurface) -> Rectangle<i32, Logical> {
        // For a window only the offset of its geometry, which is its shadow, is needed. Smithay
        // would take a size for the popup's.
        let window = self.river.wins.iter().any(|w| w.top.wl_surface() == parent);
        Rectangle::new(if window { crate::river::window_geometry(parent).loc } else { (0, 0).into() }, (0, 0).into())
    }
}

/// User data of an object that Minato answers itself, and that does nothing.
pub struct Idle;

impl Dispatch<ZwpInputMethodManagerV2, ()> for Minato {
    fn request(
        q: &mut Self,
        client: &Client,
        obj: &ZwpInputMethodManagerV2,
        req: manager::Request,
        data: &(),
        dh: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        match req {
            manager::Request::GetInputMethod { input_method, .. } if q.gear.methods.there => {
                init.init(input_method, Idle).unavailable()
            }
            req => {
                q.gear.methods.there |= matches!(req, manager::Request::GetInputMethod { .. });
                <InputMethodManagerState as Dispatch<ZwpInputMethodManagerV2, (), Minato>>::request(
                    q, client, obj, req, data, dh, init,
                );
            }
        }
    }
}
impl Dispatch<ZwpInputMethodV2, InputMethodUserData<Minato>> for Minato {
    fn request(
        q: &mut Self,
        client: &Client,
        obj: &ZwpInputMethodV2,
        req: method::Request,
        data: &InputMethodUserData<Minato>,
        dh: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        match req {
            method::Request::GrabKeyboard { keyboard } if q.lock.is_some() || q.gear.methods.has_keys => {
                _ = init.init(keyboard, Idle)
            }
            req => {
                if matches!(req, method::Request::GrabKeyboard { .. }) {
                    q.gear.methods.has_keys = true;
                    q.gear.methods.who = Some(client.id());
                }
                <InputMethodManagerState as Dispatch<ZwpInputMethodV2, InputMethodUserData<Minato>, Minato>>::request(
                    q, client, obj, req, data, dh, init,
                );
            }
        }
    }
    fn destroyed(q: &mut Self, client: ClientId, obj: &ZwpInputMethodV2, data: &InputMethodUserData<Minato>) {
        q.gear.methods.there = false;
        q.gear.methods.who = None;
        // it may not have released its grab
        q.method_away();
        <InputMethodManagerState as Dispatch<ZwpInputMethodV2, InputMethodUserData<Minato>, Minato>>::destroyed(
            q, client, obj, data,
        );
        q.redraw();
    }
}
impl Dispatch<ZwpInputMethodKeyboardGrabV2, InputMethodKeyboardUserData<Minato>> for Minato {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &ZwpInputMethodKeyboardGrabV2,
        _: grab::Request,
        _: &InputMethodKeyboardUserData<Minato>,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
    }
    fn destroyed(
        q: &mut Self,
        client: ClientId,
        obj: &ZwpInputMethodKeyboardGrabV2,
        data: &InputMethodKeyboardUserData<Minato>,
    ) {
        q.gear.methods.has_keys = false;
        <InputMethodManagerState as Dispatch<
            ZwpInputMethodKeyboardGrabV2,
            InputMethodKeyboardUserData<Minato>,
            Minato,
        >>::destroyed(q, client, obj, data);
    }
}
impl Dispatch<ZwpInputMethodV2, Idle> for Minato {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &ZwpInputMethodV2,
        req: method::Request,
        _: &Idle,
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        match req {
            method::Request::GrabKeyboard { keyboard } => _ = init.init(keyboard, Idle),
            method::Request::GetInputPopupSurface { id, .. } => _ = init.init(id, Idle),
            _ => {}
        }
    }
}
impl Dispatch<ZwpInputMethodKeyboardGrabV2, Idle> for Minato {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &ZwpInputMethodKeyboardGrabV2,
        _: grab::Request,
        _: &Idle,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
    }
}
impl Dispatch<ZwpInputPopupSurfaceV2, Idle> for Minato {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &ZwpInputPopupSurfaceV2,
        _: popup::Request,
        _: &Idle,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
    }
}

impl Dispatch<ZwpTextInputV3, TextInputUserData> for Minato {
    fn request(
        q: &mut Self,
        client: &Client,
        obj: &ZwpTextInputV3,
        req: text::Request,
        data: &TextInputUserData,
        dh: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        let fine = match &req {
            // Smithay unwraps these enums
            text::Request::SetTextChangeCause { cause } => cause.into_result().is_ok(),
            text::Request::SetContentType { hint, purpose } => {
                hint.into_result().is_ok() && purpose.into_result().is_ok()
            }
            // No input method at the lock. Smithay still counts the commits.
            text::Request::Enable => q.lock.is_none(),
            _ => true,
        };
        if fine {
            match &req {
                text::Request::Enable => q.field_says(obj, Some(true), None, false),
                text::Request::Disable => q.field_says(obj, Some(false), None, false),
                text::Request::SetCursorRectangle { x, y, width, height } => {
                    let line = Rectangle::new((*x, *y).into(), ((*width).max(0), (*height).max(0)).into());
                    q.field_says(obj, None, Some(line), false)
                }
                text::Request::Commit => q.field_says(obj, None, None, true),
                _ => {}
            }
            <TextInputManagerState as Dispatch<ZwpTextInputV3, TextInputUserData, Minato>>::request(
                q, client, obj, req, data, dh, init,
            );
        }
    }
    fn destroyed(q: &mut Self, client: ClientId, obj: &ZwpTextInputV3, data: &TextInputUserData) {
        q.gear.methods.fields.remove(&obj.id());
        if q.gear.methods.caret.as_ref().is_some_and(|c| c.0 == obj.id()) {
            q.caret_is(None);
        }
        <TextInputManagerState as Dispatch<ZwpTextInputV3, TextInputUserData, Minato>>::destroyed(q, client, obj, data);
    }
}

delegate_global_dispatch!(Minato: [ZwpInputMethodManagerV2: InputMethodManagerGlobalData] => InputMethodManagerState);
delegate_dispatch!(Minato: [ZwpInputPopupSurfaceV2: InputMethodPopupSurfaceUserData] => InputMethodManagerState);
delegate_global_dispatch!(Minato: [ZwpTextInputManagerV3: ()] => TextInputManagerState);
delegate_dispatch!(Minato: [ZwpTextInputManagerV3: ()] => TextInputManagerState);

impl KeyboardShortcutsInhibitHandler for Minato {
    fn keyboard_shortcuts_inhibit_state(&mut self) -> &mut KeyboardShortcutsInhibitState {
        &mut self.gear.methods.inhibit
    }
    fn new_inhibitor(&mut self, i: KeyboardShortcutsInhibitor) {
        i.activate();
    }
}
smithay::delegate_keyboard_shortcuts_inhibit!(Minato);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_says_where_it_is_written() {
        let at = |x| Rectangle::new((x, 50).into(), (2, 20).into());
        let mut f = Field { next_at: Some(at(40)), ..Default::default() };
        assert_eq!(f.commit(), None, "nobody writes in it yet");
        (f.next_on, f.next_at) = (Some(true), Some(at(41)));
        assert_eq!(f.commit(), Some(at(41)));
        assert_eq!(f.commit(), Some(at(41)), "said once, it holds");
        f.next_at = Some(at(60));
        assert_eq!(f.commit(), Some(at(60)));
        f.next_on = Some(false);
        assert_eq!(f.commit(), None);
        f.next_on = Some(true);
        assert_eq!(f.commit(), None, "a new time: it has to say so again");
    }

    #[test]
    fn what_it_shows_stays_on_the_screen() {
        let room = Rectangle::new((100, 0).into(), (1000, 800).into());
        let at = |x, y| beside(Rectangle::new((x, y).into(), (2, 20).into()), (200, 100).into(), room);
        assert_eq!(at(300, 300), (300, 320).into());
        assert_eq!(at(300, 750), (300, 650).into());
        assert_eq!(at(1050, 300), (900, 320).into());
        assert_eq!(at(50, 300), (100, 320).into());
    }
}
