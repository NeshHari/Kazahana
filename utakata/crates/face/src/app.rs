//! Everything the window knows and does, without the window itself: keys and pointer go in,
//! a picture comes out. So all of it can be tested without a desktop.
//!
//! This file holds the app itself, how it begins, and its small questions and messages. What it
//! does is in `app/`.
mod deeds;
mod notes;
mod outside;
mod time;
mod write;

use crate::{
    Taste, Wish,
    choose::{Choose, Sent},
    clocks::Run,
    fall::Fall,
    grid::Grid,
    hand::{Drag, Swipe},
    hold::Live,
    keys::Do,
    lift::Lift,
    link::Links,
    look::{Colour, Look, TONES},
    menu::Menu,
    page::Page,
    paint::{Rect, Sheet},
    panel::{Find, Offers, Palette},
    pour::Pour,
    roll::Turn,
    room::Fit,
    slide::Slide,
    teach::{GUIDE, Teach},
    water::{self, Spring},
    words::Words,
};
use smithay_client_toolkit::seat::keyboard::Keysym;
use std::{
    collections::HashMap,
    sync::{Arc, mpsc::Sender},
};
use utakata_ink::Keys;
use utakata_keep::{Id, Keep};
use utakata_think::{ClockKind, Offer, World};

/// The heights of the strips at the top and at the foot.
pub(crate) const HEAD: f32 = 44.0;
pub(crate) const FOOT: f32 = 38.0;
/// The gap between two notes in the row.
pub(crate) const GAP: f32 = 40.0;
const COLUMN: f32 = 700.0;

/// What the window has to do besides drawing.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    Hide,
    Paste,
    /// Only the words: without links and headings, or those in a copied picture.
    Read,
    Quit,
}

/// What is under the pointer and can be pressed.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Hot {
    /// The bullet or the number of a list item.
    Grip(usize),
    Note,
    Answer(usize),
    Aim(usize),
    Way(usize),
    Box(usize),
    Clock(usize),
    Link(String),
    Go(Id),
    Card(usize),
    Pick(usize),
    Offer(usize),
    /// On the settings page: a setting, one step of it, one of its choices, and back to the list.
    Setting(usize),
    Step(usize, i64),
    Choice(usize),
    Back,
    /// The find bar, and where its second line begins.
    Finder(f32),
    /// The slider of earlier versions: where now is, and the distance between two versions.
    Past(f32, f32),
    /// Outside something that lies over the note, and inside it where nothing can be pressed.
    Outside,
    Nothing,
    /// A text field over the note; and an action, a key or a line of the menu to press.
    Field,
    Do(Do),
    Key(Keysym, &'static str),
    Item(usize),
    /// The scroll bar.
    Bar,
    /// The line that an empty note shows; and replacing, here or everywhere.
    Could,
    Swap(bool),
    /// Words to search for among all notes.
    Seek(String),
}
/// A second note at the right of the row.
/// `over`: on closing, it stays where it is and the note at the left, which was at the right, grows over it.
pub(crate) struct Beside {
    pub id: Id,
    pub part: Spring,
    pub over: bool,
}

