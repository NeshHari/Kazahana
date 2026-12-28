//! Numbers that are held: dragged sideways or stepped by a key, while everything that depends on
//! them follows. And names: where the one at the pointer comes from, and where it is used.
use crate::{
    aim::Aim,
    app::{App, HEAD, Hot},
    hand::Shape,
    keys::{Do, Key},
    look::Tone,
    page::{LINE, Page, Shown},
    paint::Rect,
    pen::Pen,
    words::{Face, Hand, Laid},
};
use smithay_client_toolkit::seat::keyboard::Keysym;
use std::ops::Range;
use utakata_ink::Edit;
use utakata_keep::Id;
use utakata_think::{
    Span, Style,
    solve::{self, Grip},
};

/// A drag takes this many pixels for a step. Further away it goes faster.
const PACE: f32 = 6.0;
/// How far the pointer moves before a press is a drag.
const BEGINS: f32 = 4.0;

#[derive(Default)]
pub(crate) struct Live {
    pub hold: Option<Hold>,
    /// The field in which an answer is set.
    pub aim: Option<Aim>,
    /// A press on a number that is not a drag yet.
    grab: Option<Grab>,
    /// The number at the pointer, by its line and place there.
    over: Option<(Id, usize, Range<usize>)>,
    name: Option<Name>,
}
pub(crate) struct Hold {
    pub id: Id,
    pub grip: Grip,
    /// Where it is in the text by now, what stands there, and how many steps it is from where it was.
    at: Range<usize>,
    text: String,
    steps: i64,
    /// Where the pointer took hold of it.
    from: Option<(f32, f32)>,
    /// It is an answer that is dragged, and this number goes along.
    pub toward: Option<Toward>,
}
/// The note as it was, the line of the answer, and where the number begins.
pub(crate) struct Toward {
    pub text: String,
    pub line: usize,
    pub only: usize,
}
struct Grab {
    id: Id,
    line: usize,
    grip: Grip,
    x: f32,
    y: f32,
    /** The caret is not there yet. */
    later: bool,
}
/// A name with the line it comes from, and what it was looked up for.
struct Name {
    of: (Id, usize, usize, f64),
    name: String,
    from: usize,
    all: Vec<usize>,
    /** By the pointer, not by the caret. */
    pointed: bool,
}

/// The lines that give this name a value.
fn givers(p: &Page, name: &str) -> Vec<usize> {
    (0..p.lines())
        .filter(|i| {
            let line = &p.text()[p.at(*i)];
            line.split_once([':', '=']).is_some_and(|(a, b)| !b.trim().is_empty() && a.len() < 120 && plain(a) == name)
        })
        .collect()
}
/// A name without its marks, in small letters.
fn plain(s: &str) -> String {
    let s = s.trim_start_matches([' ', '\t', '-', '*', '+', '•']);
    let s = ["[ ]", "[x]", "[X]"].iter().find_map(|b| s.strip_prefix(b)).unwrap_or(s);
    s.trim_matches([' ', '*', '_']).split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}
/// Where a line uses this name. The name it gives itself does not count.
fn uses(raw: &str, spans: &[Span], name: &str) -> Vec<Range<usize>> {
    let gives = |rest: &str| rest.starts_with([':', '=']) && !rest[1..].trim().is_empty();
    spans
        .iter()
        .filter(|s| {
            s.style == Style::Name
                && raw.get(s.at.clone()).is_some_and(|t| plain(t) == name)
                && !gives(raw[s.at.end..].trim_start())
        })
        .map(|s| s.at.clone())
        .collect()
}
/// The one that counts for a line: the nearest above, or else the first below.
fn giver(all: &[usize], line: usize) -> Option<usize> {
    let i = all.partition_point(|l| *l < line);
    if i > 0 { Some(all[i - 1]) } else { all.iter().copied().find(|l| *l != line) }
}

/// The rectangles of a part of a line, from its text's top left corner.
fn places(s: &Shown, l: &Laid, r: &Range<usize>) -> Vec<Rect> {
    let r = s.range(r);
    (0..l.rows.len())
        .flat_map(|n| l.stretches(n, &r).into_iter().map(move |(x, w)| (n, x, w)))
        .map(|(n, x, w)| Rect::new(s.left() + x, s.above + l.rows[n].foot - s.size * 0.98, w, s.size * 1.32))
        .collect()
}

