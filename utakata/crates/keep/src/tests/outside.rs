//! Other programs change the files: editors, Syncthing, a second Utakata.
use super::*;
use std::{ffi::OsStr, os::unix::ffi::OsStrExt};

fn file(f: &Folder, id: &str) -> PathBuf {
    f.0.join(f.files().into_iter().find(|n| n.contains(id)).unwrap())
}

#[test]
fn another_editor() {
    let f = Folder::new("editor");
    let mut k = f.open("a");
    let id = k.make("one\ntwo\nthree\n", NOW).unwrap();
    k.settle().unwrap();
    assert_eq!(k.look().unwrap(), []);
    // Our own save is not taken for somebody else's.
    assert!(k.disk.lock().known[&id].own && k.disk.lock().records.is_empty());
    let p = file(&f, &id);
    // Written in place.
    fs::write(&p, "one\ntwo\nthree\nfour\n").unwrap();
    assert_eq!(k.look().unwrap(), [Change::Text(id.clone())]);
    assert_eq!(k.note(&id).unwrap().text, "one\ntwo\nthree\nfour\n");
    assert_eq!(k.past(&id).unwrap()[0].text, "one\ntwo\nthree\n");
    // As Vim saves: it moves the old file aside and writes a new one a moment later.
    fs::rename(&p, f.0.join("aside~")).unwrap();
    assert_eq!(k.look().unwrap(), []);
    ms(100);
    fs::write(&p, "one\ntwo\nthree\nfive\n").unwrap();
    fs::remove_file(f.0.join("aside~")).unwrap();
    assert_eq!(k.look().unwrap(), [Change::Text(id.clone())]);
    // Both change it: we at the top, they at the end, and one line is changed by both.
    k.write(&id, "ONE\ntwo\nthree a\nfive\n", NOW + 5).unwrap();
    fs::write(&p, "one\ntwo\nthree b\nfive\nsix\n").unwrap();
    k.settle().unwrap();
    assert_eq!(k.look().unwrap(), [Change::Text(id.clone())]);
    assert_eq!(k.note(&id).unwrap().text, "ONE\ntwo\nthree a\nthree b\nfive\nsix\n");
    k.settle().unwrap();
    assert_eq!(fs::read_to_string(file(&f, &id)).unwrap(), k.note(&id).unwrap().text);
    assert_eq!(k.look().unwrap(), []);
    let past: Vec<_> = k.past(&id).unwrap().into_iter().map(|p| p.text).collect();
    assert!(
        past.contains(&"ONE\ntwo\nthree a\nfive\n".into()) && past.contains(&"one\ntwo\nthree b\nfive\nsix\n".into()),
        "{past:?}"
    );
}

#[test]
fn who_has_not_looked_takes_nothing_away() {
    let f = Folder::new("told");
    let mut k = f.open("a");
    let id = k.make("a\nb\n", NOW).unwrap();
    k.settle().unwrap();
    k.write(&id, "a\nb\nours\n", NOW).unwrap();
    fs::write(file(&f, &id), "theirs\na\nb\n").unwrap();
    // `settle` merges both. The window still shows the old text and goes on writing.
    k.settle().unwrap();
    k.write(&id, "a\nb\nours and more\n", NOW).unwrap();
    k.edit(&id, 0..1, "A", NOW).unwrap();
    assert_eq!(k.note(&id).unwrap().text, "A\ntheirs\nb\nours and more\n");
    assert_eq!(k.look().unwrap(), [Change::Text(id.clone())]);
    assert!(k.edit(&id, 900..901, "", NOW).is_err());
}

