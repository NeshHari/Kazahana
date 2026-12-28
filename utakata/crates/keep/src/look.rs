//! What others do in the folder: another editor, git, Syncthing, another Utakata.
use crate::{
    Change, Id, Keep, Note,
    about::{About, Line},
    disk::{self, Known, Place, Record, Shared, Stamp},
    merge::merge,
    name, past, put,
};
use rustix::{
    event::{EventfdFlags, epoll, eventfd},
    fs::inotify::{self, ReadFlags, WatchFlags},
    io::Errno,
};
use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    ffi::{OsStr, OsString},
    fs,
    io::{self, Read},
    mem::MaybeUninit,
    os::{
        fd::{AsFd, BorrowedFd, OwnedFd},
        unix::ffi::OsStrExt,
    },
    path::Path,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// Editors delete a file and put a new one there, so a note counts as gone only after this long.
const GONE: Duration = Duration::from_millis(400);

/// How long a copy put aside by Syncthing waits for the file that replaces it.
const ASIDE: Duration = Duration::from_secs(10);

pub struct Watch {
    all: OwnedFd,
    files: OwnedFd,
    here: Option<i32>,
    thrown: Option<i32>,
    utakata: Option<i32>,
}

#[derive(Default)]
struct Seen {
    names: BTreeSet<(Place, OsString)>,
    wrote: HashSet<(Place, OsString)>,
    all: bool,
    about: bool,
}

impl Watch {
    /// The watch, and the bell for the writer to ring.
    pub fn new() -> io::Result<(Watch, OwnedFd)> {
        let files = inotify::init(inotify::CreateFlags::NONBLOCK | inotify::CreateFlags::CLOEXEC)?;
        let bell = eventfd(0, EventfdFlags::NONBLOCK | EventfdFlags::CLOEXEC)?;
        let all = epoll::create(epoll::CreateFlags::CLOEXEC)?;
        epoll::add(&all, &files, epoll::EventData::new_u64(0), epoll::EventFlags::IN)?;
        epoll::add(&all, &bell, epoll::EventData::new_u64(1), epoll::EventFlags::IN)?;
        Ok((Watch { all, files, here: None, thrown: None, utakata: None }, bell))
    }

    /// Watches what is not watched yet. If that was anything, returns true: then everything has to
    /// be read again.
    fn renew(&mut self, d: &disk::Dirs) -> bool {
        let mut new = false;
        for (w, path) in [(&mut self.here, &d.top), (&mut self.thrown, &d.thrown), (&mut self.utakata, &d.utakata)] {
            if w.is_none() {
                let f = WatchFlags::CLOSE_WRITE
                    | WatchFlags::MOVED_FROM
                    | WatchFlags::MOVED_TO
                    | WatchFlags::DELETE
                    | WatchFlags::CREATE
                    | WatchFlags::DELETE_SELF
                    | WatchFlags::MOVE_SELF
                    | WatchFlags::ONLYDIR;
                *w = inotify::add_watch(&self.files, path, f).ok();
                new |= w.is_some();
            }
        }
        new
    }

    /// Another folder has taken the place of this one.
    fn leave(&mut self) {
        for w in [&mut self.here, &mut self.thrown, &mut self.utakata] {
            if let Some(w) = w.take() {
                let _ = inotify::remove_watch(&self.files, w);
            }
        }
    }

    fn read(&mut self, seen: &mut Seen) {
        let mut room = [MaybeUninit::<u8>::uninit(); 16 * 1024];
        let mut r = inotify::Reader::new(&self.files, &mut room);
        loop {
            let e = match r.next() {
                Ok(e) => e,
                Err(Errno::INTR) => continue,
                Err(_) => return,
            };
            let (f, w) = (e.events(), Some(e.wd()));
            if f.contains(ReadFlags::QUEUE_OVERFLOW) {
                seen.all = true;
                seen.about = true;
                continue;
            }
            if f.intersects(ReadFlags::IGNORED | ReadFlags::UNMOUNT | ReadFlags::DELETE_SELF | ReadFlags::MOVE_SELF) {
                for x in [&mut self.here, &mut self.thrown, &mut self.utakata] {
                    // The watch would otherwise go on at the place it was moved to.
                    if *x == w && w.is_some() {
                        if !f.contains(ReadFlags::IGNORED)
                            && let Some(w) = *x
                        {
                            let _ = inotify::remove_watch(&self.files, w);
                        }
                        *x = None
                    }
                }
                seen.all = true;
                continue;
            }
            let Some(n) = e.file_name() else { continue };
            let n = OsStr::from_bytes(n.to_bytes()).to_os_string();
            if w == self.utakata {
                seen.about |= n.as_bytes().starts_with(b"about")
            } else {
                let key = (if w == self.thrown { Place::Thrown } else { Place::Here }, n);
                if f.contains(ReadFlags::CLOSE_WRITE) {
                    seen.wrote.insert(key.clone());
                }
                seen.names.insert(key);
            }
        }
    }
}

