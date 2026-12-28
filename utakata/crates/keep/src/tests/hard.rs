//! No word may be lost when two programs write at once, the program is killed, or the disk is full or gone.
use super::*;
use crate::chance::Chance;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Command, Stdio},
    time::{Instant, SystemTime},
};

/// `UTAKATA_SEED=…` gives other random runs.
fn seed() -> u64 {
    std::env::var("UTAKATA_SEED").ok().and_then(|r| r.parse().ok()).unwrap_or(0)
}

/// `UTAKATA_ROUNDS=…` makes the tests longer or shorter.
fn rounds(n: usize) -> usize {
    std::env::var("UTAKATA_ROUNDS").ok().and_then(|r| r.parse().ok()).unwrap_or(n)
}

/// Puts new words into a text and removes lines from it. `wrote` and `took` collect both.
fn scribble(
    c: &mut Chance,
    text: &str,
    who: &str,
    n: &mut usize,
    wrote: &mut Vec<String>,
    took: &mut HashSet<String>,
) -> String {
    let mut l: Vec<String> = text.split('\n').map(String::from).collect();
    for _ in 0..1 + c.below(3) {
        let at = c.below(l.len());
        *n += 1;
        let w = format!("{who}{n}");
        match c.below(8) {
            0 if l.len() > 6 => {
                took.extend(l.remove(at).split(' ').map(String::from));
                continue;
            }
            1..=3 => {
                if !l[at].is_empty() {
                    l[at].push(' ')
                }
                l[at].push_str(&w)
            }
            _ => l.insert(at, w.clone()),
        }
        wrote.push(w);
    }
    l.join("\n")
}

fn has(text: &str) -> HashSet<&str> {
    text.split(['\n', ' ']).collect()
}

/// Two Utakatas on one folder and, with `others`, a third program that writes the files without looking.
fn together(seed: u64, others: bool, plain: bool) {
    let seed = seed + self::seed();
    let f = Folder::new(&format!("together{seed}{others}{plain}"));
    let mut c = Chance(seed);
    let mut k = [f.open("a"), f.open("a")];
    for k in &k {
        k.disk.lock().plain = plain
    }
    let id = k[0].make("start", NOW).unwrap();
    k[0].settle().unwrap();
    k[1].look().unwrap();
    // What each window shows.
    let mut shown = ["start".to_string(), "start".to_string()];
    let (mut wrote, mut took, mut n) = (vec![], HashSet::new(), 0);
    for i in 0..rounds(400) {
        let w = c.below(2);
        match c.below(10) {
            0..=4 => {
                shown[w] = scribble(&mut c, &shown[w], ["a", "b"][w], &mut n, &mut wrote, &mut took);
                k[w].write(&id, &shown[w], NOW + i as u64).unwrap();
            }
            5 | 6 => {
                k[w].look().unwrap();
                shown[w] = k[w].note(&id).unwrap().text.clone()
            }
            7 => k[w].settle().unwrap(),
            8 if others => {
                let Some(name) = f.files().into_iter().find(|n| n.contains(&id)) else { continue };
                let p = f.0.join(name);
                let Ok(t) = fs::read_to_string(&p) else { continue };
                let t = scribble(&mut c, &t, "c", &mut n, &mut wrote, &mut took);
                if c.below(2) == 0 {
                    let q = f.0.join("tmp");
                    fs::write(&q, t).unwrap();
                    fs::rename(q, p).unwrap()
                } else if let Ok(mut h) = fs::OpenOptions::new().write(true).truncate(true).open(&p) {
                    let (x, y) = t.as_bytes().split_at(t.len() / 2);
                    h.write_all(x).unwrap();
                    if c.below(3) == 0 {
                        ms(5)
                    }
                    h.write_all(y).unwrap();
                }
            }
            _ => ms(c.below(30) as u64),
        }
    }
    for _ in 0..8 {
        for k in &mut k {
            k.settle().unwrap();
            k.look().unwrap();
        }
    }
    ms(1100);
    for _ in 0..4 {
        for k in &mut k {
            k.look().unwrap();
            k.settle().unwrap();
        }
    }
    let text = k[0].note(&id).unwrap().text.clone();
    assert_eq!(text, k[1].note(&id).unwrap().text);
    assert_eq!((k[0].notes().len(), f.files().len()), (1, 1));
    let (now, past) = (has(&text), k[0].past(&id).unwrap());
    let mut before = 0;
    for w in wrote.iter().filter(|w| !took.contains(*w) && !now.contains(w.as_str())) {
        // Only the third program can overwrite words, and then they are in the past.
        assert!(
            others && past.iter().any(|p| has(&p.text).contains(w.as_str())),
            "seed {seed}: {w} is nowhere\n{text}"
        );
        before += 1;
    }
    println!(
        "seed {seed}: {} words, {} taken away, {before} only in the past, {} versions",
        wrote.len(),
        took.len(),
        past.len()
    );
}

#[test]
fn two_utakata() {
    std::thread::scope(|t| {
        for s in 0..3 {
            t.spawn(move || together(s, false, false));
        }
    })
}
#[test]
fn two_utakata_and_an_editor() {
    std::thread::scope(|t| {
        for s in 10..13 {
            t.spawn(move || together(s, true, false));
        }
    })
}
#[test]
fn where_files_cannot_be_swapped() {
    together(20, false, true);
    together(21, true, true)
}