impl App {
    /// All numbers of a line that can be held, each with its place from the line's top left corner.
    fn grips_of(&mut self, p: &mut Page, i: usize) -> Vec<(Grip, Vec<Rect>)> {
        let Some(line) = p.reading().lines.get(i) else { return vec![] };
        let raw = &p.text()[p.at(i)];
        let all: Vec<(Grip, Option<usize>)> = self.with_world(|w| match &line.cells {
            Some(cells) => cells
                .iter()
                .enumerate()
                .filter(|(_, c)| c.number && c.answer.is_none())
                .filter_map(|(n, c)| {
                    let mut g = Grip::alone(raw.get(c.at.clone())?, w)?;
                    g.at = g.at.start + c.at.start..g.at.end + c.at.start;
                    Some((g, Some(n)))
                })
                .collect(),
            None => solve::grips(raw, &line.spans, w).into_iter().map(|g| (g, None)).collect(),
        });
        if all.is_empty() {
            return vec![];
        }
        let width = p.width();
        let (s, l) = p.lay(&mut self.words, i, width, false);
        all.into_iter()
            .map(|(g, cell)| {
                let r = match cell.and_then(|n| s.cells.get(n)) {
                    Some((laid, x)) => vec![Rect::new(*x, l.rows[0].foot - s.size * 0.98, laid.width(), s.size * 1.32)],
                    None => places(&s, &l, &g.at),
                };
                (g, r)
            })
            .collect()
    }
    /// The number at a point of the window, and its line.
    fn grip_at(&mut self, x: f32, y: f32) -> Option<(usize, Grip)> {
        if self.slide.is_some() || y < HEAD {
            return None;
        }
        let (x0, _) = self.column(self.right);
        let z = self.taste.size;
        let id = self.front();
        if self.keep.note(&id).is_none_or(|n| n.locked) {
            return None;
        }
        let mut p = self.pages.remove(&id)?;
        let (px, py) = ((x - x0) / z, (y - HEAD) as f64 / z as f64 + p.top.value);
        let mut out = None;
        if py < p.height() {
            let i = p.line_at(py);
            let y = (py - p.y_of(i)) as f32;
            // At its very edge one takes hold of the text, to select from there.
            let on = |r: &Rect| {
                let e = (r.w * 0.12).min(2.0);
                Rect::new(r.x + e, r.y, r.w - 2.0 * e, r.h).has(px, y)
            };
            out = self.grips_of(&mut p, i).into_iter().find(|g| g.1.iter().any(on)).map(|g| (i, g.0));
        }
        self.pages.insert(id, p);
        out
    }

    // --- The pointer -------------------------------------------------------------

    /// Looks for a number or a name under the pointer. Returns whether there is a number.
    pub(crate) fn hold_over(&mut self, x: f32, y: f32, hot: Option<&(Hot, bool)>) -> bool {
        let here = hot.is_some_and(|h| h.0 == Hot::Note && h.1 == self.right);
        let found = if here { self.grip_at(x, y) } else { None };
        self.live.over = found.map(|(line, g)| (self.front(), line, g.at));
        if self.live.over.is_some() || !here {
            self.live.name = None;
        } else if let Some(at) = self.byte_under(x, y) {
            self.name_at(at, Some((x, y)));
        }
        self.live.over.is_some()
    }
    /// A press on a number. Returns whether it takes care of the caret.
    pub(crate) fn hold_press(&mut self, x: f32, y: f32) -> bool {
        self.live.grab = None;
        if self.clicks.1 > 1 {
            return false;
        }
        let Some((line, grip)) = self.grip_at(x, y) else { return false };
        // A table turns into its text where the caret is, so there it waits for the release.
        let later = self.page().is_row(line);
        self.live.grab = Some(Grab { id: self.front(), line, grip, x, y, later });
        later
    }
    pub(crate) fn hold_drag(&mut self, x: f32, y: f32) -> Option<Shape> {
        if let Some(((Hot::Answer(line), _), (a, b))) = self.held
            && (x - a).abs() > BEGINS.max((y - b).abs())
        {
            self.aim_drag(line, (a, b), x - a);
        }
        if let Some(g) = &self.live.grab {
            let (dx, dy) = ((x - g.x).abs(), (y - g.y).abs());
            // Down or up it selects, as from any other place.
            if dy > LINE * 0.7 * self.taste.size && dy > dx {
                let g = self.live.grab.take()?;
                if g.later {
                    self.writes(g.x, g.y, false, false);
                }
                return None;
            }
            if dx < BEGINS {
                return Some(Shape::Sideways);
            }
            let g = self.live.grab.take()?;
            self.drag = None;
            self.hold_begin(g.id, g.line, g.grip, Some((g.x, g.y)));
        }
        let from = self.live.hold.as_ref()?.from?;
        let d = x - from.0;
        let far = ((d.abs() - BEGINS) / self.taste.size).max(0.0);
        self.hold_to(((far / PACE + (far / 110.0).powi(3)) * d.signum()).round() as i64);
        Some(Shape::Sideways)
    }
    pub(crate) fn hold_release(&mut self) {
        if let Some(g) = self.live.grab.take().filter(|g| g.later) {
            self.writes(g.x, g.y, false, false);
            self.drag = None;
        }
        if self.live.hold.as_ref().is_some_and(|h| h.from.is_some()) {
            self.hold_end();
        }
    }

