//! What a key does on xmonad and niri or Hyprland cannot do in one step.

use crate::bridge::here;
use crate::commands::misused;
use crate::util::{found, let_go, mute, words};
use crate::wm::*;
use serde_json::{Value, json};
use std::io;
use std::process::Command;

fn there() -> io::Result<(Wm, Env)> {
    here().ok_or_else(|| io::Error::other("no desktop is running here"))
}

/// The workspace in front, as an index into the desk's list of them.
pub fn current(desk: &Value) -> Option<usize> {
    let screen =
        desk["focus"].as_str().and_then(|s| s.parse::<usize>().ok()).or(desk["focus"].as_u64().map(|n| n as usize))?;
    let ws = &desk["screens"][screen]["ws"];
    ws.as_str().and_then(|s| s.parse().ok()).or(ws.as_u64().map(|n| n as usize))
}

/// The windows of the workspace in front, focused or not.
pub fn on_current(desk: &Value) -> Vec<Win> {
    let Some(ws) = current(desk) else { return vec![] };
    windows(desk).into_iter().filter(|w| w.ws == ws).collect()
}

/// Asks every window on the workspace in front to close.
pub fn close(args: &[&str]) -> Result<(), String> {
    match args {
        ["workspace"] => words(close_workspace()),
        _ => Err(misused()),
    }
}
fn close_workspace() -> io::Result<()> {
    let (wm, env) = there()?;
    for w in on_current(&wm.desk(&env)?) {
        wm.close(&env, &w.id)?;
    }
    Ok(())
}

/// The next empty workspace, going round from the one in front.
pub fn next_free(desk: &Value) -> Option<usize> {
    let (at, all) = (current(desk)?, desk["ws"].as_array()?);
    (1..all.len()).map(|n| (at + n) % all.len()).find(|i| all[*i]["wins"].as_array().is_none_or(|w| w.is_empty()))
}

/// Goes there, or takes the focused window along. Does nothing if this workspace is
/// empty already, or if none is free.
pub fn free(args: &[&str]) -> Result<(), String> {
    match args {
        [] => words(to_free(false)),
        ["take"] => words(to_free(true)),
        _ => Err(misused()),
    }
}
fn to_free(take: bool) -> io::Result<()> {
    let (wm, env) = there()?;
    let desk = wm.desk(&env)?;
    let mine = flagged(&desk, "focus");
    if on_current(&desk).is_empty() || take && mine.is_none() {
        return Ok(());
    }
    let Some(ws) = next_free(&desk) else { return Ok(()) };
    if let (true, Some(id)) = (take, mine) {
        wm.send(&env, &id, ws)?;
    }
    wm.view(&env, ws)
}

pub fn urgent() -> io::Result<()> {
    let (wm, env) = there()?;
    match flagged(&wm.desk(&env)?, "urgent") {
        Some(id) => wm.focus(&env, &id),
        None => Ok(()),
    }
}

fn flagged(desk: &Value, what: &str) -> Option<String> {
    desk["ws"].as_array()?.iter().flat_map(|s| s["wins"].as_array().into_iter().flatten()).find(|w| w[what] == true)?["id"].as_str().map(str::to_string)
}

/// The focused window leaves its column. niri's own `expel-window-from-column` takes the lowest one, and
/// `consume-or-expel-window-right` puts a window that is alone into the next column.
pub fn untab() -> io::Result<()> {
    let (wm, env) = there()?;
    if wm != Niri {
        return Err(io::Error::other("only niri needs this. The other desktops have a key for it: Super+Ctrl+U"));
    }
    match shares_column(&wm.niri(&env, json!("Windows"))?["Windows"]) {
        true => wm.action(&env, "ConsumeOrExpelWindowRight", json!({"id": null})),
        false => Ok(()),
    }
}
fn shares_column(all: &Value) -> bool {
    let column = |w: &Value| Some((w["workspace_id"].as_u64()?, w["layout"]["pos_in_scrolling_layout"][0].as_u64()?));
    let all: Vec<_> = all.as_array().into_iter().flatten().collect();
    let mine = all.iter().find(|w| w["is_focused"] == true).and_then(|w| column(w));
    mine.is_some() && all.iter().filter(|w| column(w) == mine).count() > 1
}

/// The scratchpads by app id, and the command of each.
pub const SCRATCH: [(&str, &str); 1] =
    [("quick.commands", "ghostty --gtk-single-instance=false --class=quick.commands")];

