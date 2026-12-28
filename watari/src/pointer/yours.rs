//! The pointer you had before Kazahana: the fifth, beside our four.
//!
//! It is looked up once, before our first change, and kept in `xw/pointer-yours`: its name and
//! its size, one per line, empty if it was never set. After that change GTK's setting and the
//! variables name our pointer, so it could not be found any more.
//!
//! All five have the same size, that of XCURSOR_SIZE. If it is not set, `watari run` sets it to
//! the size kept here, or to 24.

use super::{NAME, SIZE, icons, path, style_of};
use crate::util::{alone, home, state, var, write};
use std::fs;
use std::path::{Path, PathBuf};

pub struct Yours {
    pub name: String,
    /// Where its arrow is.
    pub dir: PathBuf,
}

fn file() -> PathBuf {
    state().join("xw/pointer-yours")
}
/// The one from before, if there was one and it is still installed.
pub fn yours() -> Option<Yours> {
    let said = kept();
    find(&dirs(), said.lines().next()?, 0)
}
/// The size of every pointer. niri takes at most 255.
pub fn size() -> String {
    let said = kept();
    var("XCURSOR_SIZE")
        .as_deref()
        .and_then(sized)
        .or_else(|| sized(said.lines().nth(1)?))
        .unwrap_or_else(|| SIZE.into())
}
fn sized(said: &str) -> Option<String> {
    said.trim().parse::<u8>().ok().filter(|s| *s > 0).map(|s| s.to_string())
}

/// The content of the file, which this writes the first time.
fn kept() -> String {
    if let Ok(said) = fs::read_to_string(file()) {
        return said;
    }
    let _alone = alone("pointer-yours.lock");
    if let Ok(said) = fs::read_to_string(file()) {
        return said;
    }
    let (theme, sure) = by_hand("cursor-theme");
    let (large, sure_too) = by_hand("cursor-size");
    // What setup.sh noted before it changed GTK's settings.
    let before = fs::read_to_string(state().join("xw/gtk-before")).unwrap_or_default();
    let before = |key: &str| before.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(' ')).map(bare);
    let own = has_default(&[home().join(".icons"), icons()]).then(|| "default".to_string());
    let names = [theme, before("cursor-theme").filter(|n| n != "Adwaita"), var("XCURSOR_THEME"), own];
    let name = first(&dirs(), names.into_iter().flatten());
    // 24 is the default, and an older Watari set it for people who never chose a size.
    let size = [large, before("cursor-size"), var("XCURSOR_SIZE")]
        .into_iter()
        .flatten()
        .filter_map(|s| sized(&s))
        .find(|s| s != SIZE);
    let said = format!("{}\n{}\n", name.unwrap_or_default(), size.unwrap_or_default());
    // Without an answer from gsettings nothing is written, and the next call asks again.
    if sure
        && sure_too
        && let Err(e) = write(&file(), &said)
    {
        eprintln!("watari: could not note down your own pointer: {e}");
    }
    said
}
/// Whether somebody has a `default` of their own in these folders. Our link does not count: with
/// it alone, the name would lead on to the system's `default`, which nobody chose.
fn has_default(own: &[PathBuf]) -> bool {
    own.iter()
        .map(|d| d.join("default"))
        .any(|d| d.exists() && fs::read_link(&d).ok().as_deref() != Some(Path::new(NAME)))
}
/// GTK's setting if it differs from the default, and whether gsettings answered.
fn by_hand(key: &str) -> (Option<String>, bool) {
    let Ok(now) = crate::accent::asked(key, false) else { return (None, false) };
    let Ok(usual) = crate::accent::asked(key, true) else { return (None, false) };
    (now.filter(|n| Some(n) != usual.as_ref()).map(|n| bare(&n)), true)
}
fn bare(said: &str) -> String {
    said.trim().trim_matches(['\'', '"']).into()
}

