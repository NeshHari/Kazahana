//! Writing: from a text and how it should look to letters in their places. cosmic-text
//! shapes and breaks it (every script, both directions, faces that stand in); the letters
//! are painted here, since the theme's face is asked for its softness, which it does not know.
use crate::{
    look::{Look, Tone},
    paint::{Glyph, Letter, Pixels, Set},
};
use cosmic_text::{
    Align, Attrs, AttrsList, BufferLine, CacheKey, CacheKeyFlags, Ellipsize, Family, FeatureTag, FontFeatures,
    FontSystem, Hinting, LineEnding, Metrics, Shaping, Style, Weight, Wrap,
};
use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
    ops::Range,
    sync::Arc,
};
use swash::{
    FontRef,
    scale::{Render, ScaleContext, Source, StrikeWith, image::Content},
    zeno::{Angle, Format, Transform, Vector},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    Text,
    Display,
    Figures,
    Mono,
}

/// So many bytes of text are kept laid out, at some hundred bytes of memory for each.
const HELD: usize = 200_000;

/// How a stretch of text looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hand {
    pub face: Face,
    pub weight: u16,
    pub italic: bool,
    pub tone: Tone,
    /** Against the line's size. */
    pub size: f32,
}
impl Hand {
    pub const fn new(face: Face, weight: u16, tone: Tone) -> Hand {
        Hand { face, weight, italic: false, tone, size: 1.0 }
    }
}

/// A letter's place in a line, or that of a few that cannot be told apart.
#[derive(Clone, Debug)]
pub struct Cluster {
    pub at: Range<usize>,
    pub x: f32,
    pub w: f32,
    pub rtl: bool,
}
#[derive(Debug)]
pub struct Row {
    /// Its bytes, up to where the next one begins.
    pub at: Range<usize>,
    pub top: f32,
    /// The foot of its letters, from the top of the whole.
    pub foot: f32,
    pub width: f32,
    pub letters: Vec<Cluster>,
    pub set: Arc<Set>,
}
/// Text laid out. Lengths are the window's own; only `Set` knows the screen's pixels.
#[derive(Debug)]
pub struct Laid {
    pub rows: Vec<Row>,
    pub height: f32,
    pub line: f32,
    pub len: usize,
    pub rtl: bool,
}

