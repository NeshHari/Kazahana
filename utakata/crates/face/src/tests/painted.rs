//! Painting only what changed gives the same picture as painting all of it, whatever one does, and
//! nothing in the head and the foot lies on anything else.
use super::*;

/// Every key at random, for a while, with a look at each picture. UTAKATA_SEED and UTAKATA_STEPS go further.
#[test]
fn only_what_changed_is_painted_whatever_one_does() {
    walk(1, "");
}
#[test]
fn only_what_changed_is_painted_on_another_way() {
    walk(2, "");
}
#[test]
fn only_what_changed_is_painted_on_a_third_way() {
    walk(3, "");
}
#[test]
fn only_what_changed_is_painted_in_the_manner_of_vim() {
    walk(4, "vim");
}
#[test]
fn only_what_changed_is_painted_while_the_window_goes_by_the_note() {
    walk(5, "grows");
}

fn walk(way: u64, manner: &str) {
    let mut seed = std::env::var("UTAKATA_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(7u64) * 10 + way;
    let mut dice = |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    };
    let long: String =
        (0..60).map(|i| format!("- [{}] line {i} of **many** = {i}\n", if i % 3 == 0 { "x" } else { " " })).collect();
    let mut t = try_with(
        &[
            "Plan\n3 * 4 =\n> quoted\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n---\n[link](https://a.b/c/d/e) `code`",
            &long,
            "code rust\nfn main() {}\n",
            "שלום עולם\nand on",
            "timer 5 tea",
        ],
        Taste { keys: manner.into(), settings: page::settings(), ..Taste::default() },
    );
    let (w, h) = (640, if manner == "grows" { 560 } else { 480 });
    if manner == "grows" {
        t.app.room = Some(560.0);
    }
    let whole = Pixels { x0: 0, y0: 0, x1: w, y1: h };
    let (mut px, mut last) = (vec![0u32; (w * h) as usize], Scene::default());
    let mut old = vec![whole];
    use Keysym as K;
    let keys = [
        (K::Left, "a"),
        (K::Right, "a"),
        (K::Right, "a"),
        (K::Down, ""),
        (K::Up, "s"),
        (K::Next, ""),
        (K::Prior, ""),
        (K::End, "c"),
        (K::Home, "c"),
        (K::BackSpace, ""),
        (K::Delete, "c"),
        (K::Return, ""),
        (K::Return, "c"),
        (K::Tab, ""),
        (K::z, "c"),
        (K::Z, "cs"),
        (K::o, "c"),
        (K::Escape, ""),
        (K::Escape, ""),
        (K::f, "c"),
        (K::slash, "c"),
        (K::comma, "c"),
        (K::Right, ""),
        (K::Down, ""),
        (K::backslash, "c"),
        (K::F6, ""),
        (K::t, "c"),
        (K::S, "cs"),
        (K::d, "c"),
        (K::D, "cs"),
        (K::b, "c"),
        (K::n, "c"),
        (K::w, "c"),
        (K::T, "cs"),
        (K::equal, "c"),
        (K::_0, "c"),
        (K::Down, "a"),
        (K::a, "c"),
        (K::k, "c"),
        (K::L, "cs"),
        (K::B, "cs"),
        (K::F3, ""),
    ];
    let letters: Vec<char> =
        if manner == "vim" { "iaoOxdwyyjkhlggGVvcp.u0$3ub 1=\n" } else { "ab 12*=-[]é日`\n" }.chars().collect();
    for step in 0..std::env::var("UTAKATA_STEPS").ok().and_then(|s| s.parse().ok()).unwrap_or(200) {
        let what = if dice(5) < 2 {
            let c = letters[dice(letters.len())];
            t.write(&c.to_string());
            format!("{c:?}")
        } else {
            let (k, m) = keys[dice(keys.len())];
            t.press(k, m);
            format!("{k:?} {m}")
        };
        t.app.asks.clear();
        if dice(6) == 0 {
            t.wait(1.0 + dice(40) as f64);
        }
        for _ in 0..dice(5) + 1 {
            if t.app.room.is_some() {
                t.app.reach();
            }
            let scene = t.app.scene();
            for a in scene.changed(&last) {
                add(&mut old, a);
            }
            if t.app.fading() {
                old = vec![whole];
            }
            scene.paint(&mut px, w, h, &old, t.app.tones());
            t.app.painted();
            old.clear();
            let mut all = vec![0u32; px.len()];
            scene.paint(&mut all, w, h, &[whole], t.app.tones());
            if let Some(i) = (0..px.len()).find(|i| px[*i] != all[*i]) {
                panic!("step {step}, {what}: another picture at {}, {}", i as i32 % w, i as i32 / w);
            }
            last = scene;
            t.app.tick(1.0 / 60.0);
        }
        for (id, p) in &t.app.pages {
            if let Some(n) = t.app.keep.note(id) {
                assert_eq!(p.text(), n.text, "step {step}, {what}");
            }
        }
    }
    // At rest there is nothing to paint.
    for _ in 0..4 {
        t.press(K::Escape, "");
    }
    t.rest();
    let last = t.app.scene();
    assert!(t.app.scene().changed(&last).is_empty());
}

