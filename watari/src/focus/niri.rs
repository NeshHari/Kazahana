//! Deep focus on niri. No window leaves the strip. The workspace gets its own layout (deep.kdl,
//! which config.kdl includes before its workspaces): the focused column is always centred, and
//! the gaps are so wide that its neighbours are beyond both edges of the screen. They keep their
//! order, niri's own keys still reach them whether Watari runs or not, and columns of half a
//! screen, as most are, are not even resized.
//!
//! Little has to be put back, and niri reports most of it. The window in the middle gets its
//! width and height again; whether the width was a share of the screen or a number of pixels
//! shows in how it takes the new layout (`Width`). Windows that share its column become tabs
//! meanwhile, and floating ones move into the strip. niri neither reports nor sets how far the
//! strip is scrolled: `Niri::strip` measures it with invisible windows (probe.rs), and
//! `Niri::undo` leaves room for the column only where it was.
//!
//! All of this happens behind niri's own still picture of the screen, which then fades
//! (DoScreenTransition), so no window is seen flying past.

use super::probe::{self, Probe};
use super::{Rect, middle};
use crate::util::{config, patience, write};
use crate::wm::{Env, Niri as NIRI};
use serde_json::{Value, json};
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;
use std::{fs, thread, time::Duration};

/// How long niri's picture of the screen stays before it fades, in ms. If the last change took
/// longer (`TOOK`), it stays that long, up to a second.
const HOLD: u64 = 160;
static TOOK: AtomicU64 = AtomicU64::new(0);
/// How far a shadow reaches beyond its window: the neighbours' shadows have to be out of sight too.
const SHADOW: f64 = 60.0;
/// A program may be a little smaller than it was asked to be: a terminal draws whole rows only.
const LETTER: f64 = 24.0;
/// The gap in config.kdl, for when it cannot be measured.
const GAP: f64 = 10.0;

pub fn file() -> PathBuf {
    config().join("niri/deep.kdl")
}

/// The width of a column: a share of the free area, or a number of logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Width {
    Share(f64),
    Dots(f64),
}
impl Width {
    /// niri only reports pixels. With another free area and gap (`then` and `now`), a share changes
    /// its width and a number of pixels does not. Half a screen keeps its width by design, and is
    /// taken for a share, which it nearly always is. People choose whole hundredths or thirds as
    /// shares, so the result is rounded to those.
    fn of(before: f64, after: f64, then: (f64, f64), now: (f64, f64)) -> Width {
        let share = (before + then.1) / (then.0 - then.1).max(1.0);
        if (share * (now.0 - now.1) - now.1 - after).abs() > 1.6 {
            return Width::Dots(before);
        }
        let hundred = (share * 100.0).round() / 100.0;
        let third = (share * 3.0).round() / 3.0;
        Width::Share([hundred, third].into_iter().find(|s| (s - share).abs() * then.0 < 1.0).unwrap_or(share))
    }
}

/// A window that was changed to be alone in the middle, and how it was before.
#[derive(Clone, Debug, PartialEq)]
pub struct Touched {
    pub id: u64,
    pub width: Width,
    /// maximize-column was on. `width` is the one it has without that.
    pub wide: bool,
    /// Its height, if the user had set one.
    pub high: Option<f64>,
    /// It is the only window in its column. If not, the column shows tabs now, and `tabs` says
    /// that it did not before.
    pub alone: bool,
    pub tabs: bool,
    /// It was the strip's focused tile while a floating window was in front: it was not changed.
    pub aside: bool,
}

/// One workspace in deep focus.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Deep {
    pub ws: u64,
    pub name: String,
    /// We gave it this name: niri can only give a layout to a workspace with a name.
    pub named: bool,
    /// What bars keep free on each side: left, top, right, bottom.
    pub free: [f64; 4],
    pub gap: f64,
    pub screen: Rect,
    /// The screen's corner among all screens, and the size of one physical pixel in logical ones.
    pub from: (f64, f64),
    pub dot: f64,
    pub front: Option<u64>,
    /// The size of the window in front once it had settled.
    pub seen: (f64, f64),
    /// The focused window of the strip, and where its left edge was on the screen.
    pub first: Option<u64>,
    pub at: Option<f64>,
    pub touched: Vec<Touched>,
    /// The width and the height each tile had.
    pub widths: Vec<(u64, f64)>,
    pub heights: Vec<(u64, f64)>,
    /// The windows that floated, the topmost last.
    pub floating: Vec<u64>,
    /// The window that was fullscreen or maximised to the edges, and the action that ends it.
    pub whole: Option<(u64, String)>,
    /// All windows in columns that show tabs only because of us: the one it was done for may close.
    pub tabbed: Vec<u64>,
    /// On the way in or out. This is only ever read if the bridge died right there.
    pub half: bool,
}

