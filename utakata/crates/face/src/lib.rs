//! The window: it shows the notes and takes keys, pointer and touchpad. It draws
//! nothing while nothing changes.
mod aim;
pub mod app;
mod choose;
mod clocks;
mod digits;
mod fall;
mod grid;
mod hand;
mod hold;
pub mod keys;
mod lift;
mod link;
pub mod look;
mod menu;
mod modes;
pub mod page;
pub mod paint;
mod panel;
mod pen;
mod pictures;
mod pour;
mod roll;
mod room;
mod seek;
mod slide;
mod teach;
mod view;
pub mod water;
mod window;
pub mod words;

pub use seek::{Found, Now, seek};
use std::{
    collections::HashMap,
    io,
    sync::mpsc::{Receiver, Sender},
};
use utakata_keep::Keep;
use utakata_think::{Kind, Ways};

/// What the rest of Utakata tells the window to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    Show,
    Hide,
    Toggle,
    /// Shows this note, by its id.
    Open(String),
    New(String),
    /// Puts this at the end of the note in front.
    Append(String),
    Search(String),
    /// The theme, the accent or the settings have changed.
    Changed,
    /// One `Wish::Set` is done, saved or not. `Changed` comes after it.
    Kept,
    /// Shows the page of settings.
    Settings,
    /// Shows a message for a moment.
    Say(String),
    /// Whether what is copied goes to the note in front.
    Collecting(bool),
    /// What a command printed: to replace the text it was given (`Wish::Run`), or to add at the caret.
    Came {
        note: String,
        given: String,
        at: Vec<std::ops::Range<usize>>,
        text: String,
    },
    Put {
        note: String,
        text: String,
    },
    /// A timer of this note has ended.
    Rang {
        note: String,
        name: String,
    },
    Quit,
}

/// What the window asks of the rest of Utakata.
#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    Copy(String),
    Open(String),
    Send {
        note: String,
        to: String,
    },
    /// Everything that is copied from now on goes to the note in front, until false.
    Collect(bool),
    /// The words in this picture (PNG), to come back as `Order::Append`.
    Words(Vec<u8>),
    Clock {
        note: String,
        name: String,
        end: Option<u64>,
        running: bool,
    },
    /// Runs a command (`::name`) on this text. `at` is where it was selected, and empty for the whole note.
    Run {
        name: String,
        note: String,
        text: String,
        at: Vec<std::ops::Range<usize>>,
        args: Vec<String>,
    },
    /// There is money in a note. The exchange rates may be old or missing.
    Rates,
    /// Saves a setting, by its name in the file. None: back to its default.
    Set {
        name: String,
        value: Option<String>,
    },
    /// This hint was shown, or its key was used.
    Taught(String),
    Hidden,
}

/// Wakes the window after an `Order` was sent.
pub trait Wake: Send + Sync {
    fn wake(&self);
}

/// One setting, as the page shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Setting {
    pub name: String,
    /// The heading it stands under.
    pub part: String,
    pub title: String,
    pub about: String,
    pub choices: Vec<Choice>,
    /// The choice it is on, and its default.
    pub at: usize,
    pub first: Option<usize>,
    /// Other values can be typed: a number between two steps, the name of a font.
    pub free: bool,
}
/// One choice: the value in the file, its label, and an example of what it does.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub value: String,
    pub shows: String,
    pub example: String,
}

/// Settings, rates and everything else from outside. Read at the start and again at each
/// `Order::Changed`.
#[derive(Clone, Debug)]
pub struct Taste {
    /// Reduced motion: nothing is animated.
    pub still: bool,
    /// The size of the text, against the usual one.
    pub size: f32,
    /// The font of the text, if it is not the desktop's.
    pub font: Option<String>,
    /// How numbers, dates and money are read and written.
    pub ways: Ways,
    /// What a new note begins with: "empty", "date" or the word for a kind.
    pub start: String,
    /// The settings on the settings page.
    pub settings: Vec<Setting>,
    /// The user's own words that start a kind of note.
    pub words: Vec<(String, Kind)>,
    /// How much of each currency one euro buys.
    pub rates: HashMap<String, f64>,
    /// The offset from UTC, in seconds.
    pub offset: i32,
    /// The offset at another moment, given in seconds since 1970.
    pub ahead: Option<fn(i64) -> i32>,
    /// Every command (`::name`) with its description.
    pub commands: Vec<(String, String)>,
    /// "usual", or "vim".
    pub keys: String,
    /// After this many minutes away it opens with a new note. 0 is never.
    pub fresh: u32,
    /// A ticked line goes to the end of its list.
    pub sink: bool,
    /// Timers that are already running: the note, the name, and when it ends.
    pub clocks: Vec<(String, String, Option<u64>)>,
    /// The hints that were seen, once for each time. Without it there are none. Read only at the start.
    pub taught: Option<Vec<String>>,
}
impl Default for Taste {
    fn default() -> Self {
        Taste {
            still: false,
            size: 1.0,
            font: None,
            ways: Ways::default(),
            start: String::new(),
            settings: vec![],
            words: vec![],
            rates: HashMap::new(),
            offset: 0,
            ahead: None,
            commands: vec![],
            keys: String::new(),
            fresh: 0,
            sink: false,
            clocks: vec![],
            taught: None,
        }
    }
}

/// Runs until it is told to quit. `ready` gets what wakes it, and `taste` is called at the
/// start and at each `Order::Changed`.
pub fn run_with(
    keep: Keep,
    orders: Receiver<Order>,
    wishes: Sender<Wish>,
    ready: impl FnOnce(Box<dyn Wake>),
    taste: Box<dyn Fn() -> Taste>,
) -> io::Result<()> {
    window::run(keep, orders, wishes, ready, taste)
}

#[cfg(test)]
mod tests;
