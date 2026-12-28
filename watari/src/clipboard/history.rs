//! cliphist keeps the history: one file, with a number for each copy. Watari keeps a list
//! of which program each number came from, as far as that is known, so that everything
//! from one program can be deleted. The list holds nothing of what was copied.
//!
//! cliphist makes its file readable for everybody, and what it deletes stays in the file
//! until something else overwrites it. Watari makes the file private and overwrites
//! deleted copies with zeros at once.

use super::front::now;
use super::rules;
use crate::util::{answer, own, patience, ran, setup, state, words, write};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use std::{fs, thread};

fn gone(e: &io::Error) -> String {
    if e.kind() == io::ErrorKind::NotFound {
        format!("cliphist is not installed, so no copy is kept. {}", setup("packages"))
    } else {
        format!("cliphist: {e}")
    }
}
fn cliphist(args: &[&str], with: &[u8]) -> Result<Vec<u8>, String> {
    // With a time limit: every other copy waits for this one.
    answer(Command::new("cliphist").args(args), with, patience(20_000)).map_err(|e| gone(&e))
}
/// Where cliphist keeps the history. Its settings may name another place than the usual one.
pub fn file() -> Result<PathBuf, String> {
    let said = ran(Command::new("cliphist").arg("version"), b"", patience(5000)).map_err(|e| gone(&e))?;
    let text = String::from_utf8_lossy(&said.stderr).into_owned() + &String::from_utf8_lossy(&said.stdout);
    text.lines()
        .find_map(|l| l.strip_prefix("db-path"))
        .map(|p| p.trim().into())
        .ok_or_else(|| "cliphist does not say where its history is".into())
}
/// Makes the history readable for the user alone. If that fails, nothing may be written into it.
/// A file that does not exist yet will be private through the umask (`alone` in clipboard.rs).
fn private(file: &Path) -> Result<(), String> {
    let set = |p: &Path, mode: u32| {
        let done = match fs::metadata(p) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Ok(m) if m.mode() & 0o777 & !mode == 0 => Ok(()),
            Ok(m) if m.is_file() => anew(p),
            Ok(_) => fs::set_permissions(p, fs::Permissions::from_mode(mode)),
            Err(e) => Err(e),
        };
        done.map_err(|e| format!("other users can read {}, and that cannot be changed: {e}", p.display()))
    };
    // Leave the folder alone unless it is cliphist's own.
    if let Some(dir) = file.parent().filter(|d| d.ends_with("cliphist")) {
        set(dir, 0o700)?;
    }
    let left = |e: Result<(), String>| {
        if let Err(e) = e {
            eprintln!("{e}")
        }
    };
    left(cleared(file));
    let done = set(file, 0o600);
    // The history is private by now: do not lose a copy because of an old file beside it.
    left(cleared(file));
    done
}
/// A program that opened the file while it was readable can go on reading it, whatever its mode is
/// now. So the content moves into a new file, and the old one gets a name by which cleared() finds it.
fn anew(file: &Path) -> io::Result<()> {
    let file = &fs::canonicalize(file)?;
    let mut old = fs::File::options().read(true).write(true).open(file)?;
    alone(&old)?;
    let mut all = vec![];
    old.read_to_end(&mut all)?;
    let mut new = fs::File::options().write(true).create_new(true).mode(0o600).open(beside(file, "new"))?;
    alone(&new)?;
    new.write_all(&all)?;
    new.sync_all()?;
    fs::hard_link(file, beside(file, "old"))?;
    fs::rename(beside(file, "new"), file)?;
    if old.metadata()?.nlink() == 1 {
        old.set_permissions(fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}
fn beside(file: &Path, what: &str) -> PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(format!(".{what}{}", std::process::id()));
    name.into()
}
/// Deletes the files that anew() put beside the history, also those of a run that was killed. They
/// hold the whole history, so they are overwritten with zeros first.
fn cleared(file: &Path) -> Result<(), String> {
    let file = fs::canonicalize(file).unwrap_or_else(|_| file.into());
    let (Some(dir), Some(name)) = (file.parent(), file.file_name()) else { return Ok(()) };
    let ours = |n: &std::ffi::OsStr| {
        let end = n.as_bytes().strip_prefix(name.as_bytes())?;
        let id = end.strip_prefix(b".new").or_else(|| end.strip_prefix(b".old"))?;
        (!id.is_empty() && id.iter().all(u8::is_ascii_digit)).then_some(())
    };
    let left: io::Result<Vec<PathBuf>> = match fs::read_dir(dir) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => Err(e),
        Ok(all) => {
            all.filter(|e| e.as_ref().map_or(true, |e| ours(&e.file_name()).is_some())).map(|e| Ok(e?.path())).collect()
        }
    };
    let left = left.map_err(|e| format!("{}: {e}", dir.display()))?;
    if left.is_empty() {
        return Ok(());
    }
    // Until the folder is synced, a power cut may bring the old file back as the history.
    let synced = fs::File::open(dir).and_then(|d| d.sync_all());
    let mut wrong = vec![];
    for p in left {
        if let Err(e) = synced.as_ref().map_err(|e| e.to_string()).and_then(|_| clear(&p).map_err(|e| e.to_string())) {
            wrong.push(format!("the clipboard history is also in {}, which could not be cleared: {e}. A program that has it open can still read it. Watari tries again with the next copy", p.display()));
        }
    }
    if wrong.is_empty() { Ok(()) } else { Err(wrong.join("\n")) }
}
fn clear(p: &Path) -> io::Result<()> {
    let mut f =
        match fs::File::options().read(true).write(true).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK).open(p) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            f => f?,
        };
    // An anew() that is still running holds this lock.
    alone(&f)?;
    let (is, m) = (fs::symlink_metadata(p), f.metadata()?);
    // Meanwhile it may have been renamed to the history itself.
    if !is.is_ok_and(|i| (i.dev(), i.ino()) == (m.dev(), m.ino())) {
        return Ok(());
    }
    // With a second name it is the history, or somebody's own copy: only remove this name.
    if m.is_file() && m.nlink() == 1 {
        f.seek(SeekFrom::Start(0))?;
        f.write_all(&vec![0; m.len() as usize])?;
        f.sync_data()?;
    }
    fs::remove_file(p)
}
/// Clears what a killed run may have left. An error is only printed: the next copy tries again.
pub fn begin() {
    if let Err(e) = turn().and_then(|_turn| cleared(&file()?)) {
        eprintln!("{e}");
    }
}
/// Takes the lock that bbolt uses, so that cliphist neither reads nor writes the file meanwhile.
fn alone(f: &fs::File) -> io::Result<()> {
    for _ in 0..100 {
        if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(20));
    }
    Err(io::Error::new(io::ErrorKind::WouldBlock, "the history is too busy"))
}