/// A small Syncthing: what one side changed goes to the other. When both changed, the later file
/// stays and the other becomes a conflict file. A change wins over a deletion.
#[derive(Default)]
struct Sync {
    had: BTreeMap<PathBuf, u64>,
    n: usize,
}
impl Sync {
    fn list(top: &Path) -> BTreeMap<PathBuf, (u64, SystemTime)> {
        let (mut v, mut open) = (BTreeMap::new(), vec![top.to_path_buf()]);
        while let Some(d) = open.pop() {
            for e in fs::read_dir(d).unwrap().flatten() {
                let p = e.path();
                if p.ends_with(".utakata/tmp") {
                    continue;
                }
                if p.is_dir() {
                    open.push(p);
                    continue;
                }
                let (Ok(b), Ok(m)) = (fs::read(&p), fs::metadata(&p)) else { continue };
                v.insert(p.strip_prefix(top).unwrap().into(), (name::sum(&b), m.modified().unwrap()));
            }
        }
        v
    }
    /// As Syncthing does it: looks at the file once more, right before it puts the new one there.
    fn put(from: &Path, to: &Path, was: Option<u64>) {
        let Ok(b) = fs::read(from) else { return };
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        let t = to.with_file_name(".syncthing.tmp");
        fs::write(&t, b).unwrap();
        if fs::read(to).ok().map(|b| name::sum(&b)) == was {
            fs::rename(t, to).unwrap()
        } else {
            fs::remove_file(t).unwrap()
        }
    }
    fn run(&mut self, a: &Path, b: &Path) {
        let (x, y) = (Sync::list(a), Sync::list(b));
        let all: HashSet<&PathBuf> = x.keys().chain(y.keys()).chain(self.had.keys()).collect();
        let mut new = BTreeMap::new();
        for p in all {
            let (h, s, t) = (self.had.get(p), x.get(p), y.get(p));
            let (cs, ct) = (s.map(|s| s.0) != h.copied(), t.map(|t| t.0) != h.copied());
            // If somebody wrote in it since it was read, it is left for the next run.
            let still = |top: &Path, was: Option<&(u64, SystemTime)>| {
                fs::read(top.join(p)).ok().map(|b| name::sum(&b)) == was.map(|w| w.0)
            };
            if !still(a, s) || !still(b, t) {
                if let Some(h) = h {
                    new.insert(p.clone(), *h);
                }
                continue;
            }
            let now = match (s, t) {
                (Some(s), Some(t)) if s.0 == t.0 => Some(s.0),
                (Some(s), _) if !ct || t.is_none() && cs => {
                    Sync::put(&a.join(p), &b.join(p), t.map(|t| t.0));
                    Some(s.0)
                }
                (_, Some(t)) if !cs || s.is_none() && ct => {
                    Sync::put(&b.join(p), &a.join(p), s.map(|s| s.0));
                    Some(t.0)
                }
                (Some(s), Some(t)) => {
                    self.n += 1;
                    let (win, lose, w) = if s.1 >= t.1 { (a, b, s.0) } else { (b, a, t.0) };
                    let (stem, end) = (
                        p.file_stem().unwrap().to_string_lossy(),
                        p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default(),
                    );
                    let c = p.with_file_name(format!("{stem}.sync-conflict-20261222-{:06}-ABCDEF7{end}", self.n));
                    Sync::put(&lose.join(p), &win.join(&c), None);
                    Sync::put(&lose.join(p), &lose.join(&c), None);
                    Sync::put(&win.join(p), &lose.join(p), Some(if w == s.0 { t.0 } else { s.0 }));
                    new.insert(c, if w == s.0 { t.0 } else { s.0 });
                    Some(w)
                }
                (None, None) => None,
                (Some(_), None) => {
                    let _ = fs::remove_file(a.join(p));
                    None
                }
                (None, Some(_)) => {
                    let _ = fs::remove_file(b.join(p));
                    None
                }
            };
            if let Some(n) = now {
                new.insert(p.clone(), n);
            }
        }
        self.had = new;
    }
}

// Three tests, so that they run side by side: they mostly wait.
#[test]
fn two_machines_1() {
    machines(0..2)
}
#[test]
fn two_machines_2() {
    machines(2..4)
}
#[test]
fn two_machines_3() {
    machines(4..6)
}

fn machines(seeds: Range<u64>) {
    let (mut merges, mut words, mut gone, mut again) = (0, 0, 0, 0);
    for seed in seeds {
        let seed = seed + self::seed();
        let f = [Folder::new(&format!("machine-a{seed}")), Folder::new(&format!("machine-b{seed}"))];
        let mut c = Chance(100 + seed);
        let mut k = [f[0].open("a"), f[1].open("b")];
        let ids: Vec<Id> = (0..3).map(|i| k[0].make(&format!("title {i}\nstart"), NOW + i).unwrap()).collect();
        k[0].settle().unwrap();
        let mut sync = Sync::default();
        sync.run(&f[0].0, &f[1].0);
        k[1].look().unwrap();
        let (mut wrote, mut took, mut n) = (HashMap::<Id, Vec<String>>::new(), HashSet::new(), 0);
        for i in 0..rounds(150) {
            for _ in 0..c.below(4) {
                let (w, id) = (c.below(2), &ids[c.below(3)]);
                k[w].look().unwrap();
                let Some(note) = k[w].note(id).filter(|n| n.thrown.is_none()) else { continue };
                if c.below(25) == 0 {
                    k[w].throw(id, NOW + i as u64).unwrap();
                    continue;
                }
                let t = scribble(
                    &mut c,
                    &note.text,
                    ["a", "b"][w],
                    &mut n,
                    wrote.entry(id.clone()).or_default(),
                    &mut took,
                );
                k[w].write(id, &t, NOW + i as u64 * 20_000).unwrap();
            }
            for k in &mut k {
                for id in &ids {
                    if k.thrown().iter().any(|n| n.id == *id) && c.below(3) == 0 {
                        k.bring_back(id).unwrap()
                    }
                }
            }
            if c.below(3) > 0 {
                k[c.below(2)].settle().unwrap()
            }
            if c.below(3) == 0 {
                sync.run(&f[0].0, &f[1].0)
            }
        }
        for _ in 0..12 {
            for k in &mut k {
                k.look().unwrap();
                k.settle().unwrap();
            }
            sync.run(&f[0].0, &f[1].0)
        }
        for k in &mut k {
            k.look().unwrap();
            k.settle().unwrap();
            k.look().unwrap();
        }
        for id in &ids {
            let (x, y) = (k[0].note(id).unwrap(), k[1].note(id).unwrap());
            assert!(
                x.text == y.text,
                "seed {seed}: they do not agree about {id} after {} conflicts: {:?}\n{:?}\n{:?}",
                sync.n,
                crate::merge::diff(&x.text.split('\n').collect::<Vec<_>>(), &y.text.split('\n').collect::<Vec<_>>()),
                Sync::list(&f[0].0).keys(),
                Sync::list(&f[1].0).keys()
            );
            assert_eq!(x.thrown.is_some(), y.thrown.is_some());
            let past = k[0].past(id).unwrap();
            for w in wrote.get(id).into_iter().flatten().filter(|w| took.contains(*w)) {
                gone += 1;
                again += usize::from(has(&x.text).contains(w.as_str()))
            }
            for w in wrote.get(id).into_iter().flatten().filter(|w| !took.contains(*w)) {
                words += 1;
                assert!(
                    has(&x.text).contains(w.as_str()),
                    "seed {seed}: {w} is gone from {id}; in the past: {}\n{}",
                    past.iter().any(|p| has(&p.text).contains(w.as_str())),
                    x.text
                );
            }
        }
        // What was put aside is cleared up by the next start.
        drop(k);
        for f in &f {
            drop(f.open("a"));
            assert_eq!(
                f.files().len() + fs::read_dir(f.0.join(".utakata/thrown")).unwrap().count(),
                3,
                "{:?}",
                Sync::list(&f.0).keys()
            )
        }
        merges += sync.n;
    }
    println!("{merges} conflicts, {words} words, none lost; {again} of {gone} that were taken away are there again");
}

