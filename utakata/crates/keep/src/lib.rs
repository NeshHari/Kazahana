//! The notes. Each is a plain Markdown file that any editor can open; the rest (order, slots, when
//! a note goes) is kept beside the files.
//!
//! Nothing here draws a window. A thread writes the text, so that typing never waits for the disk:
//! a change is saved within a second. These wait for it: `open`, `settle`, `past`, `past_times` and
//! dropping `Keep`; the bin, files, import and export work on the disk directly. `Keep` is `AsFd`:
//! when it becomes readable, call `look`. At rest nothing runs.
//!
//! In the notes' folder:
//!
//! - `TITLE ~ID.md`: a note
//! - `files/`: pictures and other files
//! - `.utakata/about`: order, slots, locks and dates
//! - `.utakata/thrown/`: the bin
//! - `.utakata/past/ID/MACHINE`: earlier versions
mod about;
#[cfg(test)]
mod chance;
mod disk;
mod find;
mod give;
mod look;
mod merge;
mod name;
mod past;

use disk::{Dirs, Dirty, Disk, Known, Place, Record};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    io,
    ops::Range,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    thread::JoinHandle,
    time::Instant,
};

pub use find::Part;
pub use give::Taken;
pub use name::title;

/// Names a note for good. Safe in a file name.
pub type Id = String;

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub id: Id,
    pub text: String,
    /// Milliseconds since 1970, as everywhere here.
    pub made: u64,
    pub changed: u64,
    /// 1 to 9. A note in a slot is never thrown away for its age.
    pub slot: Option<u8>,
    /// Read-only until it is unlocked.
    pub locked: bool,
    /// When it will be thrown away for its age, if nobody touches it.
    pub goes: Option<u64>,
    /// When it was thrown away. It can still be brought back.
    pub thrown: Option<u64>,
}

/// What another program or another machine changed. `Text` also stands for a new slot, lock or
/// place in the order.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Change {
    Made(Id),
    Text(Id),
    Gone(Id),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub id: Id,
    pub at: Vec<Range<usize>>,
    pub score: f32,
}

/// An earlier version of a note.
#[derive(Clone, Debug, PartialEq)]
pub struct Past {
    pub at: u64,
    pub text: String,
}

/// How long things stay.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rules {
    /// Days a note stays in the bin; `None` is for ever.
    pub thrown_days: Option<u32>,
    /// Notes are thrown away this many milliseconds after they were last touched, but no sooner
    /// than that after the rule was set. `None` is never.
    pub goes_after: Option<u64>,
}
impl Default for Rules {
    fn default() -> Rules {
        Rules { thrown_days: Some(30), goes_after: None }
    }
}

pub struct Keep {
    disk: Arc<Disk>,
    refuge: Option<PathBuf>,
    writer: Option<JoinHandle<()>>,
    watch: look::Watch,
    notes: Vec<Note>,
    thrown: Vec<Note>,
    /// Changes that `look` has not reported yet, and the text these notes had when the caller last
    /// knew it.
    news: Vec<Change>,
    told: HashMap<Id, String>,
    /// Copies of our own text that Syncthing has put aside, and when we first saw them.
    aside: HashMap<(Place, std::ffi::OsString), Instant>,
    rules: Rules,
    index: Arc<Mutex<find::Index>>,
    /// Notes whose text has changed since the last search.
    stale: RefCell<HashSet<Id>>,
    /// The folder is not there at the moment.
    gone: bool,
    /// Device and inode of the folder when it was read.
    place: (u64, u64),
    /// The folder is read-only.
    reading: bool,
    /// The first error while reading the files.
    failed: Option<io::Error>,
}

fn no(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, why)
}
fn unknown() -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, "There is no such note")
}
/// Order numbers: a million steps to a millisecond, so that notes can be put between two others.
const RANK: i64 = 1 << 20;

