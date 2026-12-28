//! Pictures in a terminal, as kitty's protocol for them has it: what was sent, kept as it
//! came, and where it stands. A picture that came by a file that is gone since, or by
//! shared memory, cannot be shown again; and of all of them the oldest go once they are
//! too many bytes.

use super::cells::{Row, number, order};
use super::screen::Screen;

/// For one terminal.
const MOST: usize = 32 << 20;
/// Of the cells a picture takes, in each direction. No terminal has more, and the cursor goes past every row.
const MOST_CELLS: usize = 4096;
/// Names for those whose program gave them none: no program counts this far.
const NAMELESS: u32 = 0x7a00_0000;

/// The words before the semicolon.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Words(Vec<(u8, i64)>);
impl Words {
    fn read(text: &[u8]) -> Words {
        let one = |part: &[u8]| {
            let [name, b'=', value @ ..] = part else { return None };
            let text = std::str::from_utf8(value).ok()?;
            Some((*name, text.parse().ok().or_else(|| text.bytes().next().filter(|_| text.len() == 1).map(i64::from))?))
        };
        Words(text.split(|c| *c == b',').filter_map(one).collect())
    }
    fn get(&self, name: u8) -> Option<i64> {
        self.0.iter().find(|w| w.0 == name).map(|w| w.1)
    }
    fn n(&self, name: u8) -> usize {
        self.get(name).unwrap_or(0).clamp(0, u32::MAX as i64) as usize
    }
    fn letter(&self, name: u8, otherwise: u8) -> u8 {
        self.get(name).map_or(otherwise, |v| v as u8)
    }
    /// Those of them, the way they were.
    fn write(&self, names: &[u8], out: &mut Vec<u8>) {
        for (name, value) in self.0.iter().filter(|w| names.contains(&w.0)) {
            out.extend_from_slice(&[b',', *name, b'=']);
            if matches!(name, b't' | b'o') {
                out.push(*value as u8);
            } else {
                out.extend_from_slice(value.to_string().as_bytes());
            }
        }
    }
}

struct Picture {
    id: u32,
    /// Another way of a program to name it.
    called: usize,
    alt: bool,
    size: (usize, usize),
    words: Words,
    data: Vec<Vec<u8>>,
}
impl Picture {
    fn bytes(&self) -> usize {
        self.data.iter().map(Vec::len).sum()
    }
}
struct Place {
    n: u32,
    id: u32,
    alt: bool,
    /// Seen through letters of its own in the text (yazi does so), not at a place.
    letters: bool,
    cells: (usize, usize),
    words: Words,
}

#[derive(Default)]
pub struct Pictures {
    all: Vec<Picture>,
    places: Vec<Place>,
    coming: Option<Picture>,
    nameless: u32,
    count: u32,
}

impl Pictures {
    /// Those on the screen of programs, when one goes for good.
    pub fn leave(&mut self) {
        self.all.retain(|p| !p.alt);
        self.places.retain(|p| !p.alt);
    }
}

