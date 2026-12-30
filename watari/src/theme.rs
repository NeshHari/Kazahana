//! `watari theme`: Catppuccin, Ukiyo, Rosé Pine or Gruvbox, dark or light, everywhere at once,
//! while everything runs.
//!
//! The colours are in themes/*.toml; themes/build turns them into a file for
//! each program. This only writes down which theme is chosen, and tells the
//! programs that can change while they run:
//!
//! - the island and its lock screen watch the state file themselves;
//! - niri reads its theme.kdl again when it changes;
//! - Hyprland gets `xw_theme(name)` through hyprctl eval;
//! - xmonad restarts, which keeps every window where it is;
//! - Ghostty's open windows read their config again on SIGUSR2;
//! - fish gets it through the universal variable xw_theme, and changes the
//!   prompt with it;
//! - btop, Neovim, lazygit and GTK programs get it with the accent, in accent.rs;
//! - the wallpaper changes to the new theme's, if it was one of ours;
//! - Qt programs read their palette again (qt.rs), and the pointer is drawn in
//!   the new colours (pointer/mod.rs);
//! - GTK and the browsers get the colour scheme from gsettings, which the
//!   desktop portal passes on.

use crate::bridge::here;
use crate::timeline;
use crate::util::{alone, config, quietly, state, write};
use crate::wm::*;
use std::fs;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::thread::{self, ScopedJoinHandle};
use std::time::{Duration, Instant, SystemTime};

/// Every theme, in themes/build's order: each dark one, then its light pair.
pub const ALL: [&str; 8] =
    ["dark", "light", "ukiyo", "ukiyo-light", "rose-pine", "rose-pine-light", "gruvbox", "gruvbox-light"];

fn file(what: &str) -> PathBuf {
    state().join("xw").join(what)
}

fn read(what: &str) -> Option<String> {
    fs::read_to_string(file(what)).ok().map(|s| s.trim().to_string()).filter(|s| ALL.contains(&s.as_str()))
}

/// The theme chosen last; "dark" before any was.
pub fn now() -> String {
    read("theme").unwrap_or_else(|| "dark".into())
}

pub fn light(name: &str) -> bool {
    name == "light" || name.ends_with("-light")
}

/// The light theme of a dark one, or the dark one of a light one.
pub fn pair(name: &str) -> String {
    match name.strip_suffix("-light") {
        Some(dark) => dark.into(),
        None if name == "light" => "dark".into(),
        None if name == "dark" => "light".into(),
        None => format!("{name}-light"),
    }
}

/// What `toggle` and `next` go to from `now`. Toggle goes to the theme's pair;
/// if `now` no longer exists, to the pair of the last dark theme.
pub fn after(now: &str, what: &str, last_dark: &str) -> String {
    match what {
        "toggle" if ALL.contains(&now) => pair(now),
        "toggle" => pair(last_dark),
        _ => {
            let i = ALL.iter().position(|t| *t == now).unwrap_or(0);
            ALL[(i + 1) % ALL.len()].into()
        }
    }
}

pub fn run(args: &[&str]) -> Result<(), String> {
    match args {
        [] => println!("{}", now()),
        ["list"] => {
            let n = now();
            for t in ALL {
                println!("{} {t}", if t == n { "*" } else { " " });
            }
        }
        ["follow"] => println!("{}", if read_follow() { "on" } else { "off" }),
        ["follow", on @ ("on" | "off")] => {
            write(&file("follow"), &format!("{on}\n")).map_err(|e| e.to_string())?;
        }
        // A name comes from the user, and goes to the island, which keeps the choice and calls back with the colour.
        ["accent", name]
            if here().is_some()
                && let Some(name) = ["next", "theme", "wallpaper"]
                    .contains(name)
                    .then(|| name.to_string())
                    .or_else(|| crate::accent::called(&data(&now()), name)) =>
        {
            crate::util::words(crate::bridge::ui(&format!("accent {name}")))?
        }
        ["accent", colour] => accent(colour, None)?,
        // From the island, whose theme may be the one before.
        ["accent", colour, from] if ALL.contains(from) => accent(colour, Some(from))?,
        ["accent"] => return Err(format!("which accent? {}", choices(&data(&now())))),
        [what @ ("toggle" | "next")] => wished(|now| after(now, what, &read("dark").unwrap_or_else(|| "dark".into())))?,
        [name] if ALL.contains(name) => set(name)?,
        [name] => return Err(format!("there is no theme called \"{name}\". Choose {}", ALL.join(", "))),
        _ => return Err(crate::commands::misused()),
    }
    Ok(())
}