    // --- Keys --------------------------------------------------------------------

    /// Any other key lets go. Escape while dragging puts the number back.
    pub(crate) fn hold_key(&mut self, k: &Key, d: Option<Do>) -> bool {
        // Shift, Ctrl and Alt come before the key they belong to.
        if matches!(d, Some(Do::Step(_))) || k.sym.is_modifier_key() {
            return false;
        }
        let dragged = self.live.hold.as_ref().is_some_and(|h| h.from.is_some());
        if dragged && k.sym == Keysym::Escape {
            self.hold_to(0);
            self.hold_end();
            return true;
        }
        self.live.grab = None;
        self.hold_end();
        false
    }
    pub(crate) fn hold_step(&mut self, by: i8) {
        let id = self.front();
        if self.slide.is_some() || !self.may_change(&id) {
            return;
        }
        let at = self.page().lead();
        let held = self.live.hold.as_ref().is_some_and(|h| h.id == id && h.at.start <= at && at <= h.at.end);
        if !held {
            self.hold_end();
            let p = self.page();
            let line = p.line_of(at);
            let r = p.at(line);
            let (raw, spans) =
                (p.text()[r.clone()].to_string(), p.reading().lines.get(line).map_or(vec![], |l| l.spans.clone()));
            let Some(g) = self.with_world(|w| solve::grip(&raw, &spans, at - r.start, w)) else {
                return self.say("There is no number in this line");
            };
            self.act(utakata_ink::Act::Put { at: r.start + g.at.end, select: false });
            self.hold_begin(id, line, g, None);
        }
        let Some(h) = &self.live.hold else { return };
        let to = h.steps + if by.abs() > 1 { h.grip.big() * i64::from(by.signum()) } else { by.into() };
        self.hold_to(to);
    }

    // --- Holding -----------------------------------------------------------------

    pub(crate) fn hold_begin(&mut self, id: Id, line: usize, grip: Grip, from: Option<(f32, f32)>) {
        self.offers = None;
        self.open(&id);
        let Some(p) = self.pages.get_mut(&id) else { return };
        let start = p.at(line).start;
        // All of it is one step to undo.
        p.ink.hold(true);
        let at = start + grip.at.start..start + grip.at.end;
        self.live.hold = Some(Hold { id, at, text: grip.text().into(), grip, steps: 0, from, toward: None });
    }
    fn hold_to(&mut self, steps: i64) {
        let Some(h) = &self.live.hold else { return };
        let (steps, text) = if h.toward.is_some() {
            let Some(t) = self.aim_steps(h, steps) else { return };
            (steps, t)
        } else {
            let n = h.grip.room(steps);
            (n, h.grip.moved(n))
        };
        let Some(h) = &mut self.live.hold else { return };
        h.steps = steps;
        if text == h.text {
            return;
        }
        let (id, at, old) = (h.id.clone(), h.at.clone(), std::mem::replace(&mut h.text, text.clone()));
        h.at.end = at.start + text.len();
        // Another program may have changed the note meanwhile.
        if self.pages.get(&id).is_none_or(|p| p.text().get(at.clone()) != Some(old.as_str())) {
            return self.hold_end();
        }
        self.put_in(&id, at, &text);
    }
    /// Writes something else at a place of a note, wherever the caret is.
    pub(crate) fn put_in(&mut self, id: &str, at: Range<usize>, text: &str) {
        let now = self.now;
        let Some(p) = self.pages.get_mut(id) else { return };
        p.ink.clock(now);
        let edits: Vec<Edit> = p.ink.replace(&[at], text);
        self.edited(id, &edits);
    }
    /// Lets go. What it was before is one undo away.
    pub(crate) fn hold_end(&mut self) {
        let Some(h) = self.live.hold.take() else { return };
        if let Some(p) = self.pages.get_mut(&h.id) {
            p.ink.hold(false);
        }
    }

