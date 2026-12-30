//! What niri says, turned into the form that all desktops share, and its config without your own file.

use super::*;
use serde_json::{Value, json};

pub(super) fn niri_spaces(all: &Value) -> Vec<Value> {
    let mut all = all.as_array().cloned().unwrap_or_default();
    // The named ones first, in their order, then the rest as they are on screen.
    all.sort_by_key(|w| {
        let name = w["name"].as_str().unwrap_or("");
        let at = NAMES.iter().position(|n| *n == name).unwrap_or(NAMES.len());
        (at, w["output"].as_str().unwrap_or("").to_string(), w["idx"].as_u64())
    });
    // niri keeps an empty one at the end of every screen. It is of no interest here.
    let last = all.len();
    all.into_iter()
        .enumerate()
        .filter(|(i, w)| {
            !w["name"].is_null() || !w["active_window_id"].is_null() || w["is_active"] == true || last <= 1 && *i == 0
        })
        .map(|(_, w)| w)
        .collect()
}

pub fn niri_desk(outputs: &Value, spaces: &Value, wins: &Value) -> Value {
    let spaces = niri_spaces(spaces);
    let mut wins = wins.as_array().cloned().unwrap_or_default();
    // The window deep focus measures with is no window of yours (focus/probe.rs).
    wins.retain(|w| !w["app_id"].as_str().is_some_and(|a| a.starts_with("watari.measure")));
    let mut screens: Vec<Value> = vec![];
    let mut focus = 0;
    let mut named: Vec<&Value> =
        outputs.as_object().map(|o| o.values().filter(|v| !v["logical"].is_null()).collect()).unwrap_or_default();
    named.sort_by_key(|o| (o["logical"]["x"].as_i64(), o["logical"]["y"].as_i64()));
    for o in &named {
        let l = &o["logical"];
        let ws = spaces.iter().position(|w| w["output"] == o["name"] && w["is_active"] == true);
        if ws.is_some_and(|i| spaces[i]["is_focused"] == true) {
            focus = screens.len();
        }
        screens.push(json!({"x": l["x"], "y": l["y"], "w": l["width"], "h": l["height"], "ws": ws.unwrap_or(0)}));
    }
    // A workspace without a name is called by its number, unless another has that as its name:
    // after a crossing there may be one named "6".
    let mut taken: Vec<String> = spaces.iter().filter_map(|s| s["name"].as_str()).map(str::to_string).collect();
    let mut called: Vec<String> = vec![];
    for (i, s) in spaces.iter().enumerate() {
        // Deep focus gives a workspace a name because niri lays out only those that have one. It is not shown.
        let name = match s["name"].as_str().filter(|n| !n.starts_with("deep ")) {
            Some(name) => name.to_string(),
            None => (i + 1..).map(|n| n.to_string()).find(|n| !taken.contains(n)).unwrap_or_default(),
        };
        taken.push(name.clone());
        called.push(name);
    }
    let ws: Vec<Value> = spaces
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let mut mine: Vec<&Value> = wins.iter().filter(|w| w["workspace_id"] == s["id"]).collect();
            mine.sort_by_key(|w| {
                (
                    w["layout"]["pos_in_scrolling_layout"][0].as_u64(),
                    w["layout"]["pos_in_scrolling_layout"][1].as_u64(),
                    w["id"].as_u64(),
                )
            });
            let shown = screens.iter().find(|x| x["ws"] == json!(i));
            let home = named.iter().position(|o| o["name"] == s["output"]);
            // Where it lies, or would if its workspace were shown.
            let screen = home.map(|i| &screens[i]);
            let near = shown.map_or_else(Vec::new, |x| niri_near(&mine, x));
            let list: Vec<Value> = mine
                .iter()
                .map(|w| {
                    let mut v = json!({
                        "id": w["id"].to_string(), "app": program(&w["app_id"]),
                        "title": w["title"].as_str().unwrap_or(""), "pid": w["pid"]
                    });
                    let (at, size) = (&w["layout"]["tile_pos_in_workspace_view"], &w["layout"]["tile_size"]);
                    if let (Some(x), Some(y), Some(sw), Some(sh), Some(s)) =
                        (at[0].as_f64(), at[1].as_f64(), size[0].as_f64(), size[1].as_f64(), screen)
                    {
                        v["x"] = json!((x + s["x"].as_f64().unwrap_or(0.0)).round() as i64);
                        v["y"] = json!((y + s["y"].as_f64().unwrap_or(0.0)).round() as i64);
                        v["w"] = json!(sw.round() as i64);
                        v["h"] = json!(sh.round() as i64);
                    } else if let Some((_, near)) = near.iter().find(|n| n.0 == w["id"]) {
                        v["near"] = near.clone();
                    }
                    flag(&mut v, "focus", w["is_focused"] == true);
                    flag(&mut v, "front", !w["id"].is_null() && w["id"] == s["active_window_id"]);
                    flag(&mut v, "urgent", w["is_urgent"] == true);
                    // Even while it is not visible: a floating window has a place on its screen.
                    let floats = w["is_floating"] == true;
                    let put = |v: &Value, k: &str| {
                        home.and_then(|i| Some(v.as_f64()? + screens[i][k].as_f64()?)).filter(|_| floats)
                    };
                    v["tile"] = json!([put(&at[0], "x"), put(&at[1], "y"), size[0], size[1]]);
                    flag(&mut v, "float", floats);
                    if floats {
                        // The one used last lies on top.
                        let when = &w["focus_timestamp"];
                        if mine.iter().filter(|o| o["is_floating"] == true).count() > 1 {
                            v["used"] = json!(
                                when["secs"].as_u64().unwrap_or(0) * 1_000_000
                                    + when["nanos"].as_u64().unwrap_or(0) / 1000
                            );
                        }
                        let used = |w: &Value| {
                            (
                                w["focus_timestamp"]["secs"].as_u64(),
                                w["focus_timestamp"]["nanos"].as_u64(),
                                w["id"].as_u64(),
                            )
                        };
                        v["over"] =
                            json!(mine.iter().filter(|o| o["is_floating"] == true && used(o) <= used(w)).count());
                    }
                    let whole = |k: usize, of: &str| {
                        home.is_some_and(|i| {
                            size[k].as_f64().is_some_and(|n| n >= screens[i][of].as_f64().unwrap_or(f64::MAX))
                        })
                    };
                    flag(&mut v, "full", !floats && whole(0, "w") && whole(1, "h"));
                    let column = &w["layout"]["pos_in_scrolling_layout"];
                    if !column.is_null() {
                        v["column"] = column.clone();
                        // More in one column than there is room for: they are tabs.
                        let same: Vec<&&Value> =
                            mine.iter().filter(|o| o["layout"]["pos_in_scrolling_layout"][0] == column[0]).collect();
                        let high: f64 = same.iter().filter_map(|o| o["layout"]["tile_size"][1].as_f64()).sum();
                        if same.len() > 1 && home.is_some_and(|i| high > screens[i]["h"].as_f64().unwrap_or(0.0)) {
                            v["tabs"] = same.iter().map(|o| json!(o["id"].to_string())).collect();
                        }
                    }
                    v
                })
                .collect();
            json!({"id": s["id"], "name": called[i], "screen": home, "wins": list})
        })
        .collect();
    // The focused program, even if its window is on no workspace of this list.
    let app = wins.iter().find(|w| w["is_focused"] == true).map_or("", |w| program(&w["app_id"]));
    json!({"screens": screens, "focus": focus, "layout": "Scroll", "ws": ws, "app": app})
}

