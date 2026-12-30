//! Hyprland's windows: its workspaces with their layouts, tiles and tabs, put in order by pieces of Lua.

use super::*;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use std::{io, thread};

/// Hyprland's workspaces have numbers. One with another name is the first free one after our five.
pub(super) fn hypr_room(desk: &Value, name: &str, taken: &[usize]) -> usize {
    let all = list(&desk["ws"]);
    let free = |i: &usize| {
        !taken.contains(&(i + 1))
            && all.get(*i).is_none_or(|s| list(&s["wins"]).is_empty() && s["name"] == (i + 1).to_string().as_str())
    };
    // The number of a workspace called "6" elsewhere may be taken by now.
    all.iter()
        .position(|s| s["name"] == name)
        .filter(|i| !taken.contains(&(i + 1)))
        .or_else(|| NAMES.iter().position(|n| *n == name))
        .or_else(|| (NAMES.len()..).find(free))
        .unwrap()
}
/// Put in front of everything sent to Hyprland: short names for what follows.
const HYPR_WORDS: &str = "local d = hl.dsp; local function go(x) hl.dispatch(x) end; \
local function at(a) return \"address:\" .. a end; \
local function to(a, n) go(d.window.move({ workspace = n, window = at(a), follow = false })) end; \
local function look(a) go(d.focus({ window = at(a) })) end; \
local function aside(n) local all = {}; for _, w in ipairs(hl.get_windows()) do \
if w.workspace and w.workspace.id == n and not w.floating then all[#all + 1] = w.address end end; \
for _, a in ipairs(all) do to(a, \"special:others\") end; return all end; \
local function back(all, a, n) if #all > 0 then look(a) end; for _, o in ipairs(all) do to(o, n) end end; \
if watari_curtain_gone then watari_curtain_gone() end; if xw_swift then xw_swift() end; ";
/// Each message is a single piece of Lua: Hyprland draws nothing until it is done.
pub(super) fn hypr_put(env: &Env, now: &Now) -> io::Result<()> {
    let wm = Hyprland;
    let tell = |what: String| -> io::Result<()> {
        let said = wm.ask(env, &format!("eval {HYPR_WORDS}{what}"))?;
        if said == "ok" { Ok(()) } else { Err(io::Error::other(said)) }
    };
    let desk = wm.desk(env)?;
    // Also those out of sight: one of them may belong on a workspace.
    let (wins, screens) = (crate::wm::all(&desk), screens(&desk));
    let mut monitors: Vec<(i64, i64, String)> = list(&wm.hypr(env, "monitors")?)
        .iter()
        .map(|m| (m["x"].as_i64().unwrap_or(0), m["y"].as_i64().unwrap_or(0), text(&m["name"])))
        .collect();
    monitors.sort();
    let (shown, used) = now.view.clone().unwrap_or_default();
    let shows = |name: &str| shown.iter().position(|x| x == name);
    let spaces: Vec<&Space> = now.spaces().into_iter().filter(|s| now.needs_room(s)).collect();
    let mut rooms: HashMap<&str, usize> = HashMap::new();
    for s in &spaces {
        let taken: Vec<usize> = rooms.values().copied().collect();
        rooms.insert(&s.name, hypr_room(&desk, &s.name, &taken) + 1);
    }
    let id = |w: &Was| address(now.id(w.who).unwrap_or(""));
    // A scratchpad has a special workspace of its own that comes and goes.
    let pad = |s: &Space, w: &Was| s.name == AWAY && crate::act::SCRATCH.iter().any(|(p, _)| *p == w.app);
    let here = |s: &Space, floats: bool| {
        s.wins
            .iter()
            .filter(|w| now.id(w.who).is_some() && !pad(s, w) && (w.float.is_some() && !w.full) == floats)
            .cloned()
            .collect::<Vec<Was>>()
    };
    // First the layouts, and every window to its workspace: a layout only takes effect on
    // Hyprland's next round.
    let mut say = String::new();
    let mut layouts = vec![];
    for s in &spaces {
        let n = rooms[&s.name[..]];
        if !s.own.is_empty() {
            say += &format!("watari_layout(\"{n}\", \"{}\"); ", hypr_own(&s.own));
            layouts.push((n, hypr_own(&s.own)));
        }
        for w in s.wins.iter().filter(|w| now.id(w.who).is_some()) {
            if pad(s, w) {
                say += &format!(
                    "go(d.window.move({{ workspace = \"special:{}\", window = at(\"{}\"), follow = false }})); ",
                    w.app,
                    id(w)
                );
                continue;
            }
            let Some(is) = wins.iter().find(|x| Some(&x.id[..]) == now.id(w.who)) else { continue };
            if is.full && !w.full {
                say += &format!(
                    "go(d.window.fullscreen({{ action = \"unset\", mode = \"fullscreen\", window = at(\"{}\") }})); ",
                    id(w)
                );
            }
            let floats = w.float.is_some() && !w.full;
            if is.floats != floats {
                say += &format!(
                    "go(d.window.float({{ action = \"{}\", window = at(\"{}\") }})); ",
                    if floats { "enable" } else { "disable" },
                    id(w)
                );
            }
            if is.ws != n - 1 {
                say += &format!("to(\"{}\", {n}); ", id(w));
            }
        }
    }
    // A scratchpad opens like any other window, and is then put out of sight.
    for w in &now.want.pads {
        if wins.iter().any(|x| x.ws != PAD && Some(&x.id[..]) == now.id(w.who)) {
            say += &format!(
                "go(d.window.move({{ workspace = {}, window = at(\"{}\"), follow = false }})); ",
                lua(&format!("special:{}", w.app)),
                id(w)
            );
        }
    }
    if !say.is_empty() {
        tell(say)?;
    }
    let until = Instant::now() + patience(300);
    let settled = |all: &Value| {
        layouts
            .iter()
            .all(|(n, l)| list(all).iter().find(|s| s["id"] == json!(n)).is_none_or(|s| s["tiledLayout"] == *l))
    };
    while !settled(&wm.hypr(env, "workspaces")?) && Instant::now() < until {
        thread::sleep(Duration::from_millis(5));
    }
    let mut say = "local act = hl.get_active_window(); ".to_string();
    for s in &spaces {
        let n = rooms[&s.name[..]];
        // A workspace with no particular screen stays on the one it is on.
        let is_on = desk["ws"][n - 1]["screen"].as_u64().map(|i| i as usize);
        let screen = shows(&s.name)
            .or(s.screen)
            .filter(|i| *i < monitors.len())
            .or(is_on)
            .or(Some(0))
            .filter(|i| *i < monitors.len());
        let (mut over, tiled) = (here(s, true), here(s, false));
        say += &hypr_tiles(s, &tiled.iter().collect::<Vec<_>>(), n, now, &wins);
        if own_name(&s.name) && over.len() + tiled.len() > 0 {
            say += &format!("go(d.workspace.rename({{ workspace = {n}, name = {} }})); ", lua(&s.name));
        }
        if let Some(m) = screen.filter(|_| monitors.len() > 1 && over.len() + tiled.len() > 0) {
            say += &format!("go(d.workspace.move({{ workspace = {n}, monitor = {} }})); ", lua(&monitors[m].2));
        }
        over.sort_by_key(|w| w.over);
        for w in &over {
            say += &format!("go(d.window.alter_zorder({{ mode = \"top\", window = at(\"{}\") }})); ", id(w));
            let (at, size) = dots(&w.float.unwrap(), screens.get(screen.unwrap_or(0)).copied().unwrap_or([0.0; 4]));
            say += &format!(
                "go(d.window.resize({{ window = at(\"{0}\"), x = {1}, y = {2}, relative = false }})); \
                    go(d.window.move({{ window = at(\"{0}\"), x = {3}, y = {4}, relative = false }})); ",
                id(w),
                (size[0] - 2.0 * BORDER).round(),
                (size[1] - 2.0 * BORDER).round(),
                (at[0] + BORDER).round(),
                (at[1] + BORDER).round()
            );
        }
        for w in tiled.iter().filter(|w| w.full) {
            say += &format!(
                "go(d.window.fullscreen({{ action = \"set\", mode = \"fullscreen\", window = at(\"{}\") }})); ",
                id(w)
            );
        }
    }
    let mut last = spaces.clone();
    last.sort_by_key(|s| (shows(&s.name).is_some(), shows(&s.name) == Some(used)));
    // The window you were in had the keyboard when this began. If another one has it by now, you chose it.
    let front = shown.get(used).and_then(|name| now.fronts.get(name));
    let had = front.filter(|f| wins.iter().any(|w| w.focus && w.id == **f)).map(|f| address(f));
    if let Some(f) = &had {
        say += &format!("if act and act.address ~= \"{f}\" then look(act.address) else ");
    }
    for f in last.iter().filter_map(|s| now.fronts.get(&s.name)) {
        say += &format!("look(\"{}\"); ", address(f));
    }
    let mut order: Vec<(usize, &String)> = shown.iter().enumerate().collect();
    order.sort_by_key(|(i, _)| *i == used);
    for (i, name) in order {
        let taken: Vec<usize> = rooms.values().copied().collect();
        let n = *rooms.entry(name).or_insert_with(|| hypr_room(&desk, name, &taken) + 1);
        if let Some(m) = monitors.get(i).filter(|_| monitors.len() > 1) {
            say += &format!("go(d.focus({{ monitor = {} }})); ", lua(&m.2));
        }
        say += &format!("go(d.focus({{ workspace = {n} }})); ");
        // An empty workspace exists only from now on. Without its name another would take its number.
        if own_name(name) {
            say += &format!("go(d.workspace.rename({{ workspace = {n}, name = {} }})); ", lua(name));
        }
    }
    if had.is_some() {
        say += "end";
    }
    tell(say)
}
/// Any text as a Lua string.
fn lua(text: &str) -> String {
    let all: String = text
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b == b' ' || b == b'-' {
                (b as char).to_string()
            } else {
                format!("\\{b:03}")
            }
        })
        .collect();
    format!("\"{all}\"")
}
/// Hyprland's names for its layouts; the desk uses those xmonad gives them.
fn hypr_own(name: &str) -> &str {
    match name {
        "Tall" => "master",
        "BSP" => "dwindle",
        "Tabs" => "monocle",
        "Scroll" => "scrolling",
        _ => "master",
    }
}
/// The tiles of one workspace in their order. Hyprland cannot be told which of two windows comes
/// first: a new one goes last, or halves the focused one. So all of them go out of sight and
/// come back one by one. So does any other tile, after them: one that has just opened here and belongs elsewhere
/// may have the focus, and by that Hyprland chooses the main window.
fn hypr_tiles(s: &Space, tiled: &[&Was], n: usize, now: &Now, wins: &[Win]) -> String {
    let id = |who: u64| address(now.id(who).unwrap_or(""));
    let tiles = groups(tiled);
    if tiled.len() < 2 {
        return String::new();
    }
    // Tabs are put together where nothing is beside them, and then move as one.
    let mut say = String::new();
    // Groups that are right already: toggled again, Hyprland would take them apart.
    let mut there: Vec<&[String]> = vec![];
    for w in wins.iter().filter(|w| !w.tabs.is_empty() && tiled.iter().any(|t| now.id(t.who) == Some(&w.id[..]))) {
        if !there.iter().any(|g| g.contains(&w.id)) {
            there.push(&w.tabs);
        }
    }
    let is_so = |g: &[String], t: &[u64]| {
        g.len() == t.len() && t.iter().all(|w| now.id(*w).is_some_and(|id| g.iter().any(|x| x == id)))
    };
    // A window was added or is gone: take the group apart, to be made again.
    for g in there.iter().filter(|g| !tiles.iter().any(|t| is_so(g, t))) {
        say += &format!("go(d.group.toggle({{ window = at(\"{}\") }})); ", address(&g[0]));
    }
    for t in &tiles {
        let make = t.len() > 1 && !there.iter().any(|g| is_so(g, t));
        say += &format!(
            "to(\"{}\", \"special:{}\"); ",
            id(t[0]),
            if make { format!("tabs{}", t[0]) } else { "order".into() }
        );
        if make {
            say += &format!("go(d.group.toggle({{ window = at(\"{}\") }})); ", id(t[0]));
            for w in &t[1..] {
                // The new window becomes the main one there, with the tabs on its right.
                say += &format!(
                    "to(\"{0}\", \"special:tabs{1}\"); look(\"{0}\"); go(d.window.move({{ window = at(\"{0}\"), \
                        into_group = \"r\" }})); ",
                    id(*w),
                    t[0]
                );
            }
        }
    }
    say += &format!("local others = aside({n}); ");
    // How the tiles divide the workspace, if the place of each is known.
    let known: Option<Vec<(usize, [f64; 4])>> = tiles
        .iter()
        .enumerate()
        .map(|(i, t)| Some((i, tiled.iter().find(|w| w.who == t[0])?.tile?.map(|p| p.0 as f64 / p.1.max(1) as f64))))
        .collect();
    let cut = known.filter(|k| k.len() > 1).and_then(|k| cuts(&k));
    let one = |i: usize| id(tiles[i][0]);
    match cut {
        Some(cut) if s.own == "BSP" => {
            fn go(cut: &Cut, n: usize, one: &dyn Fn(usize) -> String, say: &mut String) {
                if let Cut::Two { beside, at, first, then } = cut {
                    // One halves the other, and then the split is moved to where it was: 1 is the middle.
                    *say += &format!(
                        "look(\"{0}\"); go(d.layout(\"preselect {1}\")); to(\"{2}\", {n}); look(\"{2}\"); \
                            go(d.layout(\"splitratio {3:+.4}\")); ",
                        one(first.first()),
                        if *beside { "r" } else { "d" },
                        one(then.first()),
                        (at * 2.0).clamp(0.1, 1.9) - 1.0
                    );
                    go(first, n, one, say);
                    go(then, n, one, say);
                }
            }
            say += &format!("to(\"{}\", {n}); ", one(cut.first()));
            go(&cut, n, &one, &mut say);
        }
        cut => {
            // The last to come becomes the main window, but of two it is the first. If there are several, the others
            // come first and are made main windows afterwards.
            let (mains, share) = match &cut {
                Some(Cut::Two { beside: true, at, first, .. }) if s.own == "Tall" => (first.count(), Some(*at)),
                _ => (1, None),
            };
            let mut order: Vec<usize> = (0..mains - 1).chain(mains..tiles.len()).chain([mains - 1]).collect();
            if order.len() == 2 {
                order.sort();
            }
            say.extend(order.iter().map(|i| format!("to(\"{}\", {n}); ", one(*i))));
            if let Some(at) = share {
                say += &format!("look(\"{}\"); ", one(0));
                say += &"go(d.layout(\"addmaster\")); ".repeat(mains - 1);
                say += &format!("go(d.layout(\"mfact exact {at:.4}\")); ");
            }
        }
    }
    // Behind the last one, which is no main window: so it does not become one either.
    say + &format!("back(others, \"{}\", {n}); ", one(tiles.len() - 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hyprlands_tiles_come_back_one_by_one() {
        let mut s = Space {
            name: "one".into(),
            own: "Tall".into(),
            wins: (1..=4).map(|who| Was { who, ..Was::default() }).collect(),
            ..Space::default()
        };
        let ids: HashMap<u64, String> = (1..=4).map(|w| (w, format!("0x{w}"))).collect();
        let fronts = HashMap::new();
        let kept = Kept::default();
        let now = Now {
            want: &kept,
            ids: &ids,
            only: None,
            fronts: &fronts,
            view: None,
            first: true,
            whole: true,
            filled: &Mutex::default(),
        };
        let came = |s: &Space| {
            hypr_tiles(s, &s.wins.iter().collect::<Vec<_>>(), 1, &now, &[])
                .split("; ")
                .filter(|x| x.starts_with("to(") && x.ends_with(", 1)") || x.contains("layout"))
                .map(|x| x.replace("to(\"0x", "").replace("\", 1)", ""))
                .collect::<Vec<_>>()
        };
        assert_eq!(came(&s), ["2", "3", "4", "1"], "the main window last");
        let two = Space { wins: s.wins[..2].to_vec(), ..s.clone() };
        assert_eq!(came(&two), ["1", "2"], "of two, the first is the main window");
        let all = hypr_tiles(&s, &s.wins.iter().collect::<Vec<_>>(), 1, &now, &[]);
        let at = |x: &str| all.find(x).unwrap();
        assert!(
            at("special:order") < at("aside(1)")
                && at("aside(1)") < at("to(\"0x2\", 1)")
                && at("to(\"0x1\", 1)") < at("back(others, \"0x4\", 1)"),
            "whatever else is there leaves before they come, and comes back after them: {all}"
        );
        // Two main windows, one above the other, seven tenths wide, and two beside them.
        let at = |x: i64, y: i64, w: i64, h: i64| Some([(x, 100), (y, 100), (w, 100), (h, 100)]);
        for (w, t) in
            s.wins.iter_mut().zip([at(0, 0, 70, 50), at(0, 50, 70, 50), at(70, 0, 30, 50), at(70, 50, 30, 50)])
        {
            w.tile = t;
        }
        assert_eq!(
            came(&s),
            ["1", "3", "4", "2", "go(d.layout(\"addmaster\"))", "go(d.layout(\"mfact exact 0.7000\"))"]
        );
        s.own = "BSP".into();
        assert_eq!(
            came(&s),
            [
                "1",
                "go(d.layout(\"preselect r\"))",
                "3",
                "go(d.layout(\"splitratio +0.4000\"))",
                "go(d.layout(\"preselect d\"))",
                "2",
                "go(d.layout(\"splitratio +0.0000\"))",
                "go(d.layout(\"preselect d\"))",
                "4",
                "go(d.layout(\"splitratio +0.0000\"))"
            ]
        );
        assert_eq!(lua("a\"b\\ é"), "\"a\\034b\\092 \\195\\169\"", "nothing gets out of a text");
    }
    #[test]
    fn hyprlands_tabs_stay_together() {
        let s = Space {
            name: "one".into(),
            own: "Tall".into(),
            wins: (1..=3)
                .map(|who| Was { who, with: if who < 3 { 1 } else { 0 }, tabs: who < 3, ..Was::default() })
                .collect(),
            ..Space::default()
        };
        let ids: HashMap<u64, String> = (1..=3).map(|w| (w, format!("0x{w}"))).collect();
        let (fronts, kept) = (HashMap::new(), Kept::default());
        let now = Now {
            want: &kept,
            ids: &ids,
            only: None,
            fronts: &fronts,
            view: None,
            first: true,
            whole: true,
            filled: &Mutex::default(),
        };
        let has = |tabs: &[&str]| -> Vec<Win> {
            tabs.iter()
                .map(|id| Win {
                    id: id.to_string(),
                    tabs: tabs.iter().map(|t| t.to_string()).collect(),
                    ..Win::default()
                })
                .collect()
        };
        let toggled = |wins: &[Win]| {
            hypr_tiles(&s, &s.wins.iter().collect::<Vec<_>>(), 1, &now, wins).matches("group.toggle").count()
        };
        assert_eq!(
            (toggled(&[]), toggled(&has(&["0x2", "0x1"])), toggled(&has(&["0x1", "0x2", "0x3"]))),
            (1, 0, 2),
            "made, left alone, taken apart and made"
        );
    }
    #[test]
    fn hyprlands_rooms_are_each_for_one() {
        let ws = |name: &str, wins: Value| json!({"name": name, "wins": wins});
        let empty = || json!([]);
        let d = json!({
            "ws": [
                ws("one", empty()), ws("two", empty()), ws("three", empty()), ws("four", empty()),
                ws("five", empty()), ws("6", empty()), ws("mail", json!([{"id": "0x1"}]))
            ]
        });
        assert_eq!(
            (hypr_room(&d, "two", &[]), hypr_room(&d, "mail", &[]), hypr_room(&d, "web", &[]), hypr_room(&d, "6", &[])),
            (1, 6, 5, 5)
        );
        assert_eq!(
            (hypr_room(&d, "6", &[6]), hypr_room(&d, "web", &[6, 8])),
            (7, 8),
            "a number that was given away is not given again"
        );
    }
}
