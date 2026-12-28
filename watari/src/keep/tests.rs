//! What a kept terminal has to show, for what programs send it.

use super::cells::*;
use super::screen::*;

fn screen(cols: usize, rows: usize) -> Screen {
    let mut s = Screen::new(cols, rows, Past::new(1 << 20));
    s.dots = (10, 20);
    s
}
fn with(cols: usize, rows: usize, text: &str) -> Screen {
    let mut s = screen(cols, rows);
    s.feed(text.as_bytes());
    s
}
fn text(s: &Screen) -> Vec<String> {
    s.grid()
        .rows
        .iter()
        .map(|r| {
            let mut t = String::new();
            r.cells
                .iter()
                .filter(|c| c.what & (SECOND | LEFT_FREE) == 0)
                .for_each(|c| if c.what == 0 { t.push(' ') } else { s.book.text(*c, &mut t) });
            t.trim_end().to_string()
        })
        .collect()
}
/// Where two of what is told differ, in a form one can read.
fn differ(a: &[u8], b: &[u8]) -> String {
    let at = a.iter().zip(b).position(|(a, b)| a != b).unwrap_or(a.len().min(b.len()));
    let from = a[..at].iter().rposition(|c| *c == 0x1b).unwrap_or(0).saturating_sub(40);
    let show =
        |b: &[u8]| String::from_utf8_lossy(&b[from.min(b.len())..(at + 60).min(b.len())]).escape_debug().to_string();
    format!("at {at}\n  was {}\n  is  {}", show(a), show(b))
}
/// What is before the screen as one reads it, wherever its lines were broken: every sign
/// with its style.
fn before(s: &Screen) -> Vec<String> {
    let mut all = vec![];
    let mut last: Option<About> = None;
    let mut t = screen(4096, 4);
    let end = |t: &mut Screen| {
        let mut line = String::new();
        for c in t.main.rows.iter().flat_map(|r| &r.cells).filter(|c| c.shows()) {
            t.book.text(*c, &mut line);
            let s = t.book.styles[c.style as usize];
            if s != Style::default() {
                line += &format!("<{:x},{:x},{:x}>", s.fg, s.bg, s.looks);
            }
        }
        *t = screen(4096, 4);
        // Free cells with a ground may have become spaces with one.
        while let Some(i) = line.rfind(' ').filter(|i| {
            line[i + 1..].is_empty() || line[i + 1..].starts_with('<') && line[i + 1..].matches('<').count() == 1
        }) {
            line.truncate(i);
        }
        line
    };
    for (bytes, about) in s.past.lines() {
        if last.replace(about).is_none_or(|l| !l.joins(&about)) {
            all.push(end(&mut t));
        }
        t.feed(bytes);
    }
    all.push(end(&mut t));
    all
}
/// Another terminal that is told of this one is as this one is.
fn told(s: &mut Screen) -> Result<Screen, String> {
    let told = s.again();
    let mut t = screen(s.cols, s.rows);
    t.feed(&told);
    alike(s, &mut t)?;
    Ok(t)
}
fn alike(s: &mut Screen, t: &mut Screen) -> Result<(), String> {
    // A free cell before others is told as a space: to the eye the same.
    for s in [&mut *s, &mut *t] {
        let Screen { main, alt, book, .. } = s;
        for c in main.rows.iter_mut().chain(&mut alt.rows).flat_map(|r| &mut r.cells).filter(|c| c.what == 32) {
            let bg = book.styles[c.style as usize].bg;
            *c = Cell { what: 0, style: book.style(Style { bg, ..Style::default() }) };
        }
    }
    if text(t) != text(s) {
        return Err(format!("shows {:?}\n and not {:?}", text(t), text(s)));
    }
    let (a, b) = (before(s), before(t));
    if a != b {
        let at = a.iter().zip(&b).position(|(a, b)| a != b).unwrap_or(a.len().min(b.len()));
        return Err(format!("line {at} before it is {:?}\n and not {:?}", b.get(at), a.get(at)));
    }
    // The rest to the letter, but without those lines.
    let count =
        (std::mem::replace(&mut s.past, Past::new(1 << 20)), std::mem::replace(&mut t.past, Past::new(1 << 20)));
    let (a, b) = (s.again(), t.again());
    (s.past, t.past) = count;
    if a == b { Ok(()) } else { Err(differ(&a, &b)) }
}
fn same(s: &mut Screen, why: &str) -> Screen {
    told(s).unwrap_or_else(|e| panic!("{why}: {e}"))
}

