//! What every part of Watari uses: where files are, writing them atomically,
//! asking over a socket, starting and ending programs.

use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};
use std::{env, fs, io, process, thread};

pub fn var(name: &str) -> Option<String> {
    env::var(name).ok().filter(|v| !v.is_empty())
}
pub fn home() -> PathBuf {
    var("HOME").unwrap_or_else(|| "/".into()).into()
}
pub fn runtime() -> PathBuf {
    var("XDG_RUNTIME_DIR").unwrap_or_else(|| format!("/run/user/{}", unsafe { libc::getuid() })).into()
}
pub fn own() -> PathBuf {
    runtime().join("watari")
}
pub fn cache() -> PathBuf {
    var("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".cache"))
}
pub fn config() -> PathBuf {
    var("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".config"))
}
pub fn data() -> PathBuf {
    var("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".local/share"))
}
pub fn state() -> PathBuf {
    var("XDG_STATE_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".local/state"))
}
/// What the island remembers; null if there is no such file.
pub fn kept() -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(state().join("island.json")).unwrap_or_default()).unwrap_or_default()
}
/// An error about a file, with its name, and in plain words where the user can do something about it.
pub fn about(path: &Path, e: &io::Error) -> String {
    match e.kind() {
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => format!("{}: the disk is full", path.display()),
        io::ErrorKind::ReadOnlyFilesystem => format!("{}: this disk can only be read, not written to", path.display()),
        _ => format!("{}: {e}", path.display()),
    }
}
/// Deletes what a Watari that was killed between writing and renaming left in this folder. Looked for once in each
/// folder by each process. The minute is for a folder that another machine writes to as well.
fn sweep(dir: &Path) {
    static SEEN: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(vec![]);
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if seen.iter().any(|d| d == dir) {
        return;
    }
    seen.push(dir.into());
    drop(seen);
    left_in(dir, std::time::Duration::from_secs(60));
}
fn left_in(dir: &Path, age: std::time::Duration) {
    for e in fs::read_dir(if dir.as_os_str().is_empty() { Path::new(".") } else { dir }).into_iter().flatten().flatten()
    {
        let name = e.file_name();
        let Some((pid, n)) = name.to_str().and_then(|n| n.strip_prefix(".watari-")?.split_once('-')) else { continue };
        let ours = pid.parse::<u32>().is_ok() && n.parse::<u64>().is_ok();
        let old = |m: fs::Metadata| m.is_file() && m.modified().is_ok_and(|t| t.elapsed().is_ok_and(|a| a >= age));
        if ours && !Path::new("/proc").join(pid).exists() && e.metadata().is_ok_and(old) {
            let _ = fs::remove_file(e.path());
        }
    }
}
/// Writes atomically, so that nobody reads half a file. A link, say into a folder of dotfiles,
/// stays a link: the file it leads to is written. The error names the file.
pub fn write(path: &Path, text: &str) -> io::Result<()> {
    put(path, text, None).map_err(|e| io::Error::new(e.kind(), about(path, &e)))
}
/// The same, with `when` as the file's modification time.
pub fn put(path: &Path, text: &str, when: Option<std::time::SystemTime>) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let path = &if path.is_symlink() { fs::canonicalize(path).unwrap_or(path.into()) } else { path.into() };
    sweep(path.parent().unwrap_or(Path::new("")));
    use std::os::unix::fs::OpenOptionsExt;
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let (new, mut to) = loop {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let new = path.with_file_name(format!(".watari-{}-{n}", process::id()));
        if &new == path {
            continue;
        }
        match fs::File::options().create_new(true).write(true).mode(0o600).open(&new) {
            Ok(f) => break (new, f),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    };
    let made = (|| {
        to.write_all(text.as_bytes())?;
        // It keeps its permissions.
        if let Ok(old) = fs::metadata(path) {
            to.set_permissions(old.permissions())?;
        }
        when.map_or(Ok(()), |w| to.set_modified(w))?;
        to.sync_all()
    })();
    // Nothing stays behind on a full disk.
    made.and_then(|()| fs::rename(&new, path)).inspect_err(|_| drop(fs::remove_file(&new)))
}
#[test]
fn what_a_killed_writer_left_goes_with_the_next_one() {
    let d = std::env::temp_dir().join(format!("watari-left-{}", process::id()));
    fs::create_dir_all(d.join(".watari-4194999-9")).unwrap();
    let mine = format!(".watari-{}-77", process::id());
    // No process has a number that high.
    for name in [".watari-4194999-0", &mine, ".watari-notes", ".watari-doctor-4194999"] {
        fs::write(d.join(name), "half").unwrap();
    }
    left_in(&d, std::time::Duration::from_secs(60));
    assert!(d.join(".watari-4194999-0").exists(), "perhaps another machine is writing it");
    left_in(&d, std::time::Duration::ZERO);
    assert!(!d.join(".watari-4194999-0").exists());
    assert_eq!(fs::read_dir(&d).unwrap().count(), 4, "that of a process that runs, folders and other names stay");
    fs::remove_dir_all(d).unwrap();
}
/// A lock held by one Watari at a time; the next one waits. Do not take it twice in one
/// process: it would wait for itself.
pub struct Alone(#[allow(dead_code)] fs::File);
pub fn alone(what: &str) -> Result<Alone, String> {
    use std::os::fd::AsRawFd;
    let path = state().join("xw").join(what);
    let open = || {
        fs::create_dir_all(path.parent().unwrap())?;
        fs::OpenOptions::new().create(true).truncate(false).write(true).open(&path)
    };
    let file = open().map_err(|e| about(&path, &e))?;
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } != 0 {
        return Err(format!("{}: {}", path.display(), io::Error::last_os_error()));
    }
    Ok(Alone(file))
}
pub fn found(program: &str) -> bool {
    let runs = |p: &Path| {
        use std::os::unix::fs::PermissionsExt;
        fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    };
    if program.contains('/') {
        return runs(Path::new(program));
    }
    env::split_paths(&env::var_os("PATH").unwrap_or_default()).any(|d| runs(&d.join(program)))
}
/// Where this program lies, to start it once more. An update may have put a new file there meanwhile;
/// the kernel then calls the old one "/usr/local/bin/watari (deleted)", and the new one is meant.
pub fn this_program() -> PathBuf {
    env::current_exe().map_or_else(|_| "watari".into(), in_its_place)
}
fn in_its_place(exe: PathBuf) -> PathBuf {
    exe.to_str().and_then(|p| p.strip_suffix(" (deleted)")).map(PathBuf::from).unwrap_or(exe)
}
pub fn now_ms() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)
}
/// How long to wait for other programs. WATARI_SLOW multiplies all of these times, for checks
/// on a machine without a graphics card.
pub fn patience(ms: u64) -> Duration {
    Duration::from_millis(ms)
        .mul_f64(var("WATARI_SLOW").and_then(|v| v.parse().ok()).filter(|k| (1.0..=60.0).contains(k)).unwrap_or(1.0))
}
/// Runs it in a thread. The result can be fetched later, with a timeout: what hangs in the
/// kernel or in another program is then left behind in its thread.
pub fn beside<T: Send + 'static>(what: impl FnOnce() -> T + Send + 'static) -> mpsc::Receiver<T> {
    let (tell, told) = mpsc::channel();
    thread::spawn(move || drop(tell.send(what())));
    told
}
/// Waits for a program to end, and kills it after `patience`.
fn ended(mut child: Child, patience: Duration) -> io::Result<ExitStatus> {
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    let end = Instant::now() + patience;
    // The kernel wakes us when it ends, so there is no polling and no delay.
    let process = match unsafe { libc::syscall(libc::SYS_pidfd_open, child.id(), 0) } as i32 {
        fd if fd >= 0 => unsafe { OwnedFd::from_raw_fd(fd) },
        _ => return Err(io::Error::last_os_error()),
    };
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            let _ = child.kill();
            // One that is stuck in the kernel does not end even then.
            thread::spawn(move || child.wait());
            return Err(io::Error::new(io::ErrorKind::TimedOut, format!("no answer in {} s", patience.as_secs_f32())));
        }
        let mut one = libc::pollfd { fd: process.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        unsafe { libc::poll(&mut one, 1, left.as_millis().clamp(1, i32::MAX as u128) as i32) };
    }
}
/// Reads a pipe in a thread. A descendant can keep the pipe open after the child
/// is gone, so the end is waited for only briefly.
fn hear(from: Option<impl Read + AsRawFd + Send + 'static>, limit: usize) -> impl FnOnce() -> io::Result<Vec<u8>> {
    let all = Arc::new(Mutex::new(Vec::new()));
    let to = all.clone();
    let done = beside(move || {
        let (mut from, mut part) = (from?, [0u8; 8192]);
        let mut fd = libc::pollfd { fd: from.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        while Arc::strong_count(&to) > 1 {
            // Wake up now and then to see whether the caller has left: a descendant
            // may hold the write end and never write.
            let ready = unsafe { libc::poll(&mut fd, 1, 50) };
            if ready == 0 || ready < 0 && io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
                continue;
            }
            if ready < 0 {
                break;
            }
            let Ok(n @ 1..) = from.read(&mut part) else { break };

            let mut bytes = to.lock().ok()?;
            let take = n.min(limit + 1 - bytes.len());
            bytes.extend_from_slice(&part[..take]);
            if bytes.len() > limit || Arc::strong_count(&to) == 1 {
                break;
            }
        }
        Some(())
    });
    move || {
        let _ = done.recv_timeout(Duration::from_millis(200));
        let mut bytes = all.lock().map_err(|_| io::Error::other("could not read the answer"))?;
        if bytes.len() > limit {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "the answer is too large"));
        }
        Ok(std::mem::take(&mut *bytes))
    }
}
/// Runs a program with this input and returns all its output, within `patience`.
/// Nothing that somebody waits for may ask a program without a limit:
///
///     let said = answer(Command::new("fc-list").arg("family"), b"", patience(3000))?;
pub fn ran(c: &mut Command, input: &[u8], patience: Duration) -> io::Result<Output> {
    let reads = if input.is_empty() { Stdio::null() } else { Stdio::piped() };
    let mut child = c.stdin(reads).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    if let Some(mut to) = child.stdin.take() {
        let input = input.to_vec();
        thread::spawn(move || to.write_all(&input));
    }
    let (stdout, stderr) = (hear(child.stdout.take(), 64 * 1024 * 1024), hear(child.stderr.take(), 4 * 1024 * 1024));
    let status = ended(child, patience)?;
    Ok(Output { status, stdout: stdout()?, stderr: stderr()? })
}
/// The same, but only its output. If it fails, the error is the last line it wrote.
pub fn answer(c: &mut Command, input: &[u8], patience: Duration) -> io::Result<Vec<u8>> {
    let said = ran(c, input, patience)?;
    if said.status.success() {
        return Ok(said.stdout);
    }
    let why = String::from_utf8_lossy(&said.stderr).trim().lines().last().unwrap_or("").to_string();
    Err(io::Error::other(if why.is_empty() { said.status.to_string() } else { why }))
}
/// One question and one answer over a socket. With `line` the answer ends at the first newline,
/// otherwise when the socket closes.
pub fn ask(path: &Path, text: &str, wait: Duration, line: bool) -> io::Result<String> {
    let mut s = UnixStream::connect(path)?;
    s.set_write_timeout(Some(wait))?;
    s.write_all(text.as_bytes())?;
    let mut all = Vec::new();
    let mut part = [0u8; 8192];
    let end = Instant::now() + wait;
    loop {
        // The limit is for the whole answer: otherwise a slow trickle would never end.
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        s.set_read_timeout(Some(left))?;
        let n = s.read(&mut part)?;
        let take = if line { part[..n].iter().position(|b| *b == b'\n').unwrap_or(n) } else { n };
        if all.len() + take > 16 * 1024 * 1024 {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "the answer is larger than 16 MiB"));
        }
        all.extend_from_slice(&part[..take]);
        if n == 0 || take < n {
            break;
        }
    }
    Ok(String::from_utf8_lossy(&all).trim_end().to_string())
}
pub fn kill(pid: i32, signal: i32) {
    if pid > 1 {
        unsafe { libc::kill(pid, signal) };
    }
}
/// The same for everything it started: each part leads its own process group.
pub fn kill_group(pid: i32, signal: i32) {
    if pid > 1 {
        unsafe { libc::kill(-pid, signal) };
    }
}
/// A system error as the text a command returns.
pub fn words<T>(r: io::Result<T>) -> Result<T, String> {
    r.map_err(|e| e.to_string())
}
/// Without input or output.
pub fn mute(c: &mut Command) -> &mut Command {
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
}
/// Runs it to its end, if it is installed; true if it succeeded. At most ten seconds: gsettings
/// and notify-send wait for a session bus that may not answer.
pub fn quietly(program: &str, args: &[&str]) -> bool {
    found(program)
        && mute(Command::new(program).args(args))
            .spawn()
            .and_then(|c| ended(c, patience(10_000)))
            .is_ok_and(|s| s.success())
}
/// Starts it and lets it run. The thread waits for its end, or it would stay a zombie.
pub fn let_go(c: &mut Command) -> io::Result<()> {
    let mut child = c.spawn()?;
    thread::spawn(move || child.wait());
    Ok(())
}
/// The command that runs these steps of setup.sh. The links in the home folder lead to where it is.
pub fn setup(steps: &str) -> String {
    setup_in(repo(), steps)
}
/// The folder of the dotfiles, found through the island's link.
pub fn repo() -> Option<PathBuf> {
    repo_of(&fs::canonicalize(config().join("quickshell/island/shell.qml")).ok()?)
}
fn repo_of(file: &Path) -> Option<PathBuf> {
    file.ancestors().find(|a| a.join("setup.sh").is_file()).map(PathBuf::from)
}
fn setup_in(repo: Option<PathBuf>, steps: &str) -> String {
    match repo {
        Some(dir) => format!("{} {steps}", for_shell(&dir.join("setup.sh").display().to_string())),
        None => format!("./setup.sh {steps} (in the folder you cloned)"),
    }
}
/// How wide the terminal at this file descriptor is, at most 80. None if it is a pipe or a file.
pub fn wide(fd: i32) -> Option<usize> {
    let mut size: libc::winsize = unsafe { std::mem::zeroed() };
    let there = unsafe { libc::isatty(fd) == 1 && libc::ioctl(fd, libc::TIOCGWINSZ, &mut size) == 0 };
    there.then(|| if size.ws_col < 30 { 80 } else { usize::from(size.ws_col).min(80) })
}
/// Breaks a text between words, so that it fits a terminal that is `wide`. All lines but the first begin with `inset` spaces.
pub fn lay(text: &str, wide: Option<usize>, inset: usize) -> String {
    let Some(wide) = wide else { return text.into() };
    let mut laid = String::new();
    let mut at = 0;
    for word in text.split(' ') {
        let long = word.chars().count();
        if at > 0 && at + 1 + long > wide {
            laid += &format!("\n{:inset$}", "");
            at = inset;
        } else if at > 0 {
            laid.push(' ');
            at += 1;
        }
        laid += word;
        at += long;
    }
    laid
}
/// Quoted for a shell where it needs to be.
pub fn for_shell(text: &str) -> String {
    if !text.is_empty() && text.chars().all(|c| c.is_alphanumeric() || "/._-".contains(c)) {
        text.into()
    } else {
        format!("'{}'", text.replace('\'', r"'\''"))
    }
}

