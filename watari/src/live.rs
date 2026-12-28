//! A whole desktop inside another, with everything on it still running. While it is in front
//! it has every key except Super+Shift+Escape, which puts it away.
//!
//! xmonad and Hyprland have a mode without their keys. niri has none, and only gives its keys to
//! a window that asks for them, which these do not. But it loads another config file when it is
//! told to: so there `watari live` stays beside the desktop it started, follows which window
//! is in front, and has niri load its config with the keys or without.

use crate::bridge;
use crate::commands::misused;
use crate::util::*;
use crate::wm::*;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;
use std::time::{Duration, Instant};
use std::{fs, io, thread};

/// The desktop around this one, if this one is live.
fn around() -> Option<(Wm, Env)> {
    let env: Env = ENV.iter().filter_map(|n| Some((n.to_string(), var(&format!("WATARI_HOST_{n}"))?))).collect();
    Some((Wm::parse(&var("WATARI_HOST")?)?, env))
}

pub fn command(args: &[&str]) -> Result<(), String> {
    match args {
        ["back"] => back(),
        [name] => show(Wm::named(name)?),
        _ => Err(misused()),
    }
}
pub fn become_it(args: &[&str]) -> Result<(), String> {
    match args {
        [name] => run(crate::without::may(Wm::named(name)?)?),
        _ => Err(misused()),
    }
}

fn show(what: Wm) -> Result<(), String> {
    if var("WATARI_LIVE").and_then(|n| Wm::parse(&n)) == Some(what) {
        return back();
    }
    let (host, env) = around().or_else(bridge::here).ok_or(crate::bridge::NONE)?;
    if host == what {
        return if around().is_some() { back() } else { Err(format!("you are on {} already", what.name())) };
    }
    crate::without::may(what)?.there()?;
    toggle(host, &env, what)
}
fn back() -> Result<(), String> {
    let live = var("WATARI_LIVE").and_then(|n| Wm::parse(&n)).ok_or("this desktop is not live inside another")?;
    let (host, env) = around().ok_or("cannot tell which desktop this one runs in")?;
    toggle(host, &env, live)
}
fn toggle(host: Wm, env: &Env, what: Wm) -> Result<(), String> {
    match host {
        // xmonad keeps it as a scratchpad: there at once, or away and running.
        Xmonad => host.ask(env, &format!("command _WATARI_SHOW {}", what.name())).map(drop).map_err(|e| e.to_string()),
        // The function is in hyprland.lua.
        Hyprland => match host.ask(env, &format!("eval watari_show(\"{}\", \"{}\")", what.name(), what.window())) {
            Ok(s) if s == "ok" => Ok(()),
            Ok(s) => Err(s),
            Err(e) => Err(e.to_string()),
        },
        Niri => words(on_niri(env, what)),
    }
}

