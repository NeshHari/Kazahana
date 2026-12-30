//! The desktops: how each is asked and given orders. choice.rs says how they are started.
//! In this file is what can be asked of all three. How the answers of niri and Hyprland are read is in wm/.

// With their paths, because examples/stand.rs takes this file in from another folder.
#[path = "wm/columns.rs"]
mod columns;
#[path = "wm/hypr.rs"]
mod hypr;
#[path = "wm/niri.rs"]
mod niri;
#[path = "wm/orders.rs"]
mod orders;

use crate::util::*;
#[allow(unused_imports)] // examples/stand.rs has no use for it.
pub use columns::niri_columns;
pub use hypr::{BORDER, hypr_desk};
pub use niri::niri_desk;
use niri::{in_short, niri_captures, niri_shots, niri_spaces, no_own};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::{fs, io};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Wm {
    Xmonad,
    Niri,
    Hyprland,
}
pub use Wm::*;
pub const ALL: [Wm; 3] = [Xmonad, Niri, Hyprland];
const WAIT: u64 = 4000;

/// A window, and everything a desktop says about it, in the same form for all three.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Win {
    pub id: String,
    pub app: String,
    pub title: String,
    pub pid: i32,
    /// Its workspace, as an index into the desk's list; `PAD` for a scratchpad out of sight.
    pub ws: usize,
    /// The screen that workspace is on, visible or not, where the desktop tells.
    pub screen: Option<usize>,
    /// Its position over all screens and its size, both with its border. For a tile, niri
    /// gives only the size. xmonad gives where it was last seen.
    pub at: Option<[f64; 2]>,
    pub size: Option<[f64; 2]>,
    pub floats: bool,
    /// Its height among the floating windows of its workspace, from 1 at the bottom.
    pub over: usize,
    /// niri: when it was last focused, in microseconds. Only given for floating windows where there is
    /// more than one, because it changes with every change of focus.
    pub used: u64,
    /// It fills the whole screen, panels included.
    pub full: bool,
    /// Put away (M--), which only xmonad can.
    pub away: bool,
    /// niri: its column and its place in it, both from 1.
    pub column: Option<(usize, usize)>,
    /// All the windows that share its tile, itself included, in their order. Empty without tabs.
    pub tabs: Vec<String>,
    /// `focus`: it has the keyboard. `front`: it was the last one used on its workspace.
    pub focus: bool,
    pub front: bool,
    pub urgent: bool,
}
pub const PAD: usize = usize::MAX;

/// How to reach a running desktop: the variables it gives its programs.
pub type Env = HashMap<String, String>;
pub const ENV: [&str; 5] =
    ["WAYLAND_DISPLAY", "DISPLAY", "NIRI_SOCKET", "HYPRLAND_INSTANCE_SIGNATURE", "XDG_CURRENT_DESKTOP"];

/// Connections to niri that are open and accepted: how many at most, and those to the niri that runs now.
const MOST_DOORS: usize = 24;
type Door = BufReader<UnixStream>;
static DOORS: Mutex<Option<(PathBuf, Vec<Door>)>> = Mutex::new(None);
fn line(door: &mut Door) -> io::Result<String> {
    let mut text = String::new();
    if door.read_line(&mut text)? == 0 { Err(io::ErrorKind::UnexpectedEof.into()) } else { Ok(text) }
}
fn open_doors(path: &Path, doors: &mut Vec<Door>, enough: usize) -> io::Result<()> {
    let had = doors.len();
    while doors.len() < enough.max(MOST_DOORS / 2) {
        let door = UnixStream::connect(path)?;
        door.set_read_timeout(Some(patience(WAIT)))?;
        door.set_write_timeout(Some(patience(WAIT)))?;
        // An answer shows that niri has accepted the connection.
        (&door).write_all(b"\"Version\"\n")?;
        doors.push(BufReader::new(door));
    }
    doors[had..].iter_mut().try_for_each(|d| line(d).map(drop))
}

