//! What is on the disk when the power fails, who may read the files, and disks that take only part of a file.
//!
//! This test program has its own `fsync`, `write` and `pwrite` instead of the C library's. They do the
//! same, but `fsync` notes what the folder held at that moment, and the writes can fail on purpose.
use super::*;
use std::{
    collections::BTreeMap,
    os::unix::{ffi::OsStrExt, fs::PermissionsExt},
    path::Path,
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

/// One `fsync`: the file or folder, and everything the watched folder held at that moment.
#[derive(Clone, Debug)]
struct Synced {
    path: PathBuf,
    all: BTreeMap<PathBuf, Vec<u8>>,
}

/// How the disk behaves, for the files in `tmp`; `NoPast` for those in `past`.
#[derive(Clone, Copy, PartialEq)]
enum Disk {
    Good,
    /** Takes this many bytes with each call. */
    Slow(usize),
    /** Has room for this many bytes. */
    Full(usize),
    Broken,
    /** Has room for this many bytes of earlier versions. */
    NoPast(usize),
}

struct Watched {
    top: PathBuf,
    disk: Disk,
    synced: Vec<Synced>,
}
static WATCHED: Mutex<Vec<Watched>> = Mutex::new(vec![]);
static HOW_MANY: AtomicUsize = AtomicUsize::new(0);

fn tree(top: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let (mut v, mut open) = (BTreeMap::new(), vec![top.to_path_buf()]);
    while let Some(d) = open.pop() {
        for e in fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                open.push(p);
                continue;
            }
            if let Ok(b) = fs::read(&p) {
                v.insert(p.strip_prefix(top).unwrap_or(&p).into(), b);
            }
        }
    }
    v
}

/// Runs `f` on the open file `fd`, if it is in a watched folder.
fn with<T>(fd: i32, f: impl FnOnce(&mut Watched, &Path) -> T) -> Option<T> {
    if HOW_MANY.load(Ordering::Acquire) == 0 {
        return None;
    }
    let path = fs::read_link(format!("/proc/self/fd/{fd}")).ok()?;
    let mut all = disk::lock(&WATCHED);
    let w = all.iter_mut().find(|w| path.starts_with(&w.top))?;
    let path = path.strip_prefix(&w.top).ok()?.to_path_buf();
    Some(f(w, &path))
}
fn fails(why: i32) -> isize {
    unsafe { *libc::__errno_location() = why }
    -1
}

#[unsafe(no_mangle)]
extern "C" fn fsync(fd: i32) -> i32 {
    let broken = with(fd, |w, path| {
        if w.disk == Disk::Broken && path.starts_with(".utakata/tmp") {
            return true;
        }
        let all = tree(&w.top);
        w.synced.push(Synced { path: path.into(), all });
        false
    });
    if broken == Some(true) {
        return fails(libc::EIO) as i32;
    }
    unsafe { libc::syscall(libc::SYS_fsync, fd) as i32 }
}