impl Laid {
    pub fn row_of(&self, at: usize) -> usize {
        self.rows.iter().rposition(|r| r.at.start <= at).unwrap_or(0)
    }
    /// Where a caret stands in its row.
    pub fn x_of(&self, row: usize, at: usize) -> f32 {
        let r = &self.rows[row];
        for c in &r.letters {
            if c.at.contains(&at) {
                let part =
                    if at == c.at.start { 0.0 } else { (at - c.at.start) as f32 / (c.at.end - c.at.start) as f32 };
                return if c.rtl { c.x + c.w * (1.0 - part) } else { c.x + c.w * part };
            }
        }
        // Behind the last one in order, which may be the leftmost.
        match r.letters.iter().filter(|c| c.at.end <= at).max_by_key(|c| c.at.end) {
            Some(c) => {
                if c.rtl {
                    c.x
                } else {
                    c.x + c.w
                }
            }
            None => r.letters.first().map_or(0.0, |c| if c.rtl { c.x + c.w } else { c.x }),
        }
    }
    /// The byte nearest to a place in a row.
    pub fn at_x(&self, row: usize, x: f32) -> usize {
        let r = &self.rows[row];
        let Some(c) = r.letters.iter().min_by(|a, b| off(a, x).total_cmp(&off(b, x))) else { return r.at.start };
        let left = x < c.x + c.w / 2.0;
        let at = if left != c.rtl { c.at.start } else { c.at.end };
        // The end of a broken row is the start of the next: stay on this side of the space.
        if row + 1 < self.rows.len() && at >= r.at.end {
            r.letters.iter().map(|c| c.at.start).max().unwrap_or(r.at.start)
        } else {
            at
        }
    }
    /// The stretches that some bytes take up in a row, left and width.
    pub fn stretches(&self, row: usize, of: &Range<usize>) -> Vec<(f32, f32)> {
        let mut out: Vec<(f32, f32)> = vec![];
        for c in &self.rows[row].letters {
            let (a, b) = (of.start.max(c.at.start), of.end.min(c.at.end));
            if a >= b {
                continue;
            }
            let n = (c.at.end - c.at.start) as f32;
            let (p, q) = ((a - c.at.start) as f32 / n, (b - c.at.start) as f32 / n);
            let (x, w) = if c.rtl { (c.x + c.w * (1.0 - q), c.w * (q - p)) } else { (c.x + c.w * p, c.w * (q - p)) };
            match out.last_mut() {
                Some(l) if (l.0 + l.1 - x).abs() < 0.6 => l.1 = x + w - l.0,
                _ => out.push((x, w)),
            }
        }
        out
    }
    pub fn width(&self) -> f32 {
        self.rows.iter().map(|r| r.width).fold(0.0, f32::max)
    }
}
fn fonts() -> FontSystem {
    let mut f = FontSystem::new();
    // Where there is no fontconfig, as in the tests, they are said to be somewhere.
    if let Some(d) = std::env::var_os("UTAKATA_FONTS") {
        f.db_mut().load_fonts_dir(d);
    }
    #[cfg(test)]
    if let Some(h) = std::env::var_os("HOME") {
        f.db_mut().load_fonts_dir(std::path::Path::new(&h).join("island-tools/share/fonts"));
    }
    f
}
fn off(c: &Cluster, x: f32) -> f32 {
    if x < c.x { c.x - x } else { (x - c.x - c.w).max(0.0) }
}

/// Everything that decides how a text comes out.
#[derive(Clone, Copy)]
pub struct Wish<'a> {
    pub text: &'a str,
    pub hands: &'a [(Range<usize>, Hand)],
    pub base: Hand,
    pub size: f32,
    pub line: f32,
    pub width: Option<f32>,
    pub cut: bool,
    /// So many bytes, a number and its point, stand before the text: it begins that far in, in every row.
    pub hang: Option<(usize, f32)>,
}

/// So far may a number of three digits stand out to the left, for its point to be under the others.
const OUT: f32 = 10.5;

pub struct Words {
    fonts: FontSystem,
    scaler: ScaleContext,
    glyphs: HashMap<(CacheKey, Face), Option<Arc<Glyph>>>,
    laid: HashMap<u64, (Arc<Laid>, u64)>,
    turn: u64,
    faces: [String; 4],
    /// The weights each face has a file for.
    weights: [Vec<u16>; 4],
    weight: u16,
    body: u16,
    grow: f32,
    spacing: f32,
    axes: [Vec<([u8; 4], f32)>; 4],
    pub scale: f32,
    pub pictures: crate::pictures::Pictures,
}

/// Where Japanese, Chinese and Korean letters stand: no display face of a theme has them.
fn eastern(text: &str) -> Vec<Range<usize>> {
    let mut found: Vec<Range<usize>> = vec![];
    for (at, c) in text.char_indices().filter(|(_, c)| matches!(*c, '\u{3000}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ffef}')) {
        match found.last_mut() { Some(f) if f.end == at => f.end += c.len_utf8(), _ => found.push(at..at + c.len_utf8()) }
    }
    found
}

/// The weight there is a file for that comes nearest, the bolder one of two: cosmic-text takes another font altogether
/// when the very weight is missing. One file alone may be a variable font, which has them all.
fn near(there: &[u16], want: u16) -> u16 {
    if there.len() < 2 {
        want
    } else {
        there.iter().copied().min_by_key(|w| (w.abs_diff(want), u16::MAX - w)).unwrap_or(want)
    }
}

