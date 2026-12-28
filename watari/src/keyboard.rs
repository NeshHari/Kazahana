//! The keyboard layout of this machine, for the login screen and all three desktops. It is read
//! from the same files as `localectl` uses, in the same order:
//!
//! 1. /etc/vconsole.conf, XKBLAYOUT and the like;
//! 2. /etc/X11/xorg.conf.d/00-keyboard.conf;
//! 3. KEYMAP in /etc/vconsole.conf, which is all that an installer such as archinstall
//!    writes. systemd's table says which layout belongs to it.
//!
//! It is passed on in XKB_DEFAULT_LAYOUT and its siblings. cage and Minato use them directly,
//! niri if systemd tells it no layout, and hyprland.lua reads them. If the user has set them
//! already they stay, and so does what a desktop's own settings say.
//!
//! Our keys with a digit mean the row above the letters, whatever is on it: on a French keyboard
//! it has digits only with Shift. Minato and Hyprland can bind a key by its position. niri binds
//! only symbols, so digits.kdl gives it the symbols of that row. hyprland.lua skips our other
//! keys that use one of these symbols, or both would happen.

use crate::commands::misused;
use crate::util::*;
use crate::wm::*;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::fs;
use std::os::unix::process::CommandExt;
use std::process::Command;

const CONSOLE: &str = "/etc/vconsole.conf";
const XORG: &str = "/etc/X11/xorg.conf.d/00-keyboard.conf";
const TABLE: &str = "/usr/share/systemd/kbd-model-map";
const NAMES: [&str; 4] = ["XKB_DEFAULT_LAYOUT", "XKB_DEFAULT_MODEL", "XKB_DEFAULT_VARIANT", "XKB_DEFAULT_OPTIONS"];

/// Layout, model, variant and options, as XKB calls them. Empty where not set.
pub type Layout = [String; 4];

