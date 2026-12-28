//! Who comes first. A login's scope holds everything that is started in it: the compositor and the
//! island, but also every program opened from them, and a compile with sixteen processes then gets
//! sixteen shares against one. So the user's own systemd is asked, without root, for two places:
//! a scope for the desktops of this session, and for each program one of its own in app.slice,
//! where systemd wants programs.
//!
//! The kernel weighs the desktop's scope against all programs together, WEIGHT to 100, but only while
//! both want the processors. Nothing is switched on for a movement and nothing has to be taken back:
//! at rest the desktop wants nothing, and the programs have it all.
//!
//! A desktop starts in its place (`within`). Moved there later, it would have started its island by
//! then, which would stay behind with all that is opened from it. Programs are moved out by `sort`,
//! which looks whenever yutori.rs does: when a window opens, when programs begin to wait for the
//! processors, and else every ten seconds. Without the user's systemd nothing happens. `watari run`
//! and `watari seat` stay in the login's scope, so that they end with the login.

use crate::util::*;
use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, SyncSender};
use std::sync::{LazyLock, OnceLock};
use std::time::{Duration, Instant};
use std::{fs, io};

/// The desktop by name, as the kernel cuts it, wherever it hangs, except in a job (JOBS). Its helpers
/// need no name: they are children of these.
const OURS: [&str; 11] = [
    "watari",
    "minato",
    "xmonad",
    "niri",
    "hyprland",
    "start-hyprland",
    "quickshell",
    "qs",
    "utakata",
    "xwayland",
    "xwayland-satell",
];
/// What these start is what a key asked for: a program.
const STARTERS: [&str; 5] = ["minato", "xmonad", "niri", "hyprland", "start-hyprland"];

struct Process {
    /// Without what a package puts around it: ".niri-wrapped", "xmonad-x86_64-l".
    name: String,
    parent: i32,
    /// When it began: its number may be another one's later.
    began: u64,
    /// The desktop's by its name, but what somebody does with it (JOBS).
    job: bool,
}
impl Process {
    fn ours(&self) -> bool {
        OURS.contains(&self.name.as_str())
    }
}
/// What these words after `watari` start is somebody's own work, with all that it starts in turn: a shell in
/// a terminal, which goes on when the desktop does not, an update, which compiles for minutes, and smaller copies of films.
const JOBS: [&[u8]; 3] = [b"keep", b"update", b"smaller"];
fn job(cmdline: &[u8]) -> bool {
    cmdline.split(|b| *b == 0).skip(1).find(|w| !w.starts_with(b"-")).is_some_and(|w| JOBS.contains(&w))
}
fn plain(comm: &str) -> String {
    let name = comm.trim_start_matches('.').to_lowercase();
    let name = name.split_once("-wrap").map_or(name.as_str(), |(n, _)| n);
    if name.starts_with("xmonad") { "xmonad".into() } else { name.into() }
}
fn read(pid: i32) -> Option<Process> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let (front, back) = stat.rsplit_once(')')?;
    let name = plain(front.split_once('(')?.1);
    let mut back = back.split_whitespace();
    // One that has ended cannot be moved.
    let parent = back.next().filter(|s| *s != "Z" && *s != "X").and(back.next())?.parse().ok()?;
    let began = back.nth(17)?.parse().ok()?;
    let job = name == "watari" && fs::read(format!("/proc/{pid}/cmdline")).is_ok_and(|c| job(&c));
    Some(Process { name, parent, began, job })
}

/// The programs among these processes: the first process of each, and all of its own.
fn programs(all: &HashMap<i32, Process>) -> BTreeMap<i32, Vec<i32>> {
    let above = |pid: i32| {
        std::iter::successors(Some(pid), |p| all.get(p).map(|q| q.parent))
            .skip(1)
            .take_while(|p| all.contains_key(p))
            .take(64)
    };
    // What is part of a job, and of which: the outermost.
    let jobs: HashMap<i32, i32> = all
        .keys()
        .filter_map(|pid| Some((*pid, std::iter::once(*pid).chain(above(*pid)).filter(|p| all[p].job).last()?)))
        .collect();
    let ours = |pid: i32| all[&pid].ours() && !jobs.contains_key(&pid);
    // Whatever the desktop hangs on belongs to it too: the login's shell, a script that keeps the lock running.
    let mut holds: Vec<i32> = all.keys().filter(|pid| ours(**pid)).flat_map(|pid| above(*pid)).collect();
    holds.sort();
    let desktop = |pid: i32| ours(pid) || holds.binary_search(&pid).is_ok();
    let mut found = BTreeMap::<i32, Vec<i32>>::new();
    for pid in all.keys().copied().filter(|p| !desktop(*p)) {
        // Up to the last one before the desktop, or before somebody who is not here.
        let (mut top, mut on) = (pid, None);
        for p in above(pid) {
            if desktop(p) {
                on = Some(p);
                break;
            }
            top = p;
        }
        if on.is_none_or(|p| STARTERS.contains(&all[&p].name.as_str())) {
            found.entry(top).or_default().push(pid);
        } else if let Some(job) = jobs.get(&pid) {
            found.entry(*job).or_default().push(pid);
        }
    }
    found.values_mut().for_each(|v| v.sort());
    found
}