    // --- Names -------------------------------------------------------------------

    /// Remembers the name at a byte of the note in front, if there is one that has a value here. `on`: the pointer has to be on its letters.
    fn name_at(&mut self, at: usize, on: Option<(f32, f32)>) {
        let id = self.front();
        let stamp = self.typed_at();
        let Some(p) = self.pages.get(&id) else { return };
        let line = p.line_of(at);
        let start = p.at(line).start;
        let of = (id, p.text().len(), at, stamp);
        if on.is_none() && self.live.name.as_ref().is_some_and(|n| n.of == of && !n.pointed) {
            return;
        }
        self.live.name = None;
        let Some(l) = p.reading().lines.get(line).filter(|l| l.cells.is_none()) else { return };
        let raw = &p.text()[p.at(line)];
        let label = raw.find([':', '=']).filter(|i| at - start <= *i);
        let (name, r) =
            match l.spans.iter().find(|s| s.style == Style::Name && s.at.start <= at - start && at - start <= s.at.end)
            {
                Some(s) => (plain(&raw[s.at.clone()]), s.at.clone()),
                None => {
                    let Some(i) = label else { return };
                    (plain(&raw[..i]), 0..i)
                }
            };
        if name.is_empty() {
            return;
        }
        let mut all = givers(p, &name);
        let from = if label.is_some() && all.contains(&line) { Some(line) } else { giver(&all, line) };
        // A name that nothing uses leads nowhere. That is remembered too.
        let used = from.is_some()
            && p.reading()
                .lines
                .iter()
                .enumerate()
                .any(|(i, l)| giver(&all, i) == from && !uses(&p.text()[p.at(i)], &l.spans, &name).is_empty());
        if !used {
            all.clear();
        }
        let from = from.filter(|_| used).unwrap_or(usize::MAX);
        if let Some((x, y)) = on {
            let (x0, z) = (self.column(self.right).0, self.taste.size);
            let Some(p) = self.pages.get_mut(&of.0) else { return };
            let (px, py) = ((x - x0) / z, ((y - HEAD) as f64 / z as f64 + p.top.value - p.y_of(line)) as f32);
            let width = p.width();
            let (s, laid) = p.lay(&mut self.words, line, width, false);
            if !places(&s, &laid, &r).iter().any(|r| r.has(px, py)) {
                return;
            }
        }
        self.live.name = Some(Name { of, name, from, all, pointed: on.is_some() });
    }
    /// Before a frame: with no name at the pointer, the one at the caret counts, once the hand rests.
    pub(crate) fn live_ready(&mut self) {
        if self.live.name.as_ref().is_some_and(|n| n.pointed) {
            return;
        }
        let c = self.page().ink.leading();
        if !self.active
            || self.slide.is_some()
            || self.field().is_some()
            || !c.is_empty()
            || self.t - self.typed_at() < 0.3
        {
            self.live.name = None;
            return;
        }
        self.name_at(c.at, None);
    }

    // --- Drawing -----------------------------------------------------------------

