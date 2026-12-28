//! Random texts: never a crash, never a wait, and after every change the same result as reading
//! everything again. The seed is fixed, so that a failure can be repeated.
use std::collections::HashMap;
use utakata_think::{Reader, Reading, World, solve};

struct Dice(u64);
impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn to(&mut self, n: usize) -> usize {
        (self.next() >> 11) as usize % n.max(1)
    }
}
const PIECES: &[&str] = &[
    "1",
    "2",
    "0",
    "7.5",
    "1,200.50",
    "1.200,50",
    "3k",
    "0xff",
    "½",
    "1/2",
    "100",
    "999999999999",
    "1e300",
    " ",
    " ",
    " ",
    " ",
    "\n",
    "\n",
    "\n",
    "+",
    "-",
    " * ",
    "/",
    "^",
    "%",
    "(",
    ")",
    "=",
    " =",
    ":",
    ": ",
    ",",
    ".",
    "!",
    "²",
    "√",
    "a",
    "b",
    "rent",
    "monthly rent",
    "a: ",
    "b: ",
    "rent: ",
    "rent = ",
    "total",
    "subtotal",
    "average",
    "count",
    "ans",
    "line 2",
    "line 3",
    "sum(",
    "max(",
    "sqrt ",
    "km",
    " m",
    "ft",
    "in",
    " to ",
    " as ",
    "h",
    "min",
    "EUR",
    "$",
    "€",
    "USD",
    "THB",
    "c",
    "°F",
    "kg",
    "GB",
    "today",
    "tomorrow",
    "Friday",
    "24 Dec",
    "03/04/2026",
    "17:30",
    "9:15 pm",
    "Tokyo",
    "days until ",
    "since ",
    "between ",
    " and ",
    " ago",
    "working days",
    "- ",
    "- [ ] ",
    "- [x] ",
    "# ",
    "**",
    "*",
    "_",
    "~~",
    "`",
    "```",
    "```rust",
    "//",
    " // ",
    "[[",
    "]]",
    "[[A]].a",
    "[[B]]",
    "](",
    "https://a.b/c",
    "|",
    "| ",
    "\t",
    "|---|",
    "math\n",
    "sum\n",
    "list\n",
    "code rust\n",
    "timer 10",
    "until 18:00",
    "\"",
    "'",
    "/*",
    "*/",
    "{",
    "é",
    "日本",
    "🇩🇪",
    "e\u{301}",
    "\u{200d}",
    "\r\n",
    "\u{2009}",
    "İ",
    "ß",
    "at ",
    "off ",
    "of ",
    "x",
    "hex",
    "words",
    "split ",
    " 4 ways",
    " between ",
    "5 people",
    "60/40",
    "for ",
    "for 4",
    " a month",
    " per month",
    " a year",
    "loan ",
    "at 4%",
    " over 30 years",
    "VAT in ",
    "without ",
    "19% VAT",
    "5:30/km",
    "24:30",
    "5 km in ",
    "10k ",
    "marathon ",
    "1920x1080",
    "300 dpi",
    " ppi",
    "a4 ",
    "ratio",
    "16:9",
    " wide",
    "PST",
    " IST ",
    "end of ",
    "month",
    "week 12 of 2027",
    "last Friday of ",
    "born ",
    "14 May 1988",
    "[[A]] a",
    "[[A]] total",
    "time difference ",
    "10.0.0.0/22",
    "% uptime",
    "bmi ",
    " in %",
    "save ",
    "until ",
    "compounded ",
    " 20% off",
    "less ",
    "with 20%",
    "in a year",
    "300 km",
    "3 requests",
    "the ",
];

