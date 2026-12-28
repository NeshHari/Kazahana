//! The scale of each screen. Dense screens get a larger one, so that a letter is about as
//! large on every screen: 1 at 1080p and on a usual 1440p screen, 1.5 on a 27 inch 4K one,
//! 2 on a 4K laptop. xmonad, niri and Hyprland get the same scales, so nothing changes size
//! when you move between them. Only scales that divide the resolution evenly are used: a
//! window's edge then always falls on a whole pixel, and nothing is blurred.
//!
//! ~/.config/watari/screens has the user's own choices, a line for each: "DP-1 = 1.5". The island's
//! settings offer the steps that a screen has room for (`json`), and only try one at first (`try`).

use crate::util::{answer, beside, config, patience, runtime, setup, state, this_program, write};
use crate::wm::{Env, Hyprland, Niri, Wm, Xmonad};
use crate::{bridge, commands};
use serde_json::{Value, json};
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::process::{self, Command, Stdio};
use std::time::Duration;
use std::{fs, io};

#[derive(Debug, Clone, PartialEq)]
struct Screen {
    name: String,
    /// In the screen's own pixels.
    size: (u32, u32),
    /// In millimetres, where the screen says so.
    real: Option<(u32, u32)>,
    scale: f64,
}

/// Wayland counts scales in 120ths. 1.2 and 4/3 are for laptops: 14 inch ones with 1200 lines, and
/// 3:2 ones, which no other scale divides evenly.
const STEPS: [f64; 11] = [1.0, 1.2, 1.25, 160.0 / 120.0, 1.5, 1.6, 2.0, 2.4, 2.5, 3.0, 4.0];
/// The density that counts as scale 1: pixels per inch of a 27 inch 1440p screen.
const USUAL: f64 = 109.0;
/// Room for the panels: the short side of a screen is never scaled to less than this.
const ROOM: f64 = 1000.0;
/// The same for what somebody may choose. The panels still fit, and longer ones scroll.
const LEAST: f64 = 700.0;
/// How long a scale is only tried. Without an answer it goes back.
const TRIAL: Duration = Duration::from_secs(12);

fn fit(size: (u32, u32), real: Option<(u32, u32)>) -> f64 {
    let (w, h) = (f64::from(size.0), f64::from(size.1));
    let short = w.min(h);
    let dense = real
        .map(|(a, b)| w.hypot(h) / (f64::from(a).hypot(f64::from(b)) / 25.4))
        .filter(|d| (40.0..=600.0).contains(d));
    // A virtual screen and many projectors do not give their size in millimetres.
    let wish = dense.map_or(if short >= 2000.0 { 2.0 } else { 1.0 }, |d| d / USUAL);
    STEPS
        .into_iter()
        .filter(|s| *s == 1.0 || even(size, *s) && short / s >= ROOM)
        .min_by(|a, b| (a / wish).ln().abs().total_cmp(&(b / wish).ln().abs()))
        .unwrap_or(1.0)
}
fn even(size: (u32, u32), scale: f64) -> bool {
    [size.0, size.1].iter().map(|n| f64::from(*n) / scale).all(|n| (n - n.round()).abs() < 1e-6)
}
/// The nearest scale to a wished one that divides the screen evenly. Hyprland takes no other, and says so in red; with
/// this it is the same one on all three desktops. Every 120th counts, not only STEPS.
fn nearest(size: (u32, u32), wish: f64) -> f64 {
    (60..=480)
        .map(|n| f64::from(n) / 120.0)
        .filter(|s| even(size, *s))
        .min_by(|a, b| (a - wish).abs().total_cmp(&(b - wish).abs()))
        .unwrap_or(1.0)
}
/// What to say if that is not the wished one.
fn uneven((w, h): (u32, u32), wish: f64) -> Option<String> {
    let used = nearest((w, h), wish);
    let short = (used * 100.0).round() / 100.0;
    (!same(used, wish)).then(|| format!("{wish} does not fit {w}x{h} evenly: {short} is used"))
}
fn same(a: f64, b: f64) -> bool {
    (a - b).abs() <= 0.004
}
/// The scales to choose from. Of two that look the same, such as 1.2 and 1.25, only the larger is among
/// them, but always the one in use and Watari's own.
fn choices(s: &Screen) -> Vec<f64> {
    let short = f64::from(s.size.0.min(s.size.1));
    let own = fit(s.size, s.real);
    let steps = STEPS.into_iter().filter(|n| *n == 1.0 || even(s.size, *n) && short / n >= LEAST).collect::<Vec<_>>();
    let mut all: Vec<f64> = steps
        .iter()
        .copied()
        .filter(|n| same(*n, own) || *n == 1.0 || !steps.iter().any(|o| o > n && o / n < 1.05))
        .collect();
    if !all.iter().any(|n| same(*n, s.scale)) {
        all.push(steps.into_iter().find(|n| same(*n, s.scale)).unwrap_or(s.scale));
    }
    all.sort_by(f64::total_cmp);
    all
}
/// What the island's settings show. `fit` is Watari's own, and `now` and it are among the steps.
fn said(all: &[Screen]) -> Value {
    all.iter()
        .map(|s| {
            let steps = choices(s);
            let now = steps.iter().copied().find(|n| same(*n, s.scale));
            json!({"name": s.name, "now": now, "fit": fit(s.size, s.real), "steps": steps})
        })
        .collect()
}