impl Wm {
    pub fn parse(name: &str) -> Option<Wm> {
        match name.to_lowercase().as_str() {
            // The last two are from when xmonad ran on River: a state file, the login screen or
            // your own command may still use them.
            "xmonad" | "xmonad-river" | "river" => Some(Xmonad),
            "niri" => Some(Niri),
            "hyprland" | "hypr" => Some(Hyprland),
            _ => None,
        }
    }
    /// The same, with an error that lists the desktops.
    pub fn named(name: &str) -> Result<Wm, String> {
        Wm::parse(name).ok_or_else(|| format!("there is no desktop called \"{name}\". Choose xmonad, niri or hyprland"))
    }
    pub fn name(self) -> &'static str {
        match self {
            Xmonad => "xmonad",
            Niri => "niri",
            Hyprland => "hyprland",
        }
    }
    /// Portals and programs know xmonad's desktop by this name, on Minato as well.
    pub fn current(self) -> &'static str {
        match self {
            Xmonad => "river",
            Niri => "niri",
            Hyprland => "Hyprland",
        }
    }
    /// The app id of its window when it runs live, as the desktop around it sees it.
    pub fn window(self) -> &'static str {
        match self {
            Xmonad => "minato",
            Niri => "niri",
            Hyprland => "aquamarine",
        }
    }

    /// With a mistake in any of its files niri starts as if it had none: without our keys
    /// and without the island. If the mistake is in own.kdl, niri is started without that file,
    /// and `parts` says why.
    pub fn without_own(self, c: &mut Command) {
        let niri = config().join("niri");
        let (whole, less) = (niri.join("config.kdl"), niri.join("without-own.kdl"));
        if self != Niri || !niri.join("own.kdl").is_file() {
            return;
        }
        // If it does not answer in time, it counts as correct.
        let wrong = |file: &Path| {
            ran(Command::new("niri").args(["validate", "-c"]).arg(file).env("NO_COLOR", "1"), b"", patience(1500))
                .ok()
                .filter(|o| !o.status.success())
        };
        let Some(said) = wrong(&whole) else { return };
        let text = fs::read_to_string(&whole).unwrap_or_default();
        if write(&less, &no_own(&text)).is_ok() && wrong(&less).is_none() {
            c.env("NIRI_CONFIG", less).env("WATARI_OWN_WRONG", in_short(&String::from_utf8_lossy(&said.stderr)));
        }
    }

    fn socket(self, env: &Env) -> Option<PathBuf> {
        match self {
            Xmonad => Some(runtime().join(format!("xmonad-river-{}.sock", env.get("WAYLAND_DISPLAY")?))),
            Niri => Some(env.get("NIRI_SOCKET")?.into()),
            Hyprland => Some(runtime().join("hypr").join(env.get("HYPRLAND_INSTANCE_SIGNATURE")?).join(".socket.sock")),
        }
    }
    /// Whether it still runs, by its socket.
    #[allow(dead_code)] // examples/stand.rs has no use for it.
    pub fn up(self, env: &Env) -> bool {
        self.socket(env).is_some_and(|s| s.exists())
    }
    /// The socket on which it reports changes.
    pub fn events(self, env: &Env) -> Option<PathBuf> {
        match self {
            Xmonad => None,
            Niri => self.socket(env),
            Hyprland => Some(self.socket(env)?.with_file_name(".socket2.sock")),
        }
    }
    pub fn ask(self, env: &Env, text: &str) -> io::Result<String> {
        let path = self.socket(env).ok_or_else(|| io::Error::other(format!("{} is not running", self.name())))?;
        let end = if self == Hyprland { "" } else { "\n" };
        ask(&path, &format!("{text}{end}"), patience(WAIT), self != Hyprland)
    }
    pub fn niri(self, env: &Env, what: Value) -> io::Result<Value> {
        let text = self.ask(env, &what.to_string())?;
        let mut v: Value = serde_json::from_str(&text)?;
        if let Some(e) = v.get("Err") {
            return Err(io::Error::other(e.to_string()));
        }
        Ok(v["Ok"].take())
    }
    pub fn hypr(self, env: &Env, what: &str) -> io::Result<Value> {
        Ok(serde_json::from_str(&self.ask(env, &format!("j/{what}"))?)?)
    }
    pub fn action(self, env: &Env, name: &str, with: Value) -> io::Result<()> {
        self.niri(env, json!({"Action": {name: with}})).map(drop)
    }
    /// Several actions for niri, in this order, and the result of each. niri carries out everything it
    /// has been told by then and draws once afterwards; sent one at a time, each would wait for a frame.
    /// It handles one request at a time from each connection, so every action has a connection of its
    /// own, opened beforehand.
    pub fn actions(self, env: &Env, all: &[(&str, Value)]) -> io::Result<Vec<io::Result<()>>> {
        let path = self.socket(env).ok_or_else(|| io::Error::other(format!("{} is not running", self.name())))?;
        let mut kept = DOORS.lock().unwrap_or_else(|e| e.into_inner());
        // Taken out: after an error in the middle nobody knows whose answer comes next.
        let mut doors = kept.take().filter(|(p, _)| *p == path).map_or(vec![], |(_, d)| d);
        open_doors(&path, &mut doors, all.len().min(MOST_DOORS))?;
        let mut said = vec![];
        for some in all.chunks(MOST_DOORS) {
            for (door, (name, with)) in doors.iter_mut().zip(some) {
                door.get_mut().write_all(format!("{}\n", json!({"Action": {*name: with}})).as_bytes())?;
            }
            for door in doors.iter_mut().take(some.len()) {
                let answer: Value = serde_json::from_str(&line(door)?)?;
                said.push(answer.get("Err").map_or(Ok(()), |e| Err(io::Error::other(e.to_string()))));
            }
        }
        *kept = Some((path, doors));
        Ok(said)
    }
    /// Open the connections before the first windows appear.
    pub fn get_ready(self, env: &Env) {
        if self == Niri
            && let Err(e) = self.actions(env, &[])
        {
            eprintln!("watari: niri: {e}");
        }
    }
    pub fn dispatch(self, env: &Env, what: &str) -> io::Result<()> {
        let said = self.ask(env, &format!("dispatch {what}"))?;
        if said == "ok" { Ok(()) } else { Err(io::Error::other(said)) }
    }

    pub fn view(self, env: &Env, ws: usize) -> io::Result<()> {
        match self {
            Xmonad => self.ask(env, &format!("command _NET_CURRENT_DESKTOP {ws}")).map(drop),
            Niri => self.action(env, "FocusWorkspace", json!({"reference": self.reference(env, ws)?})),
            Hyprland => self.dispatch(env, &format!("hl.dsp.focus({{ workspace = {} }})", ws + 1)),
        }
    }
    pub fn focus(self, env: &Env, id: &str) -> io::Result<()> {
        match self {
            Xmonad => self.ask(env, &format!("command _NET_ACTIVE_WINDOW {id} 2")).map(drop),
            Niri => self.action(env, "FocusWindow", json!({"id": number(id)})),
            Hyprland => self.dispatch(env, &format!("hl.dsp.focus({{ window = \"address:{}\" }})", address(id))),
        }
    }
    pub fn close(self, env: &Env, id: &str) -> io::Result<()> {
        match self {
            Xmonad => self.ask(env, &format!("command _NET_CLOSE_WINDOW {id}")).map(drop),
            Niri => self.action(env, "CloseWindow", json!({"id": number(id)})),
            Hyprland => self.dispatch(env, &format!("hl.dsp.window.close({{ window = \"address:{}\" }})", address(id))),
        }
    }
    pub fn send(self, env: &Env, id: &str, ws: usize) -> io::Result<()> {
        match self {
            Xmonad => self.ask(env, &format!("command _NET_WM_DESKTOP {id} {ws}")).map(drop),
            Niri => self.action(
                env,
                "MoveWindowToWorkspace",
                json!({"window_id": number(id), "reference": self.reference(env, ws)?, "focus": false}),
            ),
            Hyprland => self.dispatch(
                env,
                &format!(
                    "hl.dsp.window.move({{ workspace = {}, window = \"address:{}\", follow = false }})",
                    ws + 1,
                    address(id)
                ),
            ),
        }
    }
    /// Ask it to exit. Whatever still runs on it ends too.
    pub fn quit(self, env: &Env) -> io::Result<()> {
        match self {
            Xmonad => self.ask(env, "stop").map(drop),
            // It is mostly gone before it has answered.
            Niri => self.ask(env, &json!({"Action": {"Quit": {"skip_confirmation": true}}}).to_string()).map(drop),
            Hyprland => self.dispatch(env, "hl.dsp.exit()"),
        }
    }

    /// niri's workspaces come and go and belong to a screen; ours are an index into the list
    /// that `desk` makes.
    pub fn reference(self, env: &Env, ws: usize) -> io::Result<Value> {
        let all = niri_spaces(&self.niri(env, json!("Workspaces"))?["Workspaces"]);
        all.get(ws).map(|w| json!({"Id": w["id"]})).ok_or_else(|| io::Error::other("no such workspace"))
    }

    /// The file that describes the desktop, rewritten at every change.
    pub fn says(self, env: &Env) -> PathBuf {
        let display = env.get("WAYLAND_DISPLAY").map(|d| d.replace('/', "_")).unwrap_or_default();
        if self == Xmonad { runtime().join("xmonad/_DESK") } else { own().join(format!("desk-{display}")) }
    }
    /// Everything on the desktop, in the same form for all three: the one in which xmonad writes it for
    /// the island.
    pub fn desk(self, env: &Env) -> io::Result<Value> {
        match self {
            Xmonad => {
                let text = std::fs::read_to_string(runtime().join("xmonad/_DESK"))?;
                Ok(serde_json::from_str(&text)?)
            }
            Niri => {
                let mut desk = niri_desk(
                    &self.niri(env, json!("Outputs"))?["Outputs"],
                    &self.niri(env, json!("Workspaces"))?["Workspaces"],
                    &self.niri(env, json!("Windows"))?["Windows"],
                );
                if self.captures(env)? {
                    niri_shots(&mut desk);
                }
                Ok(desk)
            }
            Hyprland => Ok(hypr_desk(
                &self.hypr(env, "monitors")?,
                &self.hypr(env, "workspaces")?,
                &self.hypr(env, "clients")?,
                &self.hypr(env, "activewindow").unwrap_or(Value::Null),
            )),
        }
    }
    /// Asked once: a niri keeps its version for as long as it runs.
    fn captures(self, env: &Env) -> io::Result<bool> {
        static SAID: Mutex<Option<(PathBuf, bool)>> = Mutex::new(None);
        let path = self.socket(env).unwrap_or_default();
        let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, can)) = said.as_ref().filter(|(p, _)| *p == path) {
            return Ok(*can);
        }
        let can = niri_captures(self.niri(env, json!("Version"))?["Version"].as_str().unwrap_or(""));
        *said = Some((path, can));
        Ok(can)
    }
    /// Every window, including scratchpads that are out of sight.
    pub fn windows(self, env: &Env) -> io::Result<Vec<Win>> {
        Ok(all(&self.desk(env)?))
    }
}

