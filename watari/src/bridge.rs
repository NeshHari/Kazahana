//! Gives niri and Hyprland the interface to the island that xmonad has: a file that says
//! what is on the screen, and a socket that takes xmonad's commands.

use crate::clipboard::front::{Fronts, in_front};
use crate::util::*;
use crate::wm::*;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;
use std::{fs, io, thread};

/// The error where only a running desktop can answer.
pub const NONE: &str = "no desktop is running here. To start one: watari run";

pub fn here() -> Option<(Wm, Env)> {
    let env: Env = ENV.iter().filter_map(|n| Some((n.to_string(), var(n)?))).collect();
    let wm = match var("WATARI_DESK").and_then(|n| Wm::parse(&n)) {
        Some(wm) => wm,
        None if env.contains_key("HYPRLAND_INSTANCE_SIGNATURE") => Hyprland,
        None if env.contains_key("NIRI_SOCKET") => Niri,
        None if env.contains_key("WAYLAND_DISPLAY") && xmonad_socket(&env).exists() => Xmonad,
        None => return None,
    };
    if !wm.up(&env)
        && let Some(now) = instead(&env)
    {
        return Some(now);
    }
    Some((wm, env))
}
/// A shell in a kept terminal lives on after a change of desktop, and its variables still name the one before. The
/// session knows the one of now. Not for a desktop in a window: that has a screen of its own, or is just starting.
fn instead(env: &Env) -> Option<(Wm, Env)> {
    let said = crate::util::ask(&own().join("watari.sock"), "where\n", patience(500), true).ok()?;
    let (wm, now) = serde_json::from_str::<(String, Env)>(&said).ok()?;
    let wm = Wm::parse(&wm)?;
    let display = env.get("WAYLAND_DISPLAY");
    let same = display == now.get("WAYLAND_DISPLAY") || display.is_none_or(|d| !runtime().join(d).exists());
    (same && wm.up(&now)).then_some((wm, now))
}
fn xmonad_socket(env: &Env) -> PathBuf {
    runtime().join(format!("xmonad-river-{}.sock", env["WAYLAND_DISPLAY"]))
}
/// Sends a line to the bridge of this desktop and returns its answer.
pub fn ask(env: &Env, line: &str) -> io::Result<String> {
    crate::util::ask(&file("bridge", env).with_extension("sock"), &format!("{line}\n"), patience(5000), true)
}
fn file(what: &str, env: &Env) -> PathBuf {
    own().join(format!("{what}-{}", env.get("WAYLAND_DISPLAY").map(|d| d.replace('/', "_")).unwrap_or_default()))
}

pub fn ui_command(args: &[&str]) -> Result<(), String> {
    if args.is_empty() { Err(crate::commands::misused()) } else { words(ui(&args.join(" "))) }
}
/// What a key asks of the island: "launcher", "volume +1".
pub fn ui(words: &str) -> io::Result<()> {
    let (wm, env) = here().ok_or_else(|| io::Error::other(NONE))?;
    tell(wm, &env, words)
}
/// The same for the island of a desktop that is not that of this process.
pub fn tell(wm: Wm, env: &Env, words: &str) -> io::Result<()> {
    let path = words_of(wm, env);
    write(&path, &queue(&fs::read_to_string(&path).unwrap_or_default(), words, now_ms()))
}
fn words_of(wm: Wm, env: &Env) -> PathBuf {
    if wm == Xmonad { runtime().join("xmonad/_ISLAND") } else { file("ui", env) }
}
/// Called once this desktop is gone. The next one may have a display of the same name, and its island takes
/// what was asked for a moment ago as meant for itself: the card with the desktops, open for an instant, had
/// the keyboard there, and Hyprland then refused every change of focus while the windows were put in order.
pub fn forget(wm: Wm, env: &Env) {
    let _ = write(&words_of(wm, env), "");
}
/// The last eight requests, a line for each with its time, so that the island misses none
/// when two come close together. No two have the same time. xmonad writes the file in the
/// same way (MyIsland.hs).
fn queue(before: &str, word: &str, now: u128) -> String {
    let kept: Vec<&str> = before.lines().filter(|l| l.contains(" @")).collect();
    let kept = &kept[kept.len().saturating_sub(7)..];
    let last = kept.last().and_then(|l| l.rsplit_once(" @")?.1.parse::<u128>().ok()).unwrap_or(0);
    let old: String = kept.iter().map(|l| format!("{l}\n")).collect();
    format!("{old}{word} @{}\n", now.max(last + 1))
}
#[test]
fn words_wait_for_the_island() {
    let one = queue("", "launcher", 5);
    assert_eq!(one, "launcher @5\n");
    // At the same time, and after the clock was set back.
    assert_eq!(queue(&one, "volume +1", 5), "launcher @5\nvolume +1 @6\n");
    assert_eq!(queue(&one, "volume +1", 2), "launcher @5\nvolume +1 @6\n");
    let many = (10..30).fold(one, |all, n| queue(&all, "volume +1", n));
    assert_eq!(many.lines().count(), 8);
    assert!(many.ends_with("volume +1 @29\n"));
}

