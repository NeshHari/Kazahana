//! The keys and mouse buttons the window manager has bound: which binding a press belongs to, on any keyboard layout.
//! A press that no binding takes goes on to the window, see typing.rs.

use super::turn::Gate;
use super::{River, may};
use crate::Minato;
use crate::proto::{
    keys::river_xkb_binding_v1::{self, RiverXkbBindingV1},
    keys::river_xkb_bindings_seat_v1::{self, RiverXkbBindingsSeatV1},
    keys::river_xkb_bindings_v1::{self, RiverXkbBindingsV1},
    wm::river_pointer_binding_v1::{self, RiverPointerBindingV1},
    wm::river_seat_v1,
};
use crate::typing::Key;
use wayland_server::{Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource, backend::ClientId};

pub struct KeyBind {
    obj: RiverXkbBindingV1,
    sym: u32,
    mods: u32,
    on: bool,
    down: Option<Key>,
}
pub struct ButtonBind {
    pub(super) obj: RiverPointerBindingV1,
    pub(super) button: u32,
    pub(super) mods: u32,
    pub(super) on: bool,
    pub(super) down: bool,
}

fn mods_of(m: &smithay::input::keyboard::ModifiersState) -> u32 {
    m.shift as u32 | (m.ctrl as u32) << 2 | (m.alt as u32) << 3 | (m.logo as u32) << 6
}

const SHIFT: u32 = 1;

/// What bindings are matched against when a key goes down.
struct Press<'a> {
    /// The modifiers held, as river_seat_v1.modifiers.
    mods: u32,
    /// The keysyms on its lowest level, and the one it gives with everything held and locked.
    plain: &'a [u32],
    given: u32,
    /// Shift was needed for `given`.
    shift_used: bool,
    /// The digit of its position in the number row.
    digit: Option<u32>,
}

/// The digit of a key's position in the number row, from xkb's name for the key (AE01 to AE10). Keymaps
/// that programs make up for a virtual keyboard use other names; there only the keysyms count.
fn digit_at(name: &str) -> Option<u32> {
    let n: u32 = name.strip_prefix("AE")?.parse().ok()?;
    (1..=10).contains(&n).then(|| '0' as u32 + n % 10)
}

/// How well a binding fits a key: the lowest fits best, None does not fit. A press goes to one binding only.
///
/// 1. A digit with a modifier other than Shift goes by position: on a French keyboard the row gives digits
///    only with Shift, and M-1 and M-S-1 would be the same there.
/// 2. A keysym on the key's lowest level.
/// 3. The keysym it gives with Shift: first for a binding that has Shift too, then for one without.
/// 4. A digit by position, if no binding wants the sign on that key.
/// 5. The sign that a dead key makes with a space: ' and ` where they wait for a letter, as on "US, international".
fn fits(sym: u32, mods: u32, key: &Press<'_>) -> Option<u8> {
    let same = mods == key.mods;
    let place = same && key.digit == Some(sym);
    if place && mods & !SHIFT != 0 {
        Some(0)
    } else if same && key.plain.contains(&sym) {
        Some(1)
    } else if sym == key.given && same {
        Some(2)
    } else if sym == key.given && key.shift_used && mods == key.mods & !SHIFT {
        Some(3)
    } else if place {
        Some(4)
    } else {
        (same && key.plain.iter().any(|p| alone(*p) == Some(sym))).then_some(5)
    }
}

/// The sign of a dead key by itself, of those that bindings may have.
fn alone(dead: u32) -> Option<u32> {
    match dead {
        0xfe50 => Some('`' as u32),
        0xfe51 => Some('\'' as u32),
        _ => None,
    }
}

/// Keys whose bindings also work on a locked screen: volume, microphone, media and brightness.
fn harmless(sym: u32) -> bool {
    matches!(sym, 0x1008_ff02..=0x1008_ff03 | 0x1008_ff11..=0x1008_ff17 | 0x1008_ffb2)
}