/// The desktop's part where a program has 100: the most there is. Beside a compile a crossing is
/// measurably sooner with it than with 1000, and CPUWeight=idle for app.slice brings nothing more.
const WEIGHT: u32 = 10000;
/// What the scope of the desktops is called, with the process of `watari run` behind it.
const DESK: &str = "watari-desktop-";
/// And a program's. Not "app-watari-": for names with "app-" in front a distribution may say that they end with
/// graphical-session.target (PartOf, in app-.scope.d), and that ends at every crossing. What runs in a kept
/// terminal is to go on.
const APP: &str = "watari-app-";

/// The cgroup of a process, as a path below /sys/fs/cgroup.
fn group(pid: i32) -> Option<String> {
    fs::read_to_string(format!("/proc/{pid}/cgroup"))
        .ok()?
        .lines()
        .find_map(|l| l.strip_prefix("0::").map(String::from))
}
/// Where the scopes of the desktops lie, if this process is in one.
fn around(group: &str) -> Option<&str> {
    group.rsplit_once('/').filter(|(_, scope)| scope.starts_with(DESK)).map(|(around, _)| around)
}
fn scope(name: &str, pid: i32) -> String {
    let name: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
    format!("{APP}{name}-{pid}.scope")
}
fn systemd(what: &str, words: &[&str]) -> io::Result<()> {
    let mut c = Command::new("busctl");
    c.args([
        "--user",
        "--quiet",
        "--timeout=5",
        "--",
        "call",
        "org.freedesktop.systemd1",
        "/org/freedesktop/systemd1",
        "org.freedesktop.systemd1.Manager",
        what,
    ]);
    answer(c.args(words), b"", Duration::from_secs(6)).map(drop)
}
/// Moves this process into a scope of its own, and says which cgroup that is. As each has a weight,
/// one program has the same share as another, however many processes it has. Delegated: only then
/// may somebody other than systemd put processes into it.
fn place(slice: &str, name: &str, weight: u32, pid: i32) -> io::Result<String> {
    let (id, weight) = (pid.to_string(), weight.to_string());
    systemd(
        "StartTransientUnit",
        &[
            "ssa(sv)a(sa(sv))",
            name,
            "fail",
            "5",
            "PIDs",
            "au",
            "1",
            &id,
            "Slice",
            "s",
            slice,
            "CollectMode",
            "s",
            "inactive-or-failed",
            "CPUWeight",
            "t",
            &weight,
            "Delegate",
            "b",
            "true",
            "0",
        ],
    )?;
    // systemd answers before it has done it.
    for _ in 0..100 {
        let now = group(pid).ok_or(io::ErrorKind::NotFound)?;
        if now.ends_with(name) {
            return Ok(now);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    Err(io::Error::other(format!("systemd did not move it to {name}")))
}
/// Out of the login's scope, which is root's, only systemd can move a process.
fn attach(group: &str, pid: i32) -> io::Result<()> {
    systemd("AttachProcessesToUnit", &["ssau", group.rsplit('/').next().unwrap_or(""), "", "1", &pid.to_string()])
}
/// Moves the others after it. One by one: a compiler may have ended by now, and with it a whole
/// list would be turned down.
fn follow(group: &str, pids: impl IntoIterator<Item = i32>) {
    for pid in pids {
        if fs::write(format!("/sys/fs/cgroup{group}/cgroup.procs"), pid.to_string())
            .is_err_and(|e| e.kind() == io::ErrorKind::PermissionDenied)
        {
            let _ = attach(group, pid);
        }
    }
}

/// The desktops' scope, once systemd has answered, and the process that keeps it.
static PLACE: OnceLock<Option<(String, i32)>> = OnceLock::new();

/// A process that only waits, until this one ends, however it does, and then takes this file away.
fn keeper(file: &Path) -> io::Result<Child> {
    Command::new("sh")
        .args(["-c", "read -r _; exec rm -f -- \"$0\""])
        .arg(file)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
}
/// Asks for the desktops' scope while the session begins. Between two desktops it would be empty,
/// and systemd removes an empty one, so a process that only waits stays in it. `word` is what is said of
/// the machine (yutori.rs): Minato lives on after a Watari that crashed, and would go by its last word for ever.
/// `desktop` is one that runs already, if this session takes it over: its place stays the place.
pub fn begin(word: &Path, desktop: Option<i32>) {
    // Never dropped: with it the pipe would close that says that this process is there.
    static KEEPER: OnceLock<Child> = OnceLock::new();
    let keeps = keeper(word).map(|c| KEEPER.get_or_init(|| c).id() as i32);
    std::thread::spawn(move || {
        let there = desktop.and_then(group).filter(|g| around(g).is_some());
        let made = keeps.and_then(|pid| {
            let group = match there {
                Some(there) => attach(&there, pid).map(|()| there)?,
                None => place("-.slice", &format!("{DESK}{}.scope", std::process::id()), WEIGHT, pid)?,
            };
            Ok((group, pid))
        });
        let _ = PLACE.set(
            made.map_err(|e| crate::session::log(&format!("the desktop does not come first at the processors: {e}")))
                .ok(),
        );
    });
}
/// This desktop will start in its place, and with it all that it starts: before its first line it
/// waits until systemd has moved it. If that takes long, it starts without.
pub fn within(c: &mut Command) {
    let began = Instant::now();
    while PLACE.get().is_none() && began.elapsed() < Duration::from_millis(300) {
        std::thread::sleep(Duration::from_millis(2));
    }
    let Some(Some((group, _))) = PLACE.get() else { return };
    let Ok((mut ours, its)) = UnixStream::pair() else { return };
    std::thread::spawn(move || {
        // If it is never started, its end closes and this ends too.
        let mut pid = [0; 4];
        if ours.read_exact(&mut pid).is_ok() {
            if let Err(e) = attach(group, i32::from_ne_bytes(pid)) {
                crate::session::log(&format!("this desktop does not come first at the processors: {e}"));
            }
            let _ = ours.write_all(b"!");
        }
    });
    // Only async-signal-safe syscalls between fork and exec.
    unsafe {
        c.pre_exec(move || {
            let (pid, mut wait) =
                (libc::getpid().to_ne_bytes(), libc::pollfd { fd: its.as_raw_fd(), events: libc::POLLIN, revents: 0 });
            if libc::write(wait.fd, pid.as_ptr().cast(), pid.len()) == pid.len() as isize {
                libc::poll(&mut wait, 1, 500);
            }
            Ok(())
        });
    }
}

/// Has every program moved out of the desktops' place. By a thread of its own: systemd may take its
/// time for each, and whoever asks has a machine to look after.
pub fn sort() {
    static ASK: LazyLock<SyncSender<()>> = LazyLock::new(|| beside(move_out));
    let _ = ASK.try_send(());
}
/// A thread that does this whenever it is asked to. However often it is asked meanwhile, it does it once more.
fn beside(mut what: impl FnMut() + Send + 'static) -> SyncSender<()> {
    let (ask, asked) = mpsc::sync_channel(1);
    std::thread::spawn(move || asked.iter().for_each(|()| what()));
    ask
}
fn move_out() {
    let Some(Some((around, keeps))) = PLACE.get() else { return };
    // What a program starts while it is moved may stay behind, so look again.
    for _ in 0..4 {
        let text = fs::read_to_string(format!("/sys/fs/cgroup{around}/cgroup.procs")).unwrap_or_default();
        let all: HashMap<i32, Process> = text
            .lines()
            .filter_map(|l| l.parse().ok())
            .filter(|p| p != keeps)
            .filter_map(|p| Some((p, read(p)?)))
            .collect();
        let found = programs(&all);
        if found.is_empty() {
            return;
        }
        // The one before it may have taken seconds.
        let still = |pid: &i32| stays(*pid, all[pid].began, around);
        for (top, pids) in found {
            // Its parent may have gone ahead.
            let there = group(all[&top].parent).filter(|g| g.rsplit('/').next().is_some_and(|s| s.starts_with(APP)));
            // If it has ended in the meantime, what it leaves behind is found by the next look.
            if let Some(to) = there.or_else(|| {
                still(&top).then(|| place("app.slice", &scope(&all[&top].name, top), 100, top).ok()).flatten()
            }) {
                follow(&to, pids.into_iter().filter(still));
            }
        }
    }
}
/// Whether this is still the process that began then, and still lies there.
fn stays(pid: i32, began: u64, there: &str) -> bool {
    group(pid).is_some_and(|g| g == there) && read(pid).is_some_and(|p| p.began == began)
}
/// The same for a program that Watari itself has started: a window that is opened again after a crossing.
pub fn apart(pid: i32) {
    if let Some(p) = PLACE.get().and_then(|p| p.as_ref()).and_then(|_| read(pid)) {
        let own = scope(&p.name, pid);
        let _ = place("app.slice", &own, 100, pid).map(|group| follow(&group, crate::resume::children(pid)));
    }
}

/// How the desktop and the programs share: the desktop's part in percent, and how many programs
/// have a place of their own. None where nothing is sorted.
fn shares() -> Option<(u64, usize)> {
    let said: serde_json::Value = serde_json::from_str(&crate::session::ask("status").ok()?).ok()?;
    let desk = group(said["pid"].as_i64()? as i32)?;
    let around = format!("/sys/fs/cgroup{}", around(&desk)?);
    let weight = |g: &str| fs::read_to_string(format!("{g}/cpu.weight")).ok()?.trim().parse::<u64>().ok();
    let apps = format!("{around}/app.slice");
    let (ours, theirs) = (weight(&format!("/sys/fs/cgroup{desk}"))?, weight(&apps).unwrap_or(100));
    let own = fs::read_dir(apps)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with(APP))
        .count();
    Some((100 * ours / (ours + theirs).max(1), own))
}
/// For `watari yutori` and `watari doctor`.
pub fn said() -> String {
    match shares() {
        Some((part, n)) => format!("the desktop. It gets up to {part} % of them when programs want them all, and at rest programs have everything ({n} program{} in places of their own)", if n == 1 { "" } else { "s" }),
        None => "nobody, the desktop and programs share one place. That needs a session of Watari, and the systemd of your user".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "pid parent name", or "pid parent watari keep" and what else is a job.
    fn of(text: &str) -> Vec<(i32, Vec<i32>)> {
        let all = text.lines().filter(|l| !l.trim().is_empty()).map(|l| {
            let w: Vec<&str> = l.split_whitespace().collect();
            (
                w[0].parse().unwrap(),
                Process {
                    name: plain(w[2]),
                    parent: w[1].parse().unwrap(),
                    began: 0,
                    job: job(w[2..].join("\0").as_bytes()),
                },
            )
        });
        programs(&all.collect()).into_iter().collect()
    }
    const LOGIN: &str = "10 1 greetd\n11 10 sh\n12 11 watari\n13 12 watari\n";

    #[test]
    fn on_xmonad() {
        let got = of(&format!("{LOGIN}20 12 minato\n21 20 minato\n22 21 watari\n23 22 xmonad-aarch64-\n24 22 shell.sh\n25 24 qs\n26 25 watari\n27 25 nmcli\n28 22 wl-paste\n29 28 watari\n30 22 utakata\n31 22 idle.sh\n32 31 swayidle
            40 23 sh\n41 40 firefox\n42 41 Web\n50 1 .ghostty-wrappe\n51 50 watari keep\n52 1 watari keep\n53 52 fish\n54 53 make\n60 21 Xwayland\n70 1 lock.sh\n71 70 qs\n"));
        assert_eq!(got, [(40, vec![40, 41, 42]), (50, vec![50, 51]), (52, vec![52, 53, 54])]);
    }
    #[test]
    fn on_niri_and_hyprland() {
        for (desk, starter) in
            [("niri", "20 12 niri"), (".Hyprland-wrapp", "19 12 start-hyprland\n20 19 .Hyprland-wrapp")]
        {
            let got = of(&format!(
                "{LOGIN}{starter}\n22 20 watari\n23 22 watari\n24 22 .quickshell-wra\n25 24 sh\n26 25 nmcli\n27 20 xwayland-satell\n28 27 Xwayland\n30 20 waybar\n40 1 mpv\n41 1 sh\n42 41 make\n43 42 cc\n"
            ));
            assert_eq!(got, [(30, vec![30]), (40, vec![40]), (41, vec![41, 42, 43])], "{desk}");
        }
    }
    #[test]
    fn an_update_and_other_long_work_is_no_part_of_the_desktop() {
        let island = format!("{LOGIN}20 12 minato\n22 20 watari\n25 22 qs\n26 25 watari\n");
        // From the settings: a terminal that is kept, and in it the update, which compiles and tries what it has made.
        let got = of(&format!(
            "{island}50 1 ghostty\n51 50 watari keep\n52 1 watari keep\n53 52 sh\n54 53 watari update\n55 54 setup.sh\n56 55 cargo\n57 56 rustc\n58 56 rustc\n59 54 watari\n"
        ));
        assert_eq!(got, [(50, vec![50, 51]), (52, (52..60).collect())]);
        // Started by the island itself, which waits for its answer.
        let got = of(&format!("{island}30 25 watari smaller\n31 30 ffmpeg\n32 30 watari\n33 25 nmcli\n"));
        assert_eq!(got, [(30, vec![30, 31, 32])]);
        for (line, is) in [
            ("watari keep", true),
            ("/usr/bin/watari --posix keep fish", true),
            ("watari update back", true),
            ("watari smaller --batch a", true),
            ("watari sounds", false),
            ("watari", false),
            ("watari to update", false),
        ] {
            assert_eq!(job(line.replace(' ', "\0").as_bytes()), is, "{line}");
        }
    }
    #[test]
    fn what_was_left_behind_goes_too_and_nothing_goes_twice() {
        // Its parent has been moved, and is not in the desktop's place any more.
        assert_eq!(of(&format!("{LOGIN}43 42 cc\n")), [(43, vec![43])]);
        assert_eq!(of(LOGIN), []);
        assert_eq!(of(""), []);
        // Numbers that are given again must not lead round in a circle.
        assert_eq!(of("5 6 a\n6 5 b\n").len(), 2);
    }
    #[test]
    fn the_last_word_goes_with_whoever_said_it() {
        let file = std::env::temp_dir().join(format!("watari-word $-{}", std::process::id()));
        fs::write(&file, "x").unwrap();
        let mut keeper = keeper(&file).unwrap();
        std::thread::sleep(Duration::from_millis(100));
        assert!(file.exists() && keeper.try_wait().unwrap().is_none());
        // As the kernel does it with all that a process has open.
        drop(keeper.stdin.take());
        assert!(keeper.wait().unwrap().success() && !file.exists());
    }
    #[test]
    fn who_asks_does_not_wait_and_is_heard() {
        let (begins, begun) = mpsc::channel();
        let (go, wait) = mpsc::channel();
        let ask = beside(move || {
            begins.send(()).unwrap();
            wait.recv().unwrap()
        });
        let long = Duration::from_secs(20);
        let _ = ask.try_send(());
        begun.recv_timeout(long).unwrap();
        // It is at work now, and systemd says nothing.
        for _ in 0..5 {
            let _ = ask.try_send(());
        }
        assert!(begun.try_recv().is_err(), "one at a time");
        go.send(()).unwrap();
        begun.recv_timeout(long).expect("once more, for what has come since");
        go.send(()).unwrap();
        assert!(begun.recv_timeout(Duration::from_millis(100)).is_err(), "and no more than once");
    }
    #[test]
    fn a_number_that_was_given_again_is_let_be() {
        let me = std::process::id() as i32;
        let (began, there) = (read(me).unwrap().began, group(me).unwrap());
        assert!(
            stays(me, began, &there)
                && !stays(me, began + 1, &there)
                && !stays(me, began, "/elsewhere")
                && !stays(-1, began, &there)
        );
    }
    #[test]
    fn only_a_desktop_in_its_place_is_sorted() {
        assert_eq!(
            around("/user.slice/user-1000.slice/user@1000.service/watari-desktop-7.scope"),
            Some("/user.slice/user-1000.slice/user@1000.service")
        );
        for other in
            ["/init.scope", "/user.slice/user-1000.slice/session-2.scope", "/", "", "/watari-desktop-7.scope/x"]
        {
            assert_eq!(around(other), None, "{other}");
        }
        assert_eq!(scope("web content-1", 7), "watari-app-web_content_1-7.scope");
        assert!(read(std::process::id() as i32).is_some_and(|p| !p.job) && read(-1).is_none());
    }
}