impl Keep {
    pub fn open(folder: &Path) -> io::Result<Keep> {
        let id = std::fs::read("/etc/machine-id").map_err(|e| {
            io::Error::new(e.kind(), "This machine has no /etc/machine-id, which tells its notes from those of another")
        })?;
        let dir = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
        let state = dir("XDG_STATE_HOME").or_else(|| Some(dir("HOME")?.join(".local/state")));
        let own = |s: PathBuf| s.join("utakata/unsaved").join(name::short(folder.as_os_str().as_encoded_bytes(), 0));
        let typed = |s: PathBuf| s.join("utakata-typed").join(name::short(folder.as_os_str().as_encoded_bytes(), 0));
        Keep::open_in(folder, &name::short(&id, 0xedd1), state.map(own), dir("XDG_RUNTIME_DIR").map(typed))
    }

    /// As if on that machine. Each machine needs a name of its own, or their histories get mixed
    /// up.
    pub fn open_as(folder: &Path, machine: &str) -> io::Result<Keep> {
        Keep::open_in(folder, machine, None, None)
    }

    /// `refuge` is where text goes at the end if it cannot be written to the notes, and `typed` where it is until it is
    /// saved.
    fn open_in(folder: &Path, machine: &str, refuge: Option<PathBuf>, typed: Option<PathBuf>) -> io::Result<Keep> {
        disk::make(folder)?;
        let folder = folder.canonicalize()?;
        let dirs = Dirs::new(&folder, machine);
        let reading = !dirs.there()
            || dirs.ready().is_err()
            || rustix::fs::access(&dirs.top, rustix::fs::Access::WRITE_OK).is_err();
        let (watch, bell) = look::Watch::new()?;
        let disk = Arc::new(Disk::new(dirs, bell, typed.clone()));
        let mut keep = Keep {
            refuge,
            disk: disk.clone(),
            writer: None,
            watch,
            notes: vec![],
            thrown: vec![],
            news: vec![],
            told: HashMap::new(),
            aside: HashMap::new(),
            rules: Rules::default(),
            index: Arc::default(),
            stale: RefCell::default(),
            gone: false,
            place: (0, 0),
            reading,
            failed: None,
        };
        disk.read_about(&mut disk.lock());
        keep.absorb(true)?;
        keep.arrange();
        keep.left_behind();
        if let Some(t) = typed {
            keep.from_typed(&t);
        }
        keep.from_refuge();
        keep.news.clear();
        keep.told.clear();
        keep.writer = Some(std::thread::Builder::new().name("utakata-keep".into()).spawn(move || disk.run())?);
        // Indexes all words now, so that the first search is fast.
        let (index, texts) =
            (keep.index.clone(), keep.notes.iter().map(|n| (n.id.clone(), n.text.clone())).collect::<Vec<_>>());
        std::thread::Builder::new().name("utakata-words".into()).spawn(move || {
            let mut i = disk::lock(&index);
            for (id, text) in texts {
                if !i.has(&id) {
                    i.add(&id, &text)
                }
            }
        })?;
        Ok(keep)
    }

    /// The newest first, without those in the bin.
    pub fn notes(&self) -> &[Note] {
        &self.notes
    }
    pub fn thrown(&self) -> &[Note] {
        &self.thrown
    }
    pub fn note(&self, id: &str) -> Option<&Note> {
        self.notes.iter().chain(&self.thrown).find(|n| n.id == id)
    }
    /// The folder with the notes. Paths in a note, as `files/…`, start here.
    pub fn folder(&self) -> &Path {
        &self.disk.dirs.top
    }
    /// The note's file; `None` until it is first saved.
    pub fn path(&self, id: &str) -> Option<PathBuf> {
        let s = self.disk.lock();
        let k = s.known.get(id)?;
        Some(self.disk.dirs.of(k.place).join(k.name.as_ref()?))
    }
    pub fn in_slot(&self, slot: u8) -> Option<&Note> {
        self.notes.iter().find(|n| n.slot == Some(slot))
    }
    /// The note with this title, ignoring case and accents; the newest if there are several. "list:
    /// Market" is also called "Market", if no other note is.
    pub fn titled(&self, name: &str) -> Option<&Note> {
        let name = find::folded(name.trim());
        if name.is_empty() {
            return None;
        }
        let is = |k: usize| self.notes.iter().find(|n| find::names(title(&n.text)).get(k) == Some(&name));
        is(0).or_else(|| is(1))
    }

