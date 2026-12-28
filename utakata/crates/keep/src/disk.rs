//! The disk. One thread writes, so that typing never waits for it. It gathers changes for a quarter
//! of a second, writes them to a temporary file, syncs that, and swaps it with the old file in one
//! step. Then it looks at the file it got back: if that is not the one it knew, another program
//! wrote in between, and that text is kept too.
//!
//! `Shared` is what both sides know. It is locked only for a moment, never while waiting for the
//! disk.
//!
//! This file holds the state and the thread with its turns, the past and `.utakata/about`. Files as
//! such are in `disk/files.rs`, and one note is saved, renamed and moved in `disk/swap.rs`.
mod files;
mod swap;
pub mod typed;

use crate::{Id, about::About, past};
#[cfg(test)]
pub use files::UNABLE;
use files::sync_dir;
pub use files::{Dirs, Place, Stamp, in_use, left_behind, lock, make, stamp, write_new};
use rustix::io::Errno;
#[cfg(test)]
use std::path::Path;
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    ffi::OsString,
    fs::{self, File as Handle},
    io::{self, Read},
    os::{
        fd::OwnedFd,
        unix::fs::{MetadataExt, OpenOptionsExt},
    },
    path::PathBuf,
    sync::{Arc, Condvar, Mutex, MutexGuard},
    time::{Duration, Instant},
};
use swap::Saved;

const QUIET: Duration = Duration::from_millis(250);
const LATEST: Duration = Duration::from_millis(600);
/// A file is renamed when its title has not changed for this long.
const NAMED: Duration = Duration::from_secs(3);
const AGAIN: Duration = Duration::from_secs(2);
/// A file that others are writing is left alone until it has not changed for this long.
const STEADY: Duration = Duration::from_millis(150);
/// The old file is kept at least this long after the swap. While some program still has it open for
/// writing, the wait doubles each time.
const RETIRED: Duration = Duration::from_secs(1);
const SELDOM: Duration = Duration::from_secs(60);
pub const MINUTE: u64 = 60_000;

/// What is known about a note's file.
#[derive(Clone, Debug)]
pub struct Known {
    pub place: Place,
    /// `None` while there is no file yet.
    pub name: Option<OsString>,
    pub seen: Option<Stamp>,
    /// The text in the file, if it differs from the note's.
    pub base: Option<Arc<str>>,
    /// The text in the file before we last wrote it.
    pub before: Option<Arc<str>>,
    /// `before` was used for the last join. Never twice in a row, or two programs that write at
    /// once would go on for ever.
    pub used: bool,
    /// When the text in the file was written.
    pub at: u64,
    /// We wrote the text in the file, nobody else.
    pub own: bool,
    pub crlf: bool,
    /// Why this file is read-only.
    pub fixed: Option<&'static str>,
    pub missing: Option<Instant>,
    /// Counts up when any of this is changed outside the writer's thread.
    pub turn: u64,
    /// When a version last went into the past.
    pub last_past: u64,
}
impl Known {
    pub fn new(place: Place, at: u64) -> Known {
        Known {
            place,
            name: None,
            seen: None,
            base: Some("".into()),
            before: None,
            used: false,
            at,
            own: true,
            crlf: false,
            fixed: None,
            missing: None,
            turn: 0,
            last_past: at,
        }
    }
}

pub struct Dirty {
    pub text: String,
    pub at: u64,
    pub first: Instant,
    pub last: Instant,
}
pub struct Record {
    pub id: Id,
    pub at: u64,
    pub what: u8,
    pub text: Arc<str>,
}
/// Another program changed the note. `theirs` is what the text began as and what they wrote, if
/// that is no longer in the file.
pub struct Clash {
    pub id: Id,
    pub theirs: Option<(Arc<str>, String)>,
}
struct Retired {
    id: Id,
    path: PathBuf,
    stamp: Stamp,
    base: Arc<str>,
    due: Instant,
    wait: Duration,
}

