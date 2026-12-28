//! Thousands of notes as people keep them, to measure with: `many THEME.json COUNT [FOLDER]`. Without a
//! folder it makes them in the temporary folder, times search, links and the cards, and removes them.
use smithay_client_toolkit::seat::keyboard::Keysym;
use std::{fs, path::PathBuf, sync::mpsc::channel};
use utakata_face::{
    Now, Taste,
    app::App,
    keys::Key,
    look::Look,
    paint::{Scene, add},
    seek,
};
use utakata_keep::Keep;

#[path = "spent/mod.rs"]
mod spent;
use spent::Spent;

const NOW: u64 = 1_798_000_000_000;
const DAY: u64 = 86_400_000;

struct Dice(u64);
impl Dice {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) as usize % n
    }
    fn of<'a>(&mut self, all: &[&'a str]) -> &'a str {
        all[self.below(all.len())]
    }
}
const WHO: [&str; 14] = [
    "Ana",
    "Mika",
    "Jonas",
    "Priya",
    "Tom",
    "Ines",
    "Yusuf",
    "Clara",
    "the landlord",
    "the dentist",
    "Mum",
    "Leo",
    "the bank",
    "Sofia",
];
const WHERE: [&str; 14] = [
    "Lisbon",
    "Kanazawa",
    "Zürich",
    "Porto",
    "Kraków",
    "the coast",
    "Bergen",
    "Naples",
    "Vienna",
    "the allotment",
    "Kyoto",
    "Glasgow",
    "Málaga",
    "the office",
];
const THING: [&str; 24] = [
    "ferry tickets",
    "boiler",
    "bicycle",
    "passport",
    "camera",
    "tent",
    "insurance",
    "piano lessons",
    "garden fence",
    "tax return",
    "birthday cake",
    "router",
    "curtains",
    "train pass",
    "library books",
    "car service",
    "wedding present",
    "bookshelf",
    "compost",
    "sourdough",
    "paint",
    "reading lamp",
    "invoice",
    "winter tyres",
];
const DOES: [&str; 14] = [
    "Call",
    "Ask",
    "Remind",
    "Pay back",
    "Write to",
    "Meet",
    "Send the photos to",
    "Pick up the keys from",
    "Thank",
    "Invite",
    "Visit",
    "Cook for",
    "Lend the drill to",
    "Wait for",
];
const SAID: [&str; 16] = [
    "It was raining, so we stayed in and talked about the move.",
    "Do not forget that the shop closes at six on Saturdays.",
    "The second option is cheaper but takes a day longer.",
    "They said they would let us know by the end of the month.",
    "Measure it again before ordering.",
    "Better in the morning, when nobody is there yet.",
    "The code for the door is with the neighbours.",
    "Look up how long it keeps in the fridge.",
    "This time with less salt and more patience.",
    "We agreed to split it three ways.",
    "The old one still works if you hold the button down.",
    "Take the slow road back, past the lake.",
    "Nobody answered, try again after lunch.",
    "He recommended a book about lighthouses.",
    "Next year we should start planning in spring.",
    "Remember the adapter and the long cable.",
];
const TAGS: [&str; 8] = ["#garden", "#work", "#kitchen", "#travel", "#house", "#money", "#ideas", "#school"];

fn note(d: &mut Dice, titles: &[String]) -> String {
    let (who, place, thing) = (d.of(&WHO), d.of(&WHERE), d.of(&THING));
    let mut s = match d.below(12) {
        0 => {
            let mut s = format!(
                "list: {}\n",
                ["Before the trip to ", "Shopping for ", "Things to fix at "][d.below(3)].to_string() + place
            );
            for _ in 0..3 + d.below(8) {
                s += &format!("- [{}] {}\n", if d.below(2) == 0 { "x" } else { " " }, d.of(&THING));
            }
            s
        }
        1 => format!(
            "math\nrent: {} EUR\npower: {} EUR\n{thing}: {} EUR\ntotal / 3 in USD\nrent * 12\n",
            600 + d.below(900),
            40 + d.below(80),
            d.below(400)
        ),
        2 => format!(
            "code {}\nfn main() {{\n    let place = \"{place}\";\n    println!(\"{{place}} {}\");\n}}\n",
            d.of(&["rust", "js", "python"]),
            d.below(100)
        ),
        3 => format!(
            "{} in {}\nWe land at {}:{:02}. {}\n\n{} nights at {} EUR =\n\n- [ ] {thing}\n- [x] {}\n",
            place,
            d.of(&["spring", "March", "October", "a week"]),
            6 + d.below(16),
            d.below(60),
            d.of(&SAID),
            2 + d.below(6),
            60 + d.below(120),
            d.of(&THING)
        ),
        4 => format!("{} {who} about the {thing}\n", d.of(&DOES)),
        5 => format!(
            "{} and {who}, {}\n> {}\n\n{}\n",
            d.of(&WHO),
            d.of(&["Tuesday call", "lunch", "planning", "weekly"]),
            d.of(&SAID),
            d.of(&SAID)
        ),
        6 => format!("timer\n{} tea\n25/5 x4 writing\n", 3 + d.below(5)),
        _ => format!("{} for {place}\n", d.of(&["Notes", "Ideas", "Plan", "Budget", "Questions", "What is left"])),
    };
    for _ in 0..d.below(9) {
        s += &format!(
            "\n{} {} {}\n",
            d.of(&SAID),
            d.of(&SAID),
            ["", &format!("Then the {}.", d.of(&THING)), &format!("{} knows.", d.of(&WHO))][d.below(3)]
        );
    }
    if d.below(4) == 0 {
        s += &format!("\n{}\n", d.of(&TAGS));
    }
    if d.below(5) == 0 && !titles.is_empty() {
        s += &format!("\nSee [[{}]]\n", titles[d.below(titles.len())]);
    }
    s
}