/// Shows or hides a scratchpad. Hyprland keeps it on a hidden workspace, as xmonad
/// does. niri has none, so there it is moved to this workspace, and closed if it is
/// focused already.
pub fn scratch(args: &[&str]) -> Result<(), String> {
    match args {
        [name] => words(come_or_go(name)),
        _ => Err(misused()),
    }
}
fn come_or_go(name: &str) -> io::Result<()> {
    let (_, command) = SCRATCH
        .iter()
        .find(|(n, _)| *n == name)
        .ok_or_else(|| io::Error::other(format!("there is no scratchpad called \"{name}\"")))?;
    let (wm, env) = there()?;
    match wm {
        Hyprland => {
            let open = wm.windows(&env)?.iter().any(|w| w.app == name);
            if !open {
                // Its window brings up the hidden workspace itself. Brought up before, while there is no window
                // yet, that workspace would be gone again when the window comes, and the first press show nothing.
                let cmd = serde_json::to_string(command)?;
                return wm.dispatch(&env, &format!("hl.dsp.exec_cmd({cmd}, {{ workspace = \"special:{name}\" }})"));
            }
            wm.dispatch(&env, &format!("hl.dsp.workspace.toggle_special(\"{name}\")"))
        }
        Niri => {
            let desk = wm.desk(&env)?;
            let focused = desk["ws"]
                .as_array()
                .into_iter()
                .flatten()
                .flat_map(|s| s["wins"].as_array().cloned().unwrap_or_default())
                .find(|w| w["focus"] == true);
            match windows(&desk).into_iter().find(|w| w.app == name) {
                Some(w) if focused.is_some_and(|f| f["id"].as_str() == Some(&w.id)) => wm.close(&env, &w.id),
                Some(w) => {
                    if let Some(ws) = current(&desk) {
                        let to = wm.reference(&env, ws)?;
                        wm.action(
                            &env,
                            "MoveWindowToWorkspace",
                            json!({"window_id": w.id.parse::<u64>().unwrap_or(0), "reference": to, "focus": true}),
                        )?;
                    }
                    wm.focus(&env, &w.id)
                }
                None => start(command),
            }
        }
        Xmonad => Err(io::Error::other("xmonad has its own scratchpads")),
    }
}

/// Goes to a program's window, or starts the program. From one of its windows it goes to the next, and
/// from its only one back to the window before. xmonad has its own (Custom.MyPrograms), with the same names.
pub fn go(args: &[&str]) -> Result<(), String> {
    let ghostty = |called: &str, what: &str| {
        format!("~/scripts/terminal.sh --gtk-single-instance=false --class={called} -e {what}")
    };
    let (app, command) = match args {
        ["browser"] => (crate::browser::chosen().unwrap_or_default(), "watari browser".into()),
        ["editor"] if !found("nvim") => (String::new(), "utakata".into()),
        ["editor"] => ("desk.editor".into(), ghostty("desk.editor", "nvim")),
        ["terminal"] => ("com.mitchellh.ghostty".into(), "~/scripts/terminal.sh".into()),
        ["files"] if !found("yazi") => (String::new(), "watari ui files".into()),
        ["files"] => ("desk.folders".into(), ghostty("desk.folders", "yazi")),
        _ => return Err(misused()),
    };
    words(go_or_start(args[0], &app, &command))
}
fn go_or_start(name: &str, app: &str, command: &str) -> io::Result<()> {
    let (wm, env) = there()?;
    if wm == Xmonad {
        return wm.ask(&env, &format!("command XMONAD_COMMAND go {name}")).map(drop);
    }
    match which(&windows(&wm.desk(&env)?), app) {
        Go::Start => start(command),
        Go::To(id) => wm.focus(&env, &id),
        Go::Back if wm == Niri => wm.action(&env, "FocusWindowPrevious", json!({})),
        Go::Back => match before(&wm.hypr(&env, "clients")?) {
            Some(id) => wm.focus(&env, &id),
            None => Ok(()),
        },
    }
}
#[derive(Debug, PartialEq)]
enum Go {
    Start,
    To(String),
    Back,
}
fn which(all: &[Win], app: &str) -> Go {
    let its: Vec<_> = all.iter().filter(|w| !app.is_empty() && w.app.eq_ignore_ascii_case(app)).collect();
    match (its.iter().position(|w| w.focus), its.len()) {
        (_, 0) => Go::Start,
        (Some(_), 1) => Go::Back,
        (at, n) => Go::To(its[at.map_or(0, |i| (i + 1) % n)].id.clone()),
    }
}
/// The window used before this one on Hyprland, without those on hidden workspaces.
fn before(clients: &Value) -> Option<String> {
    let used = |c: &&Value| c["focusHistoryID"].as_i64().unwrap_or(i64::MAX);
    clients.as_array()?.iter().filter(|c| used(c) > 0 && c["workspace"]["id"].as_i64() > Some(0)).min_by_key(used)?["address"].as_str().map(str::to_string)
}