fn choices(theme: &serde_json::Value) -> String {
    format!("Choose {}, next, theme or wallpaper", crate::accent::labels(theme).join(", "))
}

fn read_follow() -> bool {
    fs::read_to_string(file("follow")).map(|s| s.trim() == "on").unwrap_or(false)
}

/// A made-up theme for the tests, with the pictures of Ukiyo.
#[cfg(test)]
pub const GUEST: &str = "guest";

/// The theme as themes/build wrote it for the island.
pub fn data(name: &str) -> serde_json::Value {
    #[cfg(test)]
    if name == GUEST {
        return serde_json::json!({ "walls": "ukiyo", "wallpaper": "susuki.png" });
    }
    // The tests go by this repository's themes, not by those of whoever runs them.
    let island = if cfg!(test) {
        concat!(env!("CARGO_MANIFEST_DIR"), "/../quickshell/.config/quickshell/island").into()
    } else {
        config().join("quickshell/island")
    };
    let json = fs::read_to_string(island.join(format!("themes/{name}.json"))).unwrap_or_default();
    serde_json::from_str(&json).unwrap_or_default()
}

/// The opacity the theme gives the terminal.
fn opacity(name: &str) -> f64 {
    data(name)["opacity"].as_f64().unwrap_or(0.86)
}

/// The folder in ~/wallpapers that has the theme's pictures: its own, or that of the theme it shares them with.
pub fn walls(name: &str) -> String {
    data(name)["walls"].as_str().unwrap_or(name).into()
}

/// The picture the theme is drawn for: Yoake for Ukiyo, Nagisa for Catppuccin.
pub fn wallpaper(name: &str) -> Option<String> {
    data(name)["wallpaper"].as_str().map(String::from)
}

/// The theme asked for last, while it is being changed: its name, and the pid of the
/// Watari that changes it. None if that Watari has died.
fn wish() -> Option<(String, String)> {
    coming(&fs::read_to_string(file("wish")).ok()?)
}
fn coming(said: &str) -> Option<(String, String)> {
    let (name, who) = said.trim().split_once(' ')?;
    // Pids are reused: after a restart of the machine it may be any program's.
    let ours = fs::read_to_string(PathBuf::from("/proc").join(who).join("comm")).is_ok_and(|c| c.starts_with("watari"));
    (ALL.contains(&name) && ours).then(|| (name.into(), who.into()))
}

pub fn set(name: &str) -> Result<(), String> {
    if !ALL.contains(&name) {
        return Err(format!("there is no theme called \"{name}\""));
    }
    wished(|_| name.into())
}

/// A change takes a moment, and only one runs at a time. If several are asked for
/// quickly, the last one wins: those before it that have not begun are skipped,
/// and "toggle" starts from the theme asked for last, not from the one on the screen.
fn wished(next: impl Fn(&str) -> String) -> Result<(), String> {
    let asked = SystemTime::now();
    let me = std::process::id().to_string();
    let name = {
        let _alone = alone("wish.lock")?;
        let name = next(&wish().map_or_else(now, |w| w.0));
        write(&file("wish"), &format!("{name} {me}\n")).map_err(|e| e.to_string())?;
        name
    };
    // The island begins to show it at once, also while this waits for its turn.
    let _ = crate::bridge::ui(&format!("wells {name}"));
    let mine = || wish().is_some_and(|w| w.1 == me);
    let _turn = crate::accent::turn()?;
    if !mine() {
        return Ok(());
    }
    let changed = change(&name, asked);
    let _alone = alone("wish.lock")?;
    if mine() {
        let _ = fs::remove_file(file("wish"));
        let _ = crate::bridge::ui("wells");
    }
    changed
}