/// Whether this niri can take a picture of one window: 26.12 is the first that has the protocols.
pub(super) fn niri_captures(version: &str) -> bool {
    let mut parts = version.split(['.', ' ']).map(|n| n.parse::<u32>().unwrap_or(0));
    (parts.next().unwrap_or(0), parts.next().unwrap_or(0)) >= (26, 12)
}
/// The name under which a picture of a window can be asked for. In ext_foreign_toplevel_list_v1 niri
/// calls it by the number it has here (`to_protocol_identifier` in niri's src/window/mapped.rs).
pub(super) fn niri_shots(desk: &mut Value) {
    let spaces = desk["ws"].as_array_mut().into_iter().flatten();
    for w in spaces.filter_map(|s| s["wins"].as_array_mut()).flatten() {
        w["shot"] = w["id"].clone();
    }
}

/// Between tiles and around them, as config.kdl has it.
const GAP: f64 = 10.0;
/// The width the island keeps free on the left, when it stands there (Bar.qml).
const RAIL: f64 = 46.0;

/// Where the tiles of a workspace ought to be. Before 26.12 niri gives the size and the column of
/// each, but not how far the row has been scrolled. Assumed is: as far as it takes to see the focused
/// column, coming from the left. The tiles reach down to the bottom of the screen.
fn niri_near(wins: &[&Value], screen: &Value) -> Vec<(Value, Value)> {
    let n = |v: &Value| v.as_f64().unwrap_or(0.0);
    let (sx, sy, sw, sh) = (n(&screen["x"]), n(&screen["y"]), n(&screen["w"]), n(&screen["h"]));
    let mut columns: Vec<(u64, f64, Vec<&&Value>)> = vec![];
    for w in wins {
        let Some(c) = w["layout"]["pos_in_scrolling_layout"][0].as_u64() else { continue };
        let wide = n(&w["layout"]["tile_size"][0]);
        match columns.last_mut().filter(|l| l.0 == c) {
            Some(l) => (l.1, _) = (l.1.max(wide), l.2.push(w)),
            None => columns.push((c, wide, vec![w])),
        }
    }
    let used = columns
        .iter()
        .position(|c| c.2.iter().any(|w| w["is_focused"] == true))
        .unwrap_or(columns.len().saturating_sub(1));
    let from = if kept()["side"] == "left" { RAIL } else { 0.0 };
    let until: f64 = columns.iter().take(used + 1).map(|c| c.1 + GAP).sum();
    let mut x = match &columns[..] {
        // A single one is centred.
        [one] => from + (sw - from - one.1) / 2.0,
        _ => from + GAP - (from + GAP + until - sw).max(0.0),
    };
    let mut all = vec![];
    for (_, wide, tiles) in columns {
        let high: f64 = tiles.iter().map(|w| n(&w["layout"]["tile_size"][1]) + GAP).sum();
        // More than there is room for: tabs, all in the same place.
        let tabs = high > sh;
        let mut y = sh - high;
        for w in tiles {
            let h = n(&w["layout"]["tile_size"][1]);
            // A fullscreen window has no gap around it.
            let (x, y1) = if h >= sh { (0.0, 0.0) } else { (x, if tabs { sh - GAP - h } else { y }) };
            all.push((
                w["id"].clone(),
                json!({
                    "x": (sx + x).round() as i64, "y": (sy + y1).round() as i64, "w": wide.round() as i64,
                    "h": h.round() as i64
                }),
            ));
            y += h + GAP;
        }
        x += wide + GAP;
    }
    all
}