impl Words {
    /// Reads which faces there are. This takes a while, once.
    pub fn new(look: &Look) -> Words {
        let mut w = Words {
            fonts: fonts(),
            scaler: ScaleContext::new(),
            glyphs: HashMap::new(),
            laid: HashMap::new(),
            turn: 0,
            faces: Default::default(),
            weights: Default::default(),
            weight: 500,
            body: 400,
            grow: 1.0,
            spacing: 0.0,
            axes: Default::default(),
            scale: 1.0,
            pictures: Default::default(),
        };
        w.dress(look);
        w
    }
    /// Puts the owner's own font in the place of the text's. One that is not there is told of,
    /// and the desktop's stays.
    pub fn wear(&mut self, look: &mut Look, own: Option<&str>) -> Option<String> {
        let want = own?.trim();
        let there = self
            .fonts
            .db()
            .faces()
            .flat_map(|f| &f.families)
            .find(|(name, _)| name.eq_ignore_ascii_case(want))
            .map(|f| f.0.clone());
        match there {
            Some(name) => {
                (look.text, look.body) = (name, 400);
                None
            }
            None => Some(format!("The font {want} is not installed, so it stays with {}", look.text)),
        }
    }
    /// The theme's faces. One that is not there is said, since another would be put in its place.
    pub fn dress(&mut self, look: &Look) {
        self.faces = [&look.text, &look.display, &look.figures, &look.mono].map(|want| {
            let has = |n: &str| self.fonts.db().faces().any(|f| f.families.iter().any(|(name, _)| name == n));
            // The same face as one file for all weights carries that in its name.
            let variable = format!("{want} Variable");
            if has(want) {
                want.clone()
            } else if has(&variable) {
                variable
            } else {
                eprintln!("utakata: the face \"{want}\" is not installed");
                want.clone()
            }
        });
        self.weights = self.faces.each_ref().map(|want| {
            let files = self.fonts.db().faces().filter(|f| f.style == Style::Normal);
            files.filter(|f| f.families.iter().any(|(name, _)| name == want)).map(|f| f.weight.0).collect()
        });
        (self.weight, self.axes) = (look.weight, look.axes.clone());
        (self.body, self.grow, self.spacing) = (look.body, look.grow, look.spacing);
        self.laid.clear();
        self.glyphs.clear();
    }
    pub fn scale(&mut self, scale: f32) {
        self.scale = scale;
    }

    /// Once a picture: what was not used for a while is let go.
    pub fn turn(&mut self) {
        self.turn += 1;
        // Every letter typed leaves the whole line behind as it was, which may be a very long one.
        if self.laid.len() > 1500 || self.laid.values().map(|l| l.0.len).sum::<usize>() > HELD {
            let t = self.turn;
            self.laid.retain(|_, l| l.1 + 2 > t);
        }
        if self.glyphs.len() > 6000 {
            self.glyphs.clear();
            self.laid.clear();
        }
    }

    /// The window was put away. Every letter typed leaves the whole line behind as it was, so only
    /// what the last picture showed stays: with that it opens at once.
    pub fn rest(&mut self) {
        let t = self.turn;
        self.laid.retain(|_, l| l.1 == t);
        self.laid.shrink_to_fit();
    }

    /// One line of one kind, as names and hints are.
    pub fn label(&mut self, text: &str, hand: Hand, size: f32, width: Option<f32>) -> Arc<Laid> {
        self.lay(Wish { text, hands: &[], base: hand, size, line: (size * 1.4).round(), width, cut: true, hang: None })
    }

