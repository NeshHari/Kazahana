//! Folders, the time, and running other programs.
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};
use std::{env, fs, process};

pub fn var(name: &str) -> Option<String> {
    env::var(name).ok().filter(|v| !v.is_empty())
}
pub fn home() -> PathBuf {
    var("HOME").unwrap_or_else(|| "/".into()).into()
}
fn place(name: &str, below: &str) -> PathBuf {
    var(name).map(PathBuf::from).unwrap_or_else(|| home().join(below))
}
/// The settings folder of every program.
pub fn configs() -> PathBuf {
    place("XDG_CONFIG_HOME", ".config")
}
pub fn config() -> PathBuf {
    configs().join("utakata")
}
pub fn data() -> PathBuf {
    place("XDG_DATA_HOME", ".local/share").join("utakata")
}
/// The state folder of every program: the theme and the exchange rates are there too.
pub fn states() -> PathBuf {
    place("XDG_STATE_HOME", ".local/state")
}
pub fn state() -> PathBuf {
    states().join("utakata")
}
/// The login's private folder, for the socket and the lock.
pub fn runtime() -> PathBuf {
    var("XDG_RUNTIME_DIR").unwrap_or_else(|| format!("/run/user/{}", unsafe { libc::getuid() })).into()
}
/// Expands "~/notes" as a shell does.
pub fn spread(path: &str) -> PathBuf {
    match path.strip_prefix('~') {
        Some("") => home(),
        Some(rest) if rest.starts_with('/') => home().join(&rest[1..]),
        _ => path.into(),
    }
}
/// Where the user keeps downloads, as xdg-user-dirs has it: often in the user's own language.
pub fn downloads() -> PathBuf {
    downloads_in(&fs::read_to_string(configs().join("user-dirs.dirs")).unwrap_or_default(), &home())
}
fn downloads_in(text: &str, home: &Path) -> PathBuf {
    // It is a shell file, so the last line counts, and \ stands before what is special there.
    let set = text.lines().filter_map(|l| l.trim().strip_prefix("XDG_DOWNLOAD_DIR=\"")?.strip_suffix('"')).next_back();
    let (mut plain, mut letters) = (String::new(), set.unwrap_or("").chars());
    while let Some(c) = letters.next() {
        plain.extend(if c == '\\' { letters.next() } else { Some(c) });
    }
    let path = match plain.strip_prefix("$HOME/") {
        Some(rest) => home.join(rest.trim_start_matches('/')),
        None => plain.into(),
    };
    // The home folder itself means that there is no such folder.
    if path.is_absolute() && path != home { path } else { home.join("Downloads") }
}
/// Writes a new file and renames it, so that nobody reads half of one.
pub fn write(path: &Path, text: &[u8]) -> io::Result<()> {
    write_as(path, text, 0o666)
}
/// The same, for this user's eyes only.
pub fn write_own(path: &Path, text: &[u8]) -> io::Result<()> {
    write_as(path, text, 0o600)
}
fn write_as(path: &Path, text: &[u8], mode: u32) -> io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    // A crash, or another thread, may have left a file of this name: take the next.
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let (new, mut f) = loop {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let new = path.with_file_name(format!(".utakata-{}-{n}", process::id()));
        if new == path {
            continue;
        }
        match fs::File::options().write(true).create_new(true).mode(mode).open(&new) {
            Ok(f) => break (new, f),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    };
    let done = f.write_all(text).and_then(|_| f.sync_all()).and_then(|_| fs::rename(&new, path));
    if done.is_err() {
        let _ = fs::remove_file(&new);
    }
    done
}
pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// A moment in local time.
pub struct Moment {
    pub year: i32,
    pub month: usize,
    pub day: i32,
    pub hour: i32,
    pub minute: i32,
    /// 0 is Sunday.
    pub weekday: usize,
    /// Seconds from UTC.
    pub offset: i32,
}
unsafe extern "C" {
    fn tzset();
}
pub fn moment(ms: u64) -> Moment {
    let secs = (ms / 1000) as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    // Without it a program that runs on never hears of another time zone.
    unsafe { tzset() };
    unsafe { libc::localtime_r(&secs, &mut tm) };
    Moment {
        year: tm.tm_year + 1900,
        month: tm.tm_mon as usize,
        day: tm.tm_mday,
        hour: tm.tm_hour,
        minute: tm.tm_min,
        weekday: tm.tm_wday as usize,
        offset: tm.tm_gmtoff as i32,
    }
}
/// The offset from UTC at a moment, both in seconds.
pub fn ahead(at: i64) -> i32 {
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&(at as libc::time_t), &mut tm) };
    tm.tm_gmtoff as i32
}
pub const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
pub const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

/// "14:05" today, "12 Dec 14:05" this year, "12 Dec 2025" before.
pub fn when(ms: u64, now: u64) -> String {
    let (t, n) = (moment(ms), moment(now));
    let day = format!("{} {}", t.day, &MONTHS[t.month % 12][..3]);
    let time = format!("{:02}:{:02}", t.hour, t.minute);
    if t.year != n.year {
        format!("{day} {}", t.year)
    } else if (t.month, t.day) != (n.month, n.day) {
        format!("{day} {time}")
    } else {
        time
    }
}