impl Deep {
    pub fn to_json(&self) -> Value {
        json!({"ws": self.ws, "name": self.name, "named": self.named, "free": self.free, "gap": self.gap, "screen": self.screen, "from": [self.from.0, self.from.1], "dot": self.dot, "front": self.front,
            "seen": [self.seen.0, self.seen.1], "first": self.first, "at": self.at, "floating": self.floating, "whole": self.whole.as_ref().map(|w| json!([w.0, w.1])),
            "widths": self.widths, "heights": self.heights, "tabbed": self.tabbed, "half": self.half,
            "touched": self.touched.iter().map(|t| {
                let (share, dots) = match t.width { Width::Share(n) => (Some(n), None), Width::Dots(n) => (None, Some(n)) };
                json!({"id": t.id, "share": share, "dots": dots, "wide": t.wide, "high": t.high, "alone": t.alone, "tabs": t.tabs, "aside": t.aside})
            }).collect::<Vec<_>>()})
    }
    pub fn from_json(v: &Value) -> Option<Deep> {
        let n = |v: &Value| v.as_f64().unwrap_or(0.0);
        let four = |v: &Value| [0, 1, 2, 3].map(|i| n(&v[i]));
        let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
        Some(Deep {
            ws: v["ws"].as_u64()?,
            name: v["name"].as_str()?.into(),
            named: v["named"] == true,
            free: four(&v["free"]),
            gap: n(&v["gap"]),
            screen: four(&v["screen"]),
            from: (n(&v["from"][0]), n(&v["from"][1])),
            dot: n(&v["dot"]),
            front: v["front"].as_u64(),
            seen: (n(&v["seen"][0]), n(&v["seen"][1])),
            first: v["first"].as_u64(),
            at: v["at"].as_f64(),
            widths: list(&v["widths"]).iter().filter_map(|w| w[0].as_u64().zip(w[1].as_f64())).collect(),
            heights: list(&v["heights"]).iter().filter_map(|w| w[0].as_u64().zip(w[1].as_f64())).collect(),
            touched: list(&v["touched"])
                .iter()
                .filter_map(|t| {
                    let width = t["share"].as_f64().map(Width::Share).or(t["dots"].as_f64().map(Width::Dots))?;
                    Some(Touched {
                        id: t["id"].as_u64()?,
                        width,
                        wide: t["wide"] == true,
                        high: t["high"].as_f64(),
                        alone: t["alone"] == true,
                        tabs: t["tabs"] == true,
                        aside: t["aside"] == true,
                    })
                })
                .collect(),
            floating: list(&v["floating"]).iter().filter_map(Value::as_u64).collect(),
            whole: v["whole"][0].as_u64().zip(v["whole"][1].as_str().map(String::from)),
            tabbed: list(&v["tabbed"]).iter().filter_map(Value::as_u64).collect(),
            half: v["half"] == true,
        })
    }
    /// Without deep focus: the width of the free area, and the gap.
    fn usual(&self) -> (f64, f64) {
        (self.screen[2] - self.free[0] - self.free[2], self.gap)
    }
    /// In deep focus: the width of the free area at which a column of half a screen keeps its width,
    /// and the gap that puts the neighbours beyond the edge. The focused column is in the middle.
    fn wide(&self, size: u8) -> (f64, f64) {
        let (gap, half) =
            ((middle(size, self.screen)[0] + SHADOW).ceil(), (self.usual().0 - self.gap) / 2.0 - self.gap);
        (2.0 * (half + gap) + gap, gap)
    }
    /// How wide a maximised column is, in deep focus and without it.
    fn full(&self, size: u8) -> (f64, f64) {
        let (now, then) = (self.wide(size), self.usual());
        (now.0 - 2.0 * now.1, then.0 - 2.0 * then.1)
    }
    /// How high a column of one window is: as usual, and at least the middle. If several windows
    /// share the column in the middle, niri would forget their heights if we set the height of
    /// one, so the free area itself is then as high as the middle.
    fn high(&self, size: u8) -> f64 {
        let (middle, usual) =
            (middle(size, self.screen)[3], self.screen[3] - self.free[1] - self.free[3] - 2.0 * self.gap);
        if self.touched.iter().any(|t| !t.alone && !t.aside) { middle } else { middle.max(usual) }
    }
    /// The struts that make the free area so large, as left, top, right, bottom.
    fn struts(&self, size: u8) -> [f64; 4] {
        let ([_, _, sw, sh], [l, t, r, b]) = (self.screen, self.free);
        let ((wide, gap), top) = (self.wide(size), middle(size, self.screen)[1]);
        let side = (sw - wide) / 2.0;
        [side - l, top - gap - t, side - r, sh - top - self.high(size) - gap - b]
    }
}

/// No animations while windows are moved: a strip that is still scrolling would be measured
/// halfway.
const STILL: &str = "animations {\n    off\n}\n";

/// The layout of one workspace in deep.kdl; with a gap, that of deep focus. niri rounds struts up
/// to whole physical pixels, so 0.002 is taken off.
fn block(name: &str, gap: Option<f64>, struts: [f64; 4], dot: f64) -> String {
    let name = name.replace('\\', "\\\\").replace('"', "\\\"");
    let deep = gap.map_or(String::new(), |g| format!("        gaps {g}\n        center-focused-column \"always\"\n        tab-indicator {{\n            off\n        }}\n"));
    let [l, t, r, b] = struts.map(|n| format!("{:.3}", (n / dot).round() * dot - 0.002));
    format!(
        "workspace \"{name}\" {{\n    layout {{\n{deep}        struts {{\n            left {l}\n            top {t}\n            right {r}\n            bottom {b}\n        }}\n    }}\n}}\n"
    )
}

/// The columns of a workspace: the number of each and its windows, from the top.
fn columns(wins: &[Value]) -> Vec<(u64, Vec<&Value>)> {
    let mut all: Vec<&Value> = wins.iter().filter(|w| place(w).is_some()).collect();
    all.sort_by_key(|w| place(w));
    let mut columns: Vec<(u64, Vec<&Value>)> = vec![];
    for w in all {
        let c = place(w).unwrap_or_default().0;
        match columns.last_mut().filter(|l| l.0 == c) {
            Some(l) => l.1.push(w),
            None => columns.push((c, vec![w])),
        }
    }
    columns
}
fn place(w: &Value) -> Option<(u64, u64)> {
    let at = &w["layout"]["pos_in_scrolling_layout"];
    at[0].as_u64().zip(at[1].as_u64())
}
fn size(w: &Value) -> (f64, f64) {
    let s = &w["layout"]["tile_size"];
    (s[0].as_f64().unwrap_or(0.0), s[1].as_f64().unwrap_or(0.0))
}
fn id(w: &Value) -> u64 {
    w["id"].as_u64().unwrap_or(0)
}
/// niri does not say whether a column shows its windows as tabs. If their heights add up to more
/// than the free height, they cannot be stacked.
fn tabs(tiles: &[&Value], room: f64) -> bool {
    tiles.len() > 1 && tiles.iter().map(|w| size(w).1).sum::<f64>() > room + 1.0
}
/// Without a border and nearly as large as the screen: maximised or fullscreen.
fn whole(w: &Value, screen: Rect) -> bool {
    let (at, (wide, high)) = (&w["layout"]["window_offset_in_tile"], size(w));
    at[0].as_f64() == Some(0.0)
        && at[1].as_f64() == Some(0.0)
        && wide >= screen[2] - SHADOW
        && high >= screen[3] - SHADOW
}

/// A screen's size, its corner, and the size of a physical pixel. "logical" is rounded to whole
/// numbers, which at a scale of 1.5 would put the strip off by a pixel, so the mode is used.
fn large(output: &Value) -> Option<(Rect, (f64, f64), f64)> {
    let (l, n) = (&output["logical"], |v: &Value| v.as_f64());
    let (mut wide, mut high) = (n(&l["width"])?, n(&l["height"])?);
    let mode = output["current_mode"].as_u64().map_or(&Value::Null, |i| &output["modes"][i as usize]);
    if let (Some(w), Some(h), Some(scale)) =
        (n(&mode["width"]), n(&mode["height"]), n(&l["scale"]).filter(|s| *s > 0.0))
    {
        (wide, high) = if l["transform"].as_str().is_some_and(|t| t.ends_with("90") || t.ends_with("270")) {
            (h / scale, w / scale)
        } else {
            (w / scale, h / scale)
        };
    }
    Some(([0.0, 0.0, wide, high], (n(&l["x"])?, n(&l["y"])?), 1.0 / n(&l["scale"]).filter(|s| *s > 0.0).unwrap_or(1.0)))
}