/// Numbers that look like chance and are the same every time.
struct Dice(u64);
impl Dice {
    fn n(&mut self, below: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % below.max(1)
    }
    fn of<'a>(&mut self, all: &[&'a str]) -> &'a str {
        all[self.n(all.len())]
    }
}
/// Something a program may send, sensible for the most part.
fn piece(d: &mut Dice, out: &mut Vec<u8>) {
    let (a, b) = (d.n(12), d.n(30));
    let s = match d.n(41) {
        0..=9 => "The quick brown fox jumps over it "[..1 + d.n(33)].to_string(),
        10 => d
            .of(&[
                "漢字かな",
                "é",
                "e\u{301}\u{327}",
                "👩\u{200d}🚀",
                "🇯🇵",
                "❤\u{fe0f}",
                "👍🏽",
                "한국",
                "नमस्ते",
                "⌚\u{fe0e}",
                "│─┌",
                "\u{200d}",
                "\u{301}",
            ])
            .to_string(),
        11..=14 => "\r\n".repeat(1 + d.n(3)),
        15 => d.of(&["\r", "\x08", "\t", "\x0b", "\x0e", "\x0f", "\x07"]).to_string(),
        16 | 17 => format!("\x1b[{a};{b}H"),
        18 => format!("\x1b[{}{}", d.n(5), d.of(&["A", "B", "C", "D", "E", "F", "G", "d", "I", "Z"])),
        19 => format!("{}{}", d.of(&["\x1b[", "\x1b[2", "\x1b[4"]), d.of(&["@", "P", "L", "M", "X", "S", "T"])),
        // Which character was the last is known only by one who has seen it written.
        39 if a < 4 => format!("x\x1b[{b}b"),
        20 => format!("\x1b[{}{}", d.n(4), d.of(&["J", "K"])),
        21..=24 => format!(
            "\x1b[{}m",
            d.of(&[
                "0",
                "1",
                "31",
                "42",
                "7",
                "4:3",
                "4",
                "58;5;3",
                "38;2;1;2;3",
                "48;2;200;100;50",
                "38:2::9:8:7",
                "49",
                "39",
                "24",
                "22",
                "97;101",
                "9;53;2;3",
                "48;5;17"
            ])
        ),
        25 => format!("\x1b[{};{}r", d.n(6), d.n(12)),
        26 => d
            .of(&["\x1b7", "\x1b8", "\x1b[s", "\x1b[u", "\x1bD", "\x1bE", "\x1bM", "\x1bH", "\x1b[g", "\x1b[3g"])
            .to_string(),
        27 => format!(
            "\x1b[?{}{}",
            d.of(&["1049", "1049", "47", "1047", "7", "6", "25", "2004", "1000;1006", "69", "1", "2026", "1048"]),
            d.of(&["h", "l"])
        ),
        28 => format!("\x1b[{}{}", d.of(&["4", "20"]), d.of(&["h", "l"])),
        29 => d.of(&["\x1b(0", "\x1b(B", "\x1b)0", "\x1bn"]).to_string(),
        30 => format!("\x1b[{}u", d.of(&[">1", ">5", "<", "<3", "=3;1", "=4;2", "=1;3"])),
        31 => d
            .of(&[
                "\x1b]2;a title\x07",
                "\x1b]7;file:///usr\x1b\\",
                "\x1b]4;3;#102030\x07",
                "\x1b]10;red;blue\x07",
                "\x1b]104\x07",
                "\x1b]112\x07",
                "\x1b]12;#fff\x07",
                "\x1b]9;4;1;30\x07",
                "\x1b]22;text\x07",
            ])
            .to_string(),
        32 => d.of(&["\x1b]8;;https://a.b/c\x07", "\x1b]8;id=1;https://d.e\x07", "\x1b]8;;\x07"]).to_string(),
        33 => d.of(&["\x1b[2 q", "\x1b[5 q", "\x1b[>4;2m", "\x1b[>4m", "\x1b=", "\x1b>"]).to_string(),
        34 => format!("\x1b[{};{}s", d.n(9), d.n(30)),
        35 => d
            .of(&[
                "\x1b]133;A\x07$ \x1b]133;B\x07ls\r\n\x1b]133;C\x07",
                "\x1b]133;D\x07",
                "\x1b]133;A;cl=line\x07~ \x1b]133;B\x07",
            ])
            .to_string(),
        36 => format!("\x1b_Ga=T,f=24,s={},v={},i={};AAAA\x1b\\", 1 + d.n(60), 1 + d.n(60), d.n(4)),
        37 => d
            .of(&[
                "\x1b_Ga=p,i=1,c=3,r=2\x1b\\",
                "\x1b_Ga=d,d=a\x1b\\",
                "\x1b_Ga=d,d=I,i=2\x1b\\",
                "\x1b_Ga=t,f=24,s=9,v=9,i=3,m=1;AAAA\x1b\\\x1b_Gm=0;BBBB\x1b\\",
                "\x1b_Ga=p,i=3,C=1\x1b\\",
            ])
            .to_string(),
        38 => d
            .of(&["\x1b[?6s", "\x1b[?6r", "\x1b#8", "\x1bc", "\x1b[c", "\x1b[6n", "\x1bP+q544e\x1b\\", "\x1b[?u"])
            .to_string(),
        _ => {
            // And what no program means to send.
            let n = 1 + d.n(6);
            (0..n).for_each(|_| out.push(d.n(256) as u8));
            return;
        }
    };
    out.extend_from_slice(s.as_bytes());
}