#[derive(Default)]
pub struct Shared {
    pub known: HashMap<Id, Known>,
    pub names: HashMap<(Place, OsString), Id>,
    /// Files that cannot be read, so neither their notes nor the files they name are known.
    pub unread: BTreeSet<(Place, OsString)>,
    pub dirty: HashMap<Id, Dirty>,
    pub records: Vec<Record>,
    pub about: About,
    pub about_dirty: bool,
    pub about_seen: Option<Stamp>,
    /// Another program wrote `.utakata/about`: slots, order and so on are to be read again.
    pub about_new: bool,
    renames: HashMap<Id, Instant>,
    retired: Vec<Retired>,
    /// To be deleted once the note is on the disk, if the file has not changed since it was read.
    pub unlink: Vec<(Id, PathBuf, Stamp)>,
    /// Other files to be synced.
    pub sync: Vec<PathBuf>,
    pub sync_dirs: bool,
    /// A note was deleted for good. That has to be synced too, or it comes back after a power cut.
    sync_gone: bool,
    pub clashes: Vec<Clash>,
    /// Not to be written until the clash is settled.
    pub held: HashSet<Id>,
    pub wake_at: Option<Instant>,
    pub trouble: Option<String>,
    /// Tidy as of this time, keeping the files that the notes name.
    pub tidy: Option<(u64, HashSet<String>)>,
    failed: Option<Instant>,
    asked: u64,
    done: u64,
    /// The folder is gone. Nothing tells when it comes back, so we keep looking for it.
    pub gone: bool,
    /// Shutting down: nothing waits for its time any more.
    pub closing: bool,
    stop: bool,
    /// For file systems that cannot swap two files.
    pub plain: bool,
    /// What another program does between the check and the swap.
    #[cfg(test)]
    pub meanwhile: Option<Box<dyn FnMut(&Path) + Send>>,
}

impl Shared {
    /// This note is not all on the disk yet, or what others wrote is not joined yet.
    fn open(&self, id: &str) -> bool {
        self.dirty.contains_key(id) || self.held.contains(id) || self.clashes.iter().any(|c| c.id == id)
    }
}

pub struct Disk {
    pub dirs: Dirs,
    shared: Mutex<Shared>,
    more: Condvar,
    finished: Condvar,
    bell: OwnedFd,
    /// Where what was typed waits until it is saved.
    typed: Option<PathBuf>,
}

/// The note was saved, but its earlier version was not.
fn no_past(e: io::Error) -> io::Error {
    let why = match Errno::from_io_error(&e) {
        Some(Errno::NOSPC | Errno::DQUOT) => "The disk is full".into(),
        Some(Errno::ROFS | Errno::ACCESS | Errno::PERM) => "The folder .utakata/past is read-only".into(),
        _ => e.to_string(),
    };
    io::Error::new(
        e.kind(),
        format!("{why}. What you write is saved, but how it was before waits in .utakata/tmp until it can be stored"),
    )
}
/// Whether that is what went wrong. No other error here carries a text of its own.
fn is_past(e: &io::Error) -> bool {
    e.get_ref().is_some()
}

/// The error in words for the user.
pub fn say(e: &io::Error) -> String {
    match Errno::from_io_error(e) {
        _ if is_past(e) => e.to_string(),
        Some(Errno::NOSPC | Errno::DQUOT) => "The disk is full. What you write is not saved until there is room".into(),
        Some(Errno::ROFS | Errno::ACCESS | Errno::PERM) => "The folder with the notes is read-only".into(),
        _ if e.kind() == io::ErrorKind::NotFound => "The folder with the notes is gone".into(),
        _ => format!("The notes could not be saved: {e}"),
    }
}

