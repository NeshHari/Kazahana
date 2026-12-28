//! Records the screen with wf-recorder until it is told to stop, and makes sure
//! that a film is left, however the recording ends.
//!
//! wf-recorder takes a frame only when something moves, so a still screen costs
//! nothing. When it is told to end it closes the film at once, but then waits for
//! the next frame, which may never come. So it is killed as soon as it has closed
//! the file. `minder`, a second process, does this when Watari itself is killed.
//! film.rs makes the film that is kept.

mod film;

use crate::commands::misused;
use crate::shelf;
use crate::util::*;
use film::{Film, Saved};
use serde_json::json;
use std::fs::{self, DirBuilder, File};
use std::io::{self, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::{DirBuilderExt, FileExt, MetadataExt};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use std::{mem, ptr, thread};

#[derive(Debug, PartialEq)]
enum Area {
    Screen(String),
    Part(String),
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Sound {
    None,
    Computer,
    Microphone,
}

pub fn run(args: &[&str]) -> Result<(), String> {
    match args {
        ["mend"] => mend(),
        ["minder", pid] => minder(pid.parse().map_err(|_| misused())?),
        [kind, area, sound] => record(&area_of(kind, area)?, sound_of(sound)?),
        _ => Err(misused()),
    }
}
fn area_of(kind: &str, what: &str) -> Result<Area, String> {
    match kind {
        "screen" if !what.is_empty() => Ok(Area::Screen(what.into())),
        "part" if part(what).is_some_and(|(_, _, w, h)| w > 1 && h > 1) => Ok(Area::Part(what.into())),
        "part" => Err(format!("\"{what}\" is not a part of the screen: X,Y WIDTHxHEIGHT")),
        _ => Err(misused()),
    }
}
fn part(text: &str) -> Option<(i32, i32, i32, i32)> {
    let (at, size) = text.split_once(' ')?;
    let ((x, y), (w, h)) = (at.split_once(',')?, size.split_once('x')?);
    Some((x.parse().ok()?, y.parse().ok()?, w.parse().ok()?, h.parse().ok()?))
}
fn sound_of(word: &str) -> Result<Sound, String> {
    Ok(match word {
        "none" => Sound::None,
        "computer" => Sound::Computer,
        "microphone" => Sound::Microphone,
        _ => return Err(misused()),
    })
}

fn owned(fd: i32) -> io::Result<OwnedFd> {
    if fd < 0 { Err(io::Error::last_os_error()) } else { Ok(unsafe { OwnedFd::from_raw_fd(fd) }) }
}
/// Makes the kernel send `c` this signal when Watari ends, even if it is killed.
pub fn tied(c: &mut Command, signal: i32) -> &mut Command {
    let parent = std::process::id() as i32;
    let tie = move || {
        unsafe {
            // The signals we block would stay blocked in the child.
            let mut none: libc::sigset_t = mem::zeroed();
            libc::sigemptyset(&mut none);
            libc::pthread_sigmask(libc::SIG_SETMASK, &none, ptr::null_mut());
            libc::prctl(libc::PR_SET_PDEATHSIG, signal);
        }
        // Watari may have ended before the prctl.
        if unsafe { libc::getppid() } == parent { Ok(()) } else { Err(io::Error::from_raw_os_error(libc::ESRCH)) }
    };
    unsafe { c.pre_exec(tie) }
}
/// Files made from now on can be read by the user alone. Returns the mode they would have had.
fn private() -> u32 {
    0o666 & !(unsafe { libc::umask(0o077) } as u32)
}
/// Blocks the signals that would end Watari; they are read from the returned file.
fn signals() -> io::Result<OwnedFd> {
    unsafe {
        let mut set: libc::sigset_t = mem::zeroed();
        libc::sigemptyset(&mut set);
        for s in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
            libc::sigaddset(&mut set, s);
        }
        libc::pthread_sigmask(libc::SIG_BLOCK, &set, ptr::null_mut());
        owned(libc::signalfd(-1, &set, libc::SFD_CLOEXEC))
    }
}
fn process(pid: i32) -> io::Result<OwnedFd> {
    owned(unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) } as i32)
}
/// Waits until one of them can be read, at most `wait` ms. -1: for ever.
fn listen<const N: usize>(fds: [i32; N], wait: i32) -> io::Result<[bool; N]> {
    let mut all = fds.map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 });
    while unsafe { libc::poll(all.as_mut_ptr(), N as libc::nfds_t, wait) } < 0 {
        let e = io::Error::last_os_error();
        if e.kind() != io::ErrorKind::Interrupted {
            return Err(e);
        }
    }
    Ok(all.map(|p| p.revents != 0))
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Heard {
    Stop,
    Drop,
    /// wf-recorder ended by itself.
    Ended,
}
struct Ears {
    signals: OwnedFd,
    recorder: OwnedFd,
    line: Vec<u8>,
}
impl Ears {
    fn hear(&mut self, wait: i32) -> io::Result<Option<Heard>> {
        let [signal, ended, said] = listen([self.signals.as_raw_fd(), self.recorder.as_raw_fd(), 0], wait)?;
        if signal {
            return Ok(Some(Heard::Stop));
        }
        if said {
            let mut part = [0u8; 256];
            let n = unsafe { libc::read(0, part.as_mut_ptr().cast(), part.len()) };
            if n <= 0 {
                return Ok(Some(Heard::Stop));
            }
            self.line.extend_from_slice(&part[..n as usize]);
            if let Some(word) = word(&mut self.line) {
                return Ok(Some(word));
            }
        }
        Ok(ended.then_some(Heard::Ended))
    }
}
/// The first line that is a command. Lines before it are dropped.
fn word(text: &mut Vec<u8>) -> Option<Heard> {
    while let Some(end) = text.iter().position(|c| *c == b'\n') {
        let line: Vec<u8> = text.drain(..=end).collect();
        match line.trim_ascii() {
            b"stop" => return Some(Heard::Stop),
            b"drop" => return Some(Heard::Drop),
            _ => {}
        }
    }
    None
}

