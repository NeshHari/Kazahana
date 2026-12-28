//! Saves one note: swaps the new file with the old one, looks at what it got back, and keeps the
//! old one until nobody writes in it. Renaming, moving and forgetting a note are here too.
use super::{
    Clash, Dirty, Disk, Known, MINUTE, NAMED, RETIRED, Record, Retired, SELDOM, STEADY, Shared,
    files::{Place, Stamp, in_use, make, put_back, put_new, stamp, write_new},
};
use crate::{Id, merge::span, name, past};
use rustix::{
    fs::{CWD, RenameFlags, renameat_with},
    io::Errno,
};
use std::{
    ffi::OsString,
    fs, io,
    os::unix::fs::PermissionsExt,
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

pub(super) enum Saved {
    Yes,
    Clash,
    Old,
}

impl Disk {
    pub(super) fn save(&self, id: &Id) -> io::Result<Saved> {
        let (dirty, known) = {
            let mut s = self.lock();
            let Some(known) = s.known.get(id).cloned() else {
                s.dirty.remove(id);
                return Ok(Saved::Old);
            };
            let Some(d) = s.dirty.remove(id) else { return Ok(Saved::Old) };
            (d, known)
        };
        let base = known.base.clone().unwrap_or_default();
        // The old text goes into the past if it stood for a minute, if much of it goes, or if
        // others wrote it.
        let (from, end) = span(&base, &dirty.text);
        let old = !base.trim().is_empty()
            && (!known.own
                || dirty.at >= known.at + MINUTE
                || dirty.at >= known.last_past + MINUTE
                || base.len() - from - end >= 40);
        let past = if old && *base != *dirty.text {
            self.remember_or_wait(Record {
                id: id.clone(),
                at: known.at,
                what: if known.own { 0 } else { past::START },
                text: base.clone(),
            })
        } else {
            Ok(())
        };
        let tmp = self.dirs.beside(id);
        let r = self.swap(id, &dirty, &known, &base, &tmp);
        if !matches!(r, Ok(Saved::Yes | Saved::Clash)) {
            let _ = fs::remove_file(&tmp);
        }
        let mut s = self.lock();
        match &r {
            Ok(Saved::Yes) => {
                if old && let Some(k) = s.known.get_mut(id) {
                    k.last_past = dirty.at
                }
            }
            Ok(Saved::Old) => {}
            _ => {
                if matches!(r, Ok(Saved::Clash)) {
                    s.held.insert(id.clone());
                    s.clashes.push(Clash { id: id.clone(), theirs: None });
                    // Our text is already on the disk, and stays there until both are joined.
                    if let Ok(t) = stamp(&tmp) {
                        s.unlink.push((id.clone(), tmp, t))
                    }
                }
                if s.known.get(id).is_some_and(|k| k.turn == known.turn) {
                    s.dirty.entry(id.clone()).or_insert(dirty);
                }
            }
        }
        drop(s);
        // The note is safe, but it is worth saying that its earlier version is not stored yet.
        if let (Ok(_), Err(e)) = (&r, past) {
            return Err(e);
        }
        r
    }

    fn swap(&self, id: &Id, dirty: &Dirty, known: &Known, base: &Arc<str>, tmp: &Path) -> io::Result<Saved> {
        let crlf = known.crlf.then(|| dirty.text.replace('\n', "\r\n"));
        let mode = known
            .name
            .as_ref()
            .and_then(|n| fs::metadata(self.dirs.of(known.place).join(n)).ok())
            .map(|m| m.permissions().mode());
        let (file, ours) = write_new(tmp, crlf.as_deref().unwrap_or(&dirty.text).as_bytes(), Some(dirty.at), mode)?;
        let (mut last, mut since) = (None, Instant::now());
        loop {
            let mut s = self.lock();
            // The file may have moved meanwhile. If its text changed, ours is out of date.
            let Some(k) = s.known.get(id).filter(|k| k.turn == known.turn).cloned() else { return Ok(Saved::Old) };
            let name = k.name.clone().unwrap_or_else(|| name::file(&dirty.text, id));
            let path = self.dirs.of(k.place).join(&name);
            match k.seen {
                None => match put_new(tmp, &path) {
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => return Ok(Saved::Clash),
                    r => r?,
                },
                Some(seen) => {
                    let there = match stamp(&path) {
                        Ok(t) => t,
                        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Saved::Clash),
                        Err(e) => return Err(e),
                    };
                    if there != seen {
                        // Another program is perhaps still writing: let it finish.
                        if last != Some(there) {
                            last = Some(there);
                            since = Instant::now()
                        }
                        if since.elapsed() >= STEADY {
                            return Ok(Saved::Clash);
                        }
                        drop(s);
                        std::thread::sleep(Duration::from_millis(20));
                        continue;
                    }
                    #[cfg(test)]
                    if let Some(f) = &mut s.meanwhile {
                        f(&path)
                    }
                    let aside = if s.plain {
                        None
                    } else {
                        match renameat_with(CWD, tmp, CWD, &path, RenameFlags::EXCHANGE) {
                            Ok(()) => Some(tmp.to_path_buf()),
                            Err(Errno::INVAL | Errno::NOSYS) => None,
                            Err(e) => return Err(e.into()),
                        }
                    };
                    let aside = match aside {
                        Some(a) => a,
                        None => {
                            // Whatever file it is by now, we only move it away, and put ours there
                            // only if the place is free.
                            let a = self.dirs.beside(id);
                            fs::rename(&path, &a)?;
                            #[cfg(test)]
                            if let Some(f) = &mut s.meanwhile {
                                f(&path)
                            }
                            if let Err(e) = put_new(tmp, &path) {
                                if e.kind() != io::ErrorKind::AlreadyExists {
                                    let _ = put_back(&a, &path);
                                    return Err(e);
                                }
                                self.set_aside(
                                    &mut s,
                                    Retired {
                                        id: id.clone(),
                                        path: a,
                                        stamp: seen,
                                        base: base.clone(),
                                        due: Instant::now(),
                                        wait: RETIRED,
                                    },
                                );
                                return Ok(Saved::Clash);
                            }
                            a
                        }
                    };
                    s.retired.push(Retired {
                        id: id.clone(),
                        path: aside,
                        stamp: seen,
                        base: base.clone(),
                        due: Instant::now() + RETIRED,
                        wait: RETIRED,
                    });
                    let r = s.retired.len() - 1;
                    // The file we got back must be the one we knew.
                    if !stamp(&s.retired[r].path).is_ok_and(|t| t.same_text(&seen)) {
                        let r = s.retired.swap_remove(r);
                        self.retire(&mut s, r)
                    }
                }
            }
            let after = file.metadata().map(|m| Stamp::of(&m)).unwrap_or(ours);
            let later = s.dirty.contains_key(id);
            if name::id_in(&name).is_some_and(|i| i == *id) && name != name::file(&dirty.text, id) {
                s.renames.insert(id.clone(), Instant::now() + NAMED);
            } else {
                s.renames.remove(id);
            }
            s.names.insert((k.place, name.clone()), id.clone());
            if let Some(k) = s.known.get_mut(id) {
                (k.name, k.at, k.own, k.missing) = (Some(name), dirty.at, true, None);
                k.seen = Some(Stamp { touched: after.touched, ..ours });
                k.before = (!std::mem::take(&mut k.used)).then(|| base.clone());
                k.base = later.then(|| dirty.text.as_str().into());
            }
            s.sync_dirs = true;
            return Ok(Saved::Yes);
        }
    }

    /// Deletes the old file, unless others wrote in it after all.
    pub(super) fn retire(&self, s: &mut Shared, r: Retired) {
        if in_use(&r.path) {
            return s.retired.push(Retired { due: Instant::now() + r.wait, wait: (r.wait * 2).min(SELDOM), ..r });
        }
        if stamp(&r.path).is_ok_and(|t| t.same_text(&r.stamp)) {
            let _ = fs::remove_file(&r.path);
        } else {
            self.set_aside(s, r)
        }
    }

    /// For an old file that changed, or whose place another took. It stays until its text is safe
    /// in the note; if we end before that, the next start finds it.
    fn set_aside(&self, s: &mut Shared, r: Retired) {
        let (Ok(now), true) = (stamp(&r.path), s.known.contains_key(&r.id)) else { return };
        if !now.same_text(&r.stamp) {
            match fs::read(&r.path).map(String::from_utf8) {
                Ok(Ok(t)) => {
                    s.clashes.push(Clash { id: r.id.clone(), theirs: Some((r.base, t.replace("\r\n", "\n"))) })
                }
                Ok(Err(e)) => return self.by_itself(s, &r.path, e.as_bytes()),
                Err(_) => return,
            }
        }
        s.unlink.push((r.id, r.path, now));
        self.ring();
    }

    /// A file that is not text cannot be joined with a note: it becomes a note of its own, as it
    /// is.
    pub fn by_itself(&self, s: &Shared, path: &Path, bytes: &[u8]) {
        let at = stamp(path).map_or(0, |t| t.written.0 as u64 * 1000);
        let id = name::free(at, |i| s.known.contains_key(i));
        let _ = put_new(path, &self.dirs.top.join(name::file(&String::from_utf8_lossy(bytes), &id)));
    }

    pub(super) fn rename(&self, s: &mut Shared, id: &Id) -> io::Result<()> {
        let Some(k) = s.known.get(id).cloned() else { return Ok(()) };
        let (Some(old), Some(seen)) = (k.name, k.seen) else { return Ok(()) };
        // The name comes from the text on the disk, not from one still to be saved.
        if s.dirty.contains_key(id) {
            s.renames.insert(id.clone(), Instant::now() + NAMED);
            return Ok(());
        }
        let (from, folder) = (self.dirs.of(k.place).join(&old), self.dirs.of(k.place));
        if stamp(&from).ok() != Some(seen) {
            return Ok(());
        }
        let Ok(bytes) = fs::read(&from) else { return Ok(()) };
        let new = name::file(&String::from_utf8_lossy(&bytes), id);
        if new == old {
            return Ok(());
        }
        match renameat_with(CWD, &from, CWD, folder.join(&new), RenameFlags::NOREPLACE) {
            Err(Errno::INVAL | Errno::NOSYS) if !folder.join(&new).exists() => fs::rename(&from, folder.join(&new))?,
            // The old name will do.
            Err(Errno::EXIST | Errno::NOENT | Errno::INVAL | Errno::NOSYS) => return Ok(()),
            r => r?,
        }
        let after = stamp(&folder.join(&new))?;
        s.names.remove(&(k.place, old));
        s.names.insert((k.place, new.clone()), id.clone());
        if let Some(k) = s.known.get_mut(id) {
            k.name = Some(new);
            if after.same_text(&seen) {
                k.seen = Some(after)
            }
        }
        s.sync_dirs = true;
        Ok(())
    }

    /// Moves a note's file to another place, in one step.
    pub fn shift(&self, s: &mut Shared, id: &str, to: Place, name: OsString) -> io::Result<()> {
        let Some(k) = s.known.get(id).cloned() else { return Ok(()) };
        let (mut seen, mut now) = (k.seen, None);
        if let Some(old) = &k.name {
            let (from, path) = (self.dirs.of(k.place).join(old), self.dirs.of(to).join(&name));
            match renameat_with(CWD, &from, CWD, &path, RenameFlags::NOREPLACE) {
                Err(Errno::INVAL | Errno::NOSYS) if !path.exists() => fs::rename(&from, &path)?,
                // Somebody else took it away or moved it: then it gets a new file.
                Err(Errno::NOENT) if self.dirs.there() => {
                    s.names.remove(&(k.place, old.clone()));
                    s.held.remove(id);
                    if let Some(k) = s.known.get_mut(id) {
                        (k.place, k.name, k.seen, k.missing) = (to, None, None, None);
                        k.turn += 1;
                        k.base.get_or_insert_with(|| "".into());
                    }
                    return Ok(());
                }
                r => r?,
            }
            if let (Some(k), Ok(t)) = (k.seen, stamp(&path))
                && t.same_text(&k)
            {
                seen = Some(t)
            }
            s.names.remove(&(k.place, old.clone()));
            s.names.insert((to, name.clone()), id.into());
            now = Some(name);
            s.sync_dirs = true;
        }
        if let Some(k) = s.known.get_mut(id) {
            (k.place, k.name, k.seen, k.missing) = (to, now, seen, None)
        }
        Ok(())
    }

    /// Deletes a note for good, with its past. If the file is not the one that was read, both stay,
    /// and the error is `ResourceBusy`.
    pub fn forget(&self, s: &mut Shared, id: &str) -> io::Result<()> {
        if let Some(k) = s.known.get(id).cloned() {
            if let (Some(n), Some(seen)) = (k.name, k.seen) {
                let other = || {
                    io::Error::new(
                        io::ErrorKind::ResourceBusy,
                        "This note was changed elsewhere meanwhile, so it was not deleted. Look at it first",
                    )
                };
                // Moved away first and checked then, so that nobody can put another there in
                // between.
                let (path, aside) = (self.dirs.of(k.place).join(&n), self.dirs.beside(id));
                make(&self.dirs.tmp)?;
                match fs::rename(&path, &aside) {
                    Err(e) if e.kind() == io::ErrorKind::NotFound => return Err(other()),
                    r => r?,
                }
                if !stamp(&aside).is_ok_and(|t| t.same_text(&seen)) {
                    if put_new(&aside, &path).is_err() {
                        self.retire(
                            s,
                            Retired {
                                id: id.into(),
                                path: aside,
                                stamp: seen,
                                base: k.base.unwrap_or_default(),
                                due: Instant::now(),
                                wait: RETIRED,
                            },
                        )
                    }
                    return Err(other());
                }
                fs::remove_file(&aside)?;
                s.names.remove(&(k.place, n));
            }
            s.known.remove(id);
        }
        s.dirty.remove(id);
        s.held.remove(id);
        s.renames.remove(id);
        s.records.retain(|r| r.id != id);
        // Its files in `tmp` too, or the next start would take them for a note that was never
        // saved.
        let gone = |p: &Path, was: &Stamp| {
            if stamp(p).is_ok_and(|t| t.same_text(was)) { fs::remove_file(p).is_ok() } else { false }
        };
        s.retired.retain(|r| r.id != id || !gone(&r.path, &r.stamp));
        s.unlink.retain(|(i, p, was)| i != id || !p.starts_with(&self.dirs.tmp) || !gone(p, was));
        if s.about.lines.remove(id).is_some() {
            s.about_dirty = true
        }
        (s.sync_dirs, s.sync_gone) = (true, true);
        match fs::remove_dir_all(self.dirs.past_of(id)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
}