pub struct App {
    pub keep: Keep,
    /// Files already reported as unreadable.
    unread: Vec<String>,
    pub taste: Taste,
    pub look: Look,
    pub(crate) tones: [Colour; TONES],
    fade: Option<([Colour; TONES], Spring)>,
    /// What the last picture was painted with.
    painted: [Colour; TONES],
    pub words: Words,
    pub(crate) wishes: Sender<Wish>,
    pub(crate) pages: HashMap<Id, Page>,
    pub current: Id,
    /// The position in the row, in notes from the newest.
    pub(crate) flow: Spring,
    /// On a long way a note is shown at a place in the row that is not its own: which, and where.
    pub(crate) detour: Option<(Id, i64)>,
    pub w: f32,
    pub h: f32,
    /// How high the window may get while its height follows the text. None once somebody gave it a size.
    pub room: Option<f32>,
    pub(crate) fit: Fit,
    /// The lower edge on its way to `h`. The foot moves with it.
    pub(crate) edge: Spring,
    pub now: u64,
    /// Seconds since it was started.
    pub t: f64,
    /// What can be pressed, the last on top, and whether it belongs to the note at the right.
    pub(crate) hots: Vec<(Rect, Hot, bool)>,
    pub(crate) pointer: Option<(f32, f32)>,
    /// Somebody has typed since it moved, and the desktop hides it.
    pub(crate) unseen: bool,
    pub(crate) drag: Option<Drag>,
    pub(crate) clicks: (f64, u8, f32, f32),
    pub(crate) swipe: Option<Swipe>,
    /// What was pressed and where. It acts when the button is released there.
    pub(crate) held: Option<((Hot, bool), (f32, f32))>,
    /// The scroll bar is held: how far below its top, and whether it is the right note's.
    pub(crate) bar: Option<(f32, bool)>,
    /// How visible the controls for the pointer are.
    pub(crate) hands: Spring,
    pub(crate) menu: Option<Menu>,
    /// What is being pressed: a sheet that it opens grows out of there.
    pub(crate) pressed: Option<Rect>,
    /// What a click on the message does.
    pub(crate) said_do: Option<Do>,
    /// Whether a note can undo and redo, with the state of the note when that was looked up.
    pub(crate) ways: Option<(Id, f64, usize, bool, bool)>,
    /// The slider of earlier versions is held.
    pub(crate) sliding: bool,
    /// Numbers that are held, and the names pointed at.
    pub(crate) live: Live,
    pub(crate) said: Option<(String, f64, Spring)>,
    /// A note on its way into the message, or out of it.
    pub(crate) fall: Option<Fall>,
    /// The answer copied last: its line, until when that is said, and from when if that is still to come.
    pub(crate) copied: Option<(usize, f64, Option<f64>)>,
    pub asks: Vec<Ask>,
    typed: f64,
    pub(crate) count: Option<(Id, usize)>,
    /// The last count, shown until there is a new one.
    pub(crate) counted: Option<(Id, usize)>,
    pub active: bool,
    pub(crate) beside: Option<Beside>,
    /// The note at the right has the keys.
    pub(crate) right: bool,
    pub(crate) grid: Option<Box<Grid>>,
    /// Small pages of notes for their cards, and when each was last shown.
    pub(crate) previews: HashMap<Id, (u64, Page, f64)>,
    pub(crate) palette: Option<Palette>,
    pub(crate) choose: Option<Choose>,
    pub(crate) sent: Sent,
    /// A picture of the notes from before a change of size, fading out.
    pub(crate) was: Option<(Arc<Sheet>, Spring)>,
    /// The text size in the settings. Keys change it only for now.
    given: f32,
    /// The text that new notes were given at the start. With nothing more in them they count as empty.
    begun: HashMap<Id, String>,
    /// The words at the foot of each note, as they change.
    pub(crate) feet: HashMap<Id, Turn>,
    pub(crate) find: Option<Find>,
    pub(crate) offers: Option<Offers>,
    /// When the completions open, and for which position in which note.
    pub(crate) offers_at: Option<(f64, Id, usize)>,
    /// How far the completions are open, and the last ones while they close.
    pub(crate) offered: Pour,
    pub(crate) offers_were: Option<(Offers, Rect)>,
    pub(crate) slide: Option<Slide>,
    pub(crate) runs: Vec<Run>,
    pub(crate) collecting: bool,
    /// From when on the exchange rates may be asked for again.
    rates_at: f64,
    seconds: u64,
    /// The minute in which the open notes were last worked out.
    minute: u64,
    /// When the window was put away, while it is.
    away: Option<u64>,
    /// What keys mean in a note: as usual, or as in Vim.
    pub(crate) modes: Keys,
    pub(crate) links: Links,
    /// Where the words of a search stand in each note found, and what was searched for last.
    pub(crate) marks: HashMap<Id, Vec<std::ops::Range<usize>>>,
    pub(crate) sought: String,
    /// The note in which keys were last pressed.
    pub(crate) keyed: Id,
    /// A list item on its way to another place.
    pub(crate) lift: Option<Lift>,
    pub(crate) teach: Teach,
}

