//! A desktop as a program: the command that starts it, whether it stands, how one that hangs is ended,
//! and the last words in its log. What it means for the session is said in session.rs.

use super::*;
use crate::{hold, resume, timeline};
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};
use std::{fs, io, thread};

const VMWARE: &str = "/usr/local/lib/watari/vmware.so";

/// Minato's own guard starts it again after a crash, at once, and locked if it was. If Minato
/// crashes in its first five seconds and was not locked, the guard gives up and ends. Only then
/// does Watari step in, so the two never both start it.
const GUARD: [(&str, &str); 2] = [("MINATO_GUARD", "1"), ("MINATO_LOCK", "exec \"$HOME/scripts/lock.sh\"")];

/// Loads this library into the program, with those it has already.
pub(super) fn load(c: &mut Command, library: &str) {
    let set = c.get_envs().find(|(name, _)| *name == "LD_PRELOAD").and_then(|(_, to)| to?.to_str().map(String::from));
    let all = set.or_else(|| var("LD_PRELOAD")).map_or(library.into(), |others| format!("{library}:{others}"));
    c.env("LD_PRELOAD", all);
}

/// The command that starts it, with the variables for everything that runs on it.
pub(super) fn bare(wm: Wm) -> Command {
    let command = wm.command();
    let mut c = Command::new(&command[0]);
    c.args(&command[1..])
        .env("WATARI_DESK", wm.name())
        .env("XDG_CURRENT_DESKTOP", wm.current())
        .env("XDG_SESSION_DESKTOP", wm.current())
        .env("XDG_SESSION_TYPE", "wayland");
    for n in ["NIRI_SOCKET", "HYPRLAND_INSTANCE_SIGNATURE", "XMONAD_PLAIN"] {
        c.env_remove(n);
    }
    if wm == Xmonad {
        c.envs(GUARD);
    }
    c
}
/// Writes its files and returns its command. This can be done while the old desktop still has the screen.
pub(super) fn ready(wm: Wm, plain: bool) -> Command {
    crate::screens::before(wm).unwrap_or_else(|e| log(&format!("the scale of the screens: {e}")));
    crate::focus::before(wm);
    crate::theme::before(wm).unwrap_or_else(|e| log(&format!("the theme's colours: {e}")));
    crate::keyboard::before(wm).unwrap_or_else(|e| log(&format!("the keys with digits: {e}")));
    let mut c = bare(wm);
    if plain {
        c.env("XMONAD_PLAIN", "1");
    }
    wm.without_own(&mut c);
    // VMware's graphics need an extra library ("setup.sh vmware"), except on Minato.
    if wm != Xmonad && Path::new(VMWARE).is_file() && Path::new("/sys/module/vmwgfx").is_dir() {
        load(&mut c, VMWARE);
    }
    crate::keyboard::tell(&mut c);
    // Always this name: it is a link to the pointer in use, which may be the user's own.
    c.env("XCURSOR_THEME", crate::pointer::NAME);
    c.env("XCURSOR_PATH", crate::pointer::path(var("XCURSOR_PATH")));
    // So that lazygit has the accent wherever it is started from.
    if let Some(files) = crate::accent::lazygit(&config()) {
        c.env("LG_CONFIG_FILE", files);
    }
    c
}
/// Its pid, and whether it has ended: after that the pid may belong to another process.
pub(super) fn start(wm: Wm, mut c: Command, tell: &Sender<Event>) -> io::Result<(i32, Arc<AtomicBool>)> {
    // What the last xmonad wrote is out of date. The files are emptied, not deleted: the
    // island can only watch a file that exists.
    if wm == Xmonad {
        let _ = write(&runtime().join("xmonad/_DESK"), "").and_then(|()| write(&runtime().join("xmonad/_ISLAND"), ""));
    }
    // On a full disk the desktop still starts, only without a log.
    let log = || {
        fs::create_dir_all(state().join("watari"))?;
        // Appended to, so that it can be made shorter while it is written (parts.rs).
        let file = state().join(format!("watari/{}.log", wm.name()));
        let out = fs::OpenOptions::new().create(true).append(true).open(file)?;
        out.set_len(0)?;
        Ok::<_, io::Error>((out.try_clone()?, out))
    };
    match log() {
        Ok((out, err)) => c.stdout(out).stderr(err),
        Err(_) => c.stdout(Stdio::null()).stderr(Stdio::null()),
    };
    crate::first::within(&mut c);
    let mut child = c.stdin(Stdio::null()).spawn()?;
    let (pid, tell, gone) = (child.id() as i32, tell.clone(), Arc::new(AtomicBool::new(false)));
    let ended = gone.clone();
    DESKTOP.store(pid, SeqCst);
    // The session may have been told to end before there was a pid to pass the signal on to.
    if TOLD.load(SeqCst) {
        kill(pid, libc::SIGTERM);
    }
    thread::spawn(move || {
        use std::os::unix::process::ExitStatusExt;
        let s = child.wait().ok();
        ended.store(true, SeqCst);
        let _ = DESKTOP.compare_exchange(pid, 0, SeqCst, SeqCst);
        let _ = tell.send(Event::Ended(pid, s.and_then(|s| s.code()), s.and_then(|s| s.signal())));
    });
    Ok((pid, gone))
}

