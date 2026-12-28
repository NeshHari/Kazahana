//! Prints the list when it starts and whenever it changes, and has the small
//! pictures made, one after the other. In between it sleeps in poll(2) and costs
//! nothing. It is all one thread: each picture is made by a separate process, and
//! poll also waits for that to end.

use super::list::{List, Places};
use super::small;
use crate::util::kill_group;
use std::collections::HashSet;
use std::ffi::CString;
use std::io::{self, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::ptr;
use std::time::{Duration, Instant, SystemTime};

const QUIET: Duration = Duration::from_millis(150);
const AT_MOST: Duration = Duration::from_secs(1);
/// Between two lists while pictures are being made.
const APART: Duration = Duration::from_millis(400);
/// For one picture. Every step of it has a shorter limit (small.rs).
const LONGEST: Duration = Duration::from_secs(30);

struct Eyes {
    fd: OwnedFd,
    within: Vec<i32>,
    /// An existing folder, and the name in it that leads to a missing one.
    before: Vec<(i32, Vec<u8>)>,
}
impl Eyes {
    fn on(folders: &[PathBuf]) -> io::Result<Eyes> {
        let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC | libc::IN_NONBLOCK) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        let mut eyes = Eyes { fd: unsafe { OwnedFd::from_raw_fd(fd) }, within: vec![], before: vec![] };
        for folder in folders {
            match eyes.add(folder) {
                Some(wd) => eyes.within.push(wd),
                None => eyes.wait_for(folder),
            }
        }
        Ok(eyes)
    }
    fn add(&self, dir: &Path) -> Option<i32> {
        let path = CString::new(dir.as_os_str().as_bytes()).ok()?;
        let what = libc::IN_CREATE
            | libc::IN_CLOSE_WRITE
            | libc::IN_MOVED_TO
            | libc::IN_MOVED_FROM
            | libc::IN_DELETE
            | libc::IN_DELETE_SELF
            | libc::IN_MOVE_SELF
            | libc::IN_ONLYDIR;
        Some(unsafe { libc::inotify_add_watch(self.fd.as_raw_fd(), path.as_ptr(), what) }).filter(|w| *w >= 0)
    }
    /// Watches the nearest folder above a missing one, for the next one down to be made.
    fn wait_for(&mut self, missing: &Path) {
        let mut below = missing;
        while let (Some(up), Some(name)) = (below.parent(), below.file_name()) {
            if let Some(wd) = self.add(up) {
                return self.before.push((wd, name.as_bytes().to_vec()));
            }
            below = up;
        }
    }
    /// Reads all events, and returns whether any of them matters.
    fn changed(&self) -> bool {
        let mut buf = [0u64; 1024];
        let head = size_of::<libc::inotify_event>();
        let mut matters = false;
        loop {
            let n = unsafe { libc::read(self.fd.as_raw_fd(), buf.as_mut_ptr().cast(), size_of_val(&buf)) };
            if n <= 0 {
                return matters;
            }
            let bytes = unsafe { std::slice::from_raw_parts(buf.as_ptr().cast::<u8>(), n as usize) };
            let mut at = 0;
            while at + head <= bytes.len() {
                let e: libc::inotify_event = unsafe { ptr::read_unaligned(bytes[at..].as_ptr().cast()) };
                let name = bytes[at + head..at + head + e.len as usize].split(|c| *c == 0).next().unwrap_or(&[]);
                at += head + e.len as usize;
                // Without a name it is about the folder itself: gone, or moved.
                matters |= name.is_empty()
                    || self.before.iter().any(|(wd, n)| *wd == e.wd && n == name)
                    || self.within.contains(&e.wd) && !name.starts_with(b".");
            }
        }
    }
}

/// A picture that is being made, in its own process group so that all of it can be
/// killed at once.
struct Making {
    child: Child,
    key: String,
    until: Instant,
}
impl Making {
    fn start(path: &Path, key: &str) -> io::Result<Making> {
        let mut c = Command::new("/proc/self/exe");
        c.args(["shelf", "make"])
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .process_group(0);
        Ok(Making { child: small::humble(&mut c).spawn()?, key: key.to_string(), until: Instant::now() + LONGEST })
    }
    /// Its stdout. Nothing is written there: it closes when the process ends.
    fn end(&self) -> i32 {
        self.child.stdout.as_ref().map_or(-1, |o| o.as_raw_fd())
    }
}
impl Drop for Making {
    fn drop(&mut self) {
        kill_group(self.child.id() as i32, libc::SIGKILL);
        let _ = self.child.wait();
    }
}

