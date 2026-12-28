//! `watari hyper`: Caps Lock held is Ctrl, Super, Alt and Shift together, on all three desktops.
//!
//! Its letters are ordinary keys, M-C-M1-S- in keys/keys.toml. What Caps Lock itself does is in
//! ~/.config/keys/hyper, a line for each thing. The island's settings write it too:
//!
//!     hyper off       Caps Lock is as it always was; "hyper on" is the default
//!     tap escape      what Caps Lock does if it is only tapped; "tap caps" is the default
//!
//! The holding is done by the keymap, so nothing of ours runs for it. It is an XKB option of our own,
//! `kazahana:hyper`, with rules that include the machine's and so leave every other option as it is:
//!
//!     ~/.config/xkb/{rules,symbols,types}/kazahana
//!     ~/.config/minato/hyper          a line for Minato, which also does the tap
//!     ~/.config/niri/hyper.kdl        the keyboard's layout with our option
//!     ~/.local/state/xw/hyper         rules, options and tap, a line each, for hyprland.lua
//!
//! If the user's own options give Caps Lock another meaning, such as `caps:escape`, that stays, and
//! `watari hyper` says so. So does it if keyd takes the key before any desktop sees it.

use crate::bridge::here;
use crate::keyboard::{CAPS_LOCK, with_keys, worn};
use crate::util::{alone, config, state, write};
use crate::wm::{Hyprland, Niri, Wm, Xmonad};
use serde_json::json;
use std::path::Path;
use std::{fs, io};

const NAME: &str = "kazahana";
const OPTION: &str = "kazahana:hyper";
const KEYD: &str = "/etc/keyd/default.conf";
/// Caps Lock, as XKB counts keys.
const CAPS: u32 = 66;

#[derive(Debug, PartialEq, Clone, Copy)]
struct Wish {
    on: bool,
    escape: bool,
}
/// The last line about something counts.
fn wish(text: &str) -> Wish {
    let last =
        |what: &str| text.lines().rev().find_map(|l| l.trim().strip_prefix(what)?.strip_prefix(' ')).map(str::trim);
    Wish { on: last("hyper") != Some("off"), escape: last("tap") == Some("escape") }
}
fn wanted() -> Wish {
    wish(&fs::read_to_string(config().join("keys/hyper")).unwrap_or_default())
}

/// Why Caps Lock cannot be Hyper, or nothing.
fn taken() -> Option<String> {
    let keyd = fs::read_to_string(KEYD).unwrap_or_default();
    if keyd_has_it(&keyd) && Path::new("/run/keyd.socket").exists() {
        return Some(format!("keyd has taken Caps Lock, in {KEYD}"));
    }
    let worn = worn();
    // Without libxkbcommon there is no desktop either.
    let plain = with_keys(&worn, |k| (0..k.layouts()).all(|n| k.sign(CAPS, n) == CAPS_LOCK)).unwrap_or(true);
    (!plain).then(|| {
        let by = if worn[3].is_empty() { &worn[0] } else { &worn[3] };
        format!("your {by} stays, so Caps Lock is no Hyper")
    })
}
fn keyd_has_it(text: &str) -> bool {
    text.lines().any(|l| l.split_once('=').is_some_and(|(key, _)| key.trim() == "capslock"))
}

/// Our rules on top of the user's own, if there are any.
fn rules(xkb: &Path) -> String {
    let own = xkb.join("rules/evdev");
    // In an include a percent sign begins %S and the like.
    let base = if own.exists() { own.display().to_string().replace('%', "%%") } else { "%S/evdev".into() };
    format!(
        "// Written by Watari (watari/src/hyper.rs).\n! include {base}\n\n! option = symbols\n  {OPTION} = +{NAME}(hyper)\n\n! option = types\n  {OPTION} = +{NAME}(hyper)\n"
    )
}
/// Leaves a file alone that is right already: niri reads its whole config again at every write.
fn keep(path: &Path, text: &str) -> io::Result<()> {
    if fs::read_to_string(path).is_ok_and(|t| t == text) { Ok(()) } else { write(path, text) }
}
fn for_niri(rules: &str, layout: &[String; 4], options: &str) -> String {
    let lines: String = [
        ("rules", rules),
        ("layout", &layout[0]),
        ("model", &layout[1]),
        ("variant", &layout[2]),
        ("options", options),
    ]
    .into_iter()
    .filter(|(_, v)| !v.is_empty())
    .map(|(n, v)| format!("            {n} {}\n", json!(v)))
    .collect();
    format!("input {{\n    keyboard {{\n        xkb {{\n{lines}        }}\n    }}\n}}\n")
}

