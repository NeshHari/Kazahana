//! Holds keys back between the key that opens a launcher and the moment that launcher has the
//! keyboard. The window manager says when such a key was pressed (hold_keys in minato_looks_v1); from
//! then on keys wait, instead of going to the window below.
//!
//! Bindings and modifiers do not wait. A held key remembers the modifiers it was pressed with. If the
//! launcher is not there after a second, the keys go to the program they were typed over, or to none
//! if another one has the keyboard by then.

use crate::Minato;
use crate::typing::{Key, Typed};
use smithay::desktop::layer_map_for_output;
use smithay::input::keyboard::ModifiersState;
use std::time::{Duration, Instant};
use wayland_server::protocol::wl_surface::WlSurface;

/// The first start of a launcher on a busy machine has taken more than half of this.
const AT_MOST: Duration = Duration::from_secs(1);
/// Nobody types more than this in that time.
const MANY: usize = 256;

/// Never print this: it is what somebody typed.
pub struct Holding {
    name: String,
    since: Instant,
    /// What had the keyboard when it began.
    below: Option<WlSurface>,
    keys: Vec<Held>,
}

enum Held {
    Key(Key, bool, ModifiersState),
    /// A virtual keyboard whose keys wait here is gone or has another keymap. That comes after them.
    Typed(u32, Typed),
}

impl Minato {
    /// The layer surface of this name is about to open and to ask for the keyboard.
    pub fn hold_keys(&mut self, name: String) {
        if self.lock.is_some() || self.gear.holding.is_some() || matches!(self.river.layer_focus, Some((_, true))) {
            return;
        }
        let (since, below) = (Instant::now(), self.keyboard.current_focus());
        self.gear.holding = Some(Holding { name, since, below, keys: vec![] });
        let _ =
            self.handle.insert_source(calloop::timer::Timer::from_duration(AT_MOST), move |_, _, q: &mut Minato| {
                if q.gear.holding.as_ref().is_some_and(|h| h.since == since) {
                    q.held_goes_back();
                }
                calloop::timer::TimeoutAction::Drop
            });
    }

    /// True if this key waits: a press, and the release that belongs to it.
    pub fn key_waits(&mut self, key: Key, down: bool) -> bool {
        let mods = self.keyboard.modifier_state();
        let Some(h) = &mut self.gear.holding else { return false };
        let last = h.keys.iter().rev().find_map(|k| match k {
            Held::Key(k, down, _) if *k == key => Some(*down),
            _ => None,
        });
        if !down && last != Some(true) {
            return false;
        }
        if h.keys.len() >= MANY {
            self.held_goes_back();
            return false;
        }
        h.keys.push(Held::Key(key, down, mods));
        true
    }

    /// Queues a change to a virtual keyboard whose keys wait here, or returns it if none do.
    pub fn typed_waits(&mut self, id: u32, what: Typed) -> Option<Typed> {
        let Some(h) = &mut self.gear.holding else { return Some(what) };
        let ends = matches!(what, Typed::Keymap(_) | Typed::Gone);
        let after = h.keys.iter().any(|k| match k {
            Held::Key((hand, _), ..) => ends && *hand == id,
            Held::Typed(hand, _) => *hand == id,
        });
        if !after {
            return Some(what);
        }
        if h.keys.len() >= MANY {
            self.held_goes_back();
            return Some(what);
        }
        h.keys.push(Held::Typed(id, what));
        None
    }

    /// A layer surface got the keyboard: if it is the awaited one, it gets the keys.
    pub fn held_for_it(&mut self) {
        let (Some(h), Some((s, true))) = (&self.gear.holding, &self.river.layer_focus) else { return };
        if self
            .heads
            .iter()
            .any(|o| layer_map_for_output(&o.output).layers().any(|l| l.wl_surface() == s && l.namespace() == h.name))
        {
            self.held_goes();
        }
    }

    /// The launcher did not come. Whatever got the keyboard meanwhile was not typed at.
    fn held_goes_back(&mut self) {
        if self.gear.holding.as_ref().is_some_and(|h| h.below == self.keyboard.current_focus()) {
            self.held_goes();
        } else {
            self.held_is_dropped();
        }
    }

    fn held_goes(&mut self) {
        let Some(h) = self.gear.holding.take() else { return };
        let kb = self.keyboard.clone();
        for held in h.keys {
            match held {
                Held::Typed(id, what) => self.typed(id, what),
                Held::Key(key, down, then) if self.use_hand(key.0) => {
                    let now = kb.modifier_state();
                    self.modifiers_for_now(then);
                    self.key_goes_on(key, down, false);
                    self.modifiers_for_now(now);
                }
                Held::Key(..) => {}
            }
        }
    }

    /// The screens are locked, or another program has the keyboard: throws away what was typed. But a virtual keyboard that is gone or has
    /// another keymap still counts, or the keys it holds would never be released.
    pub fn held_is_dropped(&mut self) {
        let Some(h) = self.gear.holding.take() else { return };
        for held in h.keys {
            match held {
                Held::Typed(id, what) if !matches!(what, Typed::Key(..)) => self.typed(id, what),
                _ => {}
            }
        }
    }

    /// Tells only the program, not the window manager.
    fn modifiers_for_now(&mut self, m: ModifiersState) {
        let kb = self.keyboard.clone();
        if kb.modifier_state().serialized != m.serialized {
            let s = m.serialized;
            kb.update_mask(self, s.depressed, s.latched, s.locked, s.layout_effective);
        }
    }
}
