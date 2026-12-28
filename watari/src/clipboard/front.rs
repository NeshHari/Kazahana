//! Which window is in front, and which were a moment ago. `watari clipboard follow` runs
//! beside each desktop, reads the desktop's state file whenever it changes, and records
//! the last few programs with their times. So `watari remember` can look up what was in
//! front when something was copied, even if that window has closed since.

use crate::bridge::here;
use crate::util::{own, runtime, write};
use crate::wm::{Env, Wm};
use serde_json::{Value, json};
use std::io::{self, Read};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use std::{fs, thread};

/// A program that was in front up to this long before the copy may have made it: some hide
/// their window as they copy, and people switch quickly. In ms, like the others.
const BEFORE: u64 = 1500;
/// How long the desktop may take to report a new window in front, such as one that was
/// clicked and copied from in one go.
const AFTER: u64 = 250;
/// How long wl-paste takes to start `watari remember`.
const START: u64 = 30;
/// How long a record is kept. Longer than anybody asks for.
const KEPT: u64 = 10_000;

/// Milliseconds since the machine started. Setting the time does not change this clock.
pub fn now() -> u64 {
    let mut t: libc::timespec = unsafe { std::mem::zeroed() };
    unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut t) };
    t.tv_sec as u64 * 1000 + t.tv_nsec as u64 / 1_000_000
}

#[derive(Debug, PartialEq)]
pub struct Around {
    /// Every program that was in front around the copy.
    pub apps: Vec<String>,
    /// The programs that may have made it, the likeliest last. There are two if a window came
    /// to the front at that very moment: the copy may be from it or from the one before.
    pub makers: Vec<String>,
}

/// The last programs in front, the current one at the end, and how many there have been. The
/// desktop keeps this list itself: from the current window alone, a late reader would miss one
/// that was there only for a moment. xmonad counts in the same way (MyDesk.hs).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fronts {
    n: u64,
    apps: Vec<String>,
}
impl Fronts {
    pub fn come(&mut self, app: &str) {
        if self.apps.last().is_some_and(|a| a == app) {
            return;
        }
        self.n += 1;
        self.apps.push(app.into());
        self.apps.drain(..self.apps.len().saturating_sub(8));
    }
    pub fn told(&self) -> Value {
        json!({"n": self.n, "apps": self.apps})
    }
    fn heard(desk: &Value) -> Option<Fronts> {
        let apps: Vec<String> =
            desk["fronts"]["apps"].as_array()?.iter().filter_map(|a| Some(a.as_str()?.to_string())).collect();
        if apps.is_empty() { None } else { Some(Fronts { n: desk["fronts"]["n"].as_u64()?, apps }) }
    }
    /// The programs after number `known`. None if there were more than the list holds.
    fn since(&self, known: u64) -> Option<&[String]> {
        // A desktop that restarted counts from 1 again.
        let new = if self.n < known { self.n } else { self.n - known } as usize;
        self.apps.get(self.apps.len().checked_sub(new)?..)
    }
}

fn places(wm: Wm, env: &Env) -> (PathBuf, PathBuf) {
    let display = env.get("WAYLAND_DISPLAY").map(|d| d.replace('/', "_")).unwrap_or_default();
    (wm.says(env), own().join(format!("front-{display}")))
}

/// What was in front around a copy that reached us at `began`. Waits until the desktop has
/// had time to report it.
pub fn around(began: u64) -> Result<Around, String> {
    let (wm, env) = here().ok_or("no desktop is running here")?;
    let (desk, file) = places(wm, &env);
    thread::sleep(Duration::from_millis((began + AFTER).saturating_sub(now())));
    let unknown = "\"watari clipboard follow\" is not running, so no copy is kept. \"watari parts\" starts it";
    // `watari clipboard follow` holds this lock as long as it runs.
    let lock = fs::File::open(file.with_extension("lock")).map_err(|_| unknown)?;
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_SH | libc::LOCK_NB) } == 0 {
        return Err(unknown.into());
    }
    // On a busy machine the follower may be late, so read the desktop's state as well.
    let (at, fronts) = said(&desk).ok_or("the desktop does not say which window is in front, so no copy is kept")?;
    let known = fs::read_to_string(&file).unwrap_or_default();
    if known.is_empty() {
        return Err(unknown.into());
    }
    at_intake(&with(&known, at, &fronts), began)
        .ok_or_else(|| "it is not known which program this was copied from, so it was not kept".into())
}

