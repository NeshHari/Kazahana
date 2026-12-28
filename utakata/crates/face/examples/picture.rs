//! Pictures of the window without a desktop, to look at while working on it.
//!   picture FOLDER THEMES-FOLDER WIDTHxHEIGHT[@SCALE] THEME... -- WHAT...
//! A WHAT is the name of a scene below. After strip=N,EVERY,X,Y,W,H,COLUMNS whatever follows is shown moving:
//! N frames of that part of the window side by side, EVERY sixtieths of a second apart.
use smithay_client_toolkit::seat::keyboard::Keysym;
use std::{fs, io::Write, path::Path, sync::mpsc::channel};
use utakata_face::{Choice, Setting, Taste, app::App, keys::Key, look::Look, paint::Pixels};
use utakata_keep::Keep;

#[path = "../tests/page/mod.rs"]
mod page;

const NOW: u64 = 1_798_000_000_000;

fn crc(data: &[u8]) -> u32 {
    !data.iter().fold(!0u32, |mut c, b| {
        c ^= *b as u32;
        for _ in 0..8 {
            c = if c & 1 == 1 { c >> 1 ^ 0xedb88320 } else { c >> 1 };
        }
        c
    })
}
/// An uncompressed PNG.
fn png(file: &Path, w: usize, h: usize, px: &[u32]) -> std::io::Result<()> {
    let mut raw = Vec::with_capacity(h * (w * 3 + 1));
    for row in px.chunks(w) {
        raw.push(0);
        for p in row {
            raw.extend([(p >> 16) as u8, (p >> 8) as u8, *p as u8]);
        }
    }
    let mut z = vec![0x78, 1];
    let n = raw.chunks(65535).count();
    for (i, c) in raw.chunks(65535).enumerate() {
        z.push((i + 1 == n) as u8);
        z.extend((c.len() as u16).to_le_bytes());
        z.extend((!(c.len() as u16)).to_le_bytes());
        z.extend(c);
    }
    let (a, b) = raw.iter().fold((1u32, 0u32), |(a, b), v| {
        let a = (a + *v as u32) % 65521;
        (a, (b + a) % 65521)
    });
    z.extend((b << 16 | a).to_be_bytes());
    let mut f = fs::File::create(file)?;
    f.write_all(b"\x89PNG\r\n\x1a\n")?;
    let mut head = vec![];
    head.extend((w as u32).to_be_bytes());
    head.extend((h as u32).to_be_bytes());
    head.extend([8, 2, 0, 0, 0]);
    for (kind, data) in [(b"IHDR", head), (b"IDAT", z), (b"IEND", vec![])] {
        let mut all = kind.to_vec();
        all.extend(data);
        f.write_all(&((all.len() - 4) as u32).to_be_bytes())?;
        f.write_all(&all)?;
        f.write_all(&crc(&all).to_be_bytes())?;
    }
    Ok(())
}

const NOTES: [&str; 5] = [
    "Kanazawa in spring\nTwo nights by the river, then the coast. The garden opens at seven and is empty until nine; go **before breakfast**, bring the small camera.\n\n3 nights at 95 EUR = \ntrain 2 x 14,120 JPY in EUR = \n\n- [x] Book the train\n- [x] Ask about the room with the view\n- [ ] Write to Ana about the 14th\n  - [ ] and about the dog\n- [ ] Umbrella\n\n## Eat\n- the place under the bridge, no sign\n- [market hall](https://example.org/markets/omicho) until five\n\nhttps://example.org/a/long/way/to/the/page/about-gardens?ref=1\n",
    "sum\nrent: 900 EUR\nelectricity 84.50 EUR\nwater 31 EUR\ninternet 39.99 EUR\n",
    "code rust\nfn main() {\n    let name = \"utakata\"; // a bubble\n    println!(\"{name}: {}\", 3 * 14);\n}\n",
    "Reading group\nChapters four to six. Nobody say what happens at the lighthouse.\n",
    "שלום עולם and مرحبا بالعالم\nMixed: עברית inside English, 日本語も, emoji 👩‍👩‍👧 🇯🇵 ✨ and e\u{301}.\n",
];