/// A desktop that has given up the card (seat.rs) and is ending out of sight.
pub(super) struct Old {
    pub(super) wm: Wm,
    pub(super) pid: i32,
    /// The compositor itself (`Session::shows`).
    pub(super) shows: i32,
    pub(super) gone: Arc<AtomicBool>,
}
impl Old {
    pub(super) fn runs(&self) -> bool {
        !self.gone.load(SeqCst) || self.shows != self.pid && resume::runs(self.shows)
    }
    /// Ends it at once, now that it has given up the card and has no windows, so that the next desktop starts while the
    /// kernel still clears it away: on an RTX 5060 that took 100 to 170 ms. Its names are free from here on. If it
    /// ended by itself it would remove them later, when they are the next desktop's.
    pub(super) fn cut(&self, env: &Env) -> bool {
        if self.shows <= 1 || !resume::runs(self.shows) {
            return false;
        }
        // Minato's guard puts the console right, and does not start it again.
        if self.shows != self.pid {
            kill(self.pid, libc::SIGTERM);
        }
        kill(self.shows, libc::SIGKILL);
        for name in names(env) {
            let _ = fs::remove_file(name);
        }
        true
    }
    pub(super) fn kill(&self) {
        if !self.gone.load(SeqCst) {
            kill_all(self.pid);
        }
        // If its guard was killed, the compositor still runs.
        if self.shows != self.pid && resume::runs(self.shows) {
            kill_all(self.shows);
        }
    }
}
/// The files by which programs find this desktop.
fn names(env: &Env) -> Vec<std::path::PathBuf> {
    let plain = |s: &&String| !s.is_empty() && !s.contains('/');
    let mut all = vec![];
    if let Some(d) = env.get("WAYLAND_DISPLAY").filter(plain) {
        all.extend([runtime().join(d), runtime().join(format!("{d}.lock"))]);
    }
    if let Some(n) = env.get("DISPLAY").and_then(|d| d.strip_prefix(':')?.split('.').next()?.parse::<u32>().ok()) {
        // Hyprland has two.
        all.extend([format!("/tmp/.X11-unix/X{n}"), format!("/tmp/.X11-unix/X{n}_")].map(Into::into));
        all.push(format!("/tmp/.X{n}-lock").into());
    }
    all.extend(env.get("NIRI_SOCKET").map(std::path::PathBuf::from));
    if let Some(d) = env.get("HYPRLAND_INSTANCE_SIGNATURE").filter(plain) {
        let d = runtime().join("hypr").join(d);
        all.extend([".socket.sock", ".socket2.sock", "hyprland.lock"].map(|f| d.join(f)));
    }
    all
}
/// Makes sure that a desktop which was asked to end does so, without holding up the crossing. One that was `cut`
/// was not asked, so nobody is told that it did not end by itself.
pub(super) fn see_out(old: Arc<Old>, cut: bool, tell: Sender<Event>) {
    thread::spawn(move || {
        let began = Instant::now();
        for (step, ms) in OUT_OF_SIGHT.into_iter().enumerate() {
            while old.runs() && began.elapsed() < patience(ms) {
                thread::sleep(Duration::from_millis(5));
            }
            if !old.runs() {
                break;
            }
            if step == 0 {
                if !old.gone.load(SeqCst) {
                    kill(old.pid, libc::SIGTERM);
                }
                continue;
            }
            old.kill();
            if step == 1 && !cut {
                let _ = tell.send(Event::Hung(old.wm));
            }
        }
        log(&if old.runs() {
            format!("{} would not end, and is left without the card", old.wm.name())
        } else {
            format!("{} ended after {} ms", old.wm.name(), began.elapsed().as_millis())
        });
    });
}

