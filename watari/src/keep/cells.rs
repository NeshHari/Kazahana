//! What the picture of a terminal is made of: cells with a style each, rows of them, and
//! the lines that have gone up out of sight, already written as a terminal reads them.

use std::collections::{HashMap, VecDeque};
use std::hash::{BuildHasherDefault, Hasher};

/// A character, or what stands in the place of one. 0 is a cell nothing was written to.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Cell {
    pub what: u32,
    pub style: u32,
}
/// The first and the second half of a character two cells wide.
pub const WIDE: u32 = 1 << 21;
pub const SECOND: u32 = 1 << 22;
/// Several signs in one cell: the rest is the number of the cluster.
pub const CLUSTER: u32 = 1 << 23;
/// The last cell of a row, left free as the wide character did not fit: it is in the next row.
pub const LEFT_FREE: u32 = 1 << 24;
const SIGN: u32 = WIDE - 1;

impl Cell {
    pub fn shows(self) -> bool {
        self.what != 0 && self.what & (SECOND | LEFT_FREE) == 0
    }
}

pub const BOLD: u16 = 1;
pub const FAINT: u16 = 2;
pub const ITALIC: u16 = 4;
pub const BLINK: u16 = 8;
pub const INVERSE: u16 = 16;
pub const HIDDEN: u16 = 32;
pub const STRUCK: u16 = 64;
pub const OVERLINE: u16 = 128;
/// Which underline, 1 to 5, begins at this bit.
pub const UNDER: u16 = 256;
const LOOKS: [(u16, &[u8]); 8] = [
    (BOLD, b";1"),
    (FAINT, b";2"),
    (ITALIC, b";3"),
    (BLINK, b";5"),
    (INVERSE, b";7"),
    (HIDDEN, b";8"),
    (STRUCK, b";9"),
    (OVERLINE, b";53"),
];

/// A colour is 0 for the terminal's own, one of its 256, or a mixture.
pub const PALETTE: u32 = 1 << 24;
pub const MIXED: u32 = 2 << 24;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub struct Style {
    pub fg: u32,
    pub bg: u32,
    pub under: u32,
    pub looks: u16,
    pub link: u32,
}

/// Quick, and good enough for a few hundred styles that nobody chooses to be slow.
#[derive(Default)]
pub struct Quick(u64);
impl Hasher for Quick {
    fn finish(&self) -> u64 {
        self.0 ^ self.0 >> 29
    }
    fn write(&mut self, bytes: &[u8]) {
        bytes.iter().for_each(|b| self.write_u32(*b as u32));
    }
    fn write_u16(&mut self, n: u16) {
        self.write_u32(n as u32);
    }
    fn write_u32(&mut self, n: u32) {
        self.0 = (self.0.rotate_left(5) ^ n as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }
}

/// Every style, link and cluster there is once, and the cells have its number.
pub struct Book {
    pub styles: Vec<Style>,
    by: HashMap<Style, u32, BuildHasherDefault<Quick>>,
    /// As it came: its settings, a semicolon, the address.
    pub links: Vec<Box<[u8]>>,
    pub clusters: Vec<Box<str>>,
    /// When what nobody uses any more is thrown out.
    pub full: usize,
}
const FULL: usize = 4096;

impl Book {
    pub fn new() -> Book {
        let mut b =
            Book { styles: vec![], by: HashMap::default(), links: vec![Box::default()], clusters: vec![], full: FULL };
        b.style(Style::default());
        b
    }
    pub fn style(&mut self, s: Style) -> u32 {
        *self.by.entry(s).or_insert_with(|| {
            self.styles.push(s);
            self.styles.len() as u32 - 1
        })
    }
    pub fn link(&mut self, link: &[u8]) -> u32 {
        // The one of a moment ago: programs write a link again for each piece of text.
        if let Some(i) = self.links.iter().rposition(|l| **l == *link) {
            return i as u32;
        }
        self.links.push(link.into());
        self.links.len() as u32 - 1
    }
    pub fn cluster(&mut self, text: &str) -> u32 {
        self.clusters.push(text.into());
        CLUSTER | (self.clusters.len() as u32 - 1)
    }
    pub fn text(&self, cell: Cell, to: &mut String) {
        if cell.what & CLUSTER != 0 {
            to.push_str(self.clusters.get((cell.what & SIGN) as usize).map_or(" ", |c| c));
        } else {
            to.push(char::from_u32(cell.what & SIGN).unwrap_or(' '));
        }
    }
    pub fn is_full(&self) -> bool {
        self.styles.len() + self.links.len() + self.clusters.len() > self.full
    }
    /// Begins anew with what is still in some cell.
    pub fn sweep<'a>(&mut self, cells: impl Iterator<Item = &'a mut Cell>, pens: &mut [&mut Style]) {
        let mut new = Book::new();
        let mut moved: HashMap<u32, u32> = HashMap::from([(0, 0)]);
        let over = |old: &Book, new: &mut Book, mut s: Style| {
            if s.link != 0 {
                s.link = new.link(&old.links[s.link as usize]);
            }
            s
        };
        for cell in cells {
            cell.style = *moved.entry(cell.style).or_insert_with(|| {
                let s = over(self, &mut new, self.styles[cell.style as usize]);
                new.style(s)
            });
            if cell.what & CLUSTER != 0 {
                let kept = new.cluster(&self.clusters[(cell.what & SIGN) as usize]);
                cell.what = cell.what & !(CLUSTER | SIGN) | kept;
            }
        }
        for pen in pens {
            **pen = over(self, &mut new, **pen);
        }
        new.full = FULL.max(2 * (new.styles.len() + new.links.len() + new.clusters.len())).min(SIGN as usize);
        *self = new;
    }

