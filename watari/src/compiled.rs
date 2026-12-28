//! Lets Qt keep the island's files compiled, so that it starts in less than half the time.
//!
//! Qt compiles each QML file once and keeps the result, but only for files with a `file://` address, and
//! Quickshell loads the island by addresses of its own (`qs:`). A `qmldir` that says `prefer /the/folder/`
//! sends Qt to the files themselves. The path in it has to be a whole one, so these are written here for
//! this home and are not in the repo. Without them everything works as well, only slower.
//!
//! A `qmldir` names every file of its folder, and one it does not name cannot be found. So they are written
//! as long as somebody watches the folders, and are taken away otherwise. A copy of the island must
//! not have them, or it would load the files it was copied from (setup/login.sh).

use crate::util::*;
use std::ffi::CString;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::{fs, io, thread};

const OURS: &str = "# Written by Watari for this folder (watari/src/compiled.rs). Leave it out of a copy.\n";

/// Writes them, and again whenever a file comes, goes or changes, as long as this Watari runs.
pub fn begin() {
    // The folder itself: whoever comes by another link has to find the same path in them.
    let Ok(island) = fs::canonicalize(config().join("quickshell/island")) else { return };
    let eyes = match Eyes::on(&island) {
        Ok(eyes) => eyes,
        Err(e) => {
            crate::session::log(&format!("the island starts slower, because its folder cannot be watched: {e}"));
            return folders(&island).iter().for_each(|d| forget(d));
        }
    };
    keep(&island);
    thread::spawn(move || {
        while eyes.changed() {
            // A new folder has to be watched before it is read.
            if eyes.on_all(&island).is_err() {
                return folders(&island).iter().for_each(|d| forget(d));
            }
            keep(&island);
        }
    });
}

struct Eyes(OwnedFd);
impl Eyes {
    fn on(island: &Path) -> io::Result<Eyes> {
        let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        let eyes = Eyes(unsafe { OwnedFd::from_raw_fd(fd) });
        eyes.on_all(island)?;
        Ok(eyes)
    }
    /// A folder that is watched already stays so.
    fn on_all(&self, island: &Path) -> io::Result<()> {
        let what = libc::IN_CREATE | libc::IN_CLOSE_WRITE | libc::IN_MOVE | libc::IN_DELETE | libc::IN_ONLYDIR;
        for d in folders(island) {
            let path = CString::new(d.as_os_str().as_bytes())?;
            if unsafe { libc::inotify_add_watch(self.0.as_raw_fd(), path.as_ptr(), what) } < 0 {
                let e = io::Error::last_os_error();
                // One that has just gone is no trouble.
                if e.kind() != io::ErrorKind::NotFound {
                    return Err(e);
                }
            }
        }
        Ok(())
    }
    /// Waits for something to change.
    fn changed(&self) -> bool {
        let mut part = [0u8; 4096];
        loop {
            if unsafe { libc::read(self.0.as_raw_fd(), part.as_mut_ptr().cast(), part.len()) } > 0 {
                return true;
            }
            if io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
                return false;
            }
        }
    }
}

/// The island's folder and those in it. Its tests are never loaded.
fn folders(island: &Path) -> Vec<PathBuf> {
    let mut all = vec![island.to_path_buf()];
    let mut at = 0;
    while at < all.len() {
        let within = fs::read_dir(&all[at]).into_iter().flatten().flatten();
        let more: Vec<_> = within
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()) && e.file_name() != "tests")
            .map(|e| e.path())
            .collect();
        all.extend(more);
        at += 1;
    }
    all
}

fn keep(island: &Path) {
    for d in folders(island) {
        let file = d.join("qmldir");
        let there = fs::read_to_string(&file).ok();
        // Those in the repo stay as they are.
        if there.as_ref().is_some_and(|t| !t.starts_with(OURS)) {
            continue;
        }
        match said(island, &d) {
            Some(now) if there.as_ref() == Some(&now) => {}
            // On a full disk an old one would be worse than none.
            Some(now) => write(&file, &now).unwrap_or_else(|_| forget(&d)),
            None => forget(&d),
        }
    }
}
fn forget(folder: &Path) {
    let file = folder.join("qmldir");
    if fs::read_to_string(&file).is_ok_and(|t| t.starts_with(OURS)) {
        let _ = fs::remove_file(file);
    }
}