const MORE: [&str; 9] = [
    "Paint for the hall\nWarm white, eggshell. Two coats.\n14 m² / 6 = \n\nAsk whether they mix **RAL 9001**.\n",
    "list: Market\n- [x] lemons\n- [x] parsley\n- [ ] flour, the fine one\n- [ ] butter\n- [ ] candles\n",
    "timer\n4 tea\n25/5 x4 writing\nuntil 17:30 train\n",
    "The heron came back this morning. It stood on the wall for twenty minutes and looked at nothing in particular.\n",
    "Names for the boat\n- Lark\n- Small Hours\n- Second Wind\n- Pim\n",
    "code fish\nfor f in *.png\n    magick $f -resize 50% small/$f\nend\n",
    "Bread, second try\n500 g flour\n350 g water\n10 g salt\n\nLonger in the cold this time, eighteen hours.\n",
    "Call the dentist before Friday\n",
    "What Ines said\nThat the best part of a walk is the part where you have stopped talking and have not yet noticed.\n",
];

/// Notes that lead to each other.
const LINKED: [&str; 3] = [
    "Boat club\nEverybody brings something to read. After [[Reading group]] on Thursday we go to the harbour, and whoever has a key opens up.\n\n- [ ] Ask Ines about [[Names for the boat]]\n- [ ] The rope from [[What the boat costs]]\n- [ ] A plan for [[Winter on the water]]\n",
    "Thursday\nLunch with Ana, then Reading group at seven.\n",
    "Harbour keys\nSee [[Boat club]] for who has one.\n#boat\n",
];

const TABLE: &str = "What the boat costs\n> Two things floating loose in the sea.\n\n| what | price | how many | sum = price * how many |\n|---|---|---|---|\n| rope | 2.50 EUR | 40 | |\n| paint | 31 EUR | 3 | |\n| a lamp | 18 EUR | 1 | |\n| Total | | | |\n\n---\nmast: 3.2 m\nmast in ft =\nmast * 4 =\n1 200 USD in EUR = \n19% of 240 = \ndays until 1 March =\nTell [[Reading group]] about `make sail`, ~~not~~ *soon*.\n";

