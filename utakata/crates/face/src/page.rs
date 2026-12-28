//! One note as shown: where each line is, how it looks, and which byte is under the
//! pointer. Only the lines in view are laid out. For the others it keeps the measured
//! height, or a guess.
use crate::{
    look::Tone,
    paint::Rect,
    roll::Turn,
    water::{self, Spring},
    words::{Face, Hand, Laid, Wish, Words},
};
use std::{collections::HashMap, ops::Range, sync::Arc};
use utakata_ink::{Act, Composed, Edit, Ink, Press, To, Ways};
use utakata_think::{Answer, Kind, Reader, Reading, Style, World, short};

/// Text sizes and line heights, in logical pixels.
pub const BODY: f32 = 15.0;
pub(crate) const LINE: f32 = 25.0;
pub const TITLE: f32 = 25.0;
const TITLE_LINE: f32 = 38.0;
const STEP: f32 = 24.0;
/// The width of a box or a dot before the text.
const LEAD: f32 = 27.0;
/// Stands in for the hidden marks of code, and does not break a line.
const ROOM: &str = "\u{a0}";

/// What stands before a line's text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lead {
    None,
    Dot,
    Tick(bool),
}

/// A line as shown: marks hidden, addresses shortened.
#[derive(Clone, Debug)]
pub struct Shown {
    pub text: String,
    /// The pieces of the line that are shown: offset here, offset in the line, length.
    kept: Vec<(usize, usize, usize)>,
    pub hands: Vec<(Range<usize>, Hand)>,
    pub base: Hand,
    pub size: f32,
    pub line: f32,
    pub above: f32,
    pub lead: Lead,
    pub indent: f32,
    /// A line of code, on a darker or lighter ground.
    pub code: bool,
    pub answer: Option<Answer>,
    /// Links, by their range in the line's own text.
    pub links: Vec<(Range<usize>, String)>,
    pub under: Vec<Range<usize>>,
    pub through: Vec<Range<usize>>,
    pub ground: Vec<Range<usize>>,
    /// The file of the picture in this line.
    pub picture: Option<String>,
    /// The cells of a table row, and where each begins.
    pub cells: Vec<(Arc<Laid>, f32)>,
    /// Only a horizontal rule, this wide.
    pub rule: Option<f32>,
    /// A quotation.
    pub quote: bool,
    /// The bytes of a list's number, which stands where other items have their dot.
    pub number: Option<usize>,
}
impl Shown {
    /// Where its text begins.
    fn hang(&self) -> Option<(usize, f32)> {
        self.number.map(|n| (n, LEAD))
    }
    pub fn left(&self) -> f32 {
        self.indent + if self.code { 14.0 } else { 0.0 }
    }
    /// How wide its text may be in a column of this width, beside its answer.
    fn wide(&self, width: f32) -> f32 {
        let room = self.answer.as_ref().map_or(0.0, |a| {
            if a.shown.is_empty() { 0.0 } else { (a.shown.chars().count() as f32 * 8.4 + 20.0).min(width * 0.5) }
        });
        (width - self.indent - room - if self.code { 28.0 } else { 0.0 }).max(60.0)
    }
    /// From a byte of the line to one of the text as shown. `real` goes back.
    pub fn seen(&self, at: usize) -> usize {
        for &(d, s, n) in &self.kept {
            if at < s {
                return d;
            }
            if at <= s + n {
                return d + at - s;
            }
        }
        self.text.len()
    }
    pub fn real(&self, at: usize) -> usize {
        // At a border both sides fit. The later one is behind the hidden part, where typing goes on.
        for &(d, s, n) in self.kept.iter().rev() {
            if at >= d {
                return s + (at - d).min(n);
            }
        }
        self.kept.first().map_or(0, |k| k.1)
    }
    pub fn range(&self, r: &Range<usize>) -> Range<usize> {
        let a = self.seen(r.start);
        a..self.seen(r.end).max(a)
    }
}

pub struct Page {
    pub id: String,
    pub ink: Ink,
    pub reader: Reader,
    pub kind: Kind,
    /// Where each line begins.
    starts: Vec<usize>,
    heights: Vec<f32>,
    /// The sum of every `BLOCK` heights, so that a place in a long note is found quickly.
    blocks: Vec<f64>,
    /// How far it is scrolled.
    pub top: Spring,
    /// Where the caret is drawn, on its way to where it is.
    pub caret: Option<[Spring; 3]>,
    /// An item was just ticked: no caret is drawn in it until the next key or click in the text.
    pub ticked: bool,
    /// The letter under the block caret, while letters are commands.
    pub block: Option<usize>,
    /// Shown small, on a card. There a long first line is text and not a title. In the note
    /// itself it stays large, so that nothing jumps while it is typed.
    pub card: bool,
    /// The column to keep while going up and down through shorter lines.
    want: Vec<(usize, f32)>,
    width: f32,
    /// Boxes being ticked or cleared, by line: how full each is, and how much of the light is left in it.
    pub ticks: Vec<(usize, Spring, Spring)>,
    /// The answer at the right of each line, as it changes.
    pub said: HashMap<usize, Turn>,
    /// How visible the suggestions in an empty note are.
    pub hint: Spring,
    pub view: f32,
    /// The matches of a search, in order, and which one is current.
    pub found: Vec<Range<usize>>,
    pub meant: Option<usize>,
    /// The table laid out last: its lines, the width of each column, and which hold numbers.
    table: Option<Table>,
}

