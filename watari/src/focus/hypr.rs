//! Deep focus on Hyprland. A maximised window there does nearly all of it: it has the workspace
//! to itself, the others fade out and keep their places, floating ones too, and dialogs of the
//! window open above it. We only add a workspace rule that makes the outer gaps as wide as the
//! margins around the window.
//!
//! So there is little to undo: the rule and the maximising. A few lines of Lua do it inside
//! Hyprland (`LUA`), so that no step in between is seen, and so that a window that gets the
//! focus takes the place of the last one at once. If Watari dies in the middle, Hyprland's own
//! key for a maximised window (Super+F) shows all the others.

use super::{Rect, middle};
use crate::wm::{Env, Hyprland as HYPRLAND};
use serde_json::{Value, json};
use std::io;

/// One workspace in deep focus.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Deep {
    pub ws: u64,
    pub name: String,
    pub screen: Rect,
    /// What bars keep free on each side: left, top, right, bottom.
    pub free: [f64; 4],
    pub front: Option<String>,
    /// The window in front at the start, and how it was: 0 ordinary, 1 maximised, 2 fullscreen.
    pub was: Option<(String, u64)>,
    /// The last known place of the window in front, as Hyprland reports it.
    pub seen: Rect,
}

impl Deep {
    pub fn to_json(&self) -> Value {
        json!({"ws": self.ws, "name": self.name, "screen": self.screen, "free": self.free, "front": self.front, "was": self.was.as_ref().map(|w| json!([w.0, w.1])), "seen": self.seen})
    }
    pub fn from_json(v: &Value) -> Option<Deep> {
        let four = |v: &Value| [0, 1, 2, 3].map(|i| v[i].as_f64().unwrap_or(0.0));
        Some(Deep {
            ws: v["ws"].as_u64()?,
            name: v["name"].as_str()?.into(),
            screen: four(&v["screen"]),
            free: four(&v["free"]),
            front: v["front"].as_str().map(String::from),
            was: v["was"][0].as_str().map(String::from).zip(v["was"][1].as_u64()),
            seen: four(&v["seen"]),
        })
    }
    /// The outer gaps that leave only the middle: left, top, right, bottom.
    fn gaps(&self, size: u8) -> [i64; 4] {
        let ([sx, sy, sw, sh], [x, y, w, h], [l, t, r, b]) = (self.screen, middle(size, self.screen), self.free);
        [x - sx - l, y - sy - t, sx + sw - x - w - r, sy + sh - y - h - b].map(|n| n.round() as i64)
    }
}

/// The part that runs inside Hyprland. `rooms` holds the rule of each workspace in deep focus. A
/// rule cannot be changed, so the old one is switched off and a new one made. `float_gaps` is for
/// floating windows: maximised, they do not follow `gaps_out`. When another window gets the focus,
/// Hyprland ends the maximised one. If the workspace then has none, the new window is maximised;
/// otherwise the new window is a dialog above it. `client = -1` keeps the program from learning
/// that it is maximised, or it would draw square corners.
const LUA: &str = r#"
if not watari_deep then
  local deep = { rooms = {} }
  function deep.mode(w, mode)
    hl.dispatch(hl.dsp.window.fullscreen_state({ internal = mode, client = -1, action = "set", window = "address:" .. w.address }))
  end
  function deep.room(name, gaps)
    if deep.rooms[name] then deep.rooms[name]:set_enabled(false) end
    deep.rooms[name] = gaps and hl.workspace_rule({ workspace = name, gaps_out = gaps, float_gaps = gaps }) or nil
  end
  function deep.forward(w)
    local pid = w.pid
    deep.mode(w, 1)
    for _, o in ipairs(hl.get_workspace_windows(w.workspace.name)) do
      if o.floating and o.pid == pid and o.address ~= w.address then
        hl.dispatch(hl.dsp.window.alter_zorder({ mode = "top", window = "address:" .. o.address }))
      end
    end
  end
  hl.on("window.active", function(w)
    if w and w.workspace and deep.rooms[w.workspace.name] and not w.workspace.has_fullscreen then deep.mode(w, 1) end
  end)
  watari_deep = deep
end
"#;

pub struct Hypr<'a> {
    pub env: &'a Env,
}

/// Text as a Lua string.
fn lua(text: &str) -> String {
    let safe: String = text.chars().filter(|c| !c.is_control()).collect();
    format!("\"{}\"", safe.replace('\\', "\\\\").replace('"', "\\\""))
}
/// The entries of an answer that is a list.
fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}
fn stands(c: &Value) -> Rect {
    let n = |v: &Value| v.as_f64().unwrap_or(0.0);
    [n(&c["at"][0]), n(&c["at"][1]), n(&c["size"][0]), n(&c["size"][1])]
}