pub struct Niri<'a> {
    pub env: &'a Env,
}

impl Niri<'_> {
    fn act(&self, name: &str, with: Value) -> io::Result<()> {
        NIRI.action(self.env, name, with)
    }
    fn all(&self, what: &str) -> io::Result<Vec<Value>> {
        Ok(NIRI.niri(self.env, json!(what))?[what].as_array().cloned().unwrap_or_default())
    }
    fn on(&self, ws: u64) -> io::Result<Vec<Value>> {
        Ok(self.all("Windows")?.into_iter().filter(|w| w["workspace_id"] == ws).collect())
    }
    fn window(&self, of: u64) -> io::Result<Option<Value>> {
        Ok(self.all("Windows")?.into_iter().find(|w| id(w) == of))
    }
    fn screen(&self, name: &Value) -> io::Result<(Rect, (f64, f64), f64)> {
        let outputs = NIRI.niri(self.env, json!("Outputs"))?;
        large(&outputs["Outputs"][name.as_str().unwrap_or("")])
            .ok_or_else(|| io::Error::other("the workspace is on no screen"))
    }
    /// The workspace in front.
    pub fn used(&self) -> io::Result<u64> {
        self.all("Workspaces")?
            .iter()
            .find(|w| w["is_focused"] == true)
            .map(id)
            .ok_or_else(|| io::Error::other("no workspace is in front"))
    }
    fn hold(&self) -> io::Result<()> {
        let took = TOOK.load(Relaxed) * 11 / 10;
        self.act("DoScreenTransition", json!({"delay_ms": took.min(1000).max(patience(HOLD).as_millis() as u64)}))
    }
    fn focus(&self, of: u64) -> io::Result<()> {
        self.act("FocusWindow", json!({"id": of}))
    }

    /// Records what is done so far. If the bridge dies here, `follow` of the next one undoes it.
    fn note(&self, all: &[Deep], d: &Deep) -> io::Result<()> {
        let mut them = all.to_vec();
        them.retain(|o| o.ws != d.ws);
        them.push(Deep { half: true, ..d.clone() });
        super::remember(self.env, &super::All { niri: them, hypr: vec![] })
    }
    /// Removes a layout that no record belongs to, such as after a power cut.
    pub fn clean(&self) -> io::Result<()> {
        self.layouts("")
    }

    /// Waits until `so` holds for the window, at most 300 ms: time for a program to redraw. Returns
    /// the window as it is then.
    fn until(&self, of: u64, so: impl Fn(&Value) -> bool) -> io::Result<Option<Value>> {
        let until = Instant::now() + patience(300);
        loop {
            let Some(w) = self.window(of)? else { return Ok(None) };
            if so(&w) || Instant::now() > until {
                return Ok(Some(w));
            }
            thread::sleep(Duration::from_millis(3));
        }
    }

    /// Writes deep.kdl and waits until niri has loaded it. niri answers the request before that, so
    /// this listens for the event.
    fn layouts(&self, text: &str) -> io::Result<()> {
        let path = file();
        if fs::read_to_string(&path).unwrap_or_default() == text {
            return Ok(());
        }
        let socket = NIRI.events(self.env).ok_or_else(|| io::Error::other("niri is not there"))?;
        let mut stream = UnixStream::connect(socket)?;
        stream.set_read_timeout(Some(patience(1500)))?;
        stream.write_all(b"\"EventStream\"\n")?;
        let mut lines = BufReader::new(stream).lines();
        // A new listener is first told about the last load.
        let mut read = || -> io::Result<bool> {
            loop {
                let line = lines.next().ok_or(io::ErrorKind::UnexpectedEof)??;
                let v: Value = serde_json::from_str(&line).unwrap_or_default();
                if let Some(said) = v.get("ConfigLoaded") {
                    return Ok(said["failed"] != true);
                }
            }
        };
        read()?;
        let tell = |text: &str| -> io::Result<()> {
            if text.is_empty() {
                fs::remove_file(&path)?
            } else {
                write(&path, text)?
            }
            self.act("LoadConfigFile", json!({}))
        };
        tell(text)?;
        if read()? {
            return Ok(());
        }
        // Do not leave our mistake in the file: niri would start without our keys the next time.
        let _ = fs::remove_file(&path);
        let _ = self.act("LoadConfigFile", json!({}));
        Err(io::Error::other("niri rejected the layout for deep focus. \"niri validate\" says why"))
    }

    /// Opens a measuring window on the focused workspace.
    fn probe(&self, app: &str, after: u64) -> io::Result<(Probe, Value)> {
        let probe = probe::open(self.env, app)?;
        let until = Instant::now() + patience(1000);
        let me = std::process::id();
        loop {
            if let Some(w) =
                self.all("Windows")?.into_iter().find(|w| w["app_id"] == app && w["pid"] == me && id(w) > after)
            {
                return Ok((probe, w));
            }
            if Instant::now() > until {
                return Err(io::ErrorKind::TimedOut.into());
            }
            thread::sleep(Duration::from_millis(2));
        }
    }
    fn stands(&self, of: u64) -> io::Result<(f64, f64)> {
        let w = self.window(of)?.ok_or_else(|| io::Error::other("the measuring window is gone"))?;
        let at = &w["layout"]["tile_pos_in_workspace_view"];
        at[0]
            .as_f64()
            .zip(at[1].as_f64())
            .ok_or_else(|| io::Error::other("niri does not say where the measuring window is"))
    }
    /// The area that bars leave free, as left, top, right, bottom on the screen. A floating window
    /// is placed relative to that area, whatever the struts are. Moved as far as it can go, one
    /// physical pixel of it (`dot`) stays inside.
    fn area(&self, probe: u64, dot: f64) -> io::Result<[f64; 4]> {
        let to = |n: f64| {
            self.act("MoveFloatingWindow", json!({"id": probe, "x": {"SetFixed": n}, "y": {"SetFixed": n}}))
                .and_then(|()| self.stands(probe))
        };
        let ((l, t), (r, b)) = (to(0.0)?, to(1e5)?);
        Ok([l, t, r + dot, b + dot])
    }

    /// The left edge of the strip's focused column, the usual gap, and the free area. A measuring
    /// window opens to the right of that column without moving it. Made to float, niri puts it 50
    /// further right and then reports its place. A second one, one gap further, gives the width of
    /// the gaps, which people may set in own.kdl.
    fn strip(&self, ws: u64, dot: f64) -> io::Result<(Option<f64>, f64, [f64; 4])> {
        if columns(&self.on(ws)?).len() < 2 {
            // A single column needs no measuring: niri puts it back by itself.
            let (_probe, w) = self.probe(probe::ABOVE, 0)?;
            return Ok((None, GAP, self.area(id(&w), dot)?));
        }
        let (_one, one) = self.probe(probe::BESIDE, 0)?;
        let (_other, other) = self.probe(probe::BESIDE, id(&one))?;
        let wins = self.on(ws)?;
        let mut both: Vec<&Value> = wins.iter().filter(|w| id(w) == id(&one) || id(w) == id(&other)).collect();
        both.sort_by_key(|w| place(w));
        let [near, far] = both[..] else { return Err(io::Error::other("the measuring window is gone")) };
        let of = place(near).ok_or_else(|| io::Error::other("the measuring window is not beside the tiles"))?.0;
        let wide = columns(&wins)
            .iter()
            .find(|c| c.0 + 1 == of)
            .map_or(0.0, |c| c.1.iter().map(|w| size(w).0).fold(0.0, f64::max));
        let float =
            |w: &Value| self.act("MoveWindowToFloating", json!({"id": id(w)})).and_then(|()| self.stands(id(w)));
        // The far one first, because its leaving does not move the near one.
        let ((far, _), (x, _)) = (float(far)?, float(near)?);
        let area = self.area(id(near), dot)?;
        let edge = area[2] - 1.5;
        let gap = if far < edge { far - x - size(near).0 } else { GAP };
        if x < edge {
            return Ok((Some(x - 50.0 - gap - wide), gap, area));
        }
        // Too near the edge, so niri held the window back. One inside the column itself has the
        // column's left edge. It is one pixel high, so the others hardly shrink.
        let (_third, third) = self.probe(probe::BESIDE, id(&one).max(id(&other)))?;
        self.act("ConsumeWindowIntoColumn", json!({}))?;
        Ok((Some(float(&third)?.0 - 50.0), gap, area))
    }

    /// deep.kdl for all workspaces, with `d` as it is now.
    fn text_with(all: &[Deep], d: &Deep, size: u8) -> String {
        let mut them = all.to_vec();
        them.retain(|o| o.ws != d.ws);
        them.push(d.clone());
        Self::text(&them, size, None)
    }
    /// deep.kdl for these workspaces. `other` replaces the text of one of them.
    fn text(all: &[Deep], size: u8, other: Option<(u64, String)>) -> String {
        let one = |d: &Deep| {
            if let Some((_, text)) = other.as_ref().filter(|o| o.0 == d.ws) {
                return text.clone();
            }
            block(&d.name, Some(d.wide(size).1), d.struts(size), d.dot)
        };
        all.iter().map(one).collect()
    }

    /// Sets the size of a tile. niri takes the size of the window, which is without the border.
    fn sized(&self, w: &Value, wide: Option<f64>, high: Option<f64>) -> io::Result<()> {
        let at = &w["layout"]["window_offset_in_tile"];
        for (what, n, border) in [("SetWindowWidth", wide, &at[0]), ("SetWindowHeight", high, &at[1])] {
            if let Some(n) = n {
                self.act(what, json!({"id": id(w), "change": {"SetFixed": (n - 2.0 * border.as_f64().unwrap_or(0.0)).round() as i64}}))?;
            }
        }
        Ok(())
    }

    /// Turns maximize-column off if it is on, and returns whether it was. niri does not say: a
    /// column may also be `full` by its own width, and then this puts it back.
    fn unmaximise(&self, of: u64, full: f64) -> io::Result<bool> {
        let all = |w: &Value| (size(w).0 - full).abs() < 1.5;
        if !self.window(of)?.is_some_and(|w| all(&w)) {
            return Ok(false);
        }
        self.act("MaximizeColumn", json!({}))?;
        if self.until(of, |w| !all(w))?.is_some_and(|w| !all(&w)) {
            return Ok(true);
        }
        self.act("MaximizeColumn", json!({})).map(|()| false)
    }
    /// The width a window had, read from how it took the new layout. A window that opened during
    /// deep focus never had another width, so its present one is taken for its share.
    fn had(&self, d: &Deep, w: &Value, size_: u8) -> io::Result<Width> {
        let (of, room) = (id(w), d.wide(size_));
        let Some(before) = d.widths.iter().find(|w| w.0 == of).map(|w| w.1) else {
            return Ok(Width::of(size(w).0, size(w).0, room, room));
        };
        let read = |w: &Value| Width::of(before, size(w).0, d.usual(), room);
        Ok(self.until(of, |w| read(w) != Width::Dots(before))?.map_or(Width::Dots(before), |w| read(&w)))
    }

    /// Gives the window in front the size of the middle, and records what it had. It has to have the
    /// focus, and the layout has to be loaded.
    fn forward(&self, d: &mut Deep, others: &[Deep], size_: u8, still: &str, wide_: bool) -> io::Result<()> {
        let Some(front) = d.front else { return Ok(()) };
        let [_, _, wide, high] = middle(size_, d.screen);
        if d.touched.iter().all(|t| t.id != front || t.aside) {
            let maximised = self.unmaximise(front, d.full(size_).0)? || wide_;
            let wins = self.on(d.ws)?;
            let Some(w) = wins.iter().find(|w| id(w) == front) else { return Ok(()) };
            let mates = columns(&wins).into_iter().find(|c| c.1.iter().any(|m| id(m) == front)).map_or(vec![], |c| c.1);
            let (full, had) = (d.high(size_), size(w).1);
            let aside = d.touched.iter().find(|t| t.id == front).cloned();
            let ours = d.tabbed.contains(&front);
            d.touched.retain(|t| t.id != front);
            let mut t = Touched {
                id: front,
                width: aside.as_ref().map_or_else(|| self.had(d, w, size_), |t| Ok(t.width))?,
                wide: maximised || aside.is_some_and(|t| t.wide),
                high: None,
                alone: mates.len() < 2,
                tabs: ours || mates.len() > 1 && !tabs(&mates, full),
                aside: false,
            };
            if t.tabs {
                for m in &mates {
                    if !d.tabbed.contains(&id(m)) {
                        d.tabbed.push(id(m));
                    }
                }
                self.act("SetColumnDisplay", json!({"display": "Tabbed"}))?;
            }
            if t.alone {
                t.high = Some(had).filter(|h| *h < full - LETTER);
            } else {
                d.touched.push(t.clone());
                self.layouts(&(still.to_string() + &Self::text_with(others, d, size_)))?;
                d.touched.pop();
                // It is as high as the middle now, unless the user had set another height.
                let near = |w: &Value| (size(w).1 - high).abs() < LETTER;
                if self.until(front, near)?.is_some_and(|w| !near(&w)) {
                    self.act("ResetWindowHeight", json!({"id": front}))?;
                    t.high = Some(d.heights.iter().find(|h| h.0 == front).map_or(had, |h| h.1));
                }
            }
            d.touched.push(t);
        }
        let alone = d.touched.iter().any(|t| t.id == front && t.alone);
        if let Some(w) = self.window(front)? {
            self.sized(&w, Some(wide), alone.then_some(high))?;
        }
        Ok(())
    }
    /// Undoes `forward`. `used`: the window has the focus. Tabs and maximize-column can only be
    /// changed on the focused column.
    fn back(&self, t: &Touched, used: bool) -> io::Result<()> {
        let Some(w) = self.window(t.id)? else { return Ok(()) };
        if t.tabs && used {
            self.act("SetColumnDisplay", json!({"display": "Normal"}))?;
        }
        self.width(&w, t.width)?;
        match t.high {
            Some(n) => self.sized(&w, None, Some(n))?,
            None if t.alone && !t.aside => self.act("ResetWindowHeight", json!({"id": t.id}))?,
            None => {}
        }
        if t.wide && used { self.act("MaximizeColumn", json!({})) } else { Ok(()) }
    }
    fn width(&self, w: &Value, width: Width) -> io::Result<()> {
        match width {
            // A little more, because niri rounds down.
            Width::Share(n) => {
                self.act("SetWindowWidth", json!({"id": id(w), "change": {"SetProportion": n * 100.0 + 0.0001}}))
            }
            Width::Dots(n) => self.sized(w, Some(n), None),
        }
    }

    /// Turns a fullscreen or maximised window into an ordinary tile. Which of the two it was shows
    /// in which action ends it; that one is returned.
    fn ordinary(&self, w: &Value, screen: Rect) -> io::Result<Option<String>> {
        let (of, before) = (id(w), size(w));
        let smaller = |w: &Value| size(w).0 < before.0 - 1.0 || size(w).1 < before.1 - 1.0;
        let both = if before.0 >= screen[2] && before.1 >= screen[3] {
            ["FullscreenWindow", "MaximizeWindowToEdges"]
        } else {
            ["MaximizeWindowToEdges", "FullscreenWindow"]
        };
        for how in both {
            self.act(how, json!({"id": of}))?;
            if self.until(of, smaller)?.is_some_and(|w| smaller(&w)) {
                return Ok(Some(how.into()));
            }
            self.act(how, json!({"id": of}))?;
        }
        Ok(None)
    }

    /// Gives the workspace a name if it has none, which a layout needs.
    fn name(&self, d: &mut Deep, ws: &Value) -> io::Result<()> {
        if let Some(name) = ws["name"].as_str() {
            d.name = name.into();
            return Ok(());
        }
        (d.name, d.named) = (format!("deep {}", d.ws), true);
        self.act("SetWorkspaceName", json!({"name": d.name, "workspace": {"Id": d.ws}}))
    }
    pub fn enter(&self, all: &mut Vec<Deep>, size_: u8) -> io::Result<()> {
        let spaces = self.all("Workspaces")?;
        let ws = spaces
            .iter()
            .find(|w| w["is_focused"] == true)
            .ok_or_else(|| io::Error::other("no workspace is in front"))?;
        let of = id(ws);
        if all.iter().any(|d| d.ws == of) {
            return Ok(());
        }
        let main = std::env::var_os("NIRI_CONFIG").map_or_else(|| config().join("niri/config.kdl"), PathBuf::from);
        if !fs::read_to_string(&main).unwrap_or_default().contains("\"deep.kdl\"") {
            return Err(io::Error::other(format!(
                "{} does not include \"deep.kdl\", which deep focus needs. Add this line before its workspaces: include optional=true \"deep.kdl\"",
                main.display()
            )));
        }
        let began = Instant::now();
        let (screen, from, dot) = self.screen(&ws["output"])?;
        self.hold()?;
        self.layouts(&(STILL.to_string() + &Self::text(all, size_, None)))?;
        let mut d = Deep { ws: of, screen, from, dot, front: ws["active_window_id"].as_u64(), ..Deep::default() };
        let done = self.name(&mut d, ws).and_then(|()| self.arrange(all, &mut d, size_));
        if let Err(e) = done {
            let _ = self.undo(all, &d, size_);
            return Err(e);
        }
        all.push(d);
        TOOK.store(began.elapsed().as_millis() as u64, Relaxed);
        Ok(())
    }
    fn arrange(&self, all: &[Deep], d: &mut Deep, size_: u8) -> io::Result<()> {
        self.note(all, d)?;
        let wins = self.on(d.ws)?;
        let front = d.front.and_then(|f| wins.iter().find(|w| id(w) == f)).cloned();
        if let Some(w) = front.as_ref().filter(|w| whole(w, d.screen)) {
            d.whole = self.ordinary(w, d.screen)?.map(|how| (id(w), how));
            self.note(all, d)?;
        }
        let floats = front.as_ref().is_some_and(|w| w["is_floating"] == true);
        // The strip has a focused column even while a floating window has the focus.
        if floats {
            self.act("FocusTiling", json!({}))?;
        }
        // Taken before measuring, while no measuring window is among the tiles.
        let tiles = self.on(d.ws)?;
        let tiles = || tiles.iter().filter(|w| w["is_floating"] != true);
        d.first = tiles().find(|w| w["is_focused"] == true).map(id);
        (d.widths, d.heights) =
            (tiles().map(|w| (id(w), size(w).0)).collect(), tiles().map(|w| (id(w), size(w).1)).collect());
        let (at, gap, area) = self.strip(d.ws, d.dot)?;
        (d.at, d.gap) = (at, gap);
        d.free = [area[0], area[1], d.screen[2] - area[2], d.screen[3] - area[3]];
        // Floating windows of the same program are dialogs and stay above it. The other floating
        // ones move into the strip.
        let mine = front.as_ref().map(|w| w["pid"].clone());
        let mut above: Vec<&Value> = wins
            .iter()
            .filter(|w| w["is_floating"] == true && (Some(id(w)) == d.front || Some(&w["pid"]) != mine.as_ref()))
            .collect();
        above.sort_by_key(|w| (w["focus_timestamp"]["secs"].as_u64(), w["focus_timestamp"]["nanos"].as_u64(), id(w)));
        d.floating = above.iter().map(|w| id(w)).collect();
        self.note(all, d)?;
        for w in &d.floating {
            self.act("MoveWindowToTiling", json!({"id": w}))?;
        }
        // The strip's focused column, and the window in front if that is another one: find out how
        // wide they are without maximize-column.
        let mut wide = vec![];
        for of in [d.first, d.front].into_iter().flatten() {
            if !wide.contains(&of) && d.widths.iter().any(|w| w.0 == of) {
                self.focus(of)?;
                if self.unmaximise(of, d.full(size_).1)? {
                    wide.push(of);
                    let now = self.window(of)?.map_or(0.0, |w| size(&w).0);
                    d.widths.iter_mut().filter(|w| w.0 == of).for_each(|w| w.1 = now);
                }
            }
        }
        self.layouts(&(STILL.to_string() + &Self::text_with(all, d, size_)))?;
        if let Some(w) = d.first.filter(|f| Some(*f) != d.front).map(|f| self.window(f)).transpose()?.flatten() {
            let (id, width) = (id(&w), self.had(d, &w, size_)?);
            d.touched.push(Touched {
                id,
                width,
                wide: wide.contains(&id),
                high: None,
                alone: true,
                tabs: false,
                aside: true,
            });
        }
        if let Some(front) = d.front {
            self.focus(front)?;
            self.forward(d, all, size_, STILL, wide.contains(&front))?;
        }
        self.note(all, d)?;
        self.look(d, size_)?;
        self.layouts(&Self::text_with(all, d, size_))
    }
    fn look(&self, d: &mut Deep, size_: u8) -> io::Result<()> {
        let Some(front) = d.front else { return Ok(()) };
        let [_, _, wide, high] = middle(size_, d.screen);
        let there = self.until(front, |w| (size(w).0 - wide).abs() < 1.0 && (size(w).1 - high).abs() < 1.0)?;
        d.seen = there.map_or((0.0, 0.0), |w| size(&w));
        Ok(())
    }

    /// Puts everything back. `quiet` is for a crossing, which has its own picture of the screen.
    pub fn leave(&self, all: &mut Vec<Deep>, ws: u64, size_: u8, quiet: bool) -> io::Result<()> {
        let Some(i) = all.iter().position(|d| d.ws == ws) else { return Ok(()) };
        if !quiet {
            self.hold()?;
        }
        self.layouts(&(STILL.to_string() + &Self::text(all, size_, None)))?;
        let d = all.remove(i);
        // Without the record it can still be undone, so an error does not matter.
        let _ = self.note(all, &d);
        self.undo(all, &d, size_)
    }
    fn undo(&self, others: &[Deep], d: &Deep, size_: u8) -> io::Result<()> {
        let spaces = self.all("Workspaces")?;
        let Some(ws) = spaces.iter().find(|w| w["id"] == d.ws) else {
            return self.layouts(&Self::text(others, size_, None));
        };
        // Tabs and maximize-column act on the focused window, so its workspace has to be in front.
        let before = spaces.iter().find(|w| w["is_focused"] == true).map(id).filter(|w| *w != d.ws);
        if before.is_some() {
            self.act("FocusWorkspace", json!({"reference": {"Id": d.ws}}))?;
        }
        // Halfway in or out, another window may have the focus for a moment.
        let front = if d.half { d.front } else { ws["active_window_id"].as_u64() };
        let here = |of: u64| -> io::Result<bool> { Ok(self.window(of)?.is_some_and(|w| w["workspace_id"] == d.ws)) };
        let first = d.first.filter(|f| here(*f).unwrap_or(false));
        let mine = first.and_then(|f| d.touched.iter().find(|t| t.id == f));
        let wide = |t: &Touched| d.widths.iter().find(|w| w.0 == t.id).map(|w| w.1);
        // To scroll the strip back, make the free area exactly as wide as the column, at the place
        // where the column was: niri then has to put it there. It keeps its left edge when the
        // free area is as usual again. A maximised or single column needs none of this.
        let stood = mine
            .filter(|t| !t.wide && self.on(d.ws).is_ok_and(|w| columns(&w).len() > 1))
            .and_then(|t| Some((t, d.at?, wide(t)?)));
        let mut them = others.to_vec();
        let narrow = stood.map(|(_, at, wide)| {
            them.push(d.clone());
            (
                d.ws,
                block(
                    &d.name,
                    None,
                    [at - d.gap - d.free[0], 0.0, d.screen[2] - d.free[2] - at - wide - d.gap, 0.0],
                    d.dot,
                ),
            )
        });
        self.layouts(&(STILL.to_string() + &Self::text(&them, size_, narrow)))?;
        // Columns that got their tabs for a window that has closed since.
        for (_, tiles) in columns(&self.on(d.ws)?) {
            let ours = tiles.iter().find(|w| d.tabbed.contains(&id(w)));
            if let Some(w) = ours.filter(|_| !tiles.iter().any(|w| d.touched.iter().any(|t| t.tabs && t.id == id(w)))) {
                self.focus(id(w))?;
                self.act("SetColumnDisplay", json!({"display": "Normal"}))?;
            }
        }
        for t in d.touched.iter().filter(|t| Some(t.id) != first) {
            if here(t.id)? {
                self.focus(t.id)?;
                self.back(t, true)?;
            }
        }
        if let Some(t) = mine {
            self.focus(t.id)?;
            self.back(t, true)?;
        }
        if let Some((t, _, wide)) = stood {
            if let Some(w) = self.window(t.id)? {
                self.sized(&w, Some(wide), None)?;
            }
            self.until(t.id, |w| (size(w).0 - wide).abs() < 1.0)?;
        }
        // Load the usual layout before the name goes: a workspace that loses both at once would
        // keep the layout of deep focus.
        let plain = if d.named { format!("workspace \"{}\"\n", d.name) } else { String::new() };
        self.layouts(&(STILL.to_string() + &plain + &Self::text(others, size_, None)))?;
        if let Some((t, w)) = mine.filter(|t| !t.wide).and_then(|t| Some((t, self.window(t.id).ok()??))) {
            self.width(&w, t.width)?;
        }
        for w in &d.floating {
            if here(*w)? {
                self.act("MoveWindowToFloating", json!({"id": w}))?;
            }
        }
        if let Some((of, how)) = d.whole.as_ref().filter(|w| here(w.0).unwrap_or(false)) {
            self.act(how, json!({"id": of}))?;
        }
        if let Some(front) = front.filter(|f| here(*f).unwrap_or(false)) {
            self.focus(front)?;
        }
        if d.named {
            self.act("UnsetWorkspaceName", json!({"reference": {"Id": d.ws}}))?;
        }
        if let Some(ws) = before {
            self.act("FocusWorkspace", json!({"reference": {"Id": ws}}))?;
        }
        self.layouts(&Self::text(others, size_, None))
    }
    /// Something has changed on the desktop: another window in front, one moved to another
    /// workspace, a screen changed. Returns whether there is something new to record.
    pub fn follow(&self, all: &mut Vec<Deep>, size_: u8) -> io::Result<bool> {
        let before = all.clone();
        while let Some(i) = all.iter().position(|d| d.half) {
            let d = all.remove(i);
            self.hold()?;
            self.undo(all, &d, size_)?;
        }
        let (spaces, wins) = (self.all("Workspaces")?, self.all("Windows")?);
        // niri removes an empty workspace once you leave it, but not one with a name, such as we gave.
        let empty = |d: &Deep| {
            d.named
                && spaces.iter().any(|w| w["id"] == d.ws && w["is_active"] == false && w["active_window_id"].is_null())
        };
        for d in all.iter().filter(|d| empty(d)) {
            self.act("UnsetWorkspaceName", json!({"reference": {"Id": d.ws}}))?;
        }
        all.retain(|d| !empty(d) && spaces.iter().any(|w| w["id"] == d.ws));
        let there = |of: u64| wins.iter().find(|w| id(w) == of);
        for i in 0..all.len() {
            let mut d = all[i].clone();
            let ws = spaces.iter().find(|w| w["id"] == d.ws).unwrap();
            // A window that moved to another workspace becomes an ordinary one there.
            for t in d.touched.clone() {
                let Some(w) = there(t.id) else {
                    d.touched.retain(|o| *o != t);
                    continue;
                };
                if w["workspace_id"] == d.ws {
                    continue;
                }
                d.touched.retain(|o| *o != t);
                self.back(&t, w["is_focused"] == true)?;
            }
            let mine = |of: u64| there(of).is_some_and(|w| w["workspace_id"] == d.ws);
            for w in d.floating.iter().filter(|w| there(**w).is_some() && !mine(**w)) {
                self.act("MoveWindowToFloating", json!({"id": w}))?;
            }
            d.floating.retain(|w| mine(*w));
            d.tabbed.retain(|w| mine(*w));
            d.whole = d.whole.filter(|w| mine(w.0));
            let now = self.screen(&ws["output"])?;
            if now != (d.screen, d.from, d.dot) {
                (d.screen, d.from, d.dot) = now;
                all[i] = d.clone();
                self.layouts(&Self::text(all, size_, None))?;
                self.sizes(&mut d, size_)?;
            }
            // Only the window that has the focus can be brought forward.
            let front = ws["active_window_id"].as_u64();
            let used = wins.iter().find(|w| Some(id(w)) == front).filter(|_| ws["is_focused"] == true);
            if let Some(w) = used.filter(|w| w["is_floating"] != true) {
                let [_, _, wide, high] = middle(size_, d.screen);
                if front != d.front {
                    d.front = front;
                    self.forward(&mut d, &all.clone(), size_, "", false)?;
                    self.look(&mut d, size_)?;
                } else if (size(w).0 - d.full(size_).0).abs() < 1.5 && size(w).0 > wide + 1.5 {
                    // Somebody pressed the key for a maximised window: that ends deep focus.
                    all[i] = d.clone();
                    return self.leave(all, d.ws, size_, false).map(|()| true);
                } else if d.seen != size(w) && (size(w).0 - wide).abs().max((size(w).1 - high).abs()) > 1.0 {
                    // A bar came or went, or somebody resized the window.
                    let (_probe, w) = self.probe(probe::ABOVE, 0)?;
                    let area = self.area(id(&w), d.dot)?;
                    d.free = [area[0], area[1], d.screen[2] - area[2], d.screen[3] - area[3]];
                    all[i] = d.clone();
                    self.layouts(&Self::text(all, size_, None))?;
                    self.sizes(&mut d, size_)?;
                }
            } else if front.is_none() {
                d.front = None;
            }
            all[i] = d;
        }
        if *all != before {
            self.layouts(&Self::text(all, size_, None))?;
        }
        Ok(*all != before)
    }
    /// Resizes the window in front to the middle as it is now.
    fn sizes(&self, d: &mut Deep, size_: u8) -> io::Result<()> {
        let [_, _, wide, high] = middle(size_, d.screen);
        if let Some(t) = d.touched.iter().find(|t| Some(t.id) == d.front)
            && let Some(w) = self.window(t.id)?
        {
            self.sized(&w, Some(wide), t.alone.then_some(high))?;
        }
        self.look(d, size_)
    }
    /// Applies a changed size.
    pub fn again(&self, all: &mut [Deep], size_: u8) -> io::Result<()> {
        self.layouts(&Self::text(all, size_, None))?;
        all.iter_mut().try_for_each(|d| self.sizes(d, size_))
    }
}