const BLOCK: usize = 256;
/// A first line longer than this is not a title.
const LONG_TITLE: usize = 60;
type Table = (Range<usize>, Vec<(f32, bool)>);

/// Where each caret would go, for moves that depend on the layout.
pub struct Looked(Vec<(usize, To, Option<usize>)>);
impl utakata_ink::Seen for Looked {
    fn x(&self, _: usize) -> f32 {
        0.0
    }
    fn step(&self, at: usize, to: To, _: f32) -> Option<usize> {
        self.0.iter().find(|s| s.0 == at && s.1 == to).and_then(|s| s.2)
    }
}

impl Page {
    pub fn new(id: &str, text: &str, world: &World) -> Page {
        let mut p = Page {
            id: id.into(),
            ink: Ink::new(text),
            reader: Reader::default(),
            kind: Kind::Plain,
            starts: vec![],
            heights: vec![],
            blocks: vec![],
            top: Spring::new(0.0, water::SNAP, 0.2),
            caret: None,
            ticked: false,
            block: None,
            card: false,
            want: vec![],
            width: 0.0,
            ticks: vec![],
            view: 400.0,
            found: vec![],
            meant: None,
            said: HashMap::new(),
            hint: Spring::new(if text.trim().is_empty() { 1.0 } else { 0.0 }, (0.2, 0.0), 0.004),
            table: None,
        };
        p.count();
        p.read(0..text.len(), world);
        p
    }
    pub fn text(&self) -> &str {
        self.ink.text()
    }
    pub fn empty(&self) -> bool {
        self.text().trim().is_empty()
    }
    pub fn lines(&self) -> usize {
        self.starts.len()
    }
    pub fn at(&self, line: usize) -> Range<usize> {
        let start = self.starts[line];
        start..self.starts.get(line + 1).map_or(self.text().len(), |n| n - 1)
    }
    pub fn line_of(&self, at: usize) -> usize {
        self.starts.partition_point(|s| *s <= at).saturating_sub(1)
    }
    /// The main caret.
    pub fn lead(&self) -> usize {
        self.ink.leading().at
    }
    /// The unfinished word of an input method, at that caret.
    pub fn composing(&self) -> &str {
        &self.ink.preedit().text
    }

    fn count(&mut self) {
        let text = self.ink.text();
        self.starts.clear();
        self.starts.push(0);
        self.starts.extend(text.bytes().enumerate().filter(|b| b.1 == b'\n').map(|b| b.0 + 1));
        self.heights = (0..self.starts.len()).map(|i| self.guess(i)).collect();
        self.sum(0);
    }
    fn guess(&self, i: usize) -> f32 {
        if i == 0 {
            return TITLE_LINE + 6.0;
        }
        let n = self.at(i).len() as f32 * 7.4;
        if self.width > 0.0 && n > self.width { (n / self.width).ceil() * LINE } else { LINE }
    }
    fn sum(&mut self, from: usize) {
        let from = from / BLOCK;
        self.blocks.truncate(from);
        let more: Vec<f64> =
            self.heights[from * BLOCK..].chunks(BLOCK).map(|c| c.iter().map(|h| *h as f64).sum()).collect();
        self.blocks.extend(more);
    }
    pub fn width(&self) -> f32 {
        self.width
    }
    pub fn high(&self, line: usize) -> f32 {
        self.heights[line]
    }
    pub fn y_of(&self, line: usize) -> f64 {
        let b = line / BLOCK;
        self.blocks[..b].iter().sum::<f64>() + self.heights[b * BLOCK..line].iter().map(|h| *h as f64).sum::<f64>()
    }
    pub fn height(&self) -> f64 {
        self.blocks.iter().sum()
    }
    pub fn line_at(&self, y: f64) -> usize {
        let (mut b, mut y) = (0, y.max(0.0));
        while b + 1 < self.blocks.len() && y >= self.blocks[b] {
            y -= self.blocks[b];
            b += 1;
        }
        let from = b * BLOCK;
        for (i, h) in self.heights[from..].iter().enumerate() {
            if y < *h as f64 {
                return from + i;
            }
            y -= *h as f64;
        }
        self.heights.len() - 1
    }
    /// Takes the height of a line once it is laid out. If the guess was wrong for a line above
    /// the view, the text in view stays where it is.
    fn known(&mut self, line: usize, h: f32) {
        let was = self.heights[line];
        if (was - h).abs() < 0.01 {
            return;
        }
        let y = self.y_of(line) + was as f64;
        self.heights[line] = h;
        self.blocks[line / BLOCK] += (h - was) as f64;
        if y <= self.top.value {
            self.top.shift((h - was) as f64);
        }
        // Passed on the way there: it still ends at the same text.
        else if y <= self.top.goal {
            self.top.go(self.top.goal + (h - was) as f64);
        }
        // The caret stays in its line.
        if self.line_of(self.lead()) > line
            && let Some(c) = &mut self.caret
        {
            c[1].shift((h - was) as f64);
        }
    }
    /// How far it can be scrolled: the last line may come up to the middle.
    pub fn end(&self) -> f64 {
        let h = self.height();
        if h + 8.0 <= self.view as f64 { 0.0 } else { h - self.view as f64 * 0.55 }
    }