    /// How to have this style, from whatever there was.
    pub fn wear(s: Style, out: &mut Vec<u8>) {
        out.extend_from_slice(b"\x1b[0");
        for (flag, how) in LOOKS {
            if s.looks & flag != 0 {
                out.extend_from_slice(how);
            }
        }
        if s.looks / UNDER != 0 {
            out.extend_from_slice(b";4:");
            number(out, (s.looks / UNDER) as usize);
        }
        for (what, c) in [(b";38", s.fg), (b";48", s.bg), (b";58", s.under)] {
            let part = |i: u32| (c >> (8 * i) & 255) as usize;
            if c & MIXED != 0 {
                out.extend_from_slice(what);
                out.extend_from_slice(b";2");
                for i in [2, 1, 0] {
                    out.push(b';');
                    number(out, part(i));
                }
            } else if c & PALETTE != 0 {
                out.extend_from_slice(what);
                out.extend_from_slice(b";5;");
                number(out, part(0));
            }
        }
        out.push(b'm');
    }
    fn change(&self, from: u32, to: u32, out: &mut Vec<u8>) {
        let (old, new) = (self.styles[from as usize], self.styles[to as usize]);
        if (Style { link: 0, ..old }) != (Style { link: 0, ..new }) {
            Book::wear(new, out);
        }
        if old.link != new.link {
            self.open(new.link, out);
        }
    }
    pub fn open(&self, link: u32, out: &mut Vec<u8>) {
        out.extend_from_slice(b"\x1b]8;");
        out.extend_from_slice(if link == 0 { b";" } else { &self.links[link as usize] });
        out.extend_from_slice(b"\x1b\\");
    }