fn of_wlr(all: &Value) -> Vec<Screen> {
    let list = all.as_array().into_iter().flatten().filter(|o| o["enabled"] == true);
    list.filter_map(|o| {
        let mode = o["modes"].as_array()?.iter().find(|m| m["current"] == true)?;
        Some(Screen {
            name: o["name"].as_str()?.into(),
            size: pair(&mode["width"], &mode["height"])?,
            real: pair(&o["physical_size"]["width"], &o["physical_size"]["height"]),
            // This protocol tells it in 256ths: 1.6 arrives as 1.598.
            scale: (o["scale"].as_f64()? * 120.0).round() / 120.0,
        })
    })
    .collect()
}
fn of_niri(all: &Value) -> Vec<Screen> {
    let list = all["Outputs"].as_object().into_iter().flatten();
    list.filter_map(|(name, o)| {
        let mode = &o["modes"][usize::try_from(o["current_mode"].as_u64()?).ok()?];
        Some(Screen {
            name: name.clone(),
            size: pair(&mode["width"], &mode["height"])?,
            real: pair(&o["physical_size"][0], &o["physical_size"][1]),
            scale: o["logical"]["scale"].as_f64()?,
        })
    })
    .collect()
}
fn of_hyprland(all: &Value) -> Vec<Screen> {
    let list = all.as_array().into_iter().flatten().filter(|o| o["disabled"] != true);
    list.filter_map(|o| {
        Some(Screen {
            name: o["name"].as_str()?.into(),
            size: pair(&o["width"], &o["height"])?,
            real: pair(&o["physicalWidth"], &o["physicalHeight"]),
            scale: o["scale"].as_f64()?,
        })
    })
    .collect()
}
fn pair(a: &Value, b: &Value) -> Option<(u32, u32)> {
    let n = |v: &Value| v.as_u64().and_then(|n| u32::try_from(n).ok()).filter(|n| *n > 0);
    Some((n(a)?, n(b)?))
}

