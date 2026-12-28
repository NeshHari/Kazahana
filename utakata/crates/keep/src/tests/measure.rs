//! How long things take: `cargo test --release -p utakata-keep measure -- --ignored --nocapture --test-threads=1`.
use super::*;
use crate::chance::Chance;
use std::time::Instant;

fn show(what: &str, mut f: impl FnMut()) {
    let mut t: Vec<f64> = (0..21)
        .map(|_| {
            let s = Instant::now();
            f();
            s.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    t.sort_by(f64::total_cmp);
    println!("{what}: {:.3} ms in the middle, {:.3} the slowest but one, {:.3} at most", t[10], t[19], t[20]);
}

fn memory() -> u64 {
    fs::read_to_string("/proc/self/status")
        .unwrap()
        .lines()
        .find_map(|l| l.strip_prefix("VmRSS:"))
        .unwrap()
        .trim()
        .trim_end_matches(" kB")
        .parse::<u64>()
        .unwrap()
        / 1024
}

/// Words as they are used: few of them often, many of them hardly ever.
fn word(c: &mut Chance) -> String {
    let n = {
        let r = c.below(1000) as f64 / 1000.0;
        (r * r * r * 40_000.0) as u64 + c.below(3) as u64
    };
    let mut w = Chance(n);
    (0..2 + w.below(3))
        .map(|_| {
            ["ka", "to", "mil", "ran", "é", "shi", "ber", "do", "lu", "sen", "por", "ti", "va", "gen"][w.below(14)]
        })
        .collect()
}
fn text(c: &mut Chance, bytes: usize) -> String {
    let mut s = String::with_capacity(bytes + 20);
    while s.len() < bytes {
        s.push_str(&word(c));
        s.push(if c.below(9) == 0 { '\n' } else { ' ' })
    }
    s
}

#[test]
#[ignore]
fn measure_many() {
    let f = Folder::new("many");
    let mut c = Chance(1);
    for i in 0..10_000u64 {
        let long = 200 + c.below(1600);
        fs::write(f.0.join(format!("n ~{}.md", name::id(NOW + i * 60_000, 0))), text(&mut c, long)).unwrap()
    }
    let before = memory();
    let t = Instant::now();
    let mut k = f.open("a");
    println!("open 10 000 notes: {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
    let t = Instant::now();
    k.search("mil");
    println!("the very first search, that waits for the words: {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
    println!(
        "memory: {} MB for {} MB of text",
        memory() - before,
        k.notes().iter().map(|n| n.text.len()).sum::<usize>() / 1_000_000
    );
    let (a, b) = (word(&mut Chance(7)), word(&mut Chance(8)));
    let long = "tobersenran".to_string();
    for q in
        ["m", "mi", "mil", "e", &a, &long, &format!("{a} {b}"), "mil ran shi", "tobresenran", "nothingofthekind", "€"]
    {
        let mut n = 0;
        show(&format!("search {q:?}"), || n = k.search(q).len());
        println!("    {n} found")
    }
    let id = k.notes()[5000].id.clone();
    let mut i = 0;
    show("a key in one of them", || {
        i += 1;
        let t = format!("{}x", k.note(&id).unwrap().text);
        k.write(&id, &t, NOW + i).unwrap()
    });
    show("a key, and a search", || {
        i += 1;
        k.edit(&id, 0..0, "word ", NOW + i).unwrap();
        k.search("mil");
    });
    show("make and throw", || {
        i += 1;
        let id = k.make("new", NOW + i).unwrap();
        k.throw(&id, NOW).unwrap()
    });
    show("to the front", || k.to_front(&id).unwrap());
    show("look with nothing new", || {
        k.look().unwrap();
    });
    k.settle().unwrap();
    show("write one and have it on the disk", || {
        i += 1;
        k.edit(&id, 0..0, "w ", NOW + i).unwrap();
        k.settle().unwrap()
    });
    k.look().unwrap();
    let p = f.0.join(format!("n ~{}.md", k.notes()[77].id));
    show("another wrote in one", || {
        i += 1;
        fs::write(&p, i.to_string()).unwrap();
        assert_eq!(k.look().unwrap().len(), 1)
    });
    let t = Instant::now();
    k.tidy(NOW).unwrap();
    println!("tidy, for whoever calls: {:.1} ms", t.elapsed().as_secs_f64() * 1000.0);
    k.settle().unwrap();
    let ticks = || {
        fs::read_to_string("/proc/self/stat")
            .unwrap()
            .split(' ')
            .skip(13)
            .take(2)
            .map(|n| n.parse::<u64>().unwrap())
            .sum::<u64>()
    };
    k.look().unwrap();
    ms(3000);
    let t = ticks();
    ms(3000);
    println!("at rest: {} ticks of the processor in three seconds", ticks() - t);
}

#[test]
#[ignore]
fn measure_long() {
    let f = Folder::new("long");
    let mut c = Chance(2);
    let mut k = f.open("a");
    let long = text(&mut c, 10_000_000);
    let id = k.make(&long, NOW).unwrap();
    k.settle().unwrap();
    k.search("mil");
    let before = memory();
    let mut i = 0;
    let mut at = long.len() / 2;
    while !long.is_char_boundary(at) {
        at += 1
    }
    // A key every 16 ms, faster than anybody types, so that some of them fall into a save.
    let mut keys: Vec<f64> = (0..200)
        .map(|_| {
            i += 1;
            let s = Instant::now();
            k.edit(&id, at..at, "x", NOW + i).unwrap();
            let t = s.elapsed().as_secs_f64() * 1000.0;
            ms(16);
            t
        })
        .collect();
    keys.sort_by(f64::total_cmp);
    println!(
        "10 MB: a key by `edit`: {:.3} ms in the middle, {:.3} one in twenty, {:.3} at most",
        keys[100], keys[190], keys[199]
    );
    let mut t = k.note(&id).unwrap().text.clone();
    show("10 MB: a key by `write`", || {
        i += 1;
        t.insert(at, 'y');
        k.write(&id, &t, NOW + i).unwrap()
    });
    show("10 MB: on the disk", || {
        i += 1;
        k.edit(&id, at..at, "x", NOW + i).unwrap();
        k.settle().unwrap()
    });
    show("10 MB: search after a key", || {
        i += 1;
        k.edit(&id, at..at, "x", NOW + i).unwrap();
        k.search("mil");
    });
    show("10 MB: search again", || {
        k.search("mil");
    });
    for d in 1..100u64 {
        k.edit(&id, at..at, "a few more words here\n", NOW + d * 120_000).unwrap();
        k.settle().unwrap()
    }
    let size: u64 =
        fs::read_dir(f.0.join(".utakata/past").join(&id)).unwrap().map(|e| e.unwrap().metadata().unwrap().len()).sum();
    println!(
        "10 MB: a hundred versions take {} kB more than the first; memory {} MB now, {} before",
        (size - 10_000_000) / 1000,
        memory(),
        before
    );
    let s = Instant::now();
    println!(
        "10 MB: {} times of the past in {:.0} ms",
        k.past_times(&id).unwrap().len(),
        s.elapsed().as_secs_f64() * 1000.0
    );
    let s = Instant::now();
    k.past_at(&id, NOW + 50 * 120_000).unwrap();
    println!("10 MB: how it was then in {:.0} ms", s.elapsed().as_secs_f64() * 1000.0);
    let p = f.0.join(&f.files()[0]);
    let mut theirs = fs::read_to_string(&p).unwrap();
    theirs.insert_str(0, "theirs\n");
    k.edit(&id, at..at, "ours", NOW + 1_000_000_000).unwrap();
    fs::write(&p, theirs).unwrap();
    let s = Instant::now();
    k.look().unwrap();
    println!("10 MB: both changed it, joined in {:.0} ms", s.elapsed().as_secs_f64() * 1000.0);
}