    /// A row as a terminal reads it, in the plain style before and after. What was never
    /// written to is so again at the end of it (`tail` says what ground it has); before other
    /// text, or if the line goes on after it, it is spaces, which find their place in a
    /// window of another width too.
    pub fn write(&self, row: &Row, out: &mut Vec<u8>) {
        let cells = &row.cells;
        let end = if row.on { cells.len() } else { self.end(&cells[..cells.len() - self.tail(row).cells as usize]) };
        let (mut i, mut pen) = (0, 0);
        while i < end {
            let c = cells[i];
            if c.what & LEFT_FREE != 0 && i + 1 == end {
                // For the wide character to find.
                break;
            }
            if !c.shows() && c.what & SECOND == 0 {
                if pen != c.style {
                    self.change(pen, c.style, out);
                    pen = c.style;
                }
                out.push(b' ');
                i += 1;
                continue;
            }
            if pen != c.style {
                self.change(pen, c.style, out);
                pen = c.style;
            }
            if c.what < 128 {
                let n = cells[i..end].iter().take_while(|d| d.style == c.style && d.what.wrapping_sub(1) < 127).count();
                out.extend(cells[i..i + n].iter().map(|d| d.what as u8));
                i += n;
                continue;
            }
            i += 1;
            if c.what & CLUSTER != 0 {
                out.extend_from_slice(self.clusters[(c.what & SIGN) as usize].as_bytes());
            } else {
                out.extend_from_slice(char::from_u32(c.what & SIGN).unwrap_or(' ').encode_utf8(&mut [0; 4]).as_bytes());
            }
            if c.what & WIDE != 0 {
                i += 1;
            }
        }
        if pen != 0 {
            self.change(pen, 0, out);
        }
    }
    /// What is free at the end of a row and has a ground.
    fn tail(&self, row: &Row) -> Tail {
        let last = row.cells[row.cells.len() - 1];
        let ground = self.styles[last.style as usize].bg;
        if row.on || last.what != 0 || ground == 0 {
            return Tail::default();
        }
        let cells = row.cells.iter().rev().take_while(|c| **c == last).count();
        let before = row.cells.len() - cells;
        Tail { after: (before - self.end(&row.cells[..before])) as u16, cells: cells as u16, ground }
    }
    /// Where a row ends that is free afterwards, without a ground.
    fn end(&self, cells: &[Cell]) -> usize {
        let bare = Cell::default();
        cells
            .iter()
            .rposition(|c| *c != bare && (c.shows() || c.what & SECOND != 0 || self.styles[c.style as usize].bg != 0))
            .map_or(0, |i| i + 1)
    }
    /// Where one stands, and only this one.
    pub fn write_one(&self, cell: Cell, out: &mut Vec<u8>) {
        self.change(0, cell.style, out);
        let mut text = String::new();
        self.text(cell, &mut text);
        out.extend_from_slice(text.as_bytes());
        self.change(cell.style, 0, out);
    }
}