    /// Why notes cannot be saved at the moment, in words for the user. Nothing is lost: what was
    /// written is still in memory, and saving is tried again.
    pub fn trouble(&self) -> Option<String> {
        if self.gone {
            return Some("The folder with the notes is gone".into());
        }
        if self.reading {
            return Some("The folder with the notes is read-only".into());
        }
        self.disk.lock().trouble.clone()
    }

    /// Files that cannot be read. They are left alone, with all that belongs to them.
    pub fn unread(&self) -> Vec<String> {
        self.disk.lock().unread.iter().map(|(_, n)| n.to_string_lossy().into_owned()).collect()
    }

    fn may_write(&mut self) -> io::Result<()> {
        if self.reading {
            self.reading = self.disk.dirs.ready().is_err()
                || rustix::fs::access(&self.disk.dirs.top, rustix::fs::Access::WRITE_OK).is_err();
            if self.reading {
                return Err(no("The folder with the notes is read-only"));
            }
        }
        Ok(())
    }

    fn at(&self, id: &str) -> io::Result<usize> {
        self.notes.iter().position(|n| n.id == id).ok_or_else(|| {
            if self.thrown.iter().any(|n| n.id == id) {
                no("This note was thrown away. Bring it back first")
            } else {
                unknown()
            }
        })
    }

    /// A new note, before all others. It gets a file once something is written in it.
    pub fn make(&mut self, text: &str, now: u64) -> io::Result<Id> {
        self.may_write()?;
        let disk = self.disk.clone();
        let mut s = disk.lock();
        let id = name::free(now, |i| s.known.contains_key(i));
        s.known.insert(id.clone(), Known::new(Place::Here, now));
        let front = self.notes.first().map_or(i64::MIN, |n| front(&s.about, n));
        let own = now as i64 * RANK;
        if front >= own || name::made(&id) != Some(now) {
            s.about.set(&id, |l| {
                l.front = (front >= own).then(|| front + RANK);
                l.made = Some(now)
            });
            s.about_dirty = true;
        }
        drop(s);
        self.notes.insert(
            0,
            Note {
                id: id.clone(),
                text: String::new(),
                made: now,
                changed: now,
                slot: None,
                locked: false,
                goes: None,
                thrown: None,
            },
        );
        self.change(0, 0..0, text, now)?;
        self.disk.nudge();
        Ok(id)
    }

    /// Cheap enough for every key. If another program changed the note and the caller has not been
    /// told yet (by `look`), both changes are joined.
    pub fn write(&mut self, id: &str, text: &str, now: u64) -> io::Result<()> {
        let i = self.at(id)?;
        let joined;
        let text = match self.told.get_mut(id) {
            Some(told) => {
                joined = merge::merge(told, text, &self.notes[i].text);
                *told = text.into();
                &joined
            }
            None => text,
        };
        let old = &self.notes[i].text;
        let (from, end) = merge::span(old, text);
        let at = from..old.len() - end;
        self.change(i, at, &text[from..text.len() - end], now)
    }