/// What the `qmldir` of a folder has to say. None if it needs none, or if Qt could not read the path in it.
fn said(island: &Path, folder: &Path) -> Option<String> {
    let path = folder.to_str()?;
    if !path.chars().all(|c| c.is_alphanumeric() || "/._-+@".contains(c)) {
        return None;
    }
    let mut names: Vec<String> = fs::read_dir(folder)
        .ok()?
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok()?.strip_suffix(".qml").map(String::from))
        .filter(|n| n.starts_with(|c: char| c.is_ascii_uppercase()))
        .collect();
    if names.is_empty() {
        return None;
    }
    names.sort();
    let mut module = String::from("qs");
    for part in folder.strip_prefix(island).ok()? {
        module.push('.');
        module.push_str(part.to_str()?);
    }
    let mut text = format!("{OURS}module {module}\nprefer {path}/\n");
    for n in names {
        let one = if single(&fs::read_to_string(folder.join(format!("{n}.qml"))).ok()?) { "singleton " } else { "" };
        text.push_str(&format!("{one}{n} 1.0 {n}.qml\n"));
    }
    Some(text)
}
/// Whether a file says that there is only one of it, which it does before its first object.
fn single(text: &str) -> bool {
    text.lines().map(str::trim).take_while(|l| !l.ends_with('{')).any(|l| l == "pragma Singleton")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_folder_says_what_is_in_it() {
        let d = std::env::temp_dir().join(format!("watari-compiled-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        for (name, text) in [
            ("shell.qml", "ShellRoot {}\n"),
            ("Theme.qml", "pragma Singleton\n\nimport QtQuick\nSingleton {\n}\n"),
            ("Bar.qml", "import QtQuick\nItem {\n\t// pragma Singleton\n}\n"),
            ("panels/apps/Row.qml", "Item {}\n"),
            ("today/Card.qml", "Item {}\n"),
            ("today/qmldir", "Card 1.0 Card.qml\n"),
            ("tests/Table.qml", "Item {}\n"),
            ("art/one.png", ""),
        ] {
            write(&d.join(name), text).unwrap();
        }
        let of = |folder: &str| fs::read_to_string(d.join(folder).join("qmldir"));
        keep(&d);
        let at = d.display();
        assert_eq!(
            of("").unwrap(),
            format!("{OURS}module qs\nprefer {at}/\nBar 1.0 Bar.qml\nsingleton Theme 1.0 Theme.qml\n")
        );
        assert_eq!(
            of("panels/apps").unwrap(),
            format!("{OURS}module qs.panels.apps\nprefer {at}/panels/apps/\nRow 1.0 Row.qml\n")
        );
        assert_eq!(of("today").unwrap(), "Card 1.0 Card.qml\n", "one of the repo stays");
        assert!(of("tests").is_err() && of("art").is_err() && of("panels").is_err());

        write(&d.join("New.qml"), "Item {}\n").unwrap();
        fs::remove_file(d.join("panels/apps/Row.qml")).unwrap();
        keep(&d);
        assert!(of("").unwrap().contains("\nNew 1.0 New.qml\n"));
        assert!(of("panels/apps").is_err(), "it would name a file that is gone");

        folders(&d).iter().for_each(|f| forget(f));
        assert!(of("").is_err());
        assert_eq!(of("today").unwrap(), "Card 1.0 Card.qml\n");

        // Qt takes a space for the end of the path.
        let odd = d.join("my island");
        write(&odd.join("Bar.qml"), "Item {}\n").unwrap();
        keep(&odd);
        assert!(!odd.join("qmldir").exists());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_file_that_comes_is_noticed() {
        let d = std::env::temp_dir().join(format!("watari-compiled-eyes-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        write(&d.join("panels/A.qml"), "Item {}\n").unwrap();
        let eyes = Eyes::on(&d).unwrap();
        fs::write(d.join("panels/B.qml"), "Item {}\n").unwrap();
        assert!(eyes.changed());
        fs::remove_dir_all(d).unwrap();
    }
}
