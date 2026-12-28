//! Records every picture that the desktops under $XDG_RUNTIME_DIR draw, for the checks of a
//! crossing: grim in a loop misses the one frame that is wrong. Each desktop is filmed from
//! the moment it accepts connections until it ends. Only pictures that differ from the one
//! before are kept, as OUT/MILLISECONDS-DESKTOP.ppm. It ends when OUT/stop exists.
//!
//!     film OUT

#[allow(dead_code)]
#[path = "../src/wire.rs"]
mod wire;

use std::collections::HashSet;
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::fs::{FileExt, MetadataExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{fs, io, thread};
use wire::{Arg::*, DISPLAY, Wire};

fn main() -> io::Result<()> {
    let out = PathBuf::from(std::env::args().nth(1).ok_or_else(|| io::Error::other("film OUT"))?);
    let runtime = PathBuf::from(std::env::var("XDG_RUNTIME_DIR").map_err(io::Error::other)?);
    fs::create_dir_all(&out)?;
    let (mut known, mut n, mut all) = (HashSet::new(), 0, vec![]);
    while !out.join("stop").exists() {
        for e in fs::read_dir(&runtime)?.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let Ok(m) = e.metadata() else { continue };
            if name.starts_with("wayland-") && !name.ends_with(".lock") && known.insert((name, m.ino())) {
                let (path, out, me) = (e.path(), out.clone(), n);
                n += 1;
                all.push(thread::spawn(move || {
                    // It may accept a connection before it has a screen.
                    while !out.join("stop").exists()
                        && matches!(film(&path, &out, me), Err(e) if e.kind() == io::ErrorKind::NotFound)
                    {
                        thread::sleep(Duration::from_millis(2));
                    }
                }));
            }
        }
        thread::sleep(Duration::from_millis(2));
    }
    for t in all {
        let _ = t.join();
    }
    Ok(())
}

fn film(door: &Path, out: &Path, me: usize) -> io::Result<()> {
    let mut w = Wire::connect(door)?;
    let registry = w.new_id();
    w.send(DISPLAY, 1, &[U(registry)])?;
    let all: Vec<(u32, String)> = w
        .settle_in(Duration::from_secs(20))?
        .iter()
        .filter(|e| e.who == registry && e.what == 0)
        .map(|e| (e.u(0), e.s(1).0))
        .collect();
    let mut bind = |what: &str, version: u32| -> io::Result<u32> {
        let name = all.iter().find(|a| a.1 == what).ok_or(io::ErrorKind::NotFound)?.0;
        let id = w.new_id();
        w.send(registry, 0, &[U(name), S(what), U(version), U(id)])?;
        Ok(id)
    };
    let (shm, output, camera) = (bind("wl_shm", 1)?, bind("wl_output", 1)?, bind("zwlr_screencopy_manager_v1", 3)?);
    // In a window niri draws upside down, and says so of its screen. Subpixel, maker and
    // model come between.
    let over =
        w.settle()?.iter().filter(|e| e.who == output && e.what == 0).any(|e| matches!(e.i(e.s(e.s(5).1).1), 2 | 6));
    let (mut size, mut buffer, mut memory) = ((0, 0, 0), 0, None);
    let (mut last, mut first): (Vec<u8>, bool) = (vec![], true);
    while !out.join("stop").exists() {
        let frame = w.new_id();
        w.send(camera, 0, &[U(frame), I(1), U(output)])?;
        let (mut done, mut turned) = (false, over);
        while !done && !out.join("stop").exists() {
            for e in w.hear(Duration::from_millis(100))? {
                match (e.who == frame, e.what) {
                    (true, 0) if e.u(0) <= 1 && size != (e.u(1), e.u(2), e.u(3)) => {
                        size = (e.u(1), e.u(2), e.u(3));
                        let bytes = size.1 * size.2;
                        let file =
                            unsafe { fs::File::from_raw_fd(libc::memfd_create(c"film".as_ptr(), libc::MFD_CLOEXEC)) };
                        file.set_len(bytes.into())?;
                        let pool = w.new_id();
                        buffer = w.new_id();
                        w.send_with(shm, 0, &[U(pool), I(bytes as i32)], Some(file.as_raw_fd()))?;
                        w.send(
                            pool,
                            0,
                            &[U(buffer), I(0), I(size.0 as i32), I(size.1 as i32), I(size.2 as i32), U(e.u(0))],
                        )?;
                        (memory, first) = (Some(file), true);
                    }
                    // The first at once, then each time something is drawn.
                    (true, 6) => w.send(frame, if first { 0 } else { 2 }, &[U(buffer)])?,
                    (true, 1) => turned = (e.u(0) & 1 != 0) != over,
                    (true, 2) => {
                        let ms = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis());
                        let mut now = vec![0; (size.1 * size.2) as usize];
                        memory.as_ref().ok_or(io::ErrorKind::NotFound)?.read_exact_at(&mut now, 0)?;
                        if now != last {
                            let mut ppm = format!("P6\n{} {}\n255\n", size.0, size.1).into_bytes();
                            let mut lines: Vec<&[u8]> = now.chunks(size.2 as usize).collect();
                            if turned {
                                lines.reverse();
                            }
                            for line in lines {
                                ppm.extend(
                                    line[..size.0 as usize * 4].chunks_exact(4).flat_map(|d| [d[2], d[1], d[0]]),
                                );
                            }
                            fs::write(out.join(format!("{ms}-{me}.ppm")), ppm)?;
                            last = now;
                        }
                        (done, first) = (true, false);
                    }
                    (true, 3) => (done, first) = (true, true),
                    _ => {}
                }
            }
        }
        w.send(frame, 1, &[])?;
    }
    Ok(())
}
