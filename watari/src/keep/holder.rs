//! The keeper: it has the terminal a shell runs in, and passes on what is typed and shown
//! between that and the window. It waits in one place for all of them, and does nothing
//! while nothing comes.

use super::cells::Past;
use super::follower::Follower;
use super::screen::Screen;
use super::*;
use std::fs;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::os::unix::net::UnixListener;
use std::os::unix::process::ExitStatusExt;
use std::process::Child;
use std::time::{Duration, Instant};

/// So many bytes of lines before the screen are shown again. Ghostty's own, of the same
/// window, are more.
const PAST: usize = 4 << 20;
/// What is typed waits up to here for a program that does not read.
const TYPED: usize = 1 << 16;
/// Nobody writes so much at once who waits for an answer.
const FLOOD: usize = 2048;
/// Thousandths of a second.
const QUIET: i32 = 5;
/// So often one looks before one sleeps, and lets others go first each time: who writes is
/// often waiting for this very processor.
const LOOKS: u32 = 12;
/// A new window finds its size in several steps; the program hears only of the last.
const STEADY: Duration = Duration::from_millis(60);
const AT_LAST: Duration = Duration::from_millis(400);
/// "Is all well?", and what a terminal says to that. It reads everything before the question first, so its answer
/// tells that it knows what is to be seen.
const WELL: &[u8] = b"\x1b[5n";
const IT_IS: &[u8] = b"\x1b[0n";

struct Window {
    screen: OwnedFd,
    half: UnixStream,
    about: Value,
    /// Its own title is not to be seen for a moment, but this one's name.
    named: bool,
    /// One of the two has still to be said: an order was under way.
    late: bool,
    /// Since when it knows what is to be seen. None until it has answered `WELL`.
    knows: Option<Instant>,
}
struct Guest {
    s: UnixStream,
    said: Vec<u8>,
    file: Option<OwnedFd>,
}

pub struct Holder {
    id: String,
    path: PathBuf,
    door: UnixListener,
    inside: OwnedFd,
    /// The shell's side, until it has it.
    slave: Option<OwnedFd>,
    window: Option<Window>,
    guests: Vec<Guest>,
    screen: Option<Follower>,
    strange: bool,
    /// The picture has not been told yet that there is something new.
    behind: bool,
    /// A crossing has begun; until then a window that goes takes the shell with it.
    until: Option<Instant>,
    /// Which crossing that is. What an earlier one says of its end does not count any more.
    crossing: u64,
    /// It began before the last one had brought a window. One that still comes goes with the
    /// desktop one is leaving, and must not take the shell with it.
    overtaken: bool,
    /// Nobody opened a window for it: the next terminal somebody opens may have it.
    offered: bool,
    typed: Vec<u8>,
    shown: Vec<u8>,
    done: usize,
    size: libc::winsize,
    /// When the program inside is told of the size, and when at the latest.
    steady: Option<(Instant, Instant)>,
    shell: i32,
    began: u128,
}

fn unblocked(fd: RawFd) {
    unsafe { libc::fcntl(fd, libc::F_SETFL, libc::fcntl(fd, libc::F_GETFL) | libc::O_NONBLOCK) };
}
/// How many bytes went, or none while there is no room. An error is the end of the other side.
fn moved(n: isize) -> io::Result<Option<usize>> {
    match n {
        0.. => Ok(Some(n as usize)),
        _ => match io::Error::last_os_error() {
            e if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted) => Ok(None),
            e => Err(e),
        },
    }
}
fn read(fd: RawFd, to: &mut [u8]) -> io::Result<Option<usize>> {
    match moved(unsafe { libc::read(fd, to.as_mut_ptr() as *mut _, to.len()) }) {
        Ok(Some(0)) => Err(io::ErrorKind::UnexpectedEof.into()),
        r => r,
    }
}
fn write(fd: RawFd, what: &[u8]) -> io::Result<Option<usize>> {
    moved(unsafe { libc::write(fd, what.as_ptr() as *const _, what.len()) })
}