/// Readable when `look` has something to report or `trouble` has changed.
impl AsFd for Keep {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.watch.all.as_fd()
    }
}

struct Found {
    place: Place,
    name: OsString,
    stamp: Stamp,
    text: String,
    crlf: bool,
    fixed: Option<&'static str>,
    at: u64,
}

fn read(place: Place, folder: &Path, name: &OsStr) -> io::Result<Option<Found>> {
    let path = folder.join(name);
    let link = fs::symlink_metadata(&path)?.is_symlink();
    // Checked before opening: a pipe would block for ever.
    if !fs::metadata(&path)?.is_file() {
        return Ok(None);
    }
    for last in [false, false, true] {
        let mut f = fs::File::open(&path)?;
        let m = f.metadata()?;
        if !m.is_file() {
            return Ok(None);
        }
        let mut b = Vec::with_capacity(m.len() as usize + 1);
        f.read_to_end(&mut b)?;
        if !last && Stamp::of(&f.metadata()?) != Stamp::of(&m) {
            continue;
        }
        let at = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64);
        // The folder shows the link itself, so its stamp is the one to compare.
        let stamp = if link { disk::stamp(&path)? } else { Stamp::of(&m) };
        let (mut text, fixed) = match String::from_utf8(b) {
            Ok(t) => (t, link.then_some("This note is a link to a file elsewhere, so it is read-only here")),
            Err(e) => (
                String::from_utf8_lossy(e.as_bytes()).into_owned(),
                Some("This file has characters Utakata cannot read, so it is read-only here"),
            ),
        };
        // If all lines end in `\r\n`, they do so again when it is saved.
        let ends = text.matches("\r\n").count();
        let crlf = fixed.is_none() && ends > 0 && ends == text.matches('\n').count();
        if crlf {
            text = text.replace("\r\n", "\n")
        }
        return Ok(Some(Found { place, name: name.into(), stamp, text, crlf, fixed, at }));
    }
    Ok(None)
}

fn list(folder: &Path) -> io::Result<Vec<OsString>> {
    let mut v = vec![];
    for e in fs::read_dir(folder)? {
        let n = e?.file_name();
        if name::is_note(&n) {
            v.push(n)
        }
    }
    Ok(v)
}

