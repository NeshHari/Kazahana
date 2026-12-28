//! What an empty note shows, and the hints at the foot. An empty note shows one line that could be
//! written in it, already worked out. A hint is about what was just written, comes in a pause, and is
//! gone for good once it was seen twice or its key was used.
use crate::{
    Wish,
    app::{App, FOOT, HEAD, Hot},
    keys::{Do, Key, written},
    look::Tone,
    page::BODY,
    paint::Rect,
    pen::Pen,
    water::{self, Spring},
    words::{Face, Hand},
};
use smithay_client_toolkit::seat::keyboard::Keysym;
use utakata_ink::Act;
use utakata_keep::Id;
use utakata_think::{Kind, Style};

/// How long the hand rests before a hint comes, how long one stays, and the time between two.
const PAUSE: f64 = 1.4;
const STAYS: f64 = 9.0;
const APART: f64 = 20.0;
/// How often each is shown.
const TIMES: usize = 2;

#[derive(Default)]
pub(crate) struct Teach {
    /// The names of the hints that were seen, once for each time. `None`: no hints at all.
    pub had: Option<Vec<String>>,
    due: Option<(f64, Id)>,
    last: f64,
    /// The hint: its name, its words, the note it is about, when it goes, and how visible it is.
    pub now: Option<(&'static str, String, Id, f64, Spring)>,
    /// How many lines further the empty note was asked to go, and the line it shows with what comes of it.
    step: usize,
    shows: Option<(Id, usize, String, String)>,
}
impl Teach {
    pub fn new(had: Option<Vec<String>>) -> Teach {
        Teach { had, ..Teach::default() }
    }
    pub fn still(&self) -> bool {
        self.now.as_ref().is_none_or(|n| n.4.still())
    }
    pub fn tick(&mut self, dt: f64) {
        if let Some(n) = &mut self.now {
            n.4.tick(dt);
        }
        if self.now.as_ref().is_some_and(|n| n.4.still() && n.4.goal == 0.0) {
            self.now = None;
        }
    }
    pub fn wake_at(&self) -> Option<f64> {
        self.due
            .as_ref()
            .map(|d| d.0)
            .into_iter()
            .chain(self.now.as_ref().filter(|n| n.4.goal > 0.0).map(|n| n.3))
            .reduce(f64::min)
    }
    fn knows(&self, name: &str) -> bool {
        self.had.as_ref().is_none_or(|h| h.iter().filter(|h| *h == name).count() >= TIMES)
    }
    pub fn leave(&mut self) {
        self.due = None;
        if let Some(n) = &mut self.now {
            n.4.go(0.0);
        }
    }
    pub fn forget(&mut self) {
        (self.due, self.now, self.shows) = (None, None, None);
    }
}

/// What could be written: a line, and what it does where it has no answer.
fn lines(money: &str) -> Vec<(String, &'static str)> {
    vec![
        (format!("3 nights at 95 {money} ="), ""),
        ("list".into(), "every line gets a box to tick"),
        ("6 ft 2 in to cm =".into(), ""),
        ("days until 1 January =".into(), ""),
        ("timer 10 tea".into(), "counts down, and rings"),
        (format!("80 {money} - 15% ="), ""),
        ("3pm London in New York =".into(), ""),
        ("sum".into(), "adds up the lines below"),
        ("100 GB / 50 Mbit/s =".into(), ""),
        ("code rust".into(), "Rust code in its colours"),
    ]
}

impl App {
    // --- The empty note ---------------------------------------------------------

