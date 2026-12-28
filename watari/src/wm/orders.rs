//! Orders for one window at a time: float it, fill the screen, give it a size or a place.

use super::*;
use serde_json::{Value, json};
use std::io;

/// Orders for one window at a time. Only examples/stand.rs uses them: a crossing sends all of its
/// orders at once (put.rs), and deep focus has its own.
#[allow(dead_code)]
impl Wm {
    /// Float it, or tile it. xmonad gets everything at once, through Custom.MyCrossing.
    pub fn float(self, env: &Env, w: &Win, on: bool) -> io::Result<()> {
        match self {
            Xmonad => Err(by_itself()),
            _ if w.floats == on => Ok(()),
            Niri => self.action(
                env,
                if on { "MoveWindowToFloating" } else { "MoveWindowToTiling" },
                json!({"id": number(&w.id)}),
            ),
            Hyprland => self.dispatch(
                env,
                &format!(
                    "hl.dsp.window.float({{ action = \"{}\", window = \"address:{}\" }})",
                    if on { "enable" } else { "disable" },
                    address(&w.id)
                ),
            ),
        }
    }
    /// Fullscreen, or back.
    pub fn fill(self, env: &Env, w: &Win, on: bool) -> io::Result<()> {
        match self {
            Xmonad => Err(by_itself()),
            _ if w.full == on => Ok(()),
            // niri can only toggle it.
            Niri => self.action(env, "FullscreenWindow", json!({"id": number(&w.id)})),
            Hyprland => self.dispatch(
                env,
                &format!(
                    "hl.dsp.window.fullscreen({{ action = \"{}\", mode = \"fullscreen\", window = \"address:{}\" }})",
                    if on { "set" } else { "unset" },
                    address(&w.id)
                ),
            ),
        }
    }
    /// Give it this size, its border included. A tile changes its column or its neighbours too.
    pub fn resize(self, env: &Env, w: &Win, [wide, high]: [f64; 2]) -> io::Result<()> {
        match self {
            Xmonad => Err(by_itself()),
            Niri => {
                let l = &self.niri_window(env, &w.id)?["layout"];
                for (k, what, to) in [(0, "SetWindowWidth", wide), (1, "SetWindowHeight", high)] {
                    let (tile, own) =
                        (l["tile_size"][k].as_f64().unwrap_or(0.0), l["window_size"][k].as_f64().unwrap_or(0.0));
                    if (tile - to).abs() > 0.5 {
                        self.action(
                            env,
                            what,
                            json!({
                                "id": number(&w.id),
                                "change": {"SetFixed": (to - (tile - own)).round().max(1.0) as i64}
                            }),
                        )?;
                    }
                }
                Ok(())
            }
            Hyprland => self.dispatch(
                env,
                &format!(
                    "hl.dsp.window.resize({{ x = {}, y = {}, relative = false, window = \"address:{}\" }})",
                    (wide - 2.0 * BORDER).round(),
                    (high - 2.0 * BORDER).round(),
                    address(&w.id)
                ),
            ),
        }
    }
    /// Move a floating window there, counted as in `Win::at`.
    pub fn move_to(self, env: &Env, w: &Win, [x, y]: [f64; 2]) -> io::Result<()> {
        match self {
            Xmonad => Err(by_itself()),
            Niri => {
                // niri takes a position from where the panels end, but reports it from the edge of
                // the screen. So move it by the difference.
                let desk = self.desk(env)?;
                let is = windows(&desk)
                    .into_iter()
                    .find(|o| o.id == w.id)
                    .and_then(|o| o.at)
                    .ok_or_else(|| io::Error::other("niri has no such floating window"))?;
                self.action(
                    env,
                    "MoveFloatingWindow",
                    json!({"id": number(&w.id), "x": {"AdjustFixed": x - is[0]}, "y": {"AdjustFixed": y - is[1]}}),
                )
            }
            Hyprland => self.dispatch(
                env,
                &format!(
                    "hl.dsp.window.move({{ x = {}, y = {}, relative = false, window = \"address:{}\" }})",
                    (x + BORDER).round(),
                    (y + BORDER).round(),
                    address(&w.id)
                ),
            ),
        }
    }
    fn niri_window(self, env: &Env, id: &str) -> io::Result<Value> {
        let all = self.niri(env, json!("Windows"))?["Windows"].take();
        all.as_array()
            .and_then(|a| a.iter().find(|w| w["id"].to_string() == id))
            .cloned()
            .ok_or_else(|| io::Error::other("niri has no such window"))
    }
}

#[allow(dead_code)]
fn by_itself() -> io::Error {
    io::Error::other("xmonad takes these orders only through Custom.MyCrossing")
}
