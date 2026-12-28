//! Virtual keyboards, zwp_virtual_keyboard_manager_v1: wtype, on-screen keyboards, remote desktops
//! and checks. Any program outside a sandbox may use one. Its keys take the path of real ones: the
//! window manager's bindings first, then the lock, the input method or the window.
//!
//! Each has its own keymap, often with only the keys it needs, so one keycode can be another key on
//! each. Each therefore gets a `Hand`, the state of one keyboard: a modifier held on one does not
//! change the letters of another. The real keyboards share a hand. Programs see the keymap of the hand
//! whose key came last. Only for the pointer do the modifiers of all hands count together.
//!
//! An input method also uses one, to give back keys it does not want. The window manager has seen
//! those already, so they go straight to the window.

pub use self::manager::ZwpVirtualKeyboardManagerV1;
use crate::Minato;
use crate::input::In;
use smithay::backend::input::{KeyState, Keycode};
use smithay::input::keyboard::{FilterResult, Hand, KeyboardTarget, KeysymHandle, LedState, ModifiersState};
use smithay::reexports::wayland_protocols_misc::zwp_virtual_keyboard_v1::server::{
    zwp_virtual_keyboard_manager_v1 as manager,
    zwp_virtual_keyboard_v1::{self as keyboard, ZwpVirtualKeyboardV1},
};
use smithay::utils::SERIAL_COUNTER;
use std::collections::{HashMap, HashSet};
use std::os::fd::OwnedFd;
use std::sync::atomic::{AtomicBool, Ordering};
use wayland_server::protocol::wl_keyboard::{KeyState as WlKeyState, KeymapFormat};
use wayland_server::{Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource, backend::ClientId};

/// The hand of all real keyboards.
pub const REAL: u32 = 0;
/// A key: its hand, and its keycode there, evdev's for the real keyboards.
pub type Key = (u32, u32);
/// The most keys that count as held on one keyboard.
const MOST: usize = 256;
const ESCAPE: u32 = 0xff1b;

/// What a program did on its keyboard. It is queued like all other input.
#[derive(Debug)]
pub enum Typed {
    Keymap(Box<Hand>),
    Key(u32, bool),
    /// Depressed, latched, locked, and the layout.
    Modifiers([u32; 4]),
    Gone,
}

#[derive(Default)]
pub struct Hands {
    last: u32,
    /// The hand whose keymap and keys the seat's keyboard has, and whether its keyboard is gone
    /// already. It is left in place until the next key: programs that look a key up late, as X11 ones
    /// do, would find another keymap.
    now: u32,
    gone: bool,
    /// All the other hands.
    rest: HashMap<u32, Hand>,
    /// Keyboards of the input method, and the keys each holds in which program.
    straight: HashMap<u32, HashSet<(ClientId, u32)>>,
}

impl Hands {
    pub fn real(&self) -> bool {
        self.now == REAL
    }

    /// The modifiers held on keyboards other than the one in use.
    pub fn modifiers(&self) -> impl Iterator<Item = ModifiersState> + '_ {
        self.rest.iter().filter(|(id, _)| !self.straight.contains_key(id)).map(|(_, h)| h.modifier_state())
    }

    /// The keyboard focus moved: the new window has not seen any of these keys pressed.
    pub fn forget(&mut self) {
        self.rest.values_mut().for_each(|h| h.forget_all());
    }

    /// The LEDs of the real keyboards while a virtual one is in use.
    pub fn real_lights(&self) -> Option<LedState> {
        self.rest.get(&REAL).map(|h| h.led_state())
    }

    fn there(&self, id: u32) -> bool {
        self.rest.contains_key(&id) || self.now == id && !self.gone
    }
}

/// Whether modifiers are held. Locked ones, such as caps lock, are not.
fn holds_any(m: ModifiersState) -> bool {
    let s = m.serialized;
    (s.depressed, s.latched) != (0, 0)
}

/// evdev's keycodes are eight below xkb's.
fn xkb(code: u32) -> Keycode {
    Keycode::new(code + 8)
}