    fn read(&mut self, changed: Range<usize>, world: &World) {
        let r = self.reader.read(self.ink.text(), changed, world);
        if self.kind != r.kind {
            self.kind = r.kind.clone();
        }
        self.table = None;
    }
    pub fn reading(&self) -> &Reading {
        self.reader.last()
    }
    /// The world has changed: the time, the rates, other notes.
    pub fn read_again(&mut self, world: &World) {
        self.read(0..0, world);
    }
    /// Sets how `ink` edits this kind of note.
    pub fn ways(&mut self, sink: bool) {
        let code = matches!(self.kind, Kind::Code(_));
        self.ink.ways = Ways {
            points: !code,
            list: self.kind == Kind::List,
            ticked_last: sink,
            step: if code { 4 } else { 2 },
            around: true,
        };
    }

    /// Another program changed the file.
    pub fn renew(&mut self, text: &str, world: &World) {
        self.ticked = false;
        self.ink.renew(text);
        self.count();
        self.read(0..text.len(), world);
    }

    pub fn act(&mut self, words: &mut Words, act: Act, world: &World) -> Vec<Edit> {
        let to = match &act {
            Act::Go { to, .. } | Act::Erase(to) | Act::AddLine(to) => Some(*to),
            _ => None,
        };
        let seen = self.ahead(words, to, matches!(act, Act::Go { select: true, .. }));
        let edits = self.ink.act_by(act, &seen);
        self.edited(&edits, world);
        edits
    }
    /// Up and down go by what is seen, which is worked out before ink is asked to move.
    fn ahead(&mut self, words: &mut Words, to: Option<To>, select: bool) -> Looked {
        let (mut seen, mut wants) = (vec![], vec![]);
        if let Some(to) = to {
            for c in self.ink.carets().to_vec() {
                match to {
                    To::Up | To::Down => {
                        let kept = self.want.iter().find(|w| w.0 == c.at).map(|w| w.1);
                        let x = match kept {
                            Some(x) => x,
                            None => self.spot(words, c.at).0,
                        };
                        let mut to_at = self.beside(words, c.at, to, x);
                        // Selecting from the edge takes whole rows of a table, and not from the first cell on.
                        if let Some(at) =
                            to_at.as_mut().filter(|at| select && x < 1.0 && self.is_row(self.line_of(**at)))
                        {
                            *at = self.at(self.line_of(*at)).start;
                        }
                        seen.push((c.at, to, to_at));
                        wants.push((to_at.unwrap_or(c.at), x));
                    }
                    To::LineStart | To::LineEnd => {
                        let e = self.row_end(words, c.at, to == To::LineEnd);
                        seen.push((c.at, to, Some(e)));
                    }
                    _ => {}
                }
            }
        }
        self.want = wants;
        Looked(seen)
    }
    /// The same for a key that `ink` reads itself.
    pub fn looked(&mut self, words: &mut Words, press: Option<&Press>) -> Looked {
        let to = press.filter(|p| !p.ctrl && !p.alt).and_then(|p| {
            Some(match p.key {
                utakata_ink::Key::Up => To::Up,
                utakata_ink::Key::Down => To::Down,
                utakata_ink::Key::Home => To::LineStart,
                utakata_ink::Key::End => To::LineEnd,
                _ => return None,
            })
        });
        self.ahead(words, to, press.is_some_and(|p| p.shift))
    }
    /// This many lines up or down as shown, where a wrapped line counts as several.
    pub fn rows_from(&mut self, words: &mut Words, at: usize, up: bool, count: usize) -> Looked {
        let (to, x) = (if up { To::Up } else { To::Down }, self.spot(words, at).0);
        let (mut at, mut seen) = (at, vec![]);
        for _ in 0..count.min(self.text().len() + 1) {
            let next = self.beside(words, at, to, x);
            seen.push((at, to, next));
            match next {
                Some(n) if n != at => at = n,
                _ => break,
            }
        }
        Looked(seen)
    }
    /// The place a page, or half of one, away.
    pub fn page_from(&mut self, words: &mut Words, at: usize, up: bool, half: bool) -> usize {
        let (x, y, h) = self.spot(words, at);
        let far = (self.view * if half { 0.5 } else { 0.9 }) as f64;
        let y = (y + h as f64 / 2.0 + if up { -far } else { far }).clamp(0.0, (self.height() - 1.0).max(0.0));
        self.under(words, x, y)
    }
    /// Brings the caret's line to the top (0), the middle or the bottom (1).
    pub fn bring(&mut self, words: &mut Words, part: f64) {
        let (_, y, h) = self.spot(words, self.lead());
        let to = y - 34.0 - part * (self.view as f64 - h as f64 - 68.0);
        self.top.feel = water::SNAP;
        self.top.go(to.clamp(0.0, self.end().max(0.0)));
    }
    /// Text from an input method.
    pub fn compose(&mut self, said: Composed, world: &World) -> Vec<Edit> {
        let edits = self.ink.compose(said);
        self.edited(&edits, world);
        edits
    }
    /// Takes in the edits of `ink`. Each one's range counts from the text after the edits before it.
    pub fn edited(&mut self, edits: &[Edit], world: &World) {
        self.ticked &= edits.is_empty();
        let mut all: Option<Range<usize>> = None;
        for e in edits {
            let (removed, added, end) = (e.at.len(), e.with.len(), e.at.start + e.with.len());
            let first = self.line_of(e.at.start);
            let gone = self.starts[first + 1..].partition_point(|s| *s <= e.at.end);
            let new: Vec<usize> =
                e.with.bytes().enumerate().filter(|b| b.1 == b'\n').map(|b| e.at.start + b.0 + 1).collect();
            let n = new.len();
            // A list that is renumbered brings thousands of edits, and hardly one of them moves anything.
            if added != removed {
                for s in &mut self.starts[first + 1 + gone..] {
                    *s = *s + added - removed;
                }
            }
            self.starts.splice(first + 1..first + 1 + gone, new);
            if n != gone {
                self.heights.splice(first + 1..first + 1 + gone, std::iter::repeat_n(LINE, n));
                self.sum(first);
                self.ticks.retain(|t| t.0 <= first);
                self.said = std::mem::take(&mut self.said)
                    .into_iter()
                    .filter_map(|(l, t)| {
                        if l <= first {
                            Some((l, t))
                        } else if l > first + gone {
                            Some((l + n - gone, t))
                        } else {
                            None
                        }
                    })
                    .collect();
            }
            // Where the earlier edits are now.
            let on = |p: usize| if p >= e.at.end { p - e.at.end + end } else { p.min(end) };
            all = Some(all.map_or(e.at.start..end, |a| on(a.start).min(e.at.start)..on(a.end).max(end)));
        }
        if let Some(r) = all {
            self.read(r, world);
        }
    }