/// Held while storing, deleting, or changing which programs are left out: one process at a time.
/// Text and pictures come from two watchers.
pub struct Turn(#[allow(dead_code)] fs::File);
pub fn turn() -> Result<Turn, String> {
    words(fs::create_dir_all(own()))?;
    let lock = words(fs::File::create(own().join("copies.lock")))?;
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX) } != 0 {
        return words(Err(io::Error::last_os_error()));
    }
    Ok(Turn(lock))
}

fn counter() -> PathBuf {
    own().join("forgotten")
}
/// How often something was deleted. A copy that was already on its way is older than the deletion,
/// so remember() compares this number and drops it.
pub fn forgotten() -> u64 {
    fs::read_to_string(counter()).ok().and_then(|n| n.trim().parse().ok()).unwrap_or(0)
}
fn one_more_forgotten(_: &Turn) -> Result<(), String> {
    words(write(&counter(), &(forgotten() + 1).to_string()))
}

fn lines() -> Result<Vec<(u64, String)>, String> {
    if !file()?.exists() {
        return Ok(vec![]);
    }
    let said = cliphist(&["list"], b"")?;
    Ok(String::from_utf8_lossy(&said)
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .filter_map(|(id, t)| Some((id.parse().ok()?, t.to_string())))
        .collect())
}
/// The newest first.
pub fn ids() -> Result<Vec<u64>, String> {
    Ok(lines()?.into_iter().map(|(id, _)| id).collect())
}