/// The text of a keymap, up to its first NUL and to 1 MB, which is over ten times what a real one
/// has. It is read, not mapped, because the file may be shorter than its program says.
fn read_keymap(fd: OwnedFd, size: u32) -> std::io::Result<String> {
    use std::os::unix::fs::FileExt;
    let file = std::fs::File::from(fd);
    let mut bytes = vec![0; (size as usize).min(1 << 20)];
    let mut len = 0;
    while len < bytes.len() {
        // fails for a pipe, where a plain read could wait for ever
        match file.read_at(&mut bytes[len..], len as u64)? {
            0 => break,
            n => len += n,
        }
    }
    bytes.truncate(bytes[..len].iter().position(|b| *b == 0).unwrap_or(len));
    String::from_utf8(bytes).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}

/// Escape goes by its keycode on a real keyboard, whatever the layout, and by its keysym on a virtual one.
fn is_escape(key: Key, sym: &KeysymHandle<'_>) -> bool {
    if key.0 == REAL { key.1 == 1 } else { sym.raw_syms().iter().any(|s| s.raw() == ESCAPE) }
}

impl Minato {
    /// Switches the seat's keyboard to this hand. False if there is no such hand.
    pub fn use_hand(&mut self, id: u32) -> bool {
        let all = &mut self.gear.hands;
        if all.now == id {
            return !all.gone;
        }
        let Some(mut hand) = all.rest.remove(&id) else { return false };
        let kb = self.keyboard.clone();
        kb.exchange(self, &mut hand);
        let all = &mut self.gear.hands;
        let before = std::mem::replace(&mut all.now, id);
        if !std::mem::take(&mut all.gone) {
            all.rest.insert(before, hand);
        }
        true
    }

    /// A key of any keyboard. If no binding or hold takes it, `key_goes_on` passes it on.
    pub fn key(&mut self, hand: u32, code: u32, down: bool) {
        if !self.use_hand(hand) {
            return;
        }
        let (kb, key, at) = (self.keyboard.clone(), (hand, code), xkb(code));
        let state = if down { KeyState::Pressed } else { KeyState::Released };
        let (took, modified) = kb.input_intercept(self, at, state, |q, mods, sym| {
            let ours = q.way_out(key, down, is_escape(key, &sym), mods);
            let took = ours || !q.all_keys_for_it(down, &sym) && q.key_bound(key, down, mods, &sym);
            if took { FilterResult::Intercept(()) } else { FilterResult::Forward }
        });
        let took = matches!(took, FilterResult::Intercept(()));
        // Modifiers do not count as typing: logo may be held to drag a window.
        if down && !modified {
            self.key_was_used(!took);
        }
        if took || !modified && self.key_waits(key, down) {
            return;
        }
        self.key_goes_on(key, down, modified);
    }

    /// Passes a key that is no binding to the program or the input method.
    pub fn key_goes_on(&mut self, key: Key, down: bool, modified: bool) {
        let (kb, at) = (self.keyboard.clone(), xkb(key.1));
        let (time, serial) = (self.clock.now().as_millis(), SERIAL_COUNTER.next_serial());
        let state = if down { KeyState::Pressed } else { KeyState::Released };
        if down && !modified {
            self.gear.letters.insert(key);
        } else {
            self.gear.letters.remove(&key);
        }
        if down {
            // To the program each keycode is one key. If another hand holds this one, it is released
            // first, or the program would ignore the new press.
            let mut held = false;
            self.gear.hands.rest.values_mut().for_each(|h| held |= h.forget(at));
            if held {
                kb.input_forward(self, at, KeyState::Released, serial, time, false);
            }
        } else if !kb.is_forwarded(at) {
            // The program did not see it pressed, but has to know what it did to the modifiers.
            self.key_forgotten(key);
            if modified {
                kb.tell_modifiers(self);
            }
            return;
        }
        kb.input_forward(self, at, state, serial, time, modified);
        self.key_went_on(key, down, serial, time);
    }