    /// Whether a caret is in this line, so that its marks are shown.
    pub fn used(&self, line: usize) -> bool {
        let at = self.at(line);
        self.ink.carets().iter().any(|c| c.at >= at.start && c.at <= at.end)
    }

    /// How a line looks. `plain`: as if no caret were in it.
    pub fn shown(&self, i: usize, plain: bool) -> Shown {
        let at = self.at(i);
        let raw = &self.text()[at.clone()];
        let line = self.reading().lines.get(i).filter(|l| l.at.start == at.start && l.at.end <= at.end);
        let used = !plain && self.used(i);
        let whole_code = matches!(self.kind, Kind::Code(_)) && i > 0;
        let spans: &[utakata_think::Span] = line.map_or(&[], |l| &l.spans);
        let local = |r: &Range<usize>| r.start.min(raw.len())..r.end.min(raw.len());
        let code = whole_code
            || (!raw.is_empty()
                && spans
                    .iter()
                    .any(|s| s.style == Style::Code && local(&s.at) == (0..raw.len()) && !raw.starts_with('`')));
        let heading = spans.iter().find_map(|s| if let Style::Heading(n) = s.style { Some(n) } else { None });
        let mut base = Hand::new(Face::Text, 400, Tone::Text);
        let (mut size, mut high, mut above) = (BODY, LINE, 0.0);
        if code {
            base.face = Face::Mono;
            size = 13.5;
            high = 22.0;
            // The ground of the code begins a little above it, and keeps off the title.
            if whole_code && i == 1 && !self.card {
                above = 8.0;
            }
        }
        let first = raw.len() - raw.trim_start_matches([' ', '\t']).len();
        let mark = spans
            .iter()
            .filter(|s| s.style == Style::Mark)
            .map(|s| local(&s.at))
            .find(|r| r.start <= first && r.end > first);
        let point = mark
            .as_ref()
            .filter(|m| raw[first..].starts_with(['-', '*', '+', '•']) && raw[..m.end].ends_with(' '))
            .map(|m| m.end);
        // A note may begin with a list at once. Then its first line is an item like the others.
        let item = i == 0 && !code && point.is_some() && heading.is_none();
        let title = i == 0 && !item && !(self.card && raw.chars().nth(LONG_TITLE).is_some());
        if title {
            base.face = Face::Display;
            base.weight = 500;
            size = TITLE;
            high = TITLE_LINE;
        } else if let Some(n) = heading {
            base.face = Face::Display;
            base.weight = 500;
            (size, high, above) = match n {
                1 => (22.0, 34.0, 12.0),
                2 => (19.0, 30.0, 10.0),
                _ => (16.5, 27.0, 6.0),
            };
        }

        // What comes before the text: indentation, a box, a dot.
        let mut hide: Vec<(Range<usize>, Option<String>)> = vec![];
        let (mut lead, mut indent, mut number) = (Lead::None, 0.0, None);
        if !code && (i > 0 || item) {
            let depth = line.map_or(0, |l| l.depth) as f32;
            if let (Some(t), Some(m)) = (line.and_then(|l| l.tick), &mark) {
                lead = Lead::Tick(t);
                hide.push((0..m.end, None));
            } else if let Some(t) = line.and_then(|l| l.tick) {
                lead = Lead::Tick(t);
                hide.push((0..first, None));
            } else if let Some(end) = point.filter(|_| heading.is_none()) {
                lead = Lead::Dot;
                hide.push((0..end, None));
            }
            if lead != Lead::None {
                indent = depth * STEP + LEAD;
            } else if i > 0 && heading.is_none() {
                number = crate::lift::number(raw).map(|end| end + 1 - first);
                if number.is_some() {
                    indent = depth * STEP;
                    hide.push((0..first, None));
                }
            }
        }
        let quote = !code && i > 0 && lead == Lead::None && raw[first..].starts_with("> ");
        if quote {
            indent = 16.0;
        }
        let across = !used
            && !code
            && first < raw.len()
            && raw.trim().len() > 2
            && raw.trim().bytes().all(|b| b == raw.as_bytes()[first] && b"-*_".contains(&b));
        let listed = hide.first().map_or(0, |h| h.0.end);
        let mut rooms = vec![];
        let mut picture = None;
        let mut links = vec![];
        for s in spans {
            let r = local(&s.at);
            match &s.style {
                // The marks of code leave a little room, for the edges of its ground.
                Style::Mark if !used && r.end > listed => {
                    let ticks = !code && raw[r.clone()] == *"`";
                    if ticks {
                        rooms.push(r.start);
                    }
                    hide.push((r, ticks.then(|| ROOM.into())))
                }
                Style::Link(to) => {
                    // Without a name the file name stands there, which is only of use while editing it.
                    let bare = raw[..r.start].ends_with("![](");
                    if bare || raw[..r.start].ends_with("![") {
                        picture = Some(to.clone());
                    }
                    if bare && !used {
                        hide.push((r, None));
                        continue;
                    }
                    // A bare address is shortened.
                    if !used && (raw[r.clone()].contains("://") || raw[r.clone()].starts_with("[[")) {
                        hide.push((r.clone(), Some(short(&raw[r.clone()]))));
                    }
                    links.push((r, to.clone()));
                }
                _ => {}
            }
        }
        hide.sort_by_key(|h| (h.0.start, h.0.end));
        let (mut text, mut kept, mut from) = (String::with_capacity(raw.len()), vec![], 0);
        for (r, with) in hide {
            if r.end <= from {
                continue;
            }
            let start = r.start.max(from);
            kept.push((text.len(), from, start - from));
            text.push_str(&raw[from..start]);
            if let Some(w) = with {
                text.push_str(&w);
            }
            from = r.end;
        }
        kept.push((text.len(), from, raw.len() - from));
        text.push_str(&raw[from..]);

        let mut out = Shown {
            text,
            kept,
            hands: vec![],
            base,
            size,
            line: high,
            above,
            lead,
            indent,
            code,
            answer: line.and_then(|l| l.answer.clone()),
            links,
            under: vec![],
            through: vec![],
            ground: vec![],
            picture,
            cells: vec![],
            rule: across.then_some(f32::MAX),
            quote,
            number,
        };
        if i == 0 {
            out.above = 0.0;
        }
        // Styles overlap: the hand is worked out again at each border.
        let mut set: Vec<(Range<usize>, &Style)> =
            spans.iter().map(|s| (out.range(&local(&s.at)), &s.style)).filter(|s| !s.0.is_empty()).collect();
        let done = lead == Lead::Tick(true);
        if done {
            set.push((0..out.text.len(), &Style::Aside));
            out.through.push(0..out.text.len());
        }
        let mut cuts: Vec<usize> = set.iter().flat_map(|s| [s.0.start, s.0.end]).collect();
        let rooms: Vec<usize> = rooms.into_iter().map(|r| out.seen(r)).collect();
        cuts.extend(rooms.iter().flat_map(|r| [*r, r + ROOM.len()]));
        cuts.sort_unstable();
        cuts.dedup();
        for w in cuts.windows(2) {
            let mut h = base;
            for (_, style) in set.iter().filter(|s| s.0.start <= w[0] && s.0.end >= w[1]) {
                wear(&mut h, style, title);
            }
            if done {
                h.tone = Tone::Faint;
            }
            if rooms.contains(&w[0]) {
                h.size = 0.9;
            }
            if h != base {
                out.hands.push((w[0]..w[1], h));
            }
        }
        for (r, style) in &set {
            match style {
                Style::Struck => out.through.push(r.clone()),
                Style::Underlined | Style::Link(_) => out.under.push(r.clone()),
                Style::Code if !code => {
                    let room = if rooms.is_empty() { 0 } else { ROOM.len() };
                    out.ground.push(r.start - room..r.end + room)
                }
                _ => {}
            }
        }
        out
    }