    /// What lies under the letters of a line: the number that is held or could be, and the name at the pointer.
    pub(crate) fn live_under(
        &mut self,
        pen: &mut Pen,
        p: &mut Page,
        i: usize,
        (s, l): (&Shown, &Laid),
        ty: f32,
        front: bool,
    ) {
        if !front {
            return;
        }
        self.aim_under(pen, p, i, (s, l), ty);
        let y = ty - s.above;
        let line = p.at(i);
        if let Some(h) =
            self.live.hold.as_ref().filter(|h| h.id == p.id && line.start <= h.at.start && h.at.end <= line.end)
        {
            let r = h.at.start - line.start..h.at.end - line.start;
            for q in self.spots(p, i, (s, l), &r) {
                Self::grip_drawn(pen, q.moved(0.0, y));
            }
        } else if let Some((id, n, r)) = self.live.over.clone()
            && n == i
            && id == p.id
            && self.live.hold.is_none()
            && r.end <= line.len()
        {
            for q in self.spots(p, i, (s, l), &r) {
                pen.fill(Rect::new(q.x, y + q.y + q.h - 1.0, q.w, 2.0), 1.0, Tone::Mark, 0.55);
            }
        }
        let Some(n) = self.live.name.as_ref().filter(|n| n.of.0 == p.id && n.of.1 == p.text().len()) else { return };
        let raw = &p.text()[line];
        if i == n.from {
            let end = raw.find([':', '=']).unwrap_or(0);
            let start = raw
                .to_lowercase()
                .find(n.name.split(' ').next().unwrap_or(""))
                .filter(|a| *a < end && raw.is_char_boundary(*a))
                .unwrap_or(0);
            for q in places(s, l, &(start..end)) {
                pen.fill(Rect::new(q.x - 3.0, y + q.y - 1.0, q.w + 5.0, q.h + 2.0), 6.0, Tone::Hover, 1.0);
            }
        }
        if giver(&n.all, i) != Some(n.from) {
            return;
        }
        for r in p.reading().lines.get(i).map_or(vec![], |l| uses(raw, &l.spans, &n.name)) {
            for q in places(s, l, &r) {
                pen.fill(Rect::new(q.x, y + q.y + q.h - 1.0, q.w, 1.0), 0.0, Tone::Companion, 0.9);
            }
        }
    }
    pub(crate) fn grip_drawn(pen: &mut Pen, q: Rect) {
        pen.fill(Rect::new(q.x - 4.0, q.y - 1.0, q.w + 8.0, q.h + 2.0), 6.0, Tone::Picked, 1.0);
        pen.fill(Rect::new(q.x, q.y + q.h - 1.0, q.w, 2.0), 1.0, Tone::Accent, 1.0);
    }
    pub(crate) fn spots(&mut self, p: &mut Page, i: usize, (s, l): (&Shown, &Laid), r: &Range<usize>) -> Vec<Rect> {
        if s.cells.is_empty() {
            return places(s, l, r);
        }
        self.grips_of(p, i).into_iter().find(|g| g.0.at.start == r.start).map_or(vec![], |g| g.1)
    }
    /// What it was, above the number while it is dragged.
    pub(crate) fn hold_draw(&mut self, pen: &mut Pen) {
        let Some(h) = self.live.hold.as_ref().filter(|h| h.from.is_some() && h.steps != 0) else { return };
        let (id, start, was) = (h.id.clone(), h.at.start, h.grip.text().to_string());
        let (x0, z) = (self.column(self.right).0, self.taste.size);
        let Some(mut p) = self.pages.remove(&id) else { return };
        let i = p.line_of(start);
        let width = p.width();
        let (s, l) = p.lay(&mut self.words, i, width, false);
        let r = start - p.at(i).start;
        let place = self.spots(&mut p, i, (&s, &l), &(r..r + 1)).first().copied();
        let y = p.y_of(i) - p.top.value;
        self.pages.insert(id, p);
        let Some(q) = place else { return };
        let t = self.words.label(&format!("was {was}"), Hand::new(Face::Text, 400, Tone::Soft), 12.0, None);
        let at = Rect::new(
            (x0 + q.x * z - 8.0).round(),
            (HEAD + (y as f32 + q.y) * z - 27.0).round(),
            t.width() + 16.0,
            22.0,
        );
        // At the top there is only room below it.
        let at = if at.y < HEAD - 14.0 { at.moved(0.0, 27.0 + q.h * z + 5.0) } else { at };
        crate::view::sheet(pen, at, 8.0, self.look.light);
        pen.words(&t, at.x + 8.0, at.y + (at.h - t.height) / 2.0, 1.0);
    }
}