/// Bring its window to the front, or go back to what was there before. The first time it opens
/// on the empty workspace that niri always has at the end.
fn on_niri(env: &Env, what: Wm) -> io::Result<()> {
    let all = Niri.niri(env, json!("Windows"))?;
    let window = all["Windows"].as_array().into_iter().flatten().find(|w| w["app_id"] == what.window());
    match window {
        Some(w) if w["is_focused"] == true => {
            // `beside` does this as well, but it may have crashed.
            settings(env, &usual())?;
            Niri.action(env, "FocusWorkspacePrevious", json!({}))
        }
        Some(w) => Niri.action(env, "FocusWindow", json!({"id": w["id"]})),
        None => {
            if let Some(id) = last_space(&Niri.niri(env, json!("Workspaces"))?["Workspaces"]) {
                Niri.action(env, "FocusWorkspace", json!({"reference": {"Id": id}}))?;
            }
            let me = this_program().display().to_string();
            Niri.action(env, "Spawn", json!({"command": [me, "live", what.name()]}))
        }
    }
}
/// The last workspace of the focused screen.
fn last_space(all: &Value) -> Option<u64> {
    let all = all.as_array()?;
    let screen = &all.iter().find(|w| w["is_focused"] == true)?["output"];
    all.iter().filter(|w| w["output"] == *screen).max_by_key(|w| w["idx"].as_u64())?["id"].as_u64()
}
fn settings(env: &Env, file: &Path) -> io::Result<()> {
    Niri.action(env, "LoadConfigFile", json!({"path": file}))
}
/// The config file niri was started with.
fn usual() -> PathBuf {
    var("NIRI_CONFIG").map_or_else(|| config().join("niri/config.kdl"), PathBuf::from)
}
/// The same without any key, except the one that puts the desktop in front away. The modifier is
/// changed too, so that Super with the mouse no longer moves niri's windows.
fn keyless(what: Wm) -> io::Result<PathBuf> {
    let (dir, usual) = (config().join("niri"), usual());
    let mut text = without_keys(&fs::read_to_string(&usual)?);
    if let Ok(own) = fs::read_to_string(dir.join("own.kdl")) {
        write(&dir.join("live-own.kdl"), &without_keys(&own))?;
        text = text.replace("\"own.kdl\"", "\"live-own.kdl\"");
    }
    // In a file of its own: niri takes each section only once per file.
    write(
        &dir.join("live-keys.kdl"),
        &format!(
            "// Written by Watari, for live.kdl.\ninput {{\n    mod-key \"ISO_Level5_Shift\"\n    mod-key-nested \"ISO_Level5_Shift\"\n}}\ngestures {{\n    hot-corners {{\n        off\n    }}\n}}\nbinds {{\n    Super+Shift+Escape repeat=false {{ spawn \"watari\" \"show\" \"{}\"; }}\n}}\n",
            what.name()
        ),
    )?;
    let file = dir.join("live.kdl");
    write(
        &file,
        &format!(
            "// Written by Watari (watari/src/live.rs): config.kdl without its keys, for while another desktop is shown.\n{text}\ninclude \"live-keys.kdl\"\n"
        ),
    )?;
    Ok(file)
}
/// The config without "binds" and without the files that contain only those.
fn without_keys(text: &str) -> String {
    let (mut out, mut rest, mut deep) = (String::new(), text, 0);
    // What starts a line at the top level names the section.
    let mut first = true;
    while let Some(c) = rest.chars().next() {
        if first && deep == 0 && !c.is_whitespace() {
            let keys = rest.strip_prefix("binds").is_some_and(|r| r.trim_start_matches([' ', '\t']).starts_with('{'));
            let line = rest.lines().next().unwrap_or("");
            if keys {
                rest = &rest[rest.find('{').map_or(rest.len(), |at| at + block(&rest[at..]))..];
                continue;
            }
            if line.starts_with("include")
                && ["\"keys.kdl\"", "\"digits.kdl\"", "/keys/niri.kdl\""].iter().any(|f| line.contains(f))
            {
                rest = &rest[line.len()..];
                continue;
            }
        }
        first = c == '\n' || first && (c.is_whitespace() || rest.starts_with("/*"));
        let long = part(rest);
        match &rest[..long] {
            "{" => deep += 1,
            "}" => deep -= 1,
            _ => {}
        }
        out += &rest[..long];
        rest = &rest[long..];
    }
    out
}
/// The length of a block, from its "{" to the "}" that closes it.
fn block(text: &str) -> usize {
    let (mut at, mut deep) = (0, 0);
    while at < text.len() {
        let long = part(&text[at..]);
        match &text[at..at + long] {
            "{" => deep += 1,
            "}" => deep -= 1,
            _ => {}
        }
        at += long;
        if deep == 0 {
            break;
        }
    }
    at
}
/// The length of the next piece: a comment, a quoted string, or one letter. Braces in the first two do not count.
fn part(text: &str) -> usize {
    let until = |from: usize, end: &str| {
        text.get(from..).and_then(|t| t.find(end)).map_or(text.len(), |at| from + at + end.len())
    };
    if text.starts_with("//") {
        return text.find('\n').unwrap_or(text.len());
    }
    if text.starts_with("/*") {
        let mut depth = 1;
        let mut i = 2;
        while i + 1 < text.len() {
            match &text.as_bytes()[i..i + 2] {
                b"/*" => {
                    depth += 1;
                    i += 2;
                }
                b"*/" => {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        return i;
                    }
                }
                _ => i += 1,
            }
        }
        return text.len();
    }
    // r"…" and r#"…"#, in which \ is an ordinary letter.
    let raw = text.strip_prefix('r').unwrap_or(text);
    let marks = raw.len() - raw.trim_start_matches('#').len();
    if (marks > 0 || raw.len() < text.len()) && raw[marks..].starts_with('"') {
        return until(text.len() - raw.len() + marks + 1, &format!("\"{}", "#".repeat(marks)));
    }
    if let Some(after) = text.strip_prefix('"') {
        let mut escaped = false;
        let end = after.find(|c| {
            let ends = c == '"' && !escaped;
            escaped = c == '\\' && !escaped;
            ends
        });
        return end.map_or(text.len(), |at| at + 2);
    }
    text.chars().next().map_or(0, char::len_utf8)
}

enum Heard {
    /// Whether our window is in front, and whether it exists at all.
    Front(bool, bool),
    Ended(bool),
    HostGone,
}
fn switch(front: &mut bool, now: bool, load: impl FnOnce(bool) -> io::Result<()>) -> io::Result<()> {
    if *front != now {
        load(now)?;
        *front = now;
    }
    Ok(())
}