fn world<'a>(taste: &'a Taste, now: u64, other: &'a dyn Fn(&str) -> Option<String>) -> World<'a> {
    World {
        now,
        offset: taste.offset,
        ahead: taste.ahead,
        rates: &taste.rates,
        other,
        words: &taste.words,
        ways: taste.ways,
    }
}
fn titled(keep: &Keep, title: &str) -> Option<String> {
    keep.titled(title).map(|n| n.text.clone())
}
fn nothing(id: &Id) -> Page {
    let other = |_: &str| None;
    let rates = HashMap::new();
    Page::new(
        id,
        "",
        &World { now: 0, offset: 0, ahead: None, rates: &rates, other: &other, words: &[], ways: Default::default() },
    )
}
/// Evaluates `$e` with the current `World`, while other fields of the app are borrowed.
macro_rules! with_world {
    ($s:ident, |$w:ident| $e:expr) => {{
        let other = |t: &str| titled(&$s.keep, t);
        let $w = &world(&$s.taste, $s.now, &other);
        $e
    }};
}
use with_world;

/// The guide, behind the empty note of the first time. Its first line is `GUIDE`.
const WELCOME: &str = "
Everything is kept as you type, as plain text in a folder.

3 nights at 95 EUR =
10 ft in m =
80 + 19% =

- [ ] Tick this with Ctrl Enter, or click its box
- [ ] Take this line by its box and put it further down
- [ ] Copy a part of a web page, and paste it into a new note with Ctrl N
- [ ] See all notes with Ctrl O
- [ ] Press Ctrl / for everything else

A word on the first line makes a kind of note: list, sum, timer, code.
";

impl App {
    pub fn new(keep: Keep, taste: Taste, look: Look, wishes: Sender<Wish>, now: u64) -> std::io::Result<App> {
        let mut keep = keep;
        if keep.notes().is_empty() {
            // The first time one can write at once. The guide is the note behind it.
            if keep.thrown().is_empty() {
                keep.make(
                    &format!("{GUIDE}{}", WELCOME.replace("EUR", taste.ways.money.unwrap_or("EUR"))),
                    now.saturating_sub(1),
                )?;
            }
            keep.make("", now)?;
        }
        let current = keep.notes()[0].id.clone();
        let mut look = look;
        let mut words = Words::new(&look);
        let missing = words.wear(&mut look, taste.font.as_deref());
        let given = taste.size;
        let runs = taste
            .clocks
            .iter()
            .map(|(note, name, end)| Run {
                note: note.clone(),
                name: name.clone(),
                what: end.map_or(ClockKind::Up, |at| ClockKind::Until { at }),
                end: *end,
                from: now,
                held: None,
                round: 0,
            })
            .collect();
        let teach = Teach::new(taste.taught.clone());
        let mut app = App {
            unread: vec![],
            lift: None,
            teach,
            modes: Keys::new(taste.keys == "vim"),
            keyed: Id::new(),
            links: Links::default(),
            marks: HashMap::new(),
            sought: String::new(),
            keep,
            taste,
            tones: look.tones,
            painted: look.tones,
            look,
            fade: None,
            words,
            wishes,
            pages: HashMap::new(),
            current,
            flow: Spring::new(0.0, water::FLOW, 0.0002),
            detour: None,
            w: 720.0,
            h: 560.0,
            room: None,
            fit: Fit::default(),
            edge: Spring::new(560.0, water::TILE, 0.2),
            now,
            t: 0.0,
            hots: vec![],
            pointer: None,
            unseen: false,
            drag: None,
            clicks: (0.0, 0, 0.0, 0.0),
            swipe: None,
            held: None,
            bar: None,
            hands: Spring::new(0.0, (0.16, 0.0), 0.004),
            menu: None,
            pressed: None,
            said_do: None,
            ways: None,
            sliding: false,
            live: Live::default(),
            said: None,
            fall: None,
            copied: None,
            asks: vec![],
            typed: -9.0,
            count: None,
            offers_at: None,
            counted: None,
            active: true,
            beside: None,
            right: false,
            grid: None,
            previews: HashMap::new(),
            palette: None,
            choose: None,
            sent: Sent::default(),
            was: None,
            given,
            begun: HashMap::new(),
            feet: HashMap::new(),
            find: None,
            offers: None,
            offered: Pour::new(None, water::SNAP),
            offers_were: None,
            slide: None,
            runs,
            collecting: false,
            rates_at: 0.0,
            seconds: 0,
            minute: now / 60_000,
            // Not shown yet, and not away for long either.
            away: Some(u64::MAX),
        };
        if let Some(m) = missing {
            app.say(m);
        }
        Ok(app)
    }
    pub fn tones(&self) -> &[Colour; TONES] {
        &self.tones
    }
    pub fn resize(&mut self, w: f32, h: f32, scale: f32) {
        (self.w, self.h) = (w, h);
        self.edge.put(h as f64);
        self.words.scale(scale);
    }
    /// Sets the time, before anything else is called: monotonic seconds, and the wall clock.
    pub fn time(&mut self, t: f64, now: u64) {
        self.t = t;
        self.now = now;
    }