pub fn all(desk: &Value) -> Vec<Win> {
    windows(desk).into_iter().chain(pads(desk)).collect()
}
/// Those on a workspace. `pads` has the scratchpads that are out of sight.
pub fn windows(desk: &Value) -> Vec<Win> {
    let spaces = desk["ws"].as_array().cloned().unwrap_or_default();
    let on = |ws: usize| desk["screens"].as_array()?.iter().position(|s| s["ws"] == json!(ws));
    spaces
        .iter()
        .enumerate()
        .flat_map(|(ws, s)| {
            let screen = s["screen"].as_u64().map(|n| n as usize).or_else(|| on(ws));
            // xmonad's Full (M-S-f) belongs to the workspace, and applies to the window in front.
            let full = s["layout"].as_str().is_some_and(|l| l.split(' ').next() == Some("Full"));
            s["wins"].as_array().cloned().unwrap_or_default().into_iter().map(move |w| {
                let mut w = window(&w, ws);
                (w.screen, w.full) = (screen, w.full || full && w.front);
                w
            })
        })
        .collect()
}
pub fn pads(desk: &Value) -> Vec<Win> {
    // A live desktop is one of xmonad's scratchpads too, but it is started in another way.
    let live = |w: &Win| ALL.iter().any(|d| d.window() == w.app);
    desk["pads"].as_array().into_iter().flatten().map(|w| window(w, PAD)).filter(|w| !live(w)).collect()
}
fn window(w: &Value, ws: usize) -> Win {
    let text = |v: &Value| v.as_str().unwrap_or("").to_string();
    let two = |a: &Value, b: &Value| Some([a.as_f64()?, b.as_f64()?]);
    // "tile" has it with its border, where the two differ.
    let tile = &w["tile"];
    let (at, size) = if tile.is_null() {
        (two(&w["x"], &w["y"]), two(&w["w"], &w["h"]))
    } else {
        (two(&tile[0], &tile[1]), two(&tile[2], &tile[3]))
    };
    Win {
        id: text(&w["id"]),
        app: text(&w["app"]),
        title: text(&w["title"]),
        pid: w["pid"].as_i64().unwrap_or(0) as i32,
        ws,
        screen: None,
        at,
        size,
        floats: w["float"] == true,
        over: w["over"].as_u64().unwrap_or(0) as usize,
        used: w["used"].as_u64().unwrap_or(0),
        full: w["full"] == true,
        away: w["min"] == true,
        column: two(&w["column"][0], &w["column"][1]).map(|c| (c[0] as usize, c[1] as usize)),
        tabs: w["tabs"].as_array().into_iter().flatten().map(text).collect(),
        focus: w["focus"] == true,
        front: w["front"] == true,
        urgent: w["urgent"] == true,
    }
}
pub fn number(id: &str) -> u64 {
    id.parse().unwrap_or(0)
}
/// Only what an address can contain gets into a line of Lua.
pub fn address(id: &str) -> String {
    id.chars().filter(|c| c.is_ascii_hexdigit() || *c == 'x').collect()
}