/// Stay beside a desktop that runs in a window of niri, until it ends.
fn beside(env: &Env, what: Wm, c: &mut Command) -> Result<(), String> {
    let (usual, keyless) = (usual(), words(keyless(what))?);
    let mut events = words(
        Niri.events(env).ok_or_else(|| io::Error::other("NIRI_SOCKET is not set")).and_then(UnixStream::connect),
    )?;
    words(events.write_all(b"\"EventStream\"\n"))?;
    // It must not outlive us: nobody else would give niri its keys back.
    let mut child = tied(c).spawn().map_err(|e| format!("{}: {e}", c.get_program().display()))?;
    let pid = child.id() as i32;
    let (tell, told) = mpsc::channel();
    let ended = tell.clone();
    thread::spawn(move || {
        let well = child.wait().is_ok_and(|s| s.success());
        let _ = ended.send(Heard::Ended(well));
    });
    let name = what.window();
    thread::spawn(move || {
        let mut seen = Seen::default();
        for line in BufReader::new(events).lines().map_while(Result::ok) {
            let _ = tell.send(seen.hear(name, &serde_json::from_str(&line).unwrap_or_default()));
        }
        let _ = tell.send(Heard::HostGone);
    });
    let (mut front, mut came) = (false, false);
    let well = loop {
        match told.recv() {
            Ok(Heard::Front(now, there)) => {
                came |= there;
                switch(&mut front, now, |off| settings(env, if off { &keyless } else { &usual }))
                    .unwrap_or_else(|e| crate::session::log(&format!("niri's keys: {e}")));
            }
            Ok(Heard::Ended(well)) => break well,
            Ok(Heard::HostGone) | Err(_) => {
                kill(pid, libc::SIGTERM);
                // Losing the event stream does not mean the host itself went away.
                if front {
                    words(settings(env, &usual))?;
                }
                return Ok(());
            }
        }
    };
    words(settings(env, &usual))?;
    // Leave the workspace that was only for it.
    if front || !came {
        let _ = Niri.action(env, "FocusWorkspacePrevious", json!({}));
    }
    if came || well { Ok(()) } else { Err(not_started(what)) }
}
/// What niri has said about its windows so far.
#[derive(Default)]
struct Seen {
    ours: Option<u64>,
    front: Option<u64>,
}
impl Seen {
    fn hear(&mut self, name: &str, event: &Value) -> Heard {
        let one = |s: &mut Seen, w: &Value| {
            let id = w["id"].as_u64();
            if w["app_id"] == name {
                s.ours = id;
            }
            if w["is_focused"] == true {
                s.front = id;
            }
        };
        if let Some(all) = event["WindowsChanged"]["windows"].as_array() {
            *self = Seen::default();
            all.iter().for_each(|w| one(self, w));
        } else if event["WindowOpenedOrChanged"]["window"].is_object() {
            one(self, &event["WindowOpenedOrChanged"]["window"]);
        } else if let Some(e) = event.get("WindowFocusChanged") {
            self.front = e["id"].as_u64();
        } else if let Some(id) = event["WindowClosed"]["id"].as_u64() {
            self.ours = self.ours.filter(|o| *o != id);
            self.front = self.front.filter(|f| *f != id);
        }
        Heard::Front(self.ours.is_some() && self.front == self.ours, self.ours.is_some())
    }
}

