//! One film, from the hidden file it is recorded into to the one that is kept.
//!
//! It is recorded as Matroska, which can be played however it ends. Then ffmpeg
//! puts it into an mp4 without encoding it again; that is checked, and renamed in
//! one step. The hidden file is deleted only when the mp4 is safely on the disk.

use super::tied;
use crate::util::now_ms;
use std::ffi::CString;
use std::fs::{self, File, Permissions};
use std::io::{self, BufReader, Read};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{FileExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, UNIX_EPOCH};

const HIDDEN: &str = ".recording-";

/// The hidden file. Its name holds the time of the first frame in milliseconds.
/// The process that has it locked owns it.
pub struct Film {
    pub path: PathBuf,
    pub file: File,
}
/// A finished film.
#[derive(Debug)]
pub struct Saved {
    pub path: PathBuf,
    pub seconds: f64,
}

impl Film {
    pub fn begin(dir: &Path) -> io::Result<Film> {
        let path = hidden(dir, now_ms() as u64);
        let file = File::options().read(true).write(true).create_new(true).mode(0o600).open(&path)?;
        if lock(&file) { Ok(Film { path, file }) } else { Err(io::Error::last_os_error()) }
    }
    /// The first frame is there: puts its time into the file's name, for `mend`.
    pub fn begun(&mut self) -> io::Result<u64> {
        let since = now_ms() as u64;
        let path = self.path.with_file_name(format!("{HIDDEN}{since}.mkv"));
        fs::rename(&self.path, &path)?;
        self.path = path;
        Ok(since)
    }
    pub fn throw_away(self) -> io::Result<()> {
        fs::remove_file(&self.path)
    }
    /// A film left behind, if no process owns it any more.
    fn left(path: PathBuf) -> Option<Film> {
        let file = File::open(&path).ok()?;
        // Another Watari may have mended and deleted it between the open and the lock.
        (lock(&file) && file.metadata().is_ok_and(|m| m.nlink() > 0)).then_some(Film { path, file })
    }
    fn since(&self) -> u64 {
        since(&self.path).unwrap_or(0)
    }
    /// Seconds from the first frame to the last write.
    fn written_for(&self) -> f64 {
        let end = self.file.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok());
        end.map_or(0.0, |e| e.saturating_sub(Duration::from_millis(self.since())).as_secs_f64())
    }
    /// Makes the film that is kept. None: it had no frame, and is deleted.
    /// A film that cannot be played is kept too, and the error says where. Such an error begins
    /// with "The recording", and no other does: the island's title goes by that (shelf.mjs).
    pub fn finish(self, seconds: f64, mode: u32) -> Result<Option<Saved>, String> {
        let made = self.path.with_extension("mp4");
        let good = (put_together(&self.path, &made, seconds) && arrived(&made)).then(|| length(&made)).flatten();
        let done = match good {
            Some(seconds) => name(&made, self.since(), "mp4", mode).map(|path| Saved { path, seconds }),
            None => {
                let _ = fs::remove_file(&made);
                if empty(&self.path) {
                    return self.throw_away().map(|()| None).map_err(|e| e.to_string());
                }
                // Without a good mp4 the Matroska file is kept, with the length that can be played.
                let played = played(&self.path);
                match (name(&self.path, self.since(), "mkv", mode), played) {
                    (Ok(path), None) => {
                        return Err(format!(
                            "The recording cannot be played. What there is of it is kept as {}",
                            path.display()
                        ));
                    }
                    (named, played) => named.map(|path| Saved { path, seconds: played.unwrap_or(0.0) }),
                }
            }
        };
        let saved = done.map_err(|e| {
            let _ = fs::remove_file(&made);
            format!("The recording could not be renamed ({e}). It is in {}", self.path.display())
        })?;
        if good.is_some() {
            // The new name has to be on the disk, too, before the old film is deleted.
            let folder = saved.path.parent().unwrap_or(Path::new("."));
            if let Err(e) = File::open(folder).and_then(|d| d.sync_all()) {
                let kept = name(&self.path, self.since(), "mkv", mode).unwrap_or_else(|_| self.path.clone());
                return Err(format!(
                    "The recording may not be safely on the disk ({e}). What was recorded is kept as {}",
                    kept.display()
                ));
            }
            fs::remove_file(&self.path).map_err(|e| e.to_string())?;
        }
        Ok(Some(saved))
    }
}