pub const NAMES: [&str; 5] = ["one", "two", "three", "four", "five"];
/// The name of a window's program. A desktop that is live inside another has a Ghostty of its own,
/// with the desktop's name added to the app id (scripts/terminal.sh). For everyone else, and for the
/// list of programs whose copies are never kept, it is simply Ghostty.
fn program(name: &Value) -> &str {
    let name = name.as_str().unwrap_or("");
    name.split_once("ghostty.")
        .filter(|(before, _)| *before == "com.mitchellh.")
        .map_or(name, |_| "com.mitchellh.ghostty")
}
fn flag(v: &mut Value, name: &str, on: bool) {
    if on {
        v[name] = json!(true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_lead_back_and_the_old_ones_to_xmonad() {
        for wm in ALL {
            assert_eq!(Wm::parse(wm.name()), Some(wm));
        }
        // What an older Watari wrote down, or an old login screen starts.
        assert_eq!((Wm::named("xmonad-river"), Wm::named("river")), (Ok(Xmonad), Ok(Xmonad)));
        assert_eq!(
            Wm::named("xmonda").unwrap_err(),
            "there is no desktop called \"xmonda\". Choose xmonad, niri or hyprland"
        );
    }
    #[test]
    fn nothing_gets_into_lua() {
        assert_eq!(address("0xab\" }) os.execute(\"rm"), "0xabexece");
        assert_eq!(number("x"), 0);
    }
    #[test]
    fn half_an_answer_is_no_crash() {
        for v in [json!(null), json!([]), json!({}), json!("x"), json!([{}])] {
            niri_desk(&v, &v, &v);
            hypr_desk(&v, &v, &v, &v);
            windows(&v);
        }
    }
}
