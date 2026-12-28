//! Faults made on purpose, for `minato/checks/card` and `minato/checks/late`. Lines are written to
//! $XDG_RUNTIME_DIR/minato-faults, a pipe that exists only if MINATO_ORDERS is set:
//!
//!   slow MS       every frame takes that much longer to draw (0: no more)
//!   frame N       the next N frames cannot be drawn
//!   memory N      there is no memory for the next N frames
//!   commit N      the next N commits are refused (EINVAL)
//!   busy N        the next N commits find the card busy (EBUSY)
//!   flip N        the next N page flips are never reported as done
//!   gpu           the graphics context is lost
//!   gpu N         and N tries to make a new one fail
//!   gone          the card is gone
//!   back          and there again

use crate::Minato;
use calloop::{Interest, Mode as Poll, PostAction, generic::Generic};
use std::io::Read;
use std::time::Duration;

#[derive(Default)]
pub struct Faults {
    pub slow: Duration,
    pub frame: u32,
    pub memory: u32,
    pub commit: u32,
    pub busy: u32,
    pub flip: u32,
    pub gpu: bool,
    pub no_gpu: u32,
}

/// True as many times as was asked for.
pub fn hit(left: &mut u32) -> bool {
    let some = *left > 0;
    *left -= some as u32;
    some
}

impl Faults {
    /// The fault for the frame that is about to be drawn, if one is due.
    pub fn drawing(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if !self.slow.is_zero() {
            std::thread::sleep(self.slow);
        }
        if hit(&mut self.memory) {
            return Err(std::io::Error::from_raw_os_error(libc::ENOMEM).into());
        }
        if hit(&mut self.frame) {
            return Err("made to fail".into());
        }
        Ok(())
    }

    /// The fault for committing it, if one is due.
    pub fn sending(&mut self) -> std::io::Result<()> {
        if hit(&mut self.busy) {
            return Err(std::io::Error::from_raw_os_error(libc::EBUSY));
        }
        if hit(&mut self.commit) {
            return Err(std::io::Error::from_raw_os_error(libc::EINVAL));
        }
        Ok(())
    }
}

impl Minato {
    fn fault(&mut self, line: &str) {
        let (what, rest) = line.split_once(' ').unwrap_or((line, ""));
        let n: u32 = rest.parse().unwrap_or(0);
        let f = &mut self.faults;
        match what {
            "slow" => f.slow = Duration::from_millis(n as u64),
            "frame" => f.frame = n,
            "memory" => f.memory = n,
            "commit" => f.commit = n,
            "busy" => f.busy = n,
            "flip" => f.flip = n,
            "gpu" => (f.gpu, f.no_gpu) = (true, n),
            "gone" => crate::drm::card_gone(self),
            "back" => crate::drm::card_back(self, None),
            _ => eprintln!("minato: not a fault: {line}"),
        }
        self.redraw();
    }
}

pub fn listen(q: &mut Minato) -> Result<(), Box<dyn std::error::Error>> {
    if std::env::var_os("MINATO_ORDERS").is_none() {
        return Ok(());
    }
    let path = std::path::Path::new(&std::env::var("XDG_RUNTIME_DIR")?).join("minato-faults");
    let _ = std::fs::remove_file(&path);
    let c = std::ffi::CString::new(path.to_str().ok_or("XDG_RUNTIME_DIR is not valid UTF-8")?)?;
    // SAFETY: a plain call with a valid string.
    if unsafe { libc::mkfifo(c.as_ptr(), 0o600) } != 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    use std::os::unix::fs::OpenOptionsExt;
    let pipe = std::fs::OpenOptions::new().read(true).write(true).custom_flags(libc::O_NONBLOCK).open(&path)?;
    q.handle.insert_source(Generic::new(pipe, Interest::READ, Poll::Level), |_, pipe, q| {
        let mut buf = [0u8; 4096];
        // SAFETY: the file is read, never replaced or closed.
        let n = unsafe { pipe.get_mut() }.read(&mut buf).unwrap_or(0);
        String::from_utf8_lossy(&buf[..n]).lines().for_each(|l| q.fault(l.trim()));
        Ok(PostAction::Continue)
    })?;
    Ok(())
}
