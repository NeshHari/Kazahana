//! Cleans up after islands that ended with their desktop. Each crossing leaves a folder of some
//! 150 KB, with the island's log, in $XDG_RUNTIME_DIR/quickshell, which is memory. Quickshell
//! removes its own only when it ends normally, and not when its desktop goes first.
//!
//! And keeps Watari itself small, which runs for as long as the session does (`small`).

use crate::util::runtime;
use std::fs;
use std::os::fd::AsRawFd;
use std::path::Path;

/// The last few logs stay, in case one of them crashed.
const KEPT: usize = 3;

/// Called when a crossing is done and nobody waits for anything.
pub fn sweep() {
    islands(&runtime().join("quickshell"));
}

/// Called before there are threads. A crossing uses many for a moment. The C library would give each a
/// heap of its own, 2 MB from its first byte on, and keep them all: whenever a few more ran at once
/// than ever before, Watari grew for good. All of them share one here, as none of them needs it often.
pub fn small() {
    // SAFETY: only sets numbers. With the second one the pictures go back as soon as they are not needed:
    // the C library would come to keep them, 14 MB, once it had seen a few.
    unsafe {
        libc::mallopt(libc::M_ARENA_MAX, 1);
        libc::mallopt(libc::M_MMAP_THRESHOLD, 256 << 10)
    };
}

/// Every running Quickshell holds a lock on its folder.
fn runs(folder: &Path) -> bool {
    let Ok(file) = fs::OpenOptions::new().read(true).write(true).open(folder.join("instance.lock")) else {
        return folder.join("instance.lock").exists();
    };
    let mut lock: libc::flock = unsafe { std::mem::zeroed() };
    lock.l_type = libc::F_WRLCK as _;
    unsafe {
        libc::fcntl(file.as_raw_fd(), libc::F_GETLK, &mut lock) != 0 || lock.l_type != libc::F_UNLCK as libc::c_short
    }
}
fn islands(all: &Path) {
    let when = |p: &Path| fs::metadata(p).and_then(|m| m.modified()).ok();
    let mut dead: Vec<_> = fs::read_dir(all.join("by-id"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join("instance.lock").exists() && !runs(p))
        .collect();
    dead.sort_by_key(|p| when(p));
    dead.truncate(dead.len().saturating_sub(KEPT));
    for folder in dead {
        let _ = fs::remove_dir_all(folder);
    }
    // The links by process and by shell that now lead nowhere.
    let shells = fs::read_dir(all.join("by-shell")).into_iter().flatten().flatten().map(|e| e.path());
    for link in shells.chain([all.join("by-pid")]).flat_map(|d| fs::read_dir(d).into_iter().flatten().flatten()) {
        if link.file_type().is_ok_and(|t| t.is_symlink()) && !link.path().exists() {
            let _ = fs::remove_file(link.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_dead_go_and_the_last_few_stay() {
        let all = std::env::temp_dir().join(format!("watari-leftovers-{}", std::process::id()));
        let _ = fs::remove_dir_all(&all);
        fs::create_dir_all(all.join("by-pid")).unwrap();
        let folder = |n: usize| all.join("by-id").join(format!("island{n}"));
        for n in 0..6 {
            fs::create_dir_all(folder(n)).unwrap();
            fs::write(folder(n).join("instance.lock"), "x").unwrap();
            let old = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1000 + n as u64);
            fs::File::open(folder(n)).unwrap().set_modified(old).unwrap();
            std::os::unix::fs::symlink(folder(n), all.join("by-pid").join(n.to_string())).unwrap();
        }
        // The oldest still runs. Locks belong to a process, so another process has to hold it.
        let held = std::ffi::CString::new(folder(0).join("instance.lock").to_str().unwrap()).unwrap();
        let mut told = [0; 2];
        let child = unsafe {
            libc::pipe(told.as_mut_ptr());
            let child = libc::fork();
            if child == 0 {
                let mut lock: libc::flock = std::mem::zeroed();
                lock.l_type = libc::F_WRLCK as _;
                libc::fcntl(libc::open(held.as_ptr(), libc::O_RDWR), libc::F_SETLK, &lock);
                libc::write(told[1], c"y".as_ptr().cast(), 1);
                libc::sleep(20);
                libc::_exit(0);
            }
            libc::read(told[0], [0u8; 1].as_mut_ptr().cast(), 1);
            child
        };
        islands(&all);
        unsafe {
            libc::kill(child, libc::SIGKILL);
            libc::waitpid(child, std::ptr::null_mut(), 0)
        };
        let here: Vec<usize> = (0..6).filter(|n| folder(*n).exists()).collect();
        assert_eq!(here, [0, 3, 4, 5]);
        assert_eq!(fs::read_dir(all.join("by-pid")).unwrap().count(), 4);
        fs::remove_dir_all(all).unwrap();
    }
}