    /// The line that an empty note shows, and what comes of it.
    fn could(&mut self, id: &str) -> (String, String) {
        if let Some(s) = self.teach.shows.as_ref().filter(|s| s.0 == id && s.1 == self.teach.step) {
            return (s.2.clone(), s.3.clone());
        }
        let all = lines(self.taste.ways.money.unwrap_or("EUR"));
        // The first one ever is always the same; after that each note has its own.
        let first = if self.keep.notes().len() < 3 {
            0
        } else {
            id.bytes().fold(7usize, |n, b| n.wrapping_mul(31).wrapping_add(b as usize)) % all.len()
        };
        let mut found = (String::new(), String::new());
        for i in 0..all.len() {
            let (line, about) = &all[(first + self.teach.step + i) % all.len()];
            let answer = if about.is_empty() {
                self.fresh("", &format!("\n{line}"))
                    .reading()
                    .lines
                    .get(1)
                    .and_then(|l| l.answer.clone())
                    .filter(|a| a.good)
                    .map(|a| a.shown)
            } else {
                Some(about.to_string())
            };
            if let Some(a) = answer {
                found = (line.clone(), a);
                break;
            }
        }
        self.teach.shows = Some((id.into(), self.teach.step, found.0.clone(), found.1.clone()));
        found
    }
    /// Writes it. A word that begins a kind of note goes on in the next line.
    pub(crate) fn write_could(&mut self) {
        let id = self.front();
        let (line, _) = self.could(&id);
        let word = line.chars().all(|c| c.is_alphabetic() || c == ' ');
        self.act(Act::All);
        self.act(Act::Write(if word { line + "\n" } else { line }));
        self.offers_at = None;
        self.learned("could");
    }
    /// Handles a key in an empty note: Tab writes the line that is shown, Down and Up show others.
    pub(crate) fn empty_key(&mut self, k: &Key) -> bool {
        if k.ctrl
            || k.alt
            || k.shift
            || k.logo
            || self.orders()
            || !matches!(k.sym, Keysym::Tab | Keysym::Down | Keysym::Up)
        {
            return false;
        }
        if !self.page().text().is_empty() || self.keep.note(&self.front()).is_some_and(|n| n.locked) {
            return false;
        }
        match k.sym {
            Keysym::Tab => self.write_could(),
            s => {
                let n = lines("").len();
                self.teach.step = (self.teach.step + if s == Keysym::Down { 1 } else { n - 1 }) % n;
            }
        }
        true
    }
    /// `whole`: nothing is written yet. The first letter takes the place of the title while the rest still fades.
    pub(crate) fn blank_part(&mut self, pen: &mut Pen, x: f64, right: bool, alpha: f32, whole: bool, id: Option<&str>) {
        let (x0, width) = self.column(right);
        let z = self.taste.size;
        let title =
            self.words.label("Write something", Hand::new(Face::Display, 500, Tone::Faint), 25.0 * z, Some(width));
        let (line, comes) = id.map_or_else(Default::default, |id| self.could(id));
        let comes = self.words.label(&comes, Hand::new(Face::Text, 400, Tone::Faint), BODY * z, Some(width * 0.6));
        let line = self.words.label(
            &line,
            Hand::new(Face::Text, 400, Tone::Soft),
            BODY * z,
            Some((width - comes.width() - 24.0).max(40.0)),
        );
        let keys = if self.teach.knows("could") {
            None
        } else {
            let guide = self.keep.notes().iter().any(|n| utakata_keep::title(&n.text) == GUIDE);
            let faint = Hand::new(Face::Text, 400, Tone::Faint);
            let short = "Tab writes it, ↓ shows another";
            // Where it is too narrow for both, only the first is said.
            let long = guide
                .then(|| {
                    self.words.label(&format!("{short}. {} is a short guide", written(Do::Older)), faint, 12.0, None)
                })
                .filter(|l| l.width() <= width);
            Some(long.unwrap_or_else(|| self.words.label(short, faint, 12.0, Some(width))))
        };
        let mine = whole && alpha == 1.0 && x == 0.0 && id.is_some() && (right == self.right || !self.two());
        pen.inside(x, 0.0, None, alpha, |pen| {
            if whole {
                pen.words(&title, x0 + 1.0, HEAD + 1.5 * z, 1.0);
            }
            // Where it would stand if it were written, so that one sees what the note would look like.
            let r = Rect::new(x0 - 8.0, HEAD + 43.0 * z, width + 16.0, 27.0 * z);
            if mine {
                if self.over().is_some_and(|q| r.has(q.0, q.1)) {
                    pen.fill(r, 7.0, Tone::Hover, 0.6);
                }
                self.hots.push((r, Hot::Could, right));
            }
            let y = |h: f32| r.y + (r.h - h) / 2.0;
            pen.words(&line, x0, y(line.height), 1.0);
            pen.words(&comes, x0 + width - comes.width(), y(comes.height), 1.0);
            if let Some(k) = keys {
                pen.words(&k, x0, self.low() - FOOT + (FOOT - 6.0 - k.height) / 2.0, 1.0);
            }
        });
    }

    // --- Hints ------------------------------------------------------------------

