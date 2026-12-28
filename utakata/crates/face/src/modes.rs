//! Vim keys, if the settings want them. `utakata-ink` knows what they mean. Here they are
//! handed over, and whatever only the window can do is done.
use crate::{
    app::{App, Ask as Wants},
    keys::{Do, Key},
};
use smithay_client_toolkit::seat::keyboard::Keysym;
use utakata_ink::{Act, Ask, Composed, Heard, Key as Named, Mode, Preedit, Press};

/// A key as `ink` names it. None for modifiers such as Shift.
fn press(k: &Key) -> Option<Press> {
    let key = match k.sym {
        Keysym::Return | Keysym::KP_Enter => Named::Enter,
        Keysym::Tab | Keysym::ISO_Left_Tab => Named::Tab,
        Keysym::Escape => Named::Escape,
        Keysym::BackSpace => Named::Backspace,
        Keysym::Delete | Keysym::KP_Delete => Named::Delete,
        Keysym::Insert | Keysym::KP_Insert => Named::Insert,
        Keysym::Left | Keysym::KP_Left => Named::Left,
        Keysym::Right | Keysym::KP_Right => Named::Right,
        Keysym::Up | Keysym::KP_Up => Named::Up,
        Keysym::Down | Keysym::KP_Down => Named::Down,
        Keysym::Home | Keysym::KP_Home => Named::Home,
        Keysym::End | Keysym::KP_End => Named::End,
        Keysym::Prior | Keysym::KP_Prior => Named::PageUp,
        Keysym::Next | Keysym::KP_Next => Named::PageDown,
        s => Named::Char(s.key_char().or_else(|| k.text.as_ref()?.chars().next()).filter(|c| !c.is_control())?),
    };
    Some(Press {
        key,
        text: k.text.clone().unwrap_or_default(),
        ctrl: k.ctrl,
        alt: k.alt,
        shift: k.shift,
        logo: k.logo,
    })
}

impl App {
    pub(crate) fn modal(&self) -> bool {
        self.modes.mode() != Mode::Usual
    }
    /// Whether letters are commands now and do not write.
    pub(crate) fn orders(&self) -> bool {
        !matches!(self.modes.mode(), Mode::Usual | Mode::Insert)
    }
    /// The mode, as shown at the foot.
    pub(crate) fn mode_said(&self) -> Option<String> {
        let waiting = self.modes.waiting();
        if !waiting.is_empty() {
            return Some(waiting.chars().filter(|c| !c.is_control()).collect());
        }
        Some(
            match self.modes.mode() {
                Mode::Usual => return None,
                Mode::Normal => "Normal",
                Mode::Insert => "Insert",
                Mode::Visual => "Visual",
                Mode::VisualLine => "Visual line",
            }
            .into(),
        )
    }

    /// Handles a key. Returns whether it meant something. Utakata's own keys with Alt, or with Ctrl and Shift, come first.
    pub(crate) fn modal_key(&mut self, k: &Key, d: Option<Do>) -> bool {
        if !self.modal() || (d.is_some() && (k.alt || (k.ctrl && k.shift))) {
            return false;
        }
        let Some(press) = press(k) else { return false };
        self.leave_mode();
        if press.key == Named::Enter && self.modes.mode() == Mode::Insert && self.command_line() {
            return true;
        }
        self.with_modes(|m, ink, seen| m.press(ink, &press, seen), Some(&press))
    }
    /// Drops an unfinished command when another note is in front.
    pub(crate) fn leave_mode(&mut self) {
        let front = self.front();
        if !self.modal() || self.keyed == front {
            return;
        }
        let was = std::mem::replace(&mut self.keyed, front.clone());
        self.open(&front);
        // Leaving needs a text. If the old note is gone, any will do.
        let id = if self.pages.contains_key(&was) { was } else { front };
        if let Some(p) = self.pages.get_mut(&id) {
            self.modes.leave(&mut p.ink);
        }
    }
    fn with_modes(
        &mut self,
        f: impl FnOnce(&mut utakata_ink::Keys, &mut utakata_ink::Ink, &dyn utakata_ink::Seen) -> Heard,
        press: Option<&Press>,
    ) -> bool {
        let id = self.front();
        self.open(&id);
        let locked = self.keep.note(&id).is_some_and(|n| n.locked);
        let sink = self.taste.sink;
        let Some(p) = self.pages.get_mut(&id) else { return false };
        p.ways(sink);
        p.ink.locked = locked;
        p.ink.clock(self.now);
        let waits = self.modes.waiting();
        let seen = match (press.map(|p| p.key), waits.strip_suffix('g')) {
            // `gj` and `gk` go by lines as shown, as often as the count says.
            (Some(Named::Char(c @ ('j' | 'k'))), Some(count)) => {
                p.rows_from(&mut self.words, self.modes.at(&p.ink), c == 'k', count.parse().unwrap_or(1))
            }
            _ => p.looked(&mut self.words, press.filter(|_| self.modes.mode() == Mode::Insert)),
        };
        // The first letter of the command, after any count.
        let begins = press
            .map(|p| format!("{waits}{}", p.text))
            .and_then(|t| t.trim_start_matches(|c: char| c.is_ascii_digit()).chars().next());
        let heard = f(&mut self.modes, &mut p.ink, &seen);
        p.ink.locked = false;
        if !heard.used {
            return false;
        }
        p.ticked = false;
        let there = self.offers.take().is_some();
        self.edited(&id, &heard.edits);
        if locked && self.modes.waiting().is_empty() && begins.is_some_and(|c| "iaoIAOsSxXdDcCpPrJ~.u".contains(c)) {
            self.may_change(&id);
        }
        if self.modes.mode() == Mode::Insert && !heard.edits.is_empty() {
            self.offer_soon(there);
        }
        for a in heard.asks {
            match a {
                Ask::Copy(t) => self.copy(t),
                Ask::Paste => self.asks.push(Wants::Paste),
                Ask::Page { up, half, select } => {
                    let Some(p) = self.pages.get_mut(&id) else { continue };
                    let at = p.page_from(&mut self.words, self.modes.at(&p.ink), up, half);
                    self.act(Act::Put { at, select });
                }
                Ask::Middle | Ask::Top | Ask::Bottom => {
                    let part = match a {
                        Ask::Top => 0.0,
                        Ask::Middle => 0.5,
                        _ => 1.0,
                    };
                    if let Some(p) = self.pages.get_mut(&id) {
                        p.bring(&mut self.words, part);
                    }
                }
            }
        }
        true
    }
    /// Takes the clipboard, even an empty one, as a command may be waiting for it.
    pub(crate) fn modal_paste(&mut self, text: &str) {
        let id = self.front();
        if !text.is_empty() && !self.may_change(&id) {
            return;
        }
        self.with_modes(|m, ink, seen| m.given(ink, text, seen), None);
    }
    /// Text from an input method, which only writes where letters write.
    pub(crate) fn modal_compose(&mut self, said: Composed) -> Option<Composed> {
        self.leave_mode();
        if self.orders() {
            return None;
        }
        let Some(text) = said.commit.clone().filter(|_| self.modal()) else { return Some(said) };
        let id = self.front();
        if !self.may_change(&id) {
            return None;
        }
        // In two steps, so that `.` can repeat what it writes.
        self.composed(Composed { commit: None, preedit: Preedit::default(), ..said.clone() });
        self.with_modes(|m, ink, _| Heard { used: true, edits: m.write(ink, &text), asks: vec![] }, None);
        Some(Composed { before: 0, after: 0, commit: None, preedit: said.preedit })
    }
}