fn all(wm: Wm, env: &Env) -> io::Result<Vec<Screen>> {
    Ok(match wm {
        Xmonad => {
            // Everything on a new desktop waits for this, so the timeout is short.
            of_wlr(&serde_json::from_slice(
                &answer(Command::new("wlr-randr").arg("--json").envs(env), b"", patience(1500))
                    .map_err(|e| randr(&e))?,
            )?)
        }
        Niri => of_niri(&wm.niri(env, json!("Outputs"))?),
        Hyprland => of_hyprland(&wm.hypr(env, "monitors")?),
    })
}
fn randr(e: &io::Error) -> io::Error {
    if e.kind() == io::ErrorKind::NotFound {
        io::Error::other(format!(
            "wlr-randr is not installed, and without it xmonad's screens have no scale. {}",
            setup("packages")
        ))
    } else {
        io::Error::other(format!("wlr-randr: {e}"))
    }
}
fn set(wm: Wm, env: &Env, name: &str, scale: f64) -> io::Result<()> {
    match wm {
        Xmonad => {
            let done = answer(
                Command::new("wlr-randr").args(["--output", name, "--scale", &scale.to_string()]).envs(env),
                b"",
                patience(1500),
            );
            done.map(drop).map_err(|e| {
                if e.kind() == io::ErrorKind::NotFound {
                    randr(&e)
                } else {
                    io::Error::other(format!("{name} does not take {scale}: {e}"))
                }
            })
        }
        Niri => wm
            .niri(env, json!({"Output": {"output": name, "action": {"Scale": {"scale": {"Specific": scale}}}}}))
            .map(drop),
        // Through hyprland.lua, which knows how to set up a screen.
        Hyprland => {
            let said = wm.ask(env, &format!("eval {}", in_lua(&wm.hypr(env, "monitors")?, name, scale)))?;
            if said == "ok" { Ok(()) } else { Err(io::Error::other(said)) }
        }
    }
}

/// With the resolution, refresh rate and rotation it has now: a rule in Hyprland sets them all at once.
fn in_lua(all: &Value, name: &str, scale: f64) -> String {
    let o = all.as_array().into_iter().flatten().find(|o| o["name"] == name).unwrap_or(&Value::Null);
    let n = |k: &str| o[k].as_f64().unwrap_or(0.0);
    let mode = if n("width") > 0.0 {
        format!("{}x{}@{:.3}", n("width"), n("height"), n("refreshRate"))
    } else {
        "preferred".into()
    };
    format!("xw_screen({}, {scale}, {}, {})", json!(name), json!(mode), n("transform"))
}

fn settings(path: &std::path::Path) -> io::Result<String> {
    match fs::read_to_string(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        result => result,
    }
}

fn file() -> std::path::PathBuf {
    config().join("watari/screens")
}
/// The lines of the file. One that is not a screen and a scale is ignored.
fn chosen(text: &str) -> Vec<(String, f64)> {
    let lines = text.lines().map(str::trim).filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once('='));
    lines
        .filter_map(|(n, s)| Some((n.trim().to_string(), s.trim().parse().ok().filter(|s| (0.5..=4.0).contains(s))?)))
        .collect()
}

/// The file with the resolution each screen had last time.
fn seen() -> std::path::PathBuf {
    runtime().join("watari/dots")
}
fn dots(all: &[Screen]) -> String {
    all.iter().map(|s| format!("{} {}x{}\n", s.name, s.size.0, s.size.1)).collect()
}
/// The same, but it outlasts the login: before a desktop starts nobody can ask it for its screens.
fn last_seen() -> std::path::PathBuf {
    state().join("watari/dots")
}
/// The user's own scales, each as it is used on that screen.
fn fitting(mut own: Vec<(String, f64)>, dots: &str) -> Vec<(String, f64)> {
    for (name, scale) in &mut own {
        let size = dots.lines().filter_map(|l| l.rsplit_once(' ')).find(|(n, _)| n == name);
        if let Some((Ok(w), Ok(h))) = size.and_then(|s| s.1.split_once('x')).map(|(w, h)| (w.parse(), h.parse())) {
            *scale = nearest((w, h), *scale);
        }
    }
    own
}
/// The screens that are new since then or have another resolution. The others keep their
/// scale, which may have been set by other means. Without a "then", none counts as new.
fn changed(all: Vec<Screen>, then: Option<&str>) -> Vec<Screen> {
    let Some(then) = then else { return vec![] };
    all.into_iter().filter(|s| !then.lines().any(|l| l == dots(std::slice::from_ref(s)).trim_end())).collect()
}