impl Holder {
    /// All that can go wrong does so here, while there is still somebody to say it to.
    pub fn new(tty: RawFd, about: Value) -> io::Result<Holder> {
        let place = place();
        fs::DirBuilder::new().recursive(true).mode(0o700).create(&place)?;
        fs::set_permissions(&place, fs::Permissions::from_mode(0o700))?;
        let id = format!("{:x}k{:x}", std::process::id(), now_ms() & 0xff_ffff);
        let path = place.join(format!("{id}.sock"));
        let door = UnixListener::bind(&path)?;
        let ready = || -> io::Result<(OwnedFd, OwnedFd, OwnedFd)> {
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
            door.set_nonblocking(true)?;
            let (mut inside, mut slave) = (0, 0);
            let size = size_of(tty);
            unsafe {
                let mut how: libc::termios = std::mem::zeroed();
                libc::tcgetattr(tty, &mut how);
                if libc::openpty(&mut inside, &mut slave, std::ptr::null_mut(), &how, &size) != 0 {
                    return Err(io::Error::last_os_error());
                }
                for fd in [inside, slave] {
                    libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC);
                }
                let own = libc::fcntl(tty, libc::F_DUPFD_CLOEXEC, 3);
                if own < 0 {
                    return Err(io::Error::last_os_error());
                }
                Ok((OwnedFd::from_raw_fd(inside), OwnedFd::from_raw_fd(slave), OwnedFd::from_raw_fd(own)))
            }
        };
        let (inside, slave, screen) = ready().inspect_err(|_| drop(fs::remove_file(&path)))?;
        let (half, _) = UnixStream::pair()?;
        let size = size_of(tty);
        Ok(Holder {
            id,
            path,
            door,
            inside,
            slave: Some(slave),
            window: Some(Window { screen, half, about, named: false, late: false, knows: Some(Instant::now()) }),
            guests: vec![],
            screen: None,
            strange: false,
            behind: false,
            until: None,
            crossing: 0,
            overtaken: false,
            offered: false,
            typed: vec![],
            shown: vec![],
            done: 0,
            size,
            steady: None,
            shell: 0,
            began: now_ms(),
        })
    }

    /// In the keeper's own process: starts the shell, and is there until it ends.
    pub fn run(mut self, mut command: Command, half: UnixStream) -> i32 {
        unsafe {
            libc::setsid();
            // What is on the screen is for no file: not even if this should fall.
            libc::prctl(libc::PR_SET_DUMPABLE, 0);
            for fd in 0..3 {
                let null = libc::open(c"/dev/null".as_ptr(), libc::O_RDWR);
                libc::dup2(null, fd);
                libc::close(null);
            }
        }
        self.first_size();
        let slave = self.slave.take().unwrap();
        let copy = |fd: &OwnedFd| fd.try_clone().map(std::process::Stdio::from);
        let started = (|| {
            command.env("WATARI_KEEP", &self.id).stdin(copy(&slave)?).stdout(copy(&slave)?).stderr(copy(&slave)?);
            unsafe {
                command.pre_exec(|| {
                    libc::setsid();
                    if libc::ioctl(0, libc::TIOCSCTTY as _, 0) < 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
                });
            }
            command.spawn()
        })();
        drop(slave);
        let mut child = match started {
            Ok(child) => child,
            // The half in the window hears that this has gone, tries by itself and says why not.
            Err(_) => {
                self.away();
                return 127;
            }
        };
        let _ = (&half).write_all(b"began\n");
        let _ = std::env::set_current_dir("/");
        self.shell = child.id() as i32;
        if let Some(w) = &mut self.window {
            w.half = half;
            let _ = w.half.set_nonblocking(true);
            unblocked(w.screen.as_raw_fd());
        }
        unblocked(self.inside.as_raw_fd());
        let mut screen = Screen::new(self.size.ws_col as usize, self.size.ws_row as usize, Past::new(PAST));
        screen.dots = dots(&self.size);
        // Ghostty calls a window by the program it starts, or by the folder if that is a shell.
        // It has started this one, so it is told what is in it.
        let program = command.get_program().to_string_lossy();
        let program = program.rsplit('/').next().unwrap_or("");
        let title = format!("\x1b]2;{}\x1b\\", if crate::wallpaper::SHELLS.contains(&program) { "" } else { program });
        screen.feed(title.as_bytes());
        self.screen = Some(Follower::new(screen));
        self.pass_on(title.as_bytes());
        self.attend(&mut child)
    }

    fn attend(&mut self, child: &mut Child) -> i32 {
        let ends = unsafe { libc::syscall(libc::SYS_pidfd_open, self.shell, 0) } as RawFd;
        let mut part = vec![0u8; 1 << 16];
        loop {
            let waits = self.shown.len() > self.done;
            let window = self.window.as_ref().map_or((-1, -1), |w| (w.screen.as_raw_fd(), w.half.as_raw_fd()));
            let read_in = if self.typed.len() < TYPED { libc::POLLIN } else { 0 };
            let mut all = vec![
                // A window that is slow makes the program wait, as it would without anybody between.
                poll(
                    self.inside.as_raw_fd(),
                    if waits { 0 } else { libc::POLLIN } | if self.typed.is_empty() { 0 } else { libc::POLLOUT },
                ),
                poll(window.0, read_in | if waits { libc::POLLOUT } else { 0 }),
                poll(window.1, libc::POLLIN),
                poll(self.door.as_raw_fd(), libc::POLLIN),
                poll(ends, libc::POLLIN),
            ];
            all.extend(self.guests.iter().map(|g| poll(g.s.as_raw_fd(), libc::POLLIN)));
            let next = [self.steady.map(|s| s.0.min(s.1)), self.until.filter(|_| self.window.is_none())]
                .into_iter()
                .flatten()
                .min();
            let wait = next.map_or(-1, |t| t.saturating_duration_since(Instant::now()).as_millis() as i32 + 1);
            // As soon as it is quiet the picture is brought up to it.
            let wait = if self.behind && !(0..QUIET).contains(&wait) { QUIET } else { wait };
            match unsafe { libc::poll(all.as_mut_ptr(), all.len() as _, wait) } {
                0 if self.behind => {
                    self.behind = false;
                    self.screen.iter().for_each(Follower::wake);
                }
                ..0 => continue,
                _ => {}
            }
            let there = |i: usize| all[i].revents;
            if there(4) != 0 {
                return self.finish(child, &mut part);
            }
            // What is typed first: it is what somebody waits for.
            if there(1) & libc::POLLIN != 0 {
                match read(window.0, &mut part) {
                    Ok(Some(n)) => {
                        let n = self.answered(&mut part[..n]);
                        if n > 0 {
                            self.type_in(&part[..n]);
                        }
                    }
                    Ok(None) => {}
                    Err(_) => self.lost(),
                }
            } else if there(1) & (libc::POLLHUP | libc::POLLERR) != 0 {
                self.lost();
            }
            if there(0) & libc::POLLOUT != 0 {
                self.type_in(&[]);
            }
            if there(1) & libc::POLLOUT != 0 {
                self.pass_on(&[]);
            }
            if there(0) & libc::POLLIN != 0
                && let Ok(Some(mut n)) = read(self.inside.as_raw_fd(), &mut part)
            {
                // Much comes in pieces of four kilobytes, one right after the other. To sleep in
                // between takes longer than to look for the next: so for a moment one looks.
                let mut looks = 0;
                while n >= FLOOD && n < part.len() - FLOOD && looks < LOOKS {
                    match read(self.inside.as_raw_fd(), &mut part[n..]) {
                        Ok(Some(more)) => (n, looks) = (n + more, 0),
                        Ok(None) => {
                            looks += 1;
                            std::thread::yield_now();
                        }
                        Err(_) => break,
                    }
                }
                self.show(&part[..n]);
            } else if there(0) & (libc::POLLHUP | libc::POLLIN) == libc::POLLHUP {
                // Nobody has it open any more, and the shell has not ended: it will.
                std::thread::sleep(Duration::from_millis(50));
            }
            if there(2) != 0 {
                self.half_says();
            }
            for i in (0..self.guests.len()).rev() {
                if there(5 + i) != 0 {
                    self.hear(i);
                }
            }
            if there(3) != 0
                && let Ok((s, _)) = self.door.accept()
                && peer(&s).1 == unsafe { libc::getuid() }
                && self.guests.len() < 16
            {
                let _ = s.set_nonblocking(true);
                self.guests.push(Guest { s, said: vec![], file: None });
            }
            self.on_time();
            if self.window.is_none() && self.until.is_none_or(|t| t <= Instant::now()) {
                return self.hang_up(child, &mut part);
            }
        }
    }

    // What comes and goes

    /// Takes the answer to `WELL` out of what is typed, as nobody in here has asked. Returns how much is left.
    fn answered(&mut self, typed: &mut [u8]) -> usize {
        let Some(w) = self.window.as_mut().filter(|w| w.knows.is_none()) else { return typed.len() };
        let Some(left) = without(typed) else { return typed.len() };
        w.knows = Some(Instant::now());
        left
    }
    fn type_in(&mut self, more: &[u8]) {
        self.typed.extend_from_slice(more);
        if let Ok(Some(n)) = write(self.inside.as_raw_fd(), &self.typed) {
            self.typed.drain(..n);
        }
    }
    fn show(&mut self, mut what: &[u8]) {
        // One order too long to be kept had begun when this window came: its rest means nothing here.
        while self.strange && !what.is_empty() {
            let end = what.iter().position(|c| matches!(c, 7 | 0x18 | 0x1a | 0x1b)).map_or(what.len(), |i| i + 1);
            if let Some(s) = &self.screen {
                s.feed(&what[..end]);
            }
            what = &what[end..];
            self.strange = self.seen(|s| s.strange()).unwrap_or(false);
        }
        self.pass_on(what);
        if let Some(s) = &self.screen {
            self.behind = s.feed(what);
        }
        let (named, late) = self.window.as_ref().map_or((false, false), |w| (w.named, w.late));
        if (named || late) && self.seen(|s| std::mem::take(&mut s.titled)) == Some(true) {
            self.name(named);
        }
    }
    /// None while there is no picture, or none any more.
    fn seen<R>(&self, with: impl FnOnce(&mut Screen) -> R) -> Option<R> {
        self.screen.as_ref()?.now(with)
    }
    /// To the window: what it has no room for waits, and the program inside with it.
    fn pass_on(&mut self, more: &[u8]) {
        let Some(w) = &self.window else { return };
        let fd = w.screen.as_raw_fd();
        let mut gone = 0;
        if self.shown.len() == self.done {
            let mut looks = 0;
            while gone < more.len() {
                match write(fd, &more[gone..]) {
                    Ok(Some(n)) => (gone, looks) = (gone + n, 0),
                    // The terminal takes eight kilobytes at a time, and is quick to take the next.
                    Ok(None) if more.len() >= FLOOD && looks < LOOKS => {
                        looks += 1;
                        std::thread::yield_now();
                    }
                    _ => break,
                }
            }
            if gone == more.len() {
                return;
            }
        }
        self.shown.extend_from_slice(&more[gone..]);
        while self.done < self.shown.len() {
            match write(fd, &self.shown[self.done..]) {
                Ok(Some(n)) => self.done += n,
                _ => return,
            }
        }
        (self.shown, self.done) = (vec![], 0);
    }
    /// The rest, for one who is about to go.
    fn tell(&mut self, last: &[u8]) {
        self.pass_on(last);
        let until = Instant::now() + Duration::from_millis(1000);
        while let Some(w) = &self.window
            && self.shown.len() > self.done
            && Instant::now() < until
        {
            unsafe { libc::poll(&mut poll(w.screen.as_raw_fd(), libc::POLLOUT), 1, 50) };
            self.pass_on(&[]);
        }
    }

    // Windows

    fn lost(&mut self) {
        self.window = None;
        (self.shown, self.done, self.steady) = (vec![], 0, None);
        self.seen(|s| s.asked.get_or_insert_default().len());
    }
    fn half_says(&mut self) {
        let mut part = [0u8; 256];
        let said = self.window.as_mut().map_or(Ok(0), |w| w.half.read(&mut part));
        match said {
            Ok(0) => self.lost(),
            Err(e) if e.kind() != io::ErrorKind::WouldBlock => self.lost(),
            Ok(_) => self.sized(),
            _ => {}
        }
    }
    fn sized(&mut self) {
        let Some(w) = &self.window else { return };
        self.size = known(size_of(w.screen.as_raw_fd()), self.size);
        let size = self.size;
        self.seen(|s| {
            s.dots = dots(&size);
            s.resize(size.ws_col as usize, size.ws_row as usize);
        });
        match &mut self.steady {
            Some(s) => s.0 = Instant::now() + STEADY,
            None => self.tell_size(),
        }
    }
    /// A window that has only just opened may have no size yet. What starts in it is not to hear of
    /// none, so it waits a moment for one, and takes the usual one if none comes.
    fn first_size(&mut self) {
        let Some(screen) = self.window.as_ref().map(|w| w.screen.as_raw_fd()) else { return };
        let none = |s: &libc::winsize| s.ws_col == 0 || s.ws_row == 0;
        let until = Instant::now() + AT_LAST;
        while none(&self.size) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(2));
            self.size = size_of(screen);
        }
        self.size = known(self.size, libc::winsize { ws_col: 80, ws_row: 24, ws_xpixel: 0, ws_ypixel: 0 });
        self.tell_size();
    }
    fn tell_size(&self) {
        unsafe { libc::ioctl(self.inside.as_raw_fd(), libc::TIOCSWINSZ, &self.size) };
    }
    fn on_time(&mut self) {
        if self.steady.is_some_and(|s| s.0.min(s.1) <= Instant::now()) {
            self.steady = None;
            let was = size_of(self.inside.as_raw_fd());
            let same = (was.ws_col, was.ws_row, was.ws_xpixel, was.ws_ypixel)
                == (self.size.ws_col, self.size.ws_row, self.size.ws_xpixel, self.size.ws_ypixel);
            // One that has all of the screen draws it again even if the size is the same: it may
            // have shown what nobody else can. A shell must not: it would write its prompt twice.
            let all = self.seen(|s| s.on_alt).unwrap_or(true);
            if !same {
                self.tell_size();
            } else if all {
                unsafe {
                    let group = libc::tcgetpgrp(self.inside.as_raw_fd());
                    if group > 1 {
                        libc::kill(-group, libc::SIGWINCH);
                    }
                }
            }
        }
    }
    /// A new window for what runs here.
    fn taken(&mut self, screen: OwnedFd, half: UnixStream, about: Value) {
        unblocked(screen.as_raw_fd());
        self.refresh(&about);
        self.size = known(size_of(screen.as_raw_fd()), self.size);
        // Only a crossing wants to know when it is all to be seen (back.rs).
        let crosses = self.until.is_some() && !self.offered;
        self.window = Some(Window { screen, half, about, named: false, late: false, knows: Some(Instant::now()) });
        if self.offered || !self.overtaken {
            self.until = None;
        }
        (self.offered, self.overtaken) = (false, false);
        let _ = fs::remove_file(self.path.with_extension("offered"));
        let now = Instant::now();
        self.steady = Some((now + STEADY, now + AT_LAST));
        let size = self.size;
        let all = self.seen(|s| {
            s.dots = dots(&size);
            s.resize(size.ws_col as usize, size.ws_row as usize);
            let mut all = s.again();
            // Not in the middle of an order, where it would be a part of that.
            let asked = crosses && s.begun() == Some(b"");
            if asked {
                all.extend_from_slice(WELL);
            }
            // What was asked while nobody was there is answered by this one.
            all.extend(s.asked.take().unwrap_or_default());
            (all, s.strange(), asked)
        });
        let (all, strange, asked) = all.unwrap_or_default();
        self.strange = strange;
        if asked {
            self.window.iter_mut().for_each(|w| w.knows = None);
        }
        self.pass_on(&all);
    }
    /// Another desktop has other names for its doors. A shell reads them from here before its
    /// next command (fish/conf.d/keep.fish).
    fn refresh(&self, about: &Value) {
        let lines: String = about["env"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(n, v)| format!("{n}={}\n", v.as_str().unwrap_or("")))
            .collect();
        let _ = crate::util::write(&self.path.with_extension("env"), &lines);
    }
    /// This session's name in the title, so that watari knows the window, or the title again.
    fn name(&mut self, on: bool) {
        let (title, ready) = self
            .seen(|s| {
                let ready = s.begun() == Some(b"");
                // In the middle of an order it would be a part of that. The next piece ends it.
                s.titled |= !ready;
                (s.title.clone().unwrap_or_default(), ready)
            })
            .unwrap_or((vec![], true));
        let Some(w) = &mut self.window else { return };
        (w.named, w.late) = (on, !ready);
        if !ready {
            return;
        }
        let what = if on { crossing::name(&self.id).into_bytes() } else { title };
        self.pass_on(&[b"\x1b]2;", &what[..], b"\x1b\\"].concat());
    }

    // Questions

    fn hear(&mut self, i: usize) {
        let g = &mut self.guests[i];
        let mut part = [0u8; 4096];
        match hear_with(&g.s, &mut part) {
            Ok((0, _)) => return drop(self.guests.remove(i)),
            Ok((n, file)) => {
                g.said.extend_from_slice(&part[..n]);
                g.file = file.or(g.file.take());
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => return,
            Err(_) => return drop(self.guests.remove(i)),
        }
        if !g.said.contains(&b'\n') {
            if g.said.len() > 1 << 16 {
                self.guests.remove(i);
            }
            return;
        }
        let g = self.guests.remove(i);
        let word: Value = serde_json::from_slice(&g.said).unwrap_or_default();
        let _ = g.s.set_nonblocking(false);
        let _ = g.s.set_write_timeout(Some(Duration::from_millis(200)));
        let answer = |text: String| drop((&g.s).write_all(format!("{text}\n").as_bytes()));
        match word["ask"].as_str() {
            Some("take") => match g.file {
                _ if self.window.is_some() => answer("this terminal is in another window".into()),
                Some(file) if is_terminal(file.as_raw_fd()) => {
                    answer("ok".into());
                    let _ = g.s.set_nonblocking(true);
                    self.taken(file, g.s, word);
                }
                _ => answer("this is no terminal".into()),
            },
            Some("state") => answer(self.state()),
            // Only for the desktop it is on: another one of the same user has crossings of its own.
            Some("hold")
                if self
                    .window
                    .as_ref()
                    .is_some_and(|w| w.about["env"]["WAYLAND_DISPLAY"] != word["on"] || !w.about["live"].is_null()) =>
            {
                answer("not here".into())
            }
            Some("hold") => {
                let long = word["seconds"].as_u64().unwrap_or(60).min(3600);
                self.until = Some(Instant::now() + Duration::from_secs(long));
                (self.crossing, self.overtaken) = (word["crossing"].as_u64().unwrap_or(0), self.window.is_none());
                answer(self.state());
                if self.window.is_some() && word["name"] == true {
                    self.name(true);
                }
            }
            Some("leave") => {
                if let Some(w) = &mut self.window {
                    let _ = w.half.write_all(b"end 0\n");
                }
                // At once, and not only when that has gone: the next window may come before.
                self.lost();
                answer("ok".into());
            }
            // The crossing is over. One without a window has until then to get one.
            Some("free") => {
                if self.window.is_some() && word["crossing"].as_u64().is_none_or(|c| c == self.crossing) {
                    self.until = None;
                    self.name(false);
                }
                answer(self.state());
            }
            Some("offer") if self.window.is_none() => {
                self.offered = true;
                self.until =
                    Some(Instant::now() + Duration::from_secs(word["seconds"].as_u64().unwrap_or(60).min(3600)));
                let _ = crate::util::write(&self.path.with_extension("offered"), "");
                answer("ok".into());
            }
            // With a window it ends as soon as that does.
            Some("end") => {
                self.until = None;
                answer("ok".into());
            }
            _ => answer("not understood".into()),
        }
    }
    fn state(&self) -> String {
        let group = unsafe { libc::tcgetpgrp(self.inside.as_raw_fd()) };
        let front = if group > 1 { group } else { self.shell };
        let runs = fs::read_to_string(format!("/proc/{front}/comm")).unwrap_or_default();
        let folder = [front, self.shell].iter().find_map(|p| fs::read_link(format!("/proc/{p}/cwd")).ok());
        let about = self.window.as_ref().map_or(Value::Null, |w| w.about.clone());
        // For so many ms, or false.
        let knows = self.window.as_ref().and_then(|w| w.knows).map(|t| t.elapsed().as_millis() as u64);
        json!({"id": self.id, "shell": self.shell, "runs": runs.trim(), "folder": folder, "began": self.began as u64,
            "window": self.window.is_some(), "knows": knows.map_or(json!(false), Value::from),
            "waits": self.until.is_some(), "crossing": self.crossing, "about": about,
            "size": [self.size.ws_col, self.size.ws_row, self.size.ws_xpixel, self.size.ws_ypixel]})
        .to_string()
    }

    // The end

    /// The shell has ended: what it said last, and the window goes with its number.
    fn finish(&mut self, child: &mut Child, part: &mut [u8]) -> i32 {
        // Others may go on writing in it; they are not waited for.
        let until = Instant::now() + Duration::from_millis(300);
        while Instant::now() < until
            && let Ok(Some(n)) = read(self.inside.as_raw_fd(), part)
        {
            self.tell(&part[..n]);
        }
        self.tell(&[]);
        let code = child.wait().ok().map_or(1, |s| s.code().unwrap_or(128 + s.signal().unwrap_or(0)));
        self.away();
        if let Some(w) = &mut self.window {
            let _ = w.half.write_all(format!("end {code}\n").as_bytes());
        }
        0
    }
    /// The window has gone and nobody is on the way: what Ghostty does with a shell of its own.
    fn hang_up(&mut self, child: &mut Child, part: &mut [u8]) -> i32 {
        self.away();
        if self.until.is_some() {
            crossing::nobody_came(&self.state());
        }
        let until = Instant::now() + Duration::from_secs(1);
        while matches!(child.try_wait(), Ok(None)) && Instant::now() < until {
            kill_group(self.shell, libc::SIGHUP);
            // It may have something to say before it goes, and must not wait for a reader. One
            // that never stops talking ("yes") hears of the end only when this one goes.
            while Instant::now() < until
                && let Ok(Some(_)) = read(self.inside.as_raw_fd(), part)
            {}
            std::thread::sleep(Duration::from_millis(10));
        }
        // Now the kernel hangs up on whatever is left.
        0
    }
    pub fn away(&self) {
        let _ = fs::remove_file(&self.path);
        let _ = fs::remove_file(self.path.with_extension("env"));
        let _ = fs::remove_file(self.path.with_extension("offered"));
    }
}

