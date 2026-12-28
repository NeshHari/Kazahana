//! Caps Lock as Hyper: while it is held, Ctrl, Super, Alt and Shift are held together. `keyboard hyper caps`
//! or `keyboard hyper escape` in the settings (devices.rs) turns it on; the word is what a tap does.
//!
//! The keymap does the holding, with rules of ours in ~/.config/xkb that Watari writes. It also turns caps
//! lock off again by a tap. It cannot turn it on by one, since a keymap does not know a tap from a hold
//! before the key comes up. That, and Escape, are done here.

use crate::Minato;
use crate::typing::REAL;
use smithay::input::keyboard::XkbConfig;
use std::time::Duration;

/// Our keymap's rules, and the option that makes Caps Lock Hyper.
const RULES: &str = "kazahana";
const OPTION: &str = "kazahana:hyper";
/// The key, as evdev counts. xkb counts from eight.
pub const CAPS: u32 = 58;
const CAPS_LOCK: u32 = 0xffe5;
/// Held for longer, it was no tap. The island shows its letters soon after this.
const TAP: Duration = Duration::from_millis(400);

pub struct Hyper {
    escape: bool,
    /// When the key went down, and whether caps lock was on, as long as nothing else was pressed.
    alone: Option<(Duration, bool)>,
}

/// The options with ours, which comes last and so wins over none of them: it is only added where the key
/// is still Caps Lock with all the others.
fn with_ours(own: Option<String>) -> String {
    own.filter(|o| !o.is_empty()).map_or(OPTION.into(), |o| format!("{o},{OPTION}"))
}

impl Minato {
    /// After the keymap was set: makes Caps Lock Hyper, if that is wanted and the user has not given the key
    /// another meaning.
    pub fn make_hyper(&mut self, wanted: &str, config: XkbConfig<'_>) {
        self.gear.hyper = None;
        if wanted.is_empty() || !config.rules.is_empty() || !self.caps_is_plain() {
            return;
        }
        let own = config.options.clone().or_else(|| std::env::var("XKB_DEFAULT_OPTIONS").ok());
        match self
            .keyboard
            .clone()
            .set_xkb_config(self, XkbConfig { rules: RULES, options: Some(with_ours(own)), ..config })
        {
            Ok(()) => self.gear.hyper = Some(Hyper { escape: wanted == "escape", alone: None }),
            Err(e) => eprintln!("minato: Caps Lock cannot be Hyper: {e}"),
        }
    }

    /// Whether the key is Caps Lock in every layout.
    fn caps_is_plain(&mut self) -> bool {
        self.keyboard.clone().with_xkb_state(self, |c| {
            let x = c.xkb().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            // SAFETY: the keymap is only read here, while its lock is held.
            let map = unsafe { x.keymap() };
            (0..map.num_layouts())
                .all(|n| map.key_get_syms_by_level((CAPS + 8).into(), n, 0).iter().map(|s| s.raw()).eq([CAPS_LOCK]))
        })
    }

    /// Before each key and button of the real keyboards and mice.
    pub fn hyper_sees(&mut self, code: u32, down: bool) {
        let m = self.keyboard.modifier_state();
        let (locked, first) = (m.caps_lock, !(m.ctrl || m.alt || m.shift || m.logo));
        let now = self.clock.now().into();
        let Some(h) = &mut self.gear.hyper else { return };
        // A letter that is still coming up, as in fast typing, does not count.
        if down {
            h.alone = (code == CAPS && first).then_some((now, locked));
        }
    }

    /// The key comes up now, but nobody let go of it.
    pub fn hyper_is_no_tap(&mut self) {
        self.gear.hyper.iter_mut().for_each(|h| h.alone = None);
    }

    /// After Caps Lock came up.
    pub fn hyper_up(&mut self) {
        let now: Duration = self.clock.now().into();
        let Some(h) = &mut self.gear.hyper else { return };
        let Some((_, locked)) = h.alone.take().filter(|(since, _)| now.saturating_sub(*since) < TAP) else { return };
        if h.escape {
            [true, false].into_iter().for_each(|down| self.key(REAL, 1, down));
        } else if !locked {
            self.locks_are(true, self.keyboard.modifier_state().num_lock);
            self.gear.devices.lights(self.keyboard.led_state());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_users_options_stay() {
        assert_eq!(with_ours(None), OPTION);
        assert_eq!(with_ours(Some(String::new())), OPTION);
        assert_eq!(
            with_ours(Some("compose:ralt,grp:alt_shift_toggle".into())),
            "compose:ralt,grp:alt_shift_toggle,kazahana:hyper"
        );
    }
}