    pub(crate) fn index(&self, id: &str) -> Option<usize> {
        self.keep.notes().iter().position(|n| n.id == id)
    }
    pub(crate) fn here(&self) -> usize {
        self.index(&self.current).unwrap_or(0)
    }
    pub(crate) fn two(&self) -> bool {
        self.beside.as_ref().is_some_and(|b| b.part.goal > 0.0)
    }
    /// The note that has the keys.
    pub(crate) fn front(&self) -> Id {
        match &self.beside {
            Some(b) if self.right && b.part.goal > 0.0 => b.id.clone(),
            _ => self.current.clone(),
        }
    }
    /// Where a note's part of the window begins right now, and how wide it is laid out. The
    /// width is the one it will have in the end, so that no word jumps on the way.
    pub(crate) fn pane(&self, right: bool) -> (f32, f32) {
        let half = (self.w / 2.0).round();
        let Some(b) = &self.beside else { return (0.0, self.w) };
        let p = b.part.value as f32;
        // The left edge of the text stays where it is.
        match (right, b.over) {
            (true, false) => (self.w - half * p, half),
            (false, false) => (0.0, if b.part.goal > 0.0 { self.w - half } else { self.w }),
            (true, true) => (0.0, self.w - half),
            (false, true) => ((self.w - half) * p, self.w),
        }
    }
    /// The column of text in it: its left edge and its width.
    pub(crate) fn column(&self, right: bool) -> (f32, f32) {
        let (x, w) = self.pane(right);
        let c = (w - 2.0 * (w * 0.065).clamp(26.0, 64.0)).min(COLUMN);
        ((x + (w - c) / 2.0).round(), c.round())
    }

    pub(crate) fn with_world<R>(&self, f: impl FnOnce(&World) -> R) -> R {
        with_world!(self, |w| f(w))
    }
    pub fn page(&mut self) -> &mut Page {
        let id = self.front();
        self.open(&id);
        self.pages.entry(id).or_insert_with_key(nothing)
    }
    /// The page of a note as shown: an earlier version, if the slider is open.
    pub(crate) fn page_of(&mut self, id: Id) -> &mut Page {
        self.open(&id);
        match &mut self.slide {
            Some(s) => &mut s.page,
            None => self.pages.entry(id).or_insert_with_key(nothing),
        }
    }
    pub(crate) fn offers_of(&mut self, id: &str, at: usize) -> Vec<Offer> {
        let Some(p) = self.pages.get_mut(id) else { return vec![] };
        // Titles are only needed after "[[".
        let wanted = p.text()[p.at(p.line_of(at)).start..at].contains("[[");
        if wanted {
            p.reader.knows(
                vec![],
                self.keep
                    .notes()
                    .iter()
                    .filter(|n| n.id != id)
                    .map(|n| utakata_keep::title(&n.text).to_string())
                    .filter(|t| !t.is_empty())
                    .collect(),
            );
        }
        self.pages.get(id).map_or(vec![], |p| with_world!(self, |w| p.reader.offers(p.text(), at, w)))
    }

    pub fn say(&mut self, what: impl Into<String>) {
        let mut s = Spring::new(self.said.as_ref().map_or(0.0, |s| s.2.value), water::OPEN, 0.004);
        s.go(1.0);
        self.said = Some((what.into(), self.t + 3.2, s));
        self.said_do = None;
    }
    /// What the message offered has been done, so it goes.
    fn said_done(&mut self, d: Do) {
        if self.said_do == Some(d) {
            self.said_do = None;
            if let Some(s) = &mut self.said {
                s.2.go(0.0);
            }
        }
    }
    /// The same, with something to do on a click. It stays a little longer.
    pub(crate) fn say_do(&mut self, what: impl Into<String>, d: Do) {
        self.say(what);
        self.said_do = Some(d);
        if let Some(s) = &mut self.said {
            s.1 = self.t + 6.0;
        }
    }
    pub(crate) fn failed(&mut self, r: std::io::Result<()>, what: &str) {
        if let Err(e) = r {
            self.say(format!("{what}: {e}"));
        }
    }
}
