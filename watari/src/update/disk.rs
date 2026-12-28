//! Files and folders, changed so that a power cut or a full disk never leaves half of one: copies,
//! exchanges and renames in one step. Nothing in here knows what a version is.

use super::*;
use std::io::ErrorKind;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::{fs, io};

/// Everything written so far is on the disk.
pub(super) fn settled() -> Done {
    if !cfg!(test) {
        unsafe { libc::sync() };
    }
    point()
}
pub(super) fn there(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok()
}
pub(super) fn sh(p: &Path) -> String {
    for_shell(&p.display().to_string())
}
pub(super) fn at<T>(p: &Path, r: io::Result<T>) -> Done<T> {
    r.map_err(|e| about(p, &e))
}
pub(super) fn gone(p: &Path) -> Done {
    let r = if fs::symlink_metadata(p).is_ok_and(|m| m.is_dir()) { fs::remove_dir_all(p) } else { fs::remove_file(p) };
    match r {
        Err(e) if !matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => Err(about(p, &e)),
        _ => Ok(()),
    }
}
pub(super) fn above(p: &Path) -> Done {
    p.parent().map_or(Ok(()), |dir| at(dir, fs::create_dir_all(dir)))
}
/// A name beside this one, for what is not whole yet.
pub(super) fn beside_it(p: &Path) -> PathBuf {
    p.with_file_name(format!(".{}.new", p.file_name().unwrap_or_default().to_string_lossy()))
}
fn renamed(from: &Path, to: &Path, how: libc::c_uint) -> io::Result<()> {
    let [from, to] = [from, to].map(|p| std::ffi::CString::new(p.as_os_str().as_encoded_bytes()));
    if unsafe { libc::renameat2(libc::AT_FDCWD, from?.as_ptr(), libc::AT_FDCWD, to?.as_ptr(), how) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}
/// Two files change places in one step.
pub(super) fn swapped(a: &Path, b: &Path) -> Done {
    at(b, renamed(a, b, libc::RENAME_EXCHANGE))
}
/// Never over something.
pub(super) fn moved(from: &Path, to: &Path) -> Done {
    above(to)?;
    at(to, renamed(from, to, libc::RENAME_NOREPLACE))
}
/// A name for what is somebody's own: this one with ".mine", which nothing has yet.
pub(super) fn mine(p: &Path) -> PathBuf {
    let name = |n: usize| {
        PathBuf::from(format!("{}.mine{}", p.display(), if n == 1 { String::new() } else { format!(".{n}") }))
    };
    (1..).map(name).find(|p| !there(p)).unwrap()
}
/// Copies a file in one step, with its mode and its date.
pub(super) fn copied(from: &Path, to: &Path) -> Done {
    let new = beside_it(to);
    above(to)?;
    let copy = || {
        fs::copy(from, &new)?;
        let f = fs::File::options().write(true).open(&new)?;
        f.set_modified(fs::metadata(from)?.modified()?)?;
        f.sync_all()?;
        fs::rename(&new, to)
    };
    copy().map_err(|e| {
        let _ = fs::remove_file(&new);
        about(to, &e)
    })
}
/// Copies a folder. Only plain files and folders: root does this with a folder of somebody else's.
pub(super) fn copied_all(from: &Path, to: &Path) -> Done {
    let kind = at(from, fs::symlink_metadata(from))?;
    if kind.is_dir() {
        at(to, fs::create_dir_all(to))?;
        at(to, fs::set_permissions(to, fs::Permissions::from_mode(0o755)))?;
        for e in at(from, fs::read_dir(from))? {
            let e = at(from, e)?;
            copied_all(&e.path(), &to.join(e.file_name()))?;
        }
        return Ok(());
    }
    if !kind.is_file() {
        return Err(format!("{} is no plain file", from.display()));
    }
    at(to, fs::copy(from, to))?;
    at(to, fs::set_permissions(to, fs::Permissions::from_mode(if kind.mode() & 0o111 == 0 { 0o644 } else { 0o755 })))
}
/// Every file below a folder, as paths from there.
pub(super) fn files(dir: &Path) -> Vec<PathBuf> {
    let (mut all, mut to_do) = (vec![], vec![dir.to_path_buf()]);
    while let Some(d) = to_do.pop() {
        for e in fs::read_dir(&d).into_iter().flatten().flatten() {
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                to_do.push(e.path())
            } else {
                all.push(e.path().strip_prefix(dir).unwrap().to_path_buf())
            }
        }
    }
    all.sort();
    all
}