/// If no window was in front when the copy arrived, a window that came just after it still
/// counts for the rules (`apps`), but is not named as the origin (`makers`).
fn at_intake(text: &str, began: u64) -> Option<Around> {
    let (_, _, app) = lines(text).into_iter().rev().find(|(at, ..)| *at <= began)?;
    if app == MISSED {
        return None;
    }
    let mut around = read(text, began)?;
    if app.is_empty() {
        around.makers.clear();
    }
    Some(around)
}
/// Each line of the record: since when, the number in `Fronts`, and the program.
fn lines(text: &str) -> Vec<(u64, u64, &str)> {
    let one = |l: &'_ str| -> Option<(u64, u64, usize)> {
        let mut parts = l.splitn(3, '\t');
        let (at, n) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
        Some((at, n, l.len() - parts.next()?.len()))
    };
    text.lines().filter_map(|l| one(l).map(|(at, n, from)| (at, n, &l[from..]))).collect()
}
/// Written in place of windows that were missed.
const MISSED: &str = "?";
fn read(text: &str, began: u64) -> Option<Around> {
    let all = lines(text);
    // The record has to reach back far enough: a copy that took long to arrive may be older
    // than it. Nothing came before the first window of a desktop (n is 1).
    let (since, n, _) = *all.first()?;
    if since + BEFORE > began && n > 1 {
        return None;
    }
    let named = |a: &str| (!a.is_empty()).then(|| a.to_string());
    let last = all.len() - 1;
    let mut apps: Vec<String> = vec![];
    for (i, (.., app)) in all.iter().enumerate() {
        if i == last || all[i + 1].0 + BEFORE > began {
            if *app == MISSED {
                return None;
            }
            apps.extend(named(app).filter(|a| !apps.contains(a)));
        }
    }
    let then = all.iter().rposition(|(t, ..)| t + START <= began).unwrap_or(0);
    let mut makers: Vec<String> = named(all[then].2).into_iter().collect();
    for (i, (t, _, app)) in all.iter().enumerate().skip(then + 1) {
        // A window that was reported late has the same time as the one after it, and may have
        // been in front long before.
        if *t <= began + START || i < last && all[i + 1].0 == *t {
            makers.retain(|m| m != app);
            makers.extend(named(app));
        }
    }
    // Without a window in front nobody can copy: it was the one that was just coming.
    if makers.is_empty() {
        makers.extend(apps.last().cloned());
    }
    Some(Around { apps, makers })
}

/// What the desktop's state file says, and since when. It is replaced in one step, so it is
/// never half written.
fn said(desk: &Path) -> Option<(u64, Fronts)> {
    let (mut file, mut text) = (fs::File::open(desk).ok()?, vec![]);
    file.read_to_end(&mut text).ok()?;
    let old = SystemTime::now().duration_since(file.metadata().ok()?.modified().ok()?).unwrap_or_default();
    Some((now().saturating_sub(old.as_millis() as u64), Fronts::heard(&serde_json::from_slice(&text).ok()?)?))
}
/// The program of the window in front, "" for none.
pub fn in_front(desk: &Value) -> String {
    // niri and Hyprland say it here: their window in front may be on no listed workspace.
    if let Some(app) = desk["app"].as_str() {
        return app.into();
    }
    let all = desk["ws"].as_array().into_iter().flatten().flat_map(|w| w["wins"].as_array().into_iter().flatten());
    all.into_iter().find(|w| w["focus"] == true).and_then(|w| w["app"].as_str()).unwrap_or("").into()
}

/// The record with a line for each program that came since, and without lines that are too old.
fn with(text: &str, at: u64, fronts: &Fronts) -> String {
    let all = lines(text);
    let missed = [MISSED.to_string(), fronts.apps.last().cloned().unwrap_or_default()];
    let new = match all.last() {
        Some(&(_, known, _)) => fronts.since(known).unwrap_or(&missed),
        None => &missed[1..],
    };
    if new.is_empty() {
        return text.into();
    }
    // Times never go backwards.
    let at = at.max(all.last().map_or(0, |l| l.0));
    // A line counts until the next one begins, so keep the last one that is older than KEPT.
    let from = all.iter().rposition(|(t, ..)| t + KEPT < at).unwrap_or(0);
    let clean = |app: &String| app.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>();
    all[from..]
        .iter()
        .map(|(t, n, a)| format!("{t}\t{n}\t{a}\n"))
        .chain(new.iter().map(|a| format!("{at}\t{}\t{}\n", fronts.n, clean(a))))
        .collect()
}