// --- Which program each copy came from

type From = BTreeMap<u64, Vec<String>>;
fn origins() -> PathBuf {
    state().join("watari/copied-from")
}
fn read_from(text: &str) -> From {
    let v: Value = serde_json::from_str(text).unwrap_or_default();
    let one = |(id, apps): (&String, &Value)| {
        Some((id.parse().ok()?, apps.as_array()?.iter().filter_map(|a| Some(a.as_str()?.to_string())).collect()))
    };
    v.as_object().into_iter().flatten().filter_map(one).collect()
}
/// Only for copies that still exist: a new history counts from 1 again. A list that cannot be read
/// is an error and not an empty list, or it would be overwritten with nothing.
fn origin(ids: &[u64]) -> Result<From, String> {
    let there: HashSet<u64> = ids.iter().copied().collect();
    let mut all = match fs::read(origins()) {
        Ok(text) => read_from(&String::from_utf8_lossy(&text)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => From::new(),
        Err(e) => return Err(format!("{}: {e}", origins().display())),
    };
    all.retain(|id, _| there.contains(id));
    Ok(all)
}
fn keep_from(all: &From) -> Result<(), String> {
    let text: serde_json::Map<String, Value> = all.iter().map(|(id, apps)| (id.to_string(), json!(apps))).collect();
    words(write(&origins(), &Value::from(text).to_string()))
}

fn mark() -> PathBuf {
    own().join("copied-again")
}
/// The next copy is number `id` again, so it comes from the same program.
pub fn again(id: &str) {
    let _ = write(&mark(), &format!("{id} {}", now()));
}
/// Takes that back: nothing was copied.
pub fn not_again() {
    let _ = fs::remove_file(mark());
}
fn was_again() -> Option<u64> {
    let text = fs::read_to_string(mark()).ok()?;
    not_again();
    marked(&text, now())
}
fn marked(text: &str, now: u64) -> Option<u64> {
    let (id, at) = text.split_once(' ')?;
    now.checked_sub(at.parse().ok()?).filter(|ago| *ago < 3000).and_then(|_| id.parse().ok())
}

fn stored(all: &mut From, before: &[u64], after: &[u64], makers: Vec<String>, hint: Option<u64>) {
    // It is the same copy again only if cliphist removed the old one as a duplicate. When the
    // history is full it removes the oldest anyway, and that proves nothing.
    let replay = hint.filter(|id| {
        before.contains(id)
            && !after.contains(id)
            && !(before.len() >= FULL && before.len() == after.len() && before.last() == Some(id))
    });
    came(all, before, after, makers, replay);
}

/// Records where the newest copy comes from. `before` and `after` are the numbers in the history
/// before and after it was stored.
fn came(all: &mut From, before: &[u64], after: &[u64], makers: Vec<String>, again: Option<u64>) {
    let Some(new) = after.first().filter(|n| !before.contains(n)) else { return };
    let gone: Vec<u64> = before.iter().filter(|id| !after.contains(id)).copied().collect();
    let mut apps: Vec<String> = vec![];
    // A full history drops the oldest one, which then was no duplicate.
    let full = gone.len() == 1 && before.len() == after.len() && before.last() == gone.first() && before.len() >= FULL;
    if let Some(id) = again.filter(|id| gone.contains(id) && !full) {
        // cliphist removed the old one for it, so it is the same.
        apps.extend(all.get(&id).cloned().unwrap_or_default());
    } else {
        // The same was copied before: cliphist keeps one, which is then from both programs.
        if !full {
            apps.extend(gone.iter().filter_map(|id| all.get(id)).flatten().cloned());
        }
        apps.retain(|a| !makers.contains(a));
        apps.extend(makers);
        // Either a smaller version of the marked picture, or another copy that came first. Name the
        // marked one's programs too.
        let old = again.and_then(|id| all.get(&id)).cloned().unwrap_or_default();
        apps.retain(|a| !old.contains(a));
        apps.extend(old);
    }
    all.retain(|id, _| after.contains(id));
    if !apps.is_empty() {
        all.insert(*new, apps);
    }
}
/// How many copies cliphist keeps by default.
const FULL: usize = 750;

pub fn store(_: &Turn, what: &[u8], makers: Vec<String>) -> Result<(), String> {
    private(&file()?)?;
    let before = ids()?;
    let mut all = origin(&before)?;
    cliphist(&["store"], what)?;
    let after = ids()?;
    stored(&mut all, &before, &after, makers, was_again());
    keep_from(&all)
}

/// The newest copies, for the island.
pub fn list(most: usize) -> Result<Value, String> {
    let lines = lines()?;
    let from = origin(&lines.iter().map(|(id, _)| *id).collect::<Vec<_>>())?;
    Ok(lines.iter().take(most).map(|(id, text)| json!({"id": id.to_string(), "text": text, "from": from.get(id).and_then(|a| a.last()).map_or("not known", |a| a)})).collect())
}
/// The copies from each program, with all names of that program.
pub fn by_program() -> Result<Vec<(HashSet<String>, Vec<u64>)>, String> {
    let mut each: BTreeMap<String, Vec<u64>> = BTreeMap::new();
    for (id, apps) in origin(&ids()?)? {
        for app in apps {
            each.entry(app).or_default().push(id);
        }
    }
    Ok(each.into_iter().map(|(app, ids)| (rules::names(&app), ids)).collect())
}
pub fn from(app: &str) -> Result<Vec<u64>, String> {
    let names = rules::names(app);
    let ids = ids()?;
    Ok(origin(&ids)?
        .into_iter()
        .filter(|(_, apps)| apps.iter().any(|a| !rules::names(a).is_disjoint(&names)))
        .map(|(id, _)| id)
        .collect())
}

// --- Deleting

pub fn forget(ids: &[u64]) -> Result<(), String> {
    let turn = turn()?;
    take_out(&turn, ids)
}
/// Deletes everything from one program. Returns how many copies of unknown origin are left: some may
/// be from it, too.
pub fn forget_from(app: &str) -> Result<usize, String> {
    let turn = turn()?;
    one_more_forgotten(&turn)?;
    take_out(&turn, &from(app)?)?;
    let left = ids()?;
    let known = origin(&left)?;
    Ok(left.iter().filter(|id| !known.contains_key(id)).count())
}
fn take_out(_: &Turn, ids: &[u64]) -> Result<(), String> {
    // First, so that it happens even if cliphist fails.
    let aside = cleared(&file()?);
    let there = self::ids()?;
    let these: Vec<u64> = ids.iter().filter(|id| there.contains(id)).copied().collect();
    if !these.is_empty() {
        cliphist(&["delete"], these.iter().map(|id| format!("{id}\t\n")).collect::<String>().as_bytes())?;
        overwrite(&file()?)?;
    }
    let mut all = origin(&there)?;
    all.retain(|id, _| !these.contains(id));
    keep_from(&all)?;
    aside
}
pub fn forget_all() -> Result<(), String> {
    let turn = turn()?;
    one_more_forgotten(&turn)?;
    let file = file()?;
    // First, so that it happens even if cliphist fails. The call at the end reports an error.
    let _ = cleared(&file);
    if file.exists() {
        // "wipe" writes a new file and leaves the old content on the disk, so clear that first.
        let ids = ids()?;
        cliphist(&["delete"], ids.iter().map(|id| format!("{id}\t\n")).collect::<String>().as_bytes())?;
        overwrite(&file)?;
        cliphist(&["wipe"], b"")?;
        private(&file)?;
    }
    keep_from(&From::new())?;
    cleared(&file)
}

/// Overwrites every unused page of the file with zeros. The file is a bbolt database: a tree of
/// pages of one size, and two meta pages at the start, of which the newer one points to the root.
fn overwrite(file: &Path) -> Result<(), String> {
    let mut f = words(fs::File::options().read(true).write(true).open(file))?;
    alone(&f).map_err(|_| "it is deleted, but the history was too busy to overwrite it")?;
    let mut all = vec![];
    words(f.read_to_end(&mut all))?;
    let (size, used) = pages(&all)
        .ok_or("it is deleted but not overwritten: Watari does not know the format of the history's file")?;
    for page in (0..all.len().div_ceil(size)).filter(|p| !used.contains(p)) {
        let part = &all[page * size..((page + 1) * size).min(all.len())];
        if part.iter().any(|b| *b != 0) {
            words(f.seek(SeekFrom::Start((page * size) as u64)))?;
            words(f.write_all(&vec![0; part.len()]))?;
        }
    }
    words(f.sync_data())
}

/// The page size, and every page in use. None if anything in the file is not as expected.
fn pages(all: &[u8]) -> Option<(usize, HashSet<usize>)> {
    let n32 = |at: usize| Some(u32::from_le_bytes(all.get(at..at.checked_add(4)?)?.try_into().ok()?));
    let n64 = |at: usize| usize::try_from(u64::from_le_bytes(all.get(at..at.checked_add(8)?)?.try_into().ok()?)).ok();
    // A page begins with 16 bytes: its number, its kind, its count of entries, and how many more pages belong to it.
    let meta = |at: usize| {
        let m = at + 16;
        let sum = all
            .get(m..m + 56)?
            .iter()
            .fold(0xcbf29ce484222325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100000001b3));
        (n32(m)? == 0xED0CDAED && n32(m + 4)? == 2 && n64(m + 56)? as u64 == sum).then_some(m)
    };
    let first = meta(0);
    let size = match first {
        Some(m) => n32(m + 8)? as usize,
        None => (12..17).map(|b| 1usize << b).find(|s| meta(*s).is_some_and(|m| n32(m + 8) == Some(*s as u32)))?,
    };
    if !(1024..=1 << 20).contains(&size) {
        return None;
    }
    let meta = [first, meta(size)].into_iter().flatten().max_by_key(|m| n64(m + 48))?;
    let mut used = HashSet::from([0, 1]);
    let mut next = vec![n64(meta + 16)?];
    // The list of free pages, if there is one.
    if let Some(free) = n64(meta + 32).filter(|p| *p < all.len() / size) {
        next.push(free);
    }
    while let Some(page) = next.pop() {
        let at = page.checked_mul(size)?;
        let (kind, count, more) = (n32(at + 8)? & 0xffff, (n32(at + 8)? >> 16) as usize, n32(at + 12)? as usize);
        if n64(at)? != page || more > all.len() / size {
            return None;
        }
        for p in page..=page + more {
            if !used.insert(p) {
                return None;
            }
        }
        for i in 0..count {
            let e = at + 16 + i * 16;
            match kind {
                1 => next.push(n64(e + 8)?),
                // A bucket in a leaf: the page of its root, or 0 if it is stored right here.
                2 if n32(e)? & 1 == 1 => {
                    let value = e + n32(e + 4)? as usize + n32(e + 8)? as usize;
                    next.extend(Some(n64(value)?).filter(|p| *p != 0));
                }
                2 => {}
                16 => break,
                _ => return None,
            }
        }
        if !matches!(kind, 1 | 2 | 16) {
            return None;
        }
    }
    Some((size, used))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn some(app: &str) -> Vec<String> {
        vec![app.into()]
    }

    #[test]
    fn a_replay_hint_alone_does_not_name_the_next_copy() {
        let mut all = From::from([(1, some("notes"))]);
        stored(&mut all, &[1], &[2, 1], some("bank"), Some(1));
        assert_eq!(all[&2], ["bank"]);
        assert_eq!(all[&1], ["notes"]);
        stored(&mut all, &[2, 1], &[3, 2], some("other"), Some(1));
        assert_eq!(all[&3], ["notes"]);
    }

    #[test]
    fn damaged_fields() {
        crate::util::broken(&["{\"42\":[\"app\"]}"], |s| {
            let _ = read_from(s);
        });
    }
    #[test]
    fn every_copy_is_from_whoever_made_it() {
        let mut all = From::new();
        came(&mut all, &[], &[1], some("chat"), None);
        came(&mut all, &[1], &[2, 1], some("bank"), None);
        assert_eq!(all, From::from([(1, vec!["chat".into()]), (2, vec!["bank".into()])]));
        came(&mut all, &[2, 1], &[2, 1], some("mail"), None);
        assert_eq!(all.len(), 2, "nothing was kept, so nothing is new");
        came(&mut all, &[2, 1], &[3, 2], some("bank"), None);
        assert_eq!(all[&3], ["chat", "bank"], "the same words from two programs");
        came(&mut all, &[3, 2], &[4, 2], some("editor"), Some(3));
        assert_eq!(all[&4], ["chat", "bank"], "taken from the history again");
        let mut other = From::from([(1, some("notes"))]);
        came(&mut other, &[1], &[2, 1], some("bank"), Some(1));
        assert_eq!(
            other[&2],
            ["bank", "notes"],
            "that one is still there, so this may be something else, from the bank"
        );
        came(&mut all, &[4, 2], &[5, 4, 2], vec![], None);
        assert!(!all.contains_key(&5), "nobody knows");
        came(&mut all, &[5, 4, 2], &[6, 5, 4, 2], vec!["notes".into(), "bank".into()], None);
        assert_eq!(all[&6], ["notes", "bank"], "it may be from either");
    }
    #[test]
    fn a_mark_counts_for_a_moment() {
        assert_eq!(marked("7 1000", 1500), Some(7));
        assert_eq!(marked("7 1000", 4000), None, "too long ago");
        assert_eq!(marked("7 1000", 900), None, "of a time that has not come");
    }
    #[test]
    fn nobody_else_reads_it() {
        let dir = std::env::temp_dir().join(format!("watari-{}/cliphist", std::process::id()));
        let file = dir.join("db");
        let mode = |p: &Path| fs::metadata(p).unwrap().mode() & 0o777;
        assert_eq!(private(&file), Ok(()), "it is not there yet");
        fs::create_dir_all(&dir).unwrap();
        fs::write(&file, "copied before").unwrap();
        for (p, m) in [(&dir, 0o755), (&file, 0o644)] {
            fs::set_permissions(p, fs::Permissions::from_mode(m)).unwrap();
        }
        // Another program opens it while it can, and keeps it open.
        let mut open = fs::File::open(&file).unwrap();
        assert_eq!(private(&file), Ok(()));
        assert_eq!((mode(&dir), mode(&file)), (0o700, 0o600));
        assert_eq!(fs::read(&file).unwrap(), b"copied before");
        fs::File::options().append(true).open(&file).unwrap().write_all(b", and after").unwrap();
        let mut seen = vec![];
        open.read_to_end(&mut seen).unwrap();
        assert!(seen.iter().all(|b| *b == 0), "{}", String::from_utf8_lossy(&seen));
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1, "nothing is left beside it");
        // A second name is somebody's own copy, and stays as it is.
        let copy = dir.join("copy");
        fs::hard_link(&file, &copy).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(private(&file), Ok(()));
        assert_eq!((fs::read(&copy).unwrap(), mode(&file)), (b"copied before, and after".to_vec(), 0o600));
        fs::remove_dir_all(dir.parent().unwrap()).unwrap();
        if unsafe { libc::getuid() } != 0 {
            assert!(private(Path::new("/etc/passwd")).is_err(), "somebody else's stays open, and is not written into");
        }
    }

    /// A watched folder: the content of the history and of the old file at each fsync of the folder.
    /// The tests replace `fsync` with the function below to see those calls.
    struct Watched {
        dir: PathBuf,
        old: fs::File,
        broken: bool,
        seen: Vec<(Vec<u8>, Vec<u8>)>,
    }
    static WATCHED: std::sync::Mutex<Vec<Watched>> = std::sync::Mutex::new(vec![]);
    fn all_of(f: &fs::File) -> Vec<u8> {
        use std::os::unix::fs::FileExt;
        let mut b = vec![0; f.metadata().unwrap().len() as usize];
        f.read_exact_at(&mut b, 0).unwrap();
        b
    }
    #[unsafe(no_mangle)]
    extern "C" fn fsync(fd: i32) -> i32 {
        let path = fs::read_link(format!("/proc/self/fd/{fd}")).unwrap_or_default();
        let mut all = WATCHED.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(w) = all.iter_mut().find(|w| w.dir == path) {
            if w.broken {
                unsafe { *libc::__errno_location() = libc::EIO };
                return -1;
            }
            w.seen.push((fs::read(w.dir.join("db")).unwrap_or_default(), all_of(&w.old)));
        }
        drop(all);
        unsafe { libc::syscall(libc::SYS_fsync, fd) as i32 }
    }
    /// A history that others can read, and an open handle on it.
    fn open_to_all(name: &str) -> (PathBuf, PathBuf, fs::File) {
        let top = std::env::temp_dir().join(format!("watari-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&top);
        fs::create_dir_all(top.join("cliphist")).unwrap();
        let dir = top.join("cliphist").canonicalize().unwrap();
        let file = dir.join("db");
        fs::write(&file, "a secret").unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
        let open = fs::File::open(&file).unwrap();
        (dir, file, open)
    }
    #[test]
    fn a_lost_power_leaves_one_whole() {
        let (dir, file, open) = open_to_all("power");
        let watch = |broken| {
            WATCHED.lock().unwrap().push(Watched {
                dir: dir.clone(),
                old: open.try_clone().unwrap(),
                broken,
                seen: vec![],
            })
        };
        let seen = || {
            let mut all = WATCHED.lock().unwrap();
            let i = all.iter().position(|w| w.dir == dir).unwrap();
            all.remove(i).seen
        };
        // The folder cannot be synced: after a power cut the old file may be the history again.
        watch(true);
        assert_eq!(private(&file), Ok(()), "the new one is its owner's, and can be written into");
        assert_eq!((fs::read(&file).unwrap(), all_of(&open)), (b"a secret".to_vec(), b"a secret".to_vec()));
        assert_eq!(fs::metadata(&file).unwrap().mode() & 0o777, 0o600);
        let e = cleared(&file).unwrap_err();
        assert!(e.contains("db.old") && e.contains("could not be cleared") && e.contains("can still read it"), "{e}");
        seen();
        // The next time it works.
        watch(false);
        assert_eq!(cleared(&file), Ok(()));
        assert_eq!(
            seen(),
            [(b"a secret".to_vec(), b"a secret".to_vec())],
            "the old one was cleared before the folder was on the disk"
        );
        assert_eq!((fs::read(&file).unwrap(), all_of(&open)), (b"a secret".to_vec(), vec![0; 8]));
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        // And everything in one go.
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
        let open = fs::File::open(&file).unwrap();
        WATCHED.lock().unwrap().push(Watched {
            dir: dir.clone(),
            old: open.try_clone().unwrap(),
            broken: false,
            seen: vec![],
        });
        assert_eq!(private(&file), Ok(()));
        let seen = seen();
        assert!(
            !seen.is_empty() && seen.iter().all(|s| *s == (b"a secret".to_vec(), b"a secret".to_vec())),
            "{seen:?}"
        );
        assert_eq!(all_of(&open), [0; 8]);
        fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }
    #[test]
    fn what_one_that_was_ended_left_is_cleared() {
        let (dir, file, _) = open_to_all("left");
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
        let left: Vec<_> = ["db.new4", "db.old5"]
            .map(|n| dir.join(n))
            .into_iter()
            .map(|p| {
                fs::write(&p, "a secret").unwrap();
                (fs::File::open(&p).unwrap(), p)
            })
            .collect();
        // Killed before the new file was renamed: the history has two names.
        fs::hard_link(&file, dir.join("db.old6")).unwrap();
        for other in ["db.new", "db.newer", "db.old5.bak", "other.new4"] {
            fs::write(dir.join(other), "mine").unwrap();
        }
        // Somebody is still writing this one.
        let busy = dir.join("db.new7");
        fs::write(&busy, "half").unwrap();
        let at_it = fs::File::open(&busy).unwrap();
        alone(&at_it).unwrap();
        let e = cleared(&file).unwrap_err();
        assert!(e.contains("db.new7") && !e.contains("db.new4"), "{e}");
        assert_eq!(fs::read(&busy).unwrap(), b"half");
        for (open, p) in &left {
            assert!(!p.exists() && all_of(open) == [0; 8], "{p:?}")
        }
        assert!(!dir.join("db.old6").exists());
        drop(at_it);
        assert_eq!(cleared(&file), Ok(()));
        assert!(!busy.exists());
        assert_eq!(fs::read(&file).unwrap(), b"a secret");
        for other in ["db.new", "db.newer", "db.old5.bak", "other.new4"] {
            assert_eq!(fs::read(dir.join(other)).unwrap(), b"mine", "{other}");
        }
        fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }
    #[test]
    fn a_full_history_lets_the_oldest_go() {
        let before: Vec<u64> = (1..=FULL as u64).rev().collect();
        let after: Vec<u64> = (2..=FULL as u64 + 1).rev().collect();
        let mut all = From::from([(1, vec!["chat".into()])]);
        came(&mut all, &before, &after, some("bank"), None);
        assert_eq!(all, From::from([(FULL as u64 + 1, vec!["bank".into()])]));
    }
    #[test]
    fn a_list_that_is_no_list() {
        for odd in ["", "[]", "{\"x\": 1}", "{\"3\": \"a\"}", "nonsense"] {
            assert!(read_from(odd).is_empty(), "{odd}");
        }
    }

    /// Two meta pages, a list of free pages, a leaf with a bucket, that bucket's leaf, and an unused page.
    fn book(size: usize) -> Vec<u8> {
        let mut b = vec![0u8; size * 7];
        let head = |b: &mut Vec<u8>, p: usize, kind: u16, count: u16, more: u32| {
            let at = p * size;
            b[at..at + 8].copy_from_slice(&(p as u64).to_le_bytes());
            b[at + 8..at + 10].copy_from_slice(&kind.to_le_bytes());
            b[at + 10..at + 12].copy_from_slice(&count.to_le_bytes());
            b[at + 12..at + 16].copy_from_slice(&more.to_le_bytes());
        };
        for (p, root, tx) in [(0usize, 6u64, 8u64), (1, 3, 9)] {
            head(&mut b, p, 4, 0, 0);
            let m = p * size + 16;
            let mut meta = vec![];
            for n in [0xED0CDAEDu32, 2, size as u32, 0] {
                meta.extend(n.to_le_bytes());
            }
            for n in [root, 0, 2, 7, tx] {
                meta.extend(n.to_le_bytes());
            }
            let sum = meta.iter().fold(0xcbf29ce484222325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100000001b3));
            meta.extend(sum.to_le_bytes());
            b[m..m + meta.len()].copy_from_slice(&meta);
        }
        head(&mut b, 2, 16, 1, 0);
        head(&mut b, 3, 2, 1, 0);
        let e = 3 * size + 16;
        for (i, n) in [1u32, 16, 1, 16].iter().enumerate() {
            b[e + i * 4..e + i * 4 + 4].copy_from_slice(&n.to_le_bytes());
        }
        b[e + 16] = b'b';
        b[e + 17..e + 25].copy_from_slice(&4u64.to_le_bytes());
        head(&mut b, 4, 2, 0, 1);
        head(&mut b, 6, 2, 0, 0);
        b[6 * size + 100..6 * size + 106].copy_from_slice(b"secret");
        b
    }
    #[test]
    fn the_pages_in_use() {
        for size in [4096, 16384] {
            assert_eq!(pages(&book(size)), Some((size, HashSet::from([0, 1, 2, 3, 4, 5]))), "{size}");
            let mut torn = book(size);
            torn[30] ^= 1;
            assert_eq!(pages(&torn).map(|p| p.0), Some(size), "the second first page is enough");
        }
    }
    #[test]
    fn a_broken_file_is_left_alone() {
        let good = book(4096);
        for cut in [0, 10, 80, 4096, 9000, 4096 * 4 + 3] {
            assert_eq!(pages(&good[..cut]), None, "{cut}");
        }
        let mut ring = good.clone();
        let at = 3 * 4096 + 16 + 17;
        ring[at..at + 8].copy_from_slice(&3u64.to_le_bytes());
        assert_eq!(pages(&ring), None, "it leads back into itself");
        ring[at..at + 8].copy_from_slice(&u64::MAX.to_le_bytes());
        assert_eq!(pages(&ring), None);
    }
}