/// How many of `long` bytes the disk takes. None: it is full.
fn room(fd: i32, long: usize) -> Option<usize> {
    with(fd, |w, path| {
        let (beside, past) = (path.starts_with(".utakata/tmp"), path.starts_with(".utakata/past"));
        match &mut w.disk {
            Disk::Slow(n) if beside => Some(long.min(*n)),
            Disk::Full(n) if beside => take(n, long),
            Disk::NoPast(n) if past => take(n, long),
            _ => Some(long),
        }
    })
    .unwrap_or(Some(long))
}
fn take(left: &mut usize, long: usize) -> Option<usize> {
    if *left == 0 && long > 0 {
        return None;
    }
    let l = long.min(*left);
    *left -= l;
    Some(l)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn write(fd: i32, from: *const libc::c_void, long: usize) -> isize {
    let Some(long) = room(fd, long) else { return fails(libc::ENOSPC) };
    unsafe { libc::syscall(libc::SYS_write, fd, from, long) as isize }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn pwrite64(fd: i32, from: *const libc::c_void, long: usize, at: i64) -> isize {
    let Some(long) = room(fd, long) else { return fails(libc::ENOSPC) };
    unsafe { libc::syscall(libc::SYS_pwrite64, fd, from, long, at) as isize }
}

/// Watches a folder until it is dropped.
struct Eye(PathBuf);
impl Eye {
    fn on(f: &Folder) -> Eye {
        let top = f.0.canonicalize().unwrap();
        disk::lock(&WATCHED).push(Watched { top: top.clone(), disk: Disk::Good, synced: vec![] });
        HOW_MANY.fetch_add(1, Ordering::Release);
        Eye(top)
    }
    fn me<T>(&self, f: impl FnOnce(&mut Watched) -> T) -> T {
        f(disk::lock(&WATCHED).iter_mut().find(|w| w.top == self.0).unwrap())
    }
    fn disk(&self, d: Disk) {
        self.me(|w| w.disk = d)
    }
    /// What was synced since the last call.
    fn synced(&self) -> Vec<Synced> {
        self.me(|w| std::mem::take(&mut w.synced))
    }
}
impl Drop for Eye {
    fn drop(&mut self) {
        HOW_MANY.fetch_sub(1, Ordering::Release);
        disk::lock(&WATCHED).retain(|w| w.top != self.0)
    }
}

/// The index of the first sync for which `is` holds.
#[track_caller]
fn when(all: &[Synced], what: &str, is: impl Fn(&Synced) -> bool) -> usize {
    all.iter().position(is).unwrap_or_else(|| {
        panic!("{what} was never brought to the disk: {:#?}", all.iter().map(|s| &s.path).collect::<Vec<_>>())
    })
}
fn notes(s: &Synced) -> Vec<&[u8]> {
    s.all
        .iter()
        .filter(|(p, _)| p.components().count() == 1 && name::is_note(p.as_os_str()))
        .map(|(_, b)| &b[..])
        .collect()
}

fn versions(past: &[u8]) -> Vec<String> {
    let mut v = vec![];
    past::read(past, |p| v.push(p.text.into()));
    v
}

/// A note, its past and `about`: the file's bytes are synced first, then it gets its name, then its
/// folder is synced.
#[test]
fn on_the_disk_in_this_order() {
    let f = Folder::new("order-of-sync");
    let mut k = f.open("a");
    let eye = Eye::on(&f);
    let id = k.make("the first text\n", NOW).unwrap();
    k.slot(&id, Some(2)).unwrap();
    k.settle().unwrap();
    let new = eye.synced();
    // New or replacing an old file, the text is wholly on the disk while it is still in `tmp`.
    let saved = |all: &[Synced], text: &[u8]| {
        let file = when(all, "the note", |s| {
            s.path.starts_with(".utakata/tmp") && s.all.get(&s.path).is_some_and(|b| b == text)
        });
        assert!(!notes(&all[file]).contains(&text), "it had its name before it was on the disk");
        let folder = when(all, "the folder of the notes", |s| s.path.as_os_str().is_empty() && notes(s) == [text]);
        assert!(file < folder);
        // Under its own name the note was never half written.
        for s in all {
            for n in notes(s) {
                assert!(n == text || n.starts_with(b"the "), "{:?}", String::from_utf8_lossy(n))
            }
        }
        file
    };
    saved(&new, b"the first text\n");
    let about = when(&new, "what is beside the notes", |s| {
        s.path.starts_with(".utakata/tmp") && s.path.as_os_str().as_bytes().windows(7).any(|w| w == b"/about.")
    });
    assert!(
        about
            < when(&new, "the folder of that", |s| s.path == Path::new(".utakata")
                && s.all.contains_key(Path::new(".utakata/about")))
    );

    k.write(&id, "the second text\n", NOW + 90_000).unwrap();
    k.settle().unwrap();
    let again = eye.synced();
    let file = saved(&again, b"the second text\n");
    // The old version is on the disk, with the folders that lead to it, before the new one replaces it.
    let own = Path::new(".utakata/past").join(&id).join("a");
    let past = when(&again, "the past", |s| s.path == own && versions(&s.all[&own]) == ["the first text\n"]);
    let holds = |s: &Synced| s.all.contains_key(&own);
    let of_note = when(&again, "the folder of its past", |s| Some(&*s.path) == own.parent() && holds(s));
    let of_all = when(&again, "the folder of all pasts", |s| s.path == Path::new(".utakata/past") && holds(s));
    for i in [past, of_note, of_all] {
        assert!(i < file);
        assert_eq!(notes(&again[i]), [b"the first text\n"])
    }

    // A picture, and the folder it is in.
    let p = k.put_file("a.png", b"picture").unwrap();
    k.settle().unwrap();
    let all = eye.synced();
    when(&all, "the picture", |s| s.all.get(&s.path).is_some_and(|b| b == b"picture"));
    when(&all, "the folder of the pictures", |s| s.path == Path::new("files") && s.all.contains_key(Path::new(&p)));

    // Into the bin: the folder it left and the one it came to.
    k.throw(&id, NOW + 91_000).unwrap();
    k.settle().unwrap();
    let all = eye.synced();
    for d in ["", ".utakata/thrown"] {
        when(&all, d, |s| s.path == Path::new(d) && notes(s).is_empty());
    }
}

/// A note deleted for good does not come back after a power cut.
#[test]
fn gone_for_good_is_on_the_disk() {
    let f = Folder::new("sync-forget");
    let mut k = f.open("a");
    let id = k.make("the first secret\n", NOW).unwrap();
    k.settle().unwrap();
    k.write(&id, "another secret\n", NOW + 90_000).unwrap();
    k.settle().unwrap();
    k.throw(&id, NOW + 91_000).unwrap();
    k.settle().unwrap();
    ms(1200);
    k.settle().unwrap();
    let eye = Eye::on(&f);
    k.forget(&id).unwrap();
    k.settle().unwrap();
    let all = eye.synced();
    // The file goes through `tmp`. Left there, the next start would take it for a text that was not saved.
    for d in [".utakata/thrown", ".utakata/tmp", ".utakata/past", ".utakata"] {
        when(&all, d, |s| {
            s.path == Path::new(d)
                && !s.all.iter().any(|(p, b)| {
                    p.to_string_lossy().contains(&id)
                        || b.windows(6).any(|w| w == b"secret")
                        || String::from_utf8_lossy(b).contains(&id)
                })
        });
    }
}

/// Only the user can read the notes, whatever the permissions of the home folder.
#[test]
fn for_nobody_else() {
    let f = Folder::new("modes");
    let top = f.0.join("deep/notes");
    let mut k = Keep::open_as(&top, "a").unwrap();
    let id = k.make("mine\n", NOW).unwrap();
    k.put_file("a.png", b"picture").unwrap();
    let other = k.make("in the bin\n", NOW).unwrap();
    k.settle().unwrap();
    k.write(&id, "still mine\n", NOW + 90_000).unwrap();
    k.throw(&other, NOW + 90_000).unwrap();
    k.settle().unwrap();
    let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
    let own = [
        k.path(&id).unwrap(),
        top.join(".utakata/about"),
        top.join(".utakata/tmp/lock"),
        top.join(".utakata/past").join(&id).join("a"),
    ];
    for p in own {
        assert_eq!(mode(&p), 0o600, "{p:?}")
    }
    for n in fs::read_dir(top.join(".utakata/thrown")).unwrap().flatten() {
        assert_eq!(mode(&n.path()), 0o600, "{n:?}")
    }
    for d in ["", "files", ".utakata", ".utakata/thrown", ".utakata/tmp", ".utakata/past"]
        .map(|d| top.join(d))
        .into_iter()
        .chain([top.join(".utakata/past").join(&id)])
    {
        assert_eq!(mode(&d), 0o700, "{d:?}")
    }
    // If the user changes a file's permissions, a save keeps them.
    for m in [0o644, 0o600] {
        fs::set_permissions(k.path(&id).unwrap(), fs::Permissions::from_mode(m)).unwrap();
        k.look().unwrap();
        k.write(&id, &format!("mode {m}\n"), NOW + 91_000 + u64::from(m)).unwrap();
        k.settle().unwrap();
        assert_eq!(mode(&k.path(&id).unwrap()), m);
        assert_eq!(fs::read_to_string(k.path(&id).unwrap()).unwrap(), format!("mode {m}\n"));
    }
    // The archive of everything is private too.
    let tar = f.0.join("all.tar");
    k.give_all(&tar).unwrap();
    assert_eq!(mode(&tar), 0o600);
}

/// A disk that takes a file only in parts, one that fills up halfway, and one that fails.
#[test]
fn half_a_file_is_none() {
    let f = Folder::new("half");
    let mut k = f.open("a");
    let id = k.make("before\n", NOW).unwrap();
    k.settle().unwrap();
    let eye = Eye::on(&f);
    let there = |k: &Keep| fs::read_to_string(k.path(&id).unwrap()).unwrap();
    let text = |n: usize| format!("{n}\n{}", "a line of many\n".repeat(200));
    eye.disk(Disk::Slow(100));
    k.write(&id, &text(1), NOW + 1).unwrap();
    k.settle().unwrap();
    assert_eq!(there(&k), text(1));
    for (n, disk) in [(2, Disk::Full(0)), (3, Disk::Full(1000)), (4, Disk::Broken)] {
        eye.disk(disk);
        k.write(&id, &text(n), NOW + n as u64).unwrap();
        let e = k.settle().unwrap_err().to_string();
        assert!(e.contains(if disk == Disk::Broken { "could not be saved" } else { "The disk is full" }), "{n}: {e}");
        assert!(k.trouble().is_some(), "{n}");
        assert_eq!(k.note(&id).unwrap().text, text(n));
        // The old file is whole, and no half one is left: the next start would take it for a text of ours.
        assert_eq!(there(&k), text(if n == 2 { 1 } else { n - 1 }), "{n}");
        for (p, b) in tree(&f.0.join(".utakata/tmp")) {
            assert!(
                p == Path::new("lock") || b == b"before\n" || (1..n).any(|n| b == text(n).as_bytes()),
                "{n}: {p:?} has {} bytes",
                b.len()
            )
        }
        eye.disk(Disk::Good);
        k.settle().unwrap();
        assert_eq!((there(&k), k.trouble()), (text(n), None));
        ms(1100);
    }
}

/// All earlier versions of a note are in one file that grows. One that was cut off, by a crash or a full
/// disk, harms neither those before it nor those after it.
#[test]
fn a_past_cut_off_goes_on() {
    let f = Folder::new("cut-past");
    let mut k = f.open("a");
    let text = |n: u64| format!("version {n}\n{}", format!("words of the {n}. time\n").repeat(20));
    let id = k.make(&text(0), NOW).unwrap();
    k.settle().unwrap();
    let save = |k: &mut Keep, n: u64| {
        k.write(&id, &text(n), NOW + n * 90_000).unwrap();
        k.settle()
    };
    for n in 1..4 {
        save(&mut k, n).unwrap()
    }
    let path = f.0.join(".utakata/past").join(&id).join("a");
    let whole = |want: std::ops::Range<u64>| {
        let b = fs::read(&path).unwrap();
        let mut got = vec![];
        assert_eq!(
            past::read(&b, |p| got.push(p.text.to_string())).0,
            b.len(),
            "something comes after the last version"
        );
        assert_eq!(got, want.map(text).collect::<Vec<_>>());
    };
    whole(0..3);
    // A crash cut off the last version: only a part of its bytes is there.
    let b = fs::read(&path).unwrap();
    fs::write(&path, [&b[..], &b[..b.len() / 3]].concat()).unwrap();
    save(&mut k, 4).unwrap();
    whole(0..4);
    // The disk fills up in the middle of a version. The note is saved, its old version when there is room.
    let eye = Eye::on(&f);
    for (n, room) in [(5, 0), (6, 40)] {
        eye.disk(Disk::NoPast(room));
        assert!(save(&mut k, n).unwrap_err().to_string().contains("how it was before"));
        assert_eq!(fs::read_to_string(f.0.join(&f.files()[0])).unwrap(), text(n));
        whole(0..n - 1);
        eye.disk(Disk::Good);
        k.settle().unwrap();
        whole(0..n);
    }
}

/// Another machine's file arrives under the very name that a new note was about to get.
#[test]
fn a_new_note_takes_nobodys_place() {
    let f = Folder::new("taken");
    let mut k = f.open("a");
    let id = k.make("Plan\nof ours\n", NOW).unwrap();
    let path = f.0.join(name::file("Plan\nof ours\n", &id));
    fs::write(&path, "Plan\nof theirs\n").unwrap();
    k.settle().unwrap();
    k.look().unwrap();
    k.settle().unwrap();
    let past = k.past(&id).unwrap();
    for w in ["of ours", "of theirs"] {
        assert!(k.note(&id).unwrap().text.contains(w), "{w}: {:?}", k.note(&id));
        assert!(fs::read_to_string(k.path(&id).unwrap()).unwrap().contains(w));
    }
    assert!(past.iter().any(|p| p.text == "Plan\nof theirs\n"), "{past:?}");
    assert_eq!((k.notes().len(), f.files().len()), (1, 1));
}

/// After a save the old file is kept aside for a moment. If the program ends then, a note deleted for good
/// must not come back from there.
#[test]
fn gone_for_good_leaves_nothing_aside() {
    let f = Folder::new("forget-aside");
    let mut k = f.open("a");
    let id = k.make("a secret\n", NOW).unwrap();
    k.settle().unwrap();
    k.write(&id, "another secret\n", NOW + 1).unwrap();
    k.settle().unwrap();
    k.throw(&id, NOW + 2).unwrap();
    k.forget(&id).unwrap();
    let left: Vec<_> = tree(&f.0).into_iter().filter(|(_, b)| b.windows(6).any(|w| w == b"secret")).collect();
    assert!(left.is_empty(), "{left:?}");
}
