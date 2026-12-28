//! Pictures and files beside the notes, import and export.
use crate::{
    Id, Keep, Note,
    about::{About, Line},
    anew,
    disk::{self, Known, Place},
    name, past, put, title,
};
use std::{
    collections::HashSet,
    ffi::OsStr,
    fs, io,
    os::unix::{ffi::OsStrExt, fs::MetadataExt},
    path::{Component, Path, PathBuf},
    time::{Duration, UNIX_EPOCH},
};

/// The notes that came in, and the files that could not, as they are not text.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Taken {
    pub notes: Vec<Id>,
    pub left: Vec<PathBuf>,
}

fn wrong(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, what)
}

/// `photo-0a1b2c3d.png`: only characters that Markdown takes as they are.
fn file_name(name: &str, bytes: &[u8], more: u64) -> String {
    let base = name.rsplit('/').next().unwrap_or("");
    let (stem, end) = base
        .rsplit_once('.')
        .filter(|(s, e)| !s.is_empty() && e.len() <= 8 && e.bytes().all(|c| c.is_ascii_alphanumeric()))
        .unwrap_or((base, ""));
    let mut s = String::new();
    for c in stem.chars() {
        let c = if c.is_alphanumeric() { c } else { '-' };
        if c == '-' && (s.is_empty() || s.ends_with('-')) {
            continue;
        }
        if s.len() > 60 {
            break;
        }
        s.push(c);
    }
    let s = s.trim_end_matches('-');
    let dot = if end.is_empty() { "" } else { "." };
    format!("{}-{}{dot}{}", if s.is_empty() { "file" } else { s }, name::short(bytes, more), end.to_ascii_lowercase())
}

/// The sum at the end of a name that `file_name` may have made.
fn sum_in(name: &str) -> Option<&str> {
    let stem = name.rsplit_once('.').map_or(name, |n| n.0);
    stem.rsplit_once('-')
        .map(|(_, sum)| sum)
        .filter(|sum| sum.len() == 8 && sum.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'v').contains(&c)))
}
/// Whether `put_file` put it there, and nobody has changed it since. No other file is ever deleted.
fn put_here(name: &str, bytes: &[u8]) -> bool {
    sum_in(name).is_some_and(|sum| (0..8).any(|more| name::short(bytes, more) == sum))
}

/// The files a text names.
pub fn named(text: &str) -> impl Iterator<Item = &str> {
    text.match_indices("files/").map(|(i, m)| {
        let rest = &text[i + m.len()..];
        &rest[..rest.find(|c: char| c.is_whitespace() || ")>\"']".contains(c)).unwrap_or(rest.len())]
    })
}

/// When the file came here. One that was synced may be much older, and its note still on the way.
fn here(m: &fs::Metadata) -> u64 {
    time(m).max(m.ctime() as u64 * 1000)
}
fn time(m: &fs::Metadata) -> u64 {
    m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64)
}