impl Hypr<'_> {
    fn ask(&self, what: &str) -> io::Result<Value> {
        HYPRLAND.hypr(self.env, what)
    }
    /// Runs Lua in Hyprland. `LUA` goes first each time: reloading the settings clears its state.
    fn eval(&self, what: &str) -> io::Result<()> {
        let said = HYPRLAND.ask(self.env, &format!("eval {} {what}", LUA.replace('\n', " ")))?;
        if said == "ok" { Ok(()) } else { Err(io::Error::other(said)) }
    }
    /// The workspace in front.
    pub fn used(&self) -> io::Result<u64> {
        self.ask("activeworkspace")?["id"].as_u64().ok_or_else(|| io::Error::other("no workspace is in front"))
    }
    /// The screen of a workspace, and what bars keep free of it.
    fn screen(all: &Value, ws: &Value) -> io::Result<(Rect, [f64; 4])> {
        let m = list(all)
            .find(|m| m["name"] == ws["monitor"])
            .ok_or_else(|| io::Error::other("the workspace is on no screen"))?;
        let n = |v: &Value| v.as_f64().unwrap_or(0.0);
        // Hyprland rounds the scale to two digits: 1.67 is 200/120. At 4K that is four pixels off.
        let scale = m["scale"].as_f64().map(|s| (s * 120.0).round() / 120.0).filter(|s| *s > 0.0).unwrap_or(1.0);
        let (mut w, mut h) = (n(&m["width"]), n(&m["height"]));
        if m["transform"].as_i64().unwrap_or(0) % 2 == 1 {
            (w, h) = (h, w);
        }
        Ok((
            [n(&m["x"]), n(&m["y"]), (w / scale).round(), (h / scale).round()],
            [0, 1, 2, 3].map(|i| n(&m["reserved"][i])),
        ))
    }
    fn room(d: &Deep, size: u8) -> String {
        let [l, t, r, b] = d.gaps(size);
        format!("watari_deep.room({}, {{ left = {l}, top = {t}, right = {r}, bottom = {b} }})", lua(&d.name))
    }

    pub fn enter(&self, all: &mut Vec<Deep>, size: u8) -> io::Result<()> {
        let ws = self.ask("activeworkspace")?;
        let of = ws["id"].as_u64().ok_or_else(|| io::Error::other("no workspace is in front"))?;
        if all.iter().any(|d| d.ws == of) {
            return Ok(());
        }
        let (screen, free) = Self::screen(&self.ask("monitors")?, &ws)?;
        let used = self.ask("activewindow")?;
        let front = used["address"].as_str().filter(|_| used["workspace"]["id"] == of).map(String::from);
        let was = front.clone().zip(used["fullscreen"].as_u64());
        let d = Deep {
            ws: of,
            name: ws["name"].as_str().unwrap_or_default().into(),
            screen,
            free,
            front,
            was,
            seen: Rect::default(),
        };
        let forward = d
            .front
            .as_ref()
            .map_or(String::new(), |f| format!("watari_deep.forward(hl.get_window({}))", lua(&format!("address:{f}"))));
        // On record first: if the bridge dies right after this, the next one has to know of the rule.
        all.push(d.clone());
        let noted = super::remember(self.env, &super::All { niri: vec![], hypr: all.clone() });
        if let Err(e) = noted.and_then(|()| self.eval(&format!("{} {forward}", Self::room(&d, size)))) {
            let _ = self.eval(&format!("watari_deep.room({})", lua(&d.name)));
            all.pop();
            return Err(e);
        }
        Ok(())
    }
    pub fn leave(&self, all: &mut Vec<Deep>, ws: u64) -> io::Result<()> {
        let Some(i) = all.iter().position(|d| d.ws == ws) else { return Ok(()) };
        let d = all.remove(i);
        let front = list(&self.ask("clients")?)
            .find(|c| c["workspace"]["id"] == ws && c["fullscreen"] == 1)
            .and_then(|c| c["address"].as_str())
            .map(String::from);
        let back = front.map_or(String::new(), |front| {
            let was = d.was.as_ref().filter(|w| w.0 == front).map_or(0, |w| w.1);
            format!("watari_deep.mode({{ address = {} }}, {was})", lua(&front))
        });
        self.eval(&format!("watari_deep.room({}) {back}", lua(&d.name)))
    }
    pub fn again(&self, all: &[Deep], size: u8) -> io::Result<()> {
        all.iter().try_for_each(|d| self.eval(&Self::room(d, size)))
    }

    /// Something has changed on the desktop. The Lua part takes care of the window in front. This
    /// handles changed screens and bars, and settings that were reloaded.
    pub fn follow(&self, all: &mut Vec<Deep>, size: u8) -> io::Result<bool> {
        let before = all.clone();
        let (spaces, screens, clients) = (self.ask("workspaces")?, self.ask("monitors")?, self.ask("clients")?);
        for mut d in before.clone() {
            // Hyprland removed the empty workspace. A new one with this number is an ordinary one.
            let Some(ws) = list(&spaces).find(|w| w["id"] == d.ws) else {
                self.leave(all, d.ws)?;
                continue;
            };
            // A window that was sent to another workspace is still maximised there: end that.
            let sent = list(&clients).find(|c| {
                d.front.as_ref().is_some_and(|f| c["address"] == **f)
                    && c["workspace"]["id"] != d.ws
                    && c["fullscreen"] == 1
            });
            if let Some(address) =
                sent.filter(|c| !all.iter().any(|o| c["workspace"]["id"] == o.ws)).and_then(|c| c["address"].as_str())
            {
                self.eval(&format!("watari_deep.mode({{ address = {} }}, 0)", lua(address)))?;
            }
            let front = list(&clients).find(|c| c["workspace"]["id"] == d.ws && c["fullscreen"] == 1);
            let whole = list(&clients).any(|c| c["workspace"]["id"] == d.ws && c["fullscreen"].as_u64() > Some(1));
            if front.is_none()
                && !whole
                && d.front
                    .as_ref()
                    .is_some_and(|f| list(&clients).any(|c| c["address"] == **f && c["workspace"]["id"] == d.ws))
            {
                // Somebody pressed the key for a maximised window: that ends deep focus.
                self.leave(all, d.ws)?;
                continue;
            }
            d.front = front.and_then(|c| c["address"].as_str()).map(String::from).or(d.front.filter(|_| whole));
            let now = Self::screen(&screens, ws)?;
            let other = now != (d.screen, d.free);
            (d.screen, d.free) = now;
            let (at, goal) = (front.map_or(d.seen, stands), middle(size, d.screen));
            // 5 pixels for the border.
            let off = front.is_some() && (0..4).any(|i| (at[i] - goal[i]).abs() > 5.0);
            let room = Self::room(&d, size);
            if other || off && at != d.seen {
                self.eval(&room)?;
            } else {
                // Reloaded settings drop the rule. On an empty workspace no window shows that, so
                // ask every time.
                self.eval(&format!("if not watari_deep.rooms[{}] then {room} end", lua(&d.name)))?;
            }
            d.seen = at;
            if let Some(there) = all.iter_mut().find(|o| o.ws == d.ws) {
                *there = d;
            }
        }
        Ok(*all != before)
    }
}

