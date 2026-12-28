//! A mouse for the desktop in $WAYLAND_DISPLAY, for the checks of a crossing: it moves the
//! pointer to a place on the screen, from 0 to 1 each way, or leaves it where it is, and stays
//! connected until the desktop ends.
//!
//!     point [X Y]

#[allow(dead_code)]
#[path = "../src/wire.rs"]
mod wire;

use std::{io, path::PathBuf, time::Duration};
use wire::{Arg::*, DISPLAY, Wire};

fn main() -> io::Result<()> {
    const FINE: f64 = 1e6;
    let at: Vec<u32> = std::env::args().skip(1).filter_map(|a| Some((a.parse::<f64>().ok()? * FINE) as u32)).collect();
    let of = |name| std::env::var(name).map_err(io::Error::other);
    let mut w = Wire::connect(&PathBuf::from(of("XDG_RUNTIME_DIR")?).join(of("WAYLAND_DISPLAY")?))?;
    let registry = w.new_id();
    w.send(DISPLAY, 1, &[U(registry)])?;
    let what = "zwlr_virtual_pointer_manager_v1";
    let name = w
        .settle()?
        .iter()
        .find(|e| e.who == registry && e.what == 0 && e.s(1).0 == what)
        .map(|e| e.u(0))
        .ok_or(io::ErrorKind::NotFound)?;
    let (hands, hand) = (w.new_id(), w.new_id());
    w.send(registry, 0, &[U(name), S(what), U(1), U(hands)])?;
    w.send(hands, 0, &[U(0), U(hand)])?;
    if let [x, y] = at[..] {
        w.send(hand, 1, &[U(0), U(x), U(y), U(FINE as u32), U(FINE as u32)])?;
        w.send(hand, 4, &[])?;
    }
    loop {
        w.hear(Duration::from_secs(60))?;
    }
}