#[test]
fn files_come_go_and_move() {
    let f = Folder::new("files");
    let mut k = f.open("a");
    fs::write(f.0.join("groceries.md"), "bread\n").unwrap();
    fs::write(f.0.join("not a note.txt"), "x").unwrap();
    fs::write(f.0.join(".hidden.md"), "x").unwrap();
    let c = k.look().unwrap();
    let [Change::Made(id)] = &c[..] else { panic!("{c:?}") };
    k.write(id, "bread\nbutter\n", NOW).unwrap();
    k.slot(id, Some(2)).unwrap();
    k.settle().unwrap();
    // A file that somebody else named keeps its name.
    assert_eq!(f.files(), [".hidden.md", "groceries.md"]);
    fs::rename(f.0.join("groceries.md"), f.0.join("food.md")).unwrap();
    k.look().unwrap();
    assert_eq!((k.notes().len(), k.in_slot(2).map(|n| &n.id)), (1, Some(id)));
    // Deleted from outside: it is gone only after a moment, and can be brought back.
    fs::remove_file(f.0.join("food.md")).unwrap();
    assert_eq!(k.look().unwrap(), []);
    ms(450);
    assert_eq!(k.look().unwrap(), [Change::Gone(id.clone())]);
    k.settle().unwrap();
    k.bring_back(id).unwrap();
    k.settle().unwrap();
    assert_eq!(fs::read_to_string(f.0.join("food.md")).unwrap(), "bread\nbutter\n");
    // Deleted while we write in it: it stays.
    k.write(id, "bread\nbutter\njam\n", NOW).unwrap();
    fs::remove_file(f.0.join("food.md")).unwrap();
    k.settle().unwrap();
    assert_eq!(k.notes().len(), 1);
    assert_eq!(f.files().len(), 2);
    drop(k);
    let k = f.open("a");
    assert_eq!((k.notes().len(), k.notes()[0].text.as_str(), k.thrown().len()), (1, "bread\nbutter\njam\n", 0));
}

#[test]
fn odd_names_and_odd_texts() {
    let f = Folder::new("odd");
    let names: Vec<&[u8]> = vec![
        b"new\nline.md",
        b"-rf.md",
        b"\xff\xfe.md",
        "日本 語.md".as_bytes(),
        b"a%20b=c.md",
        b"~.md",
        b"x ~zzzzzzzzz.md",
    ];
    for n in &names {
        fs::write(f.0.join(OsStr::from_bytes(n)), n).unwrap()
    }
    fs::write(f.0.join("latin.md"), b"caf\xe9\n").unwrap();
    fs::write(f.0.join("windows.md"), "one\r\ntwo\r\n").unwrap();
    fs::write(f.0.join("mixed.md"), "one\r\ntwo\n").unwrap();
    fs::write(f.0.join("empty.md"), "").unwrap();
    fs::create_dir(f.0.join("folder.md")).unwrap();
    fs::write(f.0.join("elsewhere"), "over there").unwrap();
    std::os::unix::fs::symlink(f.0.join("elsewhere"), f.0.join("link.md")).unwrap();
    std::os::unix::fs::symlink(f.0.join("nowhere"), f.0.join("broken.md")).unwrap();
    let mut k = f.open("a");
    assert_eq!(k.notes().len(), names.len() + 5);
    let find = |k: &Keep, t: &str| k.notes().iter().find(|n| n.text == t).unwrap_or_else(|| panic!("{t}")).id.clone();
    let (l, w, m, s) =
        (find(&k, "caf\u{fffd}\n"), find(&k, "one\ntwo\n"), find(&k, "one\r\ntwo\n"), find(&k, "over there"));
    for id in [&l, &s] {
        assert!(k.note(id).unwrap().locked && k.write(id, "x", NOW).is_err() && k.lock(id, false).is_err());
    }
    k.write(&w, "one\nand\ntwo\n", NOW).unwrap();
    k.write(&m, "one\r\n2\n", NOW).unwrap();
    k.settle().unwrap();
    assert_eq!(fs::read_to_string(f.0.join("windows.md")).unwrap(), "one\r\nand\r\ntwo\r\n");
    assert_eq!(fs::read_to_string(f.0.join("mixed.md")).unwrap(), "one\r\n2\n");
    let ids: Vec<Id> = k.notes().iter().map(|n| n.id.clone()).collect();
    for id in &ids {
        if !k.note(id).unwrap().locked {
            let t = format!("{}+", k.note(id).unwrap().text);
            k.write(id, &t, NOW).unwrap()
        }
    }
    drop(k);
    assert_eq!(fs::read(f.0.join("latin.md")).unwrap(), b"caf\xe9\n");
    for n in &names {
        let mut want = n.to_vec();
        if !want.is_ascii() && std::str::from_utf8(&want).is_err() {
            assert_eq!(fs::read(f.0.join(OsStr::from_bytes(n))).unwrap(), want)
        } else {
            want.push(b'+');
            assert_eq!(fs::read(f.0.join(OsStr::from_bytes(n))).unwrap(), want)
        }
    }
    let mut k = f.open("a");
    let mut again: Vec<Id> = k.notes().iter().map(|n| n.id.clone()).collect();
    let mut ids = ids;
    again.sort();
    ids.sort();
    assert_eq!(again, ids);
    // Into the bin and back, the bytes stay the same.
    k.throw(&l, NOW).unwrap();
    k.settle().unwrap();
    k.bring_back(&l).unwrap();
    k.settle().unwrap();
    assert_eq!(fs::read(f.0.join("latin.md")).unwrap(), b"caf\xe9\n");
    // Without the `.utakata` folder all notes are still there.
    drop(k);
    fs::remove_dir_all(f.0.join(".utakata")).unwrap();
    assert_eq!(f.open("a").notes().len(), names.len() + 5);
}

