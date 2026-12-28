//! `watari calm`: less motion, for the windows too.
//!
//! The island keeps the choice (island.json) and runs this when it changes, and once when it
//! starts. This writes it into two small files, which each desktop reads when it starts:
//!
//!     ~/.local/state/xw/calm         "on" or "off", for xmonad (Custom/MyEffects.hs) and Hyprland
//!     ~/.config/niri/calm.kdl        no animations, or nothing
//!
//! niri notices by itself that its file has changed. The other two are told.

use crate::bridge::here;
use crate::util::{alone, config, state, write};
use crate::wm::{Hyprland, Xmonad};
use std::path::{Path, PathBuf};
use std::{fs, io};

const STILL: &str = "// Written by Watari: less motion (watari/src/calm.rs).\nanimations {\n    off\n}\n";

pub fn run(args: &[&str]) -> Result<(), String> {
    match args {
        [] => println!("{}", word(now())),
        ["on"] => set(true)?,
        ["off"] => set(false)?,
        _ => return Err(crate::commands::misused()),
    }
    Ok(())
}

fn kept_in() -> PathBuf {
    state().join("xw/calm")
}
fn now() -> bool {
    said(&kept_in())
}
fn said(file: &Path) -> bool {
    fs::read_to_string(file).is_ok_and(|s| s.trim() == "on")
}

/// The files first, because a desktop that is just starting reads them. The desktop is told even if the
/// files are right already: when one desktop runs live inside another, both have an island, and each
/// tells its own desktop.
fn set(on: bool) -> Result<(), String> {
    let _one = alone("calm.lock")?;
    let e = |e: std::io::Error| e.to_string();
    keep(&config().join("niri"), &kept_in(), on).map_err(e)?;
    match here() {
        Some((Xmonad, env)) => Xmonad.ask(&env, &format!("command _XW_CALM {}", word(on))).map(drop).map_err(e),
        Some((Hyprland, env)) => Hyprland.ask(&env, &format!("eval xw_calm({on})")).map(drop).map_err(e),
        _ => Ok(()),
    }
}
fn word(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}
/// Writes only what has changed, because niri reads its whole config again at every write.
fn keep(niri: &Path, file: &Path, on: bool) -> io::Result<()> {
    let (kdl, text) = (niri.join("calm.kdl"), if on { STILL } else { "" });
    if niri.is_dir() && fs::read_to_string(&kdl).unwrap_or_default() != text {
        write(&kdl, text)?;
    }
    if said(file) != on { write(file, &format!("{}\n", word(on))) } else { Ok(()) }
}

#[test]
fn both_files_say_the_same_and_are_left_alone_if_they_do() {
    let dir = std::env::temp_dir().join(format!("watari-calm-{}", std::process::id()));
    let (niri, file) = (dir.join("niri"), dir.join("xw/calm"));
    keep(&niri, &file, false).unwrap();
    assert!(
        !file.exists() && !niri.exists(),
        "off is how it is without any file, and without niri there is none for it"
    );
    fs::create_dir_all(&niri).unwrap();
    keep(&niri, &file, true).unwrap();
    assert!(said(&file) && fs::read_to_string(niri.join("calm.kdl")).unwrap().contains("animations {\n    off\n}"));
    let when = |p: &Path| fs::metadata(p).unwrap().modified().unwrap();
    let was = (when(&file), when(&niri.join("calm.kdl")));
    keep(&niri, &file, true).unwrap();
    assert_eq!(was, (when(&file), when(&niri.join("calm.kdl"))));
    keep(&niri, &file, false).unwrap();
    assert!(!said(&file) && fs::read_to_string(niri.join("calm.kdl")).unwrap().is_empty());
    fs::remove_dir_all(dir).unwrap();
}