/// The bytes of so many letters of base64.
fn plain(text: &[u8]) -> Vec<u8> {
    let six = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' | b'-' => 62,
        b'/' | b'_' => 63,
        _ => 64,
    };
    let mut out = vec![];
    for four in text.chunks(4) {
        let mut n = 0u32;
        let mut have = 0;
        for c in four.iter().map(|c| six(*c)).take_while(|c| *c < 64) {
            n = n << 6 | c as u32;
            have += 1;
        }
        n <<= 6 * (4 - have);
        out.extend_from_slice(&n.to_be_bytes()[1..][..(have as usize).saturating_sub(1)]);
    }
    out
}
/// How large a PNG is, from its first bytes.
fn png(head: &[u8]) -> Option<(usize, usize)> {
    let n = |at: usize| Some(u32::from_be_bytes(head.get(at..at + 4)?.try_into().ok()?) as usize);
    head.starts_with(b"\x89PNG").then_some(())?;
    Some((n(16)?, n(20)?))
}
fn first_of(path: &[u8]) -> Option<Vec<u8>> {
    use std::io::Read;
    use std::os::unix::ffi::OsStrExt;
    let path = std::path::Path::new(std::ffi::OsStr::from_bytes(path));
    // A pipe would never end.
    std::fs::metadata(path).ok().filter(|m| m.is_file())?;
    let mut head = vec![0; 24];
    std::fs::File::open(path).ok()?.read_exact(&mut head).ok()?;
    Some(head)
}
impl Picture {
    fn measure(&mut self) {
        let w = &self.words;
        self.size = (w.n(b's'), w.n(b'v'));
        if w.n(b'f') == 100 {
            let first = self.data.first().map_or(&[][..], |d| d);
            let head = if w.letter(b't', b'd') == b'd' {
                Some(plain(&first[..first.len().min(32)]))
            } else {
                first_of(&plain(first))
            };
            self.size = head.and_then(|h| png(&h)).unwrap_or_default();
        }
    }
    /// How many cells it takes, by its size and what the program asks for.
    fn cells(&self, words: &Words, dots: (usize, usize)) -> (usize, usize) {
        let (c, r) = (words.n(b'c'), words.n(b'r'));
        let (c, r) = (c.min(MOST_CELLS), r.min(MOST_CELLS));
        if c > 0 && r > 0 {
            return (c, r);
        }
        let (dx, dy) = (dots.0.max(1), dots.1.max(1));
        let part = |all: usize, from: usize, asked: usize| {
            if asked > 0 { asked } else { all.saturating_sub(from) }.min(1 << 20)
        };
        let (w, h) = (
            part(self.size.0, words.n(b'x'), words.n(b'w')).max(1),
            part(self.size.1, words.n(b'y'), words.n(b'h')).max(1),
        );
        let (c, r) = match (c, r) {
            (0, 0) => ((w + words.n(b'X').min(dx)).div_ceil(dx), (h + words.n(b'Y').min(dy)).div_ceil(dy)),
            (c, 0) => (c, (c * dx * h).div_ceil(w).div_ceil(dy)),
            (_, r) => ((r * dy * w).div_ceil(h).div_ceil(dx), r),
        };
        (c.min(MOST_CELLS), r.min(MOST_CELLS))
    }
}

#[cfg(test)]
pub fn cells_of(words: &str, dots: (usize, usize)) -> (usize, usize) {
    let words = Words::read(words.as_bytes());
    let mut p = Picture { id: 1, called: 0, alt: false, size: (0, 0), words: words.clone(), data: vec![] };
    p.measure();
    p.cells(&words, dots)
}