fn text(d: &mut Dice, most: usize) -> String {
    (0..d.to(most) + 1).map(|_| PIECES[d.to(PIECES.len())]).collect()
}
fn place(d: &mut Dice, s: &str) -> usize {
    let mut i = d.to(s.len() + 1);
    while !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

fn sound(text: &str, r: &Reading) {
    for l in &r.lines {
        let line = &text[l.at.clone()];
        for s in &l.spans {
            assert!(line.get(s.at.clone()).is_some_and(|t| !t.is_empty()), "{text:?}: {s:?} in {line:?}");
        }
        assert!(l.spans.is_sorted_by_key(|s| s.at.start), "{text:?}: {:?}", l.spans);
        for c in l.cells.iter().flatten() {
            assert!(line.get(c.at.clone()).is_some());
        }
    }
    assert_eq!(r.lines.len(), text.split('\n').count());
    assert!(r.title.clone().is_none_or(|t| text.get(t).is_some()));
}
fn same(a: &Reading, b: &Reading) -> Option<String> {
    if a.lines.len() != b.lines.len() {
        return Some("lines".into());
    }
    if let Some(i) = (0..a.lines.len()).find(|i| a.lines[*i] != b.lines[*i]) {
        return Some(format!("line {i}:\n  {:?}\n  {:?}", a.lines[i], b.lines[i]));
    }
    (a.kind != b.kind || a.title != b.title || a.foot != b.foot || a.clocks != b.clocks).then(|| {
        format!(
            "{:?} {:?} {:?} {:?}\n{:?} {:?} {:?} {:?}",
            a.kind, a.title, a.foot, a.clocks, b.kind, b.title, b.foot, b.clocks
        )
    })
}
fn with_world(f: impl Fn(&World) + Sync) {
    std::thread::scope(|s| {
        for _ in 0..1 {
            s.spawn(|| {
                let rates: HashMap<String, f64> =
                    [("EUR", 1.), ("USD", 1.25), ("JPY", 160.)].map(|(k, v)| (k.to_string(), v)).into();
                let other = |t: &str| match t {
                    "A" => Some("a: 5 EUR\nb: [[B]].b + 1 =".to_string()),
                    "B" => Some("math\nb: [[A]].a * 2\n[[A]].b".to_string()),
                    _ => None,
                };
                f(&World {
                    now: 1_797_941_100_000,
                    offset: 3600,
                    ahead: None,
                    rates: &rates,
                    other: &other,
                    words: &[],
                    ways: Default::default(),
                });
            });
        }
    });
}
/// Multiplies the number of rounds: `UTAKATA_CHANCES=100` for a long night.
fn often(n: usize) -> usize {
    n * std::env::var("UTAKATA_CHANCES").ok().and_then(|s| s.parse().ok()).unwrap_or(1)
}

#[test]
fn a_million_lines() {
    std::thread::scope(|s| {
        for k in 0..4u64 {
            s.spawn(move || {
                with_world(|w| {
                    let mut d = Dice(0x9e37_79b9_7f4a_7c15 ^ ((k + 1) * 0x1234_5678_9abc));
                    for _ in 0..often(250_000) {
                        let t = text(&mut d, 9).replace('\n', " ");
                        let at = std::time::Instant::now();
                        solve(&t, w);
                        assert!(at.elapsed().as_millis() < 1000, "slow: {t:?}");
                    }
                })
            });
        }
    });
}
#[test]
fn any_note_and_any_change() {
    std::thread::scope(|s| {
        for k in 0..4u64 {
            s.spawn(move || {
                with_world(|first| {
                    // Later, with other money and other notes.
                    let rates: HashMap<String, f64> =
                        [("EUR", 1.), ("USD", 1.5)].map(|(k, v)| (k.to_string(), v)).into();
                    let other = |t: &str| (t == "A").then(|| "a: 7".to_string());
                    let second = World {
                        now: first.now + 40_000_000,
                        offset: -18_000,
                        ahead: None,
                        rates: &rates,
                        other: &other,
                        words: &[],
                        ways: Default::default(),
                    };
                    let mut d = Dice(0x0dd_ba11 + 977 * (k + 1));
                    for _ in 0..often(2500) {
                        let mut t = if d.to(2) == 0 { "math\n".to_string() } else { String::new() } + &text(&mut d, 60);
                        let mut r = Reader::default();
                        sound(&t, r.read(&t, 0..t.len(), first));
                        for _ in 0..10 {
                            let w = if d.to(4) == 0 { &second } else { first };
                            let (a, b) = (place(&mut d, &t), place(&mut d, &t));
                            let (a, b) = (a.min(b), if d.to(3) == 0 { a.max(b) } else { a.min(b) });
                            let new = if d.to(4) == 0 { String::new() } else { text(&mut d, 4) };
                            let old = t.clone();
                            t.replace_range(a..b, &new);
                            let got = r.read(&t, a..a + new.len(), w);
                            sound(&t, got);
                            let mut fresh = Reader::default();
                            if let Some(what) = same(got, fresh.read(&t, 0..t.len(), w)) {
                                panic!("from {old:?}\n  to {t:?} ({a}..{})\n{what}", a + new.len());
                            }
                            let c = place(&mut d, &t);
                            r.offers(&t, c, w);
                        }
                    }
                })
            });
        }
    });
}
#[test]
fn heaps_of_the_same() {
    with_world(|w| {
        for p in PIECES.iter().chain(&[
            "((",
            "- - ",
            "a: a\n",
            "a: b\nb: a\n",
            "a",
            "_a ",
            "[[A]].a+",
            "|a",
            "total\n",
            "2^",
            "--",
            "1 h ",
            "math\ntotal\n",
            "x: line 3\n",
            "\"\\",
        ]) {
            for lead in ["", "math\n", "code rust\n"] {
                let t = format!("{lead}{}", p.repeat(20_000));
                let at = std::time::Instant::now();
                sound(&t, Reader::default().read(&t, 0..t.len(), w));
                assert!(at.elapsed().as_secs() < 8, "slow: {p:?} {lead:?} {:?}", at.elapsed());
            }
        }
    });
}
