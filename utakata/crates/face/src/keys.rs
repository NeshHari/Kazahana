//! Every action with its name and its keys. The keyboard, the list on Ctrl+/ and the hints
//! all use this one table.
use smithay_client_toolkit::seat::keyboard::Keysym;
use utakata_ink::{Act, To};

#[derive(Clone, Debug, Default)]
pub struct Key {
    pub sym: Keysym,
    /// Which key it is on the keyboard, whatever the layout (evdev). 0 if it came from none.
    pub code: u32,
    pub text: Option<String>,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub logo: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Do {
    New,
    Newer,
    Older,
    Newest,
    Throw,
    BringBack,
    Hide,
    All,
    Search,
    Palette,
    Beside,
    Other,
    Past,
    Find,
    Replace,
    Next,
    Before,
    Slot(u8),
    PutSlot(u8),
    NoSlot,
    Lock,
    Front,
    CopyAnswer,
    CopyAll,
    Paste,
    Cut,
    Copy,
    Tick,
    Bold,
    Italic,
    Struck,
    Undo,
    Redo,
    Whole,
    Same,
    Double,
    Up,
    Down,
    Link,
    Links,
    Back,
    Clock,
    Collect,
    Read,
    Markdown,
    Web,
    Plain,
    Bigger,
    Smaller,
    Usual,
    Settings,
    /// The number at the caret, by this many steps.
    Step(i8),
    /// The answer in this line, by the number behind it.
    Aim,
}

pub struct Action {
    pub act: Do,
    pub name: &'static str,
    pub keys: &'static [&'static str],
}
const fn a(act: Do, name: &'static str, keys: &'static [&'static str]) -> Action {
    Action { act, name, keys }
}

pub static ACTIONS: &[Action] = &[
    a(Do::New, "New note", &["Ctrl+N"]),
    a(Do::All, "All notes", &["Ctrl+O"]),
    a(Do::Search, "Search in all notes", &["Ctrl+K", "Ctrl+Shift+F"]),
    a(Do::Newer, "Newer note", &["Alt+Left", "Ctrl+Page_Up"]),
    a(Do::Older, "Older note", &["Alt+Right", "Ctrl+Page_Down"]),
    a(Do::Newest, "Newest note", &["Alt+Home"]),
    a(Do::Find, "Find in this note", &["Ctrl+F"]),
    a(Do::Replace, "Find and replace", &["Ctrl+H"]),
    a(Do::Next, "Next match", &["F3", "Ctrl+G"]),
    a(Do::Before, "Previous match", &["Shift+F3", "Ctrl+Shift+G"]),
    a(Do::Past, "Earlier versions", &["Ctrl+T"]),
    a(Do::Beside, "Two notes side by side, or one", &["Ctrl+backslash"]),
    a(Do::Other, "Go to the other of the two notes", &["Ctrl+Tab", "F6"]),
    a(Do::Tick, "Tick this line", &["Ctrl+Return"]),
    a(Do::Clock, "Start or pause the timer in this line", &["Ctrl+Shift+S"]),
    a(Do::CopyAnswer, "Copy the answer in this line", &["Ctrl+Shift+C"]),
    a(Do::CopyAll, "Copy the whole note", &["Ctrl+Alt+C"]),
    a(Do::Copy, "Copy", &["Ctrl+C", "Ctrl+Insert"]),
    a(Do::Cut, "Cut", &["Ctrl+X", "Shift+Delete"]),
    a(Do::Paste, "Paste", &["Ctrl+V", "Shift+Insert"]),
    a(Do::Read, "Paste only the words, also those in a picture", &["Ctrl+Shift+V"]),
    a(Do::Collect, "Collect what you copy in this note, or stop", &["Ctrl+Shift+K"]),
    a(Do::Undo, "Undo", &["Ctrl+Z"]),
    a(Do::Redo, "Redo", &["Ctrl+Shift+Z", "Ctrl+Y"]),
    a(Do::Bold, "Bold", &["Ctrl+B"]),
    a(Do::Italic, "Italic", &["Ctrl+I"]),
    a(Do::Struck, "Strikethrough", &["Ctrl+Shift+X"]),
    a(Do::Whole, "Select everything", &["Ctrl+A"]),
    a(Do::Same, "Select the next one like it too", &["Ctrl+D"]),
    a(Do::Step(1), "Raise the number at the caret", &["Ctrl+Alt+Up"]),
    a(Do::Step(-1), "Lower the number at the caret", &["Ctrl+Alt+Down"]),
    a(Do::Step(10), "Raise it by a big step", &["Ctrl+Alt+Shift+Up"]),
    a(Do::Step(-10), "Lower it by a big step", &["Ctrl+Alt+Shift+Down"]),
    a(Do::Aim, "Set the answer in this line", &["Ctrl+Alt+Return"]),
    a(Do::Double, "Duplicate this line", &["Ctrl+Shift+D"]),
    a(Do::Up, "Move this line up", &["Alt+Up"]),
    a(Do::Down, "Move this line down", &["Alt+Down"]),
    a(Do::Link, "Open the link in this line", &["Ctrl+Shift+O"]),
    a(Do::Links, "Notes linked with this one", &["Ctrl+Shift+L"]),
    a(Do::Back, "Back to the note you came from", &["Ctrl+Shift+B"]),
    a(Do::Lock, "Lock or unlock this note", &["Ctrl+L"]),
    a(Do::Front, "Put this note first", &["Alt+Shift+Home"]),
    a(Do::Slot(1), "Go to the note in a slot", &["Alt+1 to 9"]),
    a(Do::PutSlot(1), "Put this note in a slot", &["Alt+Shift+1 to 9"]),
    a(Do::NoSlot, "Take this note out of its slot", &["Alt+0"]),
    a(Do::Markdown, "Save as Markdown", &[]),
    a(Do::Web, "Save as a web page, to print it", &[]),
    a(Do::Plain, "Save as plain text", &[]),
    a(Do::Throw, "Throw this note away", &["Ctrl+W"]),
    a(Do::BringBack, "Bring back the last note thrown away", &["Ctrl+Shift+T"]),
    a(Do::Bigger, "Bigger text", &["Ctrl+plus", "Ctrl+equal"]),
    a(Do::Smaller, "Smaller text", &["Ctrl+minus"]),
    a(Do::Usual, "Usual text size", &["Ctrl+0"]),
    a(Do::Settings, "Settings", &["Ctrl+comma"]),
    a(Do::Palette, "Everything it can do", &["Ctrl+slash", "F1"]),
    a(Do::Hide, "Put Utakata away", &["Escape"]),
];

/// What a US keyboard has on this key, if the layout has a letter there that is not a Latin one:
/// with a Russian layout Ctrl+C is the key of C. Latin layouts go by their own letters.
fn latin(k: &Key) -> Option<Keysym> {
    const ROWS: [(u32, &str); 3] = [(16, "qwertyuiop[]"), (30, "asdfghjkl;'"), (44, "zxcvbnm,./")];
    let c = k.sym.key_char().filter(|c| c.is_alphabetic() && *c >= '\u{370}' && !('\u{1e00}'..'\u{1f00}').contains(c));
    c.and_then(|_| ROWS.iter().find_map(|(from, row)| row.chars().nth(k.code.checked_sub(*from)? as usize)))
        .map(Keysym::from_char)
}
fn matches(want: &str, k: &Key) -> bool {
    let (mut ctrl, mut alt, mut shift, mut rest) = (false, false, false, want);
    loop {
        if let Some(r) = rest.strip_prefix("Ctrl+") {
            ctrl = true;
            rest = r;
        } else if let Some(r) = rest.strip_prefix("Alt+") {
            alt = true;
            rest = r;
        } else if let Some(r) = rest.strip_prefix("Shift+") {
            shift = true;
            rest = r;
        } else {
            break;
        }
    }
    if k.logo || k.ctrl != ctrl || k.alt != alt {
        return false;
    }
    let k = &Key { sym: latin(k).unwrap_or(k.sym), ..k.clone() };
    let name = k.sym.name().map_or("", |n| n.trim_start_matches("XK_"));
    let sign = k.sym.key_char().is_some_and(|c| c.is_ascii_punctuation());
    // Some keyboards need Shift for a plus and others do not.
    if k.shift != shift && !sign {
        return false;
    }
    name.eq_ignore_ascii_case(rest)
        || matches!(
            (rest, name),
            ("Page_Up", "Prior")
                | ("Page_Down", "Next")
                | ("Return", "KP_Enter")
                | ("Tab", "ISO_Left_Tab")
                | ("plus", "KP_Add")
                | ("minus", "KP_Subtract")
        )
}

/// What a key does to the text, if it is not an action.
pub fn typing(k: &Key) -> Option<Act> {
    let go = |to| Act::Go { to, select: k.shift };
    let word = k.ctrl;
    Some(match k.sym {
        Keysym::Left | Keysym::KP_Left => go(if word { To::WordLeft } else { To::Left }),
        Keysym::Right | Keysym::KP_Right => go(if word { To::WordRight } else { To::Right }),
        Keysym::Up | Keysym::KP_Up => go(if word { To::BlockUp } else { To::Up }),
        Keysym::Down | Keysym::KP_Down => go(if word { To::BlockDown } else { To::Down }),
        Keysym::Home | Keysym::KP_Home => go(if word { To::Start } else { To::LineStart }),
        Keysym::End | Keysym::KP_End => go(if word { To::End } else { To::LineEnd }),
        Keysym::BackSpace => Act::Erase(if word { To::WordLeft } else { To::Left }),
        Keysym::Delete | Keysym::KP_Delete => Act::Erase(if word { To::WordRight } else { To::Right }),
        Keysym::Return | Keysym::KP_Enter => Act::Enter,
        Keysym::Tab => Act::In,
        Keysym::ISO_Left_Tab => Act::Out,
        _ => Act::Write(
            k.text
                .as_ref()
                .filter(|t| !k.ctrl && !k.logo && !t.is_empty() && !t.chars().any(char::is_control))?
                .clone(),
        ),
    })
}

/// The action of a key, if it has one.
pub fn action(k: &Key) -> Option<Do> {
    if k.alt && !k.ctrl && !k.logo {
        // The digit on the key, not the sign that Shift makes of it.
        if let Some(n) = digit(k)
            && n > 0
        {
            return Some(if k.shift { Do::PutSlot(n) } else { Do::Slot(n) });
        }
    }
    ACTIONS.iter().find(|a| a.keys.iter().any(|w| matches(w, k))).map(|a| a.act)
}
fn digit(k: &Key) -> Option<u8> {
    let c = k.sym.key_char()?;
    if let Some(d) = c.to_digit(10) {
        return Some(d as u8);
    }
    // By its place, since each layout has other signs there.
    (matches!(k.code, 2..=10) && !c.is_ascii_alphabetic()).then(|| k.code as u8 - 1)
}

/// The first key of an action, as shown to the user.
pub fn written(act: Do) -> String {
    match act {
        Do::Slot(n) => return format!("Alt {n}"),
        Do::PutSlot(n) => return format!("Alt Shift {n}"),
        _ => {}
    }
    let Some(k) = ACTIONS.iter().find(|a| a.act == act).and_then(|a| a.keys.first()) else { return String::new() };
    k.replace("comma", ",")
        .replace("slash", "/")
        .replace("back/", "\\")
        .replace("Up", "↑")
        .replace("Down", "↓")
        .replace("Page_↑", "PgUp")
        .replace("Page_↓", "PgDn")
        .replace("plus", "\u{2795}")
        .replace("minus", "−")
        .replace("Return", "Enter")
        .replace("Escape", "Esc")
        .replace("Left", "←")
        .replace("Right", "→")
        .replace('+', " ")
        .replace('\u{2795}', "+")
}

#[cfg(test)]
mod tests {
    use super::*;
    fn key(sym: Keysym, ctrl: bool, alt: bool, shift: bool) -> Key {
        Key { sym, ctrl, alt, shift, ..Key::default() }
    }
    #[test]
    fn keys_mean_what_the_table_says() {
        assert_eq!(action(&key(Keysym::n, true, false, false)), Some(Do::New));
        assert_eq!(action(&key(Keysym::C, true, false, true)), Some(Do::CopyAnswer));
        assert_eq!(action(&key(Keysym::c, true, false, false)), Some(Do::Copy));
        assert_eq!(action(&key(Keysym::plus, true, false, true)), Some(Do::Bigger));
        assert_eq!(action(&key(Keysym::_3, false, true, false)), Some(Do::Slot(3)));
        assert_eq!(action(&key(Keysym::n, false, false, false)), None);
        assert_eq!(action(&key(Keysym::slash, true, false, true)), Some(Do::Palette));
        assert_eq!(action(&key(Keysym::backslash, true, false, false)), Some(Do::Beside));
        assert_eq!(
            (written(Do::Palette), written(Do::Beside), written(Do::Newer), written(Do::Up)),
            ("Ctrl /".into(), "Ctrl \\".into(), "Alt ←".into(), "Alt ↑".into())
        );
        assert_eq!(action(&key(Keysym::Prior, true, false, false)), Some(Do::Newer));
    }
    #[test]
    fn keys_go_by_their_place_where_the_layout_has_no_latin_letters() {
        let on = |sym, code, mods: &str| {
            action(&Key { code, ..key(sym, mods.contains('c'), mods.contains('a'), mods.contains('s')) })
        };
        assert_eq!(on(Keysym::Cyrillic_es, 46, "c"), Some(Do::Copy));
        assert_eq!(on(Keysym::Cyrillic_ES, 46, "cs"), Some(Do::CopyAnswer));
        assert_eq!(on(Keysym::Greek_zeta, 44, "c"), Some(Do::Undo));
        assert_eq!(on(Keysym::hebrew_shin, 30, "c"), Some(Do::Whole));
        assert_eq!(on(Keysym::Cyrillic_be, 51, "c"), Some(Do::Settings));
        // Latin letters go by what is written on them: AZERTY has its Z on the key of W.
        assert_eq!(on(Keysym::z, 17, "c"), Some(Do::Undo));
        assert_eq!(on(Keysym::eacute, 17, "c"), None);
        // The digits: US, German, French, and a letter from a keyboard made of software.
        assert_eq!(on(Keysym::numbersign, 4, "as"), Some(Do::PutSlot(3)));
        assert_eq!(on(Keysym::ampersand, 7, "as"), Some(Do::PutSlot(6)));
        assert_eq!(on(Keysym::section, 4, "as"), Some(Do::PutSlot(3)));
        assert_eq!(on(Keysym::ampersand, 2, "a"), Some(Do::Slot(1)));
        assert_eq!(on(Keysym::_1, 2, "as"), Some(Do::PutSlot(1)));
        assert_eq!(on(Keysym::KP_4, 75, "a"), Some(Do::Slot(4)));
        assert_eq!((on(Keysym::n, 2, "a"), on(Keysym::Left, 2, "a")), (None, Some(Do::Newer)));
    }
    #[test]
    fn no_key_means_two_things() {
        let mut all: Vec<_> = ACTIONS.iter().flat_map(|a| a.keys).collect();
        let n = all.len();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), n);
    }
}