impl Keep {
    /// Takes in what others changed, and adds it to `news`.
    pub(crate) fn absorb(&mut self, everything: bool) -> io::Result<()> {
        let disk = self.disk.clone();
        disk.quiet();
        let mut seen = Seen { all: everything, about: everything, ..Seen::default() };
        self.watch.read(&mut seen);
        // A folder that is gone is not a folder without notes.
        if !disk.dirs.there() {
            if !std::mem::replace(&mut self.gone, true) {
                disk.lock().gone = true;
                disk.nudge()
            }
            return Ok(());
        }
        let was = std::mem::replace(&mut self.place, disk.dirs.which());
        if was != self.place {
            self.watch.leave()
        }
        // In another folder, a missing file was not deleted by anybody.
        let elsewhere = was.1 != self.place.1 && was != (0, 0);
        if std::mem::take(&mut self.gone) {
            seen.all = true;
            seen.about = true
        }
        if self.watch.renew(&disk.dirs) {
            seen.all = true;
            seen.about = true;
            self.watch.read(&mut seen)
        }
        let mut held = disk.lock();
        let s = &mut *held;
        if seen.about {
            self.about_clashes(s);
            s.about_new |= disk.read_about(s);
        }
        for c in std::mem::take(&mut s.clashes) {
            s.held.remove(&c.id);
            let Some(k) = s.known.get(&c.id) else { continue };
            match (c.theirs, &k.name) {
                (Some((base, text)), _) => self.join(s, &c.id, &base, &text),
                (None, Some(n)) => {
                    seen.names.insert((k.place, n.clone()));
                }
                // The name it wanted is taken: find out by whom.
                (None, None) => seen.all = true,
            }
        }
        for k in s.known.values() {
            if k.missing.is_some()
                && let Some(n) = &k.name
            {
                seen.names.insert((k.place, n.clone()));
            }
        }
        self.aside.retain(|(p, n), _| disk.dirs.of(*p).join(n).exists());
        seen.names.extend(self.aside.keys().cloned());
        if seen.all {
            for p in [Place::Here, Place::Thrown] {
                match list(disk.dirs.of(p)) {
                    Ok(v) => seen.names.extend(v.into_iter().map(|n| (p, n))),
                    Err(_) if p == Place::Thrown => {}
                    Err(e) => return Err(e),
                }
            }
            seen.names.extend(s.names.keys().cloned());
            s.unread.clear();
        }
        // Nothing tells when they can be read again, so they are tried each time.
        seen.names.extend(s.unread.iter().cloned());

        let (mut found, mut gone) = (vec![], BTreeMap::<Id, ()>::new());
        for key in &seen.names {
            self.see(s, key, seen.wrote.contains(key), &mut found, &mut gone)?
        }
        // Not one could be read: then it is the folder.
        if let Some(e) = self.failed.take()
            && found.is_empty()
            && s.known.is_empty()
        {
            return Err(e);
        }
        if !gone.is_empty() && !seen.all {
            // Perhaps it only has another name now.
            for p in [Place::Here, Place::Thrown] {
                for n in list(disk.dirs.of(p)).unwrap_or_default() {
                    let key = (p, n);
                    if !s.names.contains_key(&key) && !seen.names.contains(&key) {
                        self.see(s, &key, false, &mut found, &mut gone)?
                    }
                }
            }
        }
        // Files we named come first, so that the others get what is left over.
        found.sort_by_key(|f| (name::conflict(&f.name).is_some(), name::id_in(&f.name).is_none()));
        for f in found {
            self.take(s, f, &mut gone, everything)?
        }
        for (id, ()) in gone {
            if elsewhere { self.anew(s, &id) } else { self.missing(s, &id) }
        }
        let new = std::mem::take(&mut s.about_new);
        let work = !s.dirty.is_empty()
            || !s.records.is_empty()
            || !s.unlink.is_empty()
            || s.about_dirty
            || s.wake_at.is_some();
        drop(held);
        if new || !self.news.is_empty() {
            let other = self.arrange();
            if new {
                self.news.extend(other.into_iter().map(Change::Text))
            }
        }
        if work {
            disk.nudge()
        }
        Ok(())
    }

    fn see(
        &mut self,
        s: &mut Shared,
        key: &(Place, OsString),
        wrote: bool,
        found: &mut Vec<Found>,
        gone: &mut BTreeMap<Id, ()>,
    ) -> io::Result<()> {
        if !name::is_note(&key.1) {
            return Ok(());
        }
        s.unread.remove(key);
        let folder = self.disk.dirs.of(key.0);
        let owner = s.names.get(key).cloned();
        let there = match disk::stamp(&folder.join(&key.1)) {
            Ok(t) => t,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                if let Some(o) = owner {
                    gone.insert(o, ());
                }
                return Ok(());
            }
            Err(e) => {
                s.unread.insert(key.clone());
                self.failed.get_or_insert(e);
                return Ok(());
            }
        };
        if let Some(k) = owner.as_ref().and_then(|o| s.known.get_mut(o)) {
            if k.missing.take().is_some()
                && let Some(o) = &owner
            {
                s.held.remove(o);
            }
            if !wrote && k.seen == Some(there) {
                return Ok(());
            }
        }
        match read(key.0, folder, &key.1) {
            Ok(Some(f)) => found.push(f),
            Ok(None) => {
                if let Some(o) = owner {
                    gone.insert(o, ());
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                if let Some(o) = owner {
                    gone.insert(o, ());
                }
            }
            // One that cannot be read does not stop the others.
            Err(e) => {
                s.unread.insert(key.clone());
                if e.kind() != io::ErrorKind::PermissionDenied {
                    self.failed.get_or_insert(e);
                }
            }
        }
        Ok(())
    }