impl Disk {
    pub fn new(dirs: Dirs, bell: OwnedFd, typed: Option<PathBuf>) -> Disk {
        Disk { dirs, shared: Mutex::default(), more: Condvar::new(), finished: Condvar::new(), bell, typed }
    }
    pub fn lock(&self) -> MutexGuard<'_, Shared> {
        lock(&self.shared)
    }
    /// Wakes the writer.
    pub fn nudge(&self) {
        self.more.notify_one()
    }
    /// Tells the caller to `look`.
    pub fn ring(&self) {
        let _ = rustix::io::write(&self.bell, &1u64.to_ne_bytes());
    }
    pub fn quiet(&self) {
        let _ = rustix::io::read(&self.bell, &mut [0u8; 8]);
    }

    /// Returns when everything that can be written is.
    pub fn flush(&self) {
        let mut s = self.lock();
        s.asked += 1;
        let n = s.asked;
        self.more.notify_one();
        while s.done < n && !s.stop {
            s = self.finished.wait(s).unwrap_or_else(|e| e.into_inner())
        }
    }
    pub fn stop(&self) {
        self.lock().stop = true;
        self.more.notify_one()
    }

    pub fn run(&self) {
        let mut typed = self.typed.clone().map(typed::Typed::new);
        let mut s = self.lock();
        loop {
            if let Some(t) = &mut typed {
                let new = t.news(&s);
                if !new.is_empty() {
                    drop(s);
                    t.write(new);
                    s = self.lock();
                }
            }
            if s.stop {
                return;
            }
            let now = Instant::now();
            let hurry = s.asked > s.done;
            if s.wake_at.is_some_and(|t| t <= now) {
                s.wake_at = None;
                self.ring()
            }
            if s.gone {
                drop(s);
                let back = self.dirs.there();
                s = self.lock();
                if back && std::mem::take(&mut s.gone) {
                    self.ring()
                }
            }
            let work = s.about_dirty
                || s.sync_dirs
                || s.sync_gone
                || !s.records.is_empty()
                || s.unlink.iter().any(|u| !s.open(&u.0))
                || !s.sync.is_empty()
                || s.tidy.is_some();
            let held = |id: &Id| s.held.contains(id);
            let mut due: Vec<Instant> =
                s.dirty.iter().filter(|d| !held(d.0)).map(|(_, d)| (d.last + QUIET).min(d.first + LATEST)).collect();
            due.extend(s.renames.values().chain(s.retired.iter().map(|r| &r.due)));
            if work {
                due.push(now)
            }
            let mut next = due.into_iter().min();
            if let Some(f) = s.failed {
                next = next.map(|n| n.max(f + AGAIN))
            }
            if !hurry && next.is_none_or(|n| n > now) {
                // Something was typed while the last was written.
                if typed.as_ref().is_some_and(|t| t.behind(&s)) {
                    continue;
                }
                let next = [next, s.wake_at, s.gone.then(|| now + AGAIN)].into_iter().flatten().min();
                s = match next {
                    Some(n) => self
                        .more
                        .wait_timeout(s, n.saturating_duration_since(now))
                        .map(|r| r.0)
                        .unwrap_or_else(|e| e.into_inner().0),
                    None => self.more.wait(s).unwrap_or_else(|e| e.into_inner()),
                };
                continue;
            }
            let asked = s.asked;
            drop(s);
            let went = self.pass(hurry);
            s = self.lock();
            let trouble = went.as_ref().err().map(say);
            s.failed = trouble.is_some().then(Instant::now);
            if s.trouble != trouble {
                s.trouble = trouble;
                self.ring()
            }
            if s.trouble.is_none()
                && let Some((now, named)) = s.tidy.take()
            {
                drop(s);
                // An error here is not shown: what cannot be tidied now is tidied the next time.
                let _ = self.tidy(now, &named);
                s = self.lock();
            }
            if hurry {
                s.done = asked;
                self.finished.notify_all()
            }
        }
    }

    /// Goes on after an error: one bad file must not keep the others from the disk.
    fn pass(&self, hurry: bool) -> io::Result<()> {
        let mut wrong = Ok(());
        // An unsaved note is worse than an unsaved past, so that error is the one reported.
        let mut note = |r: io::Result<()>| {
            if match &wrong {
                Ok(()) => true,
                Err(e) => is_past(e) && r.as_ref().is_err_and(|e| !is_past(e)),
            } {
                wrong = r
            }
        };
        {
            let s = self.lock();
            if s.dirty.is_empty()
                && s.records.is_empty()
                && !s.about_dirty
                && !s.sync_dirs
                && !s.sync_gone
                && s.unlink.is_empty()
                && s.sync.is_empty()
                && s.retired.is_empty()
                && s.renames.is_empty()
            {
                return Ok(());
            }
        }
        let was = self.dirs.which();
        self.dirs.ready()?;
        // Another folder in its place has other notes.
        if self.dirs.which() != was {
            self.ring()
        }
        let records = std::mem::take(&mut self.lock().records);
        let mut left = vec![];
        for r in records {
            if let Err(e) = self.remember(&r) {
                note(Err(no_past(e)));
                left.push(r)
            }
        }
        self.lock().records.splice(..0, left);
        note(self.save_about());
        let now = Instant::now();
        let due: Vec<Id> = {
            let s = self.lock();
            s.dirty
                .iter()
                .filter(|(i, d)| !s.held.contains(*i) && (hurry || (d.last + QUIET).min(d.first + LATEST) <= now))
                .map(|(i, _)| i.clone())
                .collect()
        };
        for id in &due {
            let r = self.save(id);
            if let Ok(Saved::Clash) = r {
                self.ring()
            }
            note(r.map(|_| ()));
        }
        let files = std::mem::take(&mut self.lock().sync);
        for f in files {
            match Handle::open(&f) {
                Ok(h) => note(h.sync_all()),
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => note(Err(e)),
            }
        }
        let mut s = self.lock();
        let names: Vec<Id> = s.renames.iter().filter(|(_, t)| hurry || **t <= now).map(|(i, _)| i.clone()).collect();
        for id in names {
            s.renames.remove(&id);
            note(self.rename(&mut s, &id))
        }
        let (dirs, gone) = (std::mem::take(&mut s.sync_dirs), std::mem::take(&mut s.sync_gone));
        drop(s);
        if gone {
            for d in [&self.dirs.tmp, &self.dirs.past] {
                note(sync_dir(d))
            }
        }
        if dirs {
            for d in [&self.dirs.top, &self.dirs.thrown] {
                note(sync_dir(d))
            }
            if self.dirs.files.is_dir() {
                note(sync_dir(&self.dirs.files))
            }
        }
        // Deletes only what is safe elsewhere by now.
        let mut s = self.lock();
        if wrong.is_ok() {
            let (keep, go): (Vec<_>, Vec<_>) = std::mem::take(&mut s.unlink)
                .into_iter()
                .partition(|(id, ..)| s.open(id) || s.records.iter().any(|r| r.id == *id));
            s.unlink = keep;
            for (_, p, was) in go {
                let mine =
                    s.known.values().any(|k| k.name.as_ref().is_some_and(|n| self.dirs.of(k.place).join(n) == p));
                if !mine && stamp(&p).is_ok_and(|t| t.same_text(&was)) {
                    let _ = fs::remove_file(&p);
                    s.sync_dirs = true;
                }
            }
        }
        let retired = std::mem::take(&mut s.retired);
        // Until the earlier version is in the past, the old file is the only copy.
        let only = |s: &Shared, r: &Retired| s.records.iter().any(|x| Arc::ptr_eq(&x.text, &r.base));
        for r in retired {
            if (s.closing || r.due <= now) && !only(&s, &r) { self.retire(&mut s, r) } else { s.retired.push(r) }
        }
        wrong
    }

    /// Stores a version, or keeps it for another try. Until then the old file stays in `tmp`.
    fn remember_or_wait(&self, r: Record) -> io::Result<()> {
        // In order: if one of this note is waiting, this one waits behind it.
        let wait = self.lock().records.iter().any(|x| x.id == r.id);
        let done = if wait { Ok(()) } else { self.remember(&r).map_err(no_past) };
        if wait || done.is_err() {
            let mut s = self.lock();
            if !s.records.iter().any(|x| Arc::ptr_eq(&x.text, &r.text)) {
                s.records.push(r)
            }
        }
        done
    }

    /// Adds one version to the past.
    fn remember(&self, r: &Record) -> io::Result<()> {
        let folder = self.dirs.past_of(&r.id);
        make(&folder)?;
        let alone = self.dirs.alone()?;
        let path = folder.join(&self.dirs.machine);
        // One handle for reading and writing: a length counted in this file must not be used in
        // another.
        let mut f =
            fs::OpenOptions::new().create(true).truncate(false).read(true).write(true).mode(0o600).open(&path)?;
        let mut bytes = vec![];
        f.read_to_end(&mut bytes)?;
        let mut what = 0;
        let (whole, before) = past::read(&bytes, |p| what = p.what);
        // The same text again is stored only if its flags say something new.
        if before.as_deref() == Some(&*r.text) && what & r.what == r.what {
            return Ok(());
        }
        let mut out = vec![];
        past::write(before.as_deref(), r.at, r.what, &r.text, &mut out);
        #[cfg(test)]
        if let Some(f) = &mut self.lock().meanwhile {
            f(&path)
        }
        // Cuts off a piece left half written by a power cut.
        if whole < bytes.len() {
            f.set_len(whole as u64)?
        }
        use std::os::unix::fs::FileExt;
        if let Err(e) = f.write_all_at(&out, whole as u64) {
            let _ = f.set_len(whole as u64);
            return Err(e);
        }
        f.sync_all()?;
        if bytes.is_empty() {
            sync_dir(&folder)?;
            sync_dir(&self.dirs.past)?
        }
        // Another file has taken this one's place meanwhile: add the version to that one too.
        let still = fs::metadata(&path)
            .is_ok_and(|now| f.metadata().is_ok_and(|m| (m.dev(), m.ino()) == (now.dev(), now.ino())));
        drop(alone);
        if still { Ok(()) } else { self.remember(r) }
    }

    pub fn about(&self) -> PathBuf {
        self.dirs.utakata.join("about")
    }

    /// Takes in what others wrote in `.utakata/about`. True if anything changed.
    pub fn read_about(&self, s: &mut Shared) -> bool {
        let now = stamp(&self.about()).ok();
        if now == s.about_seen {
            return false;
        }
        s.about_seen = now;
        fs::read(self.about()).is_ok_and(|b| s.about.join(About::read(&String::from_utf8_lossy(&b))))
    }

    fn save_about(&self) -> io::Result<()> {
        if !self.lock().about_dirty {
            return Ok(());
        }
        let _alone = self.dirs.alone()?;
        let text = {
            let mut s = self.lock();
            if self.read_about(&mut s) {
                s.about_new = true;
                self.ring()
            }
            s.about_dirty = false;
            s.about.print()
        };
        let r = (|| {
            let tmp = self.dirs.beside("about");
            let r = write_new(&tmp, text.as_bytes(), None, None).and_then(|_| fs::rename(&tmp, self.about()));
            if r.is_err() {
                let _ = fs::remove_file(&tmp);
            }
            r?;
            sync_dir(&self.dirs.utakata)
        })();
        let mut s = self.lock();
        match r {
            Ok(()) => s.about_seen = stamp(&self.about()).ok(),
            Err(_) => s.about_dirty = true,
        }
        r
    }
}
