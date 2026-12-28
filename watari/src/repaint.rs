//! Tells the open terminals to take their new colours, and waits until they show them.
//!
//! Ghostty reads its config again when it gets a signal, and does not say when it is done. But it can
//! be seen: first it reads the file with the colours, then it draws, and then it rests. Whoever lets the
//! curtain go before (still.rs) uncovers a terminal that still has the old colours, and on a busy
//! machine that takes long enough to be seen.

use crate::util::{patience, runtime};
use std::ffi::CString;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::time::{Duration, Instant};
use std::{fs, thread};

/// Between two looks.
const APART: Duration = Duration::from_millis(8);
/// It rests once it has been found resting this often in a row. Between reading and drawing it waits
/// for the desktop's next frame, which is a rest too, but a shorter one.
const LOOKS: u32 = 5;

/// The terminals that have been told, and the watch on the file that they read.
pub struct Told {
    who: Vec<i32>,
    reads: Option<OwnedFd>,
}

/// Tells every Ghostty that `file` is new.
pub fn ghostty(file: &Path) -> Told {
    // Watched before they are told, or a quick one would have read it already.
    let reads = watch(file);
    let mut who = crate::theme::signal("ghostty", libc::SIGUSR2);
    // One of another session of the same user reads that session's file.
    who.retain(|p| here(*p));
    Told { who, reads }
}
fn here(pid: i32) -> bool {
    let line = format!("XDG_RUNTIME_DIR={}", runtime().display());
    fs::read(format!("/proc/{pid}/environ")).is_ok_and(|all| all.split(|b| *b == 0).any(|a| a == line.as_bytes()))
}

impl Told {
    /// Returns once the file has been read and all of them rest again. One that hangs, or that never rests
    /// because something is running in it, is not waited for any longer than this.
    pub fn wait(self) {
        let Some(reads) = self.reads.filter(|_| !self.who.is_empty()) else { return };
        // Several reads may arrive as one, so they are not counted. A terminal that has not come to it
        // yet has the signal and waits for a processor, so it does not rest.
        let end = Instant::now() + patience(600);
        while !read(&reads) && Instant::now() < end {
            thread::sleep(APART);
        }
        // A frame takes it a few milliseconds; drawn by the processor, without a graphics card, up to 250.
        let (mut looks, end) = (0, end.min(Instant::now() + patience(250)));
        while looks < LOOKS && Instant::now() < end {
            thread::sleep(APART);
            looks = if self.who.iter().all(|p| rests(*p)) { looks + 1 } else { 0 };
        }
    }
}

fn watch(file: &Path) -> Option<OwnedFd> {
    let path = CString::new(file.as_os_str().as_bytes()).ok()?;
    // SAFETY: a new descriptor is owned here, and the path ends with a zero.
    unsafe {
        let fd = Some(libc::inotify_init1(libc::IN_CLOEXEC | libc::IN_NONBLOCK)).filter(|fd| *fd >= 0)?;
        let fd = OwnedFd::from_raw_fd(fd);
        (libc::inotify_add_watch(fd.as_raw_fd(), path.as_ptr(), libc::IN_CLOSE_NOWRITE) >= 0).then_some(fd)
    }
}
/// Whether the file has been read since the last call.
fn read(reads: &OwnedFd) -> bool {
    let mut buf = [0u8; 1024];
    // SAFETY: it writes no more than the buffer holds.
    unsafe { libc::read(reads.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) > 0 }
}

/// Whether none of a process's threads runs or waits for a processor. So does one that has ended.
fn rests(pid: i32) -> bool {
    let Ok(threads) = fs::read_dir(format!("/proc/{pid}/task")) else { return true };
    threads.flatten().all(|t| !busy(&fs::read_to_string(t.path().join("stat")).unwrap_or_default()))
}
/// From a line of /proc/…/stat. The name before the state may itself have brackets and spaces.
fn busy(stat: &str) -> bool {
    stat.rsplit_once(") ").is_some_and(|(_, rest)| rest.starts_with(['R', 'D']))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};

    #[test]
    fn a_thread_is_busy_or_not() {
        assert!(busy("12 (ghostty) R 1 12"));
        assert!(busy("12 (a) S (b) D 1 12"));
        assert!(!busy("12 (R) S 1 12"));
        assert!(!busy(""), "it has ended meanwhile");
    }
    #[test]
    fn a_read_file_is_noticed() {
        let file = std::env::temp_dir().join(format!("watari-repaint-{}", std::process::id()));
        fs::write(&file, "colours").unwrap();
        let reads = watch(&file).unwrap();
        assert!(!read(&reads));
        fs::read(&file).unwrap();
        assert!(read(&reads));
        assert!(!read(&reads), "it is told once");
        let _ = fs::remove_file(file);
        assert!(watch(Path::new("/nowhere/at/all")).is_none());
    }
    #[test]
    fn it_waits_for_the_reading_and_the_rest_and_not_for_ever() {
        let file = std::env::temp_dir().join(format!("watari-repaint-wait-{}", std::process::id()));
        fs::write(&file, "colours").unwrap();
        let mut one = Command::new("sh")
            .args(["-c", "sleep 0.15; read a <\"$0\"; exec sleep 5"])
            .arg(&file)
            .stdin(Stdio::null())
            .spawn()
            .unwrap();
        let began = Instant::now();
        Told { reads: watch(&file), who: vec![one.id() as i32] }.wait();
        let took = began.elapsed();
        assert!(took >= Duration::from_millis(100), "it did not wait: {took:?}");
        // Nobody reads it now.
        let began = Instant::now();
        Told { reads: watch(&file), who: vec![one.id() as i32] }.wait();
        assert!(began.elapsed() < Duration::from_secs(2));
        let _ = (one.kill(), one.wait());
        // No terminal is open: there is nothing to wait for.
        let began = Instant::now();
        Told { reads: watch(&file), who: vec![] }.wait();
        assert!(began.elapsed() < Duration::from_millis(50));
        let _ = fs::remove_file(file);
    }
}
