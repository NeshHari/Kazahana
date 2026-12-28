//! A window for the checks of a crossing: a colour, and a fine grid that shows where each pixel
//! has gone. It needs no graphics card, closes when it is asked to, and comes back when watari
//! starts it again.
//!
//!     pane TITLE RRGGBB [TITLE RRGGBB...]      several windows of one program; it ends with the last
//!     pane ... moves                           they draw all the time, and one hears nothing while it
//!                                              waits to be told that its picture was used: what every
//!                                              program does that draws with OpenGL
//!
//! PANE_APP gives it another app id.
//!
//! If the file $XDG_RUNTIME_DIR/stay-TITLE exists, that window refuses to close; with a number in
//! the file it takes that many ms to close, like a program that still has to save.

#[allow(dead_code)]
#[path = "../src/wire.rs"]
mod wire;

use std::io::{self, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::time::Duration;
use wire::{Arg::*, DISPLAY, Wire};

fn main() -> io::Result<()> {
    let mut args: Vec<String> = std::env::args().collect();
    let moves = args.pop_if(|a| a == "moves").is_some();
    let title = |n: usize| args.get(n).map_or("pane", String::as_str);
    let colour = |n: usize| args.get(n).and_then(|c| u32::from_str_radix(c, 16).ok()).unwrap_or(0x89b4fa);
    let var = |n: &str| std::env::var(n).map_err(|_| io::Error::other(format!("no {n}")));
    let run = std::path::PathBuf::from(var("XDG_RUNTIME_DIR")?);
    let app = var("PANE_APP").unwrap_or("pane".into());
    let mut w = Wire::connect(&run.join(var("WAYLAND_DISPLAY")?))?;
    let registry = w.new_id();
    w.send(DISPLAY, 1, &[U(registry)])?;
    let all: Vec<(u32, String)> = w
        .settle_in(Duration::from_secs(60))?
        .iter()
        .filter(|e| e.who == registry && e.what == 0)
        .map(|e| (e.u(0), e.s(1).0))
        .collect();
    let mut bind = |what: &str, version: u32| -> io::Result<u32> {
        let name = all.iter().find(|a| a.1 == what).ok_or_else(|| io::Error::other(format!("no {what}")))?.0;
        let id = w.new_id();
        w.send(registry, 0, &[U(name), S(what), U(version), U(id)])?;
        Ok(id)
    };
    let (compositor, shm, shell) = (bind("wl_compositor", 4)?, bind("wl_shm", 1)?, bind("xdg_wm_base", 1)?);
    struct Pane {
        surface: u32,
        face: u32,
        window: u32,
        colour: u32,
        size: (i32, i32),
        drawn: (i32, i32),
        title: String,
        /// The buffer that is shown.
        buffer: u32,
        /// The frame it waits for, and whether it was asked to close meanwhile.
        frame: u32,
        close: bool,
    }
    let mut panes = vec![];
    for n in (1..args.len().max(2)).step_by(2) {
        let [surface, face, window] = [(); 3].map(|()| w.new_id());
        w.send(compositor, 0, &[U(surface)])?;
        w.send(shell, 2, &[U(face), U(surface)])?;
        w.send(face, 1, &[U(window)])?;
        w.send(window, 2, &[S(title(n))])?;
        w.send(window, 3, &[S(&app)])?;
        w.send(surface, 6, &[])?;
        panes.push(Pane {
            surface,
            face,
            window,
            colour: colour(n + 1),
            size: (400, 300),
            drawn: (0, 0),
            title: title(n).to_string(),
            buffer: 0,
            frame: 0,
            close: false,
        });
    }
    loop {
        for e in w.hear(Duration::from_secs(60))? {
            if e.who == shell && e.what == 0 {
                w.send(shell, 3, &[U(e.u(0))])?;
            } else if let Some(p) = panes.iter_mut().find(|p| p.window == e.who && e.what == 1 && p.frame != 0) {
                p.close = true;
            } else if let Some(p) = panes.iter_mut().find(|p| p.frame != 0 && p.frame == e.who && !p.close) {
                p.frame = w.new_id();
                w.send(p.surface, 9, &[I(0), I(0), I(8), I(8)])?;
                w.send(p.surface, 3, &[U(p.frame)])?;
                w.send(p.surface, 6, &[])?;
            } else if let Some(i) =
                panes.iter().position(|p| p.window == e.who && e.what == 1 || p.frame != 0 && p.frame == e.who)
            {
                match std::fs::read_to_string(run.join(format!("stay-{}", panes[i].title))) {
                    Ok(ms) if ms.trim().is_empty() => continue,
                    Ok(ms) => std::thread::sleep(Duration::from_millis(ms.trim().parse().unwrap_or(0))),
                    Err(_) => {}
                }
                let p = panes.remove(i);
                for gone in [p.window, p.face, p.surface, p.buffer].into_iter().filter(|id| *id != 0) {
                    w.send(gone, 0, &[])?;
                }
                if panes.is_empty() {
                    return Ok(());
                }
            } else if let Some(p) = panes.iter_mut().find(|p| p.window == e.who && e.what == 0) {
                if e.i(0) > 0 && e.i(1) > 0 {
                    p.size = (e.i(0), e.i(1));
                }
            } else if let Some(p) = panes.iter_mut().find(|p| p.face == e.who && e.what == 0) {
                w.send(p.face, 4, &[U(e.u(0))])?;
                let mut old = 0;
                if p.size != p.drawn {
                    p.drawn = p.size;
                    old = std::mem::replace(&mut p.buffer, draw(&mut w, shm, p.surface, p.size, p.colour)?);
                    if moves && p.frame == 0 {
                        p.frame = w.new_id();
                        w.send(p.surface, 3, &[U(p.frame)])?;
                    }
                }
                w.send(p.surface, 6, &[])?;
                // Until it is destroyed the desktop has to keep it.
                if old != 0 {
                    w.send(old, 0, &[])?;
                }
            }
        }
    }
}

fn draw(w: &mut Wire, shm: u32, surface: u32, (wide, high): (i32, i32), colour: u32) -> io::Result<u32> {
    let mut dots = Vec::with_capacity((wide * high * 4) as usize);
    for y in 0..high {
        for x in 0..wide {
            // Lines a pixel wide, and a dark block in one corner: moved or rotated, it looks different everywhere.
            let c = if x < 40 && y < 40 {
                0x202020
            } else if x % 32 == 0 || y % 32 == 0 {
                0xffffff
            } else {
                colour
            };
            dots.extend((0xff00_0000 | c).to_le_bytes());
        }
    }
    let fd = unsafe { libc::memfd_create(c"pane".as_ptr(), libc::MFD_CLOEXEC) };
    let mut file = unsafe { std::fs::File::from_raw_fd(fd) };
    file.write_all(&dots)?;
    let (pool, buffer) = (w.new_id(), w.new_id());
    w.send_with(shm, 0, &[U(pool), I(dots.len() as i32)], Some(file.as_raw_fd()))?;
    w.send(pool, 0, &[U(buffer), I(0), I(wide), I(high), I(wide * 4), U(1)])?;
    w.send(pool, 1, &[])?;
    w.send(surface, 1, &[U(buffer), I(0), I(0)])?;
    w.send(surface, 9, &[I(0), I(0), I(i32::MAX), I(i32::MAX)])?;
    Ok(buffer)
}
