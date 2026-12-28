//! niri's windows: its columns, its floating windows and where its row is scrolled to, put in order
//! step by step.

use super::*;
use crate::session::log;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::io;

/// niri has five workspaces with a name. For any other, the empty one at the end gets the name.
pub(super) fn niri_room(env: &Env, name: &str) -> io::Result<()> {
    let spaces = Niri.niri(env, json!("Workspaces"))?["Workspaces"].take();
    if list(&spaces).iter().any(|s| s["name"] == name) {
        return Ok(());
    }
    let output =
        list(&spaces).iter().find(|s| s["is_focused"] == true).map(|s| s["output"].clone()).unwrap_or_default();
    let last = list(&spaces)
        .iter()
        .filter(|s| s["output"] == output && s["name"].is_null() && s["active_window_id"].is_null())
        .max_by_key(|s| s["idx"].as_u64())
        .ok_or_else(|| io::Error::other("niri has no empty workspace"))?;
    Niri.action(env, "SetWorkspaceName", json!({"name": name, "workspace": {"Id": last["id"]}}))
}
/// The island has its strip on niri's screen.
pub fn strip_there(env: &Env) -> bool {
    Niri.niri(env, json!("Layers")).is_ok_and(|l| list(&l["Layers"]).iter().any(|l| l["namespace"] == "island"))
}
/// A rule in a file that config.kdl includes. niri would look at it within half a second; here it is told to.
pub(super) fn niri_quiet(env: &Env, names: &[String]) -> io::Result<()> {
    let file = config().join("niri/quiet.kdl");
    let mut text =
        "// Written by Watari while windows come back from another desktop (watari/src/put/niri.rs).\n".to_string();
    if !names.is_empty() {
        text +=
            &format!("window-rule {{\n    match app-id=r#\"^({})$\"#\n    open-focused false\n}}\n", names.join("|"));
    }
    let old = fs::read_to_string(&file).unwrap_or_default();
    if old == text || old.is_empty() && names.is_empty() {
        return Ok(());
    }
    write(&file, &text)?;
    Niri.action(env, "LoadConfigFile", json!({}))
}
/// What niri is to do next: collected and sent at once, and only what changes something.
pub(super) struct Orders<'a> {
    pub(super) env: &'a Env,
    pub(super) all: Vec<(&'static str, Value)>,
}
impl Orders<'_> {
    /// Some orders need another window to have the keyboard for a moment. The one you are in gets it back
    /// in the same go. It is also named first: that wakes niri, and while it finds nothing to do the rest
    /// arrives, so that it draws and reads the keys only after the last.
    pub(super) fn back_to(&mut self, front: Option<&str>) {
        let me = |id| ("FocusWindow", json!({"id": number(id)}));
        if let Some(front) = front.map(me)
            && self.all.iter().any(|o| o.0 == "FocusWindow" && *o != front)
        {
            self.all.insert(0, front.clone());
            if self.all.last() != Some(&front) {
                self.all.push(front);
            }
        }
    }
    pub(super) fn add(&mut self, name: &'static str, with: Value) {
        self.all.push((name, with));
    }
    pub(super) fn give(&mut self) -> io::Result<()> {
        let all = std::mem::take(&mut self.all);
        if all.is_empty() {
            return Ok(());
        }
        // One action that fails does not hold up the others.
        for ((name, _), said) in all.iter().zip(Niri.actions(self.env, &all)?) {
            said.unwrap_or_else(|e| log(&format!("niri, {name}: {e}")));
        }
        Ok(())
    }
}
pub(super) fn niri_put(env: &Env, now: &Now) -> io::Result<Option<String>> {
    let wm = Niri;
    let mut orders = Orders { env, all: vec![] };
    let spaces: Vec<&Space> = now.spaces().into_iter().filter(|s| now.needs_room(s)).collect();
    for s in &spaces {
        niri_room(env, &s.name)?;
    }
    let read = || -> io::Result<(Value, Vec<Win>, Vec<Value>)> {
        let desk = wm.desk(env)?;
        let (wins, rooms) =
            (windows(&desk), wm.niri(env, json!("Workspaces"))?["Workspaces"].as_array().cloned().unwrap_or_default());
        Ok((desk, wins, rooms))
    };
    let (desk, wins, rooms) = read()?;
    let index = |desk: &Value, name: &str| list(&desk["ws"]).iter().position(|s| s["name"] == name);
    let room = |rooms: &[Value], name: &str| rooms.iter().find(|r| r["name"] == name).cloned().unwrap_or_default();
    let is = |wins: &[Win], id: &str| wins.iter().find(|w| w.id == id).cloned();
    let (shown, used) = now.view.clone().unwrap_or_default();
    let shows = |name: &str| shown.iter().position(|x| x == name);
    let mut outputs: Vec<(i64, i64, String)> = wm.niri(env, json!("Outputs"))?["Outputs"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, o)| !o["logical"].is_null())
        .map(|(n, o)| (o["logical"]["x"].as_i64().unwrap_or(0), o["logical"]["y"].as_i64().unwrap_or(0), n.clone()))
        .collect();
    outputs.sort();
    // Where the keyboard belongs: the workspace and its window. This takes a while, and if it was there
    // and is elsewhere now, you have gone there and stay there.
    let place = |wins: &[Win], rooms: &[Value]| {
        let room = rooms.iter().find(|r| r["is_focused"] == true).map(|r| r["name"].clone()).unwrap_or_default();
        (room, wins.iter().find(|w| w.focus).map(|w| w.id.clone()))
    };
    let goal = shown.get(used).map(|name| (json!(name), now.fronts.get(name).cloned()));
    let had = goal.clone().is_some_and(|g| place(&wins, &rooms) == g);
    let gone = |wins: &[Win], rooms: &[Value]| {
        let is = place(wins, rooms);
        (had && goal.as_ref().is_some_and(|g| is.0 != g.0 || is.1.is_some() && is.1 != g.1)).then_some(is.1)
    };
    let front =
        |wins: &[Win], rooms: &[Value]| gone(wins, rooms).unwrap_or_else(|| goal.as_ref().and_then(|g| g.1.clone()));
    let home = |s: &Space| shows(&s.name).or(s.screen).filter(|i| *i < outputs.len());
    let screens = screens(&desk);
    // A workspace with no particular screen stays on the one it is on.
    let on = |s: &Space| {
        home(s).or_else(|| outputs.iter().position(|o| room(&rooms, &s.name)["output"] == o.2.as_str())).unwrap_or(0)
    };
    // Border on both sides, the same for every window.
    let edge = 2.0 * BORDER;
    for s in &spaces {
        let (at, id) = (index(&desk, &s.name), room(&rooms, &s.name)["id"].clone());
        // Move the workspace to its screen; its windows go with it.
        if let Some(i) =
            home(s).filter(|i| outputs.len() > 1 && room(&rooms, &s.name)["output"] != outputs[*i].2.as_str())
        {
            orders.add("MoveWorkspaceToMonitor", json!({"output": outputs[i].2, "reference": {"Id": id}}));
        }
        // The window that is floated last lies on top.
        let mut each: Vec<&Was> = s.wins.iter().collect();
        each.sort_by_key(|w| w.over);
        for w in each {
            let Some(is) = now.id(w.who).and_then(|id| is(&wins, id)) else { continue };
            let me = json!(number(&is.id));
            if Some(is.ws) != at {
                orders.add("MoveWindowToWorkspace", json!({"window_id": me, "reference": {"Id": id}, "focus": false}));
            }
            match w.float.filter(|_| !w.full) {
                Some(place) if !is.floats => {
                    let screen = screens.get(on(s)).copied().unwrap_or([0.0; 4]);
                    let (at, size) = dots(&place, screen);
                    orders.add("MoveWindowToFloating", json!({"id": me}));
                    orders.add(
                        "SetWindowWidth",
                        json!({"id": me, "change": {"SetFixed": (size[0] - edge).round() as i64}}),
                    );
                    orders.add(
                        "SetWindowHeight",
                        json!({"id": me, "change": {"SetFixed": (size[1] - edge).round() as i64}}),
                    );
                    orders.add(
                        "MoveFloatingWindow",
                        json!({"id": me, "x": {"SetFixed": at[0] - screen[0]}, "y": {"SetFixed": at[1] - screen[1]}}),
                    );
                }
                None if is.floats => orders.add("MoveWindowToTiling", json!({"id": me})),
                _ => {}
            }
            if is.full && !w.full {
                orders.add("FullscreenWindow", json!({"id": me}));
            }
        }
    }
    orders.give()?;
    // A workspace that is not visible has a window in front too: the first that came there. To
    // change that, the others leave it for a moment and come back.
    let (_, wins, rooms) = read()?;
    if let Some(spare) = rooms
        .iter()
        .filter(|r| r["name"].is_null() && r["active_window_id"].is_null())
        .max_by_key(|r| r["idx"].as_u64())
    {
        for s in spaces.iter().filter(|s| shows(&s.name).is_none()) {
            let at = room(&rooms, &s.name);
            let Some(one) = now
                .fronts
                .get(&s.name)
                .filter(|f| at["active_window_id"].to_string() != **f)
                .and_then(|f| is(&wins, f))
            else {
                continue;
            };
            for to in [&spare["id"], &at["id"]] {
                wins.iter().filter(|w| w.ws == one.ws && w.id != one.id).for_each(|w| {
                    orders.add(
                        "MoveWindowToWorkspace",
                        json!({"window_id": number(&w.id), "reference": {"Id": to}, "focus": false}),
                    )
                });
            }
        }
    }
    orders.give()?;
    let mut filled = now.filled.lock().unwrap_or_else(|e| e.into_inner());
    let mut small_again = HashSet::new();
    for go in 0..3 {
        let (desk, wins, rooms) = read()?;
        for s in &spaces {
            let tiled: Vec<&Was> =
                s.wins.iter().filter(|w| (w.float.is_none() || w.full) && now.id(w.who).is_some()).collect();
            let goal: Vec<Vec<String>> = groups(&tiled)
                .iter()
                .map(|g| g.iter().filter_map(|w| now.id(*w)).map(String::from).collect())
                .collect();
            if let Some(at) = index(&desk, &s.name) {
                let to_do = niri_columns(&desk, at, &goal);
                // A window that passes through the column of a fullscreen one ends its fullscreen.
                if !to_do.is_empty() {
                    for w in wins.iter().filter(|w| w.ws == at && filled.remove(&w.id)) {
                        small_again.insert(w.id.clone());
                        orders.add("FullscreenWindow", json!({"id": number(&w.id)}));
                    }
                }
                orders.all.extend(to_do);
            }
            for g in goal.iter().filter(|g| {
                go == 0
                    && g.len() > 1
                    && tiled.iter().any(|w| w.tabs && now.id(w.who) == Some(&g[0]))
                    && !wins.iter().any(|w| w.id == g[0] && !w.tabs.is_empty())
            }) {
                // Only the focused column can be told. Hide that its workspace is shown for this.
                if !now.first {
                    orders.add("DoScreenTransition", json!({"delay_ms": 200}));
                }
                orders.add("FocusWindow", json!({"id": number(&g[0])}));
                orders.add("SetColumnDisplay", json!({"display": "Tabbed"}));
            }
        }
        if orders.all.is_empty() {
            break;
        }
        orders.back_to(front(&wins, &rooms).as_deref());
        orders.give()?;
    }
    let (_, wins, _) = read()?;
    // The height of a full column.
    let part = |w: &Was| w.tile.map_or(0.0, |t| t[3].0 as f64 / t[3].1.max(1) as f64);
    let most = now.want.all().map(part).fold(0.0, f64::max);
    for s in &spaces {
        let screen = screens.get(on(s)).copied().unwrap_or([0.0; 4]);
        for w in &s.wins {
            let Some(is) = now.id(w.who).and_then(|id| is(&wins, id)) else { continue };
            let me = json!(number(&is.id));
            if w.full {
                if filled.insert(is.id.clone()) && (!is.full || small_again.contains(&is.id)) {
                    orders.add("FullscreenWindow", json!({"id": me}));
                }
                continue;
            }
            let Some(place) = w.float.or(w.tile) else { continue };
            let ((at, size), has) = (dots(&place, screen), is.size.unwrap_or([0.0; 2]));
            let alone = w.float.is_none()
                && (w.tabs
                    || part(w) + 0.002 >= most
                        && !s
                            .wins
                            .iter()
                            .any(|o| w.with != 0 && o.who != w.who && o.with == w.with && o.float.is_none()));
            for (k, what) in ["SetWindowWidth", "SetWindowHeight"].into_iter().enumerate() {
                if (k == 0 || !alone) && (size[k] - has[k]).abs() > 1.0 {
                    orders.add(what, json!({"id": me, "change": {"SetFixed": (size[k] - edge).round() as i64}}));
                }
            }
            // niri takes it from where the panels end but reports it from the edge of the screen.
            if let (Some(_), Some(is_at)) = (w.float, is.at)
                && (0..2).any(|k| (at[k] - is_at[k]).abs() > 0.5)
            {
                orders.add(
                    "MoveFloatingWindow",
                    json!({"id": me, "x": {"AdjustFixed": at[0] - is_at[0]}, "y": {"AdjustFixed": at[1] - is_at[1]}}),
                );
            }
        }
    }
    orders.give()?;
    // The window in front on each visible workspace, and the focused workspace last.
    let (_, wins, rooms) = read()?;
    if let Some(there) = gone(&wins, &rooms) {
        return Ok(there);
    }
    let mut last: Vec<&Space> = spaces.iter().copied().filter(|s| shows(&s.name).is_some()).collect();
    last.sort_by_key(|s| shows(&s.name) == Some(used));
    for s in last {
        let Some(front) = now.fronts.get(&s.name) else { continue };
        let at = room(&rooms, &s.name);
        let has = at["active_window_id"].to_string() == *front;
        let mut goes = vec![];
        if now.first {
            // The row scrolls no further than it has to. So come from the other end.
            let tiled: Vec<&str> = s.wins.iter().filter(|w| w.float.is_none()).filter_map(|w| now.id(w.who)).collect();
            if let Some((edge, end)) = s.strip {
                goes.extend(if end { tiled.first() } else { tiled.last() });
                goes.extend(now.id(edge));
            } else if let [first, .., last] = tiled[..] {
                // It was all visible, or comes from another desktop. The first window opened alone in the
                // middle, and the others without the keyboard, so nothing has scrolled the row yet.
                goes.extend([first, last]);
            }
        }
        if !goes.is_empty() || !has || shows(&s.name) == Some(used) && at["is_focused"] != true {
            for id in goes.into_iter().chain([front.as_str()]) {
                orders.add("FocusWindow", json!({"id": number(id)}));
            }
        }
    }
    orders.back_to(front(&wins, &rooms).as_deref());
    orders.give()?;
    let mut shown: Vec<(usize, &String)> = shown.iter().enumerate().collect();
    shown.sort_by_key(|(i, _)| *i == used);
    for (i, name) in shown {
        let (_, _, rooms) = read()?;
        let room = room(&rooms, name);
        if room.is_null() {
            continue;
        }
        // Focusing the workspace that is visible already would go back to the one before.
        if room["is_active"] != true {
            orders.add("FocusWorkspace", json!({"reference": {"Id": room["id"]}}));
        }
        if i == used && outputs.len() > 1 && room["is_focused"] != true {
            orders.add("FocusMonitor", json!({"output": room["output"]}));
        }
        orders.give()?;
    }
    Ok(None)
}
