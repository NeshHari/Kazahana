//! `watari focus`: deep focus, one window and nothing else.
//!
//! The window moves to the middle of the screen, the other windows go out of sight, and
//! the wallpaper behind it is blurred and grainy. M-C-f turns it on and off. Every
//! desktop and the island read the settings from one small file:
//!
//!     ~/.local/state/xw/focus
//!     size 80
//!     blur 60
//!     grain 30
//!
//! size is the share of the screen the window takes, 40 to 100 percent; blur
//! and grain are 0 to 100. The size is read each time the window comes forward,
//! and the island watches the file, so a change shows at once.
//!
//! On xmonad it is a layout (Custom/MyFocus.hs). On niri and Hyprland the bridge does it
//! (bridge.rs), with the same command as xmonad: "command _XW_FOCUS toggle". The code is
//! in focus/niri.rs and focus/hypr.rs. What was changed on the way in is written to
//! $XDG_RUNTIME_DIR/watari/focus-DISPLAY, so that a bridge that restarts meanwhile can
//! still put everything back.

use crate::bridge::here;
use crate::util::{own, state, write};
use crate::wm::{Env, Hyprland, Niri, Wm, Xmonad};
use serde_json::{Value, json};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::{fs, io};

mod hypr;
mod niri;
mod probe;

/// Left, top, width, height.
type Rect = [f64; 4];