    /// Decides which note this file belongs to.
    fn take(&mut self, s: &mut Shared, f: Found, gone: &mut BTreeMap<Id, ()>, everything: bool) -> io::Result<()> {
        let key = (f.place, f.name.clone());
        if let Some(id) = s.names.get(&key).cloned() {
            self.update(s, &id, f);
            return Ok(());
        }
        let disk = self.disk.clone();
        let path = disk.dirs.of(f.place).join(&f.name);
        if let Some(right) = name::conflict(&f.name) {
            let owner = s
                .names
                .get(&(f.place, right.clone()))
                .cloned()
                .or_else(|| name::id_in(&right).filter(|i| s.known.contains_key(i)));
            if let Some(id) = owner {
                // Syncthing puts our own text aside first and then the other in its place. Until
                // that has happened, there is nothing to join.
                let disk_text = s
                    .known
                    .get(&id)
                    .and_then(|k| k.base.clone())
                    .or_else(|| self.note(&id).map(|n| n.text.as_str().into()));
                let since = *self.aside.entry(key.clone()).or_insert_with(Instant::now);
                if !everything && since.elapsed() < ASIDE && disk_text.as_deref() == Some(&f.text) {
                    return Ok(());
                }
                self.aside.remove(&key);
                self.beside(s, &id, &f, path);
                return Ok(());
            }
            // Without its original, the copy is the note.
            if rustix::fs::renameat_with(
                rustix::fs::CWD,
                &path,
                rustix::fs::CWD,
                disk.dirs.of(f.place).join(&right),
                rustix::fs::RenameFlags::NOREPLACE,
            )
            .is_ok()
                && let Ok(Some(f)) = read(f.place, disk.dirs.of(f.place), &right)
            {
                return self.take(s, f, gone, everything);
            }
            return Ok(());
        }
        if let Some(id) = name::id_in(&f.name) {
            let Some(k) = s.known.get(&id).cloned() else {
                self.add(s, id, f);
                return Ok(());
            };
            if gone.remove(&id).is_some() || k.name.is_none() {
                self.moved(s, &id, f);
                return Ok(());
            }
            // Two files for one note: one machine renamed it or threw it away while another was
            // writing in it. One file stays, with both texts: the one that is not in the bin, else
            // the first by name, so that no two machines delete each other's.
            if (k.place, k.name.as_ref()) < (f.place, Some(&f.name)) {
                self.beside(s, &id, &f, path);
                return Ok(());
            }
            let old = Found {
                place: k.place,
                name: k.name.clone().unwrap_or_default(),
                stamp: k.seen.unwrap_or(f.stamp),
                text: self.note(&id).map(|n| n.text.clone()).unwrap_or_default(),
                crlf: false,
                fixed: k.fixed,
                at: k.at,
            };
            let path = disk.dirs.of(k.place).join(&old.name);
            self.moved(s, &id, f);
            self.beside(s, &id, &old, path);
            return Ok(());
        }
        // Moved by hand: the same text under another name.
        let same = gone
            .keys()
            .find(|i| {
                s.known.get(*i).is_some_and(|k| {
                    k.place == f.place
                        && match &k.base {
                            Some(b) => **b == *f.text,
                            None => self.note(i).is_some_and(|n| n.text == f.text),
                        }
                })
            })
            .cloned();
        if let Some(id) = same
            && !f.text.trim().is_empty()
        {
            gone.remove(&id);
            s.about.set(&id, |l| l.file = Some(f.name.clone()));
            s.about_dirty = true;
            self.moved(s, &id, f);
            return Ok(());
        }
        // Nearly always it is the id made from the name. Only without it all lines are gone through.
        let fits = |i: &Id, l: &Line| l.file.as_ref() == Some(&f.name) && name::is_id(i) && !s.known.contains_key(i);
        let lines = &s.about.lines;
        let usual = lines.get_key_value(&name::id_of(&f.name, 0)).filter(|(i, l)| fits(i, l));
        let known = usual.or_else(|| lines.iter().find(|(i, l)| fits(i, l))).map(|(i, _)| i.clone());
        let id = known.unwrap_or_else(|| {
            (0..).map(|n| name::id_of(&f.name, n)).find(|i| !s.known.contains_key(i)).unwrap_or_default()
        });
        if !self.reading && s.about.lines.get(&id).is_none_or(|l| l.file.as_ref() != Some(&f.name)) {
            // However old the file is, it has only come now.
            let from = s.about.rule.1.map(|_| clock());
            s.about.set(&id, |l| {
                l.file = Some(f.name.clone());
                l.made = l.made.or(Some(f.at));
                l.from = l.from.or(from)
            });
            s.about_dirty = true;
        }
        self.add(s, id, f);
        Ok(())
    }

    fn add(&mut self, s: &mut Shared, id: Id, f: Found) {
        let line = s.about.lines.get(&id).cloned().unwrap_or_default();
        let made = line.made.or_else(|| name::made(&id)).unwrap_or(f.at);
        s.names.insert((f.place, f.name.clone()), id.clone());
        s.known.insert(
            id.clone(),
            Known {
                name: Some(f.name),
                seen: Some(f.stamp),
                base: None,
                own: false,
                crlf: f.crlf,
                fixed: f.fixed,
                ..Known::new(f.place, f.at)
            },
        );
        let thrown = (f.place == Place::Thrown).then(|| line.thrown.unwrap_or_else(clock));
        if f.place == Place::Thrown && line.thrown.is_none() && !self.reading {
            s.about.set(&id, |l| l.thrown = thrown);
            s.about_dirty = true
        }
        let n = Note {
            id: id.clone(),
            text: f.text,
            made,
            changed: f.at,
            slot: None,
            locked: line.locked || f.fixed.is_some(),
            goes: None,
            thrown,
        };
        if thrown.is_some() {
            self.thrown.push(n)
        } else {
            self.notes.push(n);
            self.news.push(Change::Made(id))
        }
    }