/// Run that desktop, in a window of this one.
fn run(what: Wm) -> Result<(), String> {
    let (host, env) = bridge::here().ok_or(crate::bridge::NONE)?;
    what.there()?;
    let command = what.in_a_window();
    let mut c = Command::new(&command[0]);
    c.args(&command[1..])
        .env("WATARI_LIVE", what.name())
        .env("WATARI_DESK", what.name())
        .env("WATARI_HOST", host.name())
        .env("XDG_CURRENT_DESKTOP", what.current());
    for (n, v) in &env {
        c.env(format!("WATARI_HOST_{n}"), v);
    }
    // These are meant for the desktop around it, not for this one.
    for n in [
        "NIRI_SOCKET",
        "HYPRLAND_INSTANCE_SIGNATURE",
        "DISPLAY",
        "MINATO_LOCK",
        "WLR_BACKENDS",
        "WLR_HEADLESS_OUTPUTS",
        "LIBSEAT_BACKEND",
        "SEATD_SOCK",
    ] {
        c.env_remove(n);
    }
    crate::focus::before(what);
    crate::theme::before(what).unwrap_or_else(|e| crate::session::log(&format!("the theme's colours: {e}")));
    crate::keyboard::before(what).unwrap_or_else(|e| crate::session::log(&format!("the keys with digits: {e}")));
    what.without_own(&mut c);
    // While it is put away it gets no frames, and waiting for one would stop it altogether.
    c.env("vblank_mode", "0").env("__GL_SYNC_TO_VBLANK", "0");
    if host == Niri {
        return beside(&env, what, &mut c);
    }
    // Whoever pressed the key would only see that nothing happens.
    let began = Instant::now();
    let ended = tied(&mut c).status().map_err(|e| format!("{}: {e}", command[0]))?;
    if ended.success() || began.elapsed() > Duration::from_secs(20) { Ok(()) } else { Err(not_started(what)) }
}
fn not_started(what: Wm) -> String {
    format!("{0} did not start in a window. To see why, run this in a terminal: watari live {0}", what.name())
}
/// It ends with us.
fn tied(c: &mut Command) -> &mut Command {
    unsafe {
        c.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_an_event_does_not_leave_the_host_without_keys() {
        let mut front = false;
        assert!(switch(&mut front, true, |_| Err(io::Error::other("busy"))).is_err());
        assert!(!front);
        let mut calls = vec![];
        for next in [true, true, false] {
            switch(&mut front, next, |keyless| {
                calls.push(keyless);
                Ok(())
            })
            .unwrap();
        }
        assert_eq!(calls, [true, false]);
    }

    #[test]
    fn a_nested_comment_cannot_end_a_binding() {
        let source = "binds { /* outer /* inner */ } */ Mod+A { quit; } }\nlayout {}\n";
        assert_eq!(without_keys(source), "\nlayout {}\n");
        let source = "/* header */ binds { Mod+A { quit; } }\nlayout {}\n";
        assert_eq!(without_keys(source), "/* header */ \nlayout {}\n");
        crate::util::broken(&[source, "/* 雪 /* */ */ binds { }"], |s| {
            let _ = without_keys(s);
        });
    }

    #[test]
    fn niris_settings_without_a_key_of_ours() {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../niri/.config/niri/config.kdl");
        let whole = fs::read_to_string(file).unwrap();
        let less = without_keys(&whole);
        let keys = |l: &&str| {
            l.starts_with("binds") || l.starts_with("include") && (l.contains("keys") || l.contains("digits"))
        };
        assert_eq!((whole.lines().filter(keys).count(), less.lines().find(keys)), (4, None));
        for stays in [
            "include optional=true \"own.kdl\"",
            "include optional=true \"theme.kdl\"",
            "workspace \"five\"",
            "window-close {",
            "screenshot-path null",
        ] {
            assert!(less.contains(stays), "{stays}");
        }
        let count = |t: &str, c| t.matches(c).count() as i64;
        assert_eq!(count(&less, '{') - count(&less, '}'), count(&whole, '{') - count(&whole, '}'));
    }
    #[test]
    fn braces_in_words_are_none() {
        let own = "// binds { in a comment\nbinds {\n  Mod+A { spawn \"echo\" \"}\\\"}\"; } // }\n  Mod+B { spawn r#\"}\"}\"#; } /* } */\n}\nlayout { gaps 3; }\nnot-binds { x; }\n";
        assert_eq!(without_keys(own), "// binds { in a comment\n\nlayout { gaps 3; }\nnot-binds { x; }\n");
        // One that is never closed, and an empty file.
        assert_eq!((without_keys("a 1\nbinds {\n x {"), without_keys("")), ("a 1\n".into(), "".into()));
        for n in 0..own.len() {
            without_keys(&own[..n]);
        }
    }
    #[test]
    fn the_keys_follow_the_window_in_front() {
        let mut seen = Seen::default();
        let mut of = |e: Value| match seen.hear("minato", &e) {
            Heard::Front(front, there) => (front, there),
            _ => panic!(),
        };
        assert_eq!(
            of(json!({"WindowsChanged": {"windows": [{"id": 1, "app_id": "ghostty", "is_focused": true}]}})),
            (false, false)
        );
        assert_eq!(
            of(json!({"WindowOpenedOrChanged": {"window": {"id": 2, "app_id": "minato", "is_focused": false}}})),
            (false, true)
        );
        assert_eq!(of(json!({"WindowFocusChanged": {"id": 2}})), (true, true));
        assert_eq!(of(json!({"WorkspacesChanged": {"workspaces": []}})), (true, true));
        assert_eq!(of(json!({"WindowFocusChanged": {"id": null}})), (false, true), "the island has the keys");
        assert_eq!(of(json!({"WindowFocusChanged": {"id": 2}})), (true, true));
        assert_eq!(of(json!({"WindowClosed": {"id": 2}})), (false, false));
    }
    #[test]
    fn it_opens_where_nothing_is() {
        let all = json!([{"id": 9, "idx": 6, "output": "A"}, {"id": 1, "idx": 1, "output": "A", "is_focused": true}, {"id": 3, "idx": 8, "output": "B"}]);
        assert_eq!((last_space(&all), last_space(&json!([]))), (Some(9), None));
    }
}