    pub fn lay(&mut self, w: Wish) -> Arc<Laid> {
        let mut h = DefaultHasher::new();
        w.text.hash(&mut h);
        for (at, hand) in w.hands.iter().map(|(a, h)| (a.clone(), h)).chain([(0..0, &w.base)]) {
            (at, hand.face, hand.weight, hand.italic, hand.tone, hand.size.to_bits()).hash(&mut h);
        }
        (
            self.scale.to_bits(),
            w.size.to_bits(),
            w.line.to_bits(),
            w.width.map(f32::to_bits),
            w.cut,
            w.hang.map(|h| (h.0, h.1.to_bits())),
        )
            .hash(&mut h);
        let name = h.finish();
        if let Some(l) = self.laid.get_mut(&name) {
            l.1 = self.turn;
            return l.0.clone();
        }
        let l = Arc::new(self.make(w));
        self.laid.insert(name, (l.clone(), self.turn));
        l
    }

    fn make(&mut self, w: Wish) -> Laid {
        let (faces, weights) = (self.faces.clone(), self.weights.clone());
        let (heading, body, grow, spacing) = (self.weight, self.body, self.grow, self.spacing);
        let attrs = |h: &Hand, i: usize| {
            let mut f = FontFeatures::new();
            // Numbers under each other stand under each other.
            if h.face != Face::Mono {
                f.enable(FeatureTag::new(b"tnum"));
            }
            if h.face == Face::Mono {
                f.disable(FeatureTag::CONTEXTUAL_LIGATURES);
                f.disable(FeatureTag::STANDARD_LIGATURES);
            }
            let a = Attrs::new()
                .family(Family::Name(&faces[h.face as usize]))
                .weight(Weight(near(
                    &weights[h.face as usize],
                    match h.face {
                        Face::Display => heading,
                        Face::Text => h.weight + body - 400,
                        _ => h.weight,
                    },
                )))
                .metadata(i)
                .font_features(f)
                .style(if h.italic { Style::Italic } else { Style::Normal })
                .cache_key_flags(CacheKeyFlags::DISABLE_HINTING);
            let (a, size) =
                if h.face == Face::Display { (a.letter_spacing(spacing), h.size * grow) } else { (a, h.size) };
            if size == 1.0 { a } else { a.metrics(Metrics::new(w.size * size, w.line)) }
        };
        let mut list = AttrsList::new(&attrs(&w.base, 0));
        // The plain parts are said as well: cosmic-text compares only what is on the list, and would give a comma right
        // behind a word the face of that word.
        if !w.hands.is_empty() && !w.text.is_empty() {
            list.add_span(0..w.text.len(), &attrs(&w.base, 0));
        }
        for (i, (at, hand)) in w.hands.iter().enumerate() {
            if !at.is_empty() {
                list.add_span(at.clone(), &attrs(hand, i + 1));
            }
        }
        // The heading's face has one weight and calls it usual, but it is a heavy one. What another face has to stand in for is as heavy.
        for at in eastern(w.text) {
            let (i, hand) = w
                .hands
                .iter()
                .enumerate()
                .rev()
                .find(|(_, (a, _))| a.contains(&at.start))
                .map_or((0, &w.base), |(i, (_, h))| (i + 1, h));
            if hand.face == Face::Display {
                list.add_span(at, &attrs(hand, i).weight(Weight(800)));
            }
        }
        let mut line = BufferLine::new(w.text, LineEnding::None, list, Shaping::Advanced);
        // Writing from the right begins at the right; a name that is cut stays where it is put.
        line.set_align(if w.cut { Some(Align::Left) } else { None });
        let ellipsize = if w.cut && w.width.is_some() {
            Ellipsize::End(cosmic_text::EllipsizeHeightLimit::Lines(1))
        } else {
            Ellipsize::None
        };
        let wrap = if w.cut { Wrap::None } else { Wrap::WordOrGlyph };
        // Each row with where it begins, in bytes and in width.
        let mut lines = vec![];
        let rest = w.hang.map(|(n, room)| {
            let rest = line.split_off(n);
            let number = line.layout(&mut self.fonts, w.size, None, wrap, ellipsize, None, 4, Hinting::Disabled);
            let wide = number[0].glyphs.iter().map(|g| g.x + g.w).fold(0.0, f32::max);
            let out = (room - wide).max(-OUT);
            lines.push((number[0].clone(), 0, out));
            (rest, n, out + wide)
        });
        let (mut line, from, left) = rest.unwrap_or((line, 0, 0.0));
        let wide = w.width.map(|w| (w - left).max(40.0));
        let rows = line.layout(&mut self.fonts, w.size, wide, wrap, ellipsize, None, 4, Hinting::Disabled);
        if from > 0 && rows[0].glyphs.first().is_some_and(|g| g.level.is_rtl()) {
            return self.make(Wish { hang: None, ..w });
        }
        lines.extend(rows.iter().map(|l| (l.clone(), from, left)));
        let tone = |i: usize| if i == 0 { w.base.tone } else { w.hands[i - 1].1.tone };
        let face = |i: usize| if i == 0 { w.base.face } else { w.hands[i - 1].1.face };
        let mut rows: Vec<Row> = vec![];
        for (k, (l, from, left)) in lines.iter().enumerate() {
            // The number stands in the first row of its text.
            let n = if w.hang.is_some() { k.saturating_sub(1) } else { k };
            let top = n as f32 * w.line;
            // Capitals stand in the middle of the line, whatever face stands in for some of them.
            let foot = top + (w.line + w.size * 0.72) / 2.0;
            let (mut set, mut letters): (Set, Vec<Cluster>) = Default::default();
            if k == 1
                && n == 0
                && let Some(number) = rows.pop()
            {
                (set, letters) = (Arc::unwrap_or_clone(number.set), number.letters);
            }
            for g in &l.glyphs {
                let p = g.physical((left * self.scale, 0.0), self.scale);
                if let Some(glyph) = self.glyph(p.cache_key, face(g.metadata)) {
                    let (x, y) = (p.x + glyph.left, p.y - glyph.top);
                    set.bounds = set.bounds.round(Pixels { x0: x, y0: y, x1: x + glyph.w, y1: y + glyph.h });
                    set.letters.push(Letter { x: p.x, y: p.y, glyph, tone: tone(g.metadata) });
                }
                let (rtl, at, x) = (g.level.is_rtl(), g.start + from..g.end + from, g.x + left);
                match letters.last_mut() {
                    Some(c) if c.at == at => {
                        let end = (c.x + c.w).max(x + g.w);
                        c.x = c.x.min(x);
                        c.w = end - c.x;
                    }
                    _ => letters.push(Cluster { at, x, w: g.w, rtl }),
                }
            }
            let start = letters.iter().map(|c| c.at.start).min().unwrap_or(w.text.len());
            rows.push(Row { at: start..w.text.len(), top, foot, width: left + l.w, letters, set: Arc::new(set) });
        }
        if rows.is_empty() {
            rows.push(Row {
                at: 0..0,
                top: 0.0,
                foot: (w.line + w.size * 0.72) / 2.0,
                width: 0.0,
                letters: vec![],
                set: Arc::default(),
            });
        }
        rows[0].at.start = 0;
        for i in 1..rows.len() {
            rows[i - 1].at.end = rows[i].at.start;
        }
        let rtl = rows[0].letters.first().is_some_and(|c| c.rtl)
            && rows[0].letters.iter().filter(|c| c.rtl).count() * 2 > rows[0].letters.len();
        Laid { height: rows.len() as f32 * w.line, line: w.line, len: w.text.len(), rows, rtl }
    }

