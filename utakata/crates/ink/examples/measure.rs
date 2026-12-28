//! How long each act takes in 10 MB: at the beginning, in the middle and at the end, and in a text
//! of one single line. `cargo run --release -p utakata-ink --example measure`
use std::{
    hint::black_box,
    time::{Duration, Instant},
};
use utakata_ink::{Act, Caret, Composed, Find, Ink, Key, Keys, Press, Seen, To, changed};

const SIZE: usize = 10_000_000;
const LINES: &str = "# A heading\n\nSome words of a note, with **bold** ones and a link: https://example.org/a?b=c\nEin Satz mit Umlauten: äöü ß, und 你好世界, مرحبا 👩‍👩‍👧.\n\n- a point\n  - one below it\n  - [ ] to do\n  - [x] done\n- another point\n\n1. first\n2. second\n3. third\n\n";

struct Whole;
impl Seen for Whole {
    fn x(&self, _: usize) -> f32 {
        0.
    }
    fn step(&self, _: usize, _: To, _: f32) -> Option<usize> {
        None
    }
}
/// The median and the worst, since one slow key is what is felt.
fn times(mut all: Vec<Duration>) -> (f64, f64) {
    all.sort();
    let ms = |d: Duration| d.as_secs_f64() * 1000.;
    (ms(all[all.len() / 2]), ms(all[all.len() - 1]))
}
fn show(what: &str, all: &[(f64, f64)]) {
    let worst = all.iter().map(|a| a.1).fold(0., f64::max);
    println!(
        "{what:<34}{}{}",
        all.iter().map(|a| format!("{:>9.3} /{:>7.3}", a.0, a.1)).collect::<String>(),
        if worst > 1. { "  over 1 ms" } else { "" }
    );
}
fn near(t: &str, p: usize) -> usize {
    t[..p].rfind("\n- a point").map_or_else(|| t.ceil_char_boundary(p), |i| i + 10)
}

