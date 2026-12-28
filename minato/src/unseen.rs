//! Windows on hidden workspaces. A program draws when it gets a frame callback, and a window that nobody
//! sees gets none, so at rest it costs nothing. But then it would come back with its old picture for a
//! moment. So hidden windows get their callbacks for a while when there is something to draw for all of
//! them: after a change of theme here, before their own picture is taken in capture.rs, and when they
//! are asked for a new size in river/turn.rs. Windows under Watari's picture get them as well.

use crate::Minato;
use crate::river::Win;
use calloop::{
    Interest, Mode as Poll, PostAction,
    generic::Generic,
    timer::{TimeoutAction, Timer},
};
use smithay::desktop::{PopupManager, layer_map_for_output, utils::send_frames_surface_tree};
use std::ffi::CString;
use std::io::Read;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;
use std::time::Duration;
use wayland_server::protocol::wl_surface::WlSurface;

/// How long hidden windows may draw after a change of theme. A terminal has the colours at once, but
/// what runs in it, such as Neovim, takes them a moment later.
const LASTS: Duration = Duration::from_secs(3);
/// Between two frames of a hidden window.
const APART: Duration = Duration::from_millis(100);
/// The same for a window under Watari's picture: it is asked to close there, and one that draws with
/// OpenGL hears of it only after its next callback.
const BENEATH: Duration = Duration::from_millis(20);

/// What Watari calls its picture of a desktop (watari/src/still.rs).
pub const CURTAIN: &str = "island-curtain";

/// The files that Watari writes with every theme and accent, in $XDG_STATE_HOME/xw.
const FILES: [&[u8]; 2] = [b"theme", b"accent"];

/// The file names in what inotify has written.
fn names(mut events: &[u8]) -> Vec<&[u8]> {
    let mut all = vec![];
    // wd, mask, cookie and length, four bytes each, then the name, filled up with zeros
    while let Some((head, rest)) = events.split_at_checked(16) {
        let long = u32::from_ne_bytes([head[12], head[13], head[14], head[15]]) as usize;
        let Some((name, next)) = rest.split_at_checked(long) else { break };
        all.push(name.split(|b| *b == 0).next().unwrap_or_default());
        events = next;
    }
    all
}

/// Hears of every change of theme or accent.
pub fn listen(q: &mut Minato) -> Result<(), Box<dyn std::error::Error>> {
    let base = std::env::var_os("XDG_STATE_HOME").filter(|p| !p.is_empty()).map(PathBuf::from);
    let Some(base) = base.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/state"))) else {
        return Ok(());
    };
    // Watari may write its first file later, and replaces each whole. So the folder is watched.
    let folder = base.join("xw");
    std::fs::create_dir_all(&folder)?;
    let name = CString::new(folder.as_os_str().as_bytes())?;
    // SAFETY: plain calls with a valid string; the new descriptor is owned here and nowhere else.
    let watch = unsafe {
        let fd = libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC);
        if fd < 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        let fd = OwnedFd::from_raw_fd(fd);
        if libc::inotify_add_watch(fd.as_raw_fd(), name.as_ptr(), libc::IN_MOVED_TO | libc::IN_CLOSE_WRITE) < 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        std::fs::File::from(fd)
    };
    q.handle.insert_source(Generic::new(watch, Interest::READ, Poll::Level), |_, watch, q| {
        let (mut events, mut new) = ([0u8; 4096], false);
        // SAFETY: the file is read, never replaced or closed.
        while let Ok(n @ 1..) = unsafe { watch.get_mut() }.read(&mut events) {
            new |= names(&events[..n]).iter().any(|n| FILES.contains(n));
        }
        if new {
            q.hidden_may_draw();
        }
        Ok(PostAction::Continue)
    })?;
    Ok(())
}

impl Minato {
    /// Whether no screen shows the window.
    pub fn is_unseen(&self, w: &Win) -> bool {
        w.mapped && !(w.visible() && self.heads[self.head_of(w.goal())].lit())
    }

    /// Sends a window the frame callbacks it waits for, whether it is seen or not.
    pub fn call(&self, top: &WlSurface, home: usize) {
        let (now, output) = (self.clock.now(), &self.heads[home].output);
        let popups = PopupManager::popups_for_surface(top).map(|(p, _)| p.wl_surface().clone());
        for s in std::iter::once(top.clone()).chain(popups) {
            send_frames_surface_tree(&s, output, now, None, |_, _| Some(output.clone()));
        }
    }

    /// The same for all hidden windows that `which` holds for.
    pub fn call_hidden(&self, which: impl Fn(&Win) -> bool) {
        for w in self.river.wins.iter().filter(|w| which(w) && self.is_unseen(w)) {
            self.call(w.top.wl_surface(), self.head_of(w.goal()));
        }
    }

    /// Watari's picture lies over the desktop. Over the old one it is solid: no window under it is
    /// painted, but each may go on drawing, or it would take a second to close.
    pub fn beneath_may_draw(&mut self) {
        if std::mem::replace(&mut self.beneath_draws, true) {
            return; // the timer runs already
        }
        let begun = self.handle.insert_source(Timer::from_duration(BENEATH), |_, _, q: &mut Minato| {
            let up = |h: &crate::head::Head| layer_map_for_output(&h.output).layers().any(|l| l.namespace() == CURTAIN);
            if !q.heads.iter().any(up) {
                q.beneath_draws = false;
                return TimeoutAction::Drop;
            }
            for w in q.river.wins.iter().filter(|w| w.mapped && !q.is_unseen(w)) {
                if !q.is_painted(w.top.wl_surface()) {
                    q.call(w.top.wl_surface(), q.head_of(w.goal()));
                }
            }
            TimeoutAction::ToDuration(BENEATH)
        });
        self.beneath_draws = begun.is_ok();
    }

    /// Lets hidden windows draw until `LASTS` from now.
    fn hidden_may_draw(&mut self) {
        let now: Duration = self.clock.now().into();
        if self.hidden_draw_until.replace(now + LASTS).is_some() {
            return; // the timer runs already
        }
        let begun = self.handle.insert_source(Timer::immediate(), |_, _, q: &mut Minato| {
            q.call_hidden(|_| true);
            if q.hidden_draw_until.is_some_and(|until| Duration::from(q.clock.now()) < until) {
                return TimeoutAction::ToDuration(APART);
            }
            q.hidden_draw_until = None;
            TimeoutAction::Drop
        });
        if begun.is_err() {
            self.hidden_draw_until = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_are_found() {
        let event = |name: &[u8], long: usize| {
            let mut e = vec![0; 12];
            e.extend((long as u32).to_ne_bytes());
            e.extend(name);
            e.resize(16 + long, 0);
            e
        };
        let mut two = event(b"wish", 16);
        two.extend(event(b"theme", 16));
        assert_eq!(names(&two), [b"wish".as_slice(), b"theme"]);
        assert_eq!(names(&two[..40]), [b"wish"]);
        assert!(names(&[]).is_empty());
    }
}