    /// Handles what a program typed, now that its turn has come.
    pub fn typed(&mut self, id: u32, what: Typed) {
        let Some(what) = self.typed_waits(id, what) else { return };
        match what {
            Typed::Keymap(hand) => {
                // keys held so far belong to the old keymap
                if self.gear.hands.there(id) {
                    self.hand_away(id);
                }
                if self.gear.hands.now == id {
                    self.use_hand(REAL);
                }
                self.gear.hands.rest.insert(id, *hand);
            }
            Typed::Key(code, down) => {
                if !self.use_hand(id) {
                    return;
                }
                let held = self.keyboard.pressed_keys();
                // ignores a second press, and a release without a press
                if held.contains(&xkb(code)) != down && (!down || held.len() < MOST) {
                    self.key(id, code, down);
                }
            }
            Typed::Modifiers(all) => {
                let same = |h: &Hand| {
                    let s = h.modifier_state().serialized;
                    [s.depressed, s.latched, s.locked, s.layout_effective] == all
                };
                // Some programs send their modifiers once at the start. If they are unchanged, the
                // seat does not switch to this keyboard.
                if !self.gear.hands.rest.get(&id).is_some_and(same) && self.use_hand(id) {
                    self.set_modifiers(all);
                }
            }
            Typed::Gone => {
                if self.gear.hands.there(id) {
                    self.hand_away(id);
                }
            }
        }
    }

    fn set_modifiers(&mut self, [held, next, locked, layout]: [u32; 4]) {
        let kb = self.keyboard.clone();
        kb.update_mask(self, held, next, locked, layout);
        self.modifiers_are(&kb.modifier_state());
    }

    /// A virtual keyboard is gone or gets another keymap: releases all that is held on it.
    fn hand_away(&mut self, id: u32) {
        if self.gear.hands.rest.get(&id).is_some_and(|h| h.pressed_keys().is_empty() && !holds_any(h.modifier_state()))
        {
            self.gear.hands.rest.remove(&id);
            return;
        }
        if !self.use_hand(id) {
            return;
        }
        self.let_all_go();
        self.gear.hands.gone = true;
        // modifiers held on the real keyboards count again at once
        if self.gear.hands.rest.get(&REAL).is_some_and(|h| holds_any(h.modifier_state())) {
            self.use_hand(REAL);
        }
    }

    /// Releases every key and modifier of the hand in use.
    fn let_all_go(&mut self) {
        for code in self.keyboard.pressed_keys() {
            self.key(self.gear.hands.now, code.raw() - 8, false);
        }
        self.set_modifiers([0; 4]);
    }

    /// Passes what the input method types straight to the focused window.
    fn typed_straight(&mut self, id: u32, what: Typed) {
        let kb = self.keyboard.clone();
        if !self.gear.hands.straight.contains_key(&id) {
            // it was an ordinary virtual keyboard until its program grabbed the keys
            if self.gear.hands.now == id {
                self.let_all_go();
                self.use_hand(REAL);
            }
            self.gear.hands.straight.insert(id, HashSet::new());
            self.modifiers_are(&kb.modifier_state());
        }
        let mut focus = kb.current_focus();
        let client = focus.as_ref().and_then(|f| f.client());
        let hand = self.gear.hands.rest.remove(&id);
        match (what, hand) {
            (Typed::Keymap(hand), _) => _ = self.gear.hands.rest.insert(id, *hand),
            (Typed::Key(code, down), Some(hand)) => {
                kb.send_keymap(self, &focus.as_mut(), hand.keymap_file(), hand.modifier_state());
                if let Some(client) = client {
                    let held = self.gear.hands.straight.entry(id).or_default();
                    if !down {
                        held.remove(&(client.id(), code));
                    } else if held.len() < MOST {
                        held.insert((client.id(), code));
                    }
                    self.tell_key(&client, code, down);
                }
                self.gear.hands.rest.insert(id, hand);
            }
            (Typed::Modifiers([held, next, locked, layout]), Some(mut hand)) => {
                hand.update_mask(held, next, locked, layout);
                let mods = hand.modifier_state();
                if !kb.send_keymap(self, &focus.as_mut(), hand.keymap_file(), mods)
                    && let Some(f) = focus
                {
                    let seat = self.seat.clone();
                    f.modifiers(&seat, self, mods, SERIAL_COUNTER.next_serial());
                }
                self.gear.hands.rest.insert(id, hand);
            }
            _ => {}
        }
    }