fn change(name: &str, asked: SystemTime) -> Result<(), String> {
    let e = |e: std::io::Error| e.to_string();
    timeline::begin(&format!("theme {name}"));

    let theme = data(name);
    let chosen = crate::accent::chosen(&theme).ok_or(format!("the theme {name} has no accents. Run themes/build"))?;
    let niri = config().join("niri");
    let kdl = fs::read_to_string(niri.join(format!("themes/{name}.kdl"))).ok();
    let here = here();
    let pointer = OnceLock::new();

    let change = |drawn: ScopedJoinHandle<_>| -> Result<(), String> {
        // If the pointer cannot be drawn the theme changes anyway, and the error comes at the end.
        let pointer =
            pointer.get_or_init(|| drawn.join().unwrap_or_else(|_| Err("the pointer could not be drawn".into())));
        timeline::mark("ready");
        // The wallpaper is written first: the island watches the theme's file
        // (`begun` makes sure that there is one) and then reads both.
        let wall = alone("wallpaper.lock")?;
        let _ = crate::wallpaper::follow(name, asked);
        write(&file("theme"), &format!("{name}\n")).map_err(e)?;
        drop(wall);
        // From here on the theme is the new one: an error is reported, and the rest goes on.
        let worn =
            pointer.as_ref().map_or(Ok(()), |p| crate::pointer::wear(p).map_err(|e| format!("the pointer: {e}")));
        let dark = if light(name) { Ok(()) } else { write(&file("dark"), &format!("{name}\n")).map_err(e) };
        // Not before the picture is taken: a terminal that starts or reads its config by itself would be in the
        // new colours in it.
        let ghostty = ghostty(name, &theme, &chosen);
        let terminals = matches!(ghostty, Ok(true)).then(|| crate::repaint::ghostty(&config().join("ghostty/theme")));
        // niri watches its files, so theme.kdl is overwritten with the theme's.
        let niri = kdl.as_ref().map_or(Ok(()), |kdl| write(&niri.join("theme.kdl"), kdl).map_err(e));
        thread::scope(|s| {
            s.spawn(|| {
                match &here {
                    Some((Hyprland, env)) => drop(Hyprland.ask(env, &format!("eval xw_theme(\"{name}\")"))),
                    Some((Xmonad, env)) => again_there(env),
                    _ => {}
                }
                timeline::mark("desktop");
            });
            // Not with --no-config: fish then keeps no universal variable, and no open shell hears of it.
            s.spawn(|| quietly("fish", &["-c", &format!("set -U xw_theme {name}")]));
            if let Ok(pointer) = pointer {
                s.spawn(|| crate::pointer::tell(pointer, &here, true));
            }
            s.spawn(|| {
                if let Some(t) = terminals {
                    t.wait();
                    timeline::mark("terminals");
                }
            });
            let painted = crate::accent::paint(name, &theme, &chosen);
            timeline::mark("programs");
            painted
        })
        .and(dark)
        .and(niri)
        .and(ghostty.map(drop))
        .and(worn)
    };
    // Under the island's curtain, which shows the old screen until everything has
    // changed. It also hides xmonad's restart.
    let changed = thread::scope(|s| {
        // It takes time and cannot be seen, so it is done while the curtain comes.
        let drawn = s.spawn(|| crate::pointer::ready(name, &theme, &chosen));
        match &here {
            Some((_, env)) => crate::still::under_curtain(env, || change(drawn)),
            None => change(drawn),
        }
    });
    timeline::end("done");
    // A window out of sight draws in the new colours only once it is asked to, and since 26.12 niri asks it no
    // more by itself. An older niri does not know the word. It does not reach a program that sleeps while it is
    // out of sight, as Ghostty does: that one changes when you go there, 0.08 s after at most.
    if let Some((Niri, env)) = &here {
        let _ = Niri.action(env, "ForceSendFrameCallbacks", serde_json::json!({}));
    }
    crate::pointer::finish();
    changed.and(pointer.into_inner().map_or(Ok(()), |p| p.map(drop)))
}

/// Restarts xmonad, which keeps every window, and waits until it is back.
fn again_there(env: &Env) {
    let desk = crate::util::runtime().join("xmonad/_DESK");
    let was = fs::metadata(&desk).and_then(|m| m.modified()).ok();
    if Xmonad.ask(env, "restart").is_err() {
        return;
    }
    // It writes this file when it starts.
    let end = Instant::now() + Duration::from_millis(900);
    while Instant::now() < end && fs::metadata(&desk).and_then(|m| m.modified()).ok() == was {
        thread::sleep(Duration::from_millis(4));
    }
}

