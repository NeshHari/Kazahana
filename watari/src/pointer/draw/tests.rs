//! What the drawn pointers have to be: seen on every ground, and pointing where they should.

use super::*;
use std::collections::HashSet;
use std::path::PathBuf;

const DARK: Colours = Colours {
    ink: [0x11, 0x11, 0x1b],
    rim: [0xee, 0xf0, 0xff],
    accent: [0xcb, 0xa6, 0xf7],
    companion: [0x89, 0xb4, 0xfa],
    light: false,
};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("watari-pointer-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}
fn word(f: &[u8], at: usize) -> usize {
    u32::from_le_bytes(f[at..at + 4].try_into().unwrap()) as usize
}

#[test]
fn every_file_is_whole_and_points_at_what_one_sees() {
    for (style, _) in STYLES {
        let dir = folder(style);
        make(style, &DARK, &dir).unwrap();
        for (shape, name, also) in SHAPES {
            let f = fs::read(dir.join("cursors").join(name)).unwrap();
            assert_eq!((&f[..4], word(&f, 4), word(&f, 8)), (&b"Xcur"[..], 16, 0x1_0000));
            let mut sizes = HashSet::new();
            let mut end = 16 + 12 * word(&f, 12);
            for i in 0..word(&f, 12) {
                let (kind, size, at) = (word(&f, 16 + 12 * i), word(&f, 20 + 12 * i), word(&f, 24 + 12 * i));
                assert_eq!((kind, at), (0xfffd_0002, end), "{style} {name}");
                assert_eq!((word(&f, at), word(&f, at + 4), word(&f, at + 8), word(&f, at + 12)), (36, kind, size, 1));
                let (w, h, x, y) = (word(&f, at + 16), word(&f, at + 20), word(&f, at + 24), word(&f, at + 28));
                assert!(x < w && y < h && w % (size / 24) == 0 && h % (size / 24) == 0, "{style} {name} at {size}");
                let dots = &f[at + 36..at + 36 + 4 * w * h];
                assert!(
                    dots.chunks(4).all(|d| d[..3].iter().all(|c| *c <= d[3])),
                    "{style} {name} at {size}: colours are multiplied"
                );
                // The ring of waiting has nothing in its middle; all others have.
                if *shape != Shape::Wait {
                    // The middle of a glass one is clear, but its tip is not.
                    let least = if style == "glass" && *shape != Shape::Default { 40 } else { 127 };
                    assert!(dots[4 * (y * w + x) + 3] > least, "{style} {name} at {size}: it points beside itself");
                }
                sizes.insert(size);
                end = at + 36 + 4 * w * h;
            }
            assert_eq!(f.len(), end);
            assert_eq!(sizes.len(), super::sizes(*shape).count());
            for other in also.split_whitespace() {
                assert_eq!(fs::read_link(dir.join("cursors").join(other)).unwrap(), Path::new(name));
            }
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
#[test]
fn no_name_is_given_twice() {
    let mut all = HashSet::new();
    for (_, name, also) in SHAPES {
        for n in std::iter::once(*name).chain(also.split_whitespace()) {
            assert!(all.insert(n), "{n}");
        }
    }
}
#[test]
fn an_unknown_style_is_refused() {
    assert!(make("none", &DARK, &folder("none")).is_err());
}

/// A shadow fades out. If it stops at once, the shape was measured less far than its shadow
/// reaches, and a box around it shows.
#[test]
fn nothing_has_a_box_about_it() {
    let (ink, (size, side, _)) = (Ink::from(&DARK), SIZES[SIZES.len() - 1]);
    let mut bad = vec![];
    for (id, _) in STYLES {
        for (shape, name, _) in SHAPES {
            let mut pen = Pen::new(size, side);
            style(id).still(*shape, &mut pen, &ink);
            style(id).draw(*shape, &mut pen, &ink, 0.3);
            let dots = pen.done();
            let dot = |x: usize, y: usize| dots[y * side + x];
            let ends = |x: usize, y: usize| {
                [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)].iter().any(|&(a, b)| dot(a, b) >> 24 == 0)
            };
            // Black pixels are shadow.
            let shadow = (1..side - 1)
                .flat_map(|y| (1..side - 1).map(move |x| (x, y)))
                .filter(|&(x, y)| dot(x, y) & 0xff_ffff == 0 && ends(x, y));
            let most = shadow.map(|(x, y)| dot(x, y) >> 24).max().unwrap_or(0);
            // The thin rings fade within a unit, in steps of at most 9.
            if most > 10 {
                bad.push(format!("{id} {name}: {most}"));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}
#[test]
fn a_theme_is_small() {
    for (style, _) in STYLES {
        let dir = folder(&format!("small-{style}"));
        make(style, &DARK, &dir).unwrap();
        let sum: u64 =
            SHAPES.iter().map(|(_, name, _)| fs::metadata(dir.join("cursors").join(name)).unwrap().len()).sum();
        assert!(sum < 5_600_000, "{style}: {sum}");
        fs::remove_dir_all(dir).unwrap();
    }
}
#[test]
fn waiting_moves_only_when_it_is_finished() {
    let dir = folder("two");
    let count = |name: &str| word(&fs::read(dir.join("cursors").join(name)).unwrap(), 12);
    begin("drop", &DARK, &dir).unwrap();
    assert!(dir.join("index.theme").is_file());
    assert_eq!((count("watch"), count("progress"), count("default")), (SIZES.len(), SIZES.len(), SIZES.len()));
    finish("drop", &DARK, &dir).unwrap();
    assert!(count("wait") > SIZES.len() && count("progress") > SIZES.len());
    assert_eq!(
        fs::read_dir(dir.join("cursors"))
            .unwrap()
            .filter(|f| f.as_ref().unwrap().file_name().to_string_lossy().starts_with('.'))
            .count(),
        0
    );
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn one_with_an_empty_file_is_not_whole() {
    let dir = folder("whole");
    assert!(!whole(&dir));
    begin("arrow", &DARK, &dir).unwrap();
    assert!(whole(&dir));
    fs::write(dir.join("cursors/text"), "").unwrap();
    assert!(!whole(&dir));
    fs::remove_dir_all(dir).unwrap();
}
#[test]
#[ignore = "a measurement: cargo test --release how_long -- --ignored --nocapture"]
fn how_long_it_takes() {
    for (style, _) in STYLES {
        let dir = folder(&format!("time-{style}"));
        let mut all: Vec<_> = (0..15)
            .map(|_| {
                let from = std::time::Instant::now();
                begin(style, &DARK, &dir).unwrap();
                let first = from.elapsed();
                finish(style, &DARK, &dir).unwrap();
                (from.elapsed(), first)
            })
            .collect();
        all.sort();
        println!(
            "{style}: {:?} in all, {:?} of it for the still ones (the middle one of 15; the slowest {:?})",
            all[7].0, all[7].1, all[14].0
        );
        println!(
            "  {} bytes",
            SHAPES.iter().map(|(_, name, _)| fs::metadata(dir.join("cursors").join(name)).unwrap().len()).sum::<u64>()
        );
        fs::remove_dir_all(dir).unwrap();
    }
}