    /// The note has this file now; it may have come out of the bin or gone into it.
    fn moved(&mut self, s: &mut Shared, id: &str, f: Found) {
        let Some(k) = s.known.get_mut(id) else { return };
        let from = k.place;
        if let Some(old) = k.name.replace(f.name.clone()) {
            s.names.remove(&(from, old));
        }
        (k.place, k.missing) = (f.place, None);
        s.names.insert((f.place, f.name.clone()), id.into());
        let to = f.place;
        self.update(s, id, f);
        if from == to {
            return;
        }
        let (a, b) =
            if to == Place::Here { (&mut self.thrown, &mut self.notes) } else { (&mut self.notes, &mut self.thrown) };
        let Some(i) = a.iter().position(|n| n.id == id) else { return };
        let mut n = a.remove(i);
        let line = s.about.lines.get(id).and_then(|l| l.thrown);
        n.thrown = (to == Place::Thrown).then(|| line.unwrap_or_else(clock));
        if n.thrown != line {
            s.about.set(id, |l| l.thrown = n.thrown);
            s.about_dirty = true
        }
        b.push(n);
        self.news.push(if to == Place::Here { Change::Made(id.into()) } else { Change::Gone(id.into()) });
    }

    fn find(&mut self, id: &str) -> Option<&mut Note> {
        self.notes.iter_mut().chain(self.thrown.iter_mut()).find(|n| n.id == id)
    }

    /// Sets a new text that the caller does not know of yet.
    fn retext(&mut self, id: &str, text: String, at: u64) {
        let Some(n) = self.find(id) else { return };
        let old = std::mem::replace(&mut n.text, text);
        n.changed = n.changed.max(at);
        let here = n.thrown.is_none();
        self.stale.borrow_mut().insert(id.into());
        if here {
            self.told.entry(id.into()).or_insert(old);
            self.news.push(Change::Text(id.into()));
        }
    }

    /// Others wrote the note's file.
    fn update(&mut self, s: &mut Shared, id: &str, f: Found) {
        s.held.remove(id);
        let Some(k) = s.known.get_mut(id) else { return };
        let Some(ours) = self.note(id).map(|n| n.text.clone()) else { return };
        let at_once = k.seen.replace(f.stamp).is_some_and(|s| f.stamp.at_once(&s)) && k.own;
        (k.missing, k.crlf) = (None, f.crlf);
        k.turn += 1;
        let was_fixed = std::mem::replace(&mut k.fixed, f.fixed).is_some();
        let base = k.base.take();
        let before = k.before.take();
        let old_at = std::mem::replace(&mut k.at, f.at);
        if f.fixed.is_some() != was_fixed {
            s.about_new = true
        }
        // The text is the same; ours is still to be written.
        if base.as_deref() == Some(f.text.as_str()) && f.fixed.is_none() {
            k.base = base;
            if ours == f.text {
                k.base = None;
                s.dirty.remove(id);
            } else if let Some(n) = self.note(id) {
                s.dirty.remove(id);
                put(s, n, None, n.changed)
            }
            return;
        }
        if ours == f.text && base.is_none() {
            return;
        }
        let start = if std::mem::replace(&mut k.own, false) { 0 } else { past::START };
        // They wrote at the same moment as we did, so they cannot have seen our text.
        let base = if at_once && before.is_some() {
            k.used = true;
            before
        } else {
            base
        };
        s.dirty.remove(id);
        if ours == f.text {
            return;
        }
        let changed = self.note(id).map_or(0, |n| n.changed);
        let mut keep = |at: u64, what: u8, text: &str| {
            if !text.trim().is_empty() {
                s.records.push(Record { id: id.into(), at, what, text: text.into() })
            }
        };
        match base {
            None => {
                keep(old_at, start, &ours);
                self.retext(id, f.text, f.at)
            }
            // A file that is not text cannot be joined: ours stays in the past.
            Some(_) if f.fixed.is_some() => {
                keep(changed, past::KEEP, &ours);
                self.retext(id, f.text, f.at)
            }
            Some(base) => {
                keep(old_at, past::KEEP | start, &base);
                // In this order: ours was not made from theirs.
                keep(changed, past::KEEP, &ours);
                keep(f.at, past::KEEP | past::ASIDE, &f.text);
                let both = merge(&base, &ours, &f.text);
                let differs = both != f.text;
                if both != ours {
                    self.retext(id, both, f.at)
                }
                if differs {
                    if let Some(k) = s.known.get_mut(id) {
                        k.base = Some(f.text.into())
                    }
                    if let Some(n) = self.note(id) {
                        put(s, n, None, n.changed)
                    }
                }
            }
        }
    }