    /// Something was written: when the hand rests, there may be a hint about it.
    pub(crate) fn teach_soon(&mut self) {
        if self.teach.had.is_some() {
            self.teach.due = Some((self.t + PAUSE, self.front()));
        }
    }
    /// Its key was used, so it need not be shown.
    pub(crate) fn learned(&mut self, name: &'static str) {
        if self.teach.now.as_ref().is_some_and(|n| n.0 == name) {
            self.teach.leave();
        }
        while !self.teach.knows(name) {
            self.had(name);
        }
    }
    fn had(&mut self, name: &'static str) {
        if let Some(h) = &mut self.teach.had {
            h.push(name.into());
        }
        let _ = self.wishes.send(Wish::Taught(name.into()));
    }
    pub(crate) fn learned_by(&mut self, d: Do) {
        let name = match d {
            Do::CopyAnswer => "answer",
            Do::Clock => "timer",
            Do::Tick => "box",
            Do::Up | Do::Down => "nest",
            Do::Link => "link",
            Do::All | Do::Search => "search",
            Do::Hide => "kept",
            _ => return,
        };
        self.learned(name);
    }
    /// Shows a hint, however short ago the last one was.
    pub(crate) fn hint(&mut self, name: &'static str, says: String) {
        if self.teach.knows(name) {
            return;
        }
        self.had(name);
        let mut s = Spring::new(self.teach.now.as_ref().map_or(0.0, |n| n.4.value), water::OPEN, 0.004);
        s.go(1.0);
        self.teach.due = None;
        self.teach.last = self.t + STAYS;
        self.teach.now = Some((name, says, self.front(), self.t + STAYS, s));
    }
    /// Does what is due. Returns whether to draw again.
    pub(crate) fn teach_wake(&mut self) -> bool {
        let t = self.t;
        let mut new = false;
        if let Some(n) = &mut self.teach.now
            && n.3 <= t
            && n.4.goal > 0.0
        {
            n.4.go(0.0);
            new = true;
        }
        let Some((_, id)) = self.teach.due.take_if(|d| d.0 <= t) else { return new };
        if id != self.front()
            || self.teach.now.is_some()
            || self.teach.last > 0.0 && t < self.teach.last + APART
            || self.field().is_some()
            || self.offers.is_some()
            || !self.runs.is_empty()
        {
            return new;
        }
        let Some((name, says)) = self.lesson() else { return new };
        self.hint(name, says);
        true
    }
    /// The first hint not known yet that is about the line of the caret.
    fn lesson(&mut self) -> Option<(&'static str, String)> {
        let many = self.keep.notes().len();
        let p = self.page();
        if matches!(p.kind, Kind::Code(_)) {
            return None;
        }
        let i = p.line_of(p.lead());
        // After Enter it is still about the line above.
        let i =
            if i > 0 && p.text()[p.at(i)].trim_matches(|c: char| c.is_whitespace() || "-[]*+".contains(c)).is_empty() {
                i - 1
            } else {
                i
            };
        let text = p.text()[p.at(i)].to_string();
        let l = p.reading().lines.get(i)?.clone();
        let clock = p.reading().clocks.iter().any(|c| p.at(i).contains(&c.at.start));
        let item = p.ink.item(p.at(i).start).is_some();
        let second = item && i > 1 && p.ink.item(p.at(i - 1).start).is_some();
        let words = p.text().split_whitespace().take(3).count() > 2;
        let name = text
            .split_once(':')
            .filter(|n| {
                i > 0
                    && !item
                    && n.0.chars().count() < 20
                    && n.1.starts_with(' ')
                    && n.0.chars().all(|c| c.is_alphabetic() || c == ' ')
                    && l.spans.iter().any(|s| s.style == Style::Number && s.at.start > n.0.len())
            })
            .map(|n| n.0.trim().to_string())
            .filter(|n| !n.is_empty());
        let all: [(&'static str, bool, String); 8] = [
            ("timer", clock, format!("{} starts the timer", written(Do::Clock))),
            ("answer", l.answer.is_some_and(|a| a.good), format!("{} copies the answer", written(Do::CopyAnswer))),
            ("name", name.is_some(), format!("Try “{0} * 2 =” further down", name.unwrap_or_default())),
            ("box", l.tick.is_some(), format!("{} ticks this line", written(Do::Tick))),
            ("nest", second, format!("Tab moves this line in, {} moves it up", written(Do::Up))),
            (
                "link",
                l.spans.iter().any(|s| matches!(s.style, Style::Link(_))),
                format!("{} opens the link", written(Do::Link)),
            ),
            ("kept", words, format!("Kept as you type. {} puts it away", written(Do::Hide))),
            ("search", many > 5 && words, format!("{} searches in all notes", written(Do::Search))),
        ];
        all.into_iter().find(|a| a.1 && !self.teach.knows(a.0)).map(|a| (a.0, a.2))
    }
}

/// The title of the note that is there the first time, behind the empty one.
pub(crate) const GUIDE: &str = "Welcome to Utakata";
