//! Into the trash and back, by freedesktop.org's trash specification. Nothing is
//! deleted or copied here: a file is moved in one step, or it stays where it is.

use super::percent;
use std::ffi::{CString, OsString};
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, ErrorKind, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::{mem, path};

fn c_path(p: &Path) -> io::Result<CString> {
    Ok(CString::new(p.as_os_str().as_bytes())?)
}
/// Moves a file, but never over another.
fn shift(from: &Path, to: &Path) -> io::Result<()> {
    let (from, to) = (c_path(from)?, c_path(to)?);
    let done =
        unsafe { libc::renameat2(libc::AT_FDCWD, from.as_ptr(), libc::AT_FDCWD, to.as_ptr(), libc::RENAME_NOREPLACE) };
    if done == 0 {
        return Ok(());
    }
    let e = io::Error::last_os_error();
    // Some network drives do not support RENAME_NOREPLACE.
    if e.raw_os_error() == Some(libc::EINVAL) {
        Err(io::Error::new(
            ErrorKind::Unsupported,
            "this drive cannot move a file without the risk of writing over another",
        ))
    } else {
        Err(e)
    }
}
/// Which mount a folder is on: a file can only be moved within one.
fn mount(dir: &Path) -> io::Result<u64> {
    let dir = c_path(dir)?;
    let mut s: libc::statx = unsafe { mem::zeroed() };
    let done = unsafe { libc::statx(libc::AT_FDCWD, dir.as_ptr(), 0, libc::STATX_MNT_ID, &mut s) };
    if done == 0 { Ok(s.stx_mnt_id) } else { Err(io::Error::last_os_error()) }
}
/// The topmost folder of the mount that `dir` is on.
fn top(dir: &Path) -> io::Result<PathBuf> {
    let own = mount(dir)?;
    let mut top = dir;
    while let Some(up) = top.parent() {
        if mount(up)? != own {
            break;
        }
        top = up;
    }
    Ok(top.to_path_buf())
}

/// "name 2.ext" for the second file of that name, at most `most` bytes long.
fn numbered(name: &str, folder: bool, n: u32, most: usize) -> String {
    let (stem, ext) = match name.rfind('.') {
        Some(at) if at > 0 && !folder && name.len() - at < 32 => name.split_at(at),
        _ => (name, ""),
    };
    let more = if n == 1 { ext.to_string() } else { format!(" {n}{ext}") };
    let mut end = stem.len().min(most.saturating_sub(more.len()));
    while !stem.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}{more}", &stem[..end])
}
/// Local time, in the format of the trash.
fn now() -> String {
    let mut t: libc::tm = unsafe { mem::zeroed() };
    let now = (crate::util::now_ms() / 1000) as libc::time_t;
    unsafe { libc::localtime_r(&now, &mut t) };
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        t.tm_year + 1900,
        t.tm_mon + 1,
        t.tm_mday,
        t.tm_hour,
        t.tm_min,
        t.tm_sec
    )
}

fn make_dir(dir: &Path) -> io::Result<()> {
    DirBuilder::new().recursive(true).mode(0o700).create(dir)
}
/// A folder that stays open through the rename and the cleanup, so that a link put in its
/// place meanwhile changes nothing.
struct Directory(fs::File);
impl Directory {
    fn open(path: &Path) -> io::Result<Self> {
        let file = OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW).open(path)?;
        if file.metadata()?.uid() != unsafe { libc::getuid() } {
            return Err(ErrorKind::PermissionDenied.into());
        }
        Ok(Self(file))
    }
    fn path(&self) -> PathBuf {
        PathBuf::from(format!("/proc/self/fd/{}", self.0.as_raw_fd()))
    }
}

/// Moves a file into a trash, with a note of where it was. The note is made
/// first: it reserves the name.
fn into(trash: &Path, file: &Path, was: &Path) -> io::Result<PathBuf> {
    make_dir(trash)?;
    let root = Directory::open(trash)?;
    let sub = |name: &str| {
        let path = root.path().join(name);
        make_dir(&path)?;
        Directory::open(&path)
    };
    let (files, notes) = (sub("files")?, sub("info")?);
    let name = file.file_name().and_then(|n| n.to_str()).ok_or(ErrorKind::InvalidFilename)?;
    let folder = fs::symlink_metadata(file)?.is_dir();
    for n in 1..=100_000 {
        let name = numbered(name, folder, n, 255 - ".trashinfo".len());
        let (to, note) = (files.path().join(&name), notes.path().join(format!("{name}.trashinfo")));
        let mut text = match OpenOptions::new().write(true).create_new(true).mode(0o600).open(&note) {
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            other => other?,
        };
        let moved = write!(text, "[Trash Info]\nPath={}\nDeletionDate={}\n", percent(was), now())
            .and_then(|()| shift(file, &to));
        match moved {
            Ok(()) => return Ok(trash.join("files").join(name)),
            Err(e) => {
                let _ = fs::remove_file(&note);
                if e.kind() != ErrorKind::AlreadyExists {
                    return Err(e);
                }
            }
        }
    }
    Err(io::Error::other("no free name in it"))
}