enum Step {
    Say(Vec<u8>),
    Size(usize, usize),
}
/// Does all of it, tells another terminal, and does the rest to both.
fn trial(cols: usize, rows: usize, first: &[Step], then: &[Step]) -> Result<(), String> {
    let mut s = screen(cols, rows);
    let take = |s: &mut Screen, step: &Step| match step {
        // In pieces, as it comes: an order may be cut anywhere, and so may a character.
        Step::Say(what) => what.chunks(7).for_each(|p| s.feed(p)),
        Step::Size(cols, rows) => s.resize(*cols, *rows),
    };
    first.iter().for_each(|p| take(&mut s, p));
    let mut t = told(&mut s)?;
    for p in then {
        take(&mut s, p);
        take(&mut t, p);
    }
    alike(&mut s, &mut t).map_err(|e| format!("afterwards {e}"))
}
/// All that was written, whatever its lines are.
fn written(s: &Screen) -> String {
    let mut all = String::new();
    let mut t = screen(4096, 1);
    for (bytes, _) in s.past.lines() {
        t.feed(b"\x1b[2K\r");
        t.feed(bytes);
        t.main.rows[0].cells.iter().filter(|c| c.shows()).for_each(|c| t.book.text(*c, &mut all));
    }
    s.main.rows.iter().flat_map(|r| &r.cells).filter(|c| c.shows()).for_each(|c| s.book.text(*c, &mut all));
    all.retain(|c| c != ' ');
    all
}
#[test]
fn nothing_is_lost_by_another_size() {
    for run in 0..3000u64 {
        let mut d = Dice(run.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
        let mut s = screen(2 + d.n(25), 2 + d.n(8));
        let mut all = vec![format!("{} by {}", s.cols, s.rows)];
        for _ in 0..d.n(20) {
            if d.n(3) == 0 {
                let was = written(&s);
                let (cols, rows) = (2 + d.n(25), 2 + d.n(8));
                all.push(format!("<{cols} by {rows}>"));
                s.resize(cols, rows);
                assert_eq!(written(&s), was, "{all:?}");
            } else {
                let what = d.of(&[
                    "The quick brown fox",
                    "漢字かな",
                    "\r\n",
                    "\r\n\r\n",
                    "\x1b[42m",
                    "\x1b[2A",
                    "\x1b[K",
                    "x",
                    "👩\u{200d}🚀",
                    "\x1b[3;3H",
                    "over it ",
                ]);
                all.push(what.escape_debug().to_string());
                s.feed(what.as_bytes());
            }
        }
    }
}

/// `KEEP_RUNS=1000000 cargo test --release -- keep::tests::any` for a long one.
#[test]
fn anything_at_all_is_told_again() {
    let of = |name: &str, otherwise: u64| std::env::var(name).ok().and_then(|r| r.parse().ok()).unwrap_or(otherwise);
    let (first, runs) = (of("KEEP_FROM", 0), of("KEEP_RUNS", 3000));
    for run in first..first + runs {
        let mut d = Dice(run.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
        let (cols, rows) = (2 + d.n(25), 2 + d.n(8));
        // The next terminal has its lines broken at its own width, and those far before the
        // screen are not laid out anew: so a new size only before.
        let steps = |d: &mut Dice, n: usize| -> Vec<Step> {
            (0..d.n(n))
                .map(|_| {
                    if n > 30 && d.n(40) == 0 {
                        Step::Size(2 + d.n(25), 2 + d.n(8))
                    } else {
                        let mut p = vec![];
                        piece(d, &mut p);
                        Step::Say(p)
                    }
                })
                .collect()
        };
        let (mut before, mut after) = (steps(&mut d, 60), steps(&mut d, 30));
        let Err(mut why) = trial(cols, rows, &before, &after) else { continue };
        // The fewest steps that still show it.
        for all in [true, false, true] {
            let mut i = 0;
            while i < if all { after.len() } else { before.len() } {
                let one = (if all { &mut after } else { &mut before }).remove(i);
                match trial(cols, rows, &before, &after) {
                    Err(e) => why = e,
                    Ok(()) => {
                        (if all { &mut after } else { &mut before }).insert(i, one);
                        i += 1;
                    }
                }
            }
        }
        let show = |all: &[Step]| {
            all.iter()
                .map(|p| match p {
                    Step::Say(w) => String::from_utf8_lossy(w).escape_debug().to_string(),
                    Step::Size(c, r) => format!("<{c} by {r}>"),
                })
                .collect::<Vec<_>>()
                .join(" | ")
        };
        panic!("run {run}, {cols} by {rows}: {}\nthen: {}\n{why}", show(&before), show(&after));
    }
}

#[test]
fn an_order_cut_in_the_middle_ends_in_the_next_window() {
    // Each beginning of it, and the rest told to a new terminal.
    let whole =
        "a\x1b[38;2;1;2;3mb\x1b]2;title\x1b\\c漢\x1b]8;;https://a.b\x07d\x1b(0q\x1b_Ga=T,f=24,s=9,v=9;AAAA\x1b\\e"
            .as_bytes();
    let mut all = screen(20, 3);
    all.feed(whole);
    for cut in 0..whole.len() {
        let mut s = screen(20, 3);
        s.feed(&whole[..cut]);
        let mut t = same(&mut s, &format!("cut at {cut}"));
        t.feed(&whole[cut..]);
        assert_eq!((text(&t), &t.title), (text(&all), &all.title), "cut at {cut}");
        assert_eq!(t.grid().pen, all.grid().pen, "cut at {cut}");
    }
}

#[test]
fn an_endless_order_is_followed_and_not_kept() {
    let mut s = with(20, 2, "before\x1b]52;c;");
    for _ in 0..9 {
        s.feed(&vec![b'A'; 1 << 20]);
    }
    assert!(s.begun().is_none());
    let mut t = same(&mut s, "a long one");
    assert!(s.strange(), "the new window has not seen it begin");
    s.feed(b"AAA\x07 after");
    assert!(!s.strange() && text(&s)[0] == "before after");
    t.feed(b" after");
    assert_eq!(text(&t), text(&s));
}

#[test]
fn what_was_switched_on_is_on_again() {
    let mut s = with(
        20,
        4,
        "\x1b[?2004h\x1b[?1000;1006h\x1b[?1004h\x1b[>5u\x1b[5 q\x1b]11;#101010\x07\x1b]2;here\x07\x1b[?25l\x1b[>4;2m",
    );
    let told = String::from_utf8(s.again()).unwrap();
    for part in [
        "\x1b[?2004h",
        "\x1b[?1000h",
        "\x1b[?1006h",
        "\x1b[?1004h",
        "\x1b[>5u",
        "\x1b[5 q",
        "\x1b]11;#101010\x1b\\",
        "\x1b]2;here\x1b\\",
        "\x1b[?25l",
        "\x1b[>4;2m",
    ] {
        assert!(told.contains(part), "{part:?} is not in {told:?}");
    }
    // And off again: the shell after a program that had them.
    s.feed(b"\x1b[?2004l\x1b[<u\x1b[?25h");
    let told = String::from_utf8(s.again()).unwrap();
    assert!(told.contains("\x1b[?2004l") && told.contains("\x1b[?25h") && !told.contains("\x1b[>5u"));
}

#[test]
fn a_program_with_the_whole_screen_and_the_shell_under_it() {
    let mut s = with(12, 4, "one\r\ntwo\r\n$ vi\x1b[?1049h\x1b[H\x1b[44m full \x1b[3;5Hx");
    let mut t = same(&mut s, "vi");
    assert_eq!(text(&t), [" full", "", "    x", ""]);
    t.feed(b"\x1b[?1049l!");
    assert_eq!(text(&t), ["one", "two", "$ vi!", ""], "the shell is as it was, and its cursor");
}

#[test]
fn lines_before_the_screen_come_too_and_stay_whole() {
    let mut s = screen(10, 3);
    for i in 0..40 {
        s.feed(format!("line {i} is longer\r\n").as_bytes());
    }
    let t = same(&mut s, "long lines");
    assert_eq!(t.past.len(), s.past.len());
    let told = String::from_utf8(s.again()).unwrap();
    // Not broken where the window was at its end: so it can be wider afterwards.
    assert!(told.contains("line 7 is longer\r\n"));
    let mut wide = t;
    wide.resize(30, 3);
    assert_eq!(text(&wide), ["line 38 is longer", "line 39 is longer", ""]);
    wide.resize(5, 3);
    assert_eq!(text(&wide), [" long", "er", ""]);
}

#[test]
fn the_lines_have_an_end() {
    let mut s = Screen::new(80, 24, Past::new(1 << 18));
    let line = format!("{}\r\n", "x".repeat(70));
    for _ in 0..40_000 {
        s.feed(line.as_bytes());
    }
    let kept: usize = s.past.lines().map(|l| l.0.len()).sum();
    assert!((1 << 17..(1 << 18) + (1 << 17)).contains(&kept), "{kept}");
    assert!(s.again().len() < 1 << 19);
}

#[test]
fn colours_without_end_do_not_fill_the_memory() {
    let mut s = screen(80, 24);
    for i in 0..200_000u32 {
        s.feed(format!("\x1b[38;2;{};{};{}m█e\u{301}", i & 255, i >> 8 & 255, i >> 16).as_bytes());
    }
    assert!(s.book.styles.len() + s.book.clusters.len() < 20_000);
    same(&mut s, "many colours");
}

/// What yazi does with a picture: each cell has a colour of its own, and then the window gets another size.
#[test]
fn a_size_that_comes_while_the_colours_are_full_loses_none() {
    let mut s = with(60, 20, "\x1b[31mred on the shell's screen\r\n\x1b[32mgreen\x1b[?1049h");
    let mut n = 0u32;
    while !s.book.is_full() {
        s.feed(format!("\x1b[{};{}H\x1b[38;2;{};{};200m#", n / 60 % 20 + 1, n % 60 + 1, n & 255, n >> 8).as_bytes());
        n += 1;
    }
    s.resize(40, 20);
    same(&mut s, "narrower with the colours full");
    s.resize(70, 12);
    s.feed(b"x");
    same(&mut s, "and wider");
}

#[test]
fn a_question_waits_for_the_next_window() {
    let mut s = with(20, 2, "\x1b[c");
    assert!(s.asked.is_none(), "this window answers itself");
    s.asked = Some(vec![]);
    s.feed(b"\x1b[6nabc\x1b[?u\x1bP+q544e\x1b\\\x1b[31m\x1b]11;?\x07");
    assert_eq!(s.asked.as_deref(), Some(&b"\x1b[6n\x1b[?u\x1bP+q544e\x1b\\\x1b]11;?\x1b\\"[..]));
}

#[test]
fn a_picture_stands_where_it_stood() {
    let mut s = with(20, 6, "ab\x1b_Ga=T,f=24,s=30,v=40,i=7;QUJD\x1b\\x\r\nafter");
    // 30 by 40 dots are three cells by two here, and the text goes on beside the last row.
    assert_eq!(text(&s)[..3], ["ab", "     x", "after"]);
    let told = String::from_utf8(s.again()).unwrap();
    assert!(told.contains("\x1b_Ga=t,q=2,i=7,f=24,s=30,v=40,m=0;QUJD\x1b\\"), "{told:?}");
    assert!(told.contains("\x1b[2C\x1b_Ga=p,q=2,C=1,i=7\x1b\\\rab"), "{told:?}");
    same(&mut s, "a picture");
    s.feed(b"\x1b_Ga=d,d=I,i=7\x1b\\");
    assert!(!String::from_utf8(s.again()).unwrap().contains("QUJD"));
}

#[test]
fn a_picture_that_says_it_is_endless_is_not() {
    use super::pictures::cells_of;
    // One dot wide and a million high, across so many cells; and lying down.
    for (words, dots) in [
        ("s=1,v=1048576,c=4096", (10, 20)),
        ("s=1048576,v=1,r=4096", (10, 20)),
        ("s=4000000000,v=4000000000", (0, 0)),
        ("c=99999,r=99999", (10, 20)),
    ] {
        let (wide, high) = cells_of(words, dots);
        assert!(wide <= 4096 && high <= 4096, "{words}: {wide} by {high}");
    }
    assert_eq!(cells_of("s=30,v=40", (10, 20)), (3, 2));
}

#[test]
fn show_me() {
    let Ok(what) = std::env::var("KEEP_SHOW") else { return };
    let mut s = screen(18, 3);
    let (what, then) = what.split_once(" => ").unwrap_or((&what, ""));
    for part in what.split(" | ") {
        if let Some((c, r)) = part.strip_prefix('<').and_then(|p| p.trim_end_matches('>').split_once(" by ")) {
            s.resize(c.parse().unwrap(), r.parse().unwrap())
        } else {
            s.feed(part.as_bytes())
        }
    }
    let a = s.again();
    println!("{:?}\n{:?}\n{:?}", String::from_utf8_lossy(&a), before(&s), text(&s));
    let mut t = screen(s.cols, s.rows);
    t.feed(&a);
    println!("{:?}\n{:?}\n{:?}", String::from_utf8_lossy(&t.again()), before(&t), text(&t));
    for part in then.split(" | ").filter(|p| !p.is_empty()) {
        for s in [&mut s, &mut t] {
            s.feed(part.as_bytes());
            println!("{:?} {:?} {:?}", part, before(s), text(s));
        }
    }
}

/// `cargo test --release -- --ignored how_fast --nocapture`
#[test]
#[ignore]
fn how_fast() {
    let plain: Vec<u8> = (0..1_300_000)
        .flat_map(|i| {
            format!("{i:07} the quick brown fox jumps over the lazy dog, and then some more of it\n").into_bytes()
        })
        .collect();
    let plain = [&plain[..], b""]
        .concat()
        .iter()
        .flat_map(|c| if *c == b'\n' { vec![b'\r', b'\n'] } else { vec![*c] })
        .collect::<Vec<u8>>();
    let mut full = vec![];
    for i in 0..6000 {
        full.extend_from_slice(b"\x1b[H");
        for y in 0..50 {
            full.extend_from_slice(format!("\x1b[{};1H\x1b[38;5;{}mlet \x1b[1;34mname{i}\x1b[0m = \x1b[38;2;200;{y};10m\"some text here\"\x1b[0m; │ 漢字\x1b[K", y + 1, y + 20).as_bytes());
        }
    }
    for (what, all) in [("plain lines", plain), ("a full screen in colour", full)] {
        let mut s = Screen::new(200, 50, Past::new(4 << 20));
        let t = std::time::Instant::now();
        all.chunks(4096).for_each(|c| s.feed(c));
        println!("{what}: {:.0} MB/s", all.len() as f64 / 1e6 / t.elapsed().as_secs_f64());
        let t = std::time::Instant::now();
        let n = s.again().len();
        println!("  told again in {:.1} ms, {n} bytes", t.elapsed().as_secs_f64() * 1e3);
    }
}

#[test]
fn a_mistake_costs_the_picture_and_nothing_else() {
    let f = super::follower::Follower::new(screen(10, 2));
    f.feed(b"one");
    assert_eq!(f.now(|s| text(s)[0].clone()).as_deref(), Some("one"));
    f.fall();
    assert!(f.now(|_| ()).is_none());
    // Nobody waits for it, however much comes.
    (0..200).for_each(|_| {
        f.feed(&[b'x'; 1 << 16]);
    });
}

#[test]
fn only_who_asks_for_a_shell_gets_one_that_was_left() {
    let (yes, no): ([&[&str]; 4], [&[&str]; 3]) = (
        [&[], &["fish"], &["/usr/bin/zsh"], &["bash", "--posix"]],
        [&["htop"], &["fish", "-c", "make"], &["bash", "build.sh"]],
    );
    for yes in yes {
        assert!(super::asks_for_a_shell(yes), "{yes:?}");
    }
    for no in no {
        assert!(!super::asks_for_a_shell(no), "{no:?}");
    }
}