/// For the island: each workspace in deep focus, its window in front, and where that is.
pub fn told(all: &[Deep], size: u8) -> Vec<(u64, Option<String>, Rect)> {
    all.iter().map(|d| (d.ws, d.front.clone(), middle(size, d.screen))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_room_is_the_middle() {
        let d = Deep { screen: [1920.0, 0.0, 1600.0, 1000.0], free: [0.0, 46.0, 0.0, 0.0], ..Deep::default() };
        assert_eq!(d.gaps(80), [160, 54, 160, 100]);
        assert_eq!(d.gaps(100), [0, -46, 0, 0]);
    }
    #[test]
    fn remembers_everything() {
        let d = Deep {
            ws: 2,
            name: "2".into(),
            screen: [0.0, 0.0, 8.0, 5.0],
            free: [1.0, 2.0, 3.0, 4.0],
            front: Some("0xab".into()),
            was: Some(("0xab".into(), 2)),
            seen: [9.0; 4],
        };
        assert_eq!(Deep::from_json(&d.to_json()), Some(d));
        assert_eq!(Deep::from_json(&json!({})), None);
    }
    #[test]
    fn what_a_question_is_answered_with() {
        for v in [json!(null), json!({}), json!([{}])] {
            assert!(Hypr::screen(&v, &json!({"monitor": "DP-1"})).is_err());
        }
        let turned = json!([{"name": "DP-1", "x": 100, "y": 0, "width": 3840, "height": 2160, "scale": 1.5, "transform": 3, "reserved": [0, 46, 0, 0]}]);
        assert_eq!(
            Hypr::screen(&turned, &json!({"monitor": "DP-1"})).unwrap(),
            ([100.0, 0.0, 1440.0, 2560.0], [0.0, 46.0, 0.0, 0.0])
        );
    }
    #[test]
    fn a_scale_of_two_digits() {
        let one = |scale: f64| json!([{"name": "DP-1", "x": 0, "y": 0, "width": 3840, "height": 2160, "scale": scale, "transform": 0, "reserved": [0, 0, 0, 0]}]);
        for scale in [1.67, 1.666667] {
            assert_eq!(Hypr::screen(&one(scale), &json!({"monitor": "DP-1"})).unwrap().0, [0.0, 0.0, 2304.0, 1296.0]);
        }
    }
    #[test]
    fn nothing_gets_into_lua() {
        assert_eq!(lua("a\" }) os.exit() --\\\n"), "\"a\\\" }) os.exit() --\\\\\"");
    }
}
