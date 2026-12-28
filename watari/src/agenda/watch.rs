//! Prints "files" when a calendar changed and "clock" when the time or the time zone was
//! set or the machine woke up. In between it sleeps in poll().
use std::ffi::CString;
use std::io::{self, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::Instant;
use std::{fs, mem, ptr};

fn owned(fd: i32) -> io::Result<OwnedFd> {
    if fd < 0 { Err(io::Error::last_os_error()) } else { Ok(unsafe { OwnedFd::from_raw_fd(fd) }) }
}
/// A timer that ends centuries from now. The kernel cancels it when the clock is set or
/// the machine wakes up, and that is what we wait for.
fn arm(fd: &OwnedFd) {
    let far = libc::itimerspec {
        it_interval: unsafe { mem::zeroed() },
        it_value: libc::timespec { tv_sec: 1 << 33, tv_nsec: 0 },
    };
    unsafe {
        libc::timerfd_settime(
            fd.as_raw_fd(),
            libc::TFD_TIMER_ABSTIME | libc::TFD_TIMER_CANCEL_ON_SET,
            &far,
            ptr::null_mut(),
        )
    };
}
fn watcher() -> io::Result<OwnedFd> {
    owned(unsafe { libc::inotify_init1(libc::IN_CLOEXEC | libc::IN_NONBLOCK) })
}
struct Folders {
    fd: OwnedFd,
    /// Watches on the calendar folders.
    within: Vec<i32>,
    /// For a folder that does not exist yet: the watch on its nearest parent, and the name to
    /// wait for there.
    before: Vec<(i32, Vec<u8>)>,
}
impl Folders {
    fn new(data: &Path, own: &Path, roots: &[PathBuf]) -> io::Result<Folders> {
        let mut f = Folders { fd: watcher()?, within: vec![], before: vec![] };
        for root in roots.iter().map(PathBuf::as_path).chain(own.parent()) {
            if root.is_dir() {
                f.all(root, 4);
            } else if root.starts_with(data) {
                // It does not exist yet: watch the nearest parent that does.
                let mut below = root;
                while let Some(up) = below.parent().filter(|u| u.starts_with(data) || *u == data) {
                    if up.is_dir() {
                        if let (Some(wd), Some(name)) = (f.add(up), below.file_name()) {
                            f.before.push((wd, name.as_bytes().to_vec()));
                        }
                        break;
                    }
                    below = up;
                }
            }
        }
        // Our file may be a symlink to another folder.
        if let Some(dir) = fs::canonicalize(own).ok().and_then(|p| p.parent().map(Path::to_path_buf)) {
            f.within.extend(f.add(&dir));
        }
        Ok(f)
    }
    /// Only this name in this folder. A new time zone is a new /etc/localtime.
    fn only(dir: &Path, name: &str) -> io::Result<Folders> {
        let mut f = Folders { fd: watcher()?, within: vec![], before: vec![] };
        f.before.extend(f.add(dir).map(|wd| (wd, name.as_bytes().to_vec())));
        Ok(f)
    }
    fn add(&self, dir: &Path) -> Option<i32> {
        let path = CString::new(dir.as_os_str().as_bytes()).ok()?;
        let what = libc::IN_CLOSE_WRITE
            | libc::IN_MOVED_TO
            | libc::IN_MOVED_FROM
            | libc::IN_DELETE
            | libc::IN_CREATE
            | libc::IN_DELETE_SELF
            | libc::IN_ONLYDIR;
        Some(unsafe { libc::inotify_add_watch(self.fd.as_raw_fd(), path.as_ptr(), what) }).filter(|w| *w >= 0)
    }
    fn all(&mut self, dir: &Path, deep: usize) {
        self.within.extend(self.add(dir));
        if deep == 0 {
            return;
        }
        for e in fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = e.path();
            if e.file_type().is_ok_and(|t| t.is_dir() || t.is_symlink() && path.is_dir()) {
                self.all(&path, deep - 1);
            }
        }
    }
    /// Reads the waiting events, and returns whether any of them matters.
    fn changed(&self) -> bool {
        let mut buf = [0u64; 1024];
        let mut matters = false;
        loop {
            let n = unsafe { libc::read(self.fd.as_raw_fd(), buf.as_mut_ptr().cast(), size_of_val(&buf)) };
            if n <= 0 {
                return matters;
            }
            let bytes = unsafe { std::slice::from_raw_parts(buf.as_ptr().cast::<u8>(), n as usize) };
            let mut at = 0;
            let head = size_of::<libc::inotify_event>();
            while at + head <= bytes.len() {
                let e: libc::inotify_event = unsafe { ptr::read_unaligned(bytes[at..].as_ptr().cast()) };
                let name = bytes[at + head..at + head + e.len as usize].split(|c| *c == 0).next().unwrap_or(&[]);
                at += head + e.len as usize;
                let dir = e.mask & libc::IN_ISDIR != 0;
                matters |= e.mask & (libc::IN_Q_OVERFLOW | libc::IN_DELETE_SELF) != 0
                    || self.before.iter().any(|(wd, n)| *wd == e.wd && n == name)
                    || self.within.contains(&e.wd)
                        && (dir
                            || !name.starts_with(b".")
                                && e.mask & libc::IN_CREATE == 0
                                && (name.ends_with(b".ics") || name == b"color" || name == b"displayname"));
            }
        }
    }
}