#[test]
fn conflict_files() {
    let f = Folder::new("conflict");
    let mut k = f.open("a");
    let id = k.make("base\nmiddle\nend\n", NOW).unwrap();
    k.settle().unwrap();
    let p = file(&f, &id);
    let c = p.to_string_lossy().replace(".md", ".sync-conflict-20261222-101112-ABCDEF7.md");
    fs::write(&c, "base\nmiddle\nend\ntheirs\n").unwrap();
    k.write(&id, "ours\nbase\nmiddle\nend\n", NOW + 3).unwrap();
    k.look().unwrap();
    assert_eq!(k.note(&id).unwrap().text, "ours\nbase\nmiddle\nend\ntheirs\n");
    k.settle().unwrap();
    assert!(!PathBuf::from(&c).exists());
    assert_eq!(k.notes().len(), 1);
    // A conflict file without its note becomes the note.
    fs::write(f.0.join("plan.sync-conflict-20261222-101112-ABCDEF7.md"), "plan").unwrap();
    k.look().unwrap();
    k.settle().unwrap();
    assert!(f.0.join("plan.md").exists() && k.titled("PLAN").is_some());
    // Of two versions of `about`, the later line of each note counts.
    k.slot(&id, Some(1)).unwrap();
    k.settle().unwrap();
    fs::write(f.0.join(".utakata/about.sync-conflict-20261222-101112-ABCDEF7"), format!("{id} set=999 slot=7\n"))
        .unwrap();
    assert!(k.look().unwrap().contains(&Change::Text(id.clone())));
    assert_eq!(k.note(&id).unwrap().slot, Some(7));
    k.settle().unwrap();
    assert_eq!(
        fs::read_dir(f.0.join(".utakata"))
            .unwrap()
            .filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().contains("sync"))
            .count(),
        0
    );
}

/// A file that is not UTF-8 is never written to, so a conflict file beside it stays separate.
#[test]
fn a_conflict_beside_what_can_only_be_read() {
    let f = Folder::new("conflict-latin");
    fs::write(f.0.join("latin.md"), b"caf\xe9\n").unwrap();
    let mut k = f.open("a");
    let c = f.0.join("latin.sync-conflict-20261222-101112-ABCDEF7.md");
    fs::write(&c, "tea\n").unwrap();
    k.look().unwrap();
    k.settle().unwrap();
    drop(k);
    drop(f.open("a"));
    assert_eq!(fs::read(f.0.join("latin.md")).unwrap(), b"caf\xe9\n");
    assert_eq!(fs::read(&c).unwrap(), b"tea\n");
}

/// One unreadable file does not hide the other notes, and its past is not deleted.
#[test]
fn one_that_cannot_be_read() {
    let f = Folder::new("unread");
    let mut k = f.open("a");
    let (one, two) = (k.make("one\n![](files/a.png)", NOW).unwrap(), k.make("two", NOW).unwrap());
    k.settle().unwrap();
    k.write(&one, "one again\n![](files/a.png)", NOW + 90_000).unwrap();
    k.settle().unwrap();
    let path = k.path(&one).unwrap();
    drop(k);
    let past = f.0.join(".utakata/past").join(&one);
    assert!(past.exists());
    // Not even root can read a link that points to itself.
    let away = f.0.join("away");
    fs::rename(&path, &away).unwrap();
    std::os::unix::fs::symlink(path.file_name().unwrap(), &path).unwrap();
    let mut k = f.open("a");
    assert_eq!((k.notes().len(), k.notes()[0].id.as_str(), k.unread().len()), (1, two.as_str(), 1));
    k.tidy(look::clock() + 400 * 24 * 60 * disk::MINUTE).unwrap();
    k.settle().unwrap();
    assert!(past.exists(), "its past is gone");
    // It can be read again, and the next look finds it.
    fs::remove_file(&path).unwrap();
    fs::rename(&away, &path).unwrap();
    ms(20);
    k.look().unwrap();
    assert_eq!(
        (k.notes().len(), k.unread().len(), k.note(&one).unwrap().text.as_str()),
        (2, 0, "one again\n![](files/a.png)")
    );
    drop(k);
    // A named pipe called `pipe.md` is not a note, and opening the folder does not hang on it.
    assert!(std::process::Command::new("mkfifo").arg(f.0.join("pipe.md")).status().unwrap().success());
    assert_eq!(f.open("a").notes().len(), 2);
}