/// A window that has only just come has no rows and columns yet, and a program that is told so may
/// end (yazi does). Until it knows better, it is as large as the one before.
fn known(now: libc::winsize, before: libc::winsize) -> libc::winsize {
    if now.ws_col == 0 || now.ws_row == 0 { before } else { now }
}

fn dots(size: &libc::winsize) -> (usize, usize) {
    ((size.ws_xpixel / size.ws_col.max(1)) as usize, (size.ws_ypixel / size.ws_row.max(1)) as usize)
}

/// Takes the answer to `WELL` out, and says how much is left. None if it is not in there.
fn without(typed: &mut [u8]) -> Option<usize> {
    let at = typed.windows(IT_IS.len()).position(|t| t == IT_IS)?;
    typed.copy_within(at + IT_IS.len().., at);
    Some(typed.len() - IT_IS.len())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_window_without_a_size_yet_is_as_large_as_the_one_before() {
        let size = |cols, rows| libc::winsize { ws_col: cols, ws_row: rows, ws_xpixel: 0, ws_ypixel: 0 };
        let told = |now| {
            let s = super::known(now, size(80, 24));
            (s.ws_col, s.ws_row)
        };
        assert_eq!(told(size(0, 0)), (80, 24));
        assert_eq!(told(size(120, 0)), (80, 24));
        assert_eq!(told(size(120, 40)), (120, 40));
    }
    #[test]
    fn what_is_typed_beside_the_answer_of_a_terminal_stays() {
        let left = |typed: &str| {
            let mut t = typed.as_bytes().to_vec();
            super::without(&mut t).map(|n| String::from_utf8_lossy(&t[..n]).into_owned())
        };
        assert_eq!(left("\x1b[0n").as_deref(), Some(""));
        assert_eq!(left("l\x1b[0ns\r").as_deref(), Some("ls\r"));
        assert_eq!(left("\x1b[0n\x1b[0n").as_deref(), Some("\x1b[0n"), "the second is for a program that asked");
        assert_eq!(left("\x1b[A"), None, "a key");
    }
}