pub fn run() -> io::Result<()> {
    let (wm, env) = here().ok_or_else(|| io::Error::other(NONE))?;
    if wm == Xmonad {
        return Err(io::Error::other("xmonad needs no bridge: it talks to the island itself"));
    }
    let path = file("bridge", &env).with_extension("sock");
    fs::create_dir_all(own())?;
    let _ = fs::remove_file(&path);
    let door = UnixListener::bind(&path)?;
    let (tell, told) = mpsc::channel::<()>();
    let (known, again) = (env.clone(), tell.clone());
    thread::spawn(move || {
        for guest in door.incoming().flatten() {
            let (env, again) = (known.clone(), again.clone());
            thread::spawn(move || serve(wm, &env, guest, &again));
        }
    });

    let mut events = UnixStream::connect(wm.events(&env).ok_or_else(|| io::Error::other("no events"))?)?;
    if wm == Niri {
        events.write_all(b"\"EventStream\"\n")?;
    }
    thread::spawn(move || {
        let mut part = [0u8; 65536];
        // When the desktop ends, so does the bridge.
        while matches!(events.read(&mut part), Ok(n) if n > 0) {
            if tell.send(()).is_err() {
                return;
            }
        }
        std::process::exit(0);
    });

    let (file, mut last, mut fronts) = (file("desk", &env), String::new(), Fronts::default());
    // An earlier desktop with the same WAYLAND_DISPLAY may have left one.
    let _ = fs::remove_file(&file);
    loop {
        // Events that come together are answered with one update.
        while told.recv_timeout(Duration::from_millis(3)).is_ok() {}
        let one = crate::focus::alone();
        let known = wm.desk(&env).map(|mut desk| {
            crate::focus::follow(wm, &env, &mut desk);
            desk
        });
        drop(one);
        if let Ok(mut desk) = known {
            fronts.come(&in_front(&desk));
            desk["fronts"] = fronts.told();
            let text = desk.to_string();
            if text != last {
                write(&file, &format!("{text}\n"))?;
                last = text;
            }
            if told.recv().is_err() {
                return Ok(());
            }
        } else if told.recv_timeout(Duration::from_millis(200)) == Err(mpsc::RecvTimeoutError::Disconnected) {
            return Ok(());
            // Otherwise the desktop did not answer: ask again, because the next event may be long in coming.
        }
    }
}