/// `about` may come from another machine: an id in it that is really a path is refused.
#[test]
fn an_id_leads_nowhere_else() {
    let f = Folder::new("ids");
    drop(f.open("a"));
    fs::write(f.0.join(".utakata/about"), "../../gone set=1 file=plan.md\n").unwrap();
    fs::write(f.0.join("plan.md"), "plan").unwrap();
    let k = f.open("a");
    assert!(name::is_id(&k.notes()[0].id), "{}", k.notes()[0].id);
}

#[test]
fn two_at_once() {
    let f = Folder::new("two");
    let (mut a, mut b) = (f.open("a"), f.open("a"));
    let id = a.make("# From a\n", NOW).unwrap();
    a.settle().unwrap();
    assert_eq!(b.look().unwrap(), [Change::Made(id.clone())]);
    ms(20);
    b.slot(&id, Some(5)).unwrap();
    b.write(&id, "# From b\n", NOW + 1).unwrap();
    b.settle().unwrap();
    // The other one sees the new file name, and the slot from `about`.
    assert_eq!(a.look().unwrap(), [Change::Text(id.clone())]);
    assert_eq!((a.note(&id).unwrap().text.as_str(), a.note(&id).unwrap().slot), ("# From b\n", Some(5)));
    a.throw(&id, NOW + 2).unwrap();
    a.settle().unwrap();
    assert_eq!(b.look().unwrap(), [Change::Gone(id.clone())]);
    assert_eq!(b.thrown().len(), 1);
    b.bring_back(&id).unwrap();
    b.settle().unwrap();
    // It is there again, and in its slot again.
    assert_eq!(a.look().unwrap(), [Change::Made(id.clone()), Change::Text(id.clone())]);
    assert!(a.thrown().is_empty());
    assert_eq!((a.note(&id).unwrap().thrown, a.note(&id).unwrap().slot), (None, Some(5)));
}

#[test]
fn wakes_whoever_waits() {
    use rustix::event::{PollFd, PollFlags, Timespec, poll};
    let f = Folder::new("wakes");
    let mut k = f.open("a");
    let id = k.make("one", NOW).unwrap();
    k.settle().unwrap();
    k.look().unwrap();
    let rings = |k: &Keep, ms: i64| {
        poll(&mut [PollFd::new(k, PollFlags::IN)], Some(&Timespec { tv_sec: 0, tv_nsec: ms * 1_000_000 })).unwrap() == 1
    };
    assert!(!rings(&k, 100), "it rings and nobody is there");
    let p = file(&f, &id);
    fs::write(&p, "two").unwrap();
    assert!(rings(&k, 0));
    k.look().unwrap();
    assert!(!rings(&k, 0));
    fs::remove_file(&p).unwrap();
    assert!(rings(&k, 0));
    assert_eq!(k.look().unwrap(), []);
    assert!(rings(&k, 600), "nobody says that it is really gone");
    assert_eq!(k.look().unwrap(), [Change::Gone(id)]);
}