    fn tell_key(&self, client: &Client, code: u32, down: bool) {
        let (time, state) =
            (self.clock.now().as_millis(), if down { WlKeyState::Pressed } else { WlKeyState::Released });
        self.keyboard
            .client_keyboards(client)
            .for_each(|k| k.key(SERIAL_COUNTER.next_serial().into(), time, code, state));
    }

    /// The keyboard is gone, or no longer the input method's. The focused program gets releases for
    /// the keys it holds from it.
    fn straight_away(&mut self, id: u32) {
        let Some(held) = self.gear.hands.straight.remove(&id) else { return };
        if let Some(client) = self.keyboard.current_focus().and_then(|f| f.client()) {
            held.iter().filter(|(c, _)| *c == client.id()).for_each(|(_, code)| self.tell_key(&client, *code, false));
        }
        if self.gear.hands.rest.get_mut(&id).is_some_and(|h| h.update_mask(0, 0, 0, 0)) {
            // the window still has the modifiers it was sent last
            let kb = self.keyboard.clone();
            kb.tell_modifiers(self);
        }
    }
}

impl GlobalDispatch<ZwpVirtualKeyboardManagerV1, ()> for Minato {
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        new: New<ZwpVirtualKeyboardManagerV1>,
        _: &(),
        init: &mut DataInit<'_, Self>,
    ) {
        init.init(new, ());
    }
    crate::not_for_the_boxed!(());
}
impl Dispatch<ZwpVirtualKeyboardManagerV1, ()> for Minato {
    fn request(
        q: &mut Self,
        _: &Client,
        _: &ZwpVirtualKeyboardManagerV1,
        req: manager::Request,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        // There is only one seat, whichever the request names.
        if let manager::Request::CreateVirtualKeyboard { id, .. } = req {
            q.gear.hands.last += 1;
            init.init(id, Made { id: q.gear.hands.last, keymap: AtomicBool::new(false) });
        }
    }
}

/// User data of a virtual keyboard: its hand, and whether it has had a keymap.
pub struct Made {
    id: u32,
    keymap: AtomicBool,
}

impl Dispatch<ZwpVirtualKeyboardV1, Made> for Minato {
    fn request(
        q: &mut Self,
        client: &Client,
        obj: &ZwpVirtualKeyboardV1,
        req: keyboard::Request,
        made: &Made,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        use keyboard::Request::*;
        if matches!(req, Key { .. } | Modifiers { .. }) && !made.keymap.load(Ordering::Relaxed) {
            obj.post_error(keyboard::Error::NoKeymap, "a key or modifiers before a keymap");
            return;
        }
        let what = match req {
            Keymap { format, fd, size } => {
                // An unusable keymap is ignored, and the old one stays.
                if format != KeymapFormat::XkbV1 as u32 {
                    return;
                }
                let Some(hand) = read_keymap(fd, size).ok().and_then(Hand::new) else { return };
                made.keymap.store(true, Ordering::Relaxed);
                Typed::Keymap(Box::new(hand))
            }
            Key { key, state, .. } if key <= u32::MAX - 8 => Typed::Key(key, state == 1),
            Modifiers { mods_depressed, mods_latched, mods_locked, group } => {
                Typed::Modifiers([mods_depressed, mods_latched, mods_locked, group])
            }
            _ => return,
        };
        if q.gives_keys_back(&client.id()) {
            q.typed_straight(made.id, what);
            return;
        }
        q.straight_away(made.id);
        // A new keymap is not user activity, so it does not go through `input`.
        if matches!(what, Typed::Keymap(_)) {
            q.waiting_input.push_back(In::Typed(made.id, what));
            q.release_input();
        } else {
            q.input(In::Typed(made.id, what));
        }
    }