    fn glyph(&mut self, key: CacheKey, face: Face) -> Option<Arc<Glyph>> {
        if let Some(g) = self.glyphs.get(&(key, face)) {
            return g.clone();
        }
        let font = self.fonts.get_font(key.font_id, key.font_weight)?;
        let g = paint(&mut self.scaler, font.as_swash(), key, &self.axes[face as usize]).map(Arc::new);
        self.glyphs.insert((key, face), g.clone());
        g
    }
}

fn paint(scaler: &mut ScaleContext, font: FontRef, key: CacheKey, more: &[([u8; 4], f32)]) -> Option<Glyph> {
    let axes = font.variations();
    let mut want = vec![];
    if let Some(a) = axes.find_by_tag(swash::Tag::from_be_bytes(*b"wght")) {
        want.push((
            swash::Tag::from_be_bytes(*b"wght"),
            (key.font_weight.0 as f32).clamp(a.min_value(), a.max_value()),
        ));
    }
    for (tag, v) in more {
        let tag = swash::Tag::from_be_bytes(*tag);
        if let Some(a) = axes.find_by_tag(tag) {
            want.push((tag, v.clamp(a.min_value(), a.max_value())));
        }
    }
    let mut s = scaler
        .builder(font)
        .size(f32::from_bits(key.font_size_bits))
        .hint(false)
        .normalized_coords(axes.normalized_coords(want))
        .build();
    let lean = key
        .flags
        .contains(CacheKeyFlags::FAKE_ITALIC)
        .then(|| Transform::skew(Angle::from_degrees(12.0), Angle::from_degrees(0.0)));
    let i = Render::new(&[Source::ColorOutline(0), Source::ColorBitmap(StrikeWith::BestFit), Source::Outline])
        .format(Format::Alpha)
        .offset(Vector::new(key.x_bin.as_float(), key.y_bin.as_float()))
        .transform(lean)
        .render(&mut s, key.glyph_id)?;
    let p = i.placement;
    if p.width == 0 || p.height == 0 {
        return None;
    }
    Some(Glyph {
        left: p.left,
        top: p.top,
        w: p.width as i32,
        h: p.height as i32,
        coloured: i.content == Content::Color,
        data: i.data,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn japanese_in_a_heading_is_found_in_one_piece() {
        assert_eq!(eastern("渡り Watari, シャボン"), [0..6, 15..27]);
        assert!(eastern("Seseragi, déjà vu").is_empty());
    }
    #[test]
    fn a_weight_that_is_missing_stays_in_its_font() {
        // M PLUS Rounded, which Ukiyo writes in: its answers ask for 600.
        assert_eq!([400, 500, 600, 640, 900].map(|w| near(&[800, 500, 400, 700], w)), [400, 500, 700, 700, 800]);
        assert_eq!((near(&[400], 600), near(&[], 600)), (600, 600), "one file may be variable");
    }
    #[test]
    fn long_lines_do_not_pile_up() {
        let look = Look::of(include_str!("../tests/themes/dark.json"), None).unwrap();
        let mut words = Words::new(&look);
        for n in 0..30 {
            words.turn();
            words.label(&format!("{n} {}", "word ".repeat(4000)), Hand::new(Face::Text, 400, Tone::Text), 15.0, None);
        }
        assert!((2..15).contains(&words.laid.len()), "{}", words.laid.len());
        // What the last picture showed stays, however long it is.
        let long = "w".repeat(HELD + 1);
        words.lay(Wish {
            text: &long,
            hands: &[],
            base: Hand::new(Face::Text, 400, Tone::Text),
            size: 15.0,
            line: 25.0,
            width: None,
            cut: false,
            hang: None,
        });
        words.turn();
        assert!(words.laid.values().any(|l| l.0.len == long.len()));
    }
    #[test]
    fn what_stands_right_behind_a_word_keeps_its_own_face() {
        let look = Look::of(include_str!("../tests/themes/dark.json"), None).unwrap();
        let mut words = Words::new(&look);
        let (plain, code) = (Hand::new(Face::Text, 400, Tone::Text), Hand::new(Face::Mono, 400, Tone::Text));
        let mut last = |hands: &[(Range<usize>, Hand)]| {
            let l = words.lay(Wish {
                text: "sail,",
                hands,
                base: plain,
                size: 15.0,
                line: 25.0,
                width: None,
                cut: false,
                hang: None,
            });
            l.rows[0].letters.last().unwrap().w
        };
        assert_eq!(last(&[(0..4, code)]), last(&[]));
    }
}
