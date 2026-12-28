//! What runs next to a desktop and is started again when it ends: the island, the
//! clipboard, the idle lock. Each desktop has its own `watari parts`, which ends with it.

use crate::bridge;
use crate::util::*;
use crate::wm::*;
use serde_json::json;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use std::{fs, io, thread};

enum Event {
    Ended(String, Option<i32>),
    DesktopGone,
    /// Something was left out or brought back (without.rs).
    Choice,
}

/// Where the screens go: your own file if there is one, else ours, which names no screen.
fn kanshi(own: &Path) -> String {
    if own.is_file() { format!("exec kanshi --config {}", word(own)) } else { "exec kanshi".into() }
}

fn word(path: &Path) -> String {
    for_shell(&path.display().to_string())
}

fn table(wm: Wm, live: bool) -> Vec<(String, String)> {
    let me = word(&this_program());
    let mut t: Vec<(&str, String)> = vec![];
    if wm == Xmonad {
        // First, since everything waits for it to put windows on the screen.
        t.push(("xmonad", "exec xmonad".into()));
        // xmonad also asks for the island, finds it running and leaves it alone.
        // Started at the same time as xmonad, the island is there that much sooner.
        if !live {
            t.push(("island", "exec \"$HOME/scripts/shell.sh\"".into()));
        }
    } else {
        t.push(("bridge", format!("exec {me} bridge")));
        // So that it gives freed memory back at rest as well (scripts/shell.sh).
        t.push((
            "island",
            "exec env MALLOC_CONF=background_thread:true,dirty_decay_ms:3000,muzzy_decay_ms:0 qs -c island --no-color"
                .into(),
        ));
    }
    // A nested compositor has its own selection, so it needs these too. Screens and
    // idle belong to the outer session only.
    // The window in front says who copied, so "in front" comes first.
    t.push(("in front", format!("exec {me} clipboard follow")));
    t.push(("copied text", format!("exec wl-paste --no-newline --type text --watch {me} remember")));
    t.push(("copied pictures", format!("exec wl-paste --no-newline --type image --watch {me} remember")));
    if !live {
        t.push(("screens", kanshi(&config().join("kanshi/own"))));
        t.push(("scratchpad", "exec utakata stay".into()));
        t.push(("idle", "exec \"$HOME/scripts/idle.sh\"".into()));
    }
    t.retain(|(name, _)| !crate::without::stops(name));
    let mut t: Vec<(String, String)> = t.into_iter().map(|(n, c)| (n.to_string(), c)).collect();
    let own = fs::read_to_string(config().join("watari/parts")).unwrap_or_default();
    if live {
        // A disabled clipboard watcher stays disabled in a guest too.
        for line in own.lines() {
            if let Some((name, _)) = line.split_once('=')
                && matches!(name.trim(), "copied text" | "copied pictures")
            {
                add_own(&mut t, line);
            }
        }
    } else {
        add_own(&mut t, &own);
    }
    t.retain(|(_, c)| program(c, &home()).is_none_or(|p| found(&p)));
    t
}
/// Your own parts that cannot run because their program is missing: the part, and the program.
pub fn lost() -> Vec<(String, String)> {
    let mut t = vec![];
    add_own(&mut t, &fs::read_to_string(config().join("watari/parts")).unwrap_or_default());
    t.into_iter().filter_map(|(n, c)| program(&c, &home()).filter(|p| !found(p)).map(|p| (n, p))).collect()
}
/// The program a command starts, as the shell would find it. None where only the shell knows.
fn program(command: &str, home: &Path) -> Option<String> {
    let mut rest = command.strip_prefix("exec ")?.trim_start();
    loop {
        let (mut word, mut quoted, mut end) = (String::new(), None, rest.len());
        for (at, c) in rest.char_indices() {
            match (c, quoted) {
                (c, Some(q)) if c == q => quoted = None,
                ('"' | '\'', None) => quoted = Some(c),
                (c, None) if c.is_whitespace() => {
                    end = at;
                    break;
                }
                _ => word.push(c),
            }
        }
        // Skip "env" and "A=b" in front of the program.
        if word == "env" || assigns(&word) {
            rest = rest[end..].trim_start();
            continue;
        }
        let whole = home.display().to_string();
        let word = word.replace("${HOME}", &whole).replace("$HOME", &whole);
        let word = word.strip_prefix("~/").map_or(word.clone(), |r| format!("{whole}/{r}"));
        return (!word.is_empty() && !word.contains(['$', '\\'])).then_some(word);
    }
}
fn assigns(word: &str) -> bool {
    word.split_once('=').is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
}
/// Lines of "name = command". An empty command removes the part.
fn add_own(t: &mut Vec<(String, String)>, text: &str) {
    for line in text.lines().map(str::trim).filter(|l| !l.starts_with('#')) {
        let Some((name, command)) = line.split_once('=') else { continue };
        let (name, command) = (name.trim().to_string(), command.trim());
        t.retain(|(n, _)| *n != name);
        if !command.is_empty() {
            let command = command.trim_start_matches("exec ").trim_start();
            // A single program replaces the shell. With more than one, or something to do first,
            // the shell has to stay.
            let several = command.contains([';', '&', '|', '(', '`']) || command.starts_with("cd ");
            let env = if assigns(command.split_whitespace().next().unwrap_or("")) { "env " } else { "" };
            t.push((name, if several { command.to_string() } else { format!("exec {env}{command}") }));
        }
    }
}

