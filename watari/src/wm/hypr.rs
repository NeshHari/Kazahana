//! What Hyprland says, turned into the form that all desktops share.

use super::*;
use serde_json::{Value, json};

pub fn hypr_desk(monitors: &Value, spaces: &Value, clients: &Value, active: &Value) -> Value {
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let (mut monitors, spaces, clients) = (list(monitors), list(spaces), list(clients));
    monitors.sort_by_key(|m| (m["x"].as_i64(), m["y"].as_i64()));
    let most =
        spaces.iter().filter_map(|s| s["id"].as_i64()).chain([NAMES.len() as i64]).max().unwrap_or(5).clamp(5, 20)
            as usize;
    let screens: Vec<Value> = monitors
        .iter()
        .map(|m| {
            let scale = m["scale"].as_f64().filter(|s| *s > 0.0).unwrap_or(1.0);
            // On a rotated screen width and height are swapped.
            let (mut w, mut h) = (m["width"].as_f64().unwrap_or(0.0), m["height"].as_f64().unwrap_or(0.0));
            if m["transform"].as_i64().unwrap_or(0) % 2 == 1 {
                (w, h) = (h, w);
            }
            let mut v = json!({
                "x": m["x"], "y": m["y"], "w": (w / scale).round() as i64, "h": (h / scale).round() as i64,
                "ws": (m["activeWorkspace"]["id"].as_i64().unwrap_or(1) - 1).max(0)
            });
            // A live desktop lies on top of everything here.
            flag(&mut v, "over", m["specialWorkspace"]["name"] == "special:watari");
            v
        })
        .collect();
    let focus = monitors.iter().position(|m| m["focused"] == true).unwrap_or(0);
    let ws: Vec<Value> = (0..most)
        .map(|i| {
            let here = |c: &&Value| c["workspace"]["id"] == json!(i + 1) && c["mapped"] != false;
            // The window used last is in front, even on a workspace that is not visible.
            let front = clients.iter().filter(here).filter_map(|c| c["focusHistoryID"].as_i64()).min();
            let wins: Vec<Value> = clients
                .iter()
                .enumerate()
                .filter(|(_, c)| here(c))
                .map(|(at, c)| {
                    let mut v = hypr_window(c);
                    if c["floating"] == true {
                        // It lists them from the bottom up.
                        v["over"] = json!(clients[..=at].iter().filter(here).filter(|o| o["floating"] == true).count());
                    }
                    flag(&mut v, "focus", !active["address"].is_null() && c["address"] == active["address"]);
                    flag(&mut v, "front", front.is_some() && c["focusHistoryID"].as_i64() == front);
                    v
                })
                .collect();
            // A workspace that was given a name keeps it (hl.dsp.workspace.rename).
            let there = spaces.iter().find(|s| s["id"] == json!(i + 1));
            let name = NAMES
                .get(i)
                .map(|n| n.to_string())
                .or_else(|| Some(there?["name"].as_str()?.to_string()))
                .unwrap_or_else(|| (i + 1).to_string());
            let screen =
                there.and_then(|s| monitors.iter().position(|m| m["name"] == s["monitor"] && !m["name"].is_null()));
            let mut v = json!({"id": i + 1, "name": name, "screen": screen, "wins": wins});
            if let Some(l) = there.and_then(|s| s["tiledLayout"].as_str()) {
                v["layout"] = json!(hypr_layout(l));
            }
            v
        })
        .collect();
    // The names xmonad gives the same layouts, so that the island uses one set.
    let front = monitors.get(focus).and_then(|m| m["activeWorkspace"]["id"].as_i64());
    let tiled =
        spaces.iter().find(|s| s["id"].as_i64() == front).and_then(|s| s["tiledLayout"].as_str()).unwrap_or("dwindle");
    // Out of sight on a special workspace: scratchpads, but not a live desktop.
    let apart = |c: &&Value| {
        c["workspace"]["name"].as_str().is_some_and(|n| n.starts_with("special:") && n != "special:watari")
            && c["mapped"] != false
    };
    let pads: Vec<Value> = clients.iter().filter(apart).map(hypr_window).collect();
    // As with niri: one of its special workspaces is not in the list.
    json!({
        "screens": screens, "focus": focus, "layout": hypr_layout(tiled), "ws": ws, "pads": pads,
        "app": program(&active["class"])
    })
}
fn hypr_layout(name: &str) -> &str {
    match name {
        "master" => "Tall",
        "dwindle" => "BSP",
        "monocle" => "Tabs",
        "scrolling" => "Scroll",
        other => other,
    }
}
/// The border around a window, as in hyprland.lua. Hyprland does not count it as part of the window.
pub const BORDER: f64 = 2.0;
fn hypr_window(c: &Value) -> Value {
    let mut v = json!({"id": c["address"], "app": program(&c["class"]), "title": c["title"], "pid": c["pid"],
        "x": c["at"][0], "y": c["at"][1], "w": c["size"][0], "h": c["size"][1]});
    // The name under which a picture of it can be asked for, as xmonad gives River's. niri can only
    // put such a picture on the clipboard, so it has no such name.
    if let Some(name) = c["stableId"].as_str().filter(|n| !n.is_empty()) {
        v["shot"] = json!(name);
    }
    if let (Some(x), Some(y), Some(w), Some(h)) =
        (c["at"][0].as_f64(), c["at"][1].as_f64(), c["size"][0].as_f64(), c["size"][1].as_f64())
    {
        v["tile"] = json!([x - BORDER, y - BORDER, w + 2.0 * BORDER, h + 2.0 * BORDER]);
    }
    flag(&mut v, "float", c["floating"] == true);
    // 1 is maximised, 2 is full, 3 is both.
    flag(&mut v, "full", c["fullscreen"].as_i64().unwrap_or(0) & 2 != 0);
    // hyprland.lua sets this tag, as Hyprland's list does not say which window asks for attention.
    // It puts a star behind a tag that was not there from the start.
    let asks = |t: &Value| t.as_str().is_some_and(|t| t.trim_end_matches('*') == "asks");
    flag(&mut v, "urgent", c["tags"].as_array().is_some_and(|all| all.iter().any(asks)));
    if c["grouped"].as_array().is_some_and(|g| !g.is_empty()) {
        v["tabs"] = c["grouped"].clone();
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_hyprland_and_xmonad_say() {
        let client = |id: &str, ws: Value, more: Value| {
            let mut v = json!({
                "address": id, "class": "a", "pid": 4, "mapped": true, "at": [102, 52], "size": [300, 200],
                "workspace": ws
            });
            v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            v
        };
        let d = hypr_desk(
            &json!([
                {"name": "A", "x": 0, "y": 0, "width": 1000, "height": 800, "activeWorkspace": {"id": 1}},
                {"name": "B", "x": 1000, "y": 0, "width": 1000, "height": 800, "activeWorkspace": {"id": 2}}
            ]),
            &json!([
                {"id": 1, "name": "1", "monitor": "A", "tiledLayout": "master"},
                {"id": 6, "name": "mail", "monitor": "B", "tiledLayout": "dwindle"}
            ]),
            &json!([
                client("0x1", json!({"id": 1}), json!({"floating": true})),
                client("0x2", json!({"id": 6}), json!({"fullscreen": 2, "grouped": ["0x2", "0x3"], "tags": ["asks"]})),
                client("0x4", json!({"id": -98, "name": "special:quick.commands"}), json!({})),
                client("0x5", json!({"id": -99, "name": "special:watari"}), json!({}))
            ]),
            &json!({}),
        );
        let all = windows(&d);
        assert_eq!((all[0].over, all[1].over), (1, 0));
        assert_eq!(
            (all[0].floats, all[0].at, all[0].size, all[0].screen),
            (true, Some([100.0, 50.0]), Some([304.0, 204.0]), Some(0))
        );
        assert_eq!((all[0].urgent, all[1].urgent), (false, true));
        assert_eq!((all[1].full, all[1].tabs.len(), all[1].screen, all[1].ws), (true, 2, Some(1), 5));
        assert_eq!(
            (&d["ws"][5]["name"], &d["ws"][5]["layout"], &d["ws"][0]["name"]),
            (&json!("mail"), &json!("BSP"), &json!("one"))
        );
        assert_eq!(pads(&d).iter().map(|w| (w.id.as_str(), w.ws)).collect::<Vec<_>>(), [("0x4", PAD)]);
        let x = json!({
            "screens": [{"ws": 1}, {"ws": 0}],
            "ws": [
                {
                    "name": "one", "layout": "Full Tall",
                    "wins": [
                        {"id": "1", "front": true, "x": 5, "y": 6, "w": 7, "h": 8},
                        {"id": "2", "min": true, "float": true}
                    ]
                }
            ],
            "pads": [{"id": "3", "app": "niri"}, {"id": "4", "app": "quick.commands"}]
        });
        let all = windows(&x);
        assert_eq!(
            (all[0].full, all[0].at, all[0].size, all[0].screen, all[1].full, all[1].away, all[1].floats),
            (true, Some([5.0, 6.0]), Some([7.0, 8.0]), Some(1), false, true, true)
        );
        assert_eq!(pads(&x).len(), 1, "a desktop that is live in there is none");
    }
    #[test]
    fn hyprland() {
        let d = hypr_desk(
            &json!([
                {
                    "x": 0, "y": 0, "width": 3840, "height": 2160, "scale": 2.0, "transform": 1,
                    "focused": true, "activeWorkspace": {"id": 3}
                }
            ]),
            &json!([{"id": 3}, {"id": -98}, {"id": 7}]),
            &json!([
                {
                    "address": "0xab", "class": "foot", "title": "T", "pid": 4, "stableId": "18000001",
                    "focusHistoryID": 2, "mapped": true, "at": [1, 2], "size": [3, 4], "workspace": {"id": 3}
                }
            ]),
            &json!({"address": "0xab"}),
        );
        assert_eq!(d["screens"][0], json!({"x": 0, "y": 0, "w": 1080, "h": 1920, "ws": 2}));
        assert_eq!(d["ws"].as_array().unwrap().len(), 7);
        assert_eq!(d["ws"][2]["wins"][0]["focus"], true);
        assert_eq!(d["ws"][2]["wins"][0]["shot"], "18000001");
        assert_eq!(d["ws"][2]["wins"][0]["front"], true);
        let special = hypr_desk(&json!([]), &json!([]), &json!([]), &json!({"address": "0xcd", "class": "keys"}));
        assert_eq!(special["app"], "keys", "also from a workspace that is not shown");
    }
}