fn child(test: &str, folder: &Path) -> Command {
    let mut c = Command::new(std::env::current_exe().unwrap());
    c.args(["--exact", &format!("tests::hard::{test}"), "--nocapture", "--ignored"]).env("UTAKATA_TEST_FOLDER", folder);
    c
}

/// Run by `killed_while_writing`, which kills it.
#[test]
#[ignore]
fn writes_until_killed() {
    let Ok(f) = std::env::var("UTAKATA_TEST_FOLDER") else { return };
    let mut k = Keep::open_as(Path::new(&f), "a").unwrap();
    let id = match k.notes().first() {
        Some(n) => n.id.clone(),
        None => k.make("0\n", NOW).unwrap(),
    };
    let mut n: usize = k.note(&id).unwrap().text.lines().next().unwrap().parse().unwrap();
    loop {
        n += 1;
        k.write(
            &id,
            &format!("{n}\n{}", format!("{n} all of this line belongs together\n").repeat(3000)),
            NOW + n as u64,
        )
        .unwrap();
        println!("\n={n}");
        ms(5);
    }
}

#[test]
fn killed_while_writing() {
    let f = Folder::new("killed");
    let mut c = Chance(SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() as u64);
    let mut worst = Duration::ZERO;
    for _ in 0..rounds(12) {
        let mut p = child("writes_until_killed", &f.0).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
        let out = p.stdout.take().unwrap();
        let said = std::thread::spawn(move || {
            BufReader::new(out)
                .lines()
                .map_while(Result::ok)
                .filter_map(|l| Some((Instant::now(), l.strip_prefix('=')?.parse::<usize>().ok()?)))
                .collect::<Vec<_>>()
        });
        ms(700 + c.below(900) as u64);
        p.kill().unwrap();
        let end = Instant::now();
        p.wait().unwrap();
        let said = said.join().unwrap();
        let k = f.open("a");
        assert_eq!(k.notes().len(), 1);
        let t = &k.notes()[0].text;
        let n: usize = t.lines().next().unwrap().parse().unwrap();
        assert_eq!(
            *t,
            format!("{n}\n{}", format!("{n} all of this line belongs together\n").repeat(3000)),
            "half a note"
        );
        let lost = said.iter().find(|s| s.1 > n).map_or(Duration::ZERO, |s| end - s.0);
        worst = worst.max(lost);
    }
    println!("at most {worst:?} of writing lost");
    assert!(worst < Duration::from_millis(1000), "{worst:?} lost");
}

/// Run by `killed_while_typing`, which kills it.
#[test]
#[ignore]
fn types_until_killed() {
    let Ok(f) = std::env::var("UTAKATA_TEST_FOLDER") else { return };
    let f = Path::new(&f);
    let mut k = Keep::open_in(&f.join("notes"), "a", None, Some(f.join("typed"))).unwrap();
    let id = k.notes().first().map(|n| n.id.clone()).unwrap_or_else(|| k.make("", NOW).unwrap());
    for n in k.note(&id).unwrap().text.len()..usize::MAX {
        let mut t = k.note(&id).unwrap().text.clone();
        t.push((b'a' + (n % 26) as u8) as char);
        k.write(&id, &t, NOW + n as u64).unwrap();
        ms(20);
        println!("\n={}", n + 1);
    }
}

/// What was typed 20 ms before the end is there again, though the note is saved only every 600.
#[test]
fn killed_while_typing() {
    let f = Folder::new("typing");
    let (notes, typed) = (f.0.join("notes"), f.0.join("typed"));
    let open = || Keep::open_in(&notes, "a", None, Some(typed.clone())).unwrap();
    let run = |long: u64| {
        let mut p = child("types_until_killed", &f.0).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
        let out = p.stdout.take().unwrap();
        let said = std::thread::spawn(move || {
            let lines = BufReader::new(out).lines().map_while(Result::ok);
            lines.filter_map(|l| l.strip_prefix('=')?.parse::<usize>().ok()).last()
        });
        ms(long);
        p.kill().unwrap();
        p.wait().unwrap();
        said.join().unwrap().unwrap_or(0)
    };
    let mut far = 0;
    // The first time the note has no file yet.
    for long in [250, 400, 900, 1300] {
        let said = run(long);
        let k = open();
        let text = k.notes().first().map_or(String::new(), |n| n.text.clone());
        assert!(text.len() + 2 >= said, "{said} letters, and {} are there", text.len());
        assert!(text.bytes().enumerate().all(|(n, b)| b == b'a' + (n % 26) as u8), "{text}");
        far = far.max(text.len());
        drop(k);
        assert_eq!(fs::read_dir(&typed).unwrap().count(), 0, "saved, so nothing is left there");
        assert_eq!(open().notes().first().map_or(0, |n| n.text.len()), text.len());
    }
    assert!(far > 5, "it was typed in");
    // Another program writes in the note before the next start: theirs stays, ours is in the past.
    let said = run(700);
    let file = fs::read_dir(&notes).unwrap().flatten().map(|e| e.path()).find(|p| p.extension().is_some()).unwrap();
    fs::write(&file, "theirs\n").unwrap();
    let mut k = open();
    let id = k.notes()[0].id.clone();
    k.settle().unwrap();
    assert_eq!((k.notes().len(), k.notes()[0].text.as_str()), (1, "theirs\n"));
    let past = k.past(&id).unwrap();
    assert!(past.iter().any(|p| p.text.len() + 2 >= said), "{said}: {past:?}");
}