/// How long to wait before the nth start in a row that did not last.
fn pause(quick: u32) -> Duration {
    Duration::from_millis(match quick {
        0 | 1 => 0,
        2 | 3 => 300,
        4..=6 => 2000,
        _ => 30000,
    })
}

fn start(name: &str, command: &str, wait: Duration, display: &str, tell: &mpsc::Sender<Event>) -> Option<i32> {
    if name == "island" {
        crate::yutori::starts(display);
    }
    let log = log_of(name);
    let _ = fs::create_dir_all(state());
    // xmonad's log is continued, so that earlier crashes stay in it, but only up to 1 MiB.
    let on = name == "xmonad" && fs::metadata(&log).is_ok_and(|m| m.len() < 1 << 20);
    // A full or read-only disk must not keep anybody from the desktop: then nothing is logged.
    let out = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log)
        .and_then(|f| if on { Ok(f) } else { f.set_len(0).map(|()| f) })
        .or_else(|_| fs::OpenOptions::new().write(true).open("/dev/null"))
        .ok()?;
    let line = if wait.is_zero() { command.to_string() } else { format!("sleep {}; {command}", wait.as_secs_f32()) };
    let mut c = Command::new("/bin/sh");
    c.args(["-c", &line]).stdin(Stdio::null()).stdout(out.try_clone().ok()?).stderr(out).process_group(0);
    // They must end with us, however that happens: the Watari that takes our place starts all
    // of them again, and a second xmonad beside the first would end at once, again and again.
    crate::record::tied(&mut c, libc::SIGTERM);
    let (name, tell) = (name.to_string(), tell.clone());
    let mut child = match c.spawn() {
        Ok(child) => child,
        // No room for one more process just now: treat it as if it had ended at once.
        Err(e) => {
            crate::session::log(&format!("{name} does not start: {e}"));
            thread::spawn(move || {
                thread::sleep(Duration::from_secs(2));
                let _ = tell.send(Event::Ended(name, None));
            });
            return Some(0);
        }
    };
    let pid = child.id() as i32;
    thread::spawn(move || {
        let code = child.wait().ok().and_then(|s| s.code());
        let _ = tell.send(Event::Ended(name, code));
    });
    Some(pid)
}

