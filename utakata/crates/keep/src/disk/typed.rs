//! What was typed since the last save, in memory that outlives the program: `$XDG_RUNTIME_DIR`. If
//! Utakata is killed, the next start takes it from there. After every key the writer puts the text
//! there; the disk sees nothing of it, and once the note is saved it goes.
use super::{Shared, make, write_new};
use crate::Id;
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::Instant,
};

/// A longer note would take the writer too long at every key.
const MOST: usize = 1 << 20;

pub struct Typed {
    folder: PathBuf,
    /// The notes that have a file there, and which change is in it.
    held: HashMap<Id, Instant>,
}
pub struct Draft {
    id: Id,
    last: Instant,
    at: u64,
    base: Arc<str>,
    text: String,
}

impl Typed {
    pub fn new(folder: PathBuf) -> Typed {
        Typed { folder, held: HashMap::new() }
    }
    fn path(&self, id: &str) -> PathBuf {
        self.folder.join(format!("{id}.{}", std::process::id()))
    }
    pub fn behind(&self, s: &Shared) -> bool {
        s.dirty.iter().any(|(id, d)| d.text.len() <= MOST && self.held.get(id) != Some(&d.last))
    }
    /// What is still to be written there. What is saved by now goes.
    pub fn news(&mut self, s: &Shared) -> Vec<Draft> {
        let gone: Vec<Id> =
            self.held.keys().filter(|id| s.dirty.get(*id).is_none_or(|d| d.text.len() > MOST)).cloned().collect();
        for id in gone {
            self.held.remove(&id);
            let _ = fs::remove_file(self.path(&id));
        }
        s.dirty
            .iter()
            .filter(|(id, d)| d.text.len() <= MOST && self.held.get(*id) != Some(&d.last))
            .map(|(id, d)| Draft {
                id: id.clone(),
                last: d.last,
                at: d.at,
                base: s.known.get(id).and_then(|k| k.base.clone()).unwrap_or_else(|| d.text.as_str().into()),
                text: d.text.clone(),
            })
            .collect()
    }
    /// An error is not told: the note itself is still saved as always.
    pub fn write(&mut self, all: Vec<Draft>) {
        let _ = make(&self.folder);
        for d in all {
            let (path, new) = (self.path(&d.id), self.folder.join(format!("{}.{}.new", d.id, std::process::id())));
            let _ = fs::remove_file(&new);
            let bytes = format!("{} {}\n{}{}", d.at, d.base.len(), d.base, d.text);
            if write_new(&new, bytes.as_bytes(), None, None).is_ok() && fs::rename(&new, &path).is_err() {
                let _ = fs::remove_file(&new);
            }
            self.held.insert(d.id, d.last);
        }
    }
}

pub struct Left {
    pub id: Id,
    pub path: PathBuf,
    pub at: u64,
    /// The text of the note's file when this was begun.
    pub base: String,
    pub text: String,
}
/// What programs that are gone have left there.
pub fn left(folder: &Path) -> Vec<Left> {
    let mut all = vec![];
    for e in fs::read_dir(folder).into_iter().flatten().flatten() {
        let (path, name) = (e.path(), e.file_name().to_string_lossy().into_owned());
        let mut parts = name.split('.');
        let (Some(id), Some(Ok(pid))) = (parts.next(), parts.next().map(str::parse::<u32>)) else { continue };
        if pid == std::process::id() || Path::new("/proc").join(pid.to_string()).exists() {
            continue;
        }
        // Not all of it was written: the one before it is there.
        if parts.next() == Some("new") {
            let _ = fs::remove_file(&path);
            continue;
        }
        let read = || {
            let all = fs::read_to_string(&path).ok()?;
            let (head, rest) = all.split_once('\n')?;
            let (at, long) = head.split_once(' ')?;
            let (base, text) = rest.split_at_checked(long.parse().ok()?)?;
            Some(Left { id: id.into(), path: path.clone(), at: at.parse().ok()?, base: base.into(), text: text.into() })
        };
        all.extend(read());
    }
    all.sort_by_key(|l| l.at);
    all
}