/// The accent that the island has worked out, a colour of the theme `from`. Nothing to do if `watari theme`
/// was first. If the theme has changed since, while this waited for its turn, the colour means its name.
fn accent(colour: &str, from: Option<&str>) -> Result<(), String> {
    let _turn = crate::accent::turn()?;
    let name = now();
    let theme = data(&name);
    let chosen = match from {
        Some(from) if from != name => {
            crate::accent::meant(&theme, &data(from), colour, || crate::accent::chosen(&theme))
        }
        _ => crate::accent::find(&theme, colour),
    };
    let chosen = chosen.ok_or_else(|| match colour {
        "next" | "theme" | "wallpaper" => format!("\"{colour}\" needs the desktop to be running"),
        _ => format!("the theme {name} has no accent \"{colour}\". {}", choices(&theme)),
    })?;
    if crate::accent::is(&name, &chosen) {
        return Ok(());
    }
    // If something else wrote the theme's file, the wallpaper has not changed yet
    // either.
    if crate::accent::painted().is_none_or(|p| p != name) {
        let _wall = alone("wallpaper.lock")?;
        let _ = crate::wallpaper::follow(&name, SystemTime::now());
    }
    paint(&name, &theme, &chosen)
}

/// Makes the theme's file before the island starts, which can only watch a file that exists.
pub fn begun() {
    if !file("theme").exists() {
        let _ = write(&file("theme"), &format!("{}\n", now()));
    }
    let _ = crate::wallpaper::begun();
}

/// Writes the colours for `wm` before it starts, so that it has them from its first picture on, also
/// on a machine where nobody has changed the theme yet.
pub fn before(wm: Wm) -> std::io::Result<()> {
    if let Some(accent) = crate::accent::chosen(&data(&now())) {
        crate::bridge::border_before(wm, &accent)?;
    }
    if wm != Niri {
        return Ok(());
    }
    let niri = config().join("niri");
    let (kdl, to) = (fs::read_to_string(niri.join(format!("themes/{}.kdl", now())))?, niri.join("theme.kdl"));
    // An equal file stays as it is: another niri may be reading it.
    if fs::read_to_string(&to).is_ok_and(|old| old == kdl) { Ok(()) } else { write(&to, &kdl) }
}

/// Writes the colours again when a desktop starts, so that a new setup has them
/// before a theme is chosen.
pub fn again() -> Result<(), String> {
    let _turn = crate::accent::turn()?;
    let name = now();
    let theme = data(&name);
    let chosen = crate::accent::chosen(&theme).ok_or(format!("the theme {name} has no accents. Run themes/build"))?;
    paint(&name, &theme, &chosen)
}

/// Gives the theme and the accent to all programs.
fn paint(name: &str, theme: &serde_json::Value, chosen: &crate::accent::Accent) -> Result<(), String> {
    if ghostty(name, theme, chosen)? {
        signal("ghostty", libc::SIGUSR2);
    }
    // The pointer in parallel, so that the rest does not wait for it.
    thread::scope(|s| {
        s.spawn(|| crate::pointer::follow(name, theme, chosen).unwrap_or_else(|e| eprintln!("watari: {e}")));
        crate::accent::paint(name, theme, chosen)
    })
}
/// Writes the file that Ghostty's config includes. Returns whether it has changed.
fn ghostty(name: &str, theme: &serde_json::Value, chosen: &crate::accent::Accent) -> Result<bool, String> {
    let dir = config().join("ghostty");
    if !dir.is_dir() {
        return Ok(false);
    }
    let text =
        format!("theme = xw-{name}\nbackground-opacity = {}\n{}", opacity(name), crate::accent::ghostty(theme, chosen));
    if fs::read_to_string(dir.join("theme")).is_ok_and(|old| old == text) {
        return Ok(false);
    }
    write(&dir.join("theme"), &text).map_err(|e| e.to_string())?;
    Ok(true)
}