    fn destroyed(q: &mut Self, _: ClientId, _: &ZwpVirtualKeyboardV1, made: &Made) {
        q.straight_away(made.id);
        q.waiting_input.push_back(In::Typed(made.id, Typed::Gone));
        q.release_input();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smithay::input::{
        Seat, SeatHandler, SeatState,
        keyboard::{KeyboardHandle, XkbConfig},
    };
    use smithay::utils::{IsAlive, Serial};
    use std::io::Write;

    /// Two keys, a letter and logo, on evdev keycodes.
    fn keymap(letter: &str, on: u32, logo: u32) -> String {
        format!(
            r#"xkb_keymap {{
            xkb_keycodes {{ minimum = 8; maximum = 255; <A> = {}; <L> = {}; }};
            xkb_types {{ virtual_modifiers None; type "ONE_LEVEL" {{ modifiers = none; map[none] = Level1; level_name[Level1] = "Any"; }}; }};
            xkb_compatibility {{ interpret Super_L {{ action = SetMods(modifiers = modMapMods); }}; }};
            xkb_symbols {{ key <A> {{ type = "ONE_LEVEL", [ {letter} ] }}; key <L> {{ type = "ONE_LEVEL", [ Super_L ] }}; modifier_map Mod4 {{ <L> }}; }};
            }};"#,
            on + 8,
            logo + 8
        )
    }

    struct Desk {
        seats: SeatState<Desk>,
        said: Vec<String>,
    }
    /// Records what a window would be sent.
    #[derive(Debug, Clone, PartialEq)]
    struct Window;
    impl IsAlive for Window {
        fn alive(&self) -> bool {
            true
        }
    }
    impl KeyboardTarget<Desk> for Window {
        fn enter(&self, _: &Seat<Desk>, d: &mut Desk, keys: Vec<KeysymHandle<'_>>, _: Serial) {
            d.said.push(format!("enter {}", keys.len()));
        }
        fn leave(&self, _: &Seat<Desk>, _: &mut Desk, _: Serial) {}
        fn key(&self, _: &Seat<Desk>, d: &mut Desk, key: KeysymHandle<'_>, state: KeyState, _: Serial, _: u32) {
            assert!(d.said.last().is_none_or(|s| s != "falls"), "as it was told to");
            d.said.push(format!("{:?} {}", key.modified_sym().key_char(), state == KeyState::Pressed));
        }
        fn modifiers(&self, _: &Seat<Desk>, d: &mut Desk, m: ModifiersState, _: Serial) {
            d.said.push(format!("logo {}", m.logo));
        }
    }
    impl SeatHandler for Desk {
        type KeyboardFocus = Window;
        type PointerFocus = wayland_server::protocol::wl_surface::WlSurface;
        type TouchFocus = wayland_server::protocol::wl_surface::WlSurface;
        fn seat_state(&mut self) -> &mut SeatState<Self> {
            &mut self.seats
        }
    }

    fn press(kb: &KeyboardHandle<Desk>, d: &mut Desk, code: u32, down: bool) {
        let state = if down { KeyState::Pressed } else { KeyState::Released };
        kb.input::<(), _>(d, xkb(code), state, SERIAL_COUNTER.next_serial(), 0, |_, _, _| FilterResult::Forward);
    }

    #[test]
    fn a_hand_has_its_own_keys_and_modifiers() {
        let mut d = Desk { seats: SeatState::new(), said: vec![] };
        let mut seat = d.seats.new_seat("one");
        let kb = seat.add_keyboard(XkbConfig::default(), 600, 25).expect("no keymaps here");
        kb.set_keymap_from_string(&mut d, keymap("a", 30, 125)).unwrap();
        kb.set_focus(&mut d, Some(Window), SERIAL_COUNTER.next_serial());
        press(&kb, &mut d, 125, true);
        press(&kb, &mut d, 30, true);
        d.said.clear();
        // the same number is another letter there, and the logo is not held
        let mut other = Hand::new(keymap("x", 30, 1)).unwrap();
        kb.exchange(&mut d, &mut other);
        assert_eq!(d.said, ["logo false"]);
        assert!(other.modifier_state().logo, "it rests with what it holds");
        assert!(kb.pressed_keys().is_empty() && !kb.is_forwarded(xkb(30)));
        assert!(other.forget(xkb(30)) && !other.forget(xkb(30)));
        d.said.clear();
        press(&kb, &mut d, 30, true);
        press(&kb, &mut d, 30, false);
        assert_eq!(d.said, ["Some('x') true", "Some('x') false"]);
        // back again
        d.said.clear();
        kb.exchange(&mut d, &mut other);
        assert_eq!(d.said, ["logo true"]);
        assert_eq!(kb.pressed_keys().len(), 2);
        assert!(!kb.is_forwarded(xkb(30)), "it was let go of for the window");
        assert!(kb.is_forwarded(xkb(125)));
    }

    #[test]
    fn modifiers_are_heard_without_a_key() {
        let mut d = Desk { seats: SeatState::new(), said: vec![] };
        let mut seat = d.seats.new_seat("one");
        let kb = seat.add_keyboard(XkbConfig::default(), 600, 25).expect("no keymaps here");
        kb.set_keymap_from_string(&mut d, keymap("a", 30, 125)).unwrap();
        kb.set_focus(&mut d, Some(Window), SERIAL_COUNTER.next_serial());
        d.said.clear();
        kb.update_mask(&mut d, 1 << 6, 0, 0, 0);
        kb.update_mask(&mut d, 1 << 6, 0, 0, 0);
        assert_eq!(d.said, ["logo true"], "said twice, told once");
        assert!(kb.modifier_state().logo);
        kb.update_mask(&mut d, 0, 0, 0, 0);
        // some send the key and then say so as well
        d.said.clear();
        press(&kb, &mut d, 125, true);
        kb.update_mask(&mut d, 1 << 6, 0, 0, 0);
        press(&kb, &mut d, 125, false);
        kb.update_mask(&mut d, 0, 0, 0, 0);
        assert_eq!(d.said, ["None true", "logo true", "None false", "logo false"]);
        // and some say it is not held while the key is
        press(&kb, &mut d, 125, true);
        kb.update_mask(&mut d, 0, 0, 0, 0);
        press(&kb, &mut d, 125, false);
        assert!(!kb.modifier_state().logo);
    }

    /// A panic while one program is served costs that program (vendor/MINATO.md), and must not break
    /// the next key.
    #[test]
    fn the_keyboard_outlives_a_fall() {
        let mut d = Desk { seats: SeatState::new(), said: vec![] };
        let mut seat = d.seats.new_seat("one");
        let kb = seat.add_keyboard(XkbConfig::default(), 600, 25).expect("no keymaps here");
        kb.set_keymap_from_string(&mut d, keymap("a", 30, 125)).unwrap();
        kb.set_focus(&mut d, Some(Window), SERIAL_COUNTER.next_serial());
        d.said.push("falls".into());
        let fall = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| press(&kb, &mut d, 30, true)));
        assert!(fall.is_err());
        d.said.clear();
        assert_eq!(kb.current_focus(), Some(Window));
        press(&kb, &mut d, 30, false);
        press(&kb, &mut d, 30, true);
        assert!(d.said.contains(&"Some('a') true".to_string()), "{:?}", d.said);
        assert!(!kb.is_grabbed());
    }

    #[test]
    fn a_keymap_is_read_as_far_as_it_goes() {
        let file = |bytes: &[u8]| {
            // SAFETY: a new file that nobody else has.
            let fd =
                unsafe { <OwnedFd as std::os::fd::FromRawFd>::from_raw_fd(libc::memfd_create(c"keymap".as_ptr(), 0)) };
            let mut f = std::fs::File::from(fd);
            f.write_all(bytes).unwrap();
            OwnedFd::from(f)
        };
        assert_eq!(read_keymap(file(b"map\0rest"), 8).unwrap(), "map");
        assert_eq!(read_keymap(file(b"map"), u32::MAX).unwrap(), "map", "shorter than was said");
        assert_eq!(read_keymap(file(b"map"), 0).unwrap(), "");
        assert!(read_keymap(file(&[0xff, 0xfe]), 2).is_err());
        assert!(Hand::new(String::new()).is_none() && Hand::new("nonsense".into()).is_none());
    }
}
