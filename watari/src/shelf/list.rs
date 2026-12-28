//! What is in the folders: read once, the newest first.

use super::{Folder, folder, small};
use serde_json::{Value, json};
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::fs::{self, Metadata};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// How many of each kind are listed.
const MOST: usize = 30;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Shot,
    Recording,
    Download,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Type {
    Image,
    Video,
    Pdf,
    Audio,
    Archive,
    Text,
    Folder,
    Program,
    Other,
}

pub struct Item {
    pub path: PathBuf,
    name: String,
    kind: Kind,
    pub what: Type,
    pub ext: String,
    when: i64,
    size: u64,
    pub seen: small::Small,
    /// The name of its small picture in the cache. A file still being downloaded has none.
    pub key: Option<String>,
    /// The picture was made, or could not be.
    pub done: bool,
    coming: bool,
    /// How many files are in it, if it is a folder.
    items: Option<usize>,
}

pub struct Places {
    pub pictures: PathBuf,
    pub videos: PathBuf,
    pub downloads: PathBuf,
    /// Where the small pictures are kept.
    pub cache: PathBuf,
}
pub struct List {
    pub items: Vec<Item>,
    folders: Value,
}

/// The extension of a name, in lower case.
fn ending(name: &str) -> String {
    Path::new(name).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase()
}
fn type_of(ext: &str) -> Type {
    match ext {
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "svg" | "heic" | "heif" | "avif" | "tif" | "tiff" | "jxl"
        | "ico" => Type::Image,
        "mp4" | "mkv" | "webm" | "mov" | "m4v" | "avi" | "mpg" | "mpeg" | "ogv" | "wmv" | "flv" | "3gp" => Type::Video,
        "pdf" => Type::Pdf,
        "mp3" | "flac" | "ogg" | "oga" | "opus" | "m4a" | "aac" | "wav" | "wma" | "aiff" | "mid" => Type::Audio,
        "zip" | "tar" | "gz" | "tgz" | "bz2" | "tbz" | "xz" | "txz" | "zst" | "7z" | "rar" | "lz" | "lz4" | "lzma"
        | "cpio" | "iso" | "img" | "dmg" => Type::Archive,
        "txt" | "md" | "csv" | "tsv" | "log" | "json" | "xml" | "html" | "htm" | "css" | "js" | "ts" | "yaml"
        | "yml" | "toml" | "ini" | "conf" | "ics" | "vcf" | "srt" | "tex" | "bib" | "patch" | "diff" | "sql" | "py"
        | "rs" | "c" | "h" | "cpp" | "go" | "hs" | "lua" | "nix" | "qml" | "java" => Type::Text,
        "appimage" | "deb" | "rpm" | "exe" | "msi" | "apk" | "flatpak" | "flatpakref" | "snap" | "run" | "sh"
        | "jar" => Type::Program,
        _ => Type::Other,
    }
}

pub fn kind_of_file(file: &Path) -> (Type, String) {
    let ext = ending(file.file_name().and_then(|n| n.to_str()).unwrap_or(""));
    (type_of(&ext), ext)
}

/// 2026-12-23-15:04:05, or that and a number: how screenshot.sh names its files.
fn is_date(stem: &str) -> bool {
    let Some((date, more)) = stem.split_at_checked(19) else { return false };
    let shape = date
        .bytes()
        .zip(b"0000-00-00-00:00:00".iter())
        .all(|(b, s)| if *s == b'0' { b.is_ascii_digit() } else { b == *s });
    shape && (more.is_empty() || more.strip_prefix(' ').is_some_and(is_number))
}
fn is_number(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}
fn is_shot(name: &str) -> bool {
    let stem = Path::new(name).file_stem().and_then(|s| s.to_str()).unwrap_or("");
    is_date(stem) || ["Screenshot", "Screen Shot", "Bildschirmfoto", "screenshot"].iter().any(|w| name.starts_with(w))
}
fn is_recording(name: &str) -> bool {
    ["Recording", "Screencast", "screencast", "recording", "Screen Recording"].iter().any(|w| name.starts_with(w))
}