/// The file with the scale of every screen seen so far. A desktop reads it as it starts, or its
/// first frame would be too large or too small.
fn known() -> std::path::PathBuf {
    state().join("watari/scales")
}
/// Those, but with the user's own choices where there are any.
fn with(known: &str, own: &[(String, f64)]) -> Vec<(String, f64)> {
    let mut all = chosen(known);
    all.retain(|(n, _)| !own.iter().any(|(o, _)| o == n));
    all.extend(own.iter().cloned());
    all.sort_by(|a, b| a.0.cmp(&b.0));
    all.dedup_by(|a, b| a.0 == b.0);
    all
}
fn lines(all: &[(String, f64)]) -> String {
    all.iter().map(|(n, s)| format!("{n} = {s}\n")).collect()
}
/// Called before `wm` starts. Minato needs no file: it shows nothing until it is told the scale.
pub fn before(wm: Wm) -> io::Result<()> {
    let dots = fs::read_to_string(last_seen()).unwrap_or_default();
    let all = with(&settings(&known())?, &fitting(chosen(&settings(&file())?), &dots));
    if wm == Niri {
        let text: String = all.iter().map(|(n, s)| format!("output {} {{ scale {s}; }}\n", json!(n))).collect();
        write(
            &config().join("niri/screens.kdl"),
            &format!("// Written by Watari before niri starts (watari/src/screens.rs).\n{text}"),
        )?;
    }
    // hyprland.lua reads this one.
    write(&known(), &lines(&all))
}

/// Gives every screen its scale. Safe to call at any time: a screen that has its scale is left alone.
pub fn apply(wm: Wm, env: &Env) -> io::Result<()> {
    look(wm, env, |all| all)
}
fn look(wm: Wm, env: &Env, which: impl FnOnce(Vec<Screen>) -> Vec<Screen>) -> io::Result<()> {
    let all = all(wm, env)?;
    let own = fitting(chosen(&settings(&file())?), &dots(&all));
    let mut accepted = all.clone();
    let these = which(all);
    let want = |s: &Screen| own.iter().find(|(n, _)| *n == s.name).map_or_else(|| fit(s.size, s.real), |(_, w)| *w);
    let these: Vec<_> = these.into_iter().map(|s| (want(&s), s)).collect();
    let mut told: Vec<_> = these.iter().map(|(w, s)| (s.name.clone(), *w)).collect();
    told.extend(own.iter().filter(|(n, _)| !these.iter().any(|(_, s)| s.name == *n)).cloned());
    write(&known(), &lines(&with(&settings(&known())?, &told)))?;
    let result = send_scales(&mut accepted, these, |name, scale| set(wm, env, name, scale));
    let dots = dots(&accepted);
    write(&seen(), &dots)?;
    // Only when it changes: this one lies on the disk.
    if fs::read_to_string(last_seen()).ok().as_ref() != Some(&dots) {
        write(&last_seen(), &dots)?;
    }
    result
}

fn send_scales(
    accepted: &mut Vec<Screen>,
    these: Vec<(f64, Screen)>,
    mut send: impl FnMut(&str, f64) -> io::Result<()>,
) -> io::Result<()> {
    // If one screen refuses, the others still get theirs.
    let mut gone = Ok(());
    for (want, s) in these {
        if !same(want, s.scale)
            && let Err(e) = send(&s.name, want)
        {
            accepted.retain(|screen| screen.name != s.name);
            gone = gone.and(Err(e));
        }
    }
    gone
}

