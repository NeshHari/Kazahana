//! Millions of random edits on random texts, compared with a model that is too simple to be wrong.
//! `UTAKATA_ACTS` says how many; without it a release build does 20 million.
use unicode_segmentation::UnicodeSegmentation;
use utakata_ink::{Act, Ask, Caret, Composed, Edit, Find, Ink, Key, Keys, Press, Seen, To, changed};

struct Rand(u64);
impl Rand {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    fn to(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    fn of<'a, T>(&mut self, all: &'a [T]) -> &'a T {
        &all[self.to(all.len())]
    }
}
const PIECES: &[&str] = &[
    "a",
    "word",
    " ",
    "  ",
    "\n",
    "\n",
    "\n\n",
    "- ",
    "1. ",
    "2. ",
    "10. ",
    "- [ ] ",
    "- [x] ",
    "* ",
    "\t",
    "é",
    "e\u{301}",
    "\u{301}",
    "🇦🇹",
    "🇦",
    "👩‍👩‍👧",
    "\u{200d}",
    "你好",
    "مرحبا",
    "क्षि",
    "**",
    "*",
    "~~",
    "(",
    "\"",
    "\r\n",
    "\r",
    "•  x",
    "3) ",
    "\u{600}",
    "1",
    "https://a.b/c",
    ".",
    ",",
    "_",
    "`",
    "\u{a0}",
    "😀",
    "- a\n  - b\n- c",
    "1. a\n2. b\n3. c\n",
];
fn text(r: &mut Rand, n: usize) -> String {
    (0..r.to(n)).map(|_| *r.of(PIECES)).collect()
}
fn way(r: &mut Rand) -> To {
    *r.of(&[
        To::Left,
        To::Right,
        To::WordLeft,
        To::WordRight,
        To::LineStart,
        To::LineEnd,
        To::Up,
        To::Down,
        To::BlockUp,
        To::BlockDown,
        To::Start,
        To::End,
    ])
}
fn act(r: &mut Rand, len: usize) -> Act {
    match r.to(41) {
        0..8 => Act::Write(r.of(PIECES).to_string()),
        8..11 => Act::Enter,
        11 | 12 => Act::Paste(text(r, 8)),
        13..17 => Act::Erase(way(r)),
        17..21 => Act::Go { to: way(r), select: r.to(2) == 0 },
        // Also places in the middle of a character and behind the end.
        21 | 22 => Act::Put { at: r.to(len + 3), select: r.to(2) == 0 },
        23 => Act::AddCaret(r.to(len + 3)),
        24 => Act::NextSame,
        25 => r.of(&[Act::OneCaret, Act::All, Act::AllSame, Act::AddLine(To::Up), Act::AddLine(To::Down)]).clone(),
        26 => {
            if r.to(2) == 0 {
                Act::Word(r.to(len + 3))
            } else {
                Act::Line(r.to(len + 3))
            }
        }
        27 => Act::LinesUp,
        28 => Act::LinesDown,
        29 => Act::Double,
        30 | 31 => Act::In,
        32 => Act::Out,
        33 => Act::Tick,
        34 => Act::Around(r.of(&["**", "*", "~~", "`"])),
        35 | 36 => Act::Back,
        37 => Act::Again,
        38 => Act::Earlier,
        39 => Act::Carry { line: r.to(len + 3), to: r.to(len + 3), wide: r.to(6) },
        _ => Act::Later,
    }
}

/// The simple model: what an edit says is done to a `String`.
fn follow(model: &mut String, edits: &[Edit], what: &str) {
    for e in edits {
        assert!(
            model.is_char_boundary(e.at.start) && model.is_char_boundary(e.at.end),
            "{what}: an edit cuts a letter"
        );
        model.replace_range(e.at.clone(), &e.with);
    }
}
fn sound(i: &Ink, what: &str) {
    let t = i.text();
    assert!(!i.carets().is_empty() && i.lead() < i.carets().len(), "{what}");
    let mut last: Option<Caret> = None;
    for c in i.carets() {
        for p in [c.at, c.from] {
            assert!(p <= t.len() && t.is_char_boundary(p), "{what}: a caret in a letter");
            // Checked the slow way, over the whole text.
            if t.len() < 60 {
                assert!(p == t.len() || t.grapheme_indices(true).any(|g| g.0 == p), "{what}: {p} in {t:?}");
            }
        }
        if let Some(l) = last {
            assert!(
                l.range().end <= c.range().start
                    && (l.range().end < c.range().start || !(l.is_empty() || c.is_empty())),
                "{what}: carets on top of each other {:?}",
                i.carets()
            );
        }
        last = Some(*c);
    }
}