/// Another device changes a note in the bin just before we delete it for good.
#[test]
fn gone_for_good_is_only_what_was_seen() {
    let f = Folder::new("forget");
    let mut k = f.open("a");
    let long = |n: usize| format!("Draft\n{}", format!("number {n} of it\n").repeat(6));
    let ids: Vec<Id> = (0..4).map(|i| k.make(&long(i), NOW + i as u64).unwrap()).collect();
    k.settle().unwrap();
    for (i, id) in ids.iter().enumerate() {
        k.write(id, "Draft", NOW + 90_000).unwrap();
        k.settle().unwrap();
        k.throw(id, NOW + 100_000 + i as u64).unwrap();
    }
    k.settle().unwrap();
    k.look().unwrap();
    let bin = |id: &str| f.0.join(format!(".utakata/thrown/Draft ~{id}.md"));
    let past = |id: &str| f.0.join(".utakata/past").join(id).join("a");
    let whole = |id: &str| fs::read(past(id)).unwrap();
    let was = whole(&ids[0]);
    let put = |to: PathBuf| {
        fs::write(f.0.join("incoming"), "Draft\nwritten elsewhere").unwrap();
        fs::rename(f.0.join("incoming"), to).unwrap();
    };
    // Changed while in the bin.
    put(bin(&ids[0]));
    let e = k.forget(&ids[0]).unwrap_err().to_string();
    assert!(e.contains("changed"), "{e}");
    assert_eq!(
        (fs::read_to_string(bin(&ids[0])).unwrap().as_str(), whole(&ids[0])[..was.len()] == was),
        ("Draft\nwritten elsewhere", true)
    );
    assert_eq!(k.note(&ids[0]).unwrap().text, "Draft\nwritten elsewhere");
    // Brought back and changed.
    let was = whole(&ids[1]);
    fs::remove_file(bin(&ids[1])).unwrap();
    put(f.0.join(format!("Draft ~{}.md", ids[1])));
    assert!(k.forget(&ids[1]).is_err());
    k.settle().unwrap();
    assert!(whole(&ids[1]).starts_with(&was));
    assert_eq!(
        k.notes().iter().map(|n| (&n.id, n.text.as_str())).collect::<Vec<_>>(),
        [(&ids[1], "Draft\nwritten elsewhere")]
    );
    // Once we have seen the change, or when there was none, it goes.
    k.forget(&ids[0]).unwrap();
    k.forget(&ids[2]).unwrap();
    assert!(!past(&ids[0]).exists() && !past(&ids[2]).exists() && !bin(&ids[0]).exists() && !bin(&ids[2]).exists());
    // The same when old notes are cleared by themselves: one that cannot go does not hold up the others.
    put(bin(&ids[3]));
    let id = k.make("another", NOW).unwrap();
    k.throw(&id, NOW + 90_000).unwrap();
    k.settle().unwrap();
    k.tidy(NOW + 40 * 86_400_000).unwrap();
    assert_eq!(
        k.thrown().iter().map(|n| (&n.id, n.text.as_str())).collect::<Vec<_>>(),
        [(&ids[3], "Draft\nwritten elsewhere")]
    );
    assert!(past(&ids[3]).exists());
}

/// An empty note skips the bin when it is thrown away, but not if another program has just written in it.
#[test]
fn not_empty_any_more() {
    let f = Folder::new("notempty");
    fs::write(f.0.join("empty.md"), "").unwrap();
    let mut k = f.open("a");
    let id = k.notes()[0].id.clone();
    fs::write(f.0.join("empty.md"), "words").unwrap();
    k.throw(&id, NOW).unwrap();
    k.settle().unwrap();
    assert_eq!((k.notes().len(), k.thrown().iter().map(|n| n.text.as_str()).collect::<Vec<_>>()), (0, vec!["words"]));
}

/// A folder on a disk that can neither exchange two files nor link them, as some network folders are.
#[test]
fn a_disk_that_can_only_rename_keeps_the_note() {
    let f = Folder::new("rename");
    fs::write(f.0.join("one.md"), "words").unwrap();
    let mut k = f.open("a");
    let id = k.notes()[0].id.clone();
    k.disk.lock().plain = true;
    disk::UNABLE.lock().unwrap().push(f.0.canonicalize().unwrap());
    k.write(&id, "other words", NOW).unwrap();
    assert!(k.settle().is_err());
    assert_eq!(fs::read_to_string(f.0.join("one.md")).unwrap(), "words");
    assert_eq!(k.notes()[0].text, "other words");
}

/// Two versions written at the same time are both in the past, and the slider reaches each of them.
#[test]
fn two_at_one_time_in_the_past() {
    let f = Folder::new("onetime");
    let mut k = f.open("a");
    let id = k.make("base\nend\n", NOW).unwrap();
    k.settle().unwrap();
    let p = file(&f, &id);
    fs::write(p.to_string_lossy().replace(".md", ".sync-conflict-20261222-101112-ABCDEF7.md"), "base\ntheirs\nend\n")
        .unwrap();
    k.write(&id, "base\nours\nend\n", NOW + 3).unwrap();
    k.look().unwrap();
    k.settle().unwrap();
    let times = k.past_times(&id).unwrap();
    let mut each: Vec<_> = times.iter().map(|t| k.past_at(&id, *t).unwrap()).collect();
    for t in ["base\nours\nend\n", "base\ntheirs\nend\n"] {
        assert!(each.iter().any(|p| p.text == t), "{t:?} cannot be reached: {each:?}")
    }
    let mut all = k.past(&id).unwrap();
    // The list and the slider agree.
    for v in [&mut each, &mut all] {
        v.sort_by(|a, b| (a.at, &a.text).cmp(&(b.at, &b.text)));
        v.retain(|p| p.text != k.note(&id).unwrap().text)
    }
    assert_eq!(each, all);
}