/// Give systemd and the session's bus this desktop's variables, for the programs they start, and
/// remove the last desktop's: a program that finds niri's socket under Hyprland asks a niri that is gone.
fn declared(env: &Env) {
    let names: Vec<&str> = env
        .keys()
        .map(String::as_str)
        .chain(["XDG_SESSION_TYPE", "XCURSOR_THEME", "XCURSOR_SIZE", "XCURSOR_PATH"])
        .collect();
    let gone = not_here(env);
    // The bus cannot forget a variable, only set it to nothing.
    let empty: Vec<String> = gone.iter().map(|n| format!("{n}=")).collect();
    let empty = empty.iter().map(String::as_str);
    thread::scope(|s| {
        s.spawn(|| {
            quietly(
                "systemctl",
                &["--user", "import-environment"].into_iter().chain(names.iter().copied()).collect::<Vec<_>>(),
            )
        });
        s.spawn(|| {
            quietly(
                "dbus-update-activation-environment",
                &["--systemd"].into_iter().chain(names.iter().copied()).chain(empty).collect::<Vec<_>>(),
            )
        });
    });
    if !gone.is_empty() {
        quietly("systemctl", &["--user", "unset-environment"].into_iter().chain(gone).collect::<Vec<_>>());
    }
}
fn not_here(env: &Env) -> Vec<&'static str> {
    ENV.into_iter().filter(|n| !env.contains_key(*n)).collect()
}
/// The log of a part.
fn log_of(name: &str) -> std::path::PathBuf {
    state().join(format!("{}.log", name.replace([' ', '/'], "-")))
}

/// How often the logs and the last picture are looked at, and how long a log may become.
const LOOK: Duration = Duration::from_secs(600);
const LONGEST: u64 = 4 << 20;

/// Those of the parts, by name, and of the desktops. Other programs have logs in the same folder: theirs stay as they are.
fn logs<'a>(parts: impl Iterator<Item = &'a str>) -> Vec<std::path::PathBuf> {
    // On xmonad the island may be started by xmonad alone.
    let mut all: Vec<_> = parts.chain(["island"]).map(log_of).collect();
    all.extend(fs::read_dir(state().join("watari")).into_iter().flatten().flatten().map(|e| e.path()));
    all.retain(|p| p.extension().is_some_and(|e| e == "log"));
    all.sort();
    all.dedup();
    all
}
/// A log that has become too long goes on empty, and its last part lies beside it, as `.log.1`. Whoever
/// writes into it has it open to append, and goes on at its new end.
fn shorten(log: &Path, longest: u64) -> io::Result<()> {
    use std::io::{Seek, SeekFrom};
    let mut f = fs::OpenOptions::new().read(true).write(true).open(log)?;
    let long = f.metadata()?.len();
    if long <= longest {
        return Ok(());
    }
    let mut last = vec![];
    f.seek(SeekFrom::Start(long - longest / 4))?;
    (&mut f).take(longest / 4).read_to_end(&mut last)?;
    // On a full disk this fails, and the log becomes shorter all the same.
    let kept = fs::write(log.with_extension("log.1"), last);
    f.set_len(0)?;
    kept
}

/// One set of parts for each desktop: the lock is freed when we end. None if this desktop has one already.
///
/// The last desktop may have had the same socket name, and its parts may still be ending. If they
/// hang, nobody else would end them, and no desktop with that name could start any more: Watari would
/// give up on one after the other, with the last picture on the screen all the while.
fn turn(file: &Path, desktop: i32) -> io::Result<Option<fs::File>> {
    use std::io::{Seek, SeekFrom};
    fs::create_dir_all(own())?;
    let mut lock = fs::OpenOptions::new().create(true).truncate(false).read(true).write(true).open(file)?;
    let (began, mut ended) = (Instant::now(), false);
    while unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        // The process that has the lock, and the desktop it belongs to.
        let mut said = String::new();
        lock.seek(SeekFrom::Start(0))?;
        lock.read_to_string(&mut said)?;
        let (who, theirs) = said
            .trim()
            .split_once(' ')
            .and_then(|(a, b)| Some((a.parse::<i32>().ok()?, b.parse::<i32>().ok()?)))
            .unwrap_or((0, 0));
        if began.elapsed() > Duration::from_secs(2) {
            return if theirs == desktop {
                Ok(None)
            } else {
                Err(io::Error::other("the parts of the last desktop are still running"))
            };
        }
        let parts =
            || fs::read(format!("/proc/{who}/cmdline")).is_ok_and(|c| c.split(|b| *b == 0).any(|w| w == b"parts"));
        if !ended && theirs != desktop && began.elapsed() > Duration::from_millis(500) && who > 1 && parts() {
            crate::session::log("the parts of the last desktop hang, so they are killed");
            crate::resume::children(who).into_iter().for_each(|c| kill_group(c, libc::SIGKILL));
            kill(who, libc::SIGKILL);
            ended = true;
        }
        thread::sleep(Duration::from_millis(5));
    }
    lock.set_len(0)?;
    lock.seek(SeekFrom::Start(0))?;
    write!(lock, "{} {desktop}", std::process::id())?;
    Ok(Some(lock))
}