/// All files and folders in `dir`, without hidden ones, names that are not UTF-8
/// and broken links. A missing folder counts as empty.
fn entries(dir: &Path) -> Vec<(String, Metadata)> {
    let named = fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok());
    named
        .filter(|n| !n.starts_with('.'))
        .filter_map(|n| fs::metadata(dir.join(&n)).ok().map(|m| (n, m)))
        .filter(|(_, m)| m.is_file() || m.is_dir())
        .collect()
}
fn modified(m: &Metadata) -> i64 {
    m.mtime() * 1000 + m.mtime_nsec() / 1_000_000
}
fn changed(m: &Metadata) -> i64 {
    m.ctime() * 1000 + m.ctime_nsec() / 1_000_000
}

impl Item {
    fn new(dir: &Path, name: &str, m: &Metadata, kind: Kind) -> Item {
        let ext = if m.is_dir() { String::new() } else { ending(name) };
        let path = dir.join(name);
        Item {
            what: if m.is_dir() { Type::Folder } else { type_of(&ext) },
            // A browser may set "modified" to the date the server gives.
            when: if kind == Kind::Download { modified(m).max(changed(m)) } else { modified(m) },
            size: if m.is_dir() { 0 } else { m.len() },
            key: m.is_file().then(|| small::key(&path, m)),
            name: name.to_string(),
            seen: small::Small::default(),
            done: false,
            coming: false,
            items: None,
            kind,
            ext,
            path,
        }
    }
    /// The same file as an unfinished download, under the name it will have.
    fn coming(mut self, name: &str) -> Item {
        if self.what != Type::Folder {
            self.ext = ending(name);
            self.what = type_of(&self.ext);
        }
        self.name = name.to_string();
        self.key = None;
        self.coming = true;
        self
    }
    /// Fills in what has to be read from the file itself, only for files that made it
    /// into the list. False if the file is gone.
    fn look(&mut self, cache: &Path) -> bool {
        if self.what == Type::Folder {
            self.items = fs::read_dir(&self.path).ok().map(|d| d.count());
            return self.items.is_some() || self.path.exists();
        }
        self.recall(cache);
        if !self.done && !self.coming && self.what == Type::Image {
            match small::size_of(&self.path) {
                Ok(Some((w, h))) => (self.seen.w, self.seen.h) = (w, h),
                Ok(None) => {}
                Err(_) => return self.path.exists(),
            }
        }
        true
    }
    /// Takes from the cache what was learned when its picture was made.
    pub fn recall(&mut self, cache: &Path) {
        if let Some(seen) = self.key.as_ref().and_then(|k| small::known(cache, k)) {
            (self.seen, self.done) = (seen, true);
        }
    }
    fn json(&self) -> Value {
        let name = |v: String| v.to_ascii_lowercase();
        let mut v = json!({
            "path": self.path, "name": self.name, "kind": name(format!("{:?}", self.kind)), "type": name(format!("{:?}", self.what)),
            "ext": self.ext, "when": self.when, "size": self.size, "w": self.seen.w, "h": self.seen.h, "seconds": self.seen.seconds,
            "picture": self.seen.picture.as_deref().unwrap_or(Path::new("")), "coming": self.coming,
        });
        if let Some(n) = self.items {
            v["items"] = json!(n);
        }
        v
    }
}

/// The name of an unfinished download without its ".part" or the like.
fn unfinished(name: &str) -> Option<&str> {
    [".part", ".crdownload", ".download", ".tmp"].iter().find_map(|e| name.strip_suffix(e)).filter(|n| !n.is_empty())
}
/// Firefox may write XyZ123.pdf.part and beside it an empty Name.pdf, which has the
/// right name. It counts only if there is a single candidate, and only if that is not
/// older than the .part file, or an old empty file could be taken for it.
fn placeholder<'a>(
    all: &'a [(String, Metadata)],
    taken: &HashSet<&str>,
    stem: &str,
    part: &Metadata,
) -> Option<&'a str> {
    let begun = part.created().ok()? - Duration::from_secs(5);
    let fits = |n: &str, m: &Metadata| {
        m.is_file()
            && m.len() == 0
            && ending(n) == ending(stem)
            && !taken.contains(n)
            && unfinished(n).is_none()
            && m.modified().is_ok_and(|t: SystemTime| t >= begun)
    };
    let mut may = all.iter().filter(|(n, m)| fits(n, m)).map(|(n, _)| n.as_str());
    may.next().filter(|_| may.next().is_none())
}