fn start(command: &str) -> io::Result<()> {
    let_go(mute(Command::new("/bin/sh").args(["-c", &format!("exec {command}")])))
}

pub fn reload() -> io::Result<()> {
    let (wm, env) = there()?;
    match wm {
        Niri => wm.action(&env, "LoadConfigFile", json!({})),
        Hyprland => wm.dispatch(&env, "hl.dsp.reload_config()"),
        Xmonad => wm.ask(&env, "restart").map(drop),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_workspace_in_front() {
        let desk = json!({
            "focus": "1",
            "screens": [{"ws": "0"}, {"ws": "2"}],
            "ws": [
                {"name": "one", "wins": [{"id": "1", "app": "a"}]},
                {"name": "two", "wins": [{"id": "2", "app": "b"}]},
                {"name": "three", "wins": [{"id": "3", "app": "c"}, {"id": "4", "app": "d"}]},
            ]
        });
        assert_eq!(current(&desk), Some(2));
        let ids: Vec<_> = on_current(&desk).into_iter().map(|w| w.id).collect();
        assert_eq!(ids, ["3", "4"]);
    }

    #[test]
    fn to_a_program_and_through_its_windows() {
        let desk = |focus: &str| {
            windows(&json!({"ws": [{"wins": [
            {"id": "1", "app": "Firefox", "focus": focus == "1"}, {"id": "2", "app": "foot", "focus": focus == "2"}]}, {"wins": [
            {"id": "3", "app": "firefox", "focus": focus == "3"}]}]}))
        };
        assert_eq!(which(&desk(""), "gimp"), Go::Start);
        assert_eq!(which(&desk("2"), "firefox"), Go::To("1".into()));
        assert_eq!(which(&desk("1"), "firefox"), Go::To("3".into()));
        assert_eq!(which(&desk("3"), "firefox"), Go::To("1".into()), "round the end");
        assert_eq!(which(&desk("2"), "foot"), Go::Back);
        assert_eq!(which(&desk("2"), ""), Go::Start, "no browser is chosen");
    }
    #[test]
    fn the_window_before_on_hyprland() {
        let c = |address: &str, used: i64, ws: i64| json!({"address": address, "focusHistoryID": used, "workspace": {"id": ws}});
        assert_eq!(before(&json!([c("a", 3, 1), c("b", 0, 1), c("c", 1, -98), c("d", 2, 4)])).as_deref(), Some("d"));
        assert_eq!(before(&json!([c("b", 0, 1)])), None);
    }

    #[test]
    fn a_workspace_with_nothing_on_it() {
        let desk = |at: usize, full: [bool; 4]| {
            let ws: Vec<Value> =
                full.iter().map(|f| if *f { json!({"wins": [{"id": "1"}]}) } else { json!({"wins": []}) }).collect();
            json!({"focus": 0, "screens": [{"ws": at}], "ws": ws})
        };
        assert_eq!(next_free(&desk(0, [true, true, false, false])), Some(2));
        assert_eq!(next_free(&desk(3, [true, false, true, true])), Some(1), "round the end");
        assert_eq!(next_free(&desk(1, [true, true, true, true])), None);
    }

    #[test]
    fn the_window_that_asks() {
        let desk = json!({"ws": [{"wins": [{"id": "1", "focus": true}]}, {"wins": [{"id": "2", "urgent": true}]}]});
        assert_eq!(flagged(&desk, "urgent").as_deref(), Some("2"));
        assert_eq!(flagged(&desk, "focus").as_deref(), Some("1"));
        assert_eq!(flagged(&json!({"ws": [{"wins": []}]}), "urgent"), None);
    }

    #[test]
    fn a_window_that_is_alone_in_its_column_stays() {
        let w = |ws: u64, at: Value, focus: bool| json!({"workspace_id": ws, "is_focused": focus, "layout": {"pos_in_scrolling_layout": at}});
        assert!(shares_column(&json!([w(1, json!([2, 1]), true), w(1, json!([2, 2]), false)])));
        assert!(!shares_column(&json!([
            w(1, json!([2, 1]), true),
            w(1, json!([1, 1]), false),
            w(2, json!([2, 1]), false)
        ])));
        assert!(!shares_column(&json!([w(1, json!(null), true), w(1, json!(null), false)])), "they float");
    }

    #[test]
    fn every_scratchpad_has_its_class_in_the_command() {
        for (name, command) in SCRATCH {
            assert!(command.contains(&format!("--class={name}")));
        }
    }
}