    /// Lays out a line. `width` is that of the whole column.
    pub fn lay(&mut self, words: &mut Words, i: usize, width: f32, plain: bool) -> (Shown, Arc<Laid>) {
        let mut s = self.shown(i, plain);
        if !plain && !self.composing().is_empty() && self.line_of(self.lead()) == i {
            let (at, n) = (s.seen(self.lead() - self.at(i).start), self.composing().len());
            s.text.insert_str(at, self.composing());
            for (r, _) in &mut s.hands {
                if r.start >= at {
                    r.start += n;
                }
                if r.end > at {
                    r.end += n;
                }
            }
            for k in &mut s.kept {
                if k.0 >= at && k.0 > 0 {
                    k.0 += n;
                }
            }
            s.under.push(at..at + n);
        }
        self.fields(words, i, width, plain, &mut s);
        let l = words.lay(Wish {
            text: &s.text,
            hands: &s.hands,
            base: s.base,
            size: s.size,
            line: s.line,
            width: Some(s.wide(width)),
            cut: false,
            hang: s.hang(),
        });
        let mut h = l.height + s.above;
        if i == 0 && s.lead == Lead::None {
            h += 6.0;
        }
        if let Some(p) = &s.picture {
            h += words.pictures.height(p, width - s.indent)
        }
        self.known(i, h);
        (s, l)
    }
    /// The same line before it was ticked, or before that was taken back: all of it in one tone.
    pub fn toned(words: &mut Words, s: &Shown, width: f32, tone: Tone) -> Arc<Laid> {
        let hands: Vec<_> = s.hands.iter().map(|(r, h)| (r.clone(), Hand { tone, ..*h })).collect();
        words.lay(Wish {
            text: &s.text,
            hands: &hands,
            base: Hand { tone, ..s.base },
            size: s.size,
            line: s.line,
            width: Some(s.wide(width)),
            cut: false,
            hang: s.hang(),
        })
    }
    /// Shows a table row as cells in columns, if no caret is in it and it fits.
    fn fields(&mut self, words: &mut Words, i: usize, width: f32, plain: bool, s: &mut Shown) {
        if i == 0 || !self.is_row(i) {
            return;
        }
        let at = self.at(i);
        let from = self.found.partition_point(|r| r.end <= at.start);
        let picked = !plain && self.ink.carets().iter().any(|c| c.range().start <= at.end && c.range().end >= at.start);
        if picked || self.found.get(from).is_some_and(|r| r.start < at.end) {
            return;
        }
        if self.table.as_ref().is_none_or(|t| !t.0.contains(&i)) {
            // In a very long table the rows near by decide the widths.
            let (mut a, mut b) = (i, i + 1);
            while a > 1 && i - a < 200 && self.is_row(a - 1) {
                a -= 1;
            }
            while b < self.lines() && b - i < 200 && self.is_row(b) {
                b += 1;
            }
            let mut wide: Vec<(f32, bool)> = vec![];
            for n in a..b {
                for (c, l) in self.cells(words, n, n == a).iter().enumerate() {
                    if wide.len() <= c {
                        wide.push((0.0, false));
                    }
                    wide[c] = (wide[c].0.max(l.0.width()), wide[c].1 | l.1);
                }
            }
            self.table = Some((a..b, wide));
        }
        let Some((rows, wide)) = self.table.clone() else { return };
        let long = |apart: f32| wide.iter().map(|w| w.0 + apart).sum::<f32>() - apart;
        let apart = if long(28.0) <= width { 28.0 } else { 14.0 };
        // A card shows as many columns as fit.
        if long(apart) > width && !plain {
            return;
        }
        let all = long(apart).min(width);
        if self.text()[at].trim().bytes().all(|b| b"|-: ".contains(&b)) {
            s.rule = Some(all);
        }
        let mut x = 0.0;
        let head = i == rows.start;
        for ((l, right), (w, numbers)) in self.cells(words, i, head).into_iter().zip(&wide) {
            if x > 0.0 && x + w > width {
                break;
            }
            let right = right || head && *numbers;
            s.cells.push((l.clone(), if right { x + w - l.width() } else { x }));
            x += w + apart;
        }
        (s.hands, s.under, s.through, s.ground) = (vec![], vec![], vec![], vec![]);
        s.text.clear();
        s.number = None;
    }
    pub(crate) fn is_row(&self, i: usize) -> bool {
        self.reading().lines.get(i).is_some_and(|l| l.cells.is_some())
    }
    /// The text of each cell, and whether it is aligned to the right.
    fn cells(&self, words: &mut Words, i: usize, head: bool) -> Vec<(Arc<Laid>, bool)> {
        let raw = &self.text()[self.at(i)];
        if raw.trim().bytes().all(|b| b"|-: ".contains(&b)) {
            return vec![];
        }
        self.reading().lines[i]
            .cells
            .iter()
            .flatten()
            .map(|c| {
                let text = raw.get(c.at.clone()).unwrap_or("").trim_matches('*');
                let (text, hand) = match &c.answer {
                    Some(a) if a.good || text.is_empty() => (
                        a.shown.as_str(),
                        if a.good {
                            Hand::new(Face::Text, 500, Tone::Mark)
                        } else {
                            Hand::new(Face::Text, 400, Tone::Faint)
                        },
                    ),
                    // The formula of a column is only shown while editing the row.
                    _ => (
                        if head { text.split_once('=').map_or(text, |t| t.0.trim()) } else { text },
                        Hand::new(Face::Text, if head { 600 } else { 400 }, if head { Tone::Soft } else { Tone::Text }),
                    ),
                };
                (
                    words.lay(Wish {
                        text,
                        hands: &[],
                        base: hand,
                        size: BODY,
                        line: LINE,
                        width: Some(320.0),
                        cut: true,
                        hang: None,
                    }),
                    c.number || c.answer.is_some(),
                )
            })
            .collect()
    }
    /// The column has another width, so all heights have to be measured again.
    pub fn widen(&mut self, width: f32) {
        if self.width == width {
            return;
        }
        let line = self.line_at(self.top.value);
        let into = self.top.value - self.y_of(line);
        self.width = width;
        self.heights = (0..self.starts.len()).map(|i| self.guess(i)).collect();
        self.sum(0);
        let y = self.y_of(line) + into;
        self.top.put(if line == 0 { self.top.value.min(y) } else { y });
        self.caret = None;
    }