/// Kills it at once. Minato's guard goes first, or it would start another compositor. The one it
/// has started is its child, and would keep the screen.
pub(super) fn kill_all(pid: i32) {
    if pid <= 1 {
        return;
    }
    let name = |p: i32| fs::read_to_string(format!("/proc/{p}/comm")).ok();
    let same: Vec<i32> =
        resume::children(pid).into_iter().filter(|c| name(*c).is_some() && name(*c) == name(pid)).collect();
    kill(pid, libc::SIGKILL);
    same.iter().for_each(|c| kill(*c, libc::SIGKILL));
    let until = Instant::now() + Duration::from_millis(500);
    while same.iter().any(|c| resume::runs(*c)) && Instant::now() < until {
        thread::sleep(Duration::from_millis(5));
    }
}
/// The last line a desktop wrote before it ended, without its colours.
pub(super) fn last_words(wm: Wm) -> String {
    let log = fs::File::open(state().join(format!("watari/{}.log", wm.name())))
        .and_then(|f| the_end(f, 8192))
        .unwrap_or_default();
    plain(last_line(&String::from_utf8_lossy(&log)))
}
/// The last `most` bytes. A log may be long: a desktop can have written to it for days.
fn the_end(mut file: impl Read + io::Seek, most: u64) -> io::Result<Vec<u8>> {
    let long = file.seek(io::SeekFrom::End(0))?;
    file.seek(io::SeekFrom::Start(long.saturating_sub(most)))?;
    let mut all = vec![];
    // It may still be written to.
    file.take(most).read_to_end(&mut all)?;
    Ok(all)
}
/// Minato's guard writes last, and only the exit status. The reason is in the line before that.
fn last_line(text: &str) -> &str {
    text.lines().rev().find(|l| !l.trim().is_empty() && !l.starts_with("minato: ends: exit status")).unwrap_or("")
}
fn plain(line: &str) -> String {
    let mut parts = line.split('\x1b');
    let first = parts.next().unwrap_or("").to_string();
    let rest = parts.map(|p| p.split_once('m').map_or(p, |(_, rest)| rest));
    std::iter::once(first).chain(rest.map(String::from)).collect::<String>().trim().chars().take(160).collect()
}

/// Waits until the desktop is ready: it says what is on it, and has a screen. One that did not get
/// the graphics card runs without a screen, and the picture would stay up for ever.
pub(super) fn stands(wm: Wm, env: &Env, given_up: &AtomicBool) -> Result<(), String> {
    let mut end = Instant::now() + timeline::STAND.patience();
    loop {
        let why = match wm.desk(env) {
            Ok(desk) if desk["screens"].as_array().is_some_and(|s| !s.is_empty()) => return Ok(()),
            // No screen is plugged in.
            Ok(_) if !hold::plugged_in() => return Ok(()),
            Ok(_) => "it has no screen".to_string(),
            Err(e) => format!("it does not say what is on it ({e})"),
        };
        if !hold::in_front() {
            end = Instant::now() + timeline::STAND.patience();
        }
        if Instant::now() > end || given_up.load(SeqCst) {
            return Err(why);
        }
        thread::sleep(Duration::from_millis(5));
    }
}
/// Where `watari seat` has the card the old one ends out of sight: after how many ms it gets SIGTERM,
/// is killed, and is killed again.
pub(super) const OUT_OF_SIGHT: [u64; 3] = [500, 1000, 3000];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_end_of_a_log_is_read() {
        /// Counts what is read of it.
        struct Log(io::Cursor<Vec<u8>>, u64);
        impl Read for Log {
            fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
                let n = self.0.read(to)?;
                self.1 += n as u64;
                Ok(n)
            }
        }
        impl io::Seek for Log {
            fn seek(&mut self, to: io::SeekFrom) -> io::Result<u64> {
                self.0.seek(to)
            }
        }
        let read = |text: &[u8]| {
            let mut log = Log(io::Cursor::new(text.to_vec()), 0);
            (the_end(&mut log, 10).unwrap(), log.1)
        };
        assert_eq!(read(&[&[b'x'; 100_000][..], b"no card\n"].concat()), (b"xxno card\n".to_vec(), 10));
        assert_eq!(read(b"short\n"), (b"short\n".to_vec(), 6));
        assert_eq!(read(b""), (vec![], 0));
    }
    #[test]
    fn a_desktop_leaves_no_name_behind() {
        let env = |all: &[(&str, &str)]| all.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<Env>();
        let said = |all: &[(&str, &str)]| -> Vec<String> {
            names(&env(all)).iter().map(|p| p.strip_prefix(runtime()).unwrap_or(p).display().to_string()).collect()
        };
        assert_eq!(
            said(&[("WAYLAND_DISPLAY", "wayland-1"), ("DISPLAY", ":0.0"), ("NIRI_SOCKET", "/run/niri.sock")]),
            [
                "wayland-1",
                "wayland-1.lock",
                "/tmp/.X11-unix/X0",
                "/tmp/.X11-unix/X0_",
                "/tmp/.X0-lock",
                "/run/niri.sock"
            ]
        );
        // Nothing of another machine's display, and nothing outside the folder.
        assert!(
            said(&[("WAYLAND_DISPLAY", "../x"), ("DISPLAY", "host:0"), ("HYPRLAND_INSTANCE_SIGNATURE", "")]).is_empty()
        );
    }
    #[test]
    fn the_last_words_are_plain() {
        assert_eq!(plain("\u{1b}[31mERROR\u{1b}[0m no card"), "ERROR no card");
        assert_eq!(plain("  nothing  "), "nothing");
        assert_eq!(
            last_line("minato: ends: no card\nminato: ends: exit status: 1, after 0 s\n\n"),
            "minato: ends: no card"
        );
        assert_eq!(
            last_line("minato: ends: signal: 6 (SIGABRT), after 0 s\n"),
            "minato: ends: signal: 6 (SIGABRT), after 0 s"
        );
        assert_eq!(plain(&"x".repeat(900)).len(), 160);
    }
}
