//! Nothing that was written is lost: notes on a real disk, saved, changed by others, cut off in the middle.

use super::*;
use std::{fs, path::PathBuf, thread::sleep, time::Duration};

fn ms(n: u64) {
    sleep(Duration::from_millis(n))
}

pub struct Folder(pub PathBuf);
impl Folder {
    pub fn new(name: &str) -> Folder {
        let p = std::env::temp_dir().join(format!("utakata-keep-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        Folder(p)
    }
    pub fn open(&self, machine: &str) -> Keep {
        Keep::open_as(&self.0, machine).unwrap()
    }
    pub fn files(&self) -> Vec<String> {
        let mut v: Vec<_> = fs::read_dir(&self.0)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".md"))
            .collect();
        v.sort();
        v
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

mod give;
mod hard;
mod measure;
mod outside;
mod power;

const NOW: u64 = 1_790_000_000_000;

#[test]
fn writes_and_reads() {
    let f = Folder::new("simple");
    let mut k = f.open("a");
    let one = k.make("# Shopping\nmilk\n", NOW).unwrap();
    let two = k.make("", NOW).unwrap();
    k.write(&two, "Second", NOW + 5).unwrap();
    k.slot(&one, Some(3)).unwrap();
    k.settle().unwrap();
    assert_eq!(f.files(), [format!("Second ~{two}.md"), format!("Shopping ~{one}.md")]);
    k.write(&one, "# Food\nmilk\neggs", NOW + 9).unwrap();
    k.lock(&two, true).unwrap();
    assert!(k.write(&two, "x", NOW).is_err());
    let want = k.notes().to_vec();
    drop(k);
    assert_eq!(f.files(), [format!("Food ~{one}.md"), format!("Second ~{two}.md")]);
    assert_eq!(fs::read_to_string(f.0.join(format!("Food ~{one}.md"))).unwrap(), "# Food\nmilk\neggs");
    let mut k = f.open("a");
    assert_eq!(k.notes(), want);
    k.throw(&one, NOW + 10).unwrap();
    assert_eq!(k.notes().len(), 1);
    drop(k);
    let mut k = f.open("a");
    assert_eq!(k.thrown()[0].thrown, Some(NOW + 10));
    k.bring_back(&one).unwrap();
    assert_eq!(k.notes()[0].id, one);
    k.settle().unwrap();
    drop(k);
    assert_eq!(f.open("a").notes()[0].text, "# Food\nmilk\neggs");
    assert_eq!(fs::read_dir(f.0.join(".utakata/tmp")).unwrap().count(), 1, "only the lock");
}

#[test]
fn saves_by_itself() {
    let f = Folder::new("itself");
    let mut k = f.open("a");
    let id = k.make("one", NOW).unwrap();
    for i in 0..20 {
        k.write(&id, &format!("one {i}"), NOW + i).unwrap();
        ms(50)
    }
    assert!(
        fs::read_to_string(f.0.join(&f.files()[0])).unwrap().starts_with("one "),
        "nothing after a second of writing without a pause"
    );
    ms(500);
    assert_eq!(fs::read_to_string(f.0.join(&f.files()[0])).unwrap(), "one 19");
}

#[test]
fn past_and_back() {
    let f = Folder::new("past");
    let mut k = f.open("a");
    let id = k.make("first words", NOW).unwrap();
    k.settle().unwrap();
    k.write(&id, "second words", NOW + 90_000).unwrap();
    k.settle().unwrap();
    // Within a minute no second version is kept, unless much text is deleted.
    k.write(&id, "third words", NOW + 95_000).unwrap();
    k.settle().unwrap();
    let texts = |k: &Keep| k.past(&id).unwrap().into_iter().map(|p| p.text).collect::<Vec<_>>();
    assert_eq!(texts(&k), ["first words"]);
    let long = format!("third words\n{}", "and very much more\n".repeat(5));
    k.write(&id, &long, NOW + 96_000).unwrap();
    k.settle().unwrap();
    k.write(&id, "", NOW + 97_000).unwrap();
    k.settle().unwrap();
    assert_eq!(texts(&k), [&long[..], "first words"]);
    let then = k.past(&id).unwrap()[1].clone();
    assert_eq!(k.past_times(&id).unwrap(), k.past(&id).unwrap().iter().map(|p| p.at).collect::<Vec<_>>());
    assert_eq!(k.past_at(&id, then.at).unwrap(), then);
    k.write(&id, "only here", NOW + 98_000).unwrap();
    k.go_back(&id, &then, NOW + 99_000).unwrap();
    assert_eq!(k.note(&id).unwrap().text, "first words");
    k.settle().unwrap();
    let undo = k.past(&id).unwrap()[0].clone();
    assert_eq!(undo.text, "only here");
    k.go_back(&id, &undo, NOW + 99_500).unwrap();
    assert_eq!(k.note(&id).unwrap().text, "only here");
    // A note in the bin still has its past, after a new start too.
    k.throw(&id, NOW + 100_000).unwrap();
    drop(k);
    let k = f.open("a");
    assert!(texts(&k).contains(&"first words".to_string()));
}

#[test]
fn goes_by_itself() {
    const DAY: u64 = 86_400_000;
    let f = Folder::new("goes");
    let mut k = f.open("a");
    let ids: Vec<Id> = (0..5).map(|i| k.make(&format!("note {i}"), NOW + i).unwrap()).collect();
    k.slot(&ids[0], Some(1)).unwrap();
    k.lock(&ids[1], true).unwrap();
    k.goes_after(&ids[2], Some(3 * DAY)).unwrap();
    assert!(k.tidy(NOW + 900 * DAY).unwrap().len() == 1, "only the note that has a time set");
    k.bring_back(&ids[2]).unwrap();
    k.goes_after(&ids[2], None).unwrap();
    // On the day the rule is set nothing goes, however old it is.
    let now = NOW + 1000 * DAY;
    k.set_rules(Rules { thrown_days: Some(30), goes_after: Some(7 * DAY) }, now).unwrap();
    assert!(k.tidy(now + DAY).unwrap().is_empty());
    k.write(&ids[3], "touched", now + 5 * DAY).unwrap();
    assert_eq!(k.tidy(now + 8 * DAY).unwrap(), [Change::Gone(ids[2].clone()), Change::Gone(ids[4].clone())]);
    drop(k);
    let mut k = f.open("a");
    assert_eq!(k.notes().iter().map(|n| &n.id).collect::<Vec<_>>(), [&ids[3], &ids[1], &ids[0]]);
    assert_eq!(k.note(&ids[3]).unwrap().goes, Some(now + 12 * DAY));
    k.tidy(now + 9 * DAY).unwrap();
    assert_eq!(k.thrown().len(), 2);
    k.tidy(now + 39 * DAY).unwrap();
    assert!(k.thrown().iter().all(|n| n.id == ids[3]), "{:?}", k.thrown());
    k.settle().unwrap();
}

/// An old note that was just added or brought back is not thrown away at once.
#[test]
fn what_comes_back_has_its_time_again() {
    const DAY: u64 = 86_400_000;
    let (f, other) = (Folder::new("again"), Folder::new("again-other"));
    let now = look::clock();
    let mut k = f.open("a");
    let id = k.make("old", now - 40 * DAY).unwrap();
    k.set_rules(Rules { thrown_days: Some(30), goes_after: Some(7 * DAY) }, now - 30 * DAY).unwrap();
    assert_eq!(k.tidy(now).unwrap(), [Change::Gone(id.clone())]);
    k.bring_back(&id).unwrap();
    assert!(k.tidy(now + DAY).unwrap().is_empty(), "it went again");
    // Two old files: one is copied into the folder, one is imported.
    for (folder, name) in [(&f, "copied.md"), (&other, "taken.md")] {
        let p = folder.0.join(name);
        fs::write(&p, name.trim_end_matches(".md")).unwrap();
        fs::File::options()
            .append(true)
            .open(&p)
            .unwrap()
            .set_modified(std::time::UNIX_EPOCH + Duration::from_millis(now - 400 * DAY))
            .unwrap();
    }
    k.look().unwrap();
    k.take_in(&other.0.join("taken.md")).unwrap();
    assert_eq!(k.notes().len(), 3);
    assert!(k.tidy(now + DAY).unwrap().is_empty(), "an old file went at once");
    drop(k);
    // Nor after a new start. In the end they go like any other.
    let mut k = f.open("a");
    assert!(k.tidy(now + 2 * DAY).unwrap().is_empty());
    assert_eq!(k.tidy(now + 8 * DAY).unwrap().len(), 3);
}

#[test]
fn order() {
    let f = Folder::new("order");
    let mut k = f.open("a");
    let ids: Vec<Id> = (0..6).map(|i| k.make(&format!("n{i}"), NOW).unwrap()).collect();
    let mut want: Vec<Id> = ids.iter().rev().cloned().collect();
    let mut c = chance::Chance(9);
    for _ in 0..400 {
        // Mostly into the same gap, so that its room runs out.
        let id = want[c.below(6)].clone();
        let next = if c.below(8) == 0 { None } else { Some(want[1 + c.below(2)].clone()) };
        if next.as_ref() == Some(&id) {
            continue;
        }
        k.put_before(&id, next.as_deref()).unwrap();
        want.retain(|i| *i != id);
        let at = next.map_or(want.len(), |n| want.iter().position(|i| *i == n).unwrap());
        want.insert(at, id);
        k.arrange();
        assert_eq!(k.notes().iter().map(|n| n.id.clone()).collect::<Vec<_>>(), want);
    }
    for _ in 0..100 {
        let (id, at) = (want[c.below(6)].clone(), c.below(8));
        k.place(&id, at).unwrap();
        want.retain(|i| *i != id);
        want.insert(at.min(5), id);
        k.arrange();
        assert_eq!(k.notes().iter().map(|n| n.id.clone()).collect::<Vec<_>>(), want);
    }
    assert!(k.place("nobody", 0).is_err());
    assert_eq!(k.folder(), f.0.canonicalize().unwrap());
    k.to_front(&want[3]).unwrap();
    k.slot(&ids[0], Some(4)).unwrap();
    k.slot(&ids[1], Some(4)).unwrap();
    assert_eq!(k.in_slot(4).unwrap().id, ids[1]);
    drop(k);
    let k = f.open("a");
    assert_eq!(k.notes()[0].id, want[3]);
    assert_eq!((k.note(&ids[0]).unwrap().slot, k.note(&ids[1]).unwrap().slot), (None, Some(4)));
}

/// A note comes back into its slot, unless another one is in it by then.
#[test]
fn a_slot_is_remembered_in_the_bin() {
    let f = Folder::new("slot-bin");
    let mut k = f.open("a");
    let (one, two) = (k.make("One", NOW).unwrap(), k.make("Two", NOW + 1).unwrap());
    let slots = |k: &Keep| [&one, &two].map(|i| k.note(i).unwrap().slot);
    k.slot(&one, Some(4)).unwrap();
    k.throw(&one, NOW + 2).unwrap();
    assert!(k.in_slot(4).is_none() && slots(&k) == [None, None]);
    drop(k);
    let mut k = f.open("a");
    assert!(k.in_slot(4).is_none() && slots(&k) == [None, None]);
    k.bring_back(&one).unwrap();
    assert_eq!(slots(&k), [Some(4), None]);
    drop(k);
    let mut k = f.open("a");
    assert_eq!(slots(&k), [Some(4), None]);
    // Taken meanwhile: whoever has it keeps it, also after the next start.
    k.throw(&one, NOW + 3).unwrap();
    k.slot(&two, Some(4)).unwrap();
    k.bring_back(&one).unwrap();
    assert_eq!(slots(&k), [None, Some(4)]);
    drop(k);
    let mut k = f.open("a");
    assert_eq!(slots(&k), [None, Some(4)]);
    // Taken out of it on purpose, it has none to come back to.
    k.slot(&two, None).unwrap();
    k.throw(&two, NOW + 4).unwrap();
    k.bring_back(&two).unwrap();
    assert_eq!(slots(&k), [None, None]);
}

#[test]
fn blank_ones_leave_nothing() {
    let f = Folder::new("blank");
    let mut k = f.open("a");
    let id = k.make("", NOW).unwrap();
    k.settle().unwrap();
    assert!(f.files().is_empty());
    k.throw(&id, NOW).unwrap();
    assert!(k.thrown().is_empty());
    // Typed in and emptied again before it was saved.
    let id = k.make("x", NOW).unwrap();
    k.write(&id, "", NOW).unwrap();
    k.settle().unwrap();
    assert!(f.files().is_empty());
    assert_eq!(k.path(&id), None);
    k.write(&id, "words", NOW).unwrap();
    k.settle().unwrap();
    assert_eq!(f.files().len(), 1);
    assert!(k.path(&id).unwrap().ends_with(&f.files()[0]));
    assert_eq!(k.make("a", 5).unwrap().len(), 9);
}

#[test]
fn times_before_all_ids() {
    let f = Folder::new("clock");
    let mut k = f.open("a");
    let ids: Vec<Id> = [0, 5, 1_700_000_000_000, 5].iter().map(|t| k.make("n", *t).unwrap()).collect();
    let want: Vec<Id> = ids.iter().rev().cloned().collect();
    let order = |k: &Keep| k.notes().iter().map(|n| n.id.clone()).collect::<Vec<_>>();
    assert_eq!(order(&k), want);
    drop(k);
    let mut k = f.open("a");
    assert_eq!(order(&k), want);
    assert_eq!(k.note(&ids[2]).unwrap().made, 1_700_000_000_000);
    // A folder full of old notes, all from the same moment.
    let old = Folder::new("old");
    let then = std::time::UNIX_EPOCH + Duration::from_secs(1_500_000_000);
    for i in 0..500 {
        let p = old.0.join(format!("{i}.txt"));
        fs::write(&p, format!("{i} old")).unwrap();
        fs::File::options().append(true).open(p).unwrap().set_modified(then).unwrap()
    }
    assert_eq!(k.take_in(&old.0).unwrap().notes.len(), 500);
    k.settle().unwrap();
    assert_eq!(f.files().len(), 504);
}
