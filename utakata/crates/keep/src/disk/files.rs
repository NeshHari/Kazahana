//! The folder of the notes and single files in it: how they are made, told apart and moved so that
//! nothing is overwritten. Nothing here knows what is in a note.
use crate::{Id, name};
use rustix::{
    fs::{AtFlags, CWD, RenameFlags, linkat, renameat_with},
    io::Errno,
};
use std::{
    ffi::OsStr,
    fs::{self, File as Handle, Metadata},
    io::{self, Write},
    os::{
        fd::AsRawFd,
        unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt},
    },
    path::{Path, PathBuf},
    sync::{
        Mutex, MutexGuard,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, UNIX_EPOCH},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Place {
    Here,
    Thrown,
}

pub struct Dirs {
    pub top: PathBuf,
    pub utakata: PathBuf,
    pub thrown: PathBuf,
    pub past: PathBuf,
    pub tmp: PathBuf,
    pub files: PathBuf,
    pub machine: String,
    known: Mutex<(u64, u64)>,
}

impl Dirs {
    pub fn new(top: &Path, machine: &str) -> Dirs {
        let utakata = top.join(".utakata");
        Dirs {
            top: top.into(),
            thrown: utakata.join("thrown"),
            past: utakata.join("past"),
            tmp: utakata.join("tmp"),
            files: top.join("files"),
            utakata,
            machine: machine.into(),
            known: Mutex::default(),
        }
    }
    pub fn of(&self, place: Place) -> &Path {
        if place == Place::Here { &self.top } else { &self.thrown }
    }
    /// Creates the folders inside, but never the notes' folder itself: if that is missing, it may
    /// be on a disk that is not plugged in.
    pub fn ready(&self) -> io::Result<()> {
        if !self.there() {
            return Err(io::ErrorKind::NotFound.into());
        }
        if !self.utakata.is_dir() {
            make(&self.utakata)?;
            fs::write(self.utakata.join(".gitignore"), "/tmp\n")?;
        }
        for d in [&self.thrown, &self.past, &self.tmp] {
            make(d)?
        }
        Ok(())
    }
    /// Is this still the folder with the notes? Not if an empty one stands in its place, nor if
    /// there is `.utakata` but no note: somebody asked for the notes while the disk was away.
    pub fn there(&self) -> bool {
        let Ok(m) = fs::metadata(&self.top) else { return false };
        let mut known = lock(&self.known);
        if *known != (m.dev(), m.ino()) {
            let notes = || {
                [&self.top, &self.thrown]
                    .iter()
                    .any(|d| fs::read_dir(d).into_iter().flatten().flatten().any(|e| name::is_note(&e.file_name())))
            };
            if *known != (0, 0) && (!self.utakata.is_dir() || m.ino() != known.1 && !notes()) {
                return false;
            }
            *known = (m.dev(), m.ino());
        }
        m.is_dir()
    }
    /// Device and inode of the notes' folder when it was last there. Another inode is another
    /// folder; with another device alone, it may be the same disk mounted again.
    pub fn which(&self) -> (u64, u64) {
        *lock(&self.known)
    }
    /// Only one Utakata at a time, for files that are read, changed and written back. The lock lies
    /// in `tmp`, which nobody watches.
    pub fn alone(&self) -> io::Result<Handle> {
        let f =
            fs::OpenOptions::new().create(true).truncate(false).write(true).mode(0o600).open(self.tmp.join("lock"))?;
        f.lock()?;
        Ok(f)
    }
    pub fn past_of(&self, id: &str) -> PathBuf {
        self.past.join(id)
    }
    pub fn beside(&self, id: &str) -> PathBuf {
        static N: AtomicU64 = AtomicU64::new(0);
        self.tmp.join(format!("{id}.{}.{}.{}", self.machine, std::process::id(), N.fetch_add(1, Ordering::Relaxed)))
    }
}

pub fn make(dir: &Path) -> io::Result<()> {
    fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)
}

/// A thread that panicked must not take the notes with it.
pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Tells whether a file is still the one that was read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stamp {
    pub ino: u64,
    pub size: u64,
    pub written: (i64, i64),
    pub touched: (i64, i64),
}
impl Stamp {
    pub fn of(m: &Metadata) -> Stamp {
        Stamp {
            ino: m.ino(),
            size: m.size(),
            written: (m.mtime(), m.mtime_nsec()),
            touched: (m.ctime(), m.ctime_nsec()),
        }
    }
    /// So close together that the later writer cannot have seen the other's text.
    pub fn at_once(&self, o: &Stamp) -> bool {
        ((self.touched.0 - o.touched.0) * 1_000_000_000 + self.touched.1 - o.touched.1).abs() < 10_000_000
    }
    /// Moving a file changes its ctime but not its text.
    pub(super) fn same_text(&self, o: &Stamp) -> bool {
        (self.ino, self.size, self.written) == (o.ino, o.size, o.written)
    }
}
pub fn stamp(path: &Path) -> io::Result<Stamp> {
    fs::symlink_metadata(path).map(|m| Stamp::of(&m))
}