/// For the island: each workspace in deep focus, its window in front, and where that is.
pub fn told(all: &[Deep], size_: u8) -> Vec<(u64, Option<String>, Rect)> {
    let on_all = |d: &Deep| {
        let [x, y, w, h] = middle(size_, d.screen);
        [x + d.from.0, y + d.from.1, w, h]
    };
    all.iter().map(|d| (d.ws, d.front.map(|f| f.to_string()), on_all(d))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deep() -> Deep {
        Deep {
            ws: 3,
            name: "one".into(),
            free: [0.0, 46.0, 0.0, 0.0],
            gap: 10.0,
            screen: [0.0, 0.0, 1600.0, 1000.0],
            dot: 1.0,
            ..Deep::default()
        }
    }
    /// What niri makes of a layout: how wide a column of this share is, where the middle of the
    /// focused column is, how high a column of one window is, and its top edge.
    fn made(d: &Deep, size: u8, share: f64) -> [f64; 4] {
        let ([l, t, r, b], (_, gap), [_, _, sw, sh]) = (d.struts(size), d.wide(size), d.screen);
        let area = [d.free[0] + l, d.free[1] + t, sw - d.free[2] - r, sh - d.free[3] - b];
        let wide = area[2] - area[0];
        assert_eq!(wide, d.wide(size).0);
        [share * (wide - gap) - gap, (area[0] + area[2]) / 2.0, area[3] - area[1] - 2.0 * gap, area[1] + gap]
    }
    #[test]
    fn half_a_screen_stays_as_wide_and_all_stand_in_the_middle() {
        for size in [40, 80, 100] {
            let top = middle(size, deep().screen)[1];
            assert_eq!(
                made(&deep(), size, 0.5),
                [785.0, 800.0, if size == 100 { 1000.0 } else { 934.0 }, top],
                "{size}"
            );
            assert!(
                deep().wide(size).1 >= middle(size, deep().screen)[0] + SHADOW,
                "the next column is beyond the edge, and its shadow too"
            );
        }
        // The island at the left.
        let left = Deep { free: [46.0, 0.0, 0.0, 0.0], ..deep() };
        assert_eq!(made(&left, 80, 0.5), [762.0, 800.0, 980.0, 100.0]);
        let shared = Deep { touched: vec![touched(4)], ..deep() };
        assert_eq!(made(&shared, 80, 0.5)[2..], [800.0, 100.0], "as high as the middle");
    }
    fn touched(id: u64) -> Touched {
        Touched { id, width: Width::Share(0.5), wide: false, high: None, alone: false, tabs: true, aside: false }
    }
    #[test]
    fn a_share_or_dots() {
        let (then, now) = (deep().usual(), deep().wide(80));
        let share = |p: f64, (all, gap): (f64, f64)| (p * (all - gap) - gap).floor();
        for p in [0.4, 1.0 / 3.0, 0.5, 2.0 / 3.0, 0.45, 1.0] {
            assert_eq!(Width::of(share(p, then), share(p, now), then, now), Width::Share(p));
        }
        let Width::Share(p) = Width::of(share(0.4567, then), share(0.4567, now), then, now) else { panic!() };
        assert!((share(p, then) - share(0.4567, then)).abs() <= 1.0);
        assert_eq!(Width::of(626.0, 626.0, then, now), Width::Dots(626.0));
    }
    #[test]
    fn what_niri_reads() {
        let text = block("a \"b\" \\", Some(220.0), [-60.0, -166.0, -60.4, -120.0], 0.5);
        assert!(text.starts_with("workspace \"a \\\"b\\\" \\\\\" {\n"), "{text}");
        assert!(text.contains("gaps 220\n") && text.contains("top -166.002\n") && text.contains("right -60.502\n"));
        assert_eq!(text.matches('{').count(), text.matches('}').count());
        assert!(!block("one", None, [636.0, 0.0, 0.0, 0.0], 1.0).contains("gaps"));
    }
    #[test]
    fn remembers_everything() {
        let d = Deep {
            named: true,
            front: Some(5),
            seen: (1.5, 2.0),
            first: Some(4),
            at: Some(-12.5),
            widths: vec![(5, 626.5)],
            heights: vec![(5, 304.0)],
            floating: vec![7, 8],
            whole: Some((5, "FullscreenWindow".into())),
            tabbed: vec![5, 6],
            half: true,
            touched: vec![
                Touched { high: Some(304.0), wide: true, ..touched(5) },
                Touched { width: Width::Dots(626.0), aside: true, ..touched(6) },
            ],
            ..deep()
        };
        assert_eq!(Deep::from_json(&d.to_json()), Some(d));
        assert_eq!(Deep::from_json(&json!({})), None);
    }
    #[test]
    fn how_large_a_screen_is() {
        let told = |scale: f64, turned: &str| json!({"modes": [{"width": 1, "height": 1}, {"width": 1600, "height": 1000}], "current_mode": 1, "logical": {"x": 10, "y": 0, "width": 1066, "height": 666, "scale": scale, "transform": turned}});
        assert_eq!(
            large(&told(1.5, "Flipped180")),
            Some(([0.0, 0.0, 1600.0 / 1.5, 1000.0 / 1.5], (10.0, 0.0), 1.0 / 1.5))
        );
        assert_eq!(large(&told(2.0, "Flipped90")).unwrap().0, [0.0, 0.0, 500.0, 800.0]);
        assert_eq!(
            large(&json!({"logical": {"x": 0, "y": 0, "width": 9, "height": 8, "scale": 1.0}})),
            Some(([0.0, 0.0, 9.0, 8.0], (0.0, 0.0), 1.0))
        );
        assert_eq!(large(&json!({"logical": null})), None);
    }
    #[test]
    fn columns_and_tabs() {
        let tile = |id: u64, c: u64, r: u64, h: f64| json!({"id": id, "layout": {"pos_in_scrolling_layout": [c, r], "tile_size": [700.0, h], "window_offset_in_tile": [2.0, 2.0]}});
        let all = [
            tile(3, 2, 2, 485.0),
            tile(1, 1, 1, 980.0),
            tile(2, 2, 1, 485.0),
            json!({"id": 9, "layout": {"pos_in_scrolling_layout": null}}),
        ];
        let c = columns(&all);
        assert_eq!(
            c.iter().map(|c| (c.0, c.1.iter().map(|w| id(w)).collect::<Vec<_>>())).collect::<Vec<_>>(),
            [(1, vec![1]), (2, vec![2, 3])]
        );
        assert!(!tabs(&c[0].1, 980.0) && !tabs(&c[1].1, 980.0));
        assert!(tabs(&[&tile(1, 1, 1, 980.0), &tile(2, 1, 2, 980.0)], 980.0));
        assert!(!whole(&all[1], [0.0, 0.0, 720.0, 1000.0]), "it has a border");
    }
    #[test]
    fn half_an_answer_is_no_crash() {
        for v in [json!(null), json!([]), json!("x"), json!([{}])] {
            assert!(columns(std::slice::from_ref(&v)).is_empty());
            whole(&v, [0.0; 4]);
            Deep::from_json(&v);
        }
    }
}