    /// Joins a text that began as `base` and is in no file any more.
    fn join(&mut self, s: &mut Shared, id: &str, base: &str, theirs: &str) {
        let Some((ours, at)) = self.note(id).map(|n| (n.text.clone(), n.changed)) else { return };
        let start = if s.known.get(id).is_some_and(|k| k.own) { 0 } else { past::START };
        for (t, what) in [(&ours[..], start), (theirs, past::ASIDE)] {
            if !t.trim().is_empty() {
                s.records.push(Record { id: id.into(), at, what: past::KEEP | what, text: t.into() })
            }
        }
        let both = merge(base, &ours, theirs);
        if both == ours {
            return;
        }
        let Some(k) = s.known.get_mut(id) else { return };
        // A read-only file is never written; their text is in the past.
        if k.fixed.is_some() {
            return;
        }
        if k.base.is_none() {
            k.base = Some(ours.as_str().into())
        }
        k.turn += 1;
        self.retext(id, both, at);
        s.dirty.remove(id);
        if let Some(n) = self.note(id) {
            put(s, n, None, n.changed)
        }
    }

    /// A second file for the same note: from Syncthing, or a copy with the same id.
    fn beside(&mut self, s: &mut Shared, id: &str, f: &Found, path: std::path::PathBuf) {
        if f.fixed.is_some() || self.reading || s.unlink.iter().any(|u| u.1 == path && u.2 == f.stamp) {
            return;
        }
        // The last common version, if it is known; without one, no line counts as deleted.
        let (Some(n), Some(k)) = (self.note(id), s.known.get(id)) else { return };
        // A read-only note cannot take the text in: both files stay as they are.
        if k.fixed.is_some() {
            return;
        }
        let mut known: Vec<&str> = k.base.iter().map(|b| &**b).filter(|b| !b.is_empty()).collect();
        if k.own {
            known.extend(
                s.records
                    .iter()
                    .rev()
                    .filter(|r| r.id == id)
                    .take_while(|r| r.what & past::START == 0)
                    .map(|r| &*r.text),
            )
        }
        let base =
            past::beginning(&self.disk.dirs.past_of(id), &self.disk.dirs.machine, (&n.text, &f.text), &known, k.own)
                .unwrap_or_default();
        self.join(s, id, &base, &f.text);
        s.unlink.push((id.into(), path, f.stamp));
    }

    /// The note has no file in this folder yet, and gets one.
    fn anew(&mut self, s: &mut Shared, id: &str) {
        let Some(k) = s.known.get_mut(id) else { return };
        if let Some(name) = k.name.take() {
            s.names.remove(&(k.place, name));
        }
        (k.seen, k.missing, k.base) = (None, None, Some("".into()));
        k.turn += 1;
        s.held.remove(id);
        s.dirty.remove(id);
        s.about_dirty = true;
        if !self.reading
            && k.fixed.is_none()
            && let Some(n) = self.note(id)
        {
            put(s, n, None, n.changed)
        }
    }

    fn missing(&mut self, s: &mut Shared, id: &str) {
        let Some(k) = s.known.get_mut(id) else { return };
        let since = *k.missing.get_or_insert_with(Instant::now);
        if since.elapsed() < GONE {
            let t = since + GONE + Duration::from_millis(5);
            s.wake_at = Some(s.wake_at.map_or(t, |w| w.min(t)));
            s.held.insert(id.into());
            return;
        }
        let Some(name) = k.name.take() else { return };
        s.names.remove(&(k.place, name));
        s.held.remove(id);
        (k.seen, k.missing) = (None, None);
        k.turn += 1;
        let place = k.place;
        let unsaved = k.base.is_some();
        if !unsaved {
            k.base = Some("".into())
        }
        let Some(n) = self.note(id).cloned() else { return };
        if unsaved || self.reading {
            // It was being written in here, so it stays.
            s.dirty.remove(id);
            if !self.reading {
                put(s, &n, None, n.changed)
            }
            return;
        }
        if place == Place::Thrown || n.text.trim().is_empty() {
            self.thrown.retain(|n| n.id != id);
            self.notes.retain(|n| n.id != id);
            s.known.remove(id);
            s.dirty.remove(id);
            if place == Place::Here {
                self.news.push(Change::Gone(id.into()))
            }
            return;
        }
        // Deleted by others, on purpose or not: it goes to the bin.
        k.place = Place::Thrown;
        self.notes.retain(|n| n.id != id);
        let slot = n.slot;
        let n = Note { thrown: Some(clock()), slot: None, goes: None, ..n };
        s.about.set(id, |l| {
            l.thrown = n.thrown;
            l.slot = slot
        });
        s.about_dirty = true;
        put(s, &n, None, n.changed);
        self.thrown.push(n);
        self.told.remove(id);
        self.news.push(Change::Gone(id.into()));
    }