pub fn run(data: &Path, own: &Path, roots: &[PathBuf]) -> io::Result<()> {
    // End with the island, even if it crashes.
    unsafe { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) };
    let clock = owned(unsafe { libc::timerfd_create(libc::CLOCK_REALTIME, libc::TFD_CLOEXEC | libc::TFD_NONBLOCK) })?;
    arm(&clock);
    let mut folders = Folders::new(data, own, roots)?;
    let zone = Folders::only(Path::new("/etc"), "localtime")?;
    let say = |what: &str| {
        let mut out = io::stdout().lock();
        writeln!(out, "{what}")?;
        out.flush()
    };
    say("ready")?;
    // Since when there is a change that was not printed yet.
    let mut pending: Option<Instant> = None;
    loop {
        let mut all = [&folders.fd, &clock, &zone.fd].map(|f| libc::pollfd {
            fd: f.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        });
        // A sync writes many files: wait for 200 ms of quiet, but at most a second.
        let wait = pending.map_or(-1, |since| 1000u128.saturating_sub(since.elapsed().as_millis()).min(200) as i32);
        let n = unsafe { libc::poll(all.as_mut_ptr(), 3, wait) };
        if n < 0 {
            let e = io::Error::last_os_error();
            if e.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Err(e);
        }
        if all[0].revents != 0 && folders.changed() {
            pending.get_or_insert_with(Instant::now);
        }
        if pending.is_some_and(|since| n == 0 || since.elapsed().as_millis() >= 1000) {
            pending = None;
            // There may be new folders to watch.
            folders = Folders::new(data, own, roots)?;
            say("files")?;
        }
        if all[1].revents != 0 {
            let mut n = 0u64;
            unsafe { libc::read(clock.as_raw_fd(), (&raw mut n).cast(), 8) };
            arm(&clock);
        }
        if all[1].revents != 0 || all[2].revents != 0 && zone.changed() {
            say("clock")?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_new_time_zone_is_seen() {
        let dir = std::env::temp_dir().join(format!("watari-zone-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let zone = Folders::only(&dir, "localtime").unwrap();
        fs::write(dir.join("resolv.conf"), "").unwrap();
        assert!(!zone.changed(), "anything else in /etc is of no interest");
        // As timedatectl does it.
        std::os::unix::fs::symlink("/usr/share/zoneinfo/Asia/Tokyo", dir.join("new")).unwrap();
        fs::rename(dir.join("new"), dir.join("localtime")).unwrap();
        assert!(zone.changed() && !zone.changed());
        fs::remove_dir_all(dir).unwrap();
    }
}