const LIVE: &str = "math\nThe new flat\nrent: 900 EUR\npower: 65 EUR\nrent + power\nrent * 12 in GBP\nrent + power in USD\n3 nights at 95 EUR\ndays until 24 Jan\ndeposit: rent * 3\n\n| what | price | how many | sum = price * how many |\n|---|---|---|---|\n| lamp | 18 EUR | 4 | |\n| paint | 31 EUR | 3 | |\n| Total | | | |\n";
const LISTS: &str = "What to bring\n7. The blue rope from the shed, the long one, and somebody who can tell which end of it goes where\n8. Bread\n9. A pan that may get black, because the fire on the beach is never as small as one has planned it to be\n10. Two lamps, and the charger that belongs to them and not the one that only looks as if it did\n    1. a nested one that is long enough to go on in a second row, and then in a third one if it is narrow\n    2. short\n100. A hundredth thing, only to see where its point stands when the line is too long for one row\n- a bullet that is as long as the others, so that it needs a second row as well and shows where that begins\n  - and a nested bullet that is as long as the others, so that it needs a second row as well\n    - [ ] and a nested box that is as long as the others, so that it needs a second row as well\n- [x] a box that is as long as the others, so that it needs a second row as well and shows where that begins\n\nThe end.\n";
/// As a browser copies it.
const WEB: &str = "<h2>Shio koji</h2><p>Salt, rice koji and water, left for <b>a week</b>. From <a href='https://example.org/kitchen/koji'>the kitchen notes</a>.</p><ul><li>200 g rice koji<ul><li>dried is fine</li></ul></li><li>60 g salt</li></ul><table><tr><th>day</th><th>stir</th><th>smell</th></tr><tr><td>1</td><td>twice</td><td>rice</td></tr><tr><td>4</td><td>once</td><td>sweet</td></tr></table>";

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (out, themes) = (Path::new(&args[0]), Path::new(&args[1]));
    let (size, scale) = args[2].split_once('@').unwrap_or((&args[2], "1"));
    let (w, h) = size.split_once('x').ok_or_else(|| std::io::Error::other("WIDTHxHEIGHT"))?;
    let (w, h, scale): (f32, f32, f32) = (w.parse().unwrap(), h.parse().unwrap(), scale.parse().unwrap());
    let cut = args.iter().position(|a| a == "--").unwrap_or(args.len());
    fs::create_dir_all(out)?;
    // Only writes the notes, for a real window to show.
    if args.last().is_some_and(|a| a == "notes") {
        let mut keep = Keep::open(out)?;
        let now =
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(NOW, |d| d.as_millis() as u64);
        let all = [&TABLE].into_iter().chain(&NOTES).chain(&MORE);
        for (i, n) in all.enumerate().collect::<Vec<_>>().into_iter().rev() {
            let id = keep.make(n, now - 3_000_000 * (1 + i as u64))?;
            if i < 3 {
                keep.slot(&id, Some(i as u8 + 1))?;
            }
        }
        return keep.settle();
    }
    for theme in &args[3..cut] {
        let look = Look::of(&fs::read_to_string(themes.join(format!("{theme}.json")))?, None)
            .map_err(std::io::Error::other)?;
        for what in &args[(cut + 1).min(args.len())..] {
            let folder = std::env::temp_dir().join(format!("utakata-picture-{}", std::process::id()));
            let _ = fs::remove_dir_all(&folder);
            fs::create_dir_all(&folder)?;
            let mut keep = Keep::open(&folder)?;
            if !what.starts_with("first") {
                for (i, n) in NOTES.iter().enumerate().rev() {
                    let id = keep.make(n, NOW - 3_600_000 * (1 + 20 * i as u64))?;
                    if i < 3 {
                        keep.slot(&id, Some(i as u8 + 1))?;
                    }
                }
            }
            if what.starts_with("many") {
                for (i, n) in MORE.iter().enumerate() {
                    keep.make(n, NOW - 1_000_000 * i as u64)?;
                }
            }
            if what.starts_with("lists") {
                keep.make(LISTS, NOW)?;
            }
            if what.starts_with("live") {
                keep.make(LIVE, NOW)?;
            }
            if what.starts_with("linked") {
                keep.make(TABLE, NOW - 9_000_000)?;
                for n in LINKED.iter().rev() {
                    keep.make(n, NOW - 700_000_000)?;
                }
            }
            if what.starts_with("table") {
                keep.make(TABLE, NOW)?;
            }
            if what.starts_with("photo") {
                // A gradient with a sun.
                let mut px = vec![0u32; 900 * 420];
                for (i, p) in px.iter_mut().enumerate() {
                    let (x, y) = ((i % 900) as i32, (i / 900) as i32);
                    *p = if (x - 640).pow(2) + (y - 170).pow(2) < 4900 {
                        0xf4c98a
                    } else if y > 300 + ((x as f32 / 70.0).sin() * 14.0) as i32 {
                        0x27506b
                    } else {
                        0x9a5a6a + (y as u32 / 5) * 0x010201
                    };
                }
                let file = folder.join("shot.png");
                png(&file, 900, 420, &px)?;
                let name = keep.put_file("evening.png", &fs::read(&file)?)?;
                fs::remove_file(&file)?;
                keep.make(&format!("Evening on the lake\nBefore the wind came.\n\n![]({name})\n\nNext time bring the *long* lens.\n"), NOW)?;
            }
            if what.starts_with("empty") {
                keep.make("", NOW)?;
            }
            if what.starts_with("roll") {
                keep.make("Trip\nnights: 3\n\nnights * 95 EUR =\nnights * 412.50 EUR =\nnights * 7 km =\n", NOW)?;
            }
            let (to, _from) = channel();
            let mut app = App::new(
                keep,
                Taste {
                    offset: 3600,
                    rates: [("USD", 1.25), ("JPY", 160.0), ("GBP", 0.8)].map(|(k, v)| (k.to_string(), v)).into(),
                    commands: vec![
                        ("sort".into(), "Sort the lines".into()),
                        ("wrap".into(), "Break long lines".into()),
                    ],
                    keys: if what.contains("vim") { "vim".into() } else { String::new() },
                    settings: page::settings(),
                    taught: (what.starts_with("first") || what.contains("wait") || what.contains("web")).then(Vec::new),
                    ..Taste::default()
                },
                look.clone(),
                to,
                NOW,
            )?;
            app.resize(w, h, scale);
            app.time(1.0, NOW);
            app.shown();
            let key = |sym, ctrl, alt| Key { sym, ctrl, alt, ..Key::default() };
            let (mut part, mut strip, mut at) = (1.0, None::<Vec<usize>>, (0.0f32, 0.0f32));
            for word in what.split('+') {
                match word {
                    "older" => app.key(&key(Keysym::Right, false, true)),
                    "all" => app.key(&key(Keysym::a, true, false)),
                    "grid" => app.key(&key(Keysym::o, true, false)),
                    "palette" => app.key(&key(Keysym::slash, true, false)),
                    "find" => app.key(&key(Keysym::f, true, false)),
                    "replace" => app.key(&key(Keysym::h, true, false)),
                    "beside" => app.key(&key(Keysym::backslash, true, false)),
                    "past" => app.key(&key(Keysym::t, true, false)),
                    "clock" => app.key(&Key { shift: true, ..key(Keysym::S, true, false) }),
                    "chosen" => {
                        for _ in 0..2 {
                            app.key(&Key { shift: true, ..key(Keysym::Right, false, false) });
                        }
                    }
                    "links" => app.key(&Key { shift: true, ..key(Keysym::L, true, false) }),
                    "search" => app.key(&key(Keysym::k, true, false)),
                    "down" => app.key(&key(Keysym::Down, false, false)),
                    "up" => app.key(&key(Keysym::Up, false, false)),
                    "left" => app.key(&key(Keysym::Left, false, false)),
                    "right" => app.key(&key(Keysym::Right, false, false)),
                    "settings" => app.key(&key(Keysym::comma, true, false)),
                    "enter" => app.key(&key(Keysym::Return, false, false)),
                    "home" => app.key(&key(Keysym::Home, true, false)),
                    "esc" => app.key(&key(Keysym::Escape, false, false)),
                    "set" => app.key(&key(Keysym::Return, true, true)),
                    "raise" => app.key(&key(Keysym::Up, true, true)),
                    "press" => app.press(at.0, at.1, false, false, false),
                    "release" => app.release(),
                    // The pointer goes there: "to210x120".
                    w if w.starts_with("to") => {
                        let p = w[2..].split_once('x').unwrap();
                        at = (p.0.parse().unwrap(), p.1.parse().unwrap());
                        app.scene();
                        app.point(at.0, at.1);
                    }
                    // The pointer rests there.
                    w if w.starts_with('@') => {
                        let (x, y) = w[1..].split_once(',').unwrap();
                        app.scene();
                        app.point(x.parse().unwrap(), y.parse().unwrap());
                        app.time(2.0, NOW);
                        app.wake();
                    }
                    "tab" => app.key(&key(Keysym::Tab, false, false)),
                    // An item on its way: taken by its bullet, and not let go.
                    "carry" => {
                        let x = if w < 400.0 { 38.0 } else { ((w - 700.0) / 2.0).max(40.0) + 12.0 };
                        app.scene();
                        app.point(x, 100.0);
                        app.press(x, 100.0, false, false, false);
                        app.point(x + 8.0, 120.0);
                        app.point(x + 28.0, 186.0);
                    }
                    "web" => app.paste_web(&utakata_ink::from_web(WEB).unwrap_or_default(), ""),
                    // The hand rests until a hint comes.
                    "wait" => {
                        app.time(2.8, NOW);
                        app.wake();
                    }
                    "throw" => app.key(&key(Keysym::w, true, false)),
                    "back" => app.key(&Key { shift: true, ..key(Keysym::T, true, false) }),
                    "tick" => app.key(&key(Keysym::Return, true, false)),
                    "erase" => app.key(&key(Keysym::BackSpace, false, false)),
                    "delete" => app.key(&key(Keysym::Delete, false, false)),
                    w if w.starts_with("strip=") => {
                        strip = Some(w[6..].split(',').filter_map(|n| n.parse().ok()).collect());
                        part = 0.0;
                    }
                    // The steps after it are drawn that many seconds into their movement.
                    w if w.starts_with("at") => part = w[2..].parse().unwrap(),
                    w if w.starts_with('=') => {
                        for c in w[1..].chars() {
                            app.key(&Key { text: Some(c.into()), sym: Keysym::from_char(c), ..Key::default() });
                        }
                    }
                    _ => {}
                }
                if part == 1.0 {
                    rest(&mut app);
                }
            }
            if let Some(n) = &strip {
                let [count, every, x, y, w1, h1, columns] = n[..] else {
                    return Err(std::io::Error::other("strip=N,EVERY,X,Y,W,H,COLUMNS"));
                };
                let at = |v: usize| (v as f32 * scale) as usize;
                let (x, y, fw, fh, wide, high) =
                    (at(x), at(y), at(w1), at(h1), (w * scale).round() as usize, (h * scale).round() as usize);
                let (tw, th) = (columns * (fw + 4), count.div_ceil(columns) * (fh + 4));
                let (mut all, mut one) = (vec![0x808080u32; tw * th], vec![0u32; wide * high]);
                for f in 0..count {
                    app.scene().paint(
                        &mut one,
                        wide as i32,
                        high as i32,
                        &[Pixels { x0: 0, y0: 0, x1: wide as i32, y1: high as i32 }],
                        app.tones(),
                    );
                    let (left, top, n) = (f % columns * (fw + 4), f / columns * (fh + 4), fw.min(wide - x));
                    for r in 0..fh.min(high - y) {
                        let (from, to) = ((y + r) * wide + x, (top + r) * tw + left);
                        all[to..to + n].copy_from_slice(&one[from..from + n]);
                    }
                    for _ in 0..every {
                        app.tick(1.0 / 60.0);
                        app.scene();
                    }
                }
                png(&out.join(format!("{theme}-{}.png", what.replace(['+', '=', ' ', ',', '.'], "-"))), tw, th, &all)?;
                // First: with its folder gone it would put its notes elsewhere, and the next scene would find them.
                drop(app);
                fs::remove_dir_all(&folder)?;
                continue;
            }
            if part < 1.0 {
                for _ in 0..(part * 120.0) as usize {
                    app.scene();
                    app.tick(1.0 / 120.0);
                }
            }
            app.time(3.0, NOW);
            app.wake();
            let (pw, ph) = ((w * scale).round() as i32, (h * scale).round() as i32);
            let mut px = vec![0u32; (pw * ph) as usize];
            app.scene();
            app.scene().paint(&mut px, pw, ph, &[Pixels { x0: 0, y0: 0, x1: pw, y1: ph }], app.tones());
            png(
                &out.join(format!("{theme}-{}.png", what.replace(['+', '=', ' '], "-"))),
                pw as usize,
                ph as usize,
                &px,
            )?;
            // Closed first, or it would keep the notes of a folder that is gone.
            drop(app);
            fs::remove_dir_all(&folder)?;
        }
    }
    Ok(())
}
fn rest(app: &mut App) {
    app.scene();
    for _ in 0..200 {
        if !app.moving() {
            break;
        }
        app.scene();
        app.tick(1.0 / 60.0);
    }
}