/// Whether a process still has this file open.
fn holds(pid: i32, file: &File) -> bool {
    let Ok(m) = file.metadata() else { return false };
    let open = fs::read_dir(format!("/proc/{pid}/fd")).into_iter().flatten().flatten();
    open.filter_map(|e| fs::metadata(e.path()).ok()).any(|o| (o.dev(), o.ino()) == (m.dev(), m.ino()))
}
/// Ends wf-recorder as soon as the film is closed, after 5 s in any case.
fn end(pid: i32, recorder: &OwnedFd, film: &File) -> io::Result<()> {
    let tell = |signal: i32| unsafe {
        libc::syscall(libc::SYS_pidfd_send_signal, recorder.as_raw_fd(), signal, ptr::null::<libc::siginfo_t>(), 0)
    };
    tell(libc::SIGINT);
    let patience = Instant::now() + Duration::from_secs(5);
    while !listen([recorder.as_raw_fd()], 10)?[0] {
        if !holds(pid, film) || Instant::now() > patience {
            tell(libc::SIGKILL);
            listen([recorder.as_raw_fd()], -1)?;
        }
    }
    Ok(())
}
/// Runs beside wf-recorder. Its stdin closes when Watari ends. Its stdout is the
/// film: that keeps the film locked, so `mend` leaves it alone.
fn minder(pid: i32) -> Result<(), String> {
    words((|| {
        let _signals = signals()?;
        let recorder = process(pid)?;
        let film = File::from(owned(unsafe { libc::fcntl(1, libc::F_DUPFD_CLOEXEC, 3) })?);
        if listen([recorder.as_raw_fd(), 0], -1)?[0] {
            return Ok(());
        }
        let done = end(pid, &recorder, &film);
        tidy(&desk());
        done
    })())
}

/// wf-recorder, and the `minder` beside it.
struct Recorder {
    child: Child,
    minder: Child,
    said: File,
    desk: PathBuf,
}
/// The output name wf-recorder is given. ffmpeg's "tee" flushes every packet, so a
/// power cut loses little. Without it 256 KB wait in memory: minutes of a quiet screen.
const OUTPUT: &str = "[f=matroska:flush_packets=1:cluster_time_limit=1000]film.mkv";

/// The folder for what is needed beside the film.
fn desk() -> PathBuf {
    own().join("record")
}
fn tidy(desk: &Path) {
    // wf-recorder also makes an empty file that is called all of OUTPUT.
    for left in ["film.mkv", OUTPUT] {
        let _ = fs::remove_file(desk.join(left));
    }
}