fn run(seed: u64, acts: usize) {
    let mut r = Rand(seed);
    let mut done = 0;
    while done < acts {
        let start = text(&mut r, 30);
        let mut i = Ink::new(&start);
        i.ways.ticked_last = r.to(3) == 0;
        i.ways.list = r.to(5) == 0;
        i.ways.points = r.to(6) > 0;
        let mut model = start.clone();
        // The text after each undo step, as far as it is known.
        let mut known: Vec<String> = vec![start.clone()];
        // Where the carets were before and after each of them.
        let mut stands: Vec<(Vec<Caret>, Vec<Caret>)> = vec![(vec![], vec![])];
        for _ in 0..r.to(60) {
            done += 1;
            let was = model.clone();
            let (stood, old) = (i.carets().to_vec(), i.steps());
            let many = old.len();
            let trace;
            let edits = match r.to(60) {
                0 => {
                    // Another machine writes something somewhere.
                    let mut p = r.to(was.len() + 1);
                    while !was.is_char_boundary(p) {
                        p -= 1;
                    }
                    let mut q = (p + r.to(6)).min(was.len());
                    while !was.is_char_boundary(q) {
                        q += 1;
                    }
                    let other = format!("{}{}{}", &was[..p], text(&mut r, 4), &was[q..]);
                    trace = format!("take_in {other:?} for {was:?}");
                    let e = i.take_in(&other);
                    assert_eq!(i.text(), other, "{trace}");
                    if let [c] = stood[..] {
                        let to = |p| {
                            snug(
                                &other,
                                e.iter().fold(p, |p, e| {
                                    if p <= e.at.start {
                                        p
                                    } else if p < e.at.end {
                                        e.at.start
                                    } else {
                                        p + e.with.len() - e.at.len()
                                    }
                                }),
                            )
                        };
                        assert_eq!(i.carets(), [Caret { at: to(c.at), from: to(c.from) }], "{trace}");
                    }
                    // The undo steps were rebuilt, so the texts noted for them no longer count.
                    known.clear();
                    e
                }
                1 => {
                    let f = Find::plain(r.of(&["a", "1", "\n", "word"])).ready().unwrap();
                    let at: Vec<_> = f.all(i.text()).collect();
                    let with = text(&mut r, 3);
                    trace = format!("replace {at:?} by {with:?} in {was:?}");
                    i.replace(&at, &with)
                }
                2 => {
                    let c = Composed {
                        before: r.to(4),
                        after: r.to(4),
                        commit: Some(text(&mut r, 3)),
                        ..Composed::default()
                    };
                    trace = format!("{c:?} in {was:?}");
                    i.compose(c)
                }
                3 => {
                    i.pause();
                    i.hold(r.to(3) == 0);
                    trace = String::new();
                    vec![]
                }
                _ => {
                    let a = act(&mut r, was.len());
                    trace = format!("{a:?} at {:?} in {was:?}", i.carets());
                    let seen = lines(i.text());
                    i.act(a, &seen)
                }
            };
            follow(&mut model, &edits, &trace);
            assert_eq!(model, i.text(), "seed {seed}: {trace}");
            sound(&i, &trace);
            if trace.starts_with("Lines") {
                // Every line is still there, its number apart.
                let all = |t: &str| {
                    let mut l: Vec<String> =
                        t.split('\n').map(|l| l.replace(|c: char| c.is_ascii_digit() || c == '\r', "")).collect();
                    l.sort();
                    l
                };
                assert_eq!(all(&was), all(&model), "seed {seed}: {trace}");
            }
            if let Some(c) = changed(&edits) {
                // Nothing changed outside the reported range.
                assert!(was.starts_with(&model[..c.start]) && was.ends_with(&model[c.end..]), "{trace}: {c:?}");
            } else {
                assert_eq!(was, model);
            }
            let steps = i.steps();
            if steps.len() == many + 1 && !edits.is_empty() && !steps[many].outside {
                // A separate undo step: undo and redo put the carets back where they were.
                let after = i.carets().to_vec();
                let e = i.act(Act::Back, &|_, _| None);
                follow(&mut model, &e, "Back");
                assert_eq!((i.text(), i.carets()), (was.as_str(), &stood[..]), "seed {seed}: back over {trace}");
                let e = i.act(Act::Again, &|_, _| None);
                follow(&mut model, &e, "Again");
                assert_eq!((i.text(), i.carets()), (model.as_str(), &after[..]), "seed {seed}: again {trace}");
            }
            let now = steps.iter().position(|s| s.now).unwrap();
            if known.is_empty() {
                continue;
            }
            let came = old.iter().position(|s| s.now).unwrap();
            if now >= stands.len() {
                stands.push((stood, i.carets().to_vec()));
            } else if now == came {
                if !edits.is_empty() {
                    stands[now].1 = i.carets().to_vec();
                }
            } else {
                // Undo goes straight to where a step began, redo to where it ended.
                let mut from = came;
                while from > now && steps[from].up != now {
                    from = steps[from].up;
                }
                let there = if from > now && steps[from].up == now { &stands[from].0 } else { &stands[now].1 };
                assert_eq!(i.carets(), &there[..], "seed {seed}: carets after {trace}");
            }
            if now < known.len() {
                // Back or forward at a step, the text is what it was there, unless the step has just grown.
                if known[now] != model {
                    assert_eq!(now + 1, known.len(), "seed {seed}: {trace}");
                    known[now] = model.clone();
                }
            } else {
                assert_eq!(now, known.len(), "seed {seed}: {trace}");
                known.push(model.clone());
            }
        }
        // Every step that ever was, in any order.
        for _ in 0..if known.is_empty() { 0 } else { 5 } {
            let n = r.to(known.len());
            let e = i.go_step(n);
            follow(&mut model, &e, "go_step");
            assert_eq!((i.text(), model.as_str()), (known[n].as_str(), known[n].as_str()), "seed {seed}: step {n}");
        }
        // Undone all the way, it is the text we began with.
        while !i.steps()[0].now {
            let e = i.act(Act::Back, &|_, _| None);
            follow(&mut model, &e, "Back");
            assert_eq!(model, i.text());
        }
        if !known.is_empty() {
            assert_eq!(i.text(), known[0]);
        }
    }
}
/// Up and down as if no line was broken.
fn line_near(t: &str, p: usize, to: To) -> Option<usize> {
    let start = t[..p].rfind('\n').map_or(0, |i| i + 1);
    match to {
        To::Up => Some(t[..start.checked_sub(1)?].rfind('\n').map_or(0, |i| i + 1)),
        To::Down => Some(p + t[p..].find('\n')? + 1),
        _ => None,
    }
}
fn lines(t: &str) -> impl Fn(usize, To) -> Option<usize> + use<> {
    let t = t.to_string();
    move |p, to| line_near(&t, p, to)
}