    /// The same for one place in the text, which is cheaper still in a long note.
    pub fn edit(&mut self, id: &str, at: Range<usize>, with: &str, now: u64) -> io::Result<()> {
        let i = self.at(id)?;
        let old = self.told.get(id).unwrap_or(&self.notes[i].text);
        if old.get(at.clone()).is_none() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "There is no such place in the note"));
        }
        if self.told.contains_key(id) {
            let mut text = old.clone();
            text.replace_range(at, with);
            return self.write(id, &text, now);
        }
        self.change(i, at, with, now)
    }

    fn change(&mut self, i: usize, at: Range<usize>, with: &str, now: u64) -> io::Result<()> {
        if at.is_empty() && with.is_empty() {
            return Ok(());
        }
        self.may_write()?;
        let n = &mut self.notes[i];
        if n.locked {
            let fixed = self.disk.lock().known.get(&n.id).and_then(|k| k.fixed);
            return Err(no(fixed.unwrap_or("This note is locked")));
        }
        let mut s = self.disk.lock();
        let Some(k) = s.known.get_mut(&n.id) else { return Err(unknown()) };
        if k.base.is_none() {
            k.base = Some(n.text.as_str().into())
        }
        n.text.replace_range(at.clone(), with);
        n.changed = now;
        self.stale.borrow_mut().insert(n.id.clone());
        n.goes = goes(&s.about, n);
        put(&mut s, n, Some((at, with)), now);
        drop(s);
        self.disk.nudge();
        Ok(())
    }

    /// To the bin. A note that never had a word in it is deleted at once.
    pub fn throw(&mut self, id: &str, now: u64) -> io::Result<()> {
        self.may_write()?;
        match self.throw_now(id, now) {
            // Another machine has thrown it away or written in it, and `look` has not seen that
            // yet.
            Err(e) if matches!(e.kind(), io::ErrorKind::AlreadyExists | io::ErrorKind::ResourceBusy) => {
                self.settle_with_others()?;
                if self.thrown.iter().any(|n| n.id == id) { Ok(()) } else { self.throw_now(id, now) }
            }
            r => r,
        }
    }

    /// Reads the folder again, and joins notes that have two files.
    fn settle_with_others(&mut self) -> io::Result<()> {
        self.absorb(true)?;
        self.settle()
    }

    fn throw_now(&mut self, id: &str, now: u64) -> io::Result<()> {
        let i = self.at(id)?;
        let disk = self.disk.clone();
        let mut s = disk.lock();
        let never = self.notes[i].text.trim().is_empty()
            && !disk.dirs.past_of(id).exists()
            && !s.records.iter().any(|r| r.id == id);
        if never {
            disk.forget(&mut s, id)?;
            self.notes.remove(i);
        } else {
            let name = name::file(&self.notes[i].text, id);
            disk.shift(&mut s, id, Place::Thrown, name)?;
            let mut n = self.notes.remove(i);
            // Its slot is free from now on, but remembered for when it comes back.
            s.about.set(id, |l| {
                l.thrown = Some(now);
                l.slot = n.slot
            });
            s.about_dirty = true;
            (n.thrown, n.slot, n.goes) = (Some(now), None, None);
            // It gets a file now, even if it is empty: its past is worth bringing back.
            if s.known.get(id).is_some_and(|k| k.name.is_none()) {
                put(&mut s, &n, None, n.changed)
            }
            self.thrown.insert(0, n);
        }
        drop(s);
        self.told.remove(id);
        disk.nudge();
        Ok(())
    }

    /// Out of the bin again, into its old slot if that is still free.
    pub fn bring_back(&mut self, id: &str) -> io::Result<()> {
        self.may_write()?;
        match self.bring_back_now(id) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                self.settle_with_others()?;
                if self.notes.iter().any(|n| n.id == id) { Ok(()) } else { self.bring_back_now(id) }
            }
            r => r,
        }
    }

    fn bring_back_now(&mut self, id: &str) -> io::Result<()> {
        let i = self.thrown.iter().position(|n| n.id == id).ok_or_else(unknown)?;
        let disk = self.disk.clone();
        let mut s = disk.lock();
        let own = s.about.lines.get(id).and_then(|l| l.file.clone()).filter(|f| !disk.dirs.top.join(f).exists());
        let name = own.unwrap_or_else(|| name::file(&self.thrown[i].text, id));
        disk.shift(&mut s, id, Place::Here, name)?;
        let slot = s.about.lines.get(id).and_then(|l| l.slot).filter(|k| self.in_slot(*k).is_none());
        s.about.set(id, |l| {
            l.thrown = None;
            l.slot = slot
        });
        let mut n = self.thrown.remove(i);
        (n.thrown, n.slot) = (None, slot);
        anew(&mut s.about, &mut n);
        if s.known.get(id).is_some_and(|k| k.name.is_none()) {
            put(&mut s, &n, None, n.changed)
        }
        drop(s);
        self.notes.insert(0, n);
        self.to_front(id)
    }

    /// Deletes a note in the bin for good, with its past. If another program has written in it
    /// since, it stays, and the error is `ResourceBusy`.
    pub fn forget(&mut self, id: &str) -> io::Result<()> {
        self.may_write()?;
        self.thrown.iter().find(|n| n.id == id).ok_or_else(unknown)?;
        let gone = self.disk.forget(&mut self.disk.lock(), id);
        if gone.as_ref().is_err_and(|e| e.kind() == io::ErrorKind::ResourceBusy) {
            self.absorb(true)?
        }
        gone?;
        self.thrown.retain(|n| n.id != id);
        self.disk.nudge();
        Ok(())
    }

    pub fn to_front(&mut self, id: &str) -> io::Result<()> {
        let first = self.notes.iter().find(|n| n.id != id).map(|n| n.id.clone());
        self.put_before(id, first.as_deref())
    }

    /// Moves the note to this position in `notes`; anything past the end means the end.
    pub fn place(&mut self, id: &str, at: usize) -> io::Result<()> {
        let next = self.notes.iter().filter(|n| n.id != id).nth(at).map(|n| n.id.clone());
        self.put_before(id, next.as_deref())
    }

    /// Moves the note in front of `next`, or behind all others.
    pub fn put_before(&mut self, id: &str, next: Option<&str>) -> io::Result<()> {
        self.may_write()?;
        let i = self.at(id)?;
        if next == Some(id) {
            return Ok(());
        }
        let disk = self.disk.clone();
        let mut s = disk.lock();
        let n = self.notes.remove(i);
        let j = next.and_then(|x| self.notes.iter().position(|n| n.id == x)).unwrap_or(self.notes.len());
        let mut below = self.notes.get(j).map(|n| front(&s.about, n));
        let above = j.checked_sub(1).map(|k| front(&s.about, &self.notes[k]));
        if let (Some(a), Some(b)) = (above, below)
            && a - b < 2
        {
            // No room left between the two: moves the notes behind, as few as possible.
            let mut top = a - RANK;
            for n in &self.notes[j..] {
                if front(&s.about, n) <= top {
                    break;
                }
                s.about.set(&n.id, |l| l.front = Some(top));
                top -= RANK;
            }
            below = Some(a - RANK);
        }
        let rank = match (above, below) {
            (Some(a), Some(b)) => b + (a - b) / 2,
            (None, Some(b)) => b + RANK,
            (Some(a), None) => a - RANK,
            (None, None) => front(&s.about, &n),
        };
        s.about.set(id, |l| l.front = Some(rank));
        s.about_dirty = true;
        self.notes.insert(j, n);
        disk.nudge();
        Ok(())
    }

    /// The note that was in that slot leaves it.
    pub fn slot(&mut self, id: &str, slot: Option<u8>) -> io::Result<()> {
        if slot.is_some_and(|s| !(1..=9).contains(&s)) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "Slots go from 1 to 9"));
        }
        self.may_write()?;
        self.at(id)?;
        let mut s = self.disk.lock();
        for n in self.notes.iter_mut() {
            let new = if n.id == id {
                slot
            } else if slot.is_some() && n.slot == slot {
                None
            } else {
                continue;
            };
            n.slot = new;
            s.about.set(&n.id, |l| l.slot = new);
            n.goes = goes(&s.about, n);
        }
        s.about_dirty = true;
        self.disk.nudge();
        Ok(())
    }

    pub fn lock(&mut self, id: &str, locked: bool) -> io::Result<()> {
        self.may_write()?;
        let i = self.at(id)?;
        let mut s = self.disk.lock();
        if let Some(why) = s.known.get(id).and_then(|k| k.fixed)
            && !locked
        {
            return Err(no(why));
        }
        s.about.set(id, |l| l.locked = locked);
        s.about_dirty = true;
        self.notes[i].locked = locked;
        self.notes[i].goes = goes(&s.about, &self.notes[i]);
        self.disk.nudge();
        Ok(())
    }

    /// The rule for this one note, whatever holds for the others.
    pub fn goes_after(&mut self, id: &str, after: Option<u64>) -> io::Result<()> {
        self.may_write()?;
        let i = self.at(id)?;
        let mut s = self.disk.lock();
        s.about.set(id, |l| l.after = after);
        s.about_dirty = true;
        self.notes[i].goes = goes(&s.about, &self.notes[i]);
        self.disk.nudge();
        Ok(())
    }

    fn words<T>(&self, f: impl FnOnce(&find::Index) -> T) -> T {
        let mut i = disk::lock(&self.index);
        i.renew(&self.notes, &mut self.stale.borrow_mut());
        f(&i)
    }

    /// All the words, in any order, the best match first. Accents are ignored, one wrong letter is
    /// forgiven, and `#tag` finds tags. If `at` is empty in a hit, ask `places`.
    pub fn search(&self, words: &str) -> Vec<Hit> {
        self.words(|i| i.search(words, &self.notes))
    }
    /// The same, where a part may also stand for something a note is.
    pub fn search_by(&self, parts: &[Part]) -> Vec<Hit> {
        self.words(|i| i.search_by(parts, &self.notes))
    }
    /// The same without the places, for who only counts them.
    pub fn found_by(&self, parts: &[Part]) -> Vec<Hit> {
        self.words(|i| i.search_in(parts, &self.notes, 0))
    }
    /// The notes in which these words stand next to each other, and where.
    pub fn saying(&self, words: &str) -> Vec<Hit> {
        let mut v = self.search_by(&[Part { words, is: Some(&|_| false) }]);
        v.retain(|h| !h.at.is_empty());
        v
    }
    /// Where the words are in this note, a hundred places at most.
    pub fn places(&self, id: &str, words: &str) -> Vec<Range<usize>> {
        self.note(id).map(|n| find::all_places(&n.text, words)).unwrap_or_default()
    }
    /// All tags without their `#` and the number of notes each is in, the most used first.
    pub fn tags(&self) -> Vec<(String, usize)> {
        self.words(|i| i.tags())
    }
    /// The `[[title]]`s in a note: where each is, and the note it means, if there is one.
    pub fn links(&self, id: &str) -> Vec<(Range<usize>, Option<Id>)> {
        self.note(id)
            .map(|n| {
                find::links(&n.text).into_iter().map(|(at, t)| (at, self.titled(t).map(|n| n.id.clone()))).collect()
            })
            .unwrap_or_default()
    }
    /// The notes that link to this one.
    pub fn linking(&self, id: &str) -> Vec<Id> {
        self.note(id).map(|n| self.words(|i| i.linking(&find::names(title(&n.text))))).unwrap_or_default()
    }

    /// How long things stay. `goes_after` is saved with the notes and holds for everyone who opens
    /// them.
    pub fn set_rules(&mut self, rules: Rules, now: u64) -> io::Result<()> {
        self.rules = rules;
        let mut s = self.disk.lock();
        if s.about.rule.1 == rules.goes_after {
            return Ok(());
        }
        drop(s);
        self.may_write()?;
        s = self.disk.lock();
        s.about.top += 1;
        s.about.rule = (s.about.top, rules.goes_after, now);
        s.about_dirty = true;
        drop(s);
        self.arrange();
        self.disk.nudge();
        Ok(())
    }

    /// Throws away notes whose time has come, deletes what has been in the bin long enough, and
    /// thins out the past. Call it once after opening, and about once an hour while awake.
    pub fn tidy(&mut self, now: u64) -> io::Result<Vec<Change>> {
        self.may_write()?;
        let mut out = vec![];
        for id in
            self.notes.iter().filter(|n| n.goes.is_some_and(|g| g <= now)).map(|n| n.id.clone()).collect::<Vec<_>>()
        {
            self.throw(&id, now)?;
            out.push(Change::Gone(id));
        }
        if let Some(days) = self.rules.thrown_days {
            let long = days as u64 * 24 * 60 * disk::MINUTE;
            // If it was written in since, its time in the bin begins again.
            for id in self
                .thrown
                .iter()
                .filter(|n| n.thrown.is_some_and(|t| t.max(n.changed).saturating_add(long) <= now))
                .map(|n| n.id.clone())
                .collect::<Vec<_>>()
            {
                match self.forget(&id) {
                    Err(e) if e.kind() == io::ErrorKind::ResourceBusy => {}
                    r => r?,
                }
            }
        }
        self.disk.lock().tidy = Some((now, self.all_named()));
        self.disk.nudge();
        Ok(out)
    }

    /// Earlier versions from all machines, the newest first, without the present text. For a long
    /// note use `past_times` and `past_at`.
    pub fn past(&self, id: &str) -> io::Result<Vec<Past>> {
        let now = &self.note(id).ok_or_else(unknown)?.text;
        self.disk.flush();
        let mut all = past::all(&self.disk.dirs.past_of(id));
        if all.first().is_some_and(|p| p.text == *now) {
            all.remove(0);
        }
        Ok(all)
    }

    /// Only the times, the newest first: all a slider needs.
    pub fn past_times(&self, id: &str) -> io::Result<Vec<u64>> {
        self.note(id).ok_or_else(unknown)?;
        self.disk.flush();
        Ok(past::times(&self.disk.dirs.past_of(id)))
    }
    /// The version from one of these times.
    pub fn past_at(&self, id: &str, at: u64) -> io::Result<Past> {
        past::at(&self.disk.dirs.past_of(id), at).ok_or_else(unknown)
    }

    /// Brings an earlier version back. The present one is kept in the past, so this can be undone
    /// too.
    pub fn go_back(&mut self, id: &str, to: &Past, now: u64) -> io::Result<()> {
        let i = self.at(id)?;
        if self.notes[i].text == to.text {
            return Ok(());
        }
        let (at, text) = (self.notes[i].changed, Arc::from(self.notes[i].text.as_str()));
        self.write(id, &to.text, now)?;
        self.disk.lock().records.push(Record { id: id.into(), at, what: past::KEEP, text });
        Ok(())
    }

    /// What others changed since the last call. Does not wait.
    pub fn look(&mut self) -> io::Result<Vec<Change>> {
        self.absorb(false)?;
        self.told.clear();
        let mut seen = HashSet::new();
        Ok(std::mem::take(&mut self.news).into_iter().filter(|c| seen.insert(c.clone())).collect())
    }

    /// Waits until everything is on the disk, or says why it cannot be.
    pub fn settle(&mut self) -> io::Result<()> {
        for _ in 0..200 {
            if self.gone {
                self.absorb(false)?
            }
            self.disk.flush();
            let s = self.disk.lock();
            let open = !s.clashes.is_empty() || !s.held.is_empty();
            let left = !s.dirty.is_empty() || !s.records.is_empty() || s.about_dirty;
            drop(s);
            if let Some(t) = self.trouble()
                && (left || self.gone)
            {
                return Err(io::Error::other(t));
            }
            if !open && !left {
                return Ok(());
            }
            if open {
                self.absorb(false)?
            }
            if self.disk.lock().wake_at.is_some_and(|t| t > Instant::now()) {
                std::thread::sleep(std::time::Duration::from_millis(20))
            }
        }
        Err(io::Error::other("Another program keeps writing in the same notes"))
    }

    /// Applies slots, locks and the order from `.utakata/about`. Returns the notes that changed.
    fn arrange(&mut self) -> Vec<Id> {
        let s = self.disk.lock();
        let mut slots: HashMap<u8, (u64, &str)> = HashMap::new();
        for n in &self.notes {
            if let Some(l) = s.about.lines.get(&n.id)
                && let Some(k) = l.slot
            {
                let e = slots.entry(k).or_insert((l.set, &n.id));
                if (l.set, n.id.as_str()) > *e {
                    *e = (l.set, &n.id)
                }
            }
        }
        let slots: HashMap<Id, u8> = slots.into_iter().map(|(k, v)| (v.1.to_string(), k)).collect();
        let before: Vec<Id> = self.notes.iter().map(|n| n.id.clone()).collect();
        let mut new = vec![];
        for n in self.notes.iter_mut() {
            let was = (n.slot, n.locked, n.goes);
            n.slot = slots.get(&n.id).copied();
            n.locked = s.about.lines.get(&n.id).is_some_and(|l| l.locked)
                || s.known.get(&n.id).is_some_and(|k| k.fixed.is_some());
            n.goes = goes(&s.about, n);
            if (n.slot, n.locked, n.goes) != was {
                new.push(n.id.clone())
            }
        }
        for n in self.thrown.iter_mut() {
            if let Some(t) = s.about.lines.get(&n.id).and_then(|l| l.thrown) {
                n.thrown = Some(t)
            }
        }
        self.notes.sort_by_cached_key(|n| std::cmp::Reverse((front(&s.about, n), n.id.clone())));
        self.thrown.sort_by_key(|n| std::cmp::Reverse(n.thrown));
        new.extend(self.notes.iter().zip(before).filter(|(n, b)| n.id != *b).map(|(n, _)| n.id.clone()));
        new
    }
}