impl Recorder {
    fn start(area: &Area, sound: Sound, film: &Film, desk: &Path) -> io::Result<Recorder> {
        // Some paths cannot be written inside OUTPUT, so it names a link to the film.
        let link = desk.join("film.mkv");
        let _ = fs::remove_file(&link);
        std::os::unix::fs::symlink(&film.path, &link)?;
        let said = File::from(owned(unsafe { libc::memfd_create(c"wf-recorder".as_ptr(), libc::MFD_CLOEXEC) })?);
        let mut c = Command::new("wf-recorder");
        c.args(arguments(area, sound))
            .current_dir(desk)
            .stdin(Stdio::null())
            .stdout(said.try_clone()?)
            .stderr(said.try_clone()?);
        let mut child = tied(&mut c, libc::SIGINT).spawn()?;
        let mut minder = Command::new(crate::util::this_program());
        minder
            .args(["record", "minder", &child.id().to_string()])
            .stdin(Stdio::piped())
            .stdout(film.file.try_clone()?)
            .stderr(Stdio::null());
        match minder.spawn() {
            Ok(minder) => Ok(Recorder { child, minder, said, desk: desk.into() }),
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                Err(e)
            }
        }
    }
    fn pid(&self) -> i32 {
        self.child.id() as i32
    }
    /// The end of what it printed. Read at an offset, because both processes share one file position.
    fn words(&self) -> String {
        let mut all = vec![0; 64 << 10];
        let from = self.said.metadata().map_or(0, |m| m.len()).saturating_sub(all.len() as u64);
        let n = self.said.read_at(&mut all, from).unwrap_or(0);
        String::from_utf8_lossy(&all[..n]).into_owned()
    }
    /// Whether the part it was given is on no screen: wf-recorder then records the whole screen.
    fn elsewhere(&self) -> bool {
        self.words().contains("Invalid region")
    }
    fn end(&mut self, recorder: &OwnedFd, film: &File) -> io::Result<()> {
        let r = end(self.pid(), recorder, film);
        self.child.wait()?;
        // The minder sees wf-recorder end, and ends too.
        self.minder.wait()?;
        tidy(&self.desk);
        r
    }
}
fn arguments(area: &Area, sound: Sound) -> Vec<String> {
    let mut all: Vec<&str> = vec!["-y", "-m", "tee", "-f", OUTPUT];
    match area {
        Area::Screen(name) => all.extend(["-o", name]),
        Area::Part(part) => all.extend(["-g", part]),
    }
    // zerolatency: the encoder holds no frame back until the next one, which may be long in coming.
    all.extend([
        "-c",
        "libx264",
        "-p",
        "preset=veryfast",
        "-p",
        "crf=20",
        "-p",
        "tune=zerolatency",
        "-b",
        "0",
        "-x",
        "yuv420p",
        "-p",
        "flags=+global_header",
    ]);
    // H.264 wants even sizes. The colours are HD video's (BT.709), and are tagged so.
    all.extend(["-F", "crop=trunc(iw/2)*2:trunc(ih/2)*2:0:0,scale=out_color_matrix=bt709:out_range=tv,format=yuv420p"]);
    all.extend([
        "-p",
        "colorspace=bt709",
        "-p",
        "color_primaries=bt709",
        "-p",
        "color_trc=bt709",
        "-p",
        "color_range=tv",
    ]);
    match sound {
        Sound::None => {}
        Sound::Computer => all.extend(["--audio-backend=pulse", "-a@DEFAULT_MONITOR@"]),
        Sound::Microphone => all.extend(["--audio-backend=pulse", "-a@DEFAULT_SOURCE@"]),
    }
    all.into_iter().map(String::from).collect()
}
/// What wf-recorder said, in words for the user.
fn trouble(said: &str, area: &Area) -> String {
    match area {
        Area::Screen(name) if said.contains("find requested output") => format!("There is no screen called \"{name}\""),
        Area::Part(_) if said.contains("Invalid region") => "That part is not on one screen".into(),
        _ => match said.lines().rfind(|l| !l.trim().is_empty()) {
            Some(line) => format!("The screen could not be recorded: {}", line.trim()),
            None => "The screen could not be recorded".into(),
        },
    }
}