/// Run eight times at once by `eight_programs_one_note`. It opens the folder anew for each line, as the
/// command line does.
#[test]
#[ignore]
fn adds_lines() {
    let Ok(f) = std::env::var("UTAKATA_TEST_FOLDER") else { return };
    let who = std::process::id();
    for i in 0..12 {
        let mut k = Keep::open_as(Path::new(&f), "a").unwrap();
        let n = k.titled("Log").unwrap();
        let (id, t) = (n.id.clone(), format!("{}\nline-{who}-{i}", n.text));
        k.write(&id, &t, NOW + i).unwrap();
        k.settle().unwrap();
    }
    println!("\n=good");
}

#[test]
fn eight_programs_one_note() {
    let f = Folder::new("eight");
    let mut k = f.open("a");
    let id = k.make("Log", NOW).unwrap();
    k.settle().unwrap();
    let start = Instant::now();
    let all: Vec<_> = (0..8)
        .map(|_| child("adds_lines", &f.0).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap())
        .collect();
    let mut who = vec![];
    for p in all {
        who.push(p.id());
        let o = p.wait_with_output().unwrap();
        assert!(String::from_utf8_lossy(&o.stdout).contains("=good"), "{}", String::from_utf8_lossy(&o.stderr));
    }
    let took = start.elapsed();
    k.look().unwrap();
    k.settle().unwrap();
    let t = &k.note(&id).unwrap().text;
    for w in who {
        for i in 0..12 {
            let l = format!("line-{w}-{i}");
            assert_eq!(t.split('\n').filter(|x| *x == l).count(), 1, "{l}\n{t}")
        }
    }
    assert_eq!((k.notes().len(), f.files().len(), k.thrown().len()), (1, 1, 0));
    println!("eight programs, 96 lines: {took:?}");
    assert!(took < Duration::from_secs(20), "{took:?}");
}

/// Run by `disk_full`, on a disk of two megabytes.
#[test]
#[ignore]
fn on_a_small_disk() {
    let Ok(f) = std::env::var("UTAKATA_TEST_FOLDER") else { return };
    let mut k = Keep::open_as(&Path::new(&f).join("notes"), "a").unwrap();
    let id = k.make("before\n", NOW).unwrap();
    k.settle().unwrap();
    let filler = Path::new(&f).join("filler");
    let mut h = fs::File::create(&filler).unwrap();
    while h.write_all(&[1; 4096]).is_ok() {}
    let text = format!("before\n{}", "much more\n".repeat(20_000));
    k.write(&id, &text, NOW + 1).unwrap();
    let e = k.settle().unwrap_err().to_string();
    assert!(e.contains("full"), "{e}");
    assert!(k.trouble().unwrap().contains("full"));
    assert_eq!(k.note(&id).unwrap().text, text);
    // The old note is still there, and whole.
    let there = |t: &str| {
        fs::read_dir(Path::new(&f).join("notes"))
            .unwrap()
            .flatten()
            .any(|e| fs::read_to_string(e.path()).is_ok_and(|x| x == t))
    };
    assert!(there("before\n"));
    drop(h);
    fs::remove_file(&filler).unwrap();
    // It tries again by itself.
    ms(2600);
    assert_eq!(k.trouble(), None);
    assert!(there(&text));
    // Room for the short note, but not for the long version it replaces.
    drop(k);
    let mut k = Keep::open_as(&Path::new(&f).join("notes"), "a").unwrap();
    let mut h = fs::File::create(&filler).unwrap();
    while h.write_all(&[1; 4096]).is_ok() {}
    h.set_len(h.metadata().unwrap().len() / 4096 * 4096 - 2 * 4096).unwrap();
    k.write(&id, "short", NOW + 100_000).unwrap();
    let e = k.settle().unwrap_err().to_string();
    assert!(e.contains("full"), "{e}");
    ms(1500);
    drop(h);
    fs::remove_file(&filler).unwrap();
    ms(2600);
    assert_eq!(k.trouble(), None);
    assert!(there("short"));
    assert!(k.past(&id).unwrap().iter().any(|p| p.text == text), "the long text is nowhere");
    println!("\n=good");
}

#[test]
fn disk_full() {
    let f = Folder::new("full");
    let me = child("on_a_small_disk", &f.0);
    let out = Command::new("unshare")
        .args(["-rm", "sh", "-c", "mount -t tmpfs -o size=2m tmpfs \"$UTAKATA_TEST_FOLDER\" && exec \"$@\"", "sh"])
        .arg(me.get_program())
        .args(me.get_args())
        .env("UTAKATA_TEST_FOLDER", &f.0)
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(said.contains("=good"), "{said}\n{}", String::from_utf8_lossy(&out.stderr));
}

/// The files put aside in `tmp`, without the lock.
fn aside(notes: &Path) -> Vec<PathBuf> {
    fs::read_dir(notes.join(".utakata/tmp"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| !p.ends_with("lock"))
        .collect()
}

/// The old version cannot be written to the past, but the shorter note that replaces it can be saved.
#[test]
fn no_room_for_the_past() {
    use std::os::unix::fs::PermissionsExt;
    let f = Folder::new("nopast");
    let past = f.0.join(".utakata/past");
    let set = |m| fs::set_permissions(&past, fs::Permissions::from_mode(m)).unwrap();
    let long = |n: usize| format!("title {n}\n{}", format!("a long paragraph, number {n}\n").repeat(5));
    let mut k = f.open("a");
    let id = k.make(&long(1), NOW).unwrap();
    k.settle().unwrap();
    set(0o500);
    k.write(&id, "title", NOW + 1).unwrap();
    let e = k.settle().unwrap_err().to_string();
    assert!(e.contains("how it was before"), "{e}");
    // The new text is saved all the same, and so is what follows.
    assert_eq!(fs::read_to_string(f.0.join(&f.files()[0])).unwrap(), "title");
    for i in 0..40 {
        k.write(&id, &format!("title and {i}"), NOW + 2 + i).unwrap();
        let _ = k.settle();
    }
    ms(3500);
    assert_eq!(aside(&f.0).len(), 1, "only the long one");
    set(0o700);
    k.settle().unwrap();
    assert_eq!(k.trouble(), None);
    assert!(k.past(&id).unwrap().iter().any(|p| p.text == long(1)), "{:?}", k.past(&id));
    // The program ends before there is room: the next start finds what was put aside.
    k.write(&id, &long(2), NOW + 90_000).unwrap();
    k.settle().unwrap();
    drop(k);
    set(0o500);
    fs::set_permissions(past.join(&id), fs::Permissions::from_mode(0o500)).unwrap();
    fs::set_permissions(past.join(&id).join("a"), fs::Permissions::from_mode(0o400)).unwrap();
    let out = child("shortens_and_ends", &f.0).output().unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).contains("=good"), "{}", String::from_utf8_lossy(&out.stderr));
    set(0o700);
    fs::set_permissions(past.join(&id), fs::Permissions::from_mode(0o700)).unwrap();
    fs::set_permissions(past.join(&id).join("a"), fs::Permissions::from_mode(0o600)).unwrap();
    let k = f.open("a");
    assert_eq!(k.note(&id).unwrap().text, "title");
    assert!(k.past(&id).unwrap().iter().any(|p| p.text == long(2)), "{:?}", k.past(&id));
    drop(k);
    assert_eq!(aside(&f.0).len(), 0);
}