impl River {
    /// Tells the window manager which modifiers are held, if one that it watches has changed: none while locked.
    pub(super) fn tell_modifiers(&mut self, locked: bool) -> bool {
        let now = if locked { 0 } else { self.mods };
        let old = std::mem::replace(&mut self.told_mods, now);
        let Some(s) = self.keys_seat.as_ref().filter(|_| (now ^ old) & self.watch != 0) else { return false };
        let of = river_seat_v1::Modifiers::from_bits_truncate;
        s.modifiers_update(of(old), of(now));
        true
    }
}

impl Minato {
    /// Presses and releases a bound key that need not be on any keyboard. False if it is not bound.
    pub fn press_for(&mut self, sym: u32) -> bool {
        let Some(k) = self.river.keys.iter().find(|k| k.on && k.sym == sym && k.mods == 0) else { return false };
        k.obj.pressed();
        k.obj.released();
        self.river.dirty = true;
        self.river.gate = Some(Gate::shut());
        true
    }

    /// Takes the modifiers of the keyboard in use. The window manager and the pointer's bindings go
    /// by these together with those held on all other keyboards.
    pub fn modifiers_are(&mut self, mods: &smithay::input::keyboard::ModifiersState) {
        let now = self.gear.hands.modifiers().fold(mods_of(mods), |all, m| all | mods_of(&m));
        let locked = self.lock.is_some();
        let r = &mut self.river;
        if now != r.mods {
            r.mods = now;
            if !locked && r.tell_modifiers(false) {
                r.dirty = true;
                r.gate = Some(Gate::shut());
            }
        }
    }

    /// A key: true if a binding took it.
    pub fn key_bound(
        &mut self,
        key: Key,
        down: bool,
        mods: &smithay::input::keyboard::ModifiersState,
        sym: &smithay::input::keyboard::KeysymHandle<'_>,
    ) -> bool {
        self.modifiers_are(mods);
        // a key binding goes by the modifiers of the key's own keyboard
        let now = mods_of(mods);
        let locked = self.lock.is_some();
        let r = &mut self.river;
        if !down {
            let mut took = false;
            for k in r.keys.iter_mut().filter(|k| k.down == Some(key)) {
                k.down = None;
                k.obj.released();
                took = true;
            }
            if r.eaten == Some(key) {
                r.eaten = None;
                took = true;
            }
            if took {
                r.dirty = true;
                r.gate = (!locked).then(Gate::shut);
            }
            return took;
        }
        let modified = sym.modified_sym();
        if modified.is_modifier_key() {
            return false;
        }
        for k in r.keys.iter().filter(|k| k.down.is_some()) {
            if k.obj.version() >= 2 {
                k.obj.stop_repeat();
                r.dirty = true;
            }
        }
        let plain: Vec<u32> = sym.raw_syms().iter().map(|s| s.raw()).collect();
        let (shift_used, digit) = {
            let x = sym.xkb().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            // SAFETY: the state is only read here, while its lock is held.
            let st = unsafe { x.state() };
            let map = st.get_keymap();
            (
                st.mod_index_is_consumed(sym.raw_code(), map.mod_get_index("Shift")),
                map.key_get_name(sym.raw_code()).and_then(digit_at),
            )
        };
        let press = Press { mods: now, plain: &plain, given: modified.raw(), shift_used, digit };
        // of two that fit equally well the older one
        let best = r
            .keys
            .iter_mut()
            .filter(|k| k.on && (!locked || harmless(k.sym)))
            .filter_map(|k| Some((fits(k.sym, k.mods, &press)?, k)))
            .min_by_key(|(n, _)| *n);
        let mut took = false;
        if let Some((_, k)) = best {
            k.down = Some(key);
            k.obj.pressed();
            took = true;
        }
        if !locked && std::mem::take(&mut r.eat_next) && !took {
            if let Some(s) = &r.keys_seat {
                s.ate_unbound_key();
            }
            r.eaten = Some(key);
            took = true;
        }
        if took {
            r.dirty = true;
            r.gate = (!locked).then(Gate::shut);
        }
        took
    }

    /// A mouse button: true if a binding took it.
    pub fn button_bound(&mut self, button: u32, down: bool) -> bool {
        let locked = self.lock.is_some();
        let r = &mut self.river;
        let mut took = false;
        for b in r.buttons.iter_mut().filter(|b| b.button == button) {
            if down && b.on && b.mods == r.mods && !locked {
                b.down = true;
                b.obj.pressed();
                took = true;
            } else if !down && b.down {
                b.down = false;
                b.obj.released();
                took = true;
            }
        }
        if took {
            r.dirty = true;
            r.gate = (!locked).then(Gate::shut);
        }
        took
    }
}