fn hidden(dir: &Path, when: u64) -> PathBuf {
    dir.join(format!("{HIDDEN}{when}.mkv"))
}
fn since(path: &Path) -> Option<u64> {
    path.file_name()?.to_str()?.strip_prefix(HIDDEN)?.strip_suffix(".mkv")?.parse().ok()
}
fn lock(file: &File) -> bool {
    unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) == 0 }
}

/// Finishes every hidden film whose recorder has ended.
pub fn mend(dir: &Path, mode: u32) -> Vec<Result<Saved, String>> {
    let all = fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path());
    let left = all.filter(|p| since(p).is_some()).filter_map(Film::left);
    left.filter_map(|film| {
        let seconds = film.written_for();
        film.finish(seconds, mode).transpose()
    })
    .collect()
}

/// Puts the film into an mp4. wf-recorder takes a frame only when something moves, so
/// the last one has no length: here it lasts until the end, at least for a moment.
fn put_together(from: &Path, to: &Path, seconds: f64) -> bool {
    // Made before ffmpeg runs, so that only the user can read it.
    if File::options().write(true).create(true).truncate(true).mode(0o600).open(to).is_err() {
        return false;
    }
    let seconds = seconds.max(0.1);
    let last = format!("setts=duration=if(eq(NEXT_PTS\\,NOPTS)\\,max(DURATION\\,{seconds:.3}/TB-PTS)\\,DURATION)");
    let mut c = Command::new("ffmpeg");
    c.args(["-nostdin", "-nostats", "-loglevel", "error", "-y", "-protocol_whitelist", "file", "-i"]).arg(from);
    c.args(["-map", "0:v:0", "-map", "0:a?", "-c", "copy", "-bsf:v", &last, "-movflags", "+faststart", "-f", "mp4"])
        .arg(to);
    tied(crate::util::mute(&mut c), libc::SIGTERM).status().is_ok_and(|s| s.success())
}
/// How long the film's video is, if it has any.
fn length(film: &Path) -> Option<f64> {
    probe(film, &["-show_entries", "stream=duration"])?.trim().parse().ok().filter(|s| *s > 0.0)
}
/// Whether all of an mp4 is on the disk. ffmpeg may report success although the disk is full: that
/// only shows when the data is synced, or as a part (box) that is shorter than it says.
fn arrived(film: &Path) -> bool {
    let look = || -> io::Result<bool> {
        let file = File::open(film)?;
        file.sync_all()?;
        let (end, mut at) = (file.metadata()?.len(), 0u64);
        while at < end {
            // Each box begins with its length and its kind, then a longer length if the first is 1.
            let (mut short, mut long) = ([0; 4], [0; 8]);
            file.read_exact_at(&mut short, at)?;
            let size = match u32::from_be_bytes(short) {
                0 => end - at,
                1 => file.read_exact_at(&mut long, at + 8).map(|()| u64::from_be_bytes(long))?,
                n => n.into(),
            };
            at = at.checked_add(size).filter(|_| size >= 8).ok_or(io::ErrorKind::InvalidData)?;
        }
        Ok(end > 0 && at == end)
    };
    look().unwrap_or(false)
}
/// How far a film can be played as it is: the time of its last frame, if the first can be decoded.
fn played(film: &Path) -> Option<f64> {
    probe(film, &["-read_intervals", "%+#1", "-show_entries", "frame=width"]).filter(|w| !w.trim().is_empty())?;
    let times = probe(film, &["-show_entries", "packet=pts_time"])?;
    times.lines().filter_map(|l| l.split(',').next()?.trim().parse::<f64>().ok()).reduce(f64::max)
}
/// Nothing was written, or only what comes before the first frame, however long that is.
fn empty(film: &Path) -> bool {
    // A Matroska file begins with the first of these; frames come in clusters, which begin with the second.
    const MATROSKA: u32 = 0x1a45_dfa3;
    const CLUSTER: u32 = 0x1f43_b675;
    let look = || -> io::Result<bool> {
        let mut last = 0u32;
        for (n, byte) in BufReader::new(File::open(film)?).bytes().enumerate() {
            last = last << 8 | u32::from(byte?);
            if n == 3 && last != MATROSKA || last == CLUSTER {
                return Ok(false);
            }
        }
        Ok(true)
    };
    // What cannot be read may hold a film.
    look().unwrap_or(false)
}
fn probe(film: &Path, what: &[&str]) -> Option<String> {
    let mut c = Command::new("ffprobe");
    c.args(["-v", "error", "-protocol_whitelist", "file", "-select_streams", "v:0"])
        .args(what)
        .args(["-of", "csv=p=0"])
        .arg(film);
    let out = tied(c.stdin(Stdio::null()).stderr(Stdio::null()), libc::SIGTERM).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// "Recording 2026-12-23 at 15.04.05", in the time of this place.
fn title(since: u64) -> String {
    let when = (since / 1000) as libc::time_t;
    let mut t: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&when, &mut t) };
    format!(
        "Recording {:04}-{:02}-{:02} at {:02}.{:02}.{:02}",
        t.tm_year + 1900,
        t.tm_mon + 1,
        t.tm_mday,
        t.tm_hour,
        t.tm_min,
        t.tm_sec
    )
}
/// Gives a hidden file its mode, then its name, never overwriting another file.
fn name(file: &Path, since: u64, ext: &str, mode: u32) -> io::Result<PathBuf> {
    fs::set_permissions(file, Permissions::from_mode(mode))?;
    let title = title(since);
    for number in 1..=1000 {
        let more = if number == 1 { String::new() } else { format!(" {number}") };
        let to = file.with_file_name(format!("{title}{more}.{ext}"));
        match rename_new(file, &to) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            r => return r.map(|()| to),
        }
    }
    Err(io::Error::other("no name is free"))
}
fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    let c = |p: &Path| CString::new(p.as_os_str().as_bytes()).map_err(io::Error::other);
    let (from, to) = (c(from)?, c(to)?);
    match unsafe { libc::renameat2(libc::AT_FDCWD, from.as_ptr(), libc::AT_FDCWD, to.as_ptr(), libc::RENAME_NOREPLACE) }
    {
        0 => Ok(()),
        _ => Err(io::Error::last_os_error()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::{found, quietly};
    use std::sync::atomic::{AtomicU32, Ordering};

    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Temp {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let dir = std::env::temp_dir().join(format!(
                "watari-film-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(&dir).unwrap();
            Temp(dir)
        }
        fn names(&self) -> Vec<String> {
            let mut all: Vec<String> =
                fs::read_dir(&self.0).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
            all.sort();
            all
        }
        /// A film with a picture every tenth of a second, as if begun that long ago.
        fn film(&self, seconds: &str, ago: u64) -> PathBuf {
            assert!(found("ffmpeg") && found("ffprobe"), "ffmpeg is needed for this");
            let path = hidden(&self.0, now_ms() as u64 - ago);
            let source = format!("testsrc2=s=320x200:r=10:d={seconds}");
            let args = [
                "-nostdin",
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                &source,
                "-c:v",
                "libx264",
                "-preset",
                "veryfast",
                "-tune",
                "zerolatency",
                "-pix_fmt",
                "yuv420p",
                "-cluster_time_limit",
                "500",
            ];
            assert!(quietly("ffmpeg", &[&args[..], &[path.to_str().unwrap()]].concat()));
            path
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn mode(path: &Path) -> u32 {
        fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn hidden_names() {
        assert_eq!(since(Path::new("/v/.recording-1766498645123.mkv")), Some(1766498645123));
        for no in [
            "/v/.recording-.mkv",
            "/v/.recording-12.mp4",
            "/v/recording-12.mkv",
            "/v/.recording-x.mkv",
            "/v/Recording 1.mkv",
        ] {
            assert_eq!(since(Path::new(no)), None, "{no}");
        }
    }
    #[test]
    fn never_over_another() {
        let t = Temp::new();
        let mut paths = vec![];
        for what in ["a", "b", "c"] {
            let file = t.0.join("new");
            fs::write(&file, what).unwrap();
            paths.push(name(&file, 1_766_498_645_123, "mp4", 0o640).unwrap());
        }
        let title = title(1_766_498_645_123);
        assert!(
            title.starts_with("Recording 2025-12-2") && title.contains(" at ") && title.ends_with(".05"),
            "{title}"
        );
        assert_eq!(paths, ["", " 2", " 3"].map(|n| t.0.join(format!("{title}{n}.mp4"))));
        assert_eq!(paths.iter().map(|p| fs::read_to_string(p).unwrap()).collect::<String>(), "abc");
        assert_eq!(mode(&paths[2]), 0o640);
    }
    #[test]
    fn the_last_picture_stays_until_the_end() {
        let t = Temp::new();
        let film = Film::left(t.film("1", 5000)).unwrap();
        let saved = film.finish(4.0, 0o644).unwrap().unwrap();
        assert!((saved.seconds - 4.0).abs() < 0.05, "{saved:?}");
        assert_eq!(mode(&saved.path), 0o644);
        assert_eq!(t.names(), [saved.path.file_name().unwrap().to_str().unwrap()]);
        // What is longer already is not made shorter.
        let saved = Film::left(t.film("2", 5000)).unwrap().finish(1.0, 0o644).unwrap().unwrap();
        assert!((saved.seconds - 2.0).abs() < 0.05, "{saved:?}");
    }
    #[test]
    fn one_picture_is_a_film() {
        let t = Temp::new();
        let saved = Film::left(t.film("0.1", 5000)).unwrap().finish(3.0, 0o644).unwrap().unwrap();
        assert!((saved.seconds - 3.0).abs() < 0.05, "{saved:?}");
    }
    #[test]
    fn one_that_was_cut_off() {
        let t = Temp::new();
        // How long making it takes is no part of it.
        let now = std::time::SystemTime::now();
        let path = t.film("4", 3000);
        let all = fs::metadata(&path).unwrap().len();
        let file = File::options().write(true).open(&path).unwrap();
        file.set_len(all / 2).unwrap();
        file.set_modified(now).unwrap();
        let done = mend(&t.0, 0o644);
        let saved = done[0].as_ref().unwrap();
        // It was begun 3 s before it was last written.
        assert!((saved.seconds - 3.0).abs() < 0.5, "{saved:?}");
        assert_eq!(saved.path.extension().unwrap(), "mp4");
        assert_eq!(t.names().len(), 1, "{:?}", t.names());
    }
    /// Where the mp4 should go there is a folder: it cannot be made.
    fn cannot_be_put_together(film: &Path) {
        fs::create_dir(film.with_extension("mp4")).unwrap();
    }
    #[test]
    fn a_long_beginning_is_not_an_empty_film() {
        let t = Temp::new();
        let plain = t.film("1", 5000);
        let path = hidden(&t.0, now_ms() as u64 - 4000);
        let long = format!("comment={}", "words ".repeat(20_000));
        assert!(quietly(
            "ffmpeg",
            &[
                "-nostdin",
                "-v",
                "error",
                "-i",
                plain.to_str().unwrap(),
                "-c",
                "copy",
                "-metadata",
                &long,
                path.to_str().unwrap()
            ]
        ));
        fs::remove_file(plain).unwrap();
        let bytes = fs::read(&path).unwrap();
        assert!(bytes.windows(4).position(|w| w == [0x1f, 0x43, 0xb6, 0x75]).unwrap() > 64 << 10);
        cannot_be_put_together(&path);
        let saved = Film::left(path).unwrap().finish(1.0, 0o644).unwrap().expect("it was thrown away");
        assert_eq!(fs::read(&saved.path).unwrap(), bytes);
    }
    #[test]
    fn what_stays_as_it_is_says_how_far_it_goes() {
        let t = Temp::new();
        let path = t.film("2", 60_000);
        cannot_be_put_together(&path);
        let saved = Film::left(path).unwrap().finish(60.0, 0o644).unwrap().unwrap();
        assert_eq!(saved.path.extension().unwrap(), "mkv");
        assert!((saved.seconds - 1.9).abs() < 0.05, "{saved:?}");
    }
    #[test]
    fn mends_only_what_nobody_owns() {
        let t = Temp::new();
        let mut owned = Film::begin(&t.0).unwrap();
        assert_eq!(mode(&owned.path), 0o600);
        owned.begun().unwrap();
        // One with nothing in it, one that cannot be read, and one half made before.
        fs::write(hidden(&t.0, 1000), "").unwrap();
        fs::write(hidden(&t.0, 1500), b"\x1a\x45\xdf\xa3 and no picture").unwrap();
        fs::write(hidden(&t.0, 2000), "not a film").unwrap();
        fs::write(hidden(&t.0, 2000).with_extension("mp4"), "half").unwrap();
        fs::write(t.0.join("Holiday.mkv"), "mine").unwrap();
        let done = mend(&t.0, 0o644);
        assert_eq!(done.len(), 1, "{done:?}");
        // Kept, and nobody says that it is a film.
        let said = done[0].as_ref().unwrap_err();
        let kept = PathBuf::from(said.split_once("kept as ").unwrap().1);
        assert_eq!(
            (fs::read_to_string(&kept).unwrap().as_str(), kept.extension().unwrap().to_str()),
            ("not a film", Some("mkv"))
        );
        let names = t.names();
        assert_eq!(names.len(), 3, "{names:?}");
        assert!(owned.path.exists() && names.contains(&"Holiday.mkv".to_string()));
        assert!(mend(&t.0, 0o644).is_empty());
        drop(owned);
        // A program that another test starts just now has its lock too, until it is one.
        for _ in 0..200 {
            assert!(mend(&t.0, 0o644).is_empty());
            if t.names().len() == 2 {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("{:?}", t.names());
    }
}