/// The 30 days of a file put aside count from when it was put there, not from when it was written.
#[test]
fn what_lies_aside_has_its_time() {
    use std::os::unix::fs::MetadataExt;
    let f = Folder::new("aside");
    let mut k = f.open("a");
    k.make("one", NOW).unwrap();
    k.settle().unwrap();
    let p = f.0.join(".utakata/tmp/000000001.b.1.0");
    fs::write(&p, "written long ago").unwrap();
    fs::File::options()
        .append(true)
        .open(&p)
        .unwrap()
        .set_modified(std::time::UNIX_EPOCH + Duration::from_secs(1_500_000_000))
        .unwrap();
    let now = fs::metadata(&p).unwrap().ctime() as u64 * 1000;
    let mut tidy = |days: u64| {
        k.tidy(now + days * 86_400_000).unwrap();
        k.settle().unwrap();
        ms(100)
    };
    tidy(29);
    assert!(p.exists());
    tidy(31);
    assert!(!p.exists());
}

/// Swaps in another file at the `at`th look at a note's file, or with `past` at that of its past.
fn intrudes(bytes: &'static [u8], past: bool, at: usize) -> Option<Box<dyn FnMut(&Path) + Send>> {
    let mut n = 0;
    Some(Box::new(move |p: &Path| {
        n += usize::from(p.to_string_lossy().contains("/past/") == past);
        if n != at {
            return;
        }
        n += 1;
        let q = p.with_file_name("incoming");
        fs::write(&q, bytes).unwrap();
        fs::rename(q, p).unwrap();
    }))
}

/// Syncthing brings another past just as we add a version to the one we read.
#[test]
fn another_past_comes_in_between() {
    let f = Folder::new("otherpast");
    let mut k = f.open("a");
    let id = k.make("one\n", NOW).unwrap();
    k.settle().unwrap();
    k.write(&id, "one\ntwo\n", NOW + 90_000).unwrap();
    k.settle().unwrap();
    let (mut theirs, mut before) = (vec![], None::<String>);
    let texts: Vec<String> = (0..20).map(|i| format!("another past\nwith many words\nnumber {i}\n")).collect();
    for (i, t) in texts.iter().enumerate() {
        past::write(before.as_deref(), NOW + i as u64, 0, t, &mut theirs);
        before = Some(t.clone())
    }
    k.disk.lock().meanwhile = intrudes(theirs.leak(), true, 1);
    k.disk.lock().records.push(Record { id: id.clone(), at: NOW + 95_000, what: 0, text: "one\ntwo\nand\n".into() });
    k.disk.nudge();
    k.settle().unwrap();
    let all: Vec<String> = k.past(&id).unwrap().into_iter().map(|p| p.text).collect();
    for t in texts.iter().map(|t| &t[..]).chain(["one\ntwo\nand\n"]) {
        assert!(all.iter().any(|a| a == t), "{t:?} is gone: {all:?}")
    }
    assert_eq!(all.len(), 21, "one that nobody wrote: {all:?}");
}

/// Run by `both_save_at_once`: another program saves at the same moment as we do, and then we may be
/// ended. The folder's name says which case it is.
#[test]
#[ignore]
fn ends_after_the_swap() {
    let Ok(f) = std::env::var("UTAKATA_TEST_FOLDER") else { return };
    let mut k = Keep::open_as(Path::new(&f), "a").unwrap();
    let id = k.notes()[0].id.clone();
    let theirs: &[u8] = if f.contains("latin") { b"Draft\ncaf\xe9 of theirs" } else { b"Draft\nof theirs" };
    {
        let (mut s, mut n) = (k.disk.lock(), 0);
        s.plain = f.contains("plain");
        s.meanwhile = if f.contains("between") {
            Some(Box::new(move |p: &Path| {
                n += i32::from(!p.to_string_lossy().contains("/past/"));
                if n == 2 {
                    println!("\n=good");
                    std::process::abort()
                }
            }))
        } else {
            intrudes(theirs, false, if f.contains("late") { 2 } else { 1 })
        };
    }
    k.write(&id, "Draft\nof ours", NOW + 5).unwrap();
    k.disk.flush();
    println!("\n=good");
    let _ = std::io::stdout().flush();
    if f.contains("ends") {
        std::process::abort()
    }
    k.settle().unwrap();
}