pub fn follow() -> io::Result<()> {
    let (wm, env) = here().ok_or_else(|| io::Error::other("no desktop is running here"))?;
    let (desk, file) = places(wm, &env);
    let folder = desk.parent().unwrap_or(Path::new("/"));
    fs::create_dir_all(folder)?;
    fs::create_dir_all(own())?;
    let lock = fs::File::create(file.with_extension("lock"))?;
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX) } != 0 {
        return Err(io::Error::last_os_error());
    }
    let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    let mut hear = unsafe { fs::File::from_raw_fd(fd) };
    let path = std::ffi::CString::new(folder.as_os_str().as_encoded_bytes())?;
    if unsafe { libc::inotify_add_watch(fd, path.as_ptr(), libc::IN_MOVED_TO | libc::IN_CLOSE_WRITE) } < 0 {
        return Err(io::Error::last_os_error());
    }
    // A connection to the desktop, only to notice when it ends. Otherwise this would wait for
    // ever for the next window of a desktop that has gone.
    let door = UnixStream::connect(
        runtime().join(env.get("WAYLAND_DISPLAY").ok_or_else(|| io::Error::other("WAYLAND_DISPLAY is not set"))?),
    )?;
    // Keep the record over a restart. What an earlier desktop on this display left is too old to count.
    let mut text = fs::read_to_string(&file).unwrap_or_default();
    let mut part = [0u8; 4096];
    loop {
        if let Some((at, fronts)) = said(&desk) {
            let new = with(&text, at, &fronts);
            if new != text {
                write(&file, &new)?;
                text = new;
            }
        }
        if !more([fd, door.as_raw_fd()])? {
            return Ok(());
        }
        match hear.read(&mut part) {
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
}
/// Waits until `hear` can be read (true) or `door` has closed (false).
fn more([hear, door]: [i32; 2]) -> io::Result<bool> {
    let mut both =
        [(hear, libc::POLLIN), (door, libc::POLLRDHUP)].map(|(fd, events)| libc::pollfd { fd, events, revents: 0 });
    loop {
        if unsafe { libc::poll(both.as_mut_ptr(), 2, -1) } < 0 {
            let e = io::Error::last_os_error();
            if e.kind() != io::ErrorKind::Interrupted {
                return Err(e);
            }
        } else if both[1].revents != 0 {
            return Ok(false);
        } else if both[0].revents != 0 {
            return Ok(true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn apps(text: &str, began: u64) -> Vec<String> {
        read(text, began).unwrap().apps
    }
    fn makers(text: &str, began: u64) -> Vec<String> {
        read(text, began).unwrap().makers
    }
    fn told(n: u64, apps: &[&str]) -> Fronts {
        Fronts { n, apps: apps.iter().map(|a| a.to_string()).collect() }
    }
    #[test]
    fn empty_focus_is_known_but_the_origin_is_not() {
        for log in ["7\t1\t\n", "7\t1\t\n5100\t2\tnotes\n", "7\t1\tnotes\n4900\t2\t\n"] {
            assert!(at_intake(log, 5000).unwrap().makers.is_empty(), "{log:?}");
        }
        assert!(at_intake("5100\t2\tnotes\n", 5000).is_none());
        assert!(at_intake("7\t1\t?\n", 5000).is_none());
        assert!(at_intake("7\t1\tnotes\n", 5000).is_some());
    }
    #[test]
    fn whoever_was_in_front_around_the_copy_counts() {
        let text = "1000\t1\tkeys\n5000\t2\tbrowser\n5040\t3\teditor\n";
        // Its window closed just before the copy reached us.
        assert_eq!(apps(text, 5010), ["keys", "browser", "editor"]);
        assert_eq!(apps(text, 6400), ["keys", "browser", "editor"]);
        assert_eq!(apps(text, 6520), ["browser", "editor"], "by then somebody else copied");
        assert_eq!(apps(text, 60_000), ["editor"], "the last one stays");
        assert_eq!(read("", 5), None, "nothing is known");
        assert_eq!(
            read("7\t1\t\n", 5000),
            Some(Around { apps: vec![], makers: vec![] }),
            "an empty desktop is known to be empty"
        );
        // Copied in the bank's window, but it arrived after that line was gone.
        assert_eq!(read("21000\t8\teditor\n33000\t9\tnotes\n", 20_000), None, "what was before is not known");
        assert_eq!(read("21000\t8\teditor\n33000\t9\tnotes\n", 22_000), None, "nor what was there a second before");
        assert_eq!(apps("21000\t8\teditor\n33000\t9\tnotes\n", 22_500), ["editor", "notes"]);
        assert_eq!(apps("21000\t1\teditor\n", 21_500), ["editor"], "the first of all windows had none before it");
    }
    #[test]
    fn who_made_it() {
        let text = "1000\t1\tkeys\n5000\t2\tbrowser\n";
        assert_eq!(makers(text, 5100), ["browser"]);
        assert_eq!(makers(text, 4900), ["keys"], "it was left a while after that");
        assert_eq!(makers("1000\t1\t\n5000\t2\tnotes\n", 5010), ["notes"], "no window copies nothing");
        assert_eq!(makers("1000\t1\t\n5000\t2\tnotes\n", 4900), ["notes"], "nor long before");
        // The browser came at the moment of the copy: it may be from either, so both are named.
        for began in [4980, 5000, 5005, 5000 + START - 1] {
            assert_eq!(makers(text, began), ["keys", "browser"], "heard of at {began}");
        }
    }
    #[test]
    fn a_visit_nobody_saw_is_heard_of_later() {
        // The follower hung from the visit to the bank until long after it.
        let late = with("1000\t4\tnotes\n", 9000, &told(6, &["notes", "bank", "notes"]));
        assert_eq!(late, "1000\t4\tnotes\n9000\t6\tbank\n9000\t6\tnotes\n");
        assert_eq!(apps(&late, 7000), ["notes", "bank"]);
        assert_eq!(makers(&late, 7000), ["notes", "bank"]);
        assert_eq!(makers(&late, 9500), ["notes"]);
        // More than the list holds: then nothing is known of that time.
        let far = with("1000\t4\tnotes\n", 9000, &told(20, &["a", "b", "c"]));
        assert_eq!(read(&far, 7000), None);
        assert_eq!(read(&far, 9100), None);
        assert_eq!(apps(&far, 12_000), ["c"]);
        // A desktop that restarted.
        assert_eq!(
            with("1000\t40\tnotes\n", 9000, &told(2, &["", "bank"])),
            "1000\t40\tnotes\n9000\t2\t\n9000\t2\tbank\n"
        );
    }
    #[test]
    fn the_desktop_counts_them() {
        let mut f = Fronts::default();
        for app in ["", "notes", "notes", "bank", "notes"] {
            f.come(app);
        }
        assert_eq!(f, told(4, &["", "notes", "bank", "notes"]));
        assert_eq!(Fronts::heard(&json!({"fronts": f.told()})), Some(f.clone()));
        assert_eq!(Fronts::heard(&json!({"ws": []})), None, "one that does not say so is not taken for an empty one");
        (0..20).for_each(|i| f.come(&i.to_string()));
        assert_eq!((f.n, f.apps.len(), f.since(23).unwrap().len(), f.since(10)), (24, 8, 1, None));
    }
    #[test]
    fn only_what_matters_is_written_down() {
        let mut text = String::new();
        for i in 0..100 {
            text = with(&text, i * 1000, &told(i + 1, &[&format!("app{i}")]));
        }
        assert!(text.lines().count() <= 13, "{text}");
        assert_eq!(with(&text, 200_000, &told(100, &["app99"])), text, "the same again is nothing new");
        // A program that was in front for a long time is still known when it leaves.
        let one = with("", 5, &told(1, &["keys"]));
        assert_eq!(apps(&with(&one, 900_000, &told(2, &["keys", "editor"])), 900_010), ["keys", "editor"]);
        assert_eq!(lines(&with("", 5, &told(1, &["a\tb\nc"]))), [(5, 1, "a b c")]);
    }
    #[test]
    fn whoever_follows_ends_with_the_desktop() {
        use std::io::Write;
        let ((mut says, hears), (desktop, door)) = (UnixStream::pair().unwrap(), UnixStream::pair().unwrap());
        let both = [hears.as_raw_fd(), door.as_raw_fd()];
        says.write_all(b"x").unwrap();
        assert!(more(both).unwrap());
        drop(desktop);
        assert!(!more(both).unwrap(), "also with something still to be heard");
    }
    #[test]
    fn what_the_desktops_say() {
        let xmonad = json!({"ws": [{"wins": [{"app": "a"}]}, {"wins": [{"app": "b"}, {"app": "c", "focus": true}]}]});
        assert_eq!(in_front(&xmonad), "c");
        assert_eq!(in_front(&json!({"app": "special", "ws": []})), "special");
        for odd in [json!(null), json!([]), json!({"ws": 3}), json!({"ws": [{"wins": [{}]}]})] {
            assert_eq!(in_front(&odd), "");
        }
    }
}