fn main() {
    let many = LINES.repeat(SIZE / LINES.len());
    let one = many.replace('\n', " ");
    println!("{} bytes in {} lines; the middle and the worst of 60 times, in ms\n", many.len(), many.lines().count());
    println!("{:<34}{:>18}{:>18}{:>18}{:>18}", "", "beginning", "middle", "end", "one line, middle");
    let places = [(&many, 10), (&many, SIZE / 2), (&many, many.len() - 50), (&one, SIZE / 2)];
    let mut inks: Vec<(Ink, usize)> = places.iter().map(|(t, p)| (Ink::new(t), near(t, *p))).collect();

    let acts: Vec<(&str, Act, bool)> = vec![
        ("a letter", Act::Write("x".into()), false),
        ("Enter", Act::Enter, false),
        ("Backspace", Act::Erase(To::Left), false),
        ("a word away", Act::Erase(To::WordLeft), false),
        ("the rest of the line away", Act::Erase(To::LineEnd), false),
        ("paste a line", Act::Paste("some words\nand more\n".into()), false),
        ("paste a link on a word", Act::Paste("https://example.org".into()), true),
        ("bracket round a word", Act::Write("(".into()), true),
        ("bold", Act::Around("**"), true),
        ("lines up", Act::LinesUp, false),
        ("lines down", Act::LinesDown, false),
        ("double", Act::Double, false),
        ("in", Act::In, false),
        ("out", Act::Out, false),
        ("tick", Act::Tick, false),
        ("left", Act::Go { to: To::Left, select: false }, false),
        ("right", Act::Go { to: To::Right, select: true }, false),
        ("a word left", Act::Go { to: To::WordLeft, select: false }, false),
        ("a word right", Act::Go { to: To::WordRight, select: true }, false),
        ("to the start of the line", Act::Go { to: To::LineStart, select: false }, false),
        ("to the end of the line", Act::Go { to: To::LineEnd, select: false }, false),
        ("a block up", Act::Go { to: To::BlockUp, select: false }, false),
        ("a block down", Act::Go { to: To::BlockDown, select: false }, false),
        ("to the start", Act::Go { to: To::Start, select: true }, false),
        ("to the end", Act::Go { to: To::End, select: true }, false),
        ("select all", Act::All, false),
        ("next same", Act::NextSame, true),
    ];
    for (name, act, word) in &acts {
        let all: Vec<_> = inks
            .iter_mut()
            .map(|(i, p)| {
                times(
                    (0..60)
                        .map(|_| {
                            if *word {
                                i.act(Act::Word(*p - 2), &|_, _| None);
                            } else {
                                i.act(Act::Put { at: *p, select: false }, &|_, _| None);
                            }
                            i.pause();
                            let steps = i.steps().len();
                            let began = Instant::now();
                            let e = black_box(i.act(act.clone(), &|_, _| None));
                            black_box(changed(&e));
                            let took = began.elapsed();
                            if i.steps().len() > steps {
                                i.act(Act::Back, &|_, _| None);
                            }
                            took
                        })
                        .collect(),
                )
            })
            .collect();
        show(name, &all);
    }
    let mut each = |name: &str, f: &mut dyn FnMut(&mut Ink, usize, usize)| {
        let all: Vec<_> = inks
            .iter_mut()
            .map(|(i, p)| {
                i.act(Act::Put { at: *p, select: false }, &|_, _| None);
                times(
                    (0..60)
                        .map(|n| {
                            let began = Instant::now();
                            f(i, *p, n);
                            began.elapsed()
                        })
                        .collect(),
                )
            })
            .collect();
        show(name, &all);
    };
    each("write on, 60 letters", &mut |i, _, _| {
        i.act(Act::Write("x".into()), &|_, _| None);
    });
    each("back and again", &mut |i, _, n| {
        i.act(if n % 2 == 0 { Act::Back } else { Act::Again }, &|_, _| None);
    });
    each("an input method", &mut |i, _, _| {
        i.compose(Composed { commit: Some("你".into()), ..Composed::default() });
    });
    let mut keys = [Keys::new(false), Keys::new(true)];
    each("a key, usual set", &mut |i, _, _| {
        keys[0].press(i, &Press::new(Key::Char('a')), &Whole);
    });
    each("x, Vim set", &mut |i, _, _| {
        keys[1].press(i, &Press::new(Key::Char('x')), &Whole);
    });
    each("100 carets, a letter", &mut |i, p, n| {
        if n == 0 {
            let all: Vec<_> =
                (0..100).map(|k| Caret::here(i.text().ceil_char_boundary(p + k * 3).min(i.text().len()))).collect();
            i.choose(&all);
        }
        i.act(Act::Write("x".into()), &|_, _| None);
    });
    each("find the next (it is near)", &mut |i, _, _| {
        let f = Find::plain("point").ready();
        black_box(f.map(|f| i.next(&f, false)).ok());
    });
    each("another machine: one line", &mut |i, p, _| {
        let mut t = i.text().to_string();
        t.insert(t.ceil_char_boundary(p), 'y');
        i.renew(&t);
    });
    each("  the same, only making the text", &mut |i, p, _| {
        let mut t = i.text().to_string();
        t.insert(t.ceil_char_boundary(p), 'y');
        black_box(&t);
    });

    println!("\nWhat goes through the whole text, in ms:");
    let whole = |name: &str, f: &mut dyn FnMut(&mut Ink)| {
        let all = [&many, &one].map(|t| {
            times(
                (0..4)
                    .map(|_| {
                        let mut i = Ink::new(t);
                        let began = Instant::now();
                        f(&mut i);
                        began.elapsed()
                    })
                    .collect(),
            )
        });
        println!("{name:<40}{:>9.1}{:>9.1} (one line)", all[0].0, all[1].0);
    };
    whole("open 10 MB", &mut |i| {
        black_box(Ink::new(&many));
        black_box(i);
    });
    whole("find all, plain", &mut |i| {
        black_box(i.find("point", false));
    });
    whole("find all, exact", &mut |i| {
        black_box(i.find("point", true));
    });
    whole("find what is not there", &mut |i| {
        black_box(i.find("nowhere at all", false));
    });
    whole("find all, pattern [a-z]+ing", &mut |i| {
        let f = Find { pattern: true, ..Find::plain("[a-z]+ing") }.ready();
        black_box(f.map(|f| f.all(i.text()).count()).ok());
    });
    whole("replace all, about 70,000", &mut |i| {
        let at = i.find("point", true);
        black_box(i.replace(&at, "spot").len());
    });
    whole("select all the same, 70,000 carets", &mut |i| {
        i.act(Act::Word(many.find("point").unwrap_or(0)), &|_, _| None);
        i.act(Act::AllSame, &|_, _| None);
        black_box(i.carets().len());
    });
    whole("  and find them, and write one letter", &mut |i| {
        let at: Vec<_> = i.find("point", true).into_iter().map(Caret::over).collect();
        i.choose(&at);
        i.act(Act::Write("x".into()), &|_, _| None);
    });
    whole("all of it away", &mut |i| {
        i.act(Act::All, &|_, _| None);
        i.act(Act::Erase(To::Left), &|_, _| None);
    });
    let numbered: String = (1..=100_000).map(|n| format!("{n}. point\n")).collect();
    whole("a new point first of 100,000 numbers", &mut |_| {
        let mut i = Ink::new(&numbered);
        i.act(Act::Put { at: 8, select: false }, &|_, _| None);
        i.act(Act::Enter, &|_, _| None);
        black_box(i.text().len());
    });
    // Two million letters typed in the middle: how often is one slow, as room must be made?
    let mut i = Ink::new(&many);
    i.act(Act::Put { at: near(&many, SIZE / 2), select: false }, &|_, _| None);
    let mut all = vec![];
    let began = Instant::now();
    while began.elapsed().as_secs() < 5 {
        let one = Instant::now();
        i.act(Act::Write("eight by ".into()), &|_, _| None);
        all.push(one.elapsed());
    }
    let slow = all.iter().filter(|a| a.as_micros() > 1000).count();
    let n = all.len();
    let (mid, worst) = times(all);
    println!(
        "written on in the middle {n} times, {} bytes: {mid:.3} ms, the worst {worst:.3} ms, {slow} over 1 ms",
        n * 9
    );
}