    /// Where a byte is: x in the column, y in the note, and the height of a caret there.
    pub fn spot(&mut self, words: &mut Words, at: usize) -> (f32, f64, f32) {
        let i = self.line_of(at);
        let (s, l) = self.lay(words, i, self.width, false);
        let mut d = s.seen(at - self.at(i).start);
        if at == self.lead() {
            let p = self.ink.preedit();
            d += p.caret.as_ref().map_or(p.text.len(), |c| c.end.min(p.text.len()));
        }
        let row = l.row_of(d);
        let x = s.indent
            + if s.code { 14.0 } else { 0.0 }
            + if l.rows[row].letters.is_empty() { 0.0 } else { l.x_of(row, d) };
        let h = s.size * 1.35;
        let mid = l.rows[row].foot - s.size * 0.36;
        (x, self.y_of(i) + (s.above + mid - h / 2.0) as f64, h)
    }
    /// The byte at a point in the note.
    pub fn under(&mut self, words: &mut Words, x: f32, y: f64) -> usize {
        let i = self.line_at(y);
        let (s, l) = self.lay(words, i, self.width, false);
        if x < 0.0 && !s.cells.is_empty() {
            return self.at(i).start;
        }
        // In a table it is in the cell that was clicked.
        if let (Some(n), Some(cells)) = (
            s.cells.iter().rposition(|c| c.1 <= x + 8.0).or(if s.cells.is_empty() { None } else { Some(0) }),
            self.reading().lines.get(i).and_then(|l| l.cells.as_ref()),
        ) {
            let (laid, left) = &s.cells[n];
            let at = &cells[n].at;
            return self.at(i).start + if laid.len == at.len() { at.start + laid.at_x(0, x - left) } else { at.end };
        }
        let into = (y - self.y_of(i)) as f32 - s.above;
        let row = ((into / l.line).max(0.0) as usize).min(l.rows.len() - 1);
        let d = l.at_x(row, x - s.indent - if s.code { 14.0 } else { 0.0 });
        self.at(i).start + s.real(d)
    }
    fn beside(&mut self, words: &mut Words, at: usize, to: To, x: f32) -> Option<usize> {
        let (_, y, h) = self.spot(words, at);
        let i = self.line_of(at);
        let (s, l) = self.lay(words, i, self.width, false);
        let row = l.row_of(s.seen(at - self.at(i).start));
        let y = match to {
            To::Up if row > 0 => y + h as f64 / 2.0 - l.line as f64,
            To::Down if row + 1 < l.rows.len() => y + h as f64 / 2.0 + l.line as f64,
            To::Up => {
                if i == 0 {
                    return None;
                }
                let (_, up) = self.lay(words, i - 1, self.width, false);
                self.y_of(i) - up.line as f64 / 2.0
            }
            _ => {
                if i + 1 >= self.lines() {
                    return None;
                }
                let (n, _) = self.lay(words, i + 1, self.width, false);
                self.y_of(i + 1) + (n.above + 2.0) as f64
            }
        };
        Some(self.under(words, x, y))
    }
    fn row_end(&mut self, words: &mut Words, at: usize, end: bool) -> usize {
        let i = self.line_of(at);
        let (s, l) = self.lay(words, i, self.width, false);
        let start = self.at(i).start;
        let row = l.row_of(s.seen(at - start));
        let r = &l.rows[row].at;
        if end {
            if row + 1 == l.rows.len() { self.at(i).end } else { start + s.real(l.at_x(row, f32::MAX)) }
        } else {
            start + s.real(r.start)
        }
    }