pub fn run() -> io::Result<()> {
    let (wm, env) = bridge::here().ok_or_else(|| io::Error::other("no desktop is running here"))?;
    let live = var("WATARI_LIVE").is_some();
    let display = env.get("WAYLAND_DISPLAY").ok_or_else(|| io::Error::other("WAYLAND_DISPLAY is not set"))?;
    // A connection that only serves to notice when the desktop ends.
    let door = runtime().join(display);
    let mut line = UnixStream::connect(&door)?;
    let desktop = peer(&line);
    let Some(_lock) = turn(&own().join(format!("parts-{}", display.replace('/', "_"))), desktop)? else {
        return Ok(());
    };
    let (tell, told) = mpsc::channel();
    let gone = tell.clone();
    thread::spawn(move || {
        let mut part = [0u8; 512];
        while matches!(line.read(&mut part), Ok(n) if n > 0) {}
        let _ = gone.send(Event::DesktopGone);
    });

    if !live {
        // Services and portals started from now on find this session.
        let env = env.clone();
        thread::spawn(move || declared(&env));
    }

    if !live {
        // Before anything is drawn, so that nothing is seen changing size.
        crate::screens::apply(wm, &env)
            .unwrap_or_else(|e| crate::session::log(&format!("the scale of the screens: {e}")));
    }
    crate::theme::begun();
    if !live {
        // In the background: nothing waits for the settings to be written.
        thread::spawn(|| crate::theme::again().unwrap_or_else(|e| crate::session::log(&e.to_string())));
    }

    if !live {
        // The picture of the last desktop is only for the start of this one.
        let last = own().join("last.ppm");
        if let Some(then) = crate::still::fresh() {
            unsafe { std::env::set_var("WATARI_LAST", &last) };
            thread::spawn(move || {
                thread::sleep(patience(8000));
                if fs::metadata(&last).and_then(|m| m.modified()).is_ok_and(|now| now == then) {
                    crate::still::forget();
                }
            });
        }
    }

    // On a desktop that Watari did not start nobody else keeps the lists of the island's files right.
    if !live && UnixStream::connect(own().join("watari.sock")).is_err() {
        crate::compiled::begin();
    }

    let mut table = table(wm, live);
    for odd in crate::without::odd() {
        crate::session::log(&odd);
    }
    let choice = tell.clone();
    crate::without::watch(move || drop(choice.send(Event::Choice)));
    for (name, program) in lost() {
        crate::session::log(&format!("the part \"{name}\" is left out: {program} is not installed"));
    }
    let mut running: HashMap<String, (i32, Instant, u32)> = HashMap::new();
    for (name, command) in &table {
        if let Some(pid) = start(name, command, Duration::ZERO, display, &tell) {
            running.insert(name.clone(), (pid, Instant::now(), 1));
        }
    }
    if let Some(why) = var("WATARI_OWN_WRONG").filter(|_| wm == Niri) {
        crate::session::say(
            &env,
            "niri started without your own.kdl",
            &format!("{why}. Correct it and start niri again."),
        );
    }
    // Tell the session how to reach this desktop, and that we are running.
    if !live {
        let word = format!("parts {}\n", json!({"desk": wm.name(), "pid": desktop, "env": env}));
        thread::spawn(move || {
            let mut wait = 250;
            loop {
                if let Ok(mut s) = UnixStream::connect(own().join("watari.sock"))
                    && s.write_all(word.as_bytes()).is_ok()
                {
                    wait = 250;
                    // Until the session ends. If it crashed, the next one has to hear it as well.
                    let _ = s.read(&mut [0]);
                }
                thread::sleep(Duration::from_millis(wait));
                wait = (wait * 2).min(30_000);
            }
        });
    }

    let end = |running: &HashMap<String, (i32, Instant, u32)>| {
        for (pid, ..) in running.values() {
            kill_group(*pid, libc::SIGTERM);
        }
    };
    let mut looked = Instant::now();
    loop {
        // Now and then somebody looks at what is left lying: within one login nothing else would.
        if looked.elapsed() >= LOOK {
            looked = Instant::now();
            logs(table.iter().map(|(n, _)| n.as_str())).iter().for_each(|log| drop(shorten(log, LONGEST)));
            if !live {
                crate::still::forget_old();
            }
        }
        let event = match told.recv_timeout(LOOK) {
            Ok(event) => event,
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(_) => break,
        };
        if let Event::Choice = event {
            let now = self::table(wm, live);
            for (name, _) in table.iter().filter(|(n, _)| !now.iter().any(|(m, _)| m == n)) {
                if let Some((pid, ..)) = running.remove(name) {
                    kill_group(pid, libc::SIGTERM);
                }
            }
            for (name, command) in now.iter().filter(|(n, _)| !table.iter().any(|(m, _)| m == n)) {
                if let Some(pid) = start(name, command, Duration::ZERO, display, &tell) {
                    running.insert(name.clone(), (pid, Instant::now(), 1));
                }
            }
            table = now;
            continue;
        }
        let Event::Ended(name, code) = event else { break };
        // It was left out and brought back at once, and this is the end of the one before.
        if running.get(&name).is_some_and(|(pid, ..)| *pid > 1 && unsafe { libc::kill(*pid, 0) } == 0) {
            continue;
        }
        let Some((_, since, quick)) = running.remove(&name) else { continue };
        // It ended because the desktop did; that news comes next.
        if UnixStream::connect(&door).is_err() {
            break;
        }
        // xmonad exits with 0 when it is told to, and the session ends with it. Any
        // other end is a crash: Minato has the windows, and they stay.
        if name == "xmonad" && code == Some(0) {
            end(&running);
            kill(desktop, libc::SIGTERM);
            return Ok(());
        }
        // It cannot start at all: open a terminal to fix it from.
        if name == "xmonad" && quick == 5 {
            let _ = let_go(mute(Command::new("ghostty").args([
                "--gtk-single-instance=false",
                "--title=xmonad keeps stopping",
                "-e",
                "sh",
                "-c",
                &format!("tail -n 40 {}; exec \"${{SHELL:-sh}}\"", word(&log_of("xmonad"))),
            ])));
        }
        let quick = if since.elapsed() < Duration::from_secs(10) + pause(quick) { quick + 1 } else { 1 };
        if let Some((_, command)) = table.iter().find(|(n, _)| *n == name) {
            let first = since.elapsed() >= Duration::from_secs(10);
            let wait = if first { Duration::ZERO } else { pause(quick - 1) };
            if let Some(pid) = start(&name, command, wait, display, &tell) {
                running.insert(name, (pid, Instant::now(), quick));
            }
        }
    }
    end(&running);
    // The next desktop waits for this, and there is nothing left to show.
    let patience = Instant::now() + Duration::from_millis(80);
    while Instant::now() < patience && running.values().any(|(pid, ..)| *pid > 1 && unsafe { libc::kill(-pid, 0) } == 0)
    {
        thread::sleep(Duration::from_millis(5));
    }
    for (pid, ..) in running.values() {
        kill_group(*pid, libc::SIGKILL);
    }
    Ok(())
}