/// Whether this is a folder of ours and not a link: on a drive that others can
/// write to, somebody may have put one there.
fn is_ours(dir: &Path) -> bool {
    fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir() && m.uid() == unsafe { libc::getuid() })
}
/// The trash of another drive.
fn trash_of(top: &Path) -> io::Result<PathBuf> {
    let me = unsafe { libc::getuid() };
    let shared = top.join(".Trash");
    let sticky = fs::symlink_metadata(&shared).is_ok_and(|m| m.is_dir() && m.permissions().mode() & 0o1000 != 0);
    let own = if sticky { shared.join(me.to_string()) } else { top.join(format!(".Trash-{me}")) };
    match DirBuilder::new().mode(0o700).create(&own) {
        Err(e) if e.kind() != ErrorKind::AlreadyExists => Err(e),
        _ if is_ours(&own) => Ok(own),
        _ => Err(io::Error::other(format!("{} is not yours", own.display()))),
    }
}
fn home_trash() -> PathBuf {
    let data = crate::util::var("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| crate::util::home().join(".local/share"));
    data.join("Trash")
}

pub fn bin(file: &Path) -> Result<PathBuf, String> {
    put(file, &home_trash())
}
fn put(file: &Path, home: &Path) -> Result<PathBuf, String> {
    let failed = |e: io::Error| format!("{} could not be put in the bin: {e}", file.display());
    // A link itself is moved, not what it leads to.
    fs::symlink_metadata(file).map_err(failed)?;
    let file = path::absolute(file).map_err(failed)?;
    let (Some(dir), Some(name)) = (file.parent(), file.file_name()) else {
        return Err(failed(ErrorKind::InvalidFilename.into()));
    };
    let dir = dir.canonicalize().map_err(failed)?;
    let real = dir.join(name);
    if home.starts_with(&real) || real.starts_with(home) {
        return Err(format!("{} is the bin", file.display()));
    }
    let there = home.ancestors().find(|p| p.exists()).unwrap_or(Path::new("/"));
    let own = mount(&dir).map_err(failed)?;
    if mount(there).map_err(failed)? == own {
        let was = if file.components().any(|c| c == Component::ParentDir) { &real } else { &file };
        return into(home, &real, was).map_err(failed);
    }
    let top = top(&dir).map_err(failed)?;
    let was = real.strip_prefix(&top).unwrap_or(&real);
    trash_of(&top).and_then(|t| into(&t, &real, was)).map_err(failed)
}

fn plain(text: &str) -> OsString {
    let b = text.as_bytes();
    let hex = |at: usize| {
        b.get(at..at + 2)
            .and_then(|h| std::str::from_utf8(h).ok())
            .filter(|h| !h.starts_with('+'))
            .and_then(|h| u8::from_str_radix(h, 16).ok())
    };
    let (mut out, mut at) = (vec![], 0);
    while at < b.len() {
        let code = if b[at] == b'%' { hex(at + 1) } else { None };
        out.push(code.unwrap_or(b[at]));
        at += if code.is_some() { 3 } else { 1 };
    }
    OsString::from_vec(out)
}
/// Where a file was, from its note. On another drive the path starts at the top of the drive.
fn was(trash: &Path, note: &str) -> Option<PathBuf> {
    let path = PathBuf::from(plain(note.lines().find_map(|l| l.strip_prefix("Path="))?));
    if path.is_absolute() {
        return Some(path);
    }
    let up = trash.parent()?;
    let top = if up.file_name().is_some_and(|n| n == ".Trash") { up.parent()? } else { up };
    path.components().all(|c| matches!(c, Component::Normal(_))).then(|| top.join(path))
}

pub fn back(binned: &Path) -> Result<PathBuf, String> {
    let failed = |e: io::Error| format!("{} could not be put back: {e}", binned.display());
    let binned = path::absolute(binned).map_err(failed)?;
    let lost = || format!("It is not known where {} was", binned.display());
    let files = binned.parent().filter(|f| f.file_name().is_some_and(|n| n == "files")).ok_or_else(lost)?;
    let trash = files.parent().ok_or_else(lost)?;
    let root = Directory::open(trash).map_err(failed)?;
    let files = Directory::open(&root.path().join("files")).map_err(failed)?;
    let metadata_error = |e: io::Error| if e.kind() == ErrorKind::NotFound { lost() } else { failed(e) };
    let notes = Directory::open(&root.path().join("info")).map_err(metadata_error)?;
    let mut name = binned.file_name().ok_or_else(lost)?.to_owned();
    let binned = files.path().join(&name);
    let folder = fs::symlink_metadata(&binned).map_err(failed)?.is_dir();
    name.push(".trashinfo");
    let note = notes.path().join(name);
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(&note)
        .map_err(metadata_error)?;
    let meta = file.metadata().map_err(failed)?;
    if !meta.is_file() || meta.uid() != unsafe { libc::getuid() } {
        return Err(lost());
    }
    let mut text = String::new();
    file.take(65537).read_to_string(&mut text).map_err(failed)?;
    if text.len() > 65536 {
        return Err(lost());
    }
    let to = was(trash, &text).ok_or_else(lost)?;
    let (Some(dir), Some(name)) = (to.parent(), to.file_name().and_then(|n| n.to_str())) else { return Err(lost()) };
    fs::create_dir_all(dir).map_err(failed)?;
    for n in 1..=100_000 {
        let to = dir.join(numbered(name, folder, n, 255));
        match shift(&binned, &to) {
            Ok(()) => {
                if fs::symlink_metadata(&note).is_ok_and(|m| (m.dev(), m.ino()) == (meta.dev(), meta.ino())) {
                    let _ = fs::remove_file(&note);
                }
                return Ok(to);
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(failed(e)),
        }
    }
    Err(failed(io::Error::other("no free name there")))
}

#[cfg(test)]
mod tests {
    use super::super::tests::Temp;
    use super::*;

    fn note(binned: &Path) -> PathBuf {
        let name = format!("{}.trashinfo", binned.file_name().unwrap().to_str().unwrap());
        binned.parent().unwrap().parent().unwrap().join("info").join(name)
    }

    #[test]
    fn linked_trash_directories_are_not_used() {
        use std::os::unix::fs::symlink;
        for part in ["info", "files"] {
            let t = Temp::new();
            let trash = t.0.join("Trash");
            let file = t.file("a", b"mine");
            let binned = put(&file, &trash).unwrap();
            let moved = t.0.join("elsewhere");
            fs::rename(trash.join(part), &moved).unwrap();
            symlink(&moved, trash.join(part)).unwrap();
            assert!(back(&binned).is_err());
            assert!(trash.join("info/a.trashinfo").is_file() && binned.is_file() && !file.exists());
            let other = t.file("b", b"other");
            assert!(put(&other, &trash).is_err() && other.exists());
        }
    }

    #[test]
    fn damaged_fields() {
        crate::util::broken(&["x/%2e%2e/name"], |s| {
            let _ = plain(s);
            if !Path::new(&plain(s)).is_absolute()
                && !s.contains('\n')
                && let Some(p) = was(Path::new("/disk/.Trash-1"), &format!("Path={s}"))
            {
                assert!(p.starts_with("/disk") && !p.components().any(|c| c == Component::ParentDir));
            }
        });
    }
    #[test]
    fn there_and_back_with_odd_names() {
        let t = Temp::new();
        let trash = t.0.join("data/Trash");
        let long = format!("{}.png", "ü".repeat(125));
        for name in [
            "a b.png",
            "100%.png",
            "%41.png",
            "\"it's\".pdf",
            "Überweisung.pdf",
            "two\nlines.txt",
            "-rf",
            "a=b;c",
            ".tar",
            long.as_str(),
        ] {
            let file = t.file(&format!("Down loads/{name}"), name.as_bytes());
            let binned = put(&file, &trash).unwrap();
            assert!(!file.exists() && binned.starts_with(trash.join("files")), "{name}");
            let text = fs::read_to_string(note(&binned)).unwrap();
            let lines: Vec<&str> = text.lines().collect();
            assert_eq!(
                (lines.len(), lines[0], lines[1]),
                (3, "[Trash Info]", format!("Path={}", percent(&file)).as_str())
            );
            assert!(lines[2].len() == "DeletionDate=2026-12-23T15:04:05".len(), "{}", lines[2]);
            assert_eq!(back(&binned).unwrap(), file);
            assert_eq!(fs::read(&file).unwrap(), name.as_bytes());
            assert!(!note(&binned).exists() && !binned.exists());
        }
        assert_eq!(fs::metadata(&trash).unwrap().permissions().mode() & 0o777, 0o700);
    }
    #[test]
    fn never_over_another() {
        let t = Temp::new();
        let trash = t.0.join("Trash");
        let mut binned = vec![];
        for what in ["one", "two", "three"] {
            binned.push(put(&t.file("d/a.txt", what.as_bytes()), &trash).unwrap());
        }
        assert_eq!(
            binned.iter().map(|b| b.file_name().unwrap().to_str().unwrap()).collect::<Vec<_>>(),
            ["a.txt", "a 2.txt", "a 3.txt"]
        );
        // A file without a note is in the way as well, and is left alone.
        fs::write(trash.join("files/b.txt"), "stray").unwrap();
        assert!(put(&t.file("d/b.txt", b"x"), &trash).unwrap().ends_with("b 2.txt"));
        assert_eq!(fs::read_dir(trash.join("info")).unwrap().count(), 4);
        // Back, with a new one in its place, and with its folder gone.
        t.file("d/a.txt", b"new");
        assert_eq!(back(&binned[0]).unwrap(), t.0.join("d/a 2.txt"));
        assert_eq!(
            (fs::read(t.0.join("d/a.txt")).unwrap(), fs::read(t.0.join("d/a 2.txt")).unwrap()),
            (b"new".to_vec(), b"one".to_vec())
        );
        fs::remove_dir_all(t.0.join("d")).unwrap();
        assert_eq!(fs::read(back(&binned[1]).unwrap()).unwrap(), b"two");
    }
    #[test]
    fn folders_links_and_what_is_not_there() {
        let t = Temp::new();
        let trash = t.0.join("Trash");
        t.file("d/v1.2/inside", b"x");
        for _ in 0..2 {
            fs::create_dir_all(t.0.join("d/v1.2")).unwrap();
            put(&t.0.join("d/v1.2"), &trash).unwrap();
        }
        assert!(trash.join("files/v1.2/inside").exists() && trash.join("files/v1.2 2").is_dir());
        let target = t.file("d/target", b"x");
        std::os::unix::fs::symlink(&target, t.0.join("d/link")).unwrap();
        let link = put(&t.0.join("d/link"), &trash).unwrap();
        assert!(target.exists() && link.is_symlink());
        assert_eq!(back(&link).unwrap(), t.0.join("d/link"));
        assert!(put(&t.0.join("d/gone"), &trash).is_err());
        assert!(put(&trash, &trash).is_err() && put(&t.0, &trash).is_err());
        assert!(back(&t.file("files/x", b"x")).unwrap_err().contains("not known"));
        assert!(back(&target).is_err() && target.exists());
    }
    #[test]
    fn notes_are_read_with_care() {
        let was = |trash: &str, note: &str| was(Path::new(trash), note);
        assert_eq!(was("/t", "[Trash Info]\nPath=/a%20b%zz%\n"), Some("/a b%zz%".into()));
        assert_eq!(was("/disk/.Trash-1000", "Path=x/y.png"), Some("/disk/x/y.png".into()));
        assert_eq!(was("/disk/.Trash/1000", "Path=x/y.png"), Some("/disk/x/y.png".into()));
        assert_eq!(was("/disk/.Trash-1000", "Path=../y.png"), None);
        assert_eq!(was("/disk/.Trash-1000", "nothing"), None);
    }
    #[test]
    fn the_trash_of_another_drive() {
        let t = Temp::new();
        let me = unsafe { libc::getuid() };
        assert_eq!(trash_of(&t.0).unwrap(), t.0.join(format!(".Trash-{me}")));
        let shared = t.0.join(".Trash");
        fs::create_dir(&shared).unwrap();
        assert_eq!(trash_of(&t.0).unwrap(), t.0.join(format!(".Trash-{me}")), "it is not sticky");
        fs::set_permissions(&shared, fs::Permissions::from_mode(0o1777)).unwrap();
        assert_eq!(trash_of(&t.0).unwrap(), shared.join(me.to_string()));
        fs::remove_dir_all(&shared).unwrap();
        fs::remove_dir(t.0.join(format!(".Trash-{me}"))).unwrap();
        std::os::unix::fs::symlink("/", t.0.join(format!(".Trash-{me}"))).unwrap();
        assert!(trash_of(&t.0).is_err(), "a link to somewhere else");
    }
}
