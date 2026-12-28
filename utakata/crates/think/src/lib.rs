//! Reads a note and says what is in it: its kind, what each piece of a line means, and the answers.
//! Text goes in and facts come out. It draws nothing, saves nothing and has no clock: all it needs
//! from outside comes in with `World`.
//!
//! Positions are byte offsets. Those of lines, the title and the clocks count from the beginning of
//! the text; spans and cells count from the beginning of their line, so that a key at the top of a
//! long note does not change all that is below.
use std::{collections::HashMap, ops::Range};

mod calc;
mod code;
mod dates;
mod forms;
mod marks;
mod num;
mod offers;
mod reader;
mod say;
pub mod solve;
mod table;
mod timers;
mod tok;
mod units;
mod ways;
mod zones;

pub use marks::short;
pub use marks::word_count;
pub use reader::Reader;
pub use say::{Solved, solve, solved};
pub use ways::{Digits, First, Ways, begun, has_money, money, monies};

/// A day in the user's way of writing, with its year if that is not today's. Days count from 1970.
pub fn day(n: i64, today: i64, ways: &Ways) -> String {
    dates::say(n, today, ways)
}
/// A time of day, given in seconds since midnight.
pub fn clock(seconds: i64, ways: &Ways) -> String {
    dates::clock(seconds, ways.half_day)
}

/// What an answer can depend on besides the text.
pub struct World<'a> {
    /// Milliseconds since 1970, and the local time's distance from UTC in seconds.
    pub now: u64,
    pub offset: i32,
    /// The distance from UTC at another moment (seconds since 1970), since summer and winter time
    /// differ. Without it, `offset` always holds.
    pub ahead: Option<fn(i64) -> i32>,
    /// How much of each currency one euro is, by its three-letter code.
    pub rates: &'a HashMap<String, f64>,
    /// The text of another note by its title, for sums across notes.
    pub other: &'a dyn Fn(&str) -> Option<String>,
    /// The user's own words that start a kind of note.
    pub words: &'a [(String, Kind)],
    /// How numbers, money and dates are read and written.
    pub ways: Ways,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Kind {
    #[default]
    Plain,
    List,
    Math,
    Sum,
    Average,
    Count,
    Code(String),
    Timer,
    Paste,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Style {
    Keyword,
    Heading(u8),
    Bold,
    Italic,
    Struck,
    Underlined,
    Mark,
    Aside,
    /// Where it leads. `short` shortens a long one for display; `[[a note]]` leads to a note.
    Link(String),
    Number,
    Unit,
    Name,
    Sign,
    Date,
    /// Within code.
    Code,
    CodeWord,
    CodeText,
    CodeNumber,
    CodeAside,
    CodeKind,
    CodeCall,
}

/// Ordered by where they begin. If one lies within another, the outer one comes first.
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    /// Counted from where the line begins.
    pub at: Range<usize>,
    pub style: Style,
}

/// Shown after the line, not part of the text.
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub shown: String,
    /// What is copied: a number that other programs understand.
    pub plain: String,
    /// False if this is a hint of what is wrong, not an answer.
    pub good: bool,
}

/// One field of a table's row, without the space around it.
#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    /// Counted from where the line begins.
    pub at: Range<usize>,
    /// The answer, if the field has one.
    pub answer: Option<Answer>,
    /// It holds a number, so it is aligned to the right.
    pub number: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    /// Without the line break.
    pub at: Range<usize>,
    pub spans: Vec<Span>,
    pub answer: Option<Answer>,
    /// Whether the box is ticked; `None` without a box.
    pub tick: Option<bool>,
    /// How deep it is nested.
    pub depth: u8,
    /// The fields, when the line is a row of a table.
    pub cells: Option<Box<[Cell]>>,
}

/// A timer or clock the note has started or could start.
#[derive(Clone, Debug, PartialEq)]
pub struct Clock {
    pub at: Range<usize>,
    pub name: String,
    pub what: ClockKind,
}
#[derive(Clone, Debug, PartialEq)]
pub enum ClockKind {
    Down { seconds: u64 },
    Until { at: u64 },
    Up,
    Rounds { work: u64, rest: u64, times: u32 },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reading {
    pub kind: Kind,
    pub title: Option<Range<usize>>,
    pub lines: Vec<Line>,
    /// What the whole note comes to: a sum, an average, a count, "3 of 5".
    pub foot: Option<Answer>,
    pub clocks: Vec<Clock>,
    /// The numbers of the lines that the last call read again. All others are as they were, perhaps
    /// further up or down.
    pub fresh: Vec<Range<usize>>,
}

/// A suggestion for what to write at the caret.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub at: Range<usize>,
    pub with: String,
    pub shown: String,
    pub about: String,
}