/// Checked first, because wf-recorder breaks off without a sound server, and records
/// something else when there is no microphone.
fn hears(sound: Sound) -> Result<(), String> {
    if sound == Sound::None {
        return Ok(());
    }
    if UnixStream::connect(runtime().join("pulse/native")).is_err() {
        return Err(
            "The sound server is not running, so there is no sound to record. \"watari doctor\" says how to start it"
                .into(),
        );
    }
    if sound == Sound::Microphone && !quietly("wpctl", &["inspect", "@DEFAULT_AUDIO_SOURCE@"]) {
        return Err("There is no microphone".into());
    }
    Ok(())
}
fn needs(programs: &[&str]) -> Result<(), String> {
    match programs.iter().find(|p| !found(p)) {
        Some(p) => Err(format!("{p} is not installed. Run {}", setup("packages"))),
        None => Ok(()),
    }
}
fn videos() -> Result<PathBuf, String> {
    let dir = shelf::folder(shelf::Folder::Videos);
    fs::create_dir_all(&dir)
        .map_err(|e| format!("The folder for videos, {}, could not be made: {e}", dir.display()))?;
    Ok(dir)
}
/// The island may be gone already, and then nobody reads this.
fn say(what: &serde_json::Value) {
    let mut out = io::stdout().lock();
    let _ = writeln!(out, "{what}").and_then(|()| out.flush());
}
fn say_saved(film: &Saved) {
    let size = fs::metadata(&film.path).map_or(0, |m| m.len());
    let picture = shelf::picture(&film.path).unwrap_or_default();
    say(
        &json!({"saved": film.path, "seconds": (film.seconds * 10.0).round() / 10.0, "size": size, "picture": picture}),
    );
}

fn mend() -> Result<(), String> {
    needs(&["ffmpeg", "ffprobe"])?;
    let mode = private();
    let mut wrong = None;
    for film in film::mend(&videos()?, mode) {
        match film {
            Ok(film) => say_saved(&film),
            Err(e) => wrong = Some(e),
        }
    }
    wrong.map_or(Ok(()), Err)
}