impl Screen {
    pub fn picture(&mut self, raw: &[u8], text: &[u8]) {
        let (words, data) =
            text.iter().position(|c| *c == b';').map_or((text, &b""[..]), |i| (&text[..i], &text[i + 1..]));
        let words = Words::read(words);
        let alt = self.on_alt;
        // The rest of one that comes in pieces says only whether there is more.
        if let Some(mut p) = self.pictures.coming.take() {
            p.data.push(data.to_vec());
            if words.n(b'm') == 1 {
                self.pictures.coming = Some(p);
            } else {
                self.arrived(p);
            }
            return;
        }
        match words.letter(b'a', b't') {
            b'q' => self.ask_picture(raw),
            b't' | b'T' => {
                let p = Picture {
                    id: words.n(b'i') as u32,
                    called: words.n(b'I'),
                    alt,
                    size: (0, 0),
                    words,
                    data: vec![data.to_vec()],
                };
                if p.words.n(b'm') == 1 { self.pictures.coming = Some(p) } else { self.arrived(p) }
            }
            b'p' => {
                let (id, called) = (words.n(b'i') as u32, words.n(b'I'));
                let of = self
                    .pictures
                    .all
                    .iter()
                    .rev()
                    .find(|p| p.alt == alt && if id > 0 { p.id == id } else { called > 0 && p.called == called });
                if let Some(id) = of.map(|p| p.id) {
                    self.stand(id, words);
                }
            }
            b'd' => self.take_away(&words),
            _ => {}
        }
    }
    fn arrived(&mut self, mut p: Picture) {
        p.measure();
        let shown = p.words.letter(b'a', b't') == b'T';
        let all = &mut self.pictures;
        if p.id == 0 {
            all.nameless += 1;
            p.id = NAMELESS + all.nameless;
        } else {
            // Ours, told by a terminal before.
            all.nameless = all.nameless.max(p.id.saturating_sub(NAMELESS));
            // The same name again is another picture, and the old one is gone.
            all.all.retain(|o| (o.id, o.alt) != (p.id, p.alt));
            all.places.retain(|o| (o.id, o.alt) != (p.id, p.alt));
        }
        let (id, words) = (p.id, p.words.clone());
        // Read once and gone: it moves the cursor, and that is all there is to remember.
        if matches!(p.words.letter(b't', b'd'), b't' | b's') {
            p.data.clear();
        }
        all.all.push(p);
        while all.all.len() > 1 && all.all.iter().map(Picture::bytes).sum::<usize>() > MOST {
            all.all.remove(0);
        }
        if shown {
            self.stand(id, words);
        }
    }
    fn stand(&mut self, id: u32, words: Words) {
        let (alt, dots) = (self.on_alt, self.dots);
        let Some(p) = self.pictures.all.iter().rev().find(|p| p.id == id && p.alt == alt) else { return };
        let cells = p.cells(&words, dots);
        let there = !p.data.is_empty();
        let (letters, which) = (words.n(b'U') == 1, words.n(b'p'));
        // It stands by another one: where that is, this one goes along by itself in Ghostty only.
        let by_another = words.get(b'P').is_some();
        let stays = words.n(b'C') == 1 || letters || by_another;
        if there && !by_another {
            let all = &mut self.pictures;
            if which > 0 || letters {
                all.places.retain(|o| (o.id, o.alt, o.words.n(b'p')) != (id, alt, which));
            }
            if all.places.len() > 1000 {
                self.forget_places();
            }
            let all = &mut self.pictures;
            all.count += 1;
            let n = all.count;
            all.places.push(Place { n, id, alt, letters, cells, words });
            if !letters {
                let g = self.g();
                let x = g.x as u16;
                g.rows[g.y].pictures.push((x, n));
            }
        }
        if !stays {
            self.past_it(cells.0, cells.1);
        }
    }
    fn take_away(&mut self, words: &Words) {
        let alt = self.on_alt;
        let kind = words.letter(b'd', b'a');
        let (x, y) = (self.grid().x, self.grid().y);
        let seen: Vec<(u32, usize, usize)> = self
            .grid()
            .rows
            .iter()
            .enumerate()
            .flat_map(|(y, r)| r.pictures.iter().map(move |(x, n)| (*n, *x as usize, y)))
            .collect();
        let covers = |p: &Place, cx: Option<usize>, cy: Option<usize>| {
            seen.iter().any(|(n, x, y)| {
                *n == p.n
                    && cx.is_none_or(|c| (*x..x + p.cells.0).contains(&c))
                    && cy.is_none_or(|c| (*y..y + p.cells.1).contains(&c))
            })
        };
        let (id, which) = (words.n(b'i') as u32, words.n(b'p'));
        let called = self
            .pictures
            .all
            .iter()
            .rev()
            .find(|p| p.alt == alt && p.called > 0 && p.called == words.n(b'I'))
            .map(|p| p.id);
        let (cx, cy) = (words.n(b'x').wrapping_sub(1), words.n(b'y').wrapping_sub(1));
        let goes = |p: &Place| match kind.to_ascii_lowercase() {
            b'a' => !p.letters && covers(p, None, None),
            b'i' => p.id == id && (which == 0 || p.words.n(b'p') == which),
            b'n' => Some(p.id) == called && (which == 0 || p.words.n(b'p') == which),
            b'c' => covers(p, Some(x), Some(y)),
            b'p' => covers(p, Some(cx), Some(cy)),
            b'q' => covers(p, Some(cx), Some(cy)) && p.words.get(b'z').unwrap_or(0) == words.get(b'z').unwrap_or(0),
            b'x' => covers(p, Some(cx), None),
            b'y' => covers(p, None, Some(cy)),
            b'z' => covers(p, None, None) && p.words.get(b'z').unwrap_or(0) == words.get(b'z').unwrap_or(0),
            b'r' => (words.n(b'x')..=words.n(b'y')).contains(&(p.id as usize)),
            _ => false,
        };
        let mut without = vec![];
        self.pictures.places.retain(|p| {
            let goes = p.alt == alt && goes(p);
            if goes {
                without.push(p.id);
            }
            !goes
        });
        // A capital letter says that the picture itself is not needed any more.
        if kind.is_ascii_uppercase() {
            match kind {
                b'I' => without.push(id),
                b'N' => without.extend(called),
                _ => {}
            }
            let Self { pictures: Pictures { all, places, .. }, .. } = self;
            all.retain(|p| {
                p.alt != alt || !without.contains(&p.id) || places.iter().any(|o| (o.id, o.alt) == (p.id, p.alt))
            });
        }
    }
    /// Those whose row has gone, by being cleared or by being too long ago.
    pub fn forget_places(&mut self) {
        let mut used: Vec<u32> =
            self.main.rows.iter().chain(&self.alt.rows).flat_map(|r: &Row| r.pictures.iter().map(|p| p.1)).collect();
        for (bytes, _) in self.past.lines().filter(|l| l.1.pictures) {
            marks(bytes, &mut |_| {}, &mut |_, n| used.push(n));
        }
        used.sort();
        let Pictures { all, places, .. } = &mut self.pictures;
        places.retain(|p| p.letters || used.binary_search(&p.n).is_ok());
        for row in self.main.rows.iter_mut().chain(&mut self.alt.rows) {
            row.pictures.retain(|r| places.iter().any(|p| p.n == r.1));
        }
        all.retain(|p| p.id <= NAMELESS || places.iter().any(|o| (o.id, o.alt) == (p.id, p.alt)));
        self.pictures.nameless = self.pictures.all.iter().map(|p| p.id.saturating_sub(NAMELESS)).max().unwrap_or(0);
    }