/// The screen, and the scale for it, as wished. None is Watari's own.
fn asked(all: &[Screen], name: &str, scale: &str) -> Result<(Screen, Option<f64>), String> {
    let screen = all
        .iter()
        .find(|s| s.name == name)
        .ok_or(format!("there is no screen called \"{name}\". \"watari screens\" lists them"))?;
    let scale = match scale {
        "auto" => None,
        n => Some(
            n.parse::<f64>()
                .ok()
                .filter(|n| (0.5..=4.0).contains(n))
                .ok_or("a scale is a number from 0.5 to 4, or \"auto\"")?,
        ),
    };
    Ok((screen.clone(), scale))
}
/// The scale that is used for a wished one. If that is another, it says so.
fn used(s: &Screen, wish: Option<f64>) -> Option<f64> {
    if let Some(line) = wish.and_then(|n| uneven(s.size, n)) {
        println!("{line}");
    }
    wish.map(|n| nearest(s.size, n))
}
/// Writes it down as the user's own choice. None takes that back.
fn keep(name: &str, scale: Option<f64>) -> io::Result<()> {
    let old = settings(&file())?;
    let mut text: String = old
        .lines()
        .filter(|l| l.split_once('=').is_none_or(|(n, _)| n.trim() != name))
        .map(|l| format!("{l}\n"))
        .collect();
    if let Some(n) = scale {
        text += &format!("{name} = {n}\n");
    }
    write(&file(), &text)
}

/// Runs these words of Watari in a session of their own, with what comes on stdin, and ends as they do. The island
/// ends its children when it quits or loads itself anew, and a size that is only tried has to go back even then:
/// this process goes, its end of the pipe closes, and that one hears it.
fn outside(words: &[&str]) -> Result<(), String> {
    let mut c = Command::new(this_program());
    c.args(words).stdin(Stdio::piped());
    // Safe: only a system call between fork and exec.
    unsafe { c.pre_exec(|| if libc::setsid() < 0 { Err(io::Error::last_os_error()) } else { Ok(()) }) };
    let mut child = c.spawn().map_err(|e| e.to_string())?;
    if let Some(mut to) = child.stdin.take() {
        beside(move || {
            // Line by line: io::copy may keep a part back.
            for line in io::stdin().lines().map_while(Result::ok) {
                if writeln!(to, "{line}").is_err() {
                    break;
                }
            }
        });
    }
    // It has said by itself what went wrong.
    process::exit(child.wait().map_err(|e| e.to_string())?.code().unwrap_or(1))
}