struct Screen {
    w: i32,
    h: i32,
    px: Vec<u32>,
    last: Scene,
}
impl Screen {
    fn show(&mut self, app: &mut App, began: Spent) -> f64 {
        let scene = app.scene();
        let mut old = vec![];
        for a in scene.changed(&self.last) {
            add(&mut old, a);
        }
        scene.paint(&mut self.px, self.w, self.h, &old, app.tones());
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
fn say(what: &str, mut all: Vec<f64>) {
    all.sort_by(f64::total_cmp);
    if let Some(worst) = all.last() {
        println!("  {what:<36} {:7.2} ms, worst {worst:7.2}   ({})", all[all.len() / 2], all.len());
    }
}

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let count: u64 = args[2].parse().map_err(std::io::Error::other)?;
    let folder = args
        .get(3)
        .map_or_else(|| std::env::temp_dir().join(format!("utakata-many-{}", std::process::id())), PathBuf::from);
    fs::create_dir_all(&folder)?;
    let now = if args.len() > 3 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(NOW, |d| d.as_millis() as u64)
    } else {
        NOW
    };
    let mut d = Dice(3);
    {
        let mut keep = Keep::open(&folder)?;
        let mut titles: Vec<String> = vec![];
        // More of them lately than long ago.
        for i in (0..count).rev() {
            let part = i as f64 / count as f64;
            let text = note(&mut d, &titles);
            titles.push(utakata_keep::title(&text).to_string());
            keep.make(&text, now - ((part * part * 700.0) * DAY as f64) as u64 - i * 1000)?;
        }
        keep.settle()?;
    }
    if args.len() > 3 {
        return Ok(());
    }
    let look = Look::of(&fs::read_to_string(&args[1])?, None).map_err(std::io::Error::other)?;
    let b = Spent::now();
    let keep = Keep::open(&folder)?;
    println!("{count} notes: opened in {:.0} ms", b.since());
    let b = Spent::now();
    keep.search("a");
    println!("  the first search, with the index        {:7.2} ms", b.since());
    for q in [
        "l",
        "lisbon",
        "ferry lisbon",
        "tickets ferry last week",
        "last month",
        "todo",
        "code",
        "shoping",
        "libraryboks",
        "kanazwa crurtains",
        "#garden",
        "zebra lisbon ferry",
        "\"past the lake\"",
    ] {
        let mut f = Default::default();
        let all = (0..9)
            .map(|_| {
                let b = Spent::now();
                f = seek(&keep, q, &Now { now: NOW, offset: 0, ahead: None, words: &[], ways: Default::default() });
                b.since()
            })
            .collect();
        say(&format!("{q} ({} found)", f.hits.len()), all);
    }
    let (to, _from) = channel();
    let mut app = App::new(keep, Taste::default(), look, to, NOW)?;
    let (w, h) = (1280.0, 800.0);
    app.resize(w, h, 1.0);
    app.time(1.0, NOW);
    app.shown();
    let mut s = Screen { w: w as i32, h: h as i32, px: vec![0; (w * h) as usize], last: Scene::default() };
    s.show(&mut app, Spent::now());
    s.rest(&mut app);
    let key = |sym, ctrl| Key { sym, ctrl, ..Key::default() };
    let b = Spent::now();
    app.key(&key(Keysym::o, true));
    say("all notes: the key", vec![s.show(&mut app, b)]);
    say("all notes: getting there", s.rest(&mut app));
    let mut all = vec![];
    for _ in 0..6 {
        app.key(&key(Keysym::Next, false));
        all.extend(s.rest(&mut app));
    }
    say("going through them", all);
    let (mut keys, mut after) = (vec![], vec![]);
    for c in "ferry lisbon last month".chars() {
        let b = Spent::now();
        app.key(&Key { text: Some(c.into()), sym: Keysym::from_char(c), ..Key::default() });
        keys.push(s.show(&mut app, b));
        after.extend(s.rest(&mut app));
    }
    say("a letter of a search", keys);
    say("the cards after it", after);
    let b = Spent::now();
    app.key(&key(Keysym::Return, false));
    say("into one", vec![s.show(&mut app, b)]);
    s.rest(&mut app);
    let b = Spent::now();
    app.key(&Key { shift: true, ..key(Keysym::L, true) });
    say("what is linked with it", vec![s.show(&mut app, b)]);
    drop(app);
    fs::remove_dir_all(&folder)
}
