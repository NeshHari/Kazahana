//! The newest screenshots, recordings and downloads: a list of them for the
//! island, small pictures of them, and what can be done with one.
//!
//! list.rs reads the folders, small.rs makes the pictures and keeps them,
//! watch.rs prints the list again when something changes, bin.rs is the trash
//! and give.rs passes a file on: to the clipboard or to the editor.

mod bin;
mod give;
mod list;
mod small;
mod watch;

use crate::util::{cache, config, home, words};
use std::path::{Path, PathBuf};
use std::{fs, path};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Folder {
    Pictures,
    Videos,
    Downloads,
}
/// Where the user keeps these, as xdg-user-dirs has it.
pub fn folder(which: Folder) -> PathBuf {
    let text = fs::read_to_string(config().join("user-dirs.dirs")).unwrap_or_default();
    folder_in(&text, &home(), which)
}
fn folder_in(text: &str, home: &Path, which: Folder) -> PathBuf {
    let (name, usual) = match which {
        Folder::Pictures => ("XDG_PICTURES_DIR", "Pictures"),
        Folder::Videos => ("XDG_VIDEOS_DIR", "Videos"),
        Folder::Downloads => ("XDG_DOWNLOAD_DIR", "Downloads"),
    };
    // It is a shell file, so the last line counts. The home folder itself means
    // that there is no such folder.
    let set = text.lines().filter_map(|l| l.trim().strip_prefix(name)?.strip_prefix('=')).next_back();
    set.and_then(|v| quoted(v, home)).filter(|p| p != home).unwrap_or_else(|| home.join(usual))
}
/// "$HOME/Bilder" or "/data/Bilder", with \ before characters that are special to the shell.
fn quoted(value: &str, home: &Path) -> Option<PathBuf> {
    let inner = value.trim().strip_prefix('"')?;
    let mut plain = String::new();
    let mut letters = inner.chars();
    loop {
        match letters.next()? {
            '"' => break,
            '\\' => plain.push(letters.next()?),
            c => plain.push(c),
        }
    }
    match plain.strip_prefix("$HOME") {
        Some("") => Some(home.to_path_buf()),
        Some(rest) => rest.strip_prefix('/').map(|r| home.join(r.trim_start_matches('/'))),
        None => Some(PathBuf::from(plain)).filter(|p| p.is_absolute()),
    }
}

/// The small picture of a file, made now if there is none yet.
pub fn picture(of: &Path) -> Option<PathBuf> {
    small::of(&small::folder(&cache()), &path::absolute(of).ok()?)
}

pub fn run(args: &[&str]) -> Result<(), String> {
    match args {
        ["list"] => println!("{}", list::Places::own().read().line()),
        ["watch"] => words(watch::run(&list::Places::own()))?,
        ["bin", file] => println!("{}", serde_json::json!({ "bin": bin::bin(Path::new(file))? })),
        ["back", file] => println!("{}", serde_json::json!({ "path": bin::back(Path::new(file))? })),
        ["copy", "--file", file] => give::copy_file(Path::new(file))?,
        ["copy", file] if *file != "--file" => give::copy(Path::new(file))?,
        ["sheet", file, size, out] => println!("{}", give::sheet(Path::new(file), size, Path::new(out))?),
        // One picture, in a separate process that watch.rs starts.
        ["make", file] => drop(picture(Path::new(file))),
        _ => return Err(crate::commands::misused()),
    }
    Ok(())
}

/// A path as it is written in a file:// address and in the trash.
fn percent(path: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"/-._~".contains(&b);
    path.as_os_str()
        .as_bytes()
        .iter()
        .map(|&b| if plain(b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// A folder that goes with the test.
    pub struct Temp(pub PathBuf);
    impl Temp {
        pub fn new() -> Temp {
            static COUNT: AtomicU32 = AtomicU32::new(0);
            let n = COUNT.fetch_add(1, Ordering::Relaxed);
            // Not in /tmp: that may be another file system.
            let dir = std::env::current_exe()
                .unwrap()
                .parent()
                .unwrap()
                .join(format!("shelf-test-{}-{n}", std::process::id()));
            fs::create_dir(&dir).unwrap();
            Temp(dir)
        }
        pub fn file(&self, name: &str, what: &[u8]) -> PathBuf {
            let path = self.0.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, what).unwrap();
            path
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn folders_are_where_the_user_keeps_them() {
        let home = Path::new("/home/me");
        let text = "# a comment\nXDG_PICTURES_DIR=\"$HOME/Bilder\"\nXDG_VIDEOS_DIR=\"/data/Meine \\\"Filme\\\"\"\nXDG_DOWNLOAD_DIR=\"$HOME/\"\n";
        assert_eq!(folder_in(text, home, Folder::Pictures), Path::new("/home/me/Bilder"));
        assert_eq!(folder_in(text, home, Folder::Videos), Path::new("/data/Meine \"Filme\""));
        assert_eq!(
            folder_in(text, home, Folder::Downloads),
            Path::new("/home/me/Downloads"),
            "the home folder is none"
        );
        assert_eq!(folder_in("", home, Folder::Videos), Path::new("/home/me/Videos"));
        for odd in [
            "XDG_VIDEOS_DIR=\"$HOME\"",
            "XDG_VIDEOS_DIR=\"Filme\"",
            "XDG_VIDEOS_DIR=\"$HOMELY/x\"",
            "XDG_VIDEOS_DIR=\"$HOME/x",
            "#XDG_VIDEOS_DIR=\"$HOME/x\"",
        ] {
            assert_eq!(folder_in(odd, home, Folder::Videos), Path::new("/home/me/Videos"), "{odd}");
        }
        assert_eq!(
            folder_in("XDG_VIDEOS_DIR=\"$HOME/a\"\nXDG_VIDEOS_DIR=\"$HOME/b\"", home, Folder::Videos),
            Path::new("/home/me/b")
        );
    }
    #[test]
    fn addresses_are_plain_letters() {
        assert_eq!(percent(Path::new("/a b/100%/ü\n\"'.png")), "/a%20b/100%25/%C3%BC%0A%22%27.png");
    }
    #[test]
    fn words_it_does_not_know() {
        for odd in [&[][..], &["copy"], &["copy", "--file"], &["bin"], &["sheet", "a", "1x1"], &["liszt"]] {
            assert_eq!(run(odd), Err(String::new()), "{odd:?}");
        }
    }
}