/// A small fuzzer: replaces one random piece of a sample at a time, with the same cases on every run.
#[cfg(test)]
pub(crate) fn broken(samples: &[&str], mut check: impl FnMut(&str)) {
    let mut seed = 0xace5_1234u32;
    let mut pick = |n: usize| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as usize % n
    };
    let bits = [
        "",
        "\0",
        "\r\n ",
        "雪",
        "é",
        "%",
        "/",
        ":",
        "-",
        "=",
        ",",
        "9223372036854775807",
        "-9223372036854775808",
        "NaN",
        "0",
        "\"",
    ];
    for _ in 0..1024 {
        let s = samples[pick(samples.len())];
        let mut bytes = s.as_bytes().to_vec();
        let start = pick(bytes.len() + 1);
        let end = start + pick(bytes.len() - start + 1);
        bytes.splice(start..end, bits[pick(bits.len())].bytes());
        check(&String::from_utf8_lossy(&bytes));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn place(name: &str) -> PathBuf {
        let dir = env::temp_dir().join(format!("watari-util-{name}-{}", process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }
    #[test]
    fn an_old_scratch_name_stays_untouched() {
        let dir = place("other");
        let file = dir.join("state.json");
        let left = file.with_extension(format!("new{}", process::id()));
        fs::write(&left, "other").unwrap();
        write(&file, "mine").unwrap();
        assert_eq!(fs::read_to_string(left).unwrap(), "other");
        assert_eq!(fs::metadata(file).unwrap().permissions().mode() & 0o077, 0);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn after_an_update_the_new_program_is_started() {
        let place = |exe: &str| in_its_place(exe.into()).display().to_string();
        assert_eq!(place("/usr/local/bin/watari (deleted)"), "/usr/local/bin/watari");
        assert_eq!(place("/home/me/my watari/watari"), "/home/me/my watari/watari");
    }
    #[test]
    fn a_link_stays_one_and_what_nobody_else_may_read_too() {
        let dir = place("link");
        write(&dir.join("dotfiles/btop.conf"), "old").unwrap();
        fs::set_permissions(dir.join("dotfiles/btop.conf"), fs::Permissions::from_mode(0o600)).unwrap();
        std::os::unix::fs::symlink("dotfiles/btop.conf", dir.join("btop.conf")).unwrap();
        write(&dir.join("btop.conf"), "new").unwrap();
        assert!(dir.join("btop.conf").is_symlink());
        assert_eq!(fs::read_to_string(dir.join("dotfiles/btop.conf")).unwrap(), "new");
        assert_eq!(fs::metadata(dir.join("dotfiles/btop.conf")).unwrap().permissions().mode() & 0o777, 0o600);
        // One that leads nowhere has nothing to keep.
        std::os::unix::fs::symlink("gone/away", dir.join("lost")).unwrap();
        write(&dir.join("lost"), "x").unwrap();
        assert_eq!(fs::read_to_string(dir.join("lost")).unwrap(), "x");
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn what_cannot_be_written_leaves_nothing_behind_and_is_named() {
        let dir = place("left");
        fs::create_dir_all(dir.join("theme/in-the-way")).unwrap();
        let e = write(&dir.join("theme"), "dark").unwrap_err().to_string();
        assert!(e.starts_with(&dir.join("theme").display().to_string()), "{e}");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1, "only what was there");
        assert_eq!(about(Path::new("/x"), &io::Error::from_raw_os_error(libc::ENOSPC)), "/x: the disk is full");
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn a_step_of_the_setup_can_be_run_as_it_is_said() {
        let dir = place("set up");
        let link = dir.join("quickshell/.config/quickshell/island/shell.qml");
        write(&link, "").unwrap();
        assert_eq!(setup_in(None, "fonts"), "./setup.sh fonts (in the folder you cloned)");
        write(&dir.join("setup.sh"), "").unwrap();
        assert_eq!(setup_in(repo_of(&link), "packages fonts"), format!("'{}/setup.sh' packages fonts", dir.display()));
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn a_text_is_laid_between_words() {
        assert_eq!(lay("one two three", None, 4), "one two three");
        assert_eq!(lay("one two three", Some(7), 2), "one two\n  three");
        assert_eq!(lay("a  sudo-pacman-S x", Some(8), 1), "a \n sudo-pacman-S\n x");
        assert_eq!(lay("é é é", Some(5), 0), "é é é");
    }
    #[test]
    fn a_silent_descendant_does_not_keep_the_reader() {
        let mut child = Command::new("sh").args(["-c", "sleep 4 &"]).stdout(Stdio::piped()).spawn().unwrap();
        let pipe = child.stdout.take().unwrap();
        let name = fs::read_link(format!("/proc/self/fd/{}", pipe.as_raw_fd())).unwrap();
        let read = hear(Some(pipe), 1024);
        assert!(child.wait().unwrap().success());
        assert!(read().unwrap().is_empty());
        let held = || {
            fs::read_dir("/proc/self/fd")
                .unwrap()
                .flatten()
                .any(|e| fs::read_link(e.path()).ok().as_ref() == Some(&name))
        };
        for _ in 0..50 {
            if !held() {
                return;
            }
            thread::sleep(Duration::from_millis(20));
        }
        panic!("the reader still holds the pipe");
    }
    #[test]
    fn a_large_answer_is_an_error_instead_of_a_prefix() {
        let read = |n| {
            let (from, mut to) = UnixStream::pair().unwrap();
            let read = hear(Some(from), 8192);
            to.write_all(&vec![0u8; n]).unwrap();
            drop(to);
            read()
        };
        assert_eq!(read(8192).unwrap().len(), 8192);
        assert_eq!(read(8193).unwrap_err().kind(), io::ErrorKind::InvalidData);
    }
    #[test]
    fn nobody_is_waited_for_longer_than_said() {
        let began = Instant::now();
        assert!(beside(|| thread::sleep(Duration::from_secs(5))).recv_timeout(Duration::from_millis(50)).is_err());
        assert_eq!(beside(|| 7).recv_timeout(Duration::from_secs(5)), Ok(7));
        let long = Duration::from_secs(5);
        assert_eq!(
            answer(Command::new("sleep").arg("5"), b"", Duration::from_millis(50)).unwrap_err().kind(),
            io::ErrorKind::TimedOut
        );
        // The answer is complete once the program has ended, even if a child still holds the pipe.
        let (left, sh) = (Instant::now(), |line| {
            let mut c = Command::new("sh");
            c.args(["-c", line]);
            c
        });
        assert_eq!(answer(&mut sh("sleep 3 & echo yes"), b"", long).unwrap(), b"yes\n");
        assert!(left.elapsed() < Duration::from_secs(2));
        // More than a pipe holds, both ways.
        let much = vec![b'x'; 300_000];
        assert_eq!(answer(&mut Command::new("cat"), &much, long).unwrap(), much);
        assert_eq!(answer(&mut sh("echo first; echo so >&2; exit 3"), b"", long).unwrap_err().to_string(), "so");
        assert!(answer(&mut Command::new("no-such-program"), b"", long).is_err());
        assert!(began.elapsed() < Duration::from_secs(9));
    }
    #[test]
    fn a_line_stops_at_its_own_end() {
        let dir = place("two-lines");
        let path = dir.join("answer");
        let door = std::os::unix::net::UnixListener::bind(&path).unwrap();
        let server = thread::spawn(move || {
            let mut guest = door.accept().unwrap().0;
            let mut question = [0; 2];
            guest.read_exact(&mut question).unwrap();
            guest.write_all(b"one\ntwo\n").unwrap();
        });
        assert_eq!(ask(&path, "?\n", Duration::from_secs(2), true).unwrap(), "one");
        server.join().unwrap();
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn a_word_now_and_then_is_no_answer() {
        let path = env::temp_dir().join(format!("watari-drops-{}", process::id()));
        let _ = fs::remove_file(&path);
        let door = std::os::unix::net::UnixListener::bind(&path).unwrap();
        thread::spawn(move || {
            let mut guest = door.accept().unwrap().0;
            while guest.write_all(b"x").is_ok() {
                thread::sleep(Duration::from_millis(20));
            }
        });
        let began = Instant::now();
        assert!(ask(&path, "?\n", Duration::from_millis(200), true).is_err());
        assert!(began.elapsed() < Duration::from_secs(2));
        fs::remove_file(path).unwrap();
    }
}