    /// Scrolls the caret into view, with a spring.
    pub fn follow(&mut self, words: &mut Words) {
        // After a paste the heights of the lines above are only guessed. Measured later, they would push the
        // caret out of sight.
        let (mut i, mut left) = (self.line_of(self.lead()), self.view as f64);
        while i > 0 && left > 0.0 {
            i -= 1;
            self.lay(words, i, self.width, false);
            left -= self.high(i) as f64;
        }
        let (_, y, h) = self.spot(words, self.lead());
        let last = self.line_of(self.lead()) + 1 == self.lines();
        let (view, room, foot) = (self.view as f64, 34.0, if last { 8.0 } else { 34.0 });
        let goal = self.top.goal;
        let mut to = goal;
        if y - room < goal {
            to = y - room;
        }
        if y + h as f64 + foot > goal + view {
            to = y + h as f64 + foot - view;
        }
        let to = to.clamp(0.0, self.end().max(0.0));
        if (to - goal).abs() > 0.5 {
            self.top.feel = water::SNAP;
            self.top.go(to);
        }
        self.glide(words);
    }
    /// Sends the drawn caret to where the real one is.
    pub fn glide(&mut self, words: &mut Words) {
        let (x, y, h) = self.spot(words, self.block.unwrap_or(self.lead()).min(self.text().len()));
        let quick = (0.12, 0.0);
        match &mut self.caret {
            // On a long way the movement would only distract.
            Some(c) if (c[1].goal - y).abs() < 220.0 => {
                c[0].go(x as f64);
                c[1].go(y);
                c[2].go(h as f64);
            }
            _ => {
                self.caret = Some([
                    Spring::new(x as f64, quick, 0.1),
                    Spring::new(y, quick, 0.1),
                    Spring::new(h as f64, quick, 0.1),
                ])
            }
        }
    }
    pub fn still(&self) -> bool {
        self.top.still()
            && self.caret.as_ref().is_none_or(|c| c.iter().all(Spring::still))
            && self.ticks.iter().all(|t| t.1.still() && t.2.still())
            && self.said.values().all(Turn::still)
            && self.hint.value == if self.empty() { 1.0 } else { 0.0 }
    }
    /// Shows the answers as they are, without a change of text.
    pub fn settled(&mut self) {
        self.said.clear();
    }
    /// A box that was animated follows the text, also when a tick is undone.
    pub fn boxes(&mut self) {
        let mut all = std::mem::take(&mut self.ticks);
        all.retain_mut(|t| {
            let Some(on) = self.reading().lines.get(t.0).and_then(|l| l.tick) else { return false };
            t.1.go(if on { 1.0 } else { 0.0 });
            true
        });
        self.ticks = all;
    }
    pub fn tick(&mut self, dt: f64) {
        self.top.tick(dt);
        if let Some(c) = &mut self.caret {
            for s in c {
                s.tick(dt);
            }
        }
        for t in &mut self.ticks {
            t.1.tick(dt);
            t.2.tick(dt);
        }
        for t in self.said.values_mut() {
            t.tick(dt);
        }
        let hint = if self.empty() { 1.0 } else { 0.0 };
        self.hint.go(hint);
        self.hint.tick(dt);
    }
    /// The place of the box in its line.
    pub fn box_place(s: &Shown, foot: f32) -> Rect {
        Rect::new(s.indent - LEAD, foot - 13.3, 16.0, 16.0)
    }
}

fn wear(h: &mut Hand, style: &Style, title: bool) {
    match style {
        Style::Bold => h.weight = if title { 700 } else { 600 },
        Style::Italic => h.italic = true,
        Style::Keyword => {
            h.tone = Tone::Mark;
        }
        Style::Mark | Style::Sign | Style::Aside | Style::CodeAside => h.tone = Tone::Faint,
        Style::Link(_) => h.tone = Tone::Mark,
        Style::Unit => h.tone = Tone::Soft,
        Style::Name => h.tone = Tone::Companion,
        Style::Date => h.tone = Tone::Companion,
        Style::Code => {
            h.face = Face::Mono;
            if h.size == 1.0 && !title {
                h.size = 0.92;
            }
        }
        Style::CodeWord => h.tone = Tone::Mark,
        Style::CodeText => h.tone = Tone::Green,
        Style::CodeNumber => h.tone = Tone::Peach,
        Style::CodeKind => h.tone = Tone::Yellow,
        Style::CodeCall => h.tone = Tone::Blue,
        Style::Heading(_) | Style::Struck | Style::Underlined | Style::Number => {}
    }
}