/// Sends a signal to every process of that name that belongs to this user. Nix
/// starts some programs as .NAME-wrapped, and Linux keeps fifteen letters of a name.
/// Only processes that catch the signal get it, because it would end any other, such as
/// a Ghostty that is just starting; that one reads the new colours anyway. Returns their pids.
pub fn signal(name: &str, sig: i32) -> Vec<i32> {
    let me = unsafe { libc::getuid() };
    let wrapped: String = format!(".{name}-wrapped").chars().take(15).collect();
    let mut told = vec![];
    let Ok(all) = fs::read_dir("/proc") else { return told };
    for p in all.flatten() {
        let Some(pid) = p.file_name().to_str().and_then(|s| s.parse::<i32>().ok()) else { continue };
        let ours = fs::metadata(p.path()).map(|m| std::os::unix::fs::MetadataExt::uid(&m) == me).unwrap_or(false);
        let comm = fs::read_to_string(p.path().join("comm")).unwrap_or_default();
        if ours
            && (comm.trim() == name || comm.trim() == wrapped)
            && listens(&fs::read_to_string(p.path().join("status")).unwrap_or_default(), sig)
        {
            unsafe { libc::kill(pid, sig) };
            told.push(pid);
        }
    }
    told
}

/// Whether a process catches a signal, from its /proc status.
fn listens(status: &str, sig: i32) -> bool {
    let caught =
        status.lines().find_map(|l| l.strip_prefix("SigCgt:")).and_then(|m| u64::from_str_radix(m.trim(), 16).ok());
    caught.is_some_and(|m| m >> (sig - 1) & 1 == 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn a_signal_is_only_for_those_that_listen() {
        assert!(listens("Name:\tx\nSigCgt:\t0000000000000800\n", 12));
        assert!(!listens("Name:\tx\nSigCgt:\t0000000000000400\n", 12));
        assert!(!listens("Name:\tx\n", 12));
    }

    // With a real process: SIGUSR2 would end a `sleep`.
    #[test]
    fn a_program_that_does_not_listen_lives_on() {
        let mut sleep = Command::new("sleep").arg("5").spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(200));
        signal("sleep", libc::SIGUSR2);
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert!(sleep.try_wait().unwrap().is_none());
        let _ = sleep.kill();
        let _ = sleep.wait();
    }

    #[test]
    fn a_wish_ends_with_the_watari_that_brings_it() {
        let me = std::process::id().to_string();
        assert_eq!(coming(&format!("light {me}\n")), Some(("light".into(), me)));
        // Another program that has the same pid after a restart of the machine.
        let mut other = Command::new("sleep").arg("5").spawn().unwrap();
        while fs::read_to_string(format!("/proc/{}/comm", other.id())).is_ok_and(|c| c.starts_with("watari")) {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(coming(&format!("light {}\n", other.id())), None);
        let _ = other.kill();
        let _ = other.wait();
        for gone in ["light 999999999\n", "gone 1\n", "light\n", ""] {
            assert_eq!(coming(gone), None, "{gone}");
        }
    }

    #[test]
    fn toggle_stays_in_its_pair_and_next_goes_round_all() {
        assert_eq!(after("dark", "toggle", "dark"), "light");
        assert_eq!(after("light", "toggle", "dark"), "dark");
        assert_eq!(after("dark", "next", "dark"), "light");
        assert_eq!(after("gone", "next", "dark"), "light");
        assert_eq!(after("ukiyo", "toggle", "ukiyo"), "ukiyo-light");
        assert_eq!(after("ukiyo-light", "toggle", "ukiyo"), "ukiyo");
        assert_eq!(after("light", "next", "dark"), "ukiyo");
        assert_eq!(after(ALL[ALL.len() - 1], "next", "ukiyo"), ALL[0]);
        assert_eq!(after("gone", "toggle", "ukiyo"), "ukiyo-light");
    }

    // ALL has to be the list that themes/build writes for the island.
    #[test]
    fn the_same_themes_as_themes_build() {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../quickshell/.config/quickshell/island/themes/index.json");
        let index: serde_json::Value = serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap();
        let themes = index["themes"].as_array().unwrap();
        let names: Vec<&str> = themes.iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert_eq!(names, ALL);
        for t in themes {
            let name = t["name"].as_str().unwrap();
            assert_eq!(pair(name), t["pair"].as_str().unwrap(), "{name}");
            assert_eq!(light(name), t["light"].as_bool().unwrap(), "{name}");
        }
    }
}