pub fn number(out: &mut Vec<u8>, n: usize) {
    if n > 9 {
        number(out, n / 10);
    }
    out.push(b'0' + (n % 10) as u8);
}
/// `CSI n X`, and nothing for none.
pub fn order(out: &mut Vec<u8>, n: usize, what: u8) {
    if n > 0 {
        out.extend_from_slice(b"\x1b[");
        if n > 1 {
            number(out, n);
        }
        out.push(what);
    }
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Row {
    pub cells: Vec<Cell>,
    /// The line goes on in the next row, as it was too long for this one.
    pub on: bool,
    /// What the shell said begins here.
    pub mark: Mark,
    /// Pictures whose upper left corner is in this row: the column, and which.
    pub pictures: Vec<(u16, u32)>,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mark {
    #[default]
    None,
    Prompt,
    More,
}
impl Row {
    pub fn new(cols: usize) -> Row {
        Row { cells: vec![Cell::default(); cols], ..Row::default() }
    }
    pub fn clear(&mut self, with: Cell) {
        self.cells.fill(with);
        (self.on, self.mark) = (false, Mark::None);
        self.pictures.clear();
    }
}

/// A line that has gone up out of sight.
#[derive(Clone, PartialEq, Debug)]
pub struct Line {
    pub bytes: Vec<u8>,
    pub about: About,
}
/// Free cells with a ground of their own, so many after the text.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Tail {
    pub after: u16,
    pub cells: u16,
    pub ground: u32,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct About {
    /// Goes on in the next one, if there is something to be seen in that one. A prompt
    /// begins anew, and so does one with a picture, which has to be put there before the text.
    pub on: bool,
    pub begins: bool,
    pub mark: Mark,
    pub pictures: bool,
    /// Its first cell has a ground of its own.
    pub ground: bool,
    /// Its last cell is free, as a wide character did not fit.
    pub free: bool,
    /// Its first cell is such a one, or was one before a sign that made it narrow.
    pub wide: bool,
    pub tail: Tail,
    /// How wide the window was.
    pub cols: u16,
}
impl About {
    /// Whether `next` is the same line, broken where the window ended.
    pub fn joins(&self, next: &About) -> bool {
        self.on && next.begins && (next.wide || !self.free)
    }
}
pub fn about(book: &Book, row: &Row) -> About {
    let (first, last) = (row.cells[0], row.cells[row.cells.len() - 1]);
    About {
        cols: row.cells.len() as u16,
        ground: book.styles[first.style as usize].bg != 0,
        wide: first.what & WIDE != 0
            || first.what & CLUSTER != 0 && book.clusters[(first.what & SIGN) as usize].ends_with('\u{fe0e}'),
        free: last.what & LEFT_FREE != 0,
        tail: book.tail(row),
        on: row.on,
        begins: row.pictures.is_empty() && row.mark == Mark::None && row.cells.iter().any(|c| c.shows()),
        mark: row.mark,
        pictures: !row.pictures.is_empty(),
    }
}

#[derive(Default)]
struct Sheet {
    bytes: Vec<u8>,
    lines: Vec<(u32, About)>,
}
const SHEET: usize = 1 << 16;

/// The lines before the screen, as many as go into so many bytes. In memory only: this
/// may be a password somebody typed in the wrong place.
pub struct Past {
    sheets: VecDeque<Sheet>,
    limit: usize,
    /// How many ever went up.
    pub count: u64,
}
impl Past {
    pub fn new(limit: usize) -> Past {
        Past { sheets: VecDeque::new(), limit, count: 0 }
    }
    pub fn clear(&mut self) {
        self.sheets.clear();
    }
    pub fn push(&mut self, about: About, write: impl FnOnce(&mut Vec<u8>)) {
        self.count += 1;
        if self.sheets.back().is_none_or(|s| s.bytes.len() >= SHEET || s.lines.len() >= SHEET / 8) {
            let mut new = Sheet::default();
            if self.sheets.len() * SHEET >= self.limit {
                new = self.sheets.pop_front().unwrap_or_default();
                new.bytes.clear();
                new.bytes.shrink_to(2 * SHEET);
                new.lines.clear();
            }
            self.sheets.push_back(new);
        }
        let sheet = self.sheets.back_mut().unwrap();
        write(&mut sheet.bytes);
        sheet.lines.push((sheet.bytes.len() as u32, about));
    }
    /// The last one comes back.
    pub fn pop(&mut self) -> Option<Line> {
        while self.sheets.back().is_some_and(|s| s.lines.is_empty()) {
            self.sheets.pop_back();
        }
        let sheet = self.sheets.back_mut()?;
        let (_, about) = sheet.lines.pop()?;
        let from = sheet.lines.last().map_or(0, |l| l.0) as usize;
        self.count -= 1;
        Some(Line { bytes: sheet.bytes.split_off(from), about })
    }
    pub fn lines(&self) -> impl Iterator<Item = (&[u8], About)> {
        self.sheets.iter().flat_map(|s| {
            s.lines.iter().enumerate().map(|(i, (end, about))| {
                let from = if i == 0 { 0 } else { s.lines[i - 1].0 as usize };
                (&s.bytes[from..*end as usize], *about)
            })
        })
    }
    /// Whether the last one goes on in what comes after it.
    pub fn lines_go_on(&self) -> bool {
        self.sheets.iter().rev().find_map(|s| s.lines.last()).is_some_and(|l| l.1.on)
    }
    /// What comes next is another line.
    pub fn break_off(&mut self) {
        if let Some(last) = self.sheets.iter_mut().rev().find_map(|s| s.lines.last_mut()) {
            last.1.on = false;
        }
    }
    /// Whether one of the last few is from a window of another width.
    pub fn others(&self, few: usize, cols: usize) -> bool {
        self.sheets.iter().rev().flat_map(|s| s.lines.iter().rev()).take(few).any(|l| l.1.cols as usize != cols)
    }
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.sheets.iter().map(|s| s.lines.len()).sum()
    }
}
