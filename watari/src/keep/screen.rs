//! What a terminal shows, known from what programs send it: the screen with its lines
//! before, where the cursor is, and all that was switched on. Nobody looks at it until a
//! crossing; then again.rs tells a new terminal the same. It follows what Ghostty does with
//! each order, as that is who shows it before and after.
//! In this file is what there is, and how a stream of bytes is taken apart; what letters, orders and
//! another size do to it is in screen/.

mod moving;
mod orders;
mod size;
mod writing;

use super::cells::*;
use std::collections::{BTreeMap, VecDeque};
use writing::*;

/// One order longer than this is followed to its end, but not kept.
const LONG: usize = 8 << 20;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Saved {
    pub x: usize,
    pub y: usize,
    pub pending: bool,
    pub pen: Style,
    pub origin: bool,
    pub sets: [u8; 4],
    pub set: usize,
}

/// One of the two screens: the one with the lines before it, and that of programs that
/// take all of it.
pub struct Grid {
    pub rows: VecDeque<Row>,
    pub x: usize,
    pub y: usize,
    /// The last cell of a row is written, and the next character goes to the next row.
    pub pending: bool,
    pub pen: Style,
    pub saved: Option<Saved>,
    /// How keys are told (kitty's keyboard protocol): what is there, and what was before.
    pub keys: Vec<u8>,
}
impl Grid {
    fn new(cols: usize, rows: usize) -> Grid {
        Grid {
            rows: (0..rows).map(|_| Row::new(cols)).collect(),
            x: 0,
            y: 0,
            pending: false,
            pen: Style::default(),
            saved: None,
            keys: vec![0],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Shell {
    Output,
    Prompt,
    Input,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum State {
    /// Text; `raw` may have the beginning of a character.
    Ground,
    Escape,
    /// ESC [
    Order,
    /// ESC ] ends with BEL too, the others only with ESC \.
    Words,
    Data,
}

pub struct Screen {
    pub cols: usize,
    pub rows: usize,
    /// How large a cell is, in dots, for pictures.
    pub dots: (usize, usize),
    pub main: Grid,
    pub alt: Grid,
    pub on_alt: bool,
    pub past: Past,
    pub book: Book,
    pub top: usize,
    pub bottom: usize,
    pub left: usize,
    pub right: usize,
    /// All that was ever switched, as it is now: DEC's own (true) and the others.
    pub modes: BTreeMap<(bool, u16), bool>,
    pub laid_by: BTreeMap<u16, bool>,
    pub tabs: Vec<bool>,
    pub sets: [u8; 4],
    pub set: usize,
    pub colours: BTreeMap<u16, Vec<u8>>,
    pub title: Option<Vec<u8>>,
    pub folder: Option<Vec<u8>>,
    pub progress: Option<Vec<u8>>,
    pub pointer: Option<Vec<u8>>,
    pub cursor: Option<Vec<u8>>,
    pub other_keys: Option<Vec<u8>>,
    pub shell: Shell,
    pub prompt: Vec<u8>,
    pub pictures: super::pictures::Pictures,
    /// What programs ask while there is no window that could answer.
    pub asked: Option<Vec<u8>>,
    worn: Option<u32>,
    /// What a cell is that this pen clears, once it is known what is worn.
    ground: Cell,
    /// The three modes that are asked for with each line.
    wraps: bool,
    inserts: bool,
    returns: bool,
    last: char,
    state: State,
    /// The order that has begun and not ended.
    raw: Vec<u8>,
    /// It was too long to be kept.
    cut: bool,
    /// Lines of our own are being laid out again.
    pub own: bool,
    /// Somebody has said a title since one last looked.
    pub titled: bool,
    /// An order too long to be kept had begun before the window there is now.
    gone_by: bool,
}

/// How many plain letters there are before something else. Eight at a time: most of all that
/// goes by are these.
fn plain(b: &[u8]) -> usize {
    const ONES: u64 = u64::MAX / 255;
    let mut n = 0;
    for part in b.chunks_exact(8) {
        let w = u64::from_le_bytes(part.try_into().unwrap());
        // Below a space, DEL, or beyond ASCII: each leaves its highest bit.
        let odd = (w.wrapping_sub(ONES * 32) | w.wrapping_add(ONES) | w) & (ONES * 128);
        if odd != 0 {
            break;
        }
        n += 8;
    }
    n + b[n..].iter().position(|c| !(32..127).contains(c)).unwrap_or(b.len() - n)
}

fn tabs(cols: usize) -> Vec<bool> {
    (0..cols).map(|x| x > 0 && x % 8 == 0).collect()
}

impl Screen {
    pub fn new(cols: usize, rows: usize, past: Past) -> Screen {
        let (cols, rows) = (cols.clamp(1, 4096), rows.clamp(1, 4096));
        Screen {
            cols,
            rows,
            dots: (0, 0),
            main: Grid::new(cols, rows),
            alt: Grid::new(cols, rows),
            on_alt: false,
            past,
            book: Book::new(),
            top: 0,
            bottom: rows - 1,
            left: 0,
            right: cols - 1,
            modes: BTreeMap::new(),
            laid_by: BTreeMap::new(),
            tabs: tabs(cols),
            sets: [0; 4],
            set: 0,
            colours: BTreeMap::new(),
            title: None,
            folder: None,
            progress: None,
            pointer: None,
            cursor: None,
            other_keys: None,
            shell: Shell::Output,
            prompt: vec![],
            pictures: Default::default(),
            asked: None,
            worn: None,
            ground: Cell::default(),
            wraps: true,
            inserts: false,
            returns: false,
            last: '\0',
            state: State::Ground,
            raw: vec![],
            cut: false,
            own: false,
            titled: false,
            gone_by: false,
        }
    }
    pub fn grid(&self) -> &Grid {
        if self.on_alt { &self.alt } else { &self.main }
    }
    pub fn g(&mut self) -> &mut Grid {
        if self.on_alt { &mut self.alt } else { &mut self.main }
    }
    pub fn dec(&self, mode: u16, otherwise: bool) -> bool {
        self.modes.get(&(true, mode)).copied().unwrap_or(otherwise)
    }
    pub fn shifted_tabs(&self) -> bool {
        self.tabs != tabs(self.cols)
    }
    /// What has begun and not ended: the next terminal needs it before the rest. None for
    /// one that is not kept; then the rest is not for it either.
    pub fn begun(&self) -> Option<&[u8]> {
        if self.cut { None } else { Some(&self.raw) }
    }

    /// A new window has been told everything.
    pub fn now_here(&mut self) {
        self.gone_by = self.cut;
    }
    /// What comes now is still the rest of an order that this window has never seen begin.
    pub fn strange(&self) -> bool {
        self.gone_by && self.cut
    }
    pub fn feed(&mut self, mut b: &[u8]) {
        // A book that is only lent (`lend`) also has the colours of cells that are not here.
        if !self.own && self.book.is_full() {
            self.sweep();
        }
        while let Some(&c) = b.first() {
            match self.state {
                State::Ground if self.raw.is_empty() => {
                    let n = plain(b);
                    if n > 0 {
                        self.text(&b[..n]);
                        b = &b[n..];
                        continue;
                    }
                    b = &b[1..];
                    match c {
                        0x1b => self.begin(State::Escape, c),
                        0x80.. => self.piece(c),
                        _ => self.control(c),
                    }
                }
                State::Ground => {
                    // The rest of a character, or something else after half of one.
                    if (0x80..0xc0).contains(&c) {
                        b = &b[1..];
                        self.piece(c);
                    } else {
                        self.raw.clear();
                        self.sign('\u{fffd}');
                    }
                }
                State::Words | State::Data => {
                    let words = self.state == State::Words;
                    let n =
                        b.iter().position(|c| matches!(c, 0x1b | 0x18 | 0x1a) || words && *c == 7).unwrap_or(b.len());
                    self.keep(&b[..n]);
                    b = &b[n..];
                    let Some(&c) = b.first() else { return };
                    b = &b[1..];
                    let whole = c == 7 || c == 0x1b;
                    self.state = State::Ground;
                    let raw = std::mem::take(&mut self.raw);
                    if whole && !std::mem::take(&mut self.cut) {
                        if words { self.words(&raw) } else { self.data(&raw) }
                    }
                    self.reuse(raw);
                    if c == 0x1b {
                        self.begin(State::Escape, c);
                    }
                }
                State::Escape | State::Order => {
                    b = &b[1..];
                    match c {
                        0x1b => self.begin(State::Escape, c),
                        0x18 | 0x1a => self.end(),
                        0..=0x1f => self.control(c),
                        0x7f.. => {}
                        _ => {
                            self.keep(&[c]);
                            if self.state == State::Escape {
                                self.after_escape(c)
                            } else if c >= 0x40 {
                                let raw = std::mem::take(&mut self.raw);
                                let cut = std::mem::take(&mut self.cut);
                                self.state = State::Ground;
                                if !cut {
                                    self.order(&raw);
                                }
                                self.reuse(raw);
                            }
                        }
                    }
                }
            }
        }
    }
    fn begin(&mut self, state: State, c: u8) {
        self.raw.clear();
        self.raw.push(c);
        (self.state, self.cut, self.gone_by) = (state, false, false);
    }
    fn end(&mut self) {
        self.raw.clear();
        (self.state, self.cut) = (State::Ground, false);
    }
    fn reuse(&mut self, mut raw: Vec<u8>) {
        if self.raw.is_empty() && raw.capacity() <= 1 << 16 {
            raw.clear();
            self.raw = raw;
        }
    }
    fn keep(&mut self, more: &[u8]) {
        let most = if self.state == State::Order { 1024 } else { LONG };
        if self.cut || self.raw.len() + more.len() > most {
            self.cut = true;
            self.raw = vec![];
        } else {
            self.raw.extend_from_slice(more);
        }
    }
    fn piece(&mut self, c: u8) {
        self.raw.push(c);
        match std::str::from_utf8(&self.raw) {
            Ok(s) => {
                let c = s.chars().next().unwrap_or('\u{fffd}');
                self.raw.clear();
                self.sign(c);
            }
            Err(e) if e.error_len().is_none() => {}
            Err(_) => {
                // What came before this one was the beginning of a character; this one may begin another.
                let again = self.raw.len() > 1;
                self.raw.clear();
                self.sign('\u{fffd}');
                if again {
                    self.piece(c);
                }
            }
        }
    }
    fn sweep(&mut self) {
        let Screen { main, alt, book, .. } = self;
        let pens = &mut [&mut main.pen, &mut alt.pen];
        let mut all: Vec<&mut Style> = vec![];
        all.extend(pens.iter_mut().map(|p| &mut **p));
        all.extend(main.saved.iter_mut().chain(alt.saved.iter_mut()).map(|s| &mut s.pen));
        book.sweep(main.rows.iter_mut().chain(alt.rows.iter_mut()).flat_map(|r| r.cells.iter_mut()), &mut all);
        self.worn = None;
    }
}