/// The folders that programs look for pointers in.
fn dirs() -> Vec<PathBuf> {
    path(var("XCURSOR_PATH"))
        .split(':')
        .filter(|d| !d.is_empty())
        .map(|d| d.strip_prefix("~/").map_or_else(|| d.into(), |d| home().join(d)))
        .collect()
}
fn first(dirs: &[PathBuf], names: impl Iterator<Item = String>) -> Option<String> {
    names.into_iter().find_map(|n| find(dirs, &n, 0)).map(|y| y.name)
}
/// Finds a theme by its name, as programs do. A theme without an arrow that only inherits from
/// another, as ~/.icons/default does, stands for that other one. Never returns one of ours.
fn find(dirs: &[PathBuf], name: &str, deep: usize) -> Option<Yours> {
    // The name goes into niri's settings and into a command to Hyprland.
    let odd = |c: char| c.is_control() || "/\\\"'".contains(c);
    if deep > 8
        || name.is_empty()
        || name.starts_with('.')
        || name == NAME
        || style_of(name).is_some()
        || name.contains(odd)
    {
        return None;
    }
    let all: Vec<PathBuf> = dirs
        .iter()
        .map(|d| d.join(name))
        .filter(|d| d.is_dir() && fs::read_link(d).ok().as_deref() != Some(Path::new(NAME)))
        .collect();
    if let Some(dir) = all.iter().find(|d| arrow(d).is_some()) {
        return (!by_us(dir)).then(|| Yours { name: name.into(), dir: dir.clone() });
    }
    let index = all.iter().find_map(|d| fs::read_to_string(d.join("index.theme")).ok())?;
    let like = index.lines().find_map(|l| l.trim().strip_prefix("Inherits")?.trim_start().strip_prefix('='))?;
    like.split([',', ';', ':']).map(str::trim).find_map(|n| find(dirs, n, deep + 1))
}
/// The file of its arrow, under the names that themes give it.
pub fn arrow(dir: &Path) -> Option<PathBuf> {
    ["default", "left_ptr", "arrow"]
        .map(|n| dir.join("cursors").join(n))
        .into_iter()
        .find(|f| fs::metadata(f).is_ok_and(|m| m.is_file() && m.len() > 0))
}
/// Whether Watari made it.
pub fn by_us(dir: &Path) -> bool {
    fs::read_to_string(dir.join("index.theme"))
        .is_ok_and(|s| s.lines().any(|l| l.starts_with("Comment=") && l.contains(" by Watari")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn somebodys_own_is_found_as_programs_find_it() {
        let dir = std::env::temp_dir().join(format!("watari-yours-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let (mine, shared) = (dir.join("mine"), dir.join("shared"));
        let put = |at: &Path, index: &str, arrow: &str| {
            write(&at.join("index.theme"), &format!("[Icon Theme]\n{index}\n")).unwrap();
            if !arrow.is_empty() {
                write(&at.join("cursors").join(arrow), "Xcur").unwrap();
            }
        };
        put(&shared.join("Bibata"), "Name=Bibata", "left_ptr");
        put(&mine.join("default"), "Inherits = Gone, Bibata", "");
        put(&shared.join("Round"), "Inherits=Round", "");
        put(&mine.join("xw-pointer-dark"), "Comment=Written by Watari, from x", "default");
        put(&mine.join("xw-pointer-own"), "Comment=Mine", "default");
        put(&mine.join("xw-pointer-drop-dark-red"), "Comment=Drawn by Watari", "default");
        put(&mine.join("Ours"), "Inherits=xw-pointer-dark", "");
        let dirs = [mine.clone(), shared.clone()];
        let is = |name: &str| find(&dirs, name, 0).map(|y| (y.name, y.dir));
        let bibata = Some(("Bibata".to_string(), shared.join("Bibata")));
        assert_eq!(is("Bibata"), bibata);
        assert_eq!(is("default"), bibata, "one that is like another");
        assert_eq!(is("xw-pointer-own").map(|y| y.0).as_deref(), Some("xw-pointer-own"));
        for not in [
            "",
            "Gone",
            "Round",
            "Ours",
            NAME,
            "xw-pointer-dark",
            "xw-pointer-drop-dark-red",
            "../shared/Bibata",
            "a\"b",
        ] {
            assert_eq!(is(not), None, "{not}");
        }
        // The first one that is installed counts, and our own link does not.
        let names = ["xw-pointer-dark", "Gone", "Bibata"].map(String::from);
        assert_eq!(first(&dirs, names.into_iter()).as_deref(), Some("Bibata"));
        fs::remove_dir_all(mine.join("default")).unwrap();
        symlink(shared.join("Bibata"), mine.join(NAME)).unwrap();
        symlink(NAME, mine.join("default")).unwrap();
        assert_eq!(is("default"), None);
        // If the system has a default too, our link must not lead there.
        put(&shared.join("default"), "Inherits=Bibata", "");
        assert_eq!(is("default"), bibata);
        assert!(!has_default(std::slice::from_ref(&mine)), "our own link is not somebody's");
        fs::remove_file(mine.join("default")).unwrap();
        put(&mine.join("default"), "Inherits=Bibata", "");
        assert!(has_default(&[mine]));
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn a_size_is_one_that_every_desktop_takes() {
        assert_eq!((sized("32\n").as_deref(), sized(" 24 ").as_deref()), (Some("32"), Some("24")));
        for not in ["", "0", "-1", "256", "big"] {
            assert_eq!(sized(not), None, "{not}");
        }
        assert_eq!((bare("'Bibata'\n"), bare("32")), ("Bibata".into(), "32".into()));
    }
}