    /// Syncthing's conflict copies of `.utakata/about`: the later line of each note wins.
    fn about_clashes(&mut self, s: &mut Shared) {
        if self.reading {
            return;
        }
        for e in fs::read_dir(&self.disk.dirs.utakata).into_iter().flatten().flatten() {
            if name::conflict(&e.file_name()).is_none_or(|n| n != "about") {
                continue;
            }
            if let Ok(b) = fs::read(e.path()) {
                s.about_new |= s.about.join(About::read(&String::from_utf8_lossy(&b)));
                s.about_dirty = true;
                let _ = fs::remove_file(e.path());
            }
        }
    }

    /// What a Utakata that was killed was just writing.
    pub(crate) fn left_behind(&mut self) {
        let disk = self.disk.clone();
        if self.reading {
            return;
        }
        let mut s = disk.lock();
        let at = |e: &fs::DirEntry| {
            e.metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_millis() as u64)
        };
        let mut all: Vec<_> =
            fs::read_dir(&disk.dirs.tmp).into_iter().flatten().flatten().map(|e| (at(&e), e)).collect();
        // The newest is the note, if it has no other file.
        all.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
        for (at, e) in all {
            let Some(id) = disk::left_behind(&e.file_name(), &disk.dirs.machine) else { continue };
            // Still being written: the next start has it whole.
            if disk::in_use(&e.path()) {
                continue;
            }
            // The note has a file that cannot be read, so the two cannot be compared.
            if s.unread.iter().any(|(_, n)| name::id_in(n).as_ref() == Some(&id)) {
                continue;
            }
            let text = match name::is_id(&id).then(|| fs::read(e.path()).map(String::from_utf8)) {
                Some(Ok(Ok(t))) => Some(t.replace("\r\n", "\n")),
                Some(Ok(Err(b))) => {
                    disk.by_itself(&s, &e.path(), b.as_bytes());
                    continue;
                }
                _ => None,
            };
            if let Some(text) = text.filter(|t| !t.trim().is_empty()) {
                if let Some(n) = self.note(&id) {
                    if n.text != text {
                        s.records.push(Record { id: id.clone(), at, what: past::KEEP | past::APART, text: text.into() })
                    }
                } else {
                    // It was killed before the note had a file.
                    let made = name::made(&id).unwrap_or(at);
                    s.known.insert(id.clone(), Known::new(Place::Here, at));
                    let n = Note {
                        id: id.clone(),
                        text,
                        made,
                        changed: at,
                        slot: None,
                        locked: false,
                        goes: None,
                        thrown: None,
                    };
                    put(&mut s, &n, None, at);
                    self.notes.push(n);
                }
            }
            if let Ok(t) = disk::stamp(&e.path()) {
                s.unlink.push((id, e.path(), t))
            }
        }
    }
}

impl Keep {
    /// What was typed last in a Utakata that was killed. It goes on in the note if that is still as it was then. If
    /// others have changed the note since, theirs stays, and this is among its earlier versions.
    pub(crate) fn from_typed(&mut self, folder: &std::path::Path) {
        if self.reading {
            return;
        }
        let disk = self.disk.clone();
        let mut s = disk.lock();
        let empty = self.notes.is_empty() && self.thrown.is_empty();
        for (n, l) in disk::typed::left(folder).into_iter().enumerate() {
            // Without its notes the folder may still be on a disk that is not here.
            if !name::is_id(&l.id)
                || empty && !l.base.is_empty()
                || s.unread.iter().any(|(_, n)| name::id_in(n).as_ref() == Some(&l.id))
            {
                continue;
            }
            // Only one takes it, should two start at once.
            let mine = folder.join(format!("{}.{}.{n}", l.id, std::process::id()));
            if fs::rename(&l.path, &mine).is_err() {
                continue;
            }
            let fixed = s.known.get(&l.id).is_some_and(|k| k.fixed.is_some());
            match self.note(&l.id).map(|n| n.text == l.base && !fixed) {
                _ if self.note(&l.id).map_or("", |n| &n.text).trim() == l.text.trim() => {}
                Some(true) => {
                    if let Some(k) = s.known.get_mut(&l.id) {
                        k.base.get_or_insert_with(|| l.base.as_str().into());
                        k.turn += 1;
                    }
                    self.retext(&l.id, l.text, l.at);
                    if let Some(n) = self.note(&l.id) {
                        put(&mut s, n, None, l.at)
                    }
                }
                Some(false) => s.records.push(Record {
                    id: l.id.clone(),
                    at: l.at,
                    what: past::KEEP | past::APART,
                    text: l.text.into(),
                }),
                None => {
                    s.known.insert(l.id.clone(), Known::new(Place::Here, l.at));
                    let n = Note {
                        id: l.id.clone(),
                        text: l.text,
                        made: name::made(&l.id).unwrap_or(l.at),
                        changed: l.at,
                        slot: None,
                        locked: false,
                        goes: None,
                        thrown: None,
                    };
                    put(&mut s, &n, None, l.at);
                    self.notes.push(n);
                }
            }
            if let Ok(t) = disk::stamp(&mine) {
                s.unlink.push((l.id, mine, t))
            }
        }
        drop(s);
        self.arrange();
    }
}