pub(super) fn no_own(config: &str) -> String {
    config
        .lines()
        .filter(|l| !(l.starts_with("include") && l.contains("\"own.kdl\"")))
        .map(|l| format!("{l}\n"))
        .collect()
}
/// niri's last complaint, which is the mistake itself, and where it is.
pub(super) fn in_short(said: &str) -> String {
    let after = |mark: &str| said.lines().rev().find_map(|l| Some(l.split_once(mark)?.1.trim().to_string()));
    let (what, at) = (after("×").unwrap_or_default(), after("╭─[").unwrap_or_default());
    format!("{what} ({})", at.trim_end_matches(']').rsplit('/').next().unwrap_or(""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn niri_without_own() {
        assert_eq!(
            no_own("a\ninclude optional=true \"own.kdl\"\ninclude optional=true \"theme.kdl\"\n"),
            "a\ninclude optional=true \"theme.kdl\"\n"
        );
        assert!(
            !no_own(include_str!("../../../niri/.config/niri/config.kdl"))
                .lines()
                .any(|l| l.starts_with("include") && l.contains("own.kdl"))
        );
        assert_eq!(
            in_short(
                "Error:   × error loading config\n  × unexpected node `x`\n   ╭─[/home/me/.config/niri/own.kdl:3:1]\n"
            ),
            "unexpected node `x` (own.kdl:3:1)"
        );
    }
    #[test]
    fn niri() {
        let d = niri_desk(
            &json!({
                "B": {"name": "B", "logical": {"x": 1920, "y": 0, "width": 1280, "height": 720}},
                "A": {"name": "A", "logical": {"x": 0, "y": 0, "width": 1920, "height": 1080}},
                "off": {"name": "off", "logical": null}
            }),
            &json!([
                {
                    "id": 9, "idx": 3, "name": null, "output": "A", "is_active": false, "is_focused": false,
                    "active_window_id": null
                },
                {
                    "id": 2, "idx": 1, "name": "two", "output": "B", "is_active": true, "is_focused": true,
                    "active_window_id": 5
                },
                {
                    "id": 1, "idx": 1, "name": "one", "output": "A", "is_active": true, "is_focused": false,
                    "active_window_id": null
                }
            ]),
            &json!([
                {
                    "id": 5, "title": "T", "app_id": "foot", "pid": 77, "workspace_id": 2, "is_focused": true,
                    "is_urgent": false,
                    "layout": {
                        "pos_in_scrolling_layout": [1, 1], "tile_size": [600.0, 700.0],
                        "tile_pos_in_workspace_view": [10.4, 8.0]
                    }
                }
            ]),
        );
        assert_eq!(d["ws"].as_array().unwrap().len(), 2, "the empty one at the end is left out");
        assert_eq!(d["focus"], 1);
        assert_eq!(d["screens"][1], json!({"x": 1920, "y": 0, "w": 1280, "h": 720, "ws": 1}));
        assert_eq!(d["ws"][1]["wins"][0]["x"], 1930);
        assert_eq!(d["ws"][1]["wins"][0]["front"], true);
        assert_eq!(d["app"], "foot");
        assert_eq!(
            [
                program(&json!("com.mitchellh.ghostty.niri")),
                program(&json!("com.mitchellh.ghostty")),
                program(&json!("org.ghostty.x")),
                program(&json!(null))
            ],
            ["com.mitchellh.ghostty", "com.mitchellh.ghostty", "org.ghostty.x", ""],
            "a live desktop's own Ghostty is Ghostty"
        );
        assert_eq!(
            windows(&d),
            vec![Win {
                id: "5".into(),
                app: "foot".into(),
                title: "T".into(),
                pid: 77,
                ws: 1,
                screen: Some(1),
                size: Some([600.0, 700.0]),
                column: Some((1, 1)),
                focus: true,
                front: true,
                ..Win::default()
            }]
        );
    }
    #[test]
    fn pictures_only_from_a_niri_that_takes_them() {
        let can = ["26.12 (1a2b3c4)", "26.12.1 (x)", "27.04 (x)"];
        assert!(can.iter().all(|v| niri_captures(v)));
        assert!(!["26.04 (x)", "25.11.1", "", "next"].iter().any(|v| niri_captures(v)));
        let mut d = json!({"ws": [{"wins": [{"id": "7"}]}, {"wins": []}]});
        niri_shots(&mut d);
        assert_eq!(d["ws"][0]["wins"][0]["shot"], "7");
    }
    #[test]
    fn no_two_workspaces_of_niri_have_one_name() {
        let ws = |id: u64, idx: u64, name: Value, output: &str| {
            json!({
                "id": id, "idx": idx, "name": name, "output": output, "active_window_id": id
            })
        };
        let d = niri_desk(
            &json!({}),
            &json!([
                ws(1, 1, json!("one"), "A"),
                ws(2, 2, Value::Null, "A"),
                ws(3, 3, Value::Null, "A"),
                ws(4, 1, json!("2"), "B")
            ]),
            &json!([]),
        );
        assert_eq!(
            d["ws"].as_array().unwrap().iter().map(|s| s["name"].as_str().unwrap()).collect::<Vec<_>>(),
            ["one", "3", "4", "2"]
        );
    }
    /// Only the keys that are present and those that are true: what the desktops say about one window.
    #[test]
    fn everything_niri_says() {
        let win = |id: u64, ws: u64, floats: bool, column: Value, size: [f64; 2], at: Value| {
            json!({
                "id": id, "app_id": "a", "workspace_id": ws, "is_floating": floats,
                "layout": {"pos_in_scrolling_layout": column, "tile_size": size, "tile_pos_in_workspace_view": at}
            })
        };
        let d = niri_desk(
            &json!({
                "A": {"name": "A", "logical": {"x": 0, "y": 0, "width": 1000, "height": 800}},
                "B": {"name": "B", "logical": {"x": 1000, "y": 0, "width": 1000, "height": 800}}
            }),
            &json!([
                {"id": 1, "idx": 1, "name": "one", "output": "A", "is_active": true, "active_window_id": 1},
                {"id": 2, "idx": 1, "name": "two", "output": "B", "is_active": false},
                {"id": 3, "idx": 2, "name": "three", "output": "B", "is_active": true, "active_window_id": 6}
            ]),
            &json!([
                win(1, 1, false, json!([1, 1]), [500.0, 780.0], Value::Null),
                win(2, 1, false, json!([2, 1]), [300.0, 780.0], Value::Null),
                win(3, 1, false, json!([2, 2]), [300.0, 780.0], Value::Null),
                win(4, 2, true, Value::Null, [204.0, 104.0], json!([10.5, 20.0])),
                win(5, 2, false, json!([1, 1]), [500.0, 385.0], Value::Null),
                win(6, 3, false, json!([1, 1]), [1000.0, 800.0], Value::Null)
            ]),
        );
        let all = windows(&d);
        let one = |id: &str| all.iter().find(|w| w.id == id).unwrap();
        assert_eq!(
            (one("1").column, one("1").at, one("1").size, one("1").tabs.len()),
            (Some((1, 1)), None, Some([500.0, 780.0]), 0)
        );
        assert_eq!(
            (one("3").column, &one("3").tabs[..]),
            (Some((2, 2)), &["2".to_string(), "3".into()][..]),
            "two of that height in one column are tabs"
        );
        assert_eq!(
            (one("4").floats, one("4").at, one("4").size, one("4").screen),
            (true, Some([1010.5, 20.0]), Some([204.0, 104.0]), Some(1)),
            "on a workspace nobody sees"
        );
        assert_eq!((one("4").over, one("5").over), (1, 0));
        assert_eq!((one("6").full, one("6").front, one("5").full, one("2").full), (true, true, false, false));
    }
    #[test]
    fn where_the_tiles_of_niri_are() {
        let tile = |id: u64, column: u64, row: u64, w: f64, h: f64, used: bool| {
            json!({
                "id": id, "is_focused": used,
                "layout": {"pos_in_scrolling_layout": [column, row], "tile_size": [w, h]}
            })
        };
        let at = |all: &[Value]| {
            let near = niri_near(&all.iter().collect::<Vec<_>>(), &json!({"x": 100, "y": 0, "w": 1280, "h": 800}));
            near.iter()
                .map(|(_, n)| [&n["x"], &n["y"], &n["w"], &n["h"]].map(|v| v.as_i64().unwrap()))
                .collect::<Vec<_>>()
        };
        assert_eq!(at(&[tile(1, 1, 1, 625.0, 734.0, true)]), [[428, 56, 625, 734]], "one is in the middle");
        assert_eq!(
            at(&[
                tile(1, 1, 1, 625.0, 734.0, false),
                tile(2, 2, 1, 625.0, 362.0, true),
                tile(3, 2, 2, 625.0, 362.0, false)
            ]),
            [[110, 56, 625, 734], [745, 56, 625, 362], [745, 428, 625, 362]]
        );
        // The third does not fit: the row scrolls until it does.
        assert_eq!(
            at(&[
                tile(1, 1, 1, 625.0, 734.0, false),
                tile(2, 2, 1, 625.0, 734.0, false),
                tile(3, 3, 1, 625.0, 734.0, true)
            ])[2],
            [745, 56, 625, 734]
        );
        assert_eq!(at(&[tile(1, 1, 1, 1280.0, 800.0, true)]), [[100, 0, 1280, 800]], "one that fills the screen");
        assert!(at(&[json!({})]).is_empty());
    }
}