#[test]
fn both_save_at_once() {
    for how in [
        "ends",
        "goes-on",
        "ends-latin",
        "goes-on-latin",
        "ends-plain",
        "goes-on-plain",
        "ends-plain-late",
        "goes-on-plain-late",
        "plain-between",
    ] {
        let f = Folder::new(how);
        let mut k = f.open("a");
        let id = k.make("Draft\n", NOW).unwrap();
        drop(k);
        let out = child("ends_after_the_swap", &f.0).output().unwrap();
        assert!(
            String::from_utf8_lossy(&out.stdout).contains("=good"),
            "{how}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let mut k = f.open("a");
        k.look().unwrap();
        k.settle().unwrap();
        // Ended between the two moves, when there is no file: the note still has what was written last.
        if how == "plain-between" {
            assert_eq!(
                (k.note(&id).unwrap().text.as_str(), k.past(&id).unwrap()[0].text.as_str()),
                ("Draft\nof ours", "Draft\n")
            );
            continue;
        }
        let all: Vec<String> = k
            .notes()
            .iter()
            .flat_map(|n| k.past(&n.id).unwrap().into_iter().map(|p| p.text).chain([n.text.clone()]))
            .collect();
        for w in ["of ours", "of theirs"] {
            assert!(all.iter().any(|t| t.contains(w)), "{how}: \"{w}\" is nowhere: {all:?}")
        }
        // Bytes that are not UTF-8 stay as they are, in a separate file.
        if how.contains("latin") {
            assert!(
                f.files().iter().any(|n| fs::read(f.0.join(n)).unwrap() == b"Draft\ncaf\xe9 of theirs"),
                "{how}: {:?}",
                f.files()
            )
        }
        assert_eq!(k.notes().len(), if how.contains("latin") { 2 } else { 1 }, "{how}: {all:?}");
        assert!(k.note(&id).is_some());
        drop(k);
        assert_eq!(aside(&f.0), Vec::<PathBuf>::new(), "{how}");
    }
}

/// A program such as `tee -a` opened the file before we saved, and writes to it and closes it later.
#[test]
fn who_has_it_open_may_go_on() {
    let f = Folder::new("open");
    let mut k = f.open("a");
    let ids: Vec<Id> = (0..3).map(|i| k.make(&format!("Log {i}\n"), NOW + i).unwrap()).collect();
    k.settle().unwrap();
    let open = |id: &str| {
        fs::OpenOptions::new()
            .append(true)
            .open(f.0.join(f.files().into_iter().find(|n| n.contains(id)).unwrap()))
            .unwrap()
    };
    let (mut one, mut two) = (open(&ids[0]), open(&ids[1]));
    for (i, id) in ids.iter().enumerate() {
        k.write(id, &format!("Log {i}\nours\n"), NOW + 10).unwrap()
    }
    k.settle().unwrap();
    ms(1500);
    k.look().unwrap();
    k.settle().unwrap();
    // Nobody has the third one open, so it is not kept aside.
    assert_eq!(aside(&f.0).len(), 2);
    one.write_all(b"theirs, late\n").unwrap();
    drop(one);
    // Noticed by itself within a few seconds.
    for _ in 0..80 {
        ms(100);
        if k.look().unwrap().contains(&Change::Text(ids[0].clone())) {
            break;
        }
    }
    assert_eq!(k.note(&ids[0]).unwrap().text, "Log 0\nours\ntheirs, late\n");
    k.settle().unwrap();
    // The second one is closed only after Utakata has ended.
    two.write_all(b"theirs, 1\n").unwrap();
    drop(k);
    two.write_all(b"theirs, 2\n").unwrap();
    drop(two);
    // Files of a process that still runs are left alone, and this test still runs: rename it to a dead one's.
    let left = aside(&f.0);
    assert_eq!(left.len(), 1);
    fs::rename(&left[0], left[0].with_file_name(format!("{}.a.999999999.0", ids[1]))).unwrap();
    let k = f.open("a");
    let past = k.past(&ids[1]).unwrap();
    assert!(
        k.note(&ids[1]).unwrap().text.contains("ours")
            && past.iter().any(|p| p.text == "Log 1\ntheirs, 1\ntheirs, 2\n"),
        "{past:?}"
    );
    drop(k);
    assert_eq!(aside(&f.0), Vec::<PathBuf>::new());
}

/// Run by `no_room_for_the_past`.
#[test]
#[ignore]
fn shortens_and_ends() {
    let Ok(f) = std::env::var("UTAKATA_TEST_FOLDER") else { return };
    let mut k = Keep::open_as(Path::new(&f), "a").unwrap();
    let id = k.notes()[0].id.clone();
    k.write(&id, "title", NOW + 200_000).unwrap();
    assert!(k.settle().is_err());
    ms(1500);
    drop(k);
    println!("\n=good");
}

#[test]
fn only_to_be_read() {
    use std::os::unix::fs::PermissionsExt;
    let f = Folder::new("reading");
    let mut k = f.open("a");
    let id = k.make("one", NOW).unwrap();
    drop(k);
    let set = |m| {
        for d in [".utakata/tmp", ".utakata/past", ".utakata/thrown", ".utakata", ""] {
            fs::set_permissions(f.0.join(d), fs::Permissions::from_mode(m)).unwrap()
        }
    };
    set(0o500);
    let mut k = f.open("a");
    assert!(k.trouble().unwrap().contains("read-only"));
    assert_eq!(k.search("one").len(), 1);
    assert!(k.write(&id, "two", NOW).is_err() && k.make("x", NOW).is_err() && k.throw(&id, NOW).is_err());
    k.settle().unwrap();
    // It can be written to again.
    set(0o700);
    k.write(&id, "two", NOW).unwrap();
    assert_eq!(k.trouble(), None);
    k.settle().unwrap();
    // It becomes read-only while we have it open: the text stays in memory, and we say so.
    set(0o500);
    k.write(&id, "three", NOW).unwrap();
    assert!(k.settle().unwrap_err().to_string().contains("read-only"));
    set(0o700);
    k.settle().unwrap();
    assert_eq!((k.trouble(), fs::read_to_string(f.0.join(&f.files()[0])).unwrap()), (None, "three".into()));
}

#[test]
fn folder_gone() {
    let f = Folder::new("gone");
    let (notes, away) = (f.0.join("notes"), f.0.join("away"));
    let mut k = Keep::open_as(&notes, "a").unwrap();
    let ids: Vec<Id> = (0..3).map(|i| k.make(&format!("note {i}"), NOW).unwrap()).collect();
    k.settle().unwrap();
    fs::rename(&notes, &away).unwrap();
    assert_eq!(k.look().unwrap(), []);
    ms(500);
    assert_eq!((k.look().unwrap(), k.notes().len()), (vec![], 3));
    assert!(k.trouble().unwrap().contains("gone"));
    k.write(&ids[0], "written meanwhile", NOW).unwrap();
    assert!(k.settle().is_err());
    // An empty folder in its place, as when a disk is not plugged in, is not the notes.
    fs::create_dir(&notes).unwrap();
    k.look().unwrap();
    assert!(k.settle().is_err());
    assert_eq!((k.notes().len(), fs::read_dir(&notes).unwrap().count()), (3, 0));
    fs::remove_dir(&notes).unwrap();
    fs::write(away.join("new.md"), "from outside").unwrap();
    fs::rename(&away, &notes).unwrap();
    k.look().unwrap();
    k.settle().unwrap();
    assert_eq!((k.trouble(), k.notes().len()), (None, 4));
    // Watched again.
    fs::write(notes.join("new.md"), "again").unwrap();
    assert_eq!(k.look().unwrap().len(), 1);
    drop(k);
    let k = Keep::open_as(&notes, "a").unwrap();
    assert_eq!(k.note(&ids[0]).unwrap().text, "written meanwhile");
    assert_eq!((k.notes().len(), k.thrown().len()), (4, 0));
}

/// Swaps the folder for another, as when a disk is unplugged or comes back. No file event tells of it.
fn changes_place(notes: &Path, with: &Path, old_to: &Path) {
    fs::rename(notes, old_to).unwrap();
    fs::rename(with, notes).unwrap()
}

/// While the disk is away, somebody uses the command line, and that sets up an empty folder of notes
/// in its place.
#[test]
fn the_disk_is_away_and_another_looks() {
    let f = Folder::new("away");
    let (notes, away, empty) = (f.0.join("notes"), f.0.join("away"), f.0.join("empty"));
    let mut k = Keep::open_as(&notes, "a").unwrap();
    let ids: Vec<Id> = (0..3).map(|i| k.make(&format!("note {i}"), NOW + i).unwrap()).collect();
    k.slot(&ids[1], Some(4)).unwrap();
    k.settle().unwrap();
    k.look().unwrap();
    fs::create_dir(&empty).unwrap();
    changes_place(&notes, &empty, &away);
    k.look().unwrap();
    drop(Keep::open_as(&notes, "a").unwrap());
    for _ in 0..3 {
        k.look().unwrap();
        ms(300)
    }
    assert_eq!((k.notes().len(), k.thrown().len()), (3, 0), "a folder without a note is not the notes");
    assert!(k.trouble().unwrap().contains("gone"));
    k.write(&ids[0], "note 0, written meanwhile", NOW + 5).unwrap();
    assert!(k.settle().is_err());
    // It comes back without a file event.
    changes_place(&notes, &away, &empty);
    k.write(&ids[2], "note 2, written later", NOW + 6).unwrap();
    k.settle().unwrap();
    assert_eq!(k.trouble(), None);
    assert_eq!((k.notes().len(), k.thrown().len(), k.in_slot(4).map(|n| &n.id)), (3, 0, Some(&ids[1])));
    // It is watched again.
    fs::write(notes.join("new.md"), "from outside").unwrap();
    assert!(!k.look().unwrap().is_empty());
    assert_eq!(k.notes().len(), 4);
    drop(k);
    let k = Keep::open_as(&notes, "a").unwrap();
    let mut texts: Vec<_> = k.notes().iter().map(|n| n.text.as_str()).collect();
    texts.sort();
    assert_eq!(
        (texts, k.thrown().len()),
        (vec!["from outside", "note 0, written meanwhile", "note 1", "note 2, written later"], 0)
    );
}

/// Whoever waits on the notes is woken when the folder is back, although no file event says so.
#[test]
fn it_is_said_that_the_folder_is_back() {
    use rustix::event::{PollFd, PollFlags, Timespec, poll};
    let f = Folder::new("back");
    let (notes, away) = (f.0.join("notes"), f.0.join("away"));
    let mut k = Keep::open_as(&notes, "a").unwrap();
    k.make("one", NOW).unwrap();
    k.settle().unwrap();
    k.look().unwrap();
    let rings = |k: &Keep, s: i64| {
        poll(&mut [PollFd::new(k, PollFlags::IN)], Some(&Timespec { tv_sec: s, tv_nsec: 0 })).unwrap() == 1
    };
    fs::rename(&notes, &away).unwrap();
    assert!(rings(&k, 1));
    k.look().unwrap();
    assert!(k.trouble().unwrap().contains("gone"));
    assert!(!rings(&k, 1));
    fs::rename(&away, &notes).unwrap();
    assert!(rings(&k, 4), "nobody says that it is back");
    k.look().unwrap();
    assert_eq!((k.trouble(), k.notes().len()), (None, 1));
    assert!(!rings(&k, 3), "and then it is quiet");
}

/// Started before the disk was there: what was written until then joins the notes on the disk.
#[test]
fn the_disk_comes_later() {
    let f = Folder::new("later");
    let (notes, disk, under) = (f.0.join("notes"), f.0.join("disk"), f.0.join("under"));
    let mut k = Keep::open_as(&disk, "a").unwrap();
    k.make("on the disk", NOW).unwrap();
    drop(k);
    let mut k = Keep::open_as(&notes, "a").unwrap();
    let id = k.make("written too early", NOW + 9).unwrap();
    k.slot(&id, Some(2)).unwrap();
    k.settle().unwrap();
    k.look().unwrap();
    changes_place(&notes, &disk, &under);
    k.make("and one more", NOW + 10).unwrap();
    for _ in 0..4 {
        k.settle().unwrap();
        k.look().unwrap();
        ms(200)
    }
    let texts = |k: &Keep| {
        let mut v: Vec<_> = k.notes().iter().map(|n| n.text.clone()).collect();
        v.sort();
        v
    };
    let want = ["and one more", "on the disk", "written too early"];
    assert_eq!((texts(&k), k.thrown().len()), (want.map(String::from).to_vec(), 0));
    drop(k);
    let k = Keep::open_as(&notes, "a").unwrap();
    assert_eq!(
        (texts(&k), k.thrown().len(), k.in_slot(2).map(|n| &n.id)),
        (want.map(String::from).to_vec(), 0, Some(&id))
    );
}

/// The folder stays, but all its files go and come back, as when a cloud sync starts over.
#[test]
fn all_files_go_and_come_back() {
    let f = Folder::new("cloud");
    let mut k = f.open("a");
    for i in 0..3 {
        k.make(&format!("note {i}"), NOW + i).unwrap();
    }
    k.settle().unwrap();
    k.look().unwrap();
    let away = Folder::new("cloud-away");
    let files = f.files();
    for n in &files {
        fs::copy(f.0.join(n), away.0.join(n)).unwrap();
        fs::remove_file(f.0.join(n)).unwrap()
    }
    for _ in 0..3 {
        k.look().unwrap();
        ms(300)
    }
    k.settle().unwrap();
    assert_eq!(k.notes().len() + k.thrown().len(), 3);
    for n in &files {
        fs::copy(away.0.join(n), f.0.join(n)).unwrap();
    }
    for _ in 0..3 {
        k.look().unwrap();
        k.settle().unwrap();
        ms(300)
    }
    assert_eq!((k.notes().len(), k.thrown().len(), f.files()), (3, 0, files));
}

/// The program ends while the folder is away. What was written since is kept in `refuge`, and joins the
/// notes at a later start.
#[test]
fn ends_while_the_folder_is_away() {
    let f = Folder::new("refuge");
    let (notes, away, refuge) = (f.0.join("notes"), f.0.join("away"), f.0.join("refuge"));
    let open = || Keep::open_in(&notes, "a", Some(refuge.clone()), None).unwrap();
    let mut k = open();
    let one = k.make("one\nstays\nend\n", NOW).unwrap();
    let gone = k.make("only touched\n", NOW + 1).unwrap();
    drop(k);
    assert!(!refuge.exists(), "nothing lies there on all other days");
    let mut k = open();
    fs::rename(&notes, &away).unwrap();
    k.write(&one, "one\nstays\nwritten while it was away\nend\n", NOW + 5).unwrap();
    let new = k.make("quite new\n", NOW + 6).unwrap();
    drop(k);
    let lies = || {
        let mut v = vec![];
        for d in fs::read_dir(&refuge).into_iter().flatten() {
            for e in fs::read_dir(d.unwrap().path()).unwrap() {
                v.push(e.unwrap().file_name().into_string().unwrap())
            }
        }
        v.retain(|n| !n.starts_with('.'));
        v.sort();
        v
    };
    // Named after their titles, so that anybody can read them.
    assert_eq!(lies(), [format!("one ~{one}.md"), format!("quite new ~{new}.md")]);
    // Started without the disk: a new note shows, a change to an old one waits for its folder.
    let k = open();
    assert_eq!(k.notes().iter().map(|n| n.text.as_str()).collect::<Vec<_>>(), ["quite new\n"]);
    drop(k);
    // Both files stay in the refuge while the folder has no other notes: the disk may still be missing.
    assert_eq!(lies().len(), 2);
    // Another program has changed the note meanwhile.
    fs::remove_dir_all(&notes).unwrap();
    fs::rename(&away, &notes).unwrap();
    fs::write(notes.join(format!("one ~{one}.md")), "ONE\nstays\nend\n").unwrap();
    let k = open();
    assert_eq!(k.note(&one).unwrap().text, "ONE\nstays\nwritten while it was away\nend\n");
    assert_eq!(
        (k.note(&gone).unwrap().text.as_str(), k.note(&new).unwrap().text.as_str(), k.notes().len()),
        ("only touched\n", "quite new\n", 3)
    );
    drop(k);
    assert_eq!(lies(), Vec::<String>::new());
    assert_eq!(
        fs::read_to_string(notes.join(format!("ONE ~{one}.md")))
            .or_else(|_| fs::read_to_string(notes.join(format!("one ~{one}.md"))))
            .unwrap(),
        "ONE\nstays\nwritten while it was away\nend\n"
    );
    drop(open());
    assert_eq!(fs::read_dir(&refuge).unwrap().count(), 0);
}

/// Run by `a_disk_comes_and_goes`, where it may mount: a disk is mounted over the folder, unmounted, and
/// mounted again.
#[test]
#[ignore]
fn on_a_disk_that_comes_and_goes() {
    let Ok(f) = std::env::var("UTAKATA_TEST_FOLDER") else { return };
    let (notes, disk) = (Path::new(&f).join("notes"), Path::new(&f).join("disk"));
    fs::create_dir_all(&disk).unwrap();
    let run = |c: &str, a: &[&Path]| assert!(Command::new(c).args(a).status().unwrap().success(), "{c} {a:?}");
    run("mount", &[Path::new("-t"), Path::new("tmpfs"), Path::new("tmpfs"), &disk]);
    let mut k = Keep::open_as(&disk, "a").unwrap();
    k.make("on the disk", NOW).unwrap();
    drop(k);
    let mut k = Keep::open_as(&notes, "a").unwrap();
    let early = k.make("too early", NOW + 1).unwrap();
    k.slot(&early, Some(3)).unwrap();
    let turn = |k: &mut Keep| {
        for _ in 0..4 {
            k.settle().unwrap();
            k.look().unwrap();
            ms(200)
        }
    };
    let all = |k: &Keep, want: &[&str]| {
        let mut v: Vec<_> = k.notes().iter().map(|n| n.text.as_str()).collect();
        v.sort();
        assert_eq!((v, k.thrown().len(), k.in_slot(3).map(|n| &n.id)), (want.to_vec(), 0, Some(&early)));
    };
    turn(&mut k);
    run("mount", &[Path::new("--bind"), &disk, &notes]);
    k.make("while it is there", NOW + 2).unwrap();
    turn(&mut k);
    all(&k, &["on the disk", "too early", "while it is there"]);
    run("umount", &[&notes]);
    k.write(&early, "too early, and more", NOW + 3).unwrap();
    turn(&mut k);
    all(&k, &["on the disk", "too early, and more", "while it is there"]);
    run("mount", &[Path::new("--bind"), &disk, &notes]);
    k.make("at the end", NOW + 4).unwrap();
    turn(&mut k);
    let texts: Vec<String> =
        k.past(&early).unwrap().into_iter().map(|p| p.text).chain(k.notes().iter().map(|n| n.text.clone())).collect();
    for t in ["on the disk", "too early, and more", "while it is there", "at the end"] {
        assert!(texts.iter().any(|x| x == t), "{t:?} is nowhere: {texts:?}")
    }
    assert_eq!((k.notes().len(), k.thrown().len(), k.in_slot(3).map(|n| &n.id)), (4, 0, Some(&early)));
    println!("\n=good");
}

#[test]
fn a_disk_comes_and_goes() {
    let f = Folder::new("mounts");
    let me = child("on_a_disk_that_comes_and_goes", &f.0);
    let mut all = Command::new("unshare");
    all.arg("-rm").arg(me.get_program()).args(me.get_args()).envs(me.get_envs().filter_map(|(k, v)| Some((k, v?))));
    let out = all.output().unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(said.contains("=good"), "{said}\n{}", String::from_utf8_lossy(&out.stderr));
}