pub fn run(args: &[&str]) -> Result<(), String> {
    let (wm, env) = bridge::here().ok_or(crate::bridge::NONE)?;
    let said = |e: io::Error| e.to_string();
    match args {
        [] => {
            let own = chosen(&settings(&file()).map_err(said)?);
            for s in all(wm, &env).map_err(said)? {
                let why = if own.iter().any(|(n, _)| *n == s.name) { "your choice" } else { "automatic" };
                println!(
                    "{}  {}x{} pixels, scale {} ({why}): {}x{}",
                    s.name,
                    s.size.0,
                    s.size.1,
                    (s.scale * 1000.0).round() / 1000.0,
                    (f64::from(s.size.0) / s.scale).round(),
                    (f64::from(s.size.1) / s.scale).round()
                );
            }
            Ok(())
        }
        ["fit"] => {
            // The file may have been changed by hand.
            let own = chosen(&settings(&file()).map_err(said)?);
            for s in all(wm, &env).map_err(said)? {
                used(&s, own.iter().find(|(n, _)| *n == s.name).map(|(_, n)| *n));
            }
            apply(wm, &env).map_err(said)
        }
        // The island calls this whenever a screen comes, goes or changes its resolution.
        ["changed"] => look(wm, &env, |all| changed(all, fs::read_to_string(seen()).ok().as_deref())).map_err(said),
        ["json"] => {
            println!("{}", self::said(&all(wm, &env).map_err(said)?));
            Ok(())
        }
        ["try", name, scale] => outside(&["screens", "trying", name, scale]),
        ["trying", name, scale] => {
            let (s, new) = asked(&all(wm, &env).map_err(said)?, name, scale)?;
            let new = used(&s, new);
            set(wm, &env, name, new.unwrap_or_else(|| fit(s.size, s.real))).map_err(said)?;
            // Nothing is written before the answer: whatever happens to the island or the machine until then,
            // the old size comes back. Not println!, which panics if the island has gone meanwhile: then it would stay.
            let _ = writeln!(io::stdout(), "on").and_then(|()| io::stdout().flush());
            let answer = beside(|| io::stdin().lines().next().and_then(Result::ok)).recv_timeout(TRIAL);
            if answer.is_ok_and(|a| a.is_some_and(|a| a.trim() == "keep")) {
                keep(name, new).map_err(said)?;
                apply(wm, &env).map_err(said)
            } else {
                set(wm, &env, name, s.scale).map_err(said)
            }
        }
        [name, scale] => {
            let (s, new) = asked(&all(wm, &env).map_err(said)?, name, scale)?;
            keep(name, used(&s, new)).map_err(said)?;
            apply(wm, &env).map_err(said)
        }
        _ => Err(commands::misused()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refused_scale_is_tried_again() {
        let screens: Vec<_> = ["DP-1", "DP-2"]
            .map(|name| Screen { name: name.into(), size: (3840, 2160), real: None, scale: 1.0 })
            .into();
        let mut seen = screens.clone();
        let mut calls = vec![];
        let result = send_scales(&mut seen, screens.iter().cloned().map(|s| (2.0, s)).collect(), |name, _| {
            calls.push(name.to_string());
            if name == "DP-1" { Err(io::Error::other("busy")) } else { Ok(()) }
        });
        assert!(result.is_err());
        assert_eq!(calls, ["DP-1", "DP-2"]);
        assert_eq!(changed(screens.clone(), Some(&dots(&seen))), [screens[0].clone()]);
    }

    #[test]
    fn unreadable_scales_are_not_empty_settings() {
        let dir = std::env::temp_dir().join(format!("watari-scales-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("screens");
        assert_eq!(settings(&path).unwrap(), "");
        fs::write(&path, [0xff]).unwrap();
        assert_eq!(settings(&path).unwrap_err().kind(), io::ErrorKind::InvalidData);
        assert_eq!(fs::read(&path).unwrap(), [0xff]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_scale_for_every_screen() {
        for (what, size, real, want) in [
            ("24 inch 1080p", (1920, 1080), Some((531, 299)), 1.0),
            ("14 inch 1080p", (1920, 1080), Some((310, 174)), 1.0),
            ("27 inch 1440p", (2560, 1440), Some((597, 336)), 1.0),
            ("14 inch 1600p", (2560, 1600), Some((302, 189)), 1.6),
            ("27 inch 4K", (3840, 2160), Some((597, 336)), 1.5),
            ("32 inch 4K", (3840, 2160), Some((697, 392)), 1.25),
            ("15 inch 4K", (3840, 2160), Some((344, 194)), 2.0),
            ("14 inch 1200p", (1920, 1200), Some((301, 188)), 1.2),
            ("13 inch, 3 to 2", (2256, 1504), Some((285, 190)), 160.0 / 120.0),
            ("13 inch 1600p", (2560, 1600), Some((286, 179)), 1.6),
            ("14 inch 1800p", (2880, 1800), Some((302, 189)), 1.6),
            ("34 inch, wide", (3440, 1440), Some((797, 333)), 1.0),
            ("43 inch 4K", (3840, 2160), Some((941, 529)), 1.0),
            ("4K, turned", (2160, 3840), Some((336, 597)), 1.5),
            ("a virtual 4K", (3840, 2160), None, 2.0),
            ("a virtual 1440p", (2560, 1440), None, 1.0),
            ("a projector that says 16 by 9 mm", (3840, 2160), Some((16, 9)), 2.0),
        ] {
            assert_eq!(fit(size, real), want, "{what}");
        }
    }
    #[test]
    fn the_sizes_to_choose_from() {
        let of = |size, real, scale| choices(&Screen { name: "DP-1".into(), size, real, scale });
        let third = 160.0 / 120.0;
        assert_eq!(of((1920, 1080), Some((531, 299)), 1.0), [1.0, 1.25, third, 1.5]);
        assert_eq!(of((3840, 2160), Some((597, 336)), 1.5), [1.0, 1.25, third, 1.5, 1.6, 2.0, 2.5, 3.0]);
        // Watari's own is there, although 1.25 is as good as the same.
        assert_eq!(of((1920, 1200), Some((301, 188)), 1.0), [1.0, 1.2, 1.25, third, 1.5, 1.6]);
        // So is the one in use, whoever set it; a desktop may give it back rounded.
        assert_eq!(of((1920, 1080), None, 1.1), [1.0, 1.1, 1.25, third, 1.5]);
        assert_eq!(of((1920, 1080), None, 1.33), [1.0, 1.25, third, 1.5]);
        assert_eq!(of((1920, 1080), None, 1.2), [1.0, 1.2, 1.25, third, 1.5]);
        // A small screen has room for one.
        assert_eq!(of((1366, 768), None, 1.0), [1.0]);
    }
    #[test]
    fn what_the_settings_are_told() {
        let one = Screen { name: "DP-1".into(), size: (1920, 1200), real: Some((301, 188)), scale: 1.0 };
        assert_eq!(
            said(std::slice::from_ref(&one)),
            json!([{"name": "DP-1", "now": 1.0, "fit": 1.2, "steps": [1.0, 1.2, 1.25, 160.0 / 120.0, 1.5, 1.6]}])
        );
        let all = [one.clone()];
        assert_eq!(asked(&all, "DP-1", "1.5"), Ok((one.clone(), Some(1.5))));
        assert_eq!(asked(&all, "DP-1", "auto"), Ok((one, None)));
        assert!(asked(&all, "DP-1", "9").is_err() && asked(&all, "DP-2", "1.5").is_err());
    }
    #[test]
    fn what_a_desktop_is_told_before_it_starts() {
        let own = [("DP-1".to_string(), 1.5)];
        assert_eq!(lines(&with("eDP-1 = 2\nDP-1 = 1.25\n", &own)), "DP-1 = 1.5\neDP-1 = 2\n");
        assert_eq!(lines(&with("", &[])), "");
    }
    #[test]
    fn whole_dots_and_room() {
        for size in [
            (1920, 1080),
            (1920, 1200),
            (2256, 1504),
            (2560, 1440),
            (2560, 1600),
            (2880, 1800),
            (3440, 1440),
            (3840, 1600),
            (3840, 2160),
            (4096, 2160),
            (3840, 2400),
        ] {
            for wide in (200..1000).step_by(20) {
                let s = fit(size, Some((wide, wide * size.1 / size.0)));
                assert!(s == 1.0 || f64::from(size.1) / s >= ROOM, "{size:?} {s}");
                assert!(
                    (f64::from(size.0) / s).fract() < 1e-6 && (f64::from(size.1) / s).fract() < 1e-6,
                    "{size:?} {s}"
                );
            }
        }
    }
    #[test]
    fn a_wished_scale_that_does_not_fit() {
        let wqhd = (2560, 1440);
        assert_eq!(nearest(wqhd, 1.5), 1.6);
        assert_eq!(uneven(wqhd, 1.5).as_deref(), Some("1.5 does not fit 2560x1440 evenly: 1.6 is used"));
        // As Hyprland would have it.
        assert_eq!(uneven(wqhd, 1.75).as_deref(), Some("1.75 does not fit 2560x1440 evenly: 1.67 is used"));
        assert_eq!((uneven(wqhd, 1.25), uneven(wqhd, 1.67), uneven((3840, 2160), 1.5)), (None, None, None));
        for size in [wqhd, (1366, 768), (1920, 1200), (2256, 1504), (1081, 1921)] {
            for wish in (50..=400).map(|n| f64::from(n) / 100.0) {
                assert!(even(size, nearest(size, wish)), "{size:?} {wish}");
            }
            // What Watari and its settings offer is taken as it is.
            assert!(STEPS.iter().filter(|s| even(size, **s)).all(|s| nearest(size, *s) == *s), "{size:?}");
        }
        let own = vec![("DP-1".to_string(), 1.5), ("DP-2".to_string(), 1.5)];
        let used = fitting(own, "DP-1 2560x1440\n");
        assert_eq!(used, [("DP-1".to_string(), 1.6), ("DP-2".to_string(), 1.5)], "the other was never seen");
    }
    #[test]
    fn what_each_desktop_says() {
        let one = |real| vec![Screen { name: "DP-1".into(), size: (3840, 2160), real, scale: 1.0 }];
        let wlr = json!([{"name": "DP-1", "enabled": true, "physical_size": {"width": 597, "height": 336}, "scale": 1.0,
            "modes": [{"width": 800, "height": 600, "current": false}, {"width": 3840, "height": 2160, "current": true}]}, {"name": "DP-2", "enabled": false}]);
        assert_eq!(of_wlr(&wlr), one(Some((597, 336))));
        let niri = json!({"Outputs": {"DP-1": {"physical_size": [597, 336], "current_mode": 1, "logical": {"scale": 1.0}, "modes": [{"width": 800, "height": 600}, {"width": 3840, "height": 2160}]},
            "DP-2": {"current_mode": null, "logical": null}}});
        assert_eq!(of_niri(&niri), one(Some((597, 336))));
        assert_eq!(
            of_hyprland(
                &json!([{"name": "DP-1", "width": 3840, "height": 2160, "physicalWidth": 0, "physicalHeight": 0, "scale": 1.0}])
            ),
            one(None)
        );
    }
    #[test]
    fn only_a_screen_with_other_dots_is_looked_at_again() {
        let one = |name: &str, size| Screen { name: name.into(), size, real: None, scale: 1.0 };
        let all = || vec![one("DP-1", (3840, 2160)), one("DP-11", (1920, 1080))];
        assert_eq!(dots(&all()), "DP-1 3840x2160\nDP-11 1920x1080\n");
        assert_eq!(changed(all(), Some(&dots(&all()))), []);
        assert_eq!(changed(all(), Some("DP-1 1920x1080\nDP-11 1920x1080\n")), [one("DP-1", (3840, 2160))]);
        assert_eq!(changed(all(), Some("DP-1 3840x2160\n")), [one("DP-11", (1920, 1080))]);
        assert_eq!(changed(all(), None), []);
    }
    #[test]
    fn hyprland_keeps_what_the_screen_shows() {
        let all = json!([{"name": "DP-1", "width": 4096, "height": 2160, "refreshRate": 59.95, "transform": 1}]);
        assert_eq!(in_lua(&all, "DP-1", 1.5), r#"xw_screen("DP-1", 1.5, "4096x2160@59.950", 1)"#);
        assert_eq!(in_lua(&all, "DP-2", 2.0), r#"xw_screen("DP-2", 2, "preferred", 0)"#);
    }
    #[test]
    fn what_somebody_chose() {
        assert_eq!(
            chosen("# mine\nDP-1 = 1.5\nnonsense\nDP-2=x\nDP-3 = 900\n eDP-1=2"),
            [("DP-1".to_string(), 1.5), ("eDP-1".to_string(), 2.0)]
        );
    }
}