struct Shelf<'a> {
    places: &'a Places,
    list: List,
    read_at: SystemTime,
    said: String,
    /// When the list may be said again, if a new picture is waiting for that.
    say_at: Option<Instant>,
    said_at: Option<Instant>,
    making: Option<Making>,
    /// Keys of pictures that failed, where not even that could be saved. Not tried again.
    hopeless: HashSet<String>,
    clean: bool,
}
impl Shelf<'_> {
    fn new(places: &Places) -> Shelf<'_> {
        let read_at = SystemTime::now();
        Shelf {
            places,
            list: places.read(),
            read_at,
            said: String::new(),
            say_at: None,
            said_at: None,
            making: None,
            hopeless: HashSet::new(),
            clean: false,
        }
    }
    fn read(&mut self) {
        self.read_at = SystemTime::now();
        self.list = self.places.read();
        self.clean = false;
        // Nobody needs the picture of a file that went or was written anew.
        self.making.take_if(|m| self.list.items.iter().all(|i| i.key.as_ref() != Some(&m.key)));
    }
    /// `again`: also if nothing has changed.
    fn say(&mut self, again: bool) -> io::Result<()> {
        self.say_at = None;
        let line = self.list.line();
        if again || line != self.said {
            let mut out = io::stdout().lock();
            writeln!(out, "{line}")?;
            out.flush()?;
            self.said = line;
        }
        Ok(())
    }
    /// Starts the next picture, the newest first. When none is left, cleans the cache.
    fn go_on(&mut self) {
        while self.making.is_none() {
            let next = self.list.items.iter().filter(|i| !i.done && small::can(i.what, &i.ext));
            let Some((path, key)) =
                next.filter_map(|i| Some((&i.path, i.key.as_ref()?))).find(|(_, k)| !self.hopeless.contains(*k))
            else {
                break;
            };
            match Making::start(path, key) {
                Ok(m) => self.making = Some(m),
                Err(_) => drop(self.hopeless.insert(key.clone())),
            }
        }
        if self.making.is_none() && !self.clean {
            let keys = self.list.items.iter().filter_map(|i| i.key.as_deref()).collect();
            small::clean(&self.places.cache, &keys, self.read_at);
            self.clean = true;
        }
    }
    /// The process has ended, or is out of time: takes over its result.
    fn made(&mut self, m: Making) {
        let key = m.key.clone();
        drop(m);
        let cache = &self.places.cache;
        if small::known(cache, &key).is_none() {
            // It failed, or took too long: save what is known without a picture.
            let seen = self
                .list
                .items
                .iter()
                .find(|i| i.key.as_deref() == Some(&key))
                .map(|i| i.seen.clone())
                .unwrap_or_default();
            if small::remember(cache, &key, &seen).is_err() {
                self.hopeless.insert(key.clone());
            }
        }
        for i in self.list.items.iter_mut().filter(|i| i.key.as_deref() == Some(&key)) {
            i.recall(cache);
        }
        let now = Instant::now();
        self.say_at.get_or_insert(self.said_at.map_or(now, |t| now.max(t + APART)));
    }
}

/// Reads stdin: whether it says "look", or None when it is closed.
fn asked(rest: &mut Vec<u8>) -> Option<bool> {
    let mut part = [0u8; 256];
    let n = io::stdin().lock().read(&mut part).unwrap_or(0);
    if n == 0 {
        return None;
    }
    rest.extend_from_slice(&part[..n]);
    let mut look = false;
    while let Some(end) = rest.iter().position(|b| *b == b'\n') {
        look |= rest.drain(..=end).collect::<Vec<_>>().trim_ascii() == b"look";
    }
    Some(look)
}

pub fn run(places: &Places) -> io::Result<()> {
    // It ends with the island, even if that is killed.
    unsafe { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) };
    // Watch first, then read the list, so that no change is missed in between.
    let mut eyes = Eyes::on(&places.all())?;
    let mut shelf = Shelf::new(places);
    shelf.say(true)?;
    let mut heard = vec![];
    // When the first and the last change came that the list does not show yet.
    let mut new: Option<(Instant, Instant)> = None;
    loop {
        shelf.go_on();
        let read_at = new.map(|(first, last)| (last + QUIET).min(first + AT_MOST));
        if shelf.making.is_none() && shelf.say_at.is_some() {
            shelf.say_at = Some(Instant::now());
        }
        let next = [read_at, shelf.say_at, shelf.making.as_ref().map(|m| m.until)].into_iter().flatten().min();
        // Rounded up, or it would wake a little too early and spin.
        let wait = next.map_or(-1, |t| t.saturating_duration_since(Instant::now()).as_micros().div_ceil(1000) as i32);
        let fds = [eyes.fd.as_raw_fd(), 0, shelf.making.as_ref().map_or(-1, Making::end)];
        let mut fds = fds.map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 });
        if unsafe { libc::poll(fds.as_mut_ptr(), 3, wait) } < 0 {
            let e = io::Error::last_os_error();
            if e.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Err(e);
        }
        let now = Instant::now();
        if fds[0].revents != 0 && eyes.changed() {
            new = Some((new.map_or(now, |(first, _)| first), now));
        }
        if fds[1].revents != 0 {
            match asked(&mut heard) {
                None => return Ok(()),
                Some(true) => {
                    shelf.read();
                    shelf.say(true)?;
                }
                Some(false) => {}
            }
        }
        if (fds[2].revents != 0 || shelf.making.as_ref().is_some_and(|m| m.until <= now))
            && let Some(m) = shelf.making.take()
        {
            shelf.made(m);
        }
        if new.is_some_and(|(first, last)| (last + QUIET).min(first + AT_MOST) <= now) {
            new = None;
            // There may be folders now that were not there before.
            eyes = Eyes::on(&places.all())?;
            shelf.read();
            shelf.say(false)?;
        }
        if shelf.say_at.is_some_and(|t| t <= now) {
            shelf.say(false)?;
            shelf.said_at = Some(now);
        }
    }
}