fn front(about: &about::About, n: &Note) -> i64 {
    about.lines.get(&n.id).and_then(|l| l.front).unwrap_or(n.made as i64 * RANK)
}

fn goes(about: &about::About, n: &Note) -> Option<u64> {
    if n.slot.is_some() || n.locked || n.thrown.is_some() {
        return None;
    }
    let line = about.lines.get(&n.id);
    let since = n.changed.max(line.and_then(|l| l.from).unwrap_or(0));
    match line.and_then(|l| l.after) {
        Some(own) => Some(since.saturating_add(own)),
        None => about.rule.1.map(|all| since.max(about.rule.2).saturating_add(all)),
    }
}

/// A note that has just come (back) starts its time anew. An old one would otherwise go again at
/// once.
fn anew(about: &mut about::About, n: &mut Note) {
    let now = look::clock();
    if goes(about, n).is_some_and(|g| g <= now) {
        about.set(&n.id, |l| l.from = Some(now))
    }
    n.goes = goes(about, n);
}

/// Passes the note's text to the writer. `edit` is the last change, if that is all there is.
fn put(s: &mut disk::Shared, n: &Note, edit: Option<(Range<usize>, &str)>, at: u64) {
    if n.thrown.is_none()
        && n.text.trim().is_empty()
        && let Some(k) = s.known.get_mut(&n.id)
        && k.name.is_none()
    {
        // An empty note without a file needs none, and an older text on its way to the disk is
        // dropped.
        k.turn += 1;
        s.dirty.remove(&n.id);
        return;
    }
    let now = Instant::now();
    match s.dirty.get_mut(&n.id) {
        Some(d) => {
            match edit {
                Some((at, with)) => d.text.replace_range(at, with),
                None => d.text.clone_from(&n.text),
            }
            (d.last, d.at) = (now, at);
        }
        None => {
            s.dirty.insert(n.id.clone(), Dirty { text: n.text.clone(), at, first: now, last: now });
        }
    }
}

impl Drop for Keep {
    fn drop(&mut self) {
        if self.writer.is_none() {
            return;
        }
        // Saves what is left. What cannot be saved goes to the refuge; `trouble` has told of it
        // before.
        self.disk.lock().closing = true;
        if self.settle().is_err() {
            let _ = self.to_refuge();
        }
        self.disk.stop();
        if let Some(w) = self.writer.take() {
            let _ = w.join();
        }
    }
}

#[cfg(test)]
mod tests;
