//! Asks each desktop how its windows are arranged, in its own terms, and arranges them that way
//! again. Where each of them belongs is worked out in places.rs.
//! In this file is what is the same for all three; how each is told is in put/.

mod hypr;
mod niri;
mod xmonad;

use crate::places::*;
use crate::session::log;
use crate::util::*;
use crate::wm::*;
use hypr::*;
pub use niri::strip_there;
use niri::*;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::{fs, io};
use xmonad::*;

/// The desktop's own ids for its windows, and our number for each.
pub type Ids = HashMap<String, u64>;

fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
fn text(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}
/// The screens, from left to right: position and size.
fn screens(desk: &Value) -> Vec<[f64; 4]> {
    list(&desk["screens"]).iter().map(|s| ["x", "y", "w", "h"].map(|k| s[k].as_f64().unwrap_or(0.0))).collect()
}
/// A place as fractions of the screen it is on; `dots` turns that back into pixels, perhaps of another screen.
fn spot(at: [f64; 2], size: [f64; 2], screen: [f64; 4]) -> Option<Spot> {
    let part = |a: f64, of: f64| ((a * 64.0).round() as i64, (of * 64.0).round() as i64);
    (screen[2] > 0.0 && screen[3] > 0.0 && size[0] > 0.0 && size[1] > 0.0).then(|| {
        [
            part(at[0] - screen[0], screen[2]),
            part(at[1] - screen[1], screen[3]),
            part(size[0], screen[2]),
            part(size[1], screen[3]),
        ]
    })
}
fn dots(s: &Spot, screen: [f64; 4]) -> ([f64; 2], [f64; 2]) {
    let part = |p: Part, of: f64| p.0 as f64 / p.1.max(1) as f64 * of;
    (
        [screen[0] + part(s[0], screen[2]), screen[1] + part(s[1], screen[3])],
        [part(s[2], screen[2]), part(s[3], screen[3])],
    )
}

pub fn look(wm: Wm, env: &Env, desk: &Value, ids: &Ids) -> Kept {
    let mut kept = stands(desk, ids);
    match wm {
        // This adds what only xmonad knows. Without it the rest is still right.
        Xmonad => match xmonad_hears(env, "_CROSSING_SAY") {
            Ok(said) => xmonad_adds(&mut kept, desk, &said, ids),
            Err(e) => log(&format!("xmonad's layouts will not come back: {e}")),
        },
        // niri does not tell how far the row is scrolled. The picture shows it (still.rs).
        Niri => {
            let seen: Value = serde_json::from_str(&fs::read_to_string(own().join("last.json")).unwrap_or_default())
                .unwrap_or_default();
            for (name, screen) in kept.shown.clone().iter().zip(screens(desk)) {
                if let Some(s) = kept.spaces.iter_mut().find(|s| s.name == *name) {
                    s.strip = strip(&s.wins, screen, &seen);
                }
            }
        }
        // From left to right and from top to bottom: the order its layouts have.
        Hyprland => {
            kept.by_place = true;
            for s in &mut kept.spaces {
                s.wins.sort_by(|a, b| {
                    let at = |w: &Was| w.tile.map_or([1e9, 0.0], |t| [t[0].0 as f64, t[1].0 as f64]);
                    at(a).partial_cmp(&at(b)).unwrap_or(std::cmp::Ordering::Equal)
                });
            }
        }
    }
    kept
}