fn serve(wm: Wm, env: &Env, guest: UnixStream, again: &mpsc::Sender<()>) {
    let _ = guest.set_read_timeout(Some(Duration::from_secs(5)));
    let mut line = String::new();
    if BufReader::new(&guest).take(4096).read_line(&mut line).is_err() {
        return;
    }
    let said = match obey(wm, env, line.trim()) {
        Ok(()) => "ok".to_string(),
        Err(e) => format!("error: {e}"),
    };
    let _ = again.send(());
    let _ = writeln!(&guest, "{said}");
}
fn obey(wm: Wm, env: &Env, line: &str) -> io::Result<()> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let number = |s: &str| s.parse::<usize>().map_err(io::Error::other);
    match words[..] {
        ["command", "_NET_CURRENT_DESKTOP", n] => wm.view(env, number(n)?),
        ["command", "_NET_ACTIVE_WINDOW", id, ..] => wm.focus(env, id),
        ["command", "_NET_CLOSE_WINDOW", id] => wm.close(env, id),
        ["command", "_NET_WM_DESKTOP", id, n] => wm.send(env, id, number(n)?),
        ["command", "_ISLAND_ACCENT", colour, companion] => accent(wm, env, colour, companion),
        ["command", "_XW_FOCUS", what] => {
            let _one = crate::focus::alone();
            crate::focus::obey(wm, env, what)
        }
        ["stop"] => wm.quit(env),
        _ => Err(io::Error::other("not understood")),
    }
}
/// Where the desktop finds the two colours of that border as it starts, without a #: niri in a file it
/// includes, Hyprland in one that hyprland.lua reads. An equal file stays as it is.
fn border(wm: Wm, from: &str, to: &str) -> io::Result<()> {
    let Some((file, text)) = border_file(wm, from, to) else { return Ok(()) };
    if fs::read_to_string(&file).is_ok_and(|old| old == text) { Ok(()) } else { write(&file, &text) }
}
fn border_file(wm: Wm, from: &str, to: &str) -> Option<(PathBuf, String)> {
    match wm {
        Niri => Some((
            config().join("niri/accent.kdl"),
            format!(
                "layout {{\n    border {{\n        active-gradient from=\"#{from}\" to=\"#{to}\" angle=135\n    }}\n}}\n"
            ),
        )),
        Hyprland => Some((state().join("xw/border"), format!("{from} {to}\n"))),
        Xmonad => None,
    }
}
#[test]
fn both_read_the_border_as_they_start() {
    let said = |wm| border_file(wm, "f6c177", "ebbcba").map(|(file, text)| (file, text.trim_end().to_string()));
    let (file, text) = said(Niri).unwrap();
    // It is included after the theme's.
    let config = include_str!("../../niri/.config/niri/config.kdl");
    assert!(config.find("\"accent.kdl\"").unwrap() > config.find("\"theme.kdl\"").unwrap());
    assert!(file.ends_with("niri/accent.kdl") && text.contains("from=\"#f6c177\""));
    let (file, text) = said(Hyprland).unwrap();
    assert!(file.ends_with("xw/border") && text == "f6c177 ebbcba");
    assert!(include_str!("../../hypr/.config/hypr/hyprland.lua").contains("kept(\"xw/border\")"));
}
/// Called before `wm` starts: the accent may have changed on another desktop since it last ran, and its first
/// picture is to have the one of now.
pub fn border_before(wm: Wm, accent: &crate::accent::Accent) -> io::Result<()> {
    border(wm, accent.colour.trim_start_matches('#'), accent.companion.trim_start_matches('#'))
}
/// The border of the focused window: a gradient from the accent at its upper left to its
/// companion at its lower right.
fn accent(wm: Wm, env: &Env, colour: &str, companion: &str) -> io::Result<()> {
    let hex = |c: &str| {
        Some(c.chars().filter(char::is_ascii_hexdigit).collect::<String>())
            .filter(|h| h.len() == 6)
            .ok_or(io::Error::other("not a colour"))
    };
    let (from, to) = (hex(colour)?, hex(companion)?);
    match wm {
        // niri rereads its files when they change.
        Niri => border(wm, &from, &to),
        Hyprland => {
            border(wm, &from, &to)?;
            let both = format!("{{ colors = {{ \"rgba({from}ff)\", \"rgba({to}ff)\" }}, angle = 45 }}");
            wm.ask(env, &format!("eval hl.config({{ general = {{ col = {{ active_border = {both} }} }}, group = {{ col = {{ border_active = {both} }} }} }})")).map(drop)
        }
        Xmonad => Ok(()),
    }
}