/// Runs a program with this on its stdin and returns what it printed.
pub fn ask(program: &str, args: &[&str], text: &[u8]) -> Result<Vec<u8>, String> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| missing(program, &e))?;
    let mut stdin = child.stdin.take();
    let said = std::thread::scope(|s| {
        s.spawn(move || {
            // It may end before it has read everything.
            let _ = stdin.as_mut().map(|i| i.write_all(text));
        });
        child.wait_with_output()
    });
    let said = said.map_err(|e| format!("{program}: {e}"))?;
    if said.status.success() {
        return Ok(said.stdout);
    }
    let why = String::from_utf8_lossy(&said.stderr);
    let why = why.lines().find(|l| !l.trim().is_empty()).unwrap_or("it did not work").trim();
    Err(format!("{program}: {why}"))
}
pub fn missing(program: &str, e: &io::Error) -> String {
    match e.kind() {
        io::ErrorKind::NotFound => format!("{program} is not installed"),
        _ => format!("{program}: {e}"),
    }
}

/// Whether what was copied just now may be kept. watari knows which programs are left
/// out, and which was in front; an error where it cannot know.
pub fn may_keep() -> Result<bool, String> {
    ask("watari", &["clipboard", "may"], b"").map(|said| said.starts_with(b"yes"))
}

/// Copies the text. wl-copy stays in the background to hand it out, so its output
/// must not be waited for.
pub fn copy(text: &str) -> Result<(), String> {
    let mut child = Command::new("wl-copy")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| missing("wl-copy", &e))?;
    if let Some(mut to) = child.stdin.take() {
        to.write_all(text.as_bytes()).map_err(|e| format!("wl-copy: {e}"))?;
    }
    match child.wait() {
        Ok(s) if s.success() => Ok(()),
        _ => Err("Could not copy to the clipboard. Check that wl-clipboard is installed.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_home_is_spread_only_at_the_front() {
        assert_eq!(spread("~"), home());
        assert_eq!(spread("~/notes"), home().join("notes"));
        assert_eq!(spread("/a/~/b"), PathBuf::from("/a/~/b"));
        assert_eq!(spread("~other/b"), PathBuf::from("~other/b"));
    }
    #[test]
    fn downloads_go_where_the_desktop_has_them() {
        let of = |text| downloads_in(text, Path::new("/home/a"));
        assert_eq!(of("# x\nXDG_DOWNLOAD_DIR=\"$HOME/T\u{e9}l\"\n"), PathBuf::from("/home/a/T\u{e9}l"));
        assert_eq!(
            of("XDG_DOWNLOAD_DIR=\"$HOME/a\"\nXDG_DOWNLOAD_DIR=\"/data/My \\\"x\"\n"),
            PathBuf::from("/data/My \"x")
        );
        // The home itself means that there is none.
        for none in [
            "",
            "XDG_DOWNLOAD_DIR=\"$HOME/\"",
            "XDG_DOWNLOAD_DIR=\"$HOME\"",
            "XDG_DOWNLOAD_DIR=\"x\"",
            "XDG_DOWNLOAD_DIR=",
        ] {
            assert_eq!(of(none), PathBuf::from("/home/a/Downloads"), "{none}");
        }
    }
    /// In a process of its own, since the zone belongs to all of it.
    #[test]
    fn a_new_time_zone_is_noticed() {
        if var("UTAKATA_TRY").is_none() {
            let mut c = Command::new(env::current_exe().unwrap());
            c.args(["--exact", "util::tests::a_new_time_zone_is_noticed"]).env("UTAKATA_TRY", "1").env("TZ", "UTC0");
            return assert!(c.status().unwrap().success());
        }
        assert_eq!(moment(0).offset, 0);
        unsafe { env::set_var("TZ", "JST-9") };
        assert_eq!((moment(0).offset, ahead(0)), (32_400, 32_400));
    }
    #[test]
    fn a_leftover_name_never_costs_a_note() {
        use std::os::unix::fs::symlink;
        let dir = env::temp_dir().join(format!("utakata-left-{}", process::id()));
        fs::create_dir(&dir).unwrap();
        let note = dir.join("one.md");
        fs::write(&note, b"keep").unwrap();
        // Other tests in this process use up numbers too, so many are taken.
        let left: Vec<PathBuf> = (0..500).map(|n| dir.join(format!(".utakata-{}-{n}", process::id()))).collect();
        for l in &left {
            symlink(&note, l).unwrap()
        }
        write_own(&dir.join("alarm"), b"wake").unwrap();
        assert_eq!(fs::read(&note).unwrap(), b"keep");
        for l in &left {
            assert_eq!(fs::read_link(l).unwrap(), note)
        }
        assert_eq!(fs::read(dir.join("alarm")).unwrap(), b"wake");
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn a_file_is_there_whole_or_not_at_all() {
        let dir = env::temp_dir().join(format!("utakata-write-{}", process::id()));
        let file = dir.join("deep/one.json");
        write(&file, b"first").unwrap();
        write(&file, b"second").unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"second");
        assert_eq!(fs::read_dir(dir.join("deep")).unwrap().count(), 1, "nothing is left beside it");
        use std::os::unix::fs::PermissionsExt;
        write_own(&file, b"mine").unwrap();
        assert_eq!(fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn what_a_program_says_and_why_it_did_not() {
        assert_eq!(ask("cat", &[], b"through").unwrap(), b"through");
        assert_eq!(ask("sh", &["-c", "echo; echo no luck >&2; exit 3"], b"").unwrap_err(), "sh: no luck");
        assert_eq!(ask("there-is-no-such-program", &[], b"").unwrap_err(), "there-is-no-such-program is not installed");
    }
}