/// Called before `wm` starts, and when the settings change.
pub fn before(wm: Wm) -> io::Result<()> {
    let (wish, xkb) = (wanted(), config().join("xkb"));
    let on = wish.on && taken().is_none();
    // Also while it is off: a desktop only looks into folders that were there when it started, and then could
    // not turn it on.
    keep(&xkb.join("types").join(NAME), include_str!("hyper/types"))?;
    keep(&xkb.join("symbols").join(NAME), include_str!("hyper/symbols"))?;
    keep(&xkb.join("rules").join(NAME), &rules(&xkb))?;
    let layout = worn();
    let options = [layout[3].as_str(), OPTION].into_iter().filter(|o| !o.is_empty()).collect::<Vec<_>>().join(",");
    let tap = if wish.escape { "escape" } else { "caps" };
    match wm {
        Xmonad => keep(
            &config().join("minato/hyper"),
            &format!(
                "# Written by Watari (watari/src/hyper.rs). Your own settings go into the file input beside it.\nkeyboard hyper {}\n",
                if on { tap } else { "off" }
            ),
        ),
        // The layout also while it is off: without one, a niri that runs keeps the keymap it has.
        Niri => keep(
            &config().join("niri/hyper.kdl"),
            &format!(
                "// Written by Watari (watari/src/hyper.rs).\n{}",
                if on { for_niri(NAME, &layout, &options) } else { for_niri("evdev", &layout, &layout[3]) }
            ),
        ),
        Hyprland => {
            keep(&state().join("xw/hyper"), &if on { format!("{NAME}\n{options}\n{tap}\n") } else { String::new() })
        }
    }
}

/// For `watari hyper` and `watari doctor`.
pub fn said() -> Result<String, String> {
    let wish = wanted();
    if !wish.on {
        return Ok("off".into());
    }
    match taken() {
        Some(why) => Err(why),
        None => Ok(format!("on; a tap is {}", if wish.escape { "Escape" } else { "Caps Lock" })),
    }
}

pub fn run(args: &[&str]) -> Result<(), String> {
    match args {
        [] => println!("{}", said().unwrap_or_else(|why| format!("off: {why}"))),
        ["now"] => {
            let _one = alone("hyper.lock")?;
            let (wm, env) = here().ok_or(crate::bridge::NONE)?;
            before(wm).map_err(|e| e.to_string())?;
            // Minato and niri see for themselves that their file has changed.
            if wm == Hyprland {
                Hyprland.ask(&env, "reload").map_err(|e| e.to_string())?;
            }
        }
        _ => return Err(crate::commands::misused()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_file_says() {
        assert_eq!(wish(""), Wish { on: true, escape: false });
        assert_eq!(wish("# hyper off\n# tap escape\n"), Wish { on: true, escape: false }, "a comment is not a setting");
        assert_eq!(wish("tap escape\nhyper off\n"), Wish { on: false, escape: true });
        assert_eq!(
            wish("hyper off\n hyper  on\ntap escape\ntap caps"),
            Wish { on: true, escape: false },
            "the last one counts"
        );
    }
    #[test]
    fn whether_keyd_takes_the_key() {
        assert!(keyd_has_it("[main]\ncapslock = overload(control, esc)\n"));
        assert!(!keyd_has_it("[main]\n# capslock = esc\nleftcontrol = capslock\n"));
    }
    #[test]
    fn niri_gets_the_whole_layout() {
        let said = for_niri(
            NAME,
            &["de,us".into(), String::new(), "nodeadkeys,".into(), "compose:ralt".into()],
            "compose:ralt,kazahana:hyper",
        );
        assert!(
            said.contains("rules \"kazahana\"\n")
                && said.contains("layout \"de,us\"\n")
                && said.contains("variant \"nodeadkeys,\"\n")
                && said.contains("options \"compose:ralt,kazahana:hyper\"\n")
        );
        assert!(!said.contains("model"));
    }
    #[test]
    fn the_users_own_rules_stay_below_ours() {
        let dir = std::env::temp_dir().join(format!("watari-hyper-{}", std::process::id()));
        assert!(rules(&dir).contains("! include %S/evdev\n"));
        fs::create_dir_all(dir.join("rules")).unwrap();
        fs::write(dir.join("rules/evdev"), "").unwrap();
        assert!(rules(&dir).contains(&format!("! include {}/rules/evdev\n", dir.display())));
        fs::remove_dir_all(&dir).unwrap();
    }
}