impl Keep {
    /// Puts a picture or any other file beside the notes. Returns the path for the note, as in
    /// `![](files/photo-0a1b2c3d.png)`. The same file twice is stored once.
    pub fn put_file(&mut self, name: &str, bytes: &[u8]) -> io::Result<String> {
        self.may_write()?;
        let d = &self.disk.dirs;
        d.ready()?;
        disk::make(&d.files)?;
        for more in 0.. {
            let new = file_name(name, bytes, more);
            let path = d.files.join(&new);
            match fs::read(&path) {
                Ok(b) if b == bytes => {
                    // It is used again, so its time begins anew.
                    fs::File::options().append(true).open(&path)?.set_modified(std::time::SystemTime::now())?;
                    return Ok(format!("files/{new}"));
                }
                Ok(_) => continue,
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
            let tmp = d.beside("file");
            let r = fs::write(&tmp, bytes).and_then(|()| fs::rename(&tmp, &path));
            if r.is_err() {
                let _ = fs::remove_file(&tmp);
            }
            r?;
            let mut s = self.disk.lock();
            s.sync.push(path);
            s.sync_dirs = true;
            self.disk.nudge();
            return Ok(format!("files/{new}"));
        }
        Err(wrong("This file could not be named"))
    }

    /// The path of a file that a note names; never one outside the notes' folder.
    pub fn file(&self, named: &str) -> Option<PathBuf> {
        let p = Path::new(named.trim_start_matches("./"));
        if !p.components().all(|c| matches!(c, Component::Normal(n) if !n.as_bytes().starts_with(b"."))) {
            return None;
        }
        let p = self.disk.dirs.top.join(p).canonicalize().ok()?;
        (p.starts_with(&self.disk.dirs.top) && p.is_file()).then_some(p)
    }

    pub(crate) fn all_named(&self) -> HashSet<String> {
        self.notes.iter().chain(&self.thrown).flat_map(|n| named(&n.text)).map(String::from).collect()
    }

    /// Everything in one archive (`.tar`): notes, files, bin and past. `take_in` reads it again.
    pub fn give_all(&mut self, to: &Path) -> io::Result<()> {
        self.settle()?;
        let tmp = to.with_extension("tar.part");
        let r = (|| {
            use std::os::unix::fs::OpenOptionsExt;
            let f = fs::OpenOptions::new().create(true).truncate(true).write(true).mode(0o600).open(&tmp)?;
            let mut t = tar::Builder::new(io::BufWriter::new(f));
            t.follow_symlinks(true);
            let d = &self.disk.dirs;
            for e in fs::read_dir(&d.top)? {
                let e = e?;
                if name::is_note(&e.file_name()) && e.path().is_file() {
                    t.append_path_with_name(e.path(), Path::new("utakata").join(e.file_name()))?
                }
            }
            for (from, to) in [
                (&d.files, "utakata/files"),
                (&d.thrown, "utakata/.utakata/thrown"),
                (&d.past, "utakata/.utakata/past"),
            ] {
                if from.is_dir() {
                    t.append_dir_all(to, from)?
                }
            }
            if self.disk.about().is_file() {
                t.append_path_with_name(self.disk.about(), "utakata/.utakata/about")?
            }
            t.into_inner()?.into_inner().map_err(|e| e.into_error())?.sync_all()?;
            fs::rename(&tmp, to)
        })();
        if r.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        r
    }

    /// All notes as single files for other programs, named by their titles; `end` is `md` or `txt`.
    pub fn give_folder(&self, to: &Path, end: &str) -> io::Result<usize> {
        fs::create_dir_all(to)?;
        if fs::read_dir(to)?.next().is_some() {
            return Err(wrong("This folder is not empty"));
        }
        let mut had = HashSet::new();
        for n in &self.notes {
            let whole = name::file(&n.text, &n.id).to_string_lossy().into_owned();
            let base = &whole[..whole.len() - n.id.len() - 5];
            let name = (1..)
                .map(|i| if i == 1 { format!("{base}.{end}") } else { format!("{base} {i}.{end}") })
                .find(|x| had.insert(x.to_lowercase()))
                .unwrap_or(whole.clone());
            let f = fs::File::create_new(to.join(name))?;
            io::Write::write_all(&mut &f, n.text.as_bytes())?;
            f.set_modified(UNIX_EPOCH + Duration::from_millis(n.changed))?;
            for x in named(&n.text) {
                if let Some(p) = self.file(&format!("files/{x}")) {
                    let t = to.join("files").join(x);
                    if let Some(d) = t.parent() {
                        fs::create_dir_all(d)?
                    }
                    fs::copy(p, t)?;
                }
            }
        }
        Ok(self.notes.len())
    }

    /// Takes in notes from elsewhere: a text or Markdown file, a folder of them with their
    /// pictures, or an archive from `give_all`. Nothing here is overwritten.
    pub fn take_in(&mut self, from: &Path) -> io::Result<Taken> {
        self.may_write()?;
        let mut t = Taken::default();
        if from.is_dir() {
            self.take_folder(from, &mut t)?;
        } else if from.extension().is_some_and(|e| e == "tar") {
            let tmp = self.disk.dirs.beside("in");
            disk::make(&tmp)?;
            let r = unpack(from, &tmp).and_then(|()| {
                let inner = tmp.join("utakata");
                self.take_folder(if inner.is_dir() { &inner } else { &tmp }, &mut t)
            });
            let _ = fs::remove_dir_all(&tmp);
            r?;
        } else {
            // The folder of "trip.md" has an empty name.
            let root = from.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
            self.take_file(from, root, &mut t)?
        }
        self.arrange();
        self.disk.nudge();
        Ok(t)
    }

    fn take_folder(&mut self, from: &Path, t: &mut Taken) -> io::Result<()> {
        if from.canonicalize()?.starts_with(&self.disk.dirs.top) && !from.starts_with(&self.disk.dirs.tmp) {
            return Err(wrong("These are the notes themselves"));
        }
        let own = from.join(".utakata");
        if own.is_dir() {
            return self.take_utakata(from, &own, t);
        }
        let mut open = vec![(from.to_path_buf(), 0)];
        while let Some((d, deep)) = open.pop() {
            let mut all: Vec<_> = fs::read_dir(&d)?.collect::<Result<_, _>>()?;
            all.sort_by_key(|e| e.file_name());
            for e in all {
                if e.file_name().as_bytes().starts_with(b".") {
                    continue;
                }
                let kind = e.file_type()?;
                if kind.is_dir() && deep < 16 {
                    open.push((e.path(), deep + 1))
                } else if kind.is_file()
                    && e.path()
                        .extension()
                        .is_some_and(|x| ["md", "markdown", "txt", "text"].iter().any(|k| x.eq_ignore_ascii_case(k)))
                {
                    self.take_file(&e.path(), from, t)?
                }
            }
        }
        Ok(())
    }

    fn take_file(&mut self, path: &Path, root: &Path, t: &mut Taken) -> io::Result<()> {
        let at = time(&fs::metadata(path)?);
        let Ok(text) = String::from_utf8(fs::read(path)?) else {
            t.left.push(path.into());
            return Ok(());
        };
        let mut text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
        // The pictures it shows come along.
        let mut from = 0;
        while let Some(i) = text[from..].find("](").map(|i| i + from + 2) {
            from = i;
            let Some(end) = text[i..].find([')', '\n']).map(|e| e + i) else { break };
            let link = text[i..end].trim_matches(['<', '>']).replace("%20", " ");
            if link.is_empty() || link.contains("://") || link.starts_with(['/', '#']) {
                continue;
            }
            let Ok(p) = path.parent().unwrap_or(root).join(&link).canonicalize() else { continue };
            // No other files of this machine, whatever the text says.
            if !p.is_file()
                || !root.canonicalize().is_ok_and(|r| p.starts_with(r))
                || p.extension().is_some_and(|e| e == "md")
            {
                continue;
            }
            let new = self.put_file(&p.file_name().unwrap_or(OsStr::new("file")).to_string_lossy(), &fs::read(&p)?)?;
            text.replace_range(i..end, &new);
            from = i + new.len();
        }
        // The file name may say more than the text does.
        let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        if text.trim().is_empty() {
            return Ok(());
        }
        if name::id_in(path.file_name().unwrap_or_default()).is_none()
            && !stem.is_empty()
            && !same_name(title(&text), &stem)
        {
            text = format!("{stem}\n\n{text}")
        }
        let id = self.free_id(at);
        self.set_in(id, text, at, at, Line::default(), Place::Here, t);
        Ok(())
    }

    fn free_id(&self, at: u64) -> Id {
        let s = self.disk.lock();
        name::free(at, |i| s.known.contains_key(i))
    }

    #[allow(clippy::too_many_arguments)]
    fn set_in(&mut self, id: Id, text: String, made: u64, changed: u64, line: Line, place: Place, t: &mut Taken) {
        let mut s = self.disk.lock();
        s.known.insert(id.clone(), Known::new(place, changed));
        let thrown = (place == Place::Thrown).then_some(line.thrown.unwrap_or(changed));
        s.about.set(&id, |l| *l = Line { made: Some(made), thrown, file: None, slot: None, ..line });
        s.about_dirty = true;
        let mut n = Note { id: id.clone(), text, made, changed, slot: None, locked: false, goes: None, thrown };
        anew(&mut s.about, &mut n);
        put(&mut s, &n, None, changed);
        drop(s);
        if thrown.is_some() {
            self.thrown.push(n)
        } else {
            self.notes.push(n);
            t.notes.push(id)
        }
    }

    /// Another Utakata's folder: with ids, order, bin and past.
    fn take_utakata(&mut self, from: &Path, own: &Path, t: &mut Taken) -> io::Result<()> {
        let about = fs::read(own.join("about")).map(|b| About::read(&String::from_utf8_lossy(&b))).unwrap_or_default();
        for (place, folder) in [(Place::Here, from.to_path_buf()), (Place::Thrown, own.join("thrown"))] {
            for e in fs::read_dir(&folder).into_iter().flatten() {
                let e = e?;
                let n = e.file_name();
                if !name::is_note(&n) || !e.file_type()?.is_file() {
                    continue;
                }
                let Ok(text) = String::from_utf8(fs::read(e.path())?) else {
                    t.left.push(e.path());
                    continue;
                };
                let text = text.replace("\r\n", "\n");
                let id = name::id_in(&n)
                    .or_else(|| {
                        about
                            .lines
                            .iter()
                            .find(|(i, l)| name::is_id(i) && l.file.as_deref() == Some(&n))
                            .map(|l| l.0.clone())
                    })
                    .unwrap_or_else(|| name::id_of(&n, 0));
                let at = time(&e.metadata()?);
                let line = about.lines.get(&id).cloned().unwrap_or_default();
                let made = line.made.or_else(|| name::made(&id)).unwrap_or(at);
                let new = match self.note(&id) {
                    Some(own) if own.text == text => continue,
                    Some(_) => self.free_id(made),
                    None => id.clone(),
                };
                for p in past::files(&own.join("past").join(&id)) {
                    let to = self.disk.dirs.past_of(&new);
                    disk::make(&to)?;
                    if let Some(m) = p.file_name()
                        && p.is_file()
                        && !to.join(m).exists()
                    {
                        fs::copy(&p, to.join(m))?;
                        self.disk.lock().sync.push(to.join(m))
                    }
                }
                self.set_in(new, text, made, at, line, place, t);
            }
        }
        for e in fs::read_dir(from.join("files")).into_iter().flatten() {
            let e = e?;
            if !e.file_type()?.is_file() {
                continue;
            }
            let to = self.disk.dirs.files.join(e.file_name());
            disk::make(&self.disk.dirs.files)?;
            if !to.exists() {
                fs::copy(e.path(), &to)?;
                self.disk.lock().sync.push(to)
            }
        }
        Ok(())
    }
}

fn same_name(title: &str, stem: &str) -> bool {
    let plain =
        |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).take(20).collect::<String>();
    plain(title).starts_with(&plain(stem))
}