pub fn peer(s: &UnixStream) -> i32 {
    let mut c = libc::ucred { pid: 0, uid: 0, gid: 0 };
    let mut n = size_of::<libc::ucred>() as libc::socklen_t;
    unsafe { libc::getsockopt(s.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PEERCRED, &mut c as *mut _ as *mut _, &mut n) };
    c.pid
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn own_parts() {
        let mut t = vec![("idle".to_string(), "exec a".to_string()), ("screens".into(), "exec b".into())];
        add_own(&mut t, "# no\nidle =\nscreens = other --x=1\nnew = exec c\nnonsense");
        assert_eq!(t, vec![("screens".to_string(), "exec other --x=1".to_string()), ("new".into(), "exec c".into())]);
    }
    #[test]
    fn what_one_writes_is_run_as_it_is_meant() {
        let made = |line: &str| {
            let mut t = vec![];
            add_own(&mut t, line);
            t.pop().unwrap().1
        };
        assert_eq!(made("x = nm-applet --indicator"), "exec nm-applet --indicator");
        assert_eq!(made("x = GDK_SCALE=2 nm-applet"), "exec env GDK_SCALE=2 nm-applet");
        assert_eq!(
            made("x = sleep 5 && nm-applet"),
            "sleep 5 && nm-applet",
            "with exec only the first of two would run"
        );
        let of = |c: &str| program(c, Path::new("/home/a b"));
        assert_eq!(of("exec \"$HOME/scripts/idle.sh\"").as_deref(), Some("/home/a b/scripts/idle.sh"));
        assert_eq!(of("exec ~/bin/mine --x").as_deref(), Some("/home/a b/bin/mine"));
        assert_eq!(of("exec '/opt/my program/run' x").as_deref(), Some("/opt/my program/run"));
        assert_eq!(of("exec env A=b C='d e' nowhere x").as_deref(), Some("nowhere"));
        assert_eq!((of("exec $EDITOR"), of("cd /x && nowhere")), (None, None), "only the shell knows");
    }
    #[test]
    fn your_own_screens_go_before_ours() {
        assert_eq!(kanshi(Path::new("/nowhere/kanshi/own")), "exec kanshi");
        let own = std::env::temp_dir().join(format!("watari-kanshi-{}", std::process::id()));
        fs::write(&own, "").unwrap();
        assert_eq!(kanshi(&own), format!("exec kanshi --config {}", own.display()));
        fs::remove_file(own).unwrap();
    }
    #[test]
    fn what_the_desktop_before_left_goes() {
        let env = Env::from(
            [("WAYLAND_DISPLAY", "wayland-1"), ("NIRI_SOCKET", "/run/x"), ("XDG_CURRENT_DESKTOP", "niri")]
                .map(|(n, v)| (n.into(), v.into())),
        );
        assert_eq!(not_here(&env), ["DISPLAY", "HYPRLAND_INSTANCE_SIGNATURE"]);
    }
    #[test]
    fn waits_longer_each_time() {
        assert!((1..12).map(pause).is_sorted());
    }
    #[test]
    fn only_our_own_logs_become_shorter() {
        let all = logs(["copied text", "island"].into_iter());
        let here: Vec<_> = all.iter().filter(|p| p.parent() == Some(&state())).cloned().collect();
        assert_eq!(here, [state().join("copied-text.log"), state().join("island.log")]);
    }
    #[test]
    fn a_long_log_goes_on_empty() {
        let log = std::env::temp_dir().join(format!("watari-long-{}.log", std::process::id()));
        let mut writes = fs::OpenOptions::new().create(true).append(true).open(&log).unwrap();
        writes.write_all(&[b'a'; 900]).unwrap();
        shorten(&log, 1000).unwrap();
        assert_eq!(fs::metadata(&log).unwrap().len(), 900);
        writes.write_all(&[b'b'; 200]).unwrap();
        shorten(&log, 1000).unwrap();
        writes.write_all(b"next").unwrap();
        assert_eq!(fs::read(&log).unwrap(), b"next");
        let kept = log.with_extension("log.1");
        assert_eq!(fs::read(&kept).unwrap(), [[b'a'; 50].as_slice(), &[b'b'; 200]].concat());
        fs::remove_file(log).unwrap();
        fs::remove_file(kept).unwrap();
    }
}