fn record(area: &Area, sound: Sound) -> Result<(), String> {
    // It ends with the island, but not in the process group that is killed with it:
    // it needs time to finish the film.
    unsafe {
        libc::setsid();
        libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
    }
    let signals = words(signals())?;
    needs(&["wf-recorder", "ffmpeg", "ffprobe"])?;
    let desk = desk();
    words(DirBuilder::new().recursive(true).mode(0o700).create(&desk))?;
    let lock = words(File::create(desk.join("lock")))?;
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err("The screen is already being recorded".into());
    }
    hears(sound)?;
    let mode = private();
    let dir = videos()?;
    let film = words(Film::begin(&dir))?;
    // Mends what a crash left behind while the new film is recorded.
    let mender = thread::spawn(move || film::mend(&dir, mode));
    let done = follow(area, sound, film, signals, &desk, mode);
    let _ = mender.join();
    done
}
fn follow(area: &Area, sound: Sound, mut film: Film, signals: OwnedFd, desk: &Path, mode: u32) -> Result<(), String> {
    let mut recorder = match Recorder::start(area, sound, &film, desk) {
        Ok(r) => r,
        Err(e) => {
            let _ = film.throw_away();
            return Err(format!("wf-recorder did not start: {e}"));
        }
    };
    let mut ears = Ears { signals, recorder: words(process(recorder.pid()))?, line: vec![] };
    let heard = watch(&mut ears, &recorder, &mut film);
    words(recorder.end(&ears.recorder, &film.file))?;
    let (heard, seconds) = words(heard)?;
    if heard == Heard::Drop {
        return words(film.throw_away());
    }
    // The film then shows the whole screen, which nobody asked for.
    if recorder.elsewhere() {
        return words(film.throw_away()).and(Err(trouble(&recorder.words(), area)));
    }
    if seconds.is_none() {
        // The first frames may be written only as it ends, so `finish` looks into the film.
        words(film.begun())?;
    }
    match film.finish(seconds.unwrap_or(0.0), mode)? {
        Some(saved) => {
            say_saved(&saved);
            Ok(())
        }
        None if heard == Heard::Stop => Err("The recorder was stopped before the first frame".into()),
        None => Err(trouble(&recorder.words(), area)),
    }
}
/// Waits until it should end. Returns why, and the film's length if there was a frame.
fn watch(ears: &mut Ears, recorder: &Recorder, film: &mut Film) -> io::Result<(Heard, Option<f64>)> {
    // The film begins with wf-recorder's first frame, not before.
    let patience = Instant::now() + Duration::from_secs(10);
    while film.file.metadata()?.len() == 0 {
        if recorder.elsewhere() {
            return Ok((Heard::Ended, None));
        }
        if let Some(heard) = ears.hear(10)? {
            return Ok((heard, None));
        }
        if Instant::now() > patience {
            return Ok((Heard::Ended, None));
        }
    }
    let first = Instant::now();
    if recorder.elsewhere() {
        return Ok((Heard::Ended, None));
    }
    let since = film.begun()?;
    say(&json!({"on": true, "since": since}));
    loop {
        if let Some(heard) = ears.hear(-1)? {
            return Ok((heard, Some(first.elapsed().as_secs_f64())));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damaged_fields() {
        crate::util::broken(&["-10,5 1280x720\nstop\n"], |s| {
            let _ = (part(s), sound_of(s), word(&mut s.as_bytes().to_vec()));
        });
    }
    #[test]
    fn what_to_record() {
        assert_eq!(area_of("screen", "HEADLESS-1"), Ok(Area::Screen("HEADLESS-1".into())));
        assert_eq!(area_of("part", "-10,20 641x479"), Ok(Area::Part("-10,20 641x479".into())));
        for no in [
            "",
            "10,20",
            "10,20 640",
            "10,20 0x5",
            "10,20 1x500",
            "10,20 640x480 ",
            "a,b 1x1",
            "1.5,2 30x30",
            "10,20 640x-480",
        ] {
            assert!(area_of("part", no).is_err_and(|e| !e.is_empty()), "{no}");
        }
        assert_eq!(area_of("window", "1"), Err(misused()));
        assert_eq!(area_of("screen", ""), Err(misused()));
        assert_eq!(
            ["none", "computer", "microphone"].map(|s| sound_of(s).unwrap()),
            [Sound::None, Sound::Computer, Sound::Microphone]
        );
        assert!(sound_of("loud").is_err());
    }
    #[test]
    fn how_wf_recorder_is_called() {
        let a = arguments(&Area::Part("1,2 3x4".into()), Sound::Computer);
        assert!(a.windows(2).any(|w| w == ["-g", "1,2 3x4"]) && a.contains(&"-a@DEFAULT_MONITOR@".to_string()));
        let a = arguments(&Area::Screen("DP-1".into()), Sound::None);
        assert!(
            a.windows(2).any(|w| w == ["-o", "DP-1"]) && !a.iter().any(|w| w.contains("audio") || w.starts_with("-a"))
        );
    }
    #[test]
    fn what_it_is_told() {
        let mut text = b"st".to_vec();
        assert_eq!(word(&mut text), None);
        text.extend(b"op\nrest");
        assert_eq!(word(&mut text), Some(Heard::Stop));
        assert_eq!(text, b"rest");
        assert_eq!(word(&mut b"what\n\n drop \nstop\n".to_vec()), Some(Heard::Drop));
    }
    #[test]
    fn trouble_in_words() {
        let screen = Area::Screen("DP-9".into());
        assert_eq!(trouble("Couldn't find requested output DP-9\n", &screen), "There is no screen called \"DP-9\"");
        assert_eq!(trouble("a\nlast\n\n", &screen), "The screen could not be recorded: last");
        assert_eq!(
            trouble("Invalid region to capture\nmore", &Area::Part("9000,0 5x5".into())),
            "That part is not on one screen"
        );
    }
    #[test]
    fn what_we_start_hears_its_signals() {
        thread::spawn(|| {
            let _ours = signals().unwrap();
            let out = tied(Command::new("grep").args(["SigBlk", "/proc/self/status"]), libc::SIGTERM).output().unwrap();
            assert_eq!(
                String::from_utf8_lossy(&out.stdout).trim_end().trim_start_matches("SigBlk:\t").trim_matches('0'),
                ""
            );
        })
        .join()
        .unwrap();
    }
    #[test]
    fn who_has_a_file_open() {
        let file = File::from(owned(unsafe { libc::memfd_create(c"held".as_ptr(), libc::MFD_CLOEXEC) }).unwrap());
        let me = std::process::id() as i32;
        assert!(holds(me, &file));
        let other = File::from(owned(unsafe { libc::memfd_create(c"held".as_ptr(), libc::MFD_CLOEXEC) }).unwrap());
        let mut child = mute(&mut Command::new("sleep")).arg("5").spawn().unwrap();
        assert!(!holds(child.id() as i32, &other));
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(!holds(child.id() as i32, &file));
    }
}
