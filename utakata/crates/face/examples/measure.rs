//! Times the drawing without a desktop: `measure THEME.json [LINES]`. Each number is one
//! whole frame: laid out, compared with the last one, and painted.
use smithay_client_toolkit::seat::keyboard::Keysym;
use std::{fs, sync::mpsc::channel};
use utakata_face::{
    Choice, Setting, Taste,
    app::App,
    keys::Key,
    look::Look,
    paint::{Pixels, Scene, add},
};
use utakata_keep::Keep;

#[path = "../tests/page/mod.rs"]
mod page;

#[path = "spent/mod.rs"]
mod spent;
use spent::Spent;

const NOW: u64 = 1_798_000_000_000;

/// Two buffers used in turn, as with the compositor.
struct Screen {
    w: i32,
    h: i32,
    px: [Vec<u32>; 2],
    old: [Vec<Pixels>; 2],
    last: Scene,
    turn: usize,
}
impl Screen {
    fn new(w: f32, h: f32, scale: f32) -> Screen {
        let (w, h) = ((w * scale) as i32, (h * scale) as i32);
        let all = vec![Pixels { x0: 0, y0: 0, x1: w, y1: h }];
        Screen {
            w,
            h,
            px: [vec![0; (w * h) as usize], vec![0; (w * h) as usize]],
            old: [all.clone(), all],
            last: Scene::default(),
            turn: 0,
        }
    }
    /// Milliseconds from `began` until it is painted.
    fn show(&mut self, app: &mut App, began: Spent) -> f64 {
        let scene = app.scene();
        for a in scene.changed(&self.last) {
            for o in &mut self.old {
                add(o, a);
            }
        }
        self.turn ^= 1;
        scene.paint(&mut self.px[self.turn], self.w, self.h, &self.old[self.turn], app.tones());
        self.old[self.turn].clear();
        self.last = scene;
        began.since()
    }
    fn rest(&mut self, app: &mut App) -> Vec<f64> {
        let mut all = vec![];
        while app.moving() && all.len() < 400 {
            let b = Spent::now();
            app.tick(1.0 / 60.0);
            all.push(self.show(app, b));
        }
        all
    }
}
fn say(what: &str, all: Vec<f64>) {
    let mut sorted = all.clone();
    sorted.sort_by(f64::total_cmp);
    if let Some(worst) = sorted.last() {
        let at = all.iter().position(|a| a == worst).unwrap_or(0);
        let (middle, over) = (sorted[sorted.len() / 2], all.iter().filter(|a| **a > 4.0).count());
        println!("  {what:<34} {middle:7.2} ms, worst {worst:7.2}   (picture {at} of {}, {over} over 4 ms)", all.len());
    }
}
fn memory() -> String {
    fs::read_to_string("/proc/self/smaps_rollup")
        .unwrap_or_default()
        .lines()
        .filter(|l| l.starts_with("Pss:") || l.starts_with("Private_Dirty:"))
        .map(|l| l.split_whitespace().take(2).collect::<Vec<_>>().join(" "))
        .collect::<Vec<_>>()
        .join(" kB, ")
}

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let look = Look::of(&fs::read_to_string(&args[1])?, None).map_err(std::io::Error::other)?;
    let lines: usize = args.get(2).and_then(|n| n.parse().ok()).unwrap_or(100_000);
    let k = |sym, ctrl, alt| Key { sym, ctrl, alt, ..Key::default() };
    let letter = |c: char| Key { text: Some(c.into()), sym: Keysym::from_char(c), ..Key::default() };
    for (w, h, scale) in [(1280.0, 800.0, 1.0), (1920.0, 1080.0, 2.0)] {
        println!("{w}x{h} at scale {scale}");
        for long in [false, true] {
            let folder = std::env::temp_dir().join(format!("utakata-measure-{}", std::process::id()));
            let _ = fs::remove_dir_all(&folder);
            fs::create_dir_all(&folder)?;
            let mut keep = Keep::open(&folder)?;
            for i in 0..12 {
                keep.make(&format!("Note {i}\nSome words that are **not** many, and a sum.\n\n{} * 3 =\n\n- [ ] one\n- [x] two\n\n{}", i + 2, "A line of a note that goes on for a while, so that there is something to be laid out and painted.\n".repeat(24)), NOW - i * 1000)?;
            }
            if long {
                keep.make(
                    &(0..lines)
                        .map(|i| {
                            format!("line {i} of a long note, with words enough to be a line and {} more\n", i % 97)
                        })
                        .collect::<String>(),
                    NOW,
                )?;
            }
            let (to, _from) = channel();
            let began = Spent::now();
            let mut app =
                App::new(keep, Taste { settings: page::settings(), ..Taste::default() }, look.clone(), to, NOW)?;
            app.resize(w, h, scale);
            app.time(1.0, NOW);
            app.shown();
            let mut s = Screen::new(w, h, scale);
            let first = s.show(&mut app, began);
            println!(
                " {}: first picture {first:.1} ms",
                if long { format!("a note of {lines} lines") } else { "short notes".into() }
            );
            s.rest(&mut app);
            let (mut keys, mut after) = (vec![], vec![]);
            for c in "some words, and 12 * 4 = ".chars().cycle().take(60) {
                let b = Spent::now();
                app.key(&letter(c));
                keys.push(s.show(&mut app, b));
                after.extend(s.rest(&mut app));
            }
            say("a key at the end", keys);
            say("the caret gliding after it", after);
            app.key(&k(Keysym::Home, true, false));
            s.rest(&mut app);
            let mut keys = vec![];
            for c in "in the first line".chars() {
                let b = Spent::now();
                app.key(&letter(c));
                keys.push(s.show(&mut app, b));
                s.rest(&mut app);
            }
            say("a key at the beginning", keys);
            let mut keys = vec![];
            for _ in 0..8 {
                let b = Spent::now();
                app.key(&k(Keysym::Return, false, false));
                keys.push(s.show(&mut app, b));
                s.rest(&mut app);
            }
            say("Enter at the beginning", keys);
            let mut all = vec![];
            for _ in 0..12 {
                app.key(&k(Keysym::Next, false, false));
                all.extend(s.rest(&mut app));
            }
            say("scrolling", all);
            let mut all = vec![];
            for _ in 0..4 {
                app.key(&k(Keysym::Right, false, true));
                all.extend(s.rest(&mut app));
            }
            say("from note to note", all);
            let (mut keys, mut all) = (vec![], vec![]);
            for _ in 0..3 {
                let b = Spent::now();
                app.key(&k(Keysym::w, true, false));
                keys.push(s.show(&mut app, b));
                all.extend(s.rest(&mut app));
            }
            say("throwing one away, the key", keys);
            say("throwing one away", all);
            let b = Spent::now();
            app.key(&Key { shift: true, ..k(Keysym::T, true, false) });
            let one = s.show(&mut app, b);
            say("bringing it back", [vec![one], s.rest(&mut app)].concat());
            let b = Spent::now();
            app.key(&k(Keysym::o, true, false));
            let one = s.show(&mut app, b);
            say("to all notes, the key", vec![one]);
            say("to all notes", s.rest(&mut app));
            app.key(&k(Keysym::Escape, false, false));
            s.rest(&mut app);
            app.key(&k(Keysym::comma, true, false));
            say("to the settings", s.rest(&mut app));
            let mut all = vec![];
            for _ in 0..14 {
                for sym in [Keysym::Down, Keysym::Right] {
                    app.key(&k(sym, false, false));
                    for _ in 0..8 {
                        let b = Spent::now();
                        app.tick(1.0 / 60.0);
                        all.push(s.show(&mut app, b));
                    }
                }
            }
            say("walking and changing there", all);
            // A number stepped with every frame, as when it is dragged: all answers follow and roll.
            app.key(&k(Keysym::Escape, false, false));
            s.rest(&mut app);
            app.make(&format!("math\nrent: 900 EUR\n{}", "rent * 12\nrent / 3 + 65 EUR\n".repeat(9)));
            s.rest(&mut app);
            app.key(&k(Keysym::Home, true, false));
            app.key(&k(Keysym::Down, false, false));
            s.rest(&mut app);
            let mut all = vec![];
            for _ in 0..180 {
                let b = Spent::now();
                app.tick(1.0 / 60.0);
                app.key(&k(Keysym::Up, true, true));
                all.push(s.show(&mut app, b));
            }
            say("a number on the move, 18 answers", all);
            println!(
                "  memory: {} kB (two buffers of {} MB in it)",
                memory(),
                s.w as usize * s.h as usize * 4 / 1048576
            );
            drop(app);
            fs::remove_dir_all(&folder)?;
        }
    }
    Ok(())
}