/// Files and folders only: a link in an archive could point anywhere.
fn unpack(from: &Path, to: &Path) -> io::Result<()> {
    let mut t = tar::Archive::new(io::BufReader::new(fs::File::open(from)?));
    for e in t.entries()? {
        let mut e = e?;
        let k = e.header().entry_type();
        if k.is_file() || k.is_dir() {
            e.unpack_in(to)?;
        }
    }
    Ok(())
}

impl disk::Disk {
    /// Thins out the past and deletes files that no note names any more. Runs in the writer's
    /// thread.
    pub(crate) fn tidy(&self, now: u64, named_now: &HashSet<String>) -> io::Result<()> {
        const DAY: u64 = 24 * 60 * disk::MINUTE;
        if !self.dirs.there() {
            return Ok(());
        }
        // Collected before old versions are deleted, since those name files too.
        let mut files = vec![];
        // A file that cannot be read might name any of them, and any past might be its own.
        let known_all = self.lock().unread.is_empty();
        for e in fs::read_dir(&self.dirs.files).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if known_all
                && sum_in(&n).is_some()
                // In a sentence a comma or a quote may follow the name.
                && !named_now.iter().any(|t| t.starts_with(&n))
                && e.metadata().is_ok_and(|m| m.is_file() && here(&m) + DAY < now)
            {
                files.push(n)
            }
        }
        for e in fs::read_dir(&self.dirs.past)?.flatten() {
            let id = e.file_name().to_string_lossy().into_owned();
            let known = self.lock().known.contains_key(&id);
            let mut last = 0;
            {
                let _alone = self.dirs.alone()?;
                let own = e.path().join(&self.dirs.machine);
                if let Ok(b) = fs::read(&own)
                    && let Some(thin) = past::thin(&b, now)
                {
                    let tmp = self.dirs.beside(&id);
                    disk::write_new(&tmp, &thin, None, None)?;
                    fs::rename(&tmp, &own)?;
                }
            }
            for f in past::files(&e.path()) {
                last = last.max(here(&fs::metadata(&f)?));
                past::read(&fs::read(f)?, |p| {
                    last = last.max(p.at);
                    if !files.is_empty() {
                        files.retain(|f| !p.text.contains(f.as_str()))
                    }
                });
            }
            if known_all && !known && last + 30 * DAY < now && !self.lock().known.contains_key(&id) {
                fs::remove_dir_all(e.path())?
            }
        }
        for f in files {
            let path = self.dirs.files.join(&f);
            if fs::read(&path).is_ok_and(|b| put_here(&f, &b)) {
                fs::remove_file(path)?
            }
        }
        // Old files in `tmp`, by the time they were put there: their text may be much older.
        for e in fs::read_dir(&self.dirs.tmp)?.flatten() {
            if e.file_name() != "lock"
                && e.metadata().is_ok_and(|m| m.is_file() && m.ctime() as u64 * 1000 + 30 * DAY < now)
            {
                fs::remove_file(e.path())?
            }
        }
        Ok(())
    }
}