/// The text of the note's file when the text in the refuge was begun.
fn began(id: &str) -> String {
    format!(".{id}.began")
}

impl Keep {
    /// Every unsaved text as a file that anybody can read: `unsaved/FOLDER/WHEN/TITLE ~ID.md`.
    pub(crate) fn to_refuge(&self) -> io::Result<()> {
        let s = self.disk.lock();
        let Some(refuge) = self.refuge.as_ref().filter(|_| !s.dirty.is_empty()) else { return Ok(()) };
        let folder = (clock()..).map(|n| refuge.join(n.to_string())).find(|d| !d.exists()).unwrap_or_default();
        disk::make(&folder)?;
        let mut wrong = Ok(());
        for (id, d) in &s.dirty {
            let base = s.known.get(id).and_then(|k| k.base.as_deref()).unwrap_or_default();
            let r = disk::write_new(&folder.join(began(id)), base.as_bytes(), None, None).and_then(|_| {
                disk::write_new(&folder.join(name::file(&d.text, id)), d.text.as_bytes(), Some(d.at), None)
            });
            if r.is_err() {
                wrong = r.map(|_| ())
            }
        }
        wrong
    }

    /// Joins the texts from the refuge with the notes, and deletes them there once that is saved.
    /// If the folder has no notes they stay as well: the disk with the notes may be missing.
    pub(crate) fn from_refuge(&mut self) {
        let Some(refuge) = self.refuge.clone().filter(|_| !self.reading) else { return };
        let disk = self.disk.clone();
        let mut s = disk.lock();
        let empty = self.notes.is_empty() && self.thrown.is_empty();
        let mut all: Vec<_> = fs::read_dir(refuge).into_iter().flatten().flatten().map(|e| e.path()).collect();
        all.sort();
        for folder in all {
            let when = folder.file_name().and_then(|n| n.to_str()?.parse::<u64>().ok()).unwrap_or(0);
            for e in fs::read_dir(&folder).into_iter().flatten().flatten() {
                let (Some(id), path) = (name::id_in(&e.file_name()), e.path()) else { continue };
                let (Ok(text), Ok(there)) = (fs::read_to_string(&path), disk::stamp(&path)) else { continue };
                let began = folder.join(began(&id));
                let base = fs::read_to_string(&began).unwrap_or_default();
                if let Some(n) = self.note(&id) {
                    if n.text != text {
                        self.join(&mut s, &id, &base, &text)
                    }
                }
                // It had a file and has none here: perhaps its folder is still to come.
                else if !base.is_empty() && clock() < when + 30 * 24 * 60 * disk::MINUTE {
                    continue;
                } else {
                    let at = there.written.0 as u64 * 1000 + there.written.1 as u64 / 1_000_000;
                    s.known.insert(id.clone(), Known::new(Place::Here, at));
                    let n = Note {
                        id: id.clone(),
                        text,
                        made: name::made(&id).unwrap_or(at),
                        changed: at,
                        slot: None,
                        locked: false,
                        goes: None,
                        thrown: None,
                    };
                    put(&mut s, &n, None, at);
                    self.notes.push(n);
                    if empty {
                        continue;
                    }
                }
                if let Ok(t) = disk::stamp(&began) {
                    s.unlink.push((id.clone(), began, t))
                }
                s.unlink.push((id, path, there));
            }
            // Fails if it is not empty, and that is fine.
            let _ = fs::remove_dir(&folder);
        }
    }
}

/// The time now. Only for what others did, or where the caller gives no time.
pub(crate) fn clock() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}
