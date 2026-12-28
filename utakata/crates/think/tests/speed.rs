//! How long a key takes in a note of 100 000 lines. This prints the times:
//! `cargo test --release --test speed -- --nocapture`. The limits hold only in a release build.
use std::{collections::HashMap, time::Instant};
use utakata_think::{Reader, World};

/// A debug build does not check times, so a shorter note will do.
const LINES: usize = if cfg!(debug_assertions) { 2_000 } else { 100_000 };

/// Prints the median and the slowest of many keys, in microseconds.
fn keys(name: &str, text: &str, places: &[(&str, usize)], new: &str) -> f64 {
    let rates: HashMap<String, f64> = [("EUR", 1.), ("USD", 1.25)].map(|(k, v)| (k.to_string(), v)).into();
    let w = World {
        now: 1_797_941_100_000,
        offset: 3600,
        ahead: None,
        rates: &rates,
        other: &|_| None,
        words: &[],
        ways: Default::default(),
    };
    let mut t = text.to_string();
    let mut r = Reader::default();
    let at = Instant::now();
    r.read(&t, 0..t.len(), &w);
    println!("{name}: all of it {:.0} ms", at.elapsed().as_secs_f64() * 1e3);
    let mut worst: f64 = 0.;
    for (place, i) in places {
        let mut times = vec![];
        for k in 0..60 {
            // A key, and Backspace.
            if k % 2 == 0 {
                t.insert_str(*i, new)
            } else {
                t.replace_range(*i..i + new.len(), "")
            }
            let at = Instant::now();
            r.read(&t, *i..i + if k % 2 == 0 { new.len() } else { 0 }, &w);
            times.push(at.elapsed().as_secs_f64() * 1e6);
        }
        times.sort_by(f64::total_cmp);
        println!("  {place}, {new:?}: {:.0} µs, at most {:.0}", times[30], times[59]);
        worst = worst.max(times[30]);
    }
    worst
}
fn bound(us: f64, most: f64) {
    if !cfg!(debug_assertions) {
        assert!(us < most, "{us:.0} µs, and {most:.0} are allowed");
    }
}
fn ends(t: &str) -> [(&'static str, usize); 3] {
    let line = |n: usize| t.match_indices('\n').nth(n).map_or(t.len(), |x| x.0);
    [("near the top", line(3)), ("in the middle", line(LINES / 2)), ("at the end", line(LINES - 3))]
}

#[test]
fn a_key_in_a_long_note() {
    let words: String = (0..LINES)
        .map(|i| {
            [
                "Some words about *nothing* much",
                "- [ ] a thing to do",
                "",
                "See https://example.com/a/b for more",
                "Costs: 12 EUR",
            ][i % 5]
                .to_string()
                + "\n"
        })
        .collect();
    let sums: String = "math\nrent: 900 EUR\n".to_string() + &(0..LINES).map(|i| match i % 5 { 0 => format!("{i} * 2 + 1"), 1 => "lunch 12.50 EUR".into(), 2 => "3 km in miles".into(), 3 => format!("item {i}: {i} EUR"), _ => "".into() } + "\n").collect::<String>() + "rent * 12\ntotal";
    let sum: String =
        "sum\n".to_string() + &(0..LINES).map(|i| format!("coffee {}.50 EUR\n", i % 90)).collect::<String>();
    let code: String = "code rust\n".to_string() + &"    let x = foo(\"text\", 12); // aside\n".repeat(LINES);
    for (name, t) in [("words", &words), ("sums", &sums), ("a sum", &sum), ("code", &code)] {
        for new in ["1", "\n"] {
            let us = keys(name, t, &ends(t), new);
            bound(us, 1000.);
        }
    }
}
#[test]
fn tables_and_blocks() {
    let table: String = "| what | price | sum = price * 2 |\n|---|---|---|\n".to_string()
        + &(0..LINES / 10).map(|i| format!("| a | {i} EUR | |\n")).collect::<String>()
        + "| total | | |";
    keys("a table of a tenth as many rows", &table, &[("a price", table.find(" EUR").unwrap())], "1");
    let words = "Some words\n".repeat(LINES);
    keys("a block of code that begins at the top", &words, &[("its marks", 0)], "```\n");
    keys("the first line's word", &format!("mat\n{}", "2 * 3 EUR\n".repeat(LINES)), &[("it", 3)], "h");
}
/// How much memory grows, in megabytes, where the system tells.
#[test]
fn memory() {
    let now = || {
        std::fs::read_to_string("/proc/self/statm")
            .ok()
            .and_then(|s| s.split(' ').nth(1)?.parse::<f64>().ok())
            .map_or(0., |n| n * 4096. / 1e6)
    };
    let rates = HashMap::new();
    let w = World {
        now: 1_797_941_100_000,
        offset: 3600,
        ahead: None,
        rates: &rates,
        other: &|_| None,
        words: &[],
        ways: Default::default(),
    };
    // Kept, or the second would reuse the memory of the first.
    let mut all = vec![];
    for (name, line) in [("words", "Some words about *nothing* much\n"), ("sums", "lunch 12.50 EUR * 2\n")] {
        let t = "math\n".to_string() + &line.repeat(LINES);
        let before = now();
        let mut r = Reader::default();
        r.read(&t, 0..t.len(), &w);
        println!("{name}: {:.0} MB for {:.1} MB of text", now() - before, t.len() as f64 / 1e6);
        all.push(r);
    }
}
#[test]
fn a_name_that_changes() {
    for uses in [1, 1000, 10_000].map(|n: usize| n.min(LINES)) {
        let t: String = "math\nrent: 900 EUR\n".to_string()
            + &(0..LINES)
                .map(|i| if i % (LINES / uses) == 0 { "rent * 12\n".into() } else { format!("item {i}: {i}\n") })
                .collect::<String>();
        let us = keys(&format!("a name used {uses} times"), &t, &[("its value", t.find(" EUR").unwrap())], "1");
        if uses <= 1000 {
            bound(us, 10_000.);
        }
        let us = keys("its name", &t, &[("its name", t.find("rent").unwrap() + 4)], "s");
        if uses <= 1000 {
            bound(us, 10_000.);
        }
    }
}