/// What all three report in the same form.
pub fn stands(desk: &Value, ids: &Ids) -> Kept {
    let screens = screens(desk);
    let was = |w: &Win| -> Option<Was> {
        let screen = screens.get(w.screen.unwrap_or(0)).copied().unwrap_or([0.0; 4]);
        let place = w.size.and_then(|size| spot(w.at.unwrap_or([screen[0], screen[1]]), size, screen));
        Some(Was {
            who: *ids.get(&w.id)?,
            app: w.app.clone(),
            title: w.title.clone(),
            float: place.filter(|_| w.floats),
            over: w.over,
            used: w.used,
            full: w.full,
            away: w.away,
            with: w.tabs.first().and_then(|t| ids.get(t)).copied().or(w.column.map(|c| c.0 as u64)).unwrap_or(0),
            tabs: !w.tabs.is_empty(),
            tile: place.filter(|_| !w.floats && !w.full),
        })
    };
    let wins = windows(desk);
    let names: Vec<String> = list(&desk["ws"]).iter().map(|s| text(&s["name"])).collect();
    let spaces = names
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let here = || wins.iter().filter(move |w| w.ws == i);
            Space {
                name: name.clone(),
                front: here().find(|w| w.front).and_then(|w| ids.get(&w.id)).copied(),
                wins: here().filter_map(was).collect(),
                own: text(&desk["ws"][i]["layout"]),
                strip: None,
                screen: desk["ws"][i]["screen"].as_u64().map(|n| n as usize),
            }
        })
        .collect();
    let shown = list(&desk["screens"])
        .iter()
        .map(|s| names.get(s["ws"].as_u64().unwrap_or(0) as usize).cloned().unwrap_or_default())
        .collect();
    Kept {
        spaces,
        pads: pads(desk).iter().filter_map(was).collect(),
        away: vec![],
        shown,
        used: desk["focus"].as_u64().unwrap_or(0) as usize,
        more: vec![],
        by_place: false,
    }
}
/// The first column that is fully visible, if the row starts with it on the left; else the last one.
fn strip(wins: &[Was], [sx, _, sw, _]: [f64; 4], seen: &Value) -> Option<(u64, bool)> {
    let mut left: Vec<&Value> = list(&seen["windows"]).iter().collect();
    let mut at = vec![];
    for w in wins.iter().filter(|w| w.float.is_none()) {
        let i = left.iter().position(|v| v["app"] == w.app.as_str() && v["title"] == w.title.as_str())?;
        let v = left.remove(i);
        at.push((w.who, v["x"].as_f64()?, v["x"].as_f64()? + v["w"].as_f64()?));
    }
    let whole = |a: &&(u64, f64, f64)| a.1 >= sx - 2.0 && a.2 <= sx + sw + 2.0;
    // Everything is visible: nothing to scroll.
    if at.iter().all(|a| whole(&a)) {
        return None;
    }
    let (first, last) = (at.iter().find(whole)?, at.iter().rev().find(whole)?);
    // The 50 allow for the island, which may stand on the left.
    Some(if first.1 - sx < sx + sw - last.2 + 50.0 { (first.0, false) } else { (last.0, true) })
}

/// What is to be arranged now.
pub struct Now<'a> {
    pub want: &'a Kept,
    /// The windows that are there, by our number.
    pub ids: &'a HashMap<u64, String>,
    /// Only these workspaces; None means all of them.
    pub only: Option<&'a [String]>,
    /// The window in front on each, where it is known.
    pub fronts: &'a HashMap<String, String>,
    /// The workspace on each screen, and which screen has the keyboard.
    pub view: Option<(Vec<String>, usize)>,
    /// Nobody is working there yet, so the row may be scrolled as well.
    pub first: bool,
    /// Everything that was expected has appeared.
    pub whole: bool,
    /// The windows niri was told to make fullscreen. It can only toggle that, and does not report it
    /// before the window has drawn itself that large.
    pub filled: &'a Mutex<HashSet<String>>,
}
impl Now<'_> {
    fn spaces(&self) -> Vec<&Space> {
        self.want.spaces.iter().filter(|s| self.only.is_none_or(|o| o.contains(&s.name))).collect()
    }
    fn id(&self, who: u64) -> Option<&str> {
        self.ids.get(&who).map(String::as_str)
    }
    /// An empty workspace is not needed, unless you gave it a name and it is to be visible.
    fn needs_room(&self, s: &Space) -> bool {
        let seen = || own_name(&s.name) && self.view.as_ref().is_some_and(|(shown, _)| shown.contains(&s.name));
        NAMES.contains(&s.name.as_str()) || s.wins.iter().any(|w| self.id(w.who).is_some()) || seen()
    }
}

/// Named by you: none of the five, and no number.
fn own_name(name: &str) -> bool {
    !name.is_empty() && !NAMES.contains(&name) && name.parse::<usize>().is_err()
}

/// On niri this takes many steps. If you go to another window meanwhile, that one stays in front and is returned.
pub fn put(wm: Wm, env: &Env, now: &Now) -> io::Result<Option<String>> {
    match wm {
        Xmonad => {
            write_own(&runtime().join("xmonad/_PUT"), &xmonad_wish(now, &wm.desk(env)?))?;
            xmonad_hears(env, "_CROSSING_PUT").map(|_| None)
        }
        Niri => niri_put(env, now),
        Hyprland => hypr_put(env, now).map(|_| None),
    }
}