/// The middle of the screen, `size` percent of it wide and high, in whole pixels.
fn middle(size: u8, [x, y, w, h]: Rect) -> Rect {
    let part = |n: f64| (n * size as f64 / 100.0).round();
    [x + ((w - part(w)) / 2.0).floor(), y + ((h - part(h)) / 2.0).floor(), part(w), part(h)]
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Focus {
    pub size: u8,
    pub blur: u8,
    pub grain: u8,
}

pub const USUAL: Focus = Focus { size: 80, blur: 60, grain: 30 };

fn file() -> PathBuf {
    state().join("xw").join("focus")
}

impl Focus {
    /// Reads the file. What is missing or wrong in it gets the usual value.
    pub fn parse(text: &str) -> Focus {
        let mut f = USUAL;
        for line in text.lines() {
            let mut words = line.split_whitespace();
            let (Some(name), Some(value)) = (words.next(), words.next().and_then(|v| v.parse::<i64>().ok())) else {
                continue;
            };
            match name {
                "size" => f.size = bound("size", value),
                "blur" => f.blur = bound("blur", value),
                "grain" => f.grain = bound("grain", value),
                _ => {}
            }
        }
        f
    }
    pub fn text(&self) -> String {
        format!("size {}\nblur {}\ngrain {}\n", self.size, self.blur, self.grain)
    }
    /// "60", "+5" or "-5" for one of them.
    pub fn with(mut self, name: &str, how: &str) -> Result<Focus, String> {
        let old = match name {
            "size" => self.size,
            "blur" => self.blur,
            "grain" => self.grain,
            _ => return Err(format!("there is no setting called \"{name}\". Choose size, blur or grain")),
        } as i64;
        let by = |s: &str| s.parse::<i64>().map_err(|_| format!("{how} is not a number"));
        let new = match how.as_bytes().first() {
            Some(b'+') => old.saturating_add(by(&how[1..])?),
            Some(b'-') => old.saturating_sub(by(&how[1..])?),
            // A step stops at the end, but a number that cannot be is said, not quietly taken for another.
            _ => {
                let new = by(how.trim_end_matches('%'))?;
                if i64::from(bound(name, new)) != new {
                    return Err(format!("{name} goes from {} to 100", bound(name, 0)));
                }
                new
            }
        };
        let new = bound(name, new);
        match name {
            "size" => self.size = new,
            "blur" => self.blur = new,
            _ => self.grain = new,
        }
        Ok(self)
    }
}

fn bound(name: &str, value: i64) -> u8 {
    let low = if name == "size" { 40 } else { 0 };
    value.clamp(low, 100) as u8
}

pub fn now() -> Focus {
    Focus::parse(&fs::read_to_string(file()).unwrap_or_default())
}

/// Sends the desktop toggle, in, out, or "again" to read the size again.
fn tell(what: &str) -> Result<(), String> {
    match here() {
        Some((Xmonad, env)) => {
            Xmonad.ask(&env, &format!("command _XW_FOCUS {what}")).map(drop).map_err(|e| e.to_string())
        }
        Some((wm, env)) => match crate::bridge::ask(&env, &format!("command _XW_FOCUS {what}")) {
            Ok(said) if said == "ok" => Ok(()),
            Ok(said) => Err(said.trim_start_matches("error: ").into()),
            Err(_) => Err(format!("\"watari bridge\" does not answer on {}: \"watari parts\" starts it", wm.name())),
        },
        None => Err(crate::bridge::NONE.into()),
    }
}

/// A lock for the bridge: without it, the state it sends to the island could show deep focus
/// half done.
pub fn alone() -> MutexGuard<'static, ()> {
    static ONE: Mutex<()> = Mutex::new(());
    ONE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The workspaces in deep focus, on niri or on Hyprland.
#[derive(Clone, Debug, Default, PartialEq)]
struct All {
    niri: Vec<niri::Deep>,
    hypr: Vec<hypr::Deep>,
}
impl All {
    fn none(&self) -> bool {
        self.niri.is_empty() && self.hypr.is_empty()
    }
}
fn notes(env: &Env) -> PathBuf {
    own().join(format!("focus-{}", env.get("WAYLAND_DISPLAY").map(|d| d.replace('/', "_")).unwrap_or_default()))
}
/// Which run of the desktop this is: a later one may get the same display name.
fn which(env: &Env) -> &str {
    env.get("NIRI_SOCKET").or(env.get("HYPRLAND_INSTANCE_SIGNATURE")).map_or("", String::as_str)
}
fn known(env: &Env) -> All {
    let v: Value = serde_json::from_str(&fs::read_to_string(notes(env)).unwrap_or_default()).unwrap_or_default();
    if v["of"] != which(env) {
        return All::default();
    }
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    All {
        niri: list(&v["niri"]).iter().filter_map(niri::Deep::from_json).collect(),
        hypr: list(&v["hypr"]).iter().filter_map(hypr::Deep::from_json).collect(),
    }
}
/// Whether another niri of this user, such as one in a window, is in deep focus: both use the
/// same deep.kdl.
fn elsewhere(env: &Env) -> bool {
    let mine = notes(env);
    fs::read_dir(own()).into_iter().flatten().flatten().map(|f| f.path()).any(|path| {
        let is_one = path != mine && path.file_name().is_some_and(|n| n.to_string_lossy().starts_with("focus-"));
        let said: Value = if is_one {
            serde_json::from_str(&fs::read_to_string(&path).unwrap_or_default()).unwrap_or_default()
        } else {
            Value::Null
        };
        said["of"].as_str().is_some_and(|socket| UnixStream::connect(socket).is_ok())
    })
}
fn remember(env: &Env, all: &All) -> io::Result<()> {
    if all.none() {
        return fs::remove_file(notes(env))
            .or_else(|e| if e.kind() == io::ErrorKind::NotFound { Ok(()) } else { Err(e) });
    }
    let v = json!({"of": which(env), "niri": all.niri.iter().map(niri::Deep::to_json).collect::<Vec<_>>(), "hypr": all.hypr.iter().map(hypr::Deep::to_json).collect::<Vec<_>>()});
    write(&notes(env), &v.to_string())
}

/// Before a desktop starts: niri would load the layouts that the last one left.
pub fn before(wm: Wm) {
    if wm == Niri {
        let _ = fs::remove_file(niri::file());
    }
}

/// Before a crossing records what is open: puts every window back where it is without deep
/// focus. Returns whether there was any. On xmonad it is only a layout, so there is nothing to do.
pub fn leave(wm: Wm, env: &Env) -> bool {
    if wm == Xmonad || known(env).none() {
        return false;
    }
    match crate::bridge::ask(env, "command _XW_FOCUS leave") {
        Ok(said) if said == "ok" => {}
        Ok(said) => crate::session::log(&format!("deep focus: {said}")),
        Err(e) => crate::session::log(&format!("deep focus: the bridge does not answer: {e}")),
    }
    true
}

/// Carries out a command to the bridge: toggle, in, out, again (the size has changed), or leave
/// (end it on every workspace, without animation, for a crossing). The caller holds `alone`.
pub fn obey(wm: Wm, env: &Env, what: &str) -> io::Result<()> {
    let (mut all, size) = (known(env), now().size);
    let done = match wm {
        Niri => {
            let desk = niri::Niri { env };
            let on = desk.used().ok().filter(|ws| all.niri.iter().any(|d| d.ws == *ws));
            match (what, on) {
                ("in" | "toggle", None) => desk.enter(&mut all.niri, size),
                ("out" | "toggle", Some(ws)) => desk.leave(&mut all.niri, ws, size, false),
                ("again", _) => desk.again(&mut all.niri, size),
                ("leave", _) => all.niri.clone().iter().try_for_each(|d| desk.leave(&mut all.niri, d.ws, size, true)),
                ("in" | "out", _) => Ok(()),
                _ => Err(io::Error::other("not understood")),
            }
        }
        Hyprland => {
            let desk = hypr::Hypr { env };
            let on = desk.used().ok().filter(|ws| all.hypr.iter().any(|d| d.ws == *ws));
            match (what, on) {
                ("in" | "toggle", None) => desk.enter(&mut all.hypr, size),
                ("out" | "toggle", Some(ws)) => desk.leave(&mut all.hypr, ws),
                ("again", _) => desk.again(&all.hypr, size),
                ("leave", _) => all.hypr.clone().iter().try_for_each(|d| desk.leave(&mut all.hypr, d.ws)),
                ("in" | "out", _) => Ok(()),
                _ => Err(io::Error::other("not understood")),
            }
        }
        Xmonad => Err(io::Error::other("xmonad has a layout for it")),
    };
    // Also after an error: what is still on has to be on record to be undone later.
    remember(env, &all)?;
    done
}

/// Called by the bridge whenever the desktop has changed: another window may be in front. Also
/// adds to the state for the island what xmonad says there: the layout "Focus N" on workspaces in
/// deep focus, and the place of the window in front. The hidden windows get no place.
pub fn follow(wm: Wm, env: &Env, desk: &mut Value) {
    let mut all = known(env);
    if all.none() {
        if wm == Niri
            && niri::file().exists()
            && !elsewhere(env)
            && let Err(e) = (niri::Niri { env }).clean()
        {
            eprintln!("deep focus: {e}");
        }
        return;
    }
    let size = now().size;
    let changed = match wm {
        Niri => niri::Niri { env }.follow(&mut all.niri, size),
        Hyprland => hypr::Hypr { env }.follow(&mut all.hypr, size),
        Xmonad => Ok(false),
    };
    match changed {
        Ok(false) => {}
        // Also after an error: some of it may have been done.
        Ok(true) | Err(_) => drop(remember(env, &all)),
    }
    if let Err(e) = changed {
        eprintln!("deep focus: {e}");
    }
    for (ws, front, place) in niri::told(&all.niri, size).into_iter().chain(hypr::told(&all.hypr, size)) {
        say(desk, ws, front.as_deref(), place, size);
    }
}
fn say(desk: &mut Value, ws: u64, front: Option<&str>, place: Rect, size: u8) {
    let Some(i) = desk["ws"].as_array().and_then(|a| a.iter().position(|w| w["id"] == ws)) else { return };
    let name = format!("Focus {size}");
    let screen = desk["screens"].as_array().and_then(|s| s.iter().position(|s| s["ws"] == i));
    if screen.is_some_and(|s| desk["focus"] == s) {
        desk["layout"] = json!(name);
    }
    desk["ws"][i]["layout"] = json!(name);
    for w in desk["ws"][i]["wins"].as_array_mut().into_iter().flatten() {
        if w["id"].as_str() == front {
            for (k, v) in ["x", "y", "w", "h"].into_iter().zip(place) {
                w[k] = json!(v.round() as i64);
            }
        } else if w["float"] != true {
            for k in ["x", "y", "w", "h", "near"] {
                w.as_object_mut().map(|w| w.remove(k));
            }
        }
    }
}

pub fn run(args: &[&str]) -> Result<(), String> {
    match args {
        [] => {
            print!("{}", now().text());
            Ok(())
        }
        ["toggle" | "in" | "out"] => tell(args[0]),
        ["reset"] => save(USUAL, true),
        [name, how] => save(now().with(name, how)?, *name == "size"),
        _ => {
            Err("usage: watari focus [toggle | in | out | size N | blur N | grain N | reset]; N may be +5 or -5".into())
        }
    }
}

fn save(f: Focus, resize: bool) -> Result<(), String> {
    write(&file(), &f.text()).map_err(|e| e.to_string())?;
    print!("{}", f.text());
    // A window that is in deep focus now takes the new size at once.
    if resize && here().is_some() {
        let _ = tell("again");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_is_there_and_the_usual_for_the_rest() {
        assert_eq!(Focus::parse("size 70\nnonsense\ngrain 999\n"), Focus { size: 70, blur: 60, grain: 100 });
        assert_eq!(Focus::parse(""), USUAL);
        assert_eq!(Focus::parse("size 3"), Focus { size: 40, ..USUAL });
    }

    #[test]
    fn steps_and_stays_within_bounds() {
        assert_eq!(USUAL.with("size", "+5").unwrap().size, 85);
        assert_eq!(USUAL.with("size", "+50").unwrap().size, 100);
        assert_eq!(USUAL.with("blur", "-70").unwrap().blur, 0);
        assert_eq!(USUAL.with("grain", "45%").unwrap().grain, 45);
        assert!(USUAL.with("glow", "5").is_err());
        assert!(USUAL.with("size", "big").is_err());
        assert_eq!(USUAL.with("size", "900").unwrap_err(), "size goes from 40 to 100");
        assert_eq!(USUAL.with("blur", "-9223372036854775807").unwrap().blur, 0);
    }

    #[test]
    fn writes_what_it_reads() {
        let f = Focus { size: 66, blur: 12, grain: 0 };
        assert_eq!(Focus::parse(&f.text()), f);
    }
}