pub(super) fn sync_dir(d: &Path) -> io::Result<()> {
    Handle::open(d)?.sync_all()
}

/// Whether any program has the file open for writing. False where the system cannot tell.
pub fn in_use(path: &Path) -> bool {
    // From fcntl.h; the crate leaves it out.
    const F_SETSIG: i32 = 10;
    let Ok(f) = Handle::open(path) else { return false };
    // A read lease is refused while the file is open for writing. A lease that is granted could be
    // broken before we close the file, and the signal for that would kill us by default: SIGURG is
    // ignored.
    unsafe {
        libc::fcntl(f.as_raw_fd(), F_SETSIG, libc::SIGURG) != -1
            && libc::fcntl(f.as_raw_fd(), libc::F_SETLEASE, libc::F_RDLCK) == -1
            && io::Error::last_os_error().kind() == io::ErrorKind::WouldBlock
    }
}

/// Moves a file to a free name.
fn link_new(from: &Path, to: &Path) -> io::Result<()> {
    // If the link fails, do not rename instead: a file can appear there even after a check, and
    // would be overwritten.
    linkat(CWD, from, CWD, to, AtFlags::empty())?;
    fs::remove_file(from)
}

pub fn put_new(from: &Path, to: &Path) -> io::Result<()> {
    #[cfg(test)]
    if UNABLE.lock().unwrap().iter().any(|d| to.starts_with(d)) {
        return Err(Errno::PERM.into());
    }
    match renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE) {
        Err(Errno::INVAL | Errno::NOSYS) => link_new(from, to),
        r => Ok(r?),
    }
}
/// Folders of the tests that act like a disk that has neither this way of renaming nor links.
#[cfg(test)]
pub static UNABLE: std::sync::Mutex<Vec<std::path::PathBuf>> = std::sync::Mutex::new(vec![]);

/// Puts a file back that was taken away a moment ago. Where that cannot be done without the risk of replacing another,
/// as on some network folders, a note that is back counts for more.
pub fn put_back(from: &Path, to: &Path) -> io::Result<()> {
    match put_new(from, to) {
        Err(_) if fs::symlink_metadata(to).is_err_and(|e| e.kind() == io::ErrorKind::NotFound) => fs::rename(from, to),
        r => r,
    }
}

#[test]
fn an_unsupported_move_keeps_the_old_folder() {
    let root = std::env::temp_dir().join(format!("utakata-no-replace-{}", std::process::id()));
    let (old, new) = (root.join("old"), root.join("new"));
    fs::create_dir(&root).unwrap();
    fs::create_dir(&old).unwrap();
    fs::write(old.join("note"), b"ours").unwrap();
    assert!(link_new(&old, &new).is_err());
    assert_eq!(fs::read(old.join("note")).unwrap(), b"ours");
    assert!(!new.exists());
    fs::remove_dir_all(root).unwrap();
}

/// Writes a new file and syncs it.
pub fn write_new(path: &Path, bytes: &[u8], at: Option<u64>, mode: Option<u32>) -> io::Result<(Handle, Stamp)> {
    let mut f = fs::OpenOptions::new().create_new(true).write(true).mode(0o600).open(path)?;
    let r = (|| {
        f.write_all(bytes)?;
        if let Some(m) = mode {
            f.set_permissions(fs::Permissions::from_mode(m & 0o777))?
        }
        if let Some(at) = at {
            f.set_modified(UNIX_EPOCH + Duration::from_millis(at))?
        }
        f.sync_all()?;
        // Opened again read-only: closing a writable handle in the folder would look like a change
        // by others.
        let f = Handle::open(path)?;
        let s = Stamp::of(&f.metadata()?);
        Ok((f, s))
    })();
    match r {
        Ok(r) => Ok(r),
        Err(e) => {
            let _ = fs::remove_file(path);
            Err(e)
        }
    }
}

pub fn left_behind(name: &OsStr, machine: &str) -> Option<Id> {
    let mut parts = name.to_str()?.split('.');
    let (id, m, pid) = (parts.next()?, parts.next()?, parts.next()?);
    (m == machine && pid.parse::<u32>().ok()? != std::process::id() && !Path::new("/proc").join(pid).exists())
        .then(|| id.into())
}
