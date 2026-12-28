//! Where each window of this desktop is, as watari sees it, and the commands that move one,
//! by hand: for the checks of a crossing and of deep focus.
//!
//!     stand                          every window, one line of JSON for each
//!     stand float|tile|full|unfull|focus|close ID
//!     stand size ID W H              with its border
//!     stand at ID X Y
//!     stand send ID WS               both from 0
//!     stand columns WS A,B C D       niri: A over B in the first column, then C, then D

#[allow(dead_code)]
#[path = "../src/util.rs"]
mod util;
#[allow(dead_code)]
#[path = "../src/wm.rs"]
mod wm;

use wm::*;

fn main() {
    if let Err(e) = run() {
        eprintln!("stand: {e}");
        std::process::exit(1);
    }
}
fn run() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let env: Env = ENV.iter().filter_map(|n| Some((n.to_string(), util::var(n)?))).collect();
    let wm = if env.contains_key("HYPRLAND_INSTANCE_SIGNATURE") {
        Hyprland
    } else if env.contains_key("NIRI_SOCKET") {
        Niri
    } else {
        Xmonad
    };
    let desk = wm.desk(&env)?;
    let find = |id: &str| {
        windows(&desk).into_iter().find(|w| w.id == id).ok_or_else(|| std::io::Error::other("no such window"))
    };
    let n = |s: &str| s.parse::<f64>().map_err(std::io::Error::other);
    match args[..] {
        [] => {
            for w in windows(&desk).into_iter().chain(pads(&desk)) {
                let name = if w.ws == PAD { "pad".into() } else { desk["ws"][w.ws]["name"].clone() };
                println!(
                    "{}",
                    serde_json::json!({"id": w.id, "app": w.app, "title": w.title, "ws": name, "screen": w.screen, "at": w.at, "size": w.size, "floats": w.floats, "full": w.full, "away": w.away, "column": w.column, "tabs": w.tabs, "focus": w.focus, "front": w.front})
                );
            }
            Ok(())
        }
        ["float", id] => wm.float(&env, &find(id)?, true),
        ["tile", id] => wm.float(&env, &find(id)?, false),
        ["full", id] => wm.fill(&env, &find(id)?, true),
        ["unfull", id] => wm.fill(&env, &find(id)?, false),
        ["focus", id] => wm.focus(&env, id),
        ["close", id] => wm.close(&env, id),
        ["size", id, w, h] => wm.resize(&env, &find(id)?, [n(w)?, n(h)?]),
        ["at", id, x, y] => wm.move_to(&env, &find(id)?, [n(x)?, n(y)?]),
        ["send", id, ws] => wm.send(&env, id, n(ws)? as usize),
        ["columns", ws, ref all @ ..] => wm.columns(
            &env,
            n(ws)? as usize,
            &all.iter().map(|c| c.split(',').map(String::from).collect()).collect::<Vec<_>>(),
        ),
        _ => Err(std::io::Error::other("see the head of examples/stand.rs")),
    }
}