fn downloads(dir: &Path) -> Vec<Item> {
    let all = entries(dir);
    let by_name: HashMap<&str, &Metadata> = all.iter().map(|(n, m)| (n.as_str(), m)).collect();
    // Finished names whose download is still running: not listed beside it.
    let taken: HashSet<&str> = all
        .iter()
        .filter(|(_, m)| m.is_file())
        .filter_map(|(n, _)| unfinished(n).or_else(|| n.strip_suffix(".aria2")))
        .collect();
    let mut items = vec![];
    for (name, m) in &all {
        let item = |n: &str, m: &Metadata| Item::new(dir, n, m, Kind::Download);
        if let Some(stem) = unfinished(name).filter(|_| m.is_file()) {
            let unnamed =
                name.strip_prefix("Unconfirmed ").and_then(|n| n.strip_suffix(".crdownload")).is_some_and(is_number);
            let real = if unnamed {
                "Download"
            } else if by_name.contains_key(stem) {
                stem
            } else {
                placeholder(&all, &taken, stem, m).unwrap_or(stem)
            };
            // If aria2 has a notes file for this one, it is added below.
            if !taken.contains(name.as_str()) {
                items.push(item(name, m).coming(real));
            }
        } else if let Some(stem) = name.strip_suffix(".aria2").filter(|_| m.is_file()) {
            // Notes without a file are left from a download that was given up.
            if let Some(m) = by_name.get(stem) {
                items.push(item(stem, m).coming(unfinished(stem).unwrap_or(stem)));
            }
        } else if !taken.contains(name.as_str()) && (m.is_dir() || m.len() > 0) {
            items.push(item(name, m));
        }
    }
    items
}
/// The files of one type in a folder whose names fit.
fn those(dir: &Path, kind: Kind, what: Type, fits: fn(&str) -> bool) -> Vec<Item> {
    let named =
        entries(dir).into_iter().filter(|(n, m)| m.is_file() && m.len() > 0 && type_of(&ending(n)) == what && fits(n));
    named.map(|(n, m)| Item::new(dir, &n, &m, kind)).collect()
}

fn newest_first(items: &mut [Item]) {
    items.sort_by(|a, b| (Reverse(a.when), &a.path).cmp(&(Reverse(b.when), &b.path)));
}

impl Places {
    pub fn own() -> Places {
        Places {
            pictures: folder(Folder::Pictures),
            videos: folder(Folder::Videos),
            downloads: folder(Folder::Downloads),
            cache: small::folder(&crate::util::cache()),
        }
    }
    /// Every folder that has to be watched.
    pub fn all(&self) -> [PathBuf; 5] {
        [self.pictures.clone(), self.shots(), self.videos.clone(), self.casts(), self.downloads.clone()]
    }
    fn shots(&self) -> PathBuf {
        self.pictures.join("Screenshots")
    }
    fn casts(&self) -> PathBuf {
        self.videos.join("Screencasts")
    }
    pub fn read(&self) -> List {
        let mut shots = those(&self.pictures, Kind::Shot, Type::Image, is_shot);
        shots.extend(those(&self.shots(), Kind::Shot, Type::Image, |_| true));
        let mut recordings = those(&self.videos, Kind::Recording, Type::Video, is_recording);
        recordings.extend(those(&self.casts(), Kind::Recording, Type::Video, |_| true));
        let mut items = vec![];
        // Two of the folders may be the same one.
        let mut had = HashSet::new();
        for mut some in [shots, recordings, downloads(&self.downloads)] {
            some.retain(|i| !had.contains(&i.path));
            newest_first(&mut some);
            some.truncate(MOST);
            some.retain_mut(|i| i.look(&self.cache));
            had.extend(some.iter().map(|i| i.path.clone()));
            items.extend(some);
        }
        newest_first(&mut items);
        let name = |p: &Path| p.to_string_lossy().into_owned();
        List {
            items,
            folders: json!({ "shot": name(&self.pictures), "recording": name(&self.videos), "download": name(&self.downloads) }),
        }
    }
}
impl List {
    pub fn line(&self) -> String {
        json!({ "items": self.items.iter().map(Item::json).collect::<Vec<_>>(), "folders": self.folders }).to_string()
    }
}