fn acts() -> usize {
    std::env::var("UTAKATA_ACTS").ok().and_then(|n| n.parse().ok()).unwrap_or(if cfg!(debug_assertions) {
        100_000
    } else {
        20_000_000
    }) / 4
}
/// The nearest place from here on that is between two whole characters.
fn snug(t: &str, p: usize) -> usize {
    t.grapheme_indices(true).map(|g| g.0).find(|g| *g >= p).unwrap_or(t.len())
}

/// Text and carets done the simplest way: every search starts at the beginning of the text, and
/// carets are handled one by one from the last to the first.
struct Simple {
    t: String,
    c: Vec<Caret>,
}
impl Simple {
    fn tidy(&mut self) {
        let t = &self.t;
        let mut all: Vec<Caret> = self.c.iter().map(|c| Caret { at: snug(t, c.at), from: snug(t, c.from) }).collect();
        all.sort_by_key(|c| (c.range().start, c.range().end));
        all.dedup();
        self.c = all;
    }
    fn apart(&self) -> bool {
        self.c.windows(2).all(|w| {
            let (a, b) = (w[0].range(), w[1].range());
            a.end < b.start || (a.end == b.start && !a.is_empty() && !b.is_empty())
        })
    }
    fn go(&self, p: usize, to: To) -> usize {
        let cuts: Vec<usize> = self.t.grapheme_indices(true).map(|g| g.0).chain([self.t.len()]).collect();
        let n = cuts.iter().position(|c| *c == p).unwrap();
        let ends = |c: usize| self.t[c..].starts_with(['\n']) || self.t[c..].starts_with("\r\n");
        match to {
            To::Left => cuts[n.saturating_sub(1)],
            To::Right => cuts[(n + 1).min(cuts.len() - 1)],
            To::LineStart => self.t[..p].rfind('\n').map_or(0, |i| i + 1),
            To::LineEnd => cuts[n..].iter().copied().find(|c| ends(*c)).unwrap_or(self.t.len()),
            To::Start => 0,
            _ => self.t.len(),
        }
    }
    /// Puts something at each caret's place.
    fn put(&mut self, places: Vec<std::ops::Range<usize>>, with: &str) {
        for n in (0..places.len()).rev() {
            let r = places[n].clone();
            self.t.replace_range(r.clone(), with);
            self.c[n] = Caret::here(r.start + with.len());
            for c in &mut self.c[n + 1..] {
                *c = Caret::here(c.at + with.len() - r.len());
            }
        }
    }
}
impl Simple {
    /// Two carets may delete the same bytes, so each byte is checked by itself.
    fn erase(&mut self, places: Vec<std::ops::Range<usize>>) {
        let stays = |b: &usize| !places.iter().any(|r| r.contains(b));
        self.c = places.iter().map(|r| Caret::here((0..r.start).filter(stays).count())).collect();
        self.t = String::from_utf8((0..self.t.len()).filter(stays).map(|b| self.t.as_bytes()[b]).collect()).unwrap();
    }
}
fn simple(seed: u64, acts: usize) {
    let mut r = Rand(seed);
    let (mut done, mut looked) = (0, 0);
    while done < acts {
        let start = text(&mut r, 14);
        let mut i = Ink::new(&start);
        (i.ways.points, i.ways.around) = (false, false);
        let mut m = Simple { t: start.clone(), c: vec![Caret::here(start.len())] };
        for _ in 0..40 {
            done += 1;
            let was = (m.t.clone(), m.c.clone());
            let to = *r.of(&[To::Left, To::Left, To::Right, To::Right, To::LineStart, To::LineEnd, To::Start, To::End]);
            let a = match r.to(9) {
                0..3 => {
                    let s = *r.of(PIECES);
                    m.put(m.c.iter().map(|c| c.range()).collect(), s);
                    Act::Write(s.into())
                }
                3 => {
                    let places: Vec<_> = m.c.iter().map(|c| c.range()).collect();
                    // One caret, as each goes on as far in as its own line.
                    if places.len() > 1 {
                        continue;
                    }
                    let line = m.go(places[0].start, To::LineStart);
                    let lead: String =
                        m.t[line..places[0].start].chars().take_while(|c| matches!(c, ' ' | '\t')).collect();
                    m.put(places, &format!("\n{lead}"));
                    Act::Enter
                }
                4 | 5 => {
                    let places =
                        m.c.iter()
                            .map(|c| {
                                if !c.is_empty() {
                                    return c.range();
                                }
                                let mut q = m.go(c.at, to);
                                if q == c.at && to == To::LineStart {
                                    q = m.go(q, To::Left);
                                }
                                if q == c.at && to == To::LineEnd {
                                    q = m.go(q, To::Right);
                                }
                                c.at.min(q)..c.at.max(q)
                            })
                            .collect();
                    m.erase(places);
                    Act::Erase(to)
                }
                6 | 7 => {
                    let select = r.to(2) == 0;
                    m.c =
                        m.c.iter()
                            .map(|c| {
                                let side = !select && !c.is_empty();
                                let at = match to {
                                    To::Left if side => c.range().start,
                                    To::Right if side => c.range().end,
                                    _ => m.go(c.at, to),
                                };
                                Caret { at, from: if select { c.from } else { at } }
                            })
                            .collect();
                    Act::Go { to, select }
                }
                _ => {
                    let at = r.to(m.t.len() + 1);
                    m.c.push(Caret::here(at));
                    Act::AddCaret(at)
                }
            };
            m.tidy();
            i.act(a.clone(), &|_, _| None);
            assert_eq!(m.t, i.text(), "seed {seed}: {a:?} at {was:?}");
            // `sound` checks how carets that met are merged.
            if m.apart() {
                looked += 1;
                assert_eq!(m.c, i.carets(), "seed {seed}: {a:?} at {was:?}");
            } else {
                m.c = i.carets().to_vec();
            }
        }
    }
    assert!(looked > acts / 2, "only {looked} of {done} were compared");
}
#[test]
fn text_and_carets_by_hand() {
    simple(9, acts());
}
#[test]
fn any_acts_1() {
    run(1, acts());
}
#[test]
fn any_acts_2() {
    run(20_002, acts());
}
#[test]
fn any_acts_3() {
    run(30_003, acts());
}
#[test]
fn any_acts_4() {
    run(40_004, acts());
}