/// Send each to its workspace, before it is known what else goes there. xmonad gets everything at once.
pub fn bring_over(wm: Wm, env: &Env, all: &[(String, String)]) -> io::Result<()> {
    if wm == Niri {
        for (name, _) in all {
            niri_room(env, name)?;
        }
    }
    let desk = wm.desk(env)?;
    let wins = windows(&desk);
    let mut orders = Orders { env, all: vec![] };
    let spaces = if wm == Niri { wm.niri(env, json!("Workspaces"))?["Workspaces"].take() } else { Value::Null };
    for (name, id) in all {
        let at = list(&desk["ws"])
            .iter()
            .position(|s| s["name"] == name.as_str())
            .or_else(|| (wm == Hyprland).then(|| hypr_room(&desk, name, &[])));
        let Some(ws) = at.filter(|ws| wins.iter().any(|w| w.id == *id && w.ws != *ws)) else { continue };
        match list(&spaces).iter().find(|s| s["name"] == name.as_str()) {
            Some(s) => orders.add(
                "MoveWindowToWorkspace",
                json!({"window_id": number(id), "reference": {"Id": s["id"]}, "focus": false}),
            ),
            None => wm.send(env, id, ws)?,
        }
    }
    orders.give()
}

/// While windows come back, those of these programs open without the keyboard: whoever types goes on in
/// the window they were in. None: all as ever.
pub fn quiet(wm: Wm, env: &Env, apps: &[&str]) -> io::Result<()> {
    let mut names: Vec<String> = apps.iter().map(|a| plain(a)).collect();
    names.sort();
    names.dedup();
    match wm {
        Xmonad => {
            let names = if names.is_empty() { "-".into() } else { names.join(" ") };
            wm.ask(env, &format!("command _CROSSING_QUIET {names}")).map(drop)
        }
        Niri => niri_quiet(env, &names),
        Hyprland => {
            let names = if names.is_empty() { String::new() } else { format!("({})", names.join("|")) };
            let said = wm.ask(env, &format!("eval if watari_quiet then watari_quiet(\"{names}\") end"))?;
            if said == "ok" { Ok(()) } else { Err(io::Error::other(said)) }
        }
    }
}
/// The next window of this program opens on that workspace of Hyprland's, out of sight. None: where you are.
pub fn heads(env: &Env, app: &str, space: Option<&str>) -> io::Result<()> {
    let room = match space {
        Some(name) => (hypr_room(&Hyprland.desk(env)?, name, &[]) + 1).to_string(),
        None => String::new(),
    };
    let said =
        Hyprland.ask(env, &format!("eval if watari_heads then watari_heads(\"{}\", \"{room}\") end", plain(app)))?;
    if said == "ok" { Ok(()) } else { Err(io::Error::other(said)) }
}
/// The name of a program as a pattern, and as one word: anything but letters, digits, - and _ is a dot.
/// Custom.MyCrossing does the same.
fn plain(app: &str) -> String {
    app.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '.' }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_workspace_with_a_name_is_seen_again() {
        let (kept, ids, fronts) = (Kept::default(), HashMap::new(), HashMap::new());
        let now = Now {
            want: &kept,
            ids: &ids,
            only: None,
            fronts: &fronts,
            view: Some((vec!["mail".into(), "6".into()], 0)),
            first: true,
            whole: true,
            filled: &Mutex::default(),
        };
        let needs = |name: &str| now.needs_room(&Space { name: name.into(), ..Space::default() });
        assert_eq!(["mail", "6", "web", "two"].map(needs), [true, false, false, true]);
    }
    #[test]
    fn a_place_on_a_screen_of_another_size() {
        let s = spot([1700.0, 100.0], [800.0, 500.0], [1600.0, 0.0, 1600.0, 1000.0]).unwrap();
        assert_eq!(dots(&s, [1600.0, 0.0, 1600.0, 1000.0]), ([1700.0, 100.0], [800.0, 500.0]));
        assert_eq!(dots(&s, [0.0, 0.0, 800.0, 500.0]), ([50.0, 50.0], [400.0, 250.0]));
        assert_eq!(spot([0.0; 2], [0.0; 2], [0.0; 4]), None);
    }
    #[test]
    fn where_niris_row_stood() {
        let wins: Vec<Was> =
            (1..=4).map(|who| Was { who, app: "a".into(), title: who.to_string(), ..Was::default() }).collect();
        let seen = |x0: i64| {
            let one = |n: i64| json!({"app": "a", "title": n.to_string(), "x": x0 + (n - 1) * 700, "w": 690});
            json!({"windows": (1..=4).rev().map(one).collect::<Vec<_>>()})
        };
        let at = |x0| strip(&wins, [0.0, 0.0, 1500.0, 900.0], &seen(x0));
        assert_eq!(
            (at(10), at(-690), at(-620), at(-1300)),
            (Some((1, false)), Some((2, false)), Some((3, true)), Some((4, true)))
        );
        assert_eq!(strip(&wins[..2], [0.0, 0.0, 1500.0, 900.0], &seen(10)), None, "all of it is there");
        assert_eq!(strip(&wins, [0.0, 0.0, 1500.0, 900.0], &json!({})), None);
    }
}