#[cfg(test)]
pub mod tests {
    use super::super::tests::Temp;
    use super::*;
    use std::fs::File;
    use std::time::Instant;

    pub fn places(t: &Temp) -> Places {
        let p = |n: &str| t.0.join(n);
        Places { pictures: p("Pictures"), videos: p("Videos"), downloads: p("Downloads"), cache: p("cache") }
    }
    fn aged(path: &Path, seconds: u64) {
        File::open(path).unwrap().set_modified(SystemTime::now() - Duration::from_secs(seconds)).unwrap();
    }
    fn names(l: &List, kind: Kind) -> Vec<&str> {
        let mut n: Vec<&str> = l.items.iter().filter(|i| i.kind == kind).map(|i| i.name.as_str()).collect();
        n.sort();
        n
    }

    #[test]
    fn damaged_fields() {
        crate::util::broken(&["2026-12-20-08:03:00 1.png"], |s| {
            let _ = (is_shot(s), is_recording(s), unfinished(s), ending(s));
        });
    }
    #[test]
    fn each_to_its_kind() {
        let t = Temp::new();
        for n in [
            "2026-12-23-15:04:05.png",
            "2026-12-23-15:04:05 2.png",
            "Screenshot from x.png",
            "Bildschirmfoto 1.jpg",
            "Screenshots/any.webp",
        ] {
            t.file(&format!("Pictures/{n}"), b"x");
        }
        for n in [
            "holiday.png",
            "2026-12-23.png",
            "2026-12-23-15:04:05 x.png",
            "Screenshot.txt",
            ".Screenshot.png",
            "Screenshots/a.txt",
            "other/Screenshot.png",
        ] {
            t.file(&format!("Pictures/{n}"), b"x");
        }
        t.file("Pictures/Screenshot empty.png", b"");
        for n in [
            "Recording 1.mp4",
            "recording.mkv",
            "Screen Recording.mov",
            "Screencasts/any.webm",
            "film.mp4",
            ".recording-1.mkv",
            "Recording.txt",
        ] {
            t.file(&format!("Videos/{n}"), b"x");
        }
        for n in ["a.pdf", "-rf.zip", "x.AppImage", "folder/one", "folder/two", ".hidden", "new\nline.txt"] {
            t.file(&format!("Downloads/{n}"), b"x");
        }
        t.file("Downloads/empty.pdf", b"");
        std::os::unix::fs::symlink("nowhere", t.0.join("Downloads/link.pdf")).unwrap();
        let l = places(&t).read();
        assert_eq!(
            names(&l, Kind::Shot),
            [
                "2026-12-23-15:04:05 2.png",
                "2026-12-23-15:04:05.png",
                "Bildschirmfoto 1.jpg",
                "Screenshot from x.png",
                "any.webp"
            ]
        );
        assert_eq!(
            names(&l, Kind::Recording),
            ["Recording 1.mp4", "Screen Recording.mov", "any.webm", "recording.mkv"]
        );
        assert_eq!(names(&l, Kind::Download), ["-rf.zip", "a.pdf", "folder", "new\nline.txt", "x.AppImage"]);
        let line = l.line();
        assert!(!line.contains('\n'));
        let v: Value = serde_json::from_str(&line).unwrap();
        let of = |n: &str| v["items"].as_array().unwrap().iter().find(|i| i["name"] == n).unwrap().clone();
        assert_eq!(
            (&of("folder")["items"], &of("folder")["size"], &of("folder")["type"]),
            (&json!(2), &json!(0), &json!("folder"))
        );
        assert_eq!(
            (&of("x.AppImage")["type"], &of("x.AppImage")["ext"], &of("x.AppImage")["kind"]),
            (&json!("program"), &json!("appimage"), &json!("download"))
        );
        assert_eq!(v["folders"]["shot"], json!(t.0.join("Pictures")));
        assert!(of("a.pdf").get("items").is_none());
    }
    #[test]
    fn what_is_coming_is_there_once() {
        let t = Temp::new();
        let dir = t.0.join("Downloads");
        let coming = |t: &Temp| -> Vec<(String, String, bool)> {
            let mut v: Vec<_> = places(t)
                .read()
                .items
                .iter()
                .map(|i| (i.name.clone(), i.path.file_name().unwrap().to_str().unwrap().to_string(), i.coming))
                .collect();
            v.sort();
            v
        };
        let one = |name: &str, file: &str, coming: bool| (name.to_string(), file.to_string(), coming);
        t.file("Downloads/a.pdf.part", b"");
        t.file("Downloads/a.pdf", b"");
        t.file("Downloads/Unconfirmed 123.crdownload", b"x");
        t.file("Downloads/big.iso", b"x");
        t.file("Downloads/big.iso.aria2", b"x");
        t.file("Downloads/given-up.iso.aria2", b"x");
        t.file("Downloads/w.html.tmp", b"x");
        assert_eq!(
            coming(&t),
            [
                one("Download", "Unconfirmed 123.crdownload", true),
                one("a.pdf", "a.pdf.part", true),
                one("big.iso", "big.iso", true),
                one("w.html", "w.html.tmp", true)
            ]
        );
        fs::remove_dir_all(&dir).unwrap();
        // Firefox: a random name, and an empty file with the real name beside it.
        t.file("Downloads/XyZ123.pdf.part", b"x");
        t.file("Downloads/Rechnung.pdf", b"");
        t.file("Downloads/other.zip", b"");
        assert_eq!(coming(&t), [one("Rechnung.pdf", "XyZ123.pdf.part", true)]);
        // Two candidates: then the real name is not known.
        t.file("Downloads/Brief.pdf", b"");
        assert_eq!(coming(&t), [one("XyZ123.pdf", "XyZ123.pdf.part", true)]);
        fs::remove_file(dir.join("Brief.pdf")).unwrap();
        aged(&dir.join("Rechnung.pdf"), 3600);
        assert_eq!(coming(&t), [one("XyZ123.pdf", "XyZ123.pdf.part", true)], "an old empty one is another");
        let l = places(&t).read();
        assert!(l.items[0].key.is_none() && l.items[0].what == Type::Pdf);
    }
    #[test]
    fn newest_first_and_thirty_of_each() {
        let t = Temp::new();
        for n in 0..40u64 {
            aged(&t.file(&format!("Pictures/Screenshot {n}.png"), b"x"), 100 + n * 10);
        }
        aged(&t.file("Videos/Recording.mp4", b"x"), 105);
        // Counts as new, whatever date the server gave.
        aged(&t.file("Downloads/old.zip", b"x"), 1_000_000);
        let l = places(&t).read();
        assert_eq!(l.items.len(), 32);
        assert_eq!(
            l.items[..4].iter().map(|i| i.name.as_str()).collect::<Vec<_>>(),
            ["old.zip", "Screenshot 0.png", "Recording.mp4", "Screenshot 1.png"]
        );
        assert_eq!(l.items[31].name, "Screenshot 29.png");
    }
    #[test]
    fn a_full_folder_is_read_quickly() {
        let t = Temp::new();
        for n in 0..5000 {
            t.file(&format!("Downloads/{n}.png"), b"not a picture");
        }
        let start = Instant::now();
        let l = places(&t).read();
        let took = start.elapsed();
        eprintln!("5000 entries: {took:?}");
        assert_eq!(l.items.len(), 30);
        assert!(took < Duration::from_millis(500), "{took:?}");
    }
    #[test]
    fn no_folders_no_items() {
        let t = Temp::new();
        assert!(places(&t).read().items.is_empty());
    }
}