    /// Everything that was sent for this screen, and what is seen through letters.
    pub fn send_pictures(&self, alt: bool, out: &mut Vec<u8>) {
        for p in self.pictures.all.iter().filter(|p| p.alt == alt && !p.data.is_empty()) {
            for (i, data) in p.data.iter().enumerate() {
                if i == 0 {
                    out.extend_from_slice(b"\x1b_Ga=t,q=2,i=");
                    number(out, p.id as usize);
                    p.words.write(b"Iftsvo", out);
                    out.push(b',');
                } else {
                    out.extend_from_slice(b"\x1b_Gq=2,");
                }
                out.extend_from_slice(if i + 1 < p.data.len() { b"m=1;" } else { b"m=0;" });
                out.extend_from_slice(data);
                out.extend_from_slice(b"\x1b\\");
            }
        }
        self.pictures.places.iter().filter(|p| p.alt == alt && p.letters).for_each(|p| p.write(out));
        // One that is still coming.
        if let Some(p) = self.pictures.coming.as_ref().filter(|p| p.alt == alt) {
            for (i, data) in p.data.iter().enumerate() {
                out.extend_from_slice(b"\x1b_Gm=1");
                if i == 0 {
                    p.words.write(b"aqiIpftsvocrxywhXYzCU", out);
                }
                out.push(b';');
                out.extend_from_slice(data);
                out.extend_from_slice(b"\x1b\\");
            }
        }
    }
    /// The marks in a line become the pictures.
    pub fn with_pictures(&self, line: &[u8], out: &mut Vec<u8>) {
        let out = std::cell::RefCell::new(out);
        marks(line, &mut |b| out.borrow_mut().extend_from_slice(b), &mut |x, n| {
            if let Some(p) = self.pictures.places.iter().find(|p| p.n == n) {
                let out = &mut out.borrow_mut();
                order(out, (x as usize).min(self.cols - 1), b'C');
                p.write(out);
                out.push(b'\r');
            }
        });
    }
}
impl Place {
    fn write(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(b"\x1b_Ga=p,q=2,C=1,i=");
        number(out, self.id as usize);
        self.words.write(b"pcrxywhXYzU", out);
        out.extend_from_slice(b"\x1b\\");
    }
}

/// Where a picture stands is written before its line as `ESC _ w COLUMN;N ESC \`.
pub fn mark(x: u16, n: u32, out: &mut Vec<u8>) {
    out.extend_from_slice(b"\x1b_w");
    number(out, x as usize);
    out.push(b';');
    number(out, n as usize);
    out.extend_from_slice(b"\x1b\\");
}
fn marks(mut line: &[u8], text: &mut dyn FnMut(&[u8]), each: &mut dyn FnMut(u16, u32)) {
    while let Some(i) = line.windows(3).position(|w| w == b"\x1b_w") {
        text(&line[..i]);
        line = &line[i + 3..];
        let mut next = || {
            let n = line.iter().take_while(|c| c.is_ascii_digit()).count();
            let is = line[..n].iter().fold(0u32, |n, c| n.wrapping_mul(10).wrapping_add((c - b'0') as u32));
            line = line.get(n + 1..).unwrap_or_default();
            is
        };
        let x = next() as u16;
        let n = next();
        each(x, n);
        line = line.get(1..).unwrap_or_default();
    }
    text(line);
}