struct Lines<'a>(&'a str);
impl Seen for Lines<'_> {
    fn x(&self, p: usize) -> f32 {
        p as f32
    }
    fn step(&self, p: usize, to: To, _: f32) -> Option<usize> {
        line_near(self.0, p, to)
    }
}
/// Random keys, the usual ones or Vim's, with a clipboard that answers at once, later or with other text.
fn any_keys(vim: bool, seed: u64, many: usize) {
    // If a key hangs, this says which one it was.
    let at = std::sync::Arc::new(std::sync::Mutex::new((std::time::Instant::now(), String::new())));
    let look = std::sync::Arc::downgrade(&at);
    std::thread::spawn(move || {
        while let Some(look) = look.upgrade() {
            std::thread::sleep(std::time::Duration::from_secs(1));
            let at = look.lock().unwrap();
            if at.0.elapsed().as_secs() > 10 {
                eprintln!("a key takes more than 10 s: {}", at.1);
                std::process::exit(3);
            }
        }
    });
    let mut r = Rand(seed);
    let named = [
        Key::Enter,
        Key::Tab,
        Key::Escape,
        Key::Escape,
        Key::Backspace,
        Key::Delete,
        Key::Left,
        Key::Right,
        Key::Up,
        Key::Down,
        Key::Home,
        Key::End,
        Key::PageUp,
    ];
    let letters: Vec<char> =
        "hjklwbeWBE0^$gG{}%;,nN*#dcydcy<>~xXDCsSYJpPiaIAoOu.vVrftFT/?|+-_\"'`()[]123zU éß🎉你".chars().collect();
    let mut done = 0;
    while done < many {
        let mut i = Ink::new(&text(&mut r, 25));
        let (mut k, mut clip, mut model, start) =
            (Keys::new(vim), String::from("clip\n"), i.text().to_string(), i.text().to_string());
        let mut trace = vec![];
        for _ in 0..r.to(80) {
            done += 1;
            let mut p = Press::new(if r.to(5) == 0 { *r.of(&named) } else { Key::Char(*r.of(&letters)) });
            (p.ctrl, p.alt, p.shift) = (r.to(12) == 0, r.to(40) == 0, r.to(12) == 0);
            if r.to(50) == 0 {
                let at = r.to(i.text().len() + 1);
                let e = i.act(Act::Put { at, select: r.to(2) == 0 }, &|_, _| None);
                assert!(e.is_empty());
            }
            if r.to(60) == 0 {
                let t = format!("{}{}", i.text(), text(&mut r, 3));
                let e = i.take_in(&t);
                follow(&mut model, &e, "take_in");
            }
            trace.push(format!("{p:?}"));
            *at.lock().unwrap() = (
                std::time::Instant::now(),
                format!(
                    "{:?} at {:?}, {:?}, waiting {:?}, clip {clip:?}, after {:?}",
                    model.get(..300).unwrap_or(&model),
                    i.carets(),
                    k.mode(),
                    k.waiting(),
                    trace[trace.len().saturating_sub(20)..].iter().map(|t| &t[12..30]).collect::<Vec<_>>()
                ),
            );
            let now = model.clone();
            let mut h = k.press(&mut i, &p, &Lines(&now));
            loop {
                follow(&mut model, &h.edits, "keys");
                assert_eq!(model, i.text(), "{start:?} {trace:#?}");
                let mut paste = false;
                for a in h.asks {
                    match a {
                        Ask::Copy(s) => clip = s,
                        Ask::Paste => paste = true,
                        _ => {}
                    }
                }
                if !paste {
                    break;
                }
                if r.to(9) == 0 {
                    clip = text(&mut r, 3);
                }
                let now = model.clone();
                h = k.given(&mut i, &clip, &Lines(&now));
            }
            sound(&i, "keys");
            assert!(k.at(&i) <= i.text().len());
        }
        k.leave(&mut i);
        while !i.steps()[0].now {
            let e = i.act(Act::Back, &|_, _| None);
            follow(&mut model, &e, "Back");
        }
        assert_eq!((i.text(), model.as_str()), (start.as_str(), start.as_str()));
    }
}
#[test]
fn any_keys_usual() {
    any_keys(false, 5, acts() / 2);
}
#[test]
fn any_keys_vim() {
    any_keys(true, 6, acts());
}