/// From one slot to another far away, with two buffers in turn as in the window: what the compositor is told has
/// changed is all that it takes from a buffer, and that has to be the whole picture.
#[test]
fn a_note_that_slides_in_is_whole_in_every_frame() {
    let notes = [
        "code rust\nfn main() {\n    println!(\"kazahana\");\n}\n",
        "two",
        "three",
        "渡り Watari\n\n# hot-swaps your desktop\n# even mid-sentence",
        "five",
    ];
    let mut t = tried(&notes);
    t.app.act_on(Do::PutSlot(1));
    for _ in 0..3 {
        t.press(Keysym::Right, "a").rest();
    }
    t.app.act_on(Do::PutSlot(2));
    t.press(Keysym::_1, "a").rest();
    let (w, h) = (640, 480);
    let whole = Pixels { x0: 0, y0: 0, x1: w, y1: h };
    let mut last = t.app.scene();
    let mut screen = vec![0u32; (w * h) as usize];
    last.paint(&mut screen, w, h, &[whole], t.app.tones());
    let mut held = [(screen.clone(), vec![whole]), (screen.clone(), vec![whole])];
    t.press(Keysym::_2, "a");
    let mut frames = 0;
    while t.app.moving() {
        t.app.tick(1.0 / 60.0);
        let scene = t.app.scene();
        let new = scene.changed(&last);
        for b in &mut held {
            new.iter().for_each(|a| add(&mut b.1, *a));
        }
        let (px, old) = &mut held[frames % 2];
        scene.paint(px, w, h, old, t.app.tones());
        old.clear();
        for a in &new {
            let a = a.both(whole);
            for y in a.y0..a.y1 {
                let r = (y * w + a.x0) as usize..(y * w + a.x1) as usize;
                screen[r.clone()].copy_from_slice(&px[r]);
            }
        }
        let mut all = vec![0u32; screen.len()];
        scene.paint(&mut all, w, h, &[whole], t.app.tones());
        assert!(screen == all, "frame {frames} is not whole");
        last = scene;
        frames += 1;
    }
    assert!(frames > 10 && t.here().contains("Watari"), "{frames} {}", t.here());
}

/// The words of the head and the foot that lie on each other, or on the dots and the buttons.
fn on_each_other(scene: &Scene, (w, h): (f32, f32)) -> Vec<(Pixels, Pixels)> {
    use crate::paint::What;
    let seen: Vec<_> = scene
        .items
        .iter()
        .filter_map(|i| {
            let words = matches!(i.what, What::Words(_));
            if !words && !matches!(i.what, What::Stroke { .. }) && (i.at.h - 5.0).abs() > 0.1 {
                return None;
            }
            let p = i.pixels().both(i.clip).both(Rect::new(0.0, 0.0, w, h).pixels());
            let edge = p.y1 as f32 <= crate::app::HEAD || p.y0 as f32 >= h - crate::app::FOOT;
            (edge && !p.empty()).then_some((words, p))
        })
        .collect();
    let mut found = vec![];
    for (i, a) in seen.iter().enumerate() {
        for b in &seen[i + 1..] {
            if (a.0 || b.0) && !a.1.both(b.1).empty() {
                found.push((a.1, b.1));
            }
        }
    }
    found
}

#[test]
fn nothing_in_the_head_and_the_foot_lies_on_something_else() {
    let sums = "Money\n1200 * 3 =\n250 + 50 =\ntotal\n";
    for keys in ["usual", "vim"] {
        let mut t = try_with(
            &[
                sums,
                "Second note\nwith words",
                "third",
                "fourth",
                "timer 90 a long name for what is in the oven",
                "timer 25 Kazahana: github and more",
            ],
            Taste { keys: keys.into(), ..Taste::default() },
        );
        for slot in 1..=4 {
            t.app.act_on(Do::PutSlot(slot));
            t.press(Keysym::Right, "a").rest();
        }
        t.press(Keysym::S, "cs").press(Keysym::Right, "a").rest().press(Keysym::S, "cs").rest();
        assert_eq!(t.app.runs.len(), 2);
        for _ in 0..5 {
            t.press(Keysym::Left, "a").rest();
        }
        assert!(t.here().starts_with("Money"));
        for beside in [false, true] {
            if beside {
                t.press(Keysym::backslash, "c").rest();
            }
            for w in [360.0, 420.0, 500.0, 640.0, 760.0, 900.0, 1200.0] {
                t.app.resize(w, 480.0, 1.0);
                for at in [None, Some((w / 4.0, 24.0)), Some((w * 0.75, 24.0))] {
                    if let Some((x, y)) = at {
                        t.app.point(x, y);
                    }
                    // What it says changes as it is drawn, and turns over.
                    t.wait(1.0).app.scene();
                    t.rest();
                    let scene = t.app.scene();
                    assert_eq!(
                        on_each_other(&scene, (w, 480.0)),
                        [],
                        "{keys}, two: {beside}, {w} wide, pointer at {at:?}"
                    );
                }
            }
        }
    }
}