impl Dispatch<RiverPointerBindingV1, ()> for Minato {
    fn request(
        q: &mut Self,
        _: &Client,
        obj: &RiverPointerBindingV1,
        req: river_pointer_binding_v1::Request,
        _: &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        use river_pointer_binding_v1::Request::*;
        let Some(b) = q.river.buttons.iter_mut().find(|b| b.obj == *obj) else { return };
        match req {
            Enable => b.on = true,
            Disable => b.on = false,
            _ => {}
        }
    }
    fn destroyed(q: &mut Self, _: ClientId, obj: &RiverPointerBindingV1, _: &()) {
        q.river.buttons.retain(|b| b.obj != *obj);
    }
}
global!(RiverXkbBindingsV1, |_q, _obj, _c| {});

impl Dispatch<RiverXkbBindingsV1, ()> for Minato {
    fn request(
        q: &mut Self,
        c: &Client,
        _: &RiverXkbBindingsV1,
        req: river_xkb_bindings_v1::Request,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        use river_xkb_bindings_v1::Request::*;
        match req {
            GetXkbBinding { id, keysym, modifiers, .. } => {
                let obj = init.init(id, ());
                let mods = modifiers.into_result().ok().map_or(0, |m: river_seat_v1::Modifiers| m.bits());
                if may(q, c) {
                    q.river.keys.push(KeyBind { obj, sym: keysym, mods, on: false, down: None });
                }
            }
            GetSeat { id, .. } => {
                let obj = init.init(id, ());
                if may(q, c) {
                    q.river.keys_seat = Some(obj);
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<RiverXkbBindingV1, ()> for Minato {
    fn request(
        q: &mut Self,
        _: &Client,
        obj: &RiverXkbBindingV1,
        req: river_xkb_binding_v1::Request,
        _: &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        use river_xkb_binding_v1::Request::*;
        let Some(k) = q.river.keys.iter_mut().find(|k| k.obj == *obj) else { return };
        match req {
            Enable => k.on = true,
            Disable => k.on = false,
            _ => {}
        }
    }
    fn destroyed(q: &mut Self, _: ClientId, obj: &RiverXkbBindingV1, _: &()) {
        // a key that is still down must not reach a window when it comes up
        if let Some(key) = q.river.keys.iter().find(|k| k.obj == *obj).and_then(|k| k.down) {
            q.river.eaten = Some(key);
        }
        q.river.keys.retain(|k| k.obj != *obj);
    }
}

impl Dispatch<RiverXkbBindingsSeatV1, ()> for Minato {
    fn request(
        q: &mut Self,
        _: &Client,
        _: &RiverXkbBindingsSeatV1,
        req: river_xkb_bindings_seat_v1::Request,
        _: &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        use river_xkb_bindings_seat_v1::Request::*;
        match req {
            EnsureNextKeyEaten => q.river.eat_next = true,
            CancelEnsureNextKeyEaten => q.river.eat_next = false,
            ModifiersWatch { modifiers } => {
                q.river.watch = modifiers.into_result().ok().map_or(0, |m: river_seat_v1::Modifiers| m.bits())
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Which of these bindings has the key with this name, on this layout, with these keys held?
    fn bound(layout: &str, name: &str, held: &[&str], all: &[(char, u32)]) -> Option<(char, u32)> {
        use smithay::input::keyboard::xkb;
        let map = xkb::Keymap::new_from_names(
            &xkb::Context::new(xkb::CONTEXT_NO_FLAGS),
            "",
            "",
            layout,
            "",
            None,
            xkb::KEYMAP_COMPILE_NO_FLAGS,
        )
        .unwrap();
        let mut st = xkb::State::new(&map);
        let mut mods = 0;
        for h in held {
            st.update_key(map.key_by_name(*h).unwrap(), xkb::KeyDirection::Down);
            mods |= match *h {
                "LFSH" => SHIFT,
                "LCTL" => 4,
                "LWIN" => 64,
                // locked, not held
                "CAPS" => 0,
                _ => unreachable!(),
            };
        }
        let key = map.key_by_name(name).unwrap();
        let plain: Vec<u32> = map.key_get_syms_by_level(key, 0, 0).iter().map(|s| s.raw()).collect();
        let press = Press {
            mods,
            plain: &plain,
            given: st.key_get_one_sym(key).raw(),
            shift_used: st.mod_index_is_consumed(key, map.mod_get_index("Shift")),
            digit: map.key_get_name(key).and_then(digit_at),
        };
        all.iter().filter_map(|b| Some((fits(b.0 as u32, b.1, &press)?, *b))).min_by_key(|(n, _)| *n).map(|(_, b)| b)
    }

    #[test]
    fn a_digit_goes_by_its_place() {
        let all: Vec<(char, u32)> = ('0'..='9')
            .flat_map(|d| [(d, 64), (d, 65), (d, 68)])
            .chain("-=/;'`,.".chars().flat_map(|c| [(c, 64), (c, 65)]))
            .collect();
        for layout in [
            "us", "de", "fr", "be", "cz", "es", "gb", "ch", "tr", "hu", "sk", "lt", "no", "ru", "us(dvp)", "fr(bepo)",
            "fr(oss)",
        ] {
            for n in 1..=10 {
                let (name, digit) = (format!("AE{n:02}"), char::from_digit(n % 10, 10).unwrap());
                assert_eq!(bound(layout, &name, &["LWIN"], &all), Some((digit, 64)), "{layout}");
                assert_eq!(bound(layout, &name, &["LWIN", "LFSH"], &all), Some((digit, 65)), "{layout}");
                assert_eq!(bound(layout, &name, &["LCTL", "LWIN"], &all), Some((digit, 68)), "{layout}");
                assert_eq!(bound(layout, &name, &["CAPS", "LWIN", "LFSH"], &all), Some((digit, 65)), "{layout}");
            }
        }
    }

    #[test]
    fn a_sign_with_shift_only_where_nothing_else_is() {
        let slash = [('/', 64), ('/', 65)];
        assert_eq!(bound("de", "AE07", &["LWIN", "LFSH"], &slash), Some(('/', 65)));
        assert_eq!(bound("de", "AE07", &["LWIN", "LFSH"], &slash[..1]), Some(('/', 64)));
        assert_eq!(bound("de", "AE07", &["LWIN", "LFSH"], &[slash[0], slash[1], ('7', 65)]), Some(('7', 65)));
        assert_eq!(bound("us", "AB10", &["LWIN", "LFSH"], &[('?', 64), slash[0], slash[1]]), Some(('/', 65)));
        assert_eq!(bound("us", "AB10", &["LWIN", "LFSH"], &slash[..1]), None);
        assert_eq!(bound("us", "KP1", &["LWIN"], &[('1', 64)]), None);
    }

    #[test]
    fn a_dead_key_is_its_sign() {
        let all = [('\'', 64), ('\'', 65), ('`', 64)];
        for (name, held, want) in [
            ("AC11", &["LWIN"][..], Some(('\'', 64))),
            ("AC11", &["LWIN", "LFSH"], Some(('\'', 65))),
            ("TLDE", &["LWIN"], Some(('`', 64))),
            ("AC11", &[], None),
        ] {
            assert_eq!(bound("us(intl)", name, held, &all), want, "{name} {held:?}");
        }
        // Where both are on the keyboard the sign itself goes first.
        assert_eq!(bound("us", "AC11", &["LWIN"], &all), Some(('\'', 64)));
    }

    #[test]
    fn without_logo_a_key_is_what_is_on_it() {
        // where letters are read one by one
        assert_eq!(bound("fr", "AE06", &[], &[('6', 0), ('-', 0)]), Some(('-', 0)));
        assert_eq!(bound("fr", "AE06", &["LFSH"], &[('6', 0), ('-', 0)]), Some(('6', 0)));
        assert_eq!(bound("fr", "AE06", &[], &[('6', 0)]), Some(('6', 0)));
        assert_eq!(digit_at("K1"), None);
        assert_eq!((digit_at("AE11"), digit_at("AE00"), digit_at("AE10")), (None, None, Some('0' as u32)));
    }
}