#[derive(Debug, PartialEq)]
pub enum Found {
    /// The layout, and the file it is from.
    Said(Layout, &'static str),
    /// A keymap of the console for which the table has no layout.
    Unknown(String),
    Nothing,
}

/// The value of NAME=value, as a shell reads it. The last one counts.
fn value(text: &str, name: &str) -> String {
    let line = text.lines().rev().find_map(|l| l.trim().strip_prefix(name)?.strip_prefix('='));
    let v = line.unwrap_or("").trim();
    ['"', '\''].iter().find_map(|q| v.strip_prefix(*q)?.strip_suffix(*q)).unwrap_or(v).to_string()
}
fn from_console(text: &str) -> Layout {
    ["XKBLAYOUT", "XKBMODEL", "XKBVARIANT", "XKBOPTIONS"].map(|n| value(text, n))
}
fn from_xorg(text: &str) -> Layout {
    let mut all = Layout::default();
    for l in text.lines().map(str::trim).filter(|l| l.starts_with("Option")) {
        let words: Vec<&str> = l.split('"').collect();
        if let [_, name, _, value, ..] = words[..]
            && let Some(at) = ["XkbLayout", "XkbModel", "XkbVariant", "XkbOptions"].iter().position(|n| *n == name)
        {
            all[at] = value.to_string();
        }
    }
    all
}
/// The first line of the table for this keymap: keymap, layout, model, variant, options.
fn from_table(table: &str, keymap: &str) -> Option<Layout> {
    let words =
        table.lines().map(|l| l.split_whitespace().collect::<Vec<_>>()).find(|w| w.len() >= 5 && w[0] == keymap)?;
    Some([1, 2, 3, 4].map(|n| if words[n] == "-" { String::new() } else { words[n].to_string() }))
}
fn choose(console: &str, xorg: &str, table: &str) -> Found {
    let (one, two) = (from_console(console), from_xorg(xorg));
    if !one[0].is_empty() {
        return Found::Said(one, CONSOLE);
    }
    if !two[0].is_empty() {
        return Found::Said(two, XORG);
    }
    let keymap = value(console, "KEYMAP");
    if keymap.is_empty() {
        return Found::Nothing;
    }
    from_table(table, &keymap).map_or(Found::Unknown(keymap), |l| Found::Said(l, CONSOLE))
}
pub fn machine() -> Found {
    let read = |file| fs::read_to_string(file).unwrap_or_default();
    choose(&read(CONSOLE), &read(XORG), &read(TABLE))
}

/// The layout in use. A layout and its variant belong together, so if the user has set any of
/// these variables, nothing of the machine's is mixed in.
pub fn worn() -> Layout {
    if NAMES.iter().any(|n| var(n).is_some()) {
        return NAMES.map(|n| var(n).unwrap_or_default());
    }
    match machine() {
        Found::Said(layout, _) => layout,
        _ => Layout::default(),
    }
}
/// Passes the layout to a program that is about to start.
pub fn tell(c: &mut Command) {
    let worn = worn();
    match row(&worn) {
        Some(row) if row != digits() => c.env(ROW, row.join(" ")),
        _ => c.env_remove(ROW),
    };
    c.envs(NAMES.into_iter().zip(worn).filter(|(_, v)| !v.is_empty()));
}
/// For hyprland.lua: the symbols on the keys 1 to 9 and 0, if they are not digits.
const ROW: &str = "WATARI_DIGITS";
type Row = [String; 10];
fn digits() -> Row {
    ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"].map(String::from)
}

/// A keymap that libxkbcommon has made of a layout.
pub struct Keys {
    map: *mut c_void,
    many: unsafe extern "C" fn(*mut c_void) -> u32,
    signs: unsafe extern "C" fn(*mut c_void, u32, u32, u32, *mut *const u32) -> c_int,
    letter: unsafe extern "C" fn(u32) -> u32,
    name: unsafe extern "C" fn(u32, *mut c_char, usize) -> c_int,
}
pub const CAPS_LOCK: u32 = 0xffe5;

impl Keys {
    pub fn layouts(&self) -> u32 {
        // SAFETY: the map lives as long as `with_keys` runs, and nobody else has a `Keys`.
        unsafe { (self.many)(self.map) }
    }
    /// What the key gives without Shift, 0 for nothing. Keys count from eight above evdev's.
    pub fn sign(&self, key: u32, layout: u32) -> u32 {
        let mut these = std::ptr::null();
        // SAFETY: as above; `these` is set if there is at least one.
        unsafe { if (self.signs)(self.map, key, layout, 0, &mut these) > 0 { *these } else { 0 } }
    }
    fn letter(&self, sign: u32) -> u32 {
        // SAFETY: it only looks a number up.
        unsafe { (self.letter)(sign) }
    }
    fn name(&self, sign: u32) -> String {
        let mut word = [0 as c_char; 64];
        // SAFETY: it writes at most as much as it is told there is room for, with a NUL at the end.
        unsafe {
            (self.name)(sign, word.as_mut_ptr(), word.len());
            CStr::from_ptr(word.as_ptr()).to_string_lossy().into_owned()
        }
    }
}

/// Looks something up in a layout. libxkbcommon is loaded at run time instead of linked: every desktop
/// brings it. None without it, and if there is no such layout.
pub fn with_keys<T>(layout: &Layout, look: impl FnOnce(&Keys) -> T) -> Option<T> {
    #[repr(C)]
    struct Names([*const c_char; 5]);
    type New = unsafe extern "C" fn(c_int) -> *mut c_void;
    type Map = unsafe extern "C" fn(*mut c_void, *const Names, c_int) -> *mut c_void;
    type Drop = unsafe extern "C" fn(*mut c_void);
    // rules, model, layout, variant, options
    let said = [1, 0, 2, 3].map(|n| CString::new(layout[n].as_str()).unwrap_or_default());
    let names = Names([std::ptr::null(), said[0].as_ptr(), said[1].as_ptr(), said[2].as_ptr(), said[3].as_ptr()]);
    // SAFETY: the types are those in xkbcommon.h, and nothing is used after its unref.
    unsafe {
        let lib = libc::dlopen(c"libxkbcommon.so.0".as_ptr(), libc::RTLD_NOW);
        if lib.is_null() {
            return None;
        }
        macro_rules! take {
            ($name:literal) => {{
                let f = libc::dlsym(lib, $name.as_ptr());
                if f.is_null() {
                    return None;
                }
                std::mem::transmute::<*mut c_void, _>(f)
            }};
        }
        let (new, map): (New, Map) = (take!(c"xkb_context_new"), take!(c"xkb_keymap_new_from_names"));
        let (drop_map, drop_context): (Drop, Drop) = (take!(c"xkb_keymap_unref"), take!(c"xkb_context_unref"));
        let mut keys = Keys {
            map: std::ptr::null_mut(),
            many: take!(c"xkb_keymap_num_layouts"),
            signs: take!(c"xkb_keymap_key_get_syms_by_level"),
            letter: take!(c"xkb_keysym_to_utf32"),
            name: take!(c"xkb_keysym_get_name"),
        };
        let context = new(0);
        if context.is_null() {
            return None;
        }
        keys.map = map(context, &names, 0);
        let found = (!keys.map.is_null()).then(|| look(&keys));
        if !keys.map.is_null() {
            drop_map(keys.map);
        }
        drop_context(context);
        found
    }
}

/// The symbols on the keys 1 to 9 and 0 without Shift, by their XKB names, which niri uses. They
/// are from the first layout, or from another if the first has no ASCII there.
fn row(layout: &Layout) -> Option<Row> {
    with_keys(layout, |keys| {
        // The keys 1 to 9 and 0 are the codes 10 to 19 on every keyboard.
        std::array::from_fn(|n| {
            let on = |group| keys.sign(10 + n as u32, group);
            let first = on(0);
            let ascii = |s: &u32| (0x20..0x7f).contains(&keys.letter(*s));
            keys.name(if ascii(&first) || keys.letter(first) == 0 {
                first
            } else {
                (1..keys.layouts()).map(on).find(ascii).unwrap_or(first)
            })
        })
    })
}

/// niri's bindings with a digit once more, with the symbols of that row instead. `ours` and
/// `own` are files that keys/build wrote; of two bindings for one key the last counts.
fn for_niri(row: &Row, ours: &str, own: &str) -> String {
    let mut all: Vec<(String, String)> = vec![];
    for line in ours.lines().chain(own.lines()).map(str::trim) {
        let Some((chord, rest)) = line.split_once(' ') else { continue };
        let Some((mods, key)) = chord.rsplit_once('+') else { continue };
        let Some(sign) = digits().iter().position(|d| d == key).map(|n| &row[n]).filter(|s| *s != key && !s.is_empty())
        else {
            continue;
        };
        let chord = format!("{mods}+{sign}");
        all.retain(|(c, _)| *c != chord);
        all.push((chord, rest.to_string()));
    }
    let lines: String = all.iter().map(|(chord, rest)| format!("    {chord} {rest}\n")).collect();
    format!("// Written by Watari before niri starts (watari/src/keyboard.rs).\nbinds {{\n{lines}}}\n")
}
/// Called before `wm` starts.
pub fn before(wm: Wm) -> std::io::Result<()> {
    let hyper = crate::hyper::before(wm);
    if wm != Niri {
        return hyper;
    }
    let read = |file: &str| fs::read_to_string(config().join(file)).unwrap_or_default();
    write(
        &config().join("niri/digits.kdl"),
        &for_niri(&row(&worn()).unwrap_or_else(digits), &read("niri/keys.kdl"), &read("keys/niri.kdl")),
    )?;
    hyper
}

fn words_of(l: &Layout) -> String {
    let more: Vec<&str> = [&l[2], &l[3]].into_iter().filter(|w| !w.is_empty()).map(String::as_str).collect();
    if more.is_empty() { l[0].clone() } else { format!("{} ({})", l[0], more.join("; ")) }
}
pub const SET: &str = "To set yours (de is German) and log in again: sudo localectl set-x11-keymap de";
/// For `watari keyboard` and `watari doctor`: the layout and where it is from, or what is wrong.
pub fn said() -> Result<String, String> {
    if NAMES.iter().any(|n| var(n).is_some())
        && !matches!(machine(), Found::Said(l, _) if var(NAMES[0]).as_deref() == Some(&l[0]))
    {
        return Ok(format!("{}, from XKB_DEFAULT_LAYOUT", var(NAMES[0]).unwrap_or_else(|| "us".into())));
    }
    match machine() {
        Found::Said(l, file) => Ok(format!("{}, from {file}", words_of(&l))),
        Found::Nothing => Ok("us, as this machine sets none".into()),
        Found::Unknown(keymap) => Err(format!(
            "the console's keymap {keymap} has no known layout, so the login and the desktops use the American one"
        )),
    }
}

pub fn run(args: &[&str]) -> Result<(), String> {
    match args {
        [] => {
            println!("{}\n{SET}", said()?);
            Ok(())
        }
        ["run", program, args @ ..] => {
            let mut c = Command::new(program);
            tell(c.args(args));
            Err(format!("{program}: {}", c.exec()))
        }
        _ => Err(misused()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // As systemd 262 has them.
    const TABLE: &str = "# consolelayout\txlayout\txmodel\txvariant\txoptions\tbcp47
de\t\tde\tpc105\t\t-\t\tterminate:ctrl_alt_bksp\t\tde-DE,de-AT,de
us\t\tus\tpc105+inet\t-\t\tterminate:ctrl_alt_bksp\t\ten-US,en
fr\t\tfr\tpc105\t\t-\t\tterminate:ctrl_alt_bksp\t\tfr-FR,fr
de-latin1-nodeadkeys\tde\tpc105\t\tnodeadkeys\tterminate:ctrl_alt_bksp\t\t-
fr-latin9\tfr\tpc105\t\tlatin9\t\tterminate:ctrl_alt_bksp\t\t-
";
    fn layout(l: &str, m: &str, v: &str, o: &str) -> Layout {
        [l, m, v, o].map(String::from)
    }
    const END: &str = "terminate:ctrl_alt_bksp";

    #[test]
    fn from_the_consoles_file() {
        // As `localectl set-x11-keymap de pc105 nodeadkeys` leaves it.
        let text = "# Written by systemd-localed(8) or systemd-firstboot(1), not read by systemd-localed\nKEYMAP=de-latin1-nodeadkeys\nXKBLAYOUT=de\nXKBMODEL=pc105\nXKBVARIANT=nodeadkeys\nXKBOPTIONS=\"compose:ralt\"\n";
        assert_eq!(choose(text, "", TABLE), Found::Said(layout("de", "pc105", "nodeadkeys", "compose:ralt"), CONSOLE));
    }
    #[test]
    fn from_the_file_for_x() {
        let text = "# Written by systemd-localed(8)\nSection \"InputClass\"\n        Identifier \"system-keyboard\"\n        MatchIsKeyboard \"on\"\n        Option \"XkbLayout\" \"fr,us\"\n        Option \"XkbVariant\" \"oss,\"\n        # Option \"XkbModel\" \"no\"\nEndSection\n";
        assert_eq!(
            choose("KEYMAP=de\n", text, TABLE),
            Found::Said(layout("fr,us", "", "oss,", ""), XORG),
            "it goes before a keymap of the console"
        );
        assert_eq!(
            choose("XKBLAYOUT=de", text, TABLE),
            Found::Said(layout("de", "", "", ""), CONSOLE),
            "and after a layout there"
        );
    }
    #[test]
    fn from_the_keymap_an_installer_wrote() {
        let of = |keymap: &str| choose(&format!("KEYMAP={keymap}\nFONT=default8x16\n"), "", TABLE);
        assert_eq!(of("de"), Found::Said(layout("de", "pc105", "", END), CONSOLE), "a German machine");
        assert_eq!(of("de-latin1-nodeadkeys"), Found::Said(layout("de", "pc105", "nodeadkeys", END), CONSOLE));
        assert_eq!(of("fr-latin9"), Found::Said(layout("fr", "pc105", "latin9", END), CONSOLE), "a French one");
        assert_eq!(of("us"), Found::Said(layout("us", "pc105+inet", "", END), CONSOLE), "an American one");
        assert_eq!(of("neo"), Found::Unknown("neo".into()));
    }
    #[test]
    fn with_nothing_set_nothing_is_said() {
        assert_eq!(choose("", "", TABLE), Found::Nothing);
        assert_eq!(
            choose("FONT=default8x16\nKEYMAP=\n#XKBLAYOUT=de\n", "Section \"InputClass\"\nEndSection\n", TABLE),
            Found::Nothing
        );
    }
    #[test]
    fn what_is_on_the_keys_with_digits() {
        let of = |l: &str, v: &str| row(&layout(l, "", v, "")).map(|r| r.join(" "));
        let Some(us) = of("us", "") else { return eprintln!("libxkbcommon is not here, so this is not looked at") };
        assert_eq!(us, "1 2 3 4 5 6 7 8 9 0");
        assert_eq!(of("de", "").unwrap(), us);
        assert_eq!(
            of("fr", "").unwrap(),
            "ampersand eacute quotedbl apostrophe parenleft minus egrave underscore ccedilla agrave"
        );
        assert_eq!(of("us,fr", "").unwrap(), us, "the first counts");
        assert_eq!(
            of("cz,us", "").unwrap(),
            "plus 2 3 4 5 6 7 8 9 0",
            "as niri takes what is no ASCII from the second"
        );
        assert_eq!(of("no such layout", ""), None);
    }
    #[test]
    fn niri_is_told_the_signs_in_place_of_digits() {
        let fr = [
            "ampersand",
            "eacute",
            "quotedbl",
            "apostrophe",
            "parenleft",
            "minus",
            "egrave",
            "underscore",
            "ccedilla",
            "agrave",
        ]
        .map(String::from);
        let ours = "binds {\n\n    // Windows\n    Mod+B { b; }\n    Mod+Minus { m; }\n    Mod+1 hotkey-overlay-title=\"One\" { one; }\n    Mod+Shift+6 { six; }\n}\n";
        let said = for_niri(&fr, ours, "binds {\n    Mod+1 { mine; }\n}\n");
        assert_eq!(
            said.lines().skip(1).collect::<Vec<_>>(),
            ["binds {", "    Mod+Shift+minus { six; }", "    Mod+ampersand { mine; }", "}"]
        );
        assert_eq!(
            for_niri(&digits(), ours, "").lines().skip(1).collect::<Vec<_>>(),
            ["binds {", "}"],
            "nothing where they are digits"
        );
    }
    #[test]
    fn in_words() {
        assert_eq!(words_of(&layout("de", "pc105", "", "")), "de");
        assert_eq!(words_of(&layout("de", "", "nodeadkeys", "compose:ralt")), "de (nodeadkeys; compose:ralt)");
    }
}
