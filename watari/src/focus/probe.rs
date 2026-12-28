//! An invisible window, one pixel large. niri reports where a floating window is, but not
//! where a tile is. So this window opens beside the tiles for a moment and is measured in
//! their place. config.kdl gives it no focus, border or shadow.

use crate::util::{patience, runtime};
use crate::wire::{Arg::*, DISPLAY, Wire};
use crate::wm::Env;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd};
use std::time::Instant;

/// The app IDs: one opens as a tile, the other floats.
pub const BESIDE: &str = "watari.measure";
pub const ABOVE: &str = "watari.measure.above";

/// Dropping this closes the window.
pub struct Probe(#[allow(dead_code)] Wire);

pub fn open(env: &Env, app: &str) -> io::Result<Probe> {
    let display = env.get("WAYLAND_DISPLAY").ok_or_else(|| io::Error::other("WAYLAND_DISPLAY is not set"))?;
    let mut w = Wire::connect(&runtime().join(display))?;
    let registry = w.new_id();
    w.send(DISPLAY, 1, &[U(registry)])?;
    let all: Vec<(u32, String)> =
        w.settle()?.iter().filter(|e| e.who == registry && e.what == 0).map(|e| (e.u(0), e.s(1).0)).collect();
    let mut bind = |what: &str, version: u32| -> io::Result<u32> {
        let name = all.iter().find(|a| a.1 == what).ok_or_else(|| io::Error::other(format!("no {what}")))?.0;
        let id = w.new_id();
        w.send(registry, 0, &[U(name), S(what), U(version), U(id)])?;
        Ok(id)
    };
    let (compositor, shm, shell) = (bind("wl_compositor", 4)?, bind("wl_shm", 1)?, bind("xdg_wm_base", 1)?);
    let [surface, face, window] = [(); 3].map(|()| w.new_id());
    w.send(compositor, 0, &[U(surface)])?;
    w.send(shell, 2, &[U(face), U(surface)])?;
    w.send(face, 1, &[U(window)])?;
    w.send(window, 3, &[S(app)])?;
    w.send(surface, 6, &[])?;
    let until = Instant::now() + patience(1000);
    while Instant::now() < until {
        let Some(asked) = w.hear(patience(100))?.iter().find(|e| e.who == face && e.what == 0).map(|e| e.u(0)) else {
            continue;
        };
        w.send(face, 4, &[U(asked)])?;
        // One transparent pixel.
        let file = unsafe {
            let fd = libc::memfd_create(c"measure".as_ptr(), libc::MFD_CLOEXEC);
            if fd < 0 || libc::ftruncate(fd, 4) != 0 {
                return Err(io::Error::last_os_error());
            }
            std::fs::File::from_raw_fd(fd)
        };
        let (pool, buffer) = (w.new_id(), w.new_id());
        w.send_with(shm, 0, &[U(pool), I(4)], Some(file.as_raw_fd()))?;
        w.send(pool, 0, &[U(buffer), I(0), I(1), I(1), I(4), U(0)])?;
        w.send(surface, 1, &[U(buffer), I(0), I(0)])?;
        w.send(surface, 6, &[])?;
        return Ok(Probe(w));
    }
    Err(io::ErrorKind::TimedOut.into())
}
