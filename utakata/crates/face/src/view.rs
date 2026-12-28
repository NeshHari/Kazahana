//! Draws the notes: the row, the lines of a note, and the strips above and below.
//!
//! The strips are in `view/strips.rs`.
mod strips;

use crate::{
    app::{App, FOOT, GAP, HEAD, Hot},
    clocks,
    digits::{self, Digits},
    lift::number,
    look::Tone,
    page::{BODY, Lead, Page, Shown},
    paint::{Rect, Scene},
    pen::Pen,
    roll::Turn,
    slide::Was,
    words::{Face, Hand, Laid, Words},
};
use std::{ops::Range, sync::Arc};
pub use strips::ago;
use utakata_keep::Id;

/// A sheet over the note: its shadow, its ground and its edge.
pub fn sheet(pen: &mut Pen, r: Rect, round: f32, light: bool) {
    pen.shadow(r.moved(0.0, 6.0), round, 18.0, if light { 0.2 } else { 0.5 });
    pen.fill(r, round, Tone::Surface, 1.0);
    pen.ring(r, round, 1.0, Tone::Line, 0.7);
}

/// The opacity of a sheet that opens or closes, and of its content. The ground comes first and
/// goes last, so that its text never lies on that of the note.
pub fn two(part: f32) -> (f32, f32) {
    ((part * 2.6).clamp(0.0, 1.0), ((part - 0.32) / 0.68).clamp(0.0, 1.0))
}

/// A text changing into another, with its end (or its beginning) at x and its baseline at
/// `foot`. `hand` gives the style and the size for each kind of text.
#[allow(clippy::too_many_arguments)]
pub fn turning(
    pen: &mut Pen,
    words: &mut Words,
    t: &Turn,
    hand: impl Fn(u8) -> (Hand, f32),
    (x, foot): (f32, f32),
    width: f32,
    right: bool,
) {
    let place = |l: &Laid| (if right { x - l.width() } else { x }, foot - l.rows[0].foot);
    let mut layer = |pen: &mut Pen, text: &str, kind: u8, digits: Option<&Digits>, (alpha, y): (f32, f32)| {
        if text.is_empty() || alpha <= 0.0 {
            return;
        }
        let (h, size) = hand(kind);
        let l = words.label(text, h, size, Some(width));
        pen.inside(0.0, y as f64, None, alpha, |pen| match digits {
            Some(d) if l.len == text.len() && l.width() < width - 1.0 => {
                rolling(pen, words, (text, &l), d, (h, size), t.comma, (x, foot), right)
            }
            _ => pen.words(&l, place(&l).0, place(&l).1, 1.0),
        })
    };
    let Some(f) = &t.fade else { return layer(pen, &t.new, t.kind.1, t.digits.as_ref(), (1.0, 0.0)) };
    // The end that both share stays where it is.
    let stays = if right { t.shared() } else { 0 };
    if stays == 0 {
        layer(pen, &f.text, f.kind, f.digits.as_ref(), f.old());
        layer(pen, &t.new, t.kind.1, t.digits.as_ref(), f.new());
        return;
    }
    let mut wide = |text: &str, kind: u8| {
        let (h, size) = hand(kind);
        words.label(text, h, size, Some(width))
    };
    let (old, new) = (wide(&f.text, f.kind), wide(&t.new, t.kind.1));
    let whole = new.width().max(old.width()) + 4.0;
    let tail = new.width() - new.x_of(0, t.new.len() - stays);
    let high = |x: f32, w: f32| Rect::new(x, foot - 60.0, w, 120.0);
    let put = |pen: &mut Pen, l: &Laid, (alpha, y): (f32, f32)| {
        pen.inside(0.0, y as f64, None, alpha, |pen| pen.words(l, place(l).0, place(l).1, 1.0))
    };
    pen.inside(0.0, 0.0, Some(high(x - tail, tail + 4.0)), 1.0, |pen| put(pen, &new, (1.0, 0.0)));
    pen.inside(0.0, 0.0, Some(high(x - whole, whole - tail)), 1.0, |pen| {
        put(pen, &old, f.old());
        put(pen, &new, f.new());
    });
}
/// A text whose digits are on their way.
#[allow(clippy::too_many_arguments)]
fn rolling(
    pen: &mut Pen,
    words: &mut Words,
    (text, whole): (&str, &Laid),
    d: &Digits,
    (h, size): (Hand, f32),
    comma: bool,
    (x, foot): (f32, f32),
    right: bool,
) {
    let mut one = |text: &str| words.label(text, h, size, None);
    let (zero, point) = (one("0").width(), one(if comma { "," } else { "." }).width());
    // From one digit to the next is less than a line, as in the island (seseragi/Roll.qml).
    let high = size * 0.85;
    let start = if right { x - whole.width() } else { x };
    let at = |i: usize| start + whole.x_of(0, i) + d.off(i, right, zero, point);
    for r in &d.words {
        pen.slip(&one(&text[r.clone()]), at(r.start), foot, 1.0);
    }
    let new = d.cells.iter().map(|c| (c, at(c.at.start), &text[c.at.clone()]));
    let gone: Vec<_> = d
        .gone
        .iter()
        .filter_map(|g| {
            let unit = d.cells.iter().find(|c| c.place == (g.cell.place.0, 0, false))?;
            let l = one(&g.text);
            let x = at(unit.at.start) + l.x_of(0, g.cell.at.start) - l.x_of(0, g.unit);
            Some((&g.cell, x, &g.text[g.cell.at.clone()]))
        })
        .collect();
    for (c, x, own) in new.chain(gone) {
        let (seen, foot) = (c.seen.value.clamp(0.0, 1.0) as f32, foot - 0.5 * high * c.rise.value as f32);
        let Some(s) = &c.spin else {
            pen.slip(&one(own), x, foot, seen);
            continue;
        };
        let (low, next, part) = digits::faces(s);
        for (n, y, a) in [(low, -part, 1.0 - 1.25 * part), (next, 1.0 - part, 1.25 * part - 0.25)] {
            if a > 0.0 {
                pen.slip(&one(&n.to_string()), x, foot + y * high, a * seen);
            }
        }
    }
}

/// How far the box of a line is filled, how much of the light is left in it, and, while that changes, the line in
/// its other state.
struct Ticked {
    full: f32,
    glow: f32,
    other: Option<Arc<Laid>>,
}
impl Ticked {
    fn still(s: &Shown) -> Ticked {
        Ticked { full: if s.lead == Lead::Tick(true) { 1.0 } else { 0.0 }, glow: 0.0, other: None }
    }
}

/// Draws a line without its answer, with its top left corner at 0, y.
fn line(
    pen: &mut Pen,
    s: &Shown,
    l: &Laid,
    y: f32,
    found: &[(Range<usize>, bool)],
    (tick, alpha): (&Ticked, f32),
    width: f32,
) {
    let ty = y + s.above;
    let tx = s.left();
    for (r, meant) in found {
        for n in 0..l.rows.len() {
            for (x, w) in l.stretches(n, r) {
                let b = Rect::new(tx + x - 1.5, ty + l.rows[n].foot - s.size * 0.98, w + 3.0, s.size * 1.32);
                pen.fill(
                    b,
                    4.0,
                    if *meant { Tone::Accent } else { Tone::Yellow },
                    if *meant { 0.42 } else { 0.24 } * alpha,
                );
            }
        }
    }
    for n in 0..l.rows.len() {
        let foot = ty + l.rows[n].foot;
        for r in &s.ground {
            for (x, w) in l.stretches(n, r) {
                pen.fill(Rect::new(tx + x, foot - 14.5, w, 20.0), 5.0, Tone::Hover, 0.6 * alpha);
            }
        }
        for r in &s.under {
            for (x, w) in l.stretches(n, r) {
                pen.fill(Rect::new(tx + x, foot + 3.0, w, 1.0), 0.0, Tone::Mark, 0.45 * alpha);
            }
        }
    }
    match s.lead {
        Lead::Dot => {
            pen.float(Rect::new(s.indent - 17.0, ty + l.rows[0].foot - 7.9, 5.0, 5.0), 2.5, Tone::Faint, alpha)
        }
        Lead::Tick(_) => {
            let b = Page::box_place(s, ty + l.rows[0].foot);
            // A drop lands in it, runs out to its edges and a little past them. Its light goes out once it lies still,
            // so that a long list of things done does not shine.
            let (full, glow) = (tick.full, tick.glow);
            pen.ring(b, 5.0, 1.5, Tone::Faint, (1.0 - full).max(0.0) * alpha);
            if full > 0.0 {
                let (drop, seen, sign) =
                    (b.within(8.0 * (1.0 - full)), (full * 3.0).min(1.0) * alpha, ((full - 0.7) / 0.3).clamp(0.0, 1.0));
                pen.float(drop, 5.0, Tone::Picked, seen);
                if glow > 0.0 {
                    pen.float(drop, 5.0, Tone::Accent, glow * seen);
                }
                pen.inside(0.0, 0.0, None, alpha, |pen| pen.tick(b, sign, 2.0, Tone::Mark));
                if glow > 0.0 {
                    pen.inside(0.0, 0.0, None, alpha * glow, |pen| pen.tick(b, sign, 2.0, Tone::OverAccent));
                }
            }
        }
        Lead::None => {}
    }
    if s.quote {
        pen.fill(Rect::new(1.0, ty, 2.5, l.height), 1.0, Tone::Line, alpha);
    }
    if let Some(w) = s.rule {
        pen.fill(Rect::new(0.0, (ty + l.height / 2.0).round(), w.min(width), 1.0), 0.0, Tone::Line, alpha);
        return;
    }
    for (c, x) in &s.cells {
        pen.words(c, *x, ty + l.rows[0].foot - c.rows[0].foot, alpha);
    }
    if let Some(other) = &tick.other {
        // The stroke runs through the words, over the rows one after another, and they are done behind its tip.
        let (done, open) = if s.lead == Lead::Tick(true) { (l, &**other) } else { (&**other, l) };
        let mut left = l.rows.iter().map(|r| r.width).sum::<f32>() * tick.full.clamp(0.0, 1.0);
        for r in &l.rows {
            let from = r.letters.iter().map(|c| c.x).fold(f32::MAX, f32::min).min(width);
            let run = left.min(r.width);
            left -= run;
            let at = Rect::new(tx + from, ty + r.top, run, l.line);
            pen.inside(0.0, 0.0, Some(Rect::new(at.x - 4.0, at.y, run + 4.0, at.h)), 1.0, |pen| {
                pen.words(done, tx, ty, alpha)
            });
            pen.inside(0.0, 0.0, Some(Rect::new(at.x + run, at.y, r.width - run + 6.0, at.h)), 1.0, |pen| {
                pen.words(open, tx, ty, alpha)
            });
            if run > 0.0 {
                pen.fill(Rect::new(at.x, ty + r.foot - 5.0, run, 1.0), 0.0, Tone::Faint, alpha);
            }
        }
        return;
    }
    pen.words(l, tx, ty, alpha);
    for r in &s.through {
        for n in 0..l.rows.len() {
            for (x, w) in l.stretches(n, r) {
                pen.fill(Rect::new(tx + x, ty + l.rows[n].foot - 5.0, w, 1.0), 0.0, Tone::Faint, alpha);
            }
        }
    }
}
/// The matches in a line, by their ranges in the text as shown.
fn found_in(p: &Page, s: &Shown, i: usize) -> Vec<(Range<usize>, bool)> {
    let at = p.at(i);
    let from = p.found.partition_point(|r| r.end <= at.start);
    p.found[from..]
        .iter()
        .enumerate()
        .take_while(|(_, r)| r.start < at.end)
        .map(|(n, r)| {
            (s.range(&(r.start.saturating_sub(at.start)..r.end.min(at.end) - at.start)), p.meant == Some(from + n))
        })
        .collect()
}
fn answer(words: &mut Words, s: &Shown, width: f32) -> Option<(Arc<Laid>, bool)> {
    let a = s.answer.as_ref().filter(|a| !a.shown.is_empty())?;
    let hand = if a.good { Hand::new(Face::Text, 500, Tone::Mark) } else { Hand::new(Face::Text, 400, Tone::Faint) };
    Some((words.label(&a.shown, hand, if a.good { BODY } else { 13.0 }, Some(width * 0.5)), a.good))
}
/// Draws the ground of code, under everything drawn since `items`.
fn code_ground(pen: &mut Pen, items: usize, code: Option<(f64, f64)>, width: f32) {
    let Some((a, b)) = code else { return };
    let n = pen.items.len();
    pen.fill(Rect::new(-6.0, a as f32 - 7.0, width + 12.0, (b - a) as f32 + 14.0), 10.0, Tone::Raised, 1.0);
    if pen.items.len() > n {
        let last = pen.items.remove(n);
        pen.items.insert(items, last);
    }
}

impl App {
    pub fn scene(&mut self) -> Scene {
        self.leave_mode();
        self.words.turn();
        self.hots.clear();
        self.live_ready();
        let mut pen = Pen::new(self.words.scale);
        if self.grid.is_some() {
            pen.fill(self.whole(), 0.0, Tone::Ground, 1.0);
            self.grid_scene(&mut pen);
        } else {
            self.near(&mut pen);
            self.hold_draw(&mut pen);
            self.aim_draw(&mut pen);
            self.offers_draw(&mut pen);
            self.peek_draw(&mut pen);
        }
        self.choose_draw(&mut pen);
        self.palette_draw(&mut pen);
        self.lift_draw(&mut pen);
        if self.fall.is_some() {
            self.fall_draw(&mut pen);
        }
        self.told(&mut pen);
        self.menu_draw(&mut pen);
        Scene::new(pen.items)
    }

    /// One note, or two, filling the window.
    pub(crate) fn near(&mut self, pen: &mut Pen) {
        pen.fill(self.whole(), 0.0, Tone::Ground, 1.0);
        let (over, all, low) = (self.beside.as_ref().is_some_and(|b| b.over), self.whole().h, self.low());
        if over {
            self.other(pen);
        }
        let (left, wide) = self.pane(false);
        if over {
            pen.fill(Rect::new(left, 0.0, wide, all), 0.0, Tone::Ground, 1.0);
            pen.fill(Rect::new(left, 14.0, 1.0, low - 28.0), 0.0, Tone::Line, 0.7 * (left / 24.0).clamp(0.0, 1.0));
        }
        let seen = self.row(pen);
        self.head(pen, &seen);
        for (id, near) in &seen {
            self.corner(pen, id, false, two(1.0 - (1.0 - near) * 2.0).1);
            self.foot(pen, id, false, two(1.0 - (1.0 - near) * 2.0).1);
        }
        self.runs_said(pen);
        if self.beside.is_some() && !over {
            self.other(pen);
        }
        // The old picture fades out, in the part where something has changed.
        if let Some((sheet, going)) = &self.was {
            let half = (self.w / 2.0).round();
            let other = self.pane(true).0;
            let (dx, x, w) = match &self.beside {
                Some(b) if b.over => (left - half, left, self.w - left),
                Some(b) if !b.part.still() => (0.0, 0.0, if b.part.goal > 0.0 { other } else { half.min(other) }),
                _ => (0.0, 0.0, self.w),
            };
            // One fades out before the other fades in, as text over text cannot be read.
            let p = 1.0 - going.value as f32;
            let r = Rect::new(x, 0.0, w, all);
            pen.fill(r, 0.0, Tone::Ground, 1.0 - ((p - 0.3) / 0.7).clamp(0.0, 1.0));
            pen.inside(0.0, 0.0, Some(r), (1.0 - 2.2 * p).clamp(0.0, 1.0), |pen| {
                let (w, h) =
                    sheet.sizes.first().map_or((0.0, 0.0), |s| (s.0 as f32 / pen.scale, s.1 as f32 / pen.scale));
                pen.sheet(sheet, Rect::new(dx, 0.0, w, h), 0.0, 1.0)
            });
        }
        self.find_draw(pen);
        self.past_bar(pen);
    }
    /// The note at the right.
    fn other(&mut self, pen: &mut Pen) {
        let Some((id, over)) = self.beside.as_ref().map(|b| (b.id.clone(), b.over)) else { return };
        let (x, w) = self.pane(true);
        pen.fill(Rect::new(x, 0.0, w + 1.0, self.whole().h), 0.0, Tone::Ground, 1.0);
        if !over {
            pen.fill(Rect::new(x, 14.0, 1.0, self.low() - 28.0), 0.0, Tone::Line, 0.7);
        }
        self.note(pen, &id, 0.0, true);
        self.corner(pen, &id, true, 1.0);
        self.foot(pen, &id, true, 1.0);
    }

    /// Draws the notes in view, and returns how near each is to its resting place (1).
    fn row(&mut self, pen: &mut Pen) -> Vec<(Id, f32)> {
        let at = self.flow.value;
        let wide = (self.pane(false).1 + GAP) as f64;
        let mut seen = vec![];
        for i in at.floor() as i64..=at.ceil() as i64 {
            let id = match &self.detour {
                Some((id, place)) if *place == i => Some(id.clone()),
                _ => usize::try_from(i).ok().and_then(|i| self.keep.notes().get(i)).map(|n| n.id.clone()),
            };
            let x = (i as f64 - at) * wide;
            if x.abs() >= self.w as f64 + 1.0 {
                continue;
            }
            match id {
                // It is shown at the right already.
                Some(id) if self.beside.as_ref().is_some_and(|b| b.id == id) => {}
                Some(id) => {
                    self.note(pen, &id, x, false);
                    seen.push((id, (1.0 - (i as f64 - at).abs()).max(0.0) as f32));
                }
                None if i == -1 => self.blank_part(pen, x, false, 1.0, true, None),
                None => {}
            }
        }
        seen
    }

    /// A note in the row, x pixels away from where it belongs.
    pub(crate) fn note(&mut self, pen: &mut Pen, id: &str, x: f64, right: bool) {
        self.open(id);
        let Some(mut p) = self.pages.remove(id) else { return };
        let mine = right || id == self.current;
        let front = mine && (right == self.right || !self.two());
        // An earlier version may be shown in its place.
        let mut was = None;
        if let Some(s) = self.slide.as_mut().filter(|s| s.id == *id) {
            std::mem::swap(&mut p, &mut s.page);
            was = Some(std::mem::take(&mut s.was));
        }
        let (x0, width) = self.column(right);
        let (px, pw) = self.pane(right);
        let z = self.taste.size;
        let view = Rect::new(px.max(0.0), HEAD, pw, self.low() - HEAD - FOOT);
        if mine && x == 0.0 && was.is_none() {
            self.hots.push((view, Hot::Note, right));
        }
        if p.composing().is_empty() && (p.empty() || p.hint.value > 0.0) {
            let (all, hint) = (p.empty(), p.hint.value as f32);
            self.blank_part(pen, x, right, hint, all, Some(id));
        }
        let top = p.top.value;
        pen.inside(x, 0.0, Some(view), 1.0, |pen| {
            let scale = pen.scale;
            // A bigger text size scales the whole note: all lengths grow together.
            pen.scale = scale * z;
            self.words.scale = scale * z;
            pen.inside((x0 / z) as f64, (HEAD / z) as f64 - top, None, 1.0, |pen| {
                self.lines(pen, &mut p, width / z, (mine, front, right), was.as_deref())
            });
            self.words.scale = scale;
            pen.scale = scale;
        });
        if mine && x == 0.0 {
            self.bar_draw(pen, &p, view, right);
        }
        // A line at the top shows that there is more above.
        let over = (top as f32 / 24.0).clamp(0.0, 1.0);
        pen.inside(x, 0.0, None, 1.0, |pen| {
            pen.fill(Rect::new(view.x, HEAD - 1.0, view.w, 1.0), 0.0, Tone::Line, over * 0.5)
        });
        if let (Some(w), Some(s)) = (was, self.slide.as_mut()) {
            std::mem::swap(&mut p, &mut s.page);
            s.was = w;
        }
        self.pages.insert(id.into(), p);
    }

    /// Draws the lines in view. `mine`: it can be clicked. `front`: it has the keys. `right`: it is the right one of two.
    fn lines(
        &mut self,
        pen: &mut Pen,
        p: &mut Page,
        width: f32,
        (mine, front, right): (bool, bool, bool),
        was: Option<&[Was]>,
    ) {
        let (x0, _) = self.column(right);
        let z = self.taste.size;
        let mut i = p.line_at(p.top.value.max(0.0));
        let mut y = p.y_of(i);
        let up = p.top.value;
        let end = up + p.view as f64 + 4.0;
        // From the note's coordinates to the window's.
        let hot = |r: Rect| Rect::new(x0 + r.x * z, HEAD + (r.y - up as f32) * z, r.w * z, r.h * z);
        let carets = p.ink.carets().to_vec();
        let written = front && was.is_none();
        let taken = self.lift.as_ref().filter(|_| written).map(|l| l.at.clone());
        let held = |p: &Page, i: usize| taken.as_ref().is_some_and(|t| t.contains(&p.at(i).start));
        let mut hots = vec![];
        let mut code: Option<(f64, f64)> = None;
        let items = pen.items.len();
        while i < p.lines() && y < end {
            let (s, l) = p.lay(&mut self.words, i, width, !written);
            let ty = y as f32 + s.above;
            let tx = s.left();
            if s.code {
                code = Some((code.map_or(ty as f64, |c| c.0), ty as f64 + l.height as f64));
            }
            let state = was.and_then(|w| w.get(i)).copied().unwrap_or(Was::Same);
            if state == Was::Then {
                pen.fill(Rect::new(-10.0, ty - 1.0, width + 20.0, l.height + 1.0), 4.0, Tone::Picked, 1.0);
                pen.fill(Rect::new(-10.0, ty - 1.0, 2.0, l.height + 1.0), 0.0, Tone::Accent, 1.0);
            }
            // The selection, behind the letters.
            if written {
                let at = p.at(i);
                for c in carets.iter().filter(|c| c.at != c.from) {
                    let r = c.range();
                    if r.end < at.start || r.start > at.end {
                        continue;
                    }
                    // The match one is at has a ground of its own.
                    if p.meant.and_then(|m| p.found.get(m)) == Some(&r) {
                        continue;
                    }
                    let part = s.range(&(r.start.saturating_sub(at.start)..r.end.min(at.end).saturating_sub(at.start)));
                    // Over a heading there is some room, which belongs to a selection that comes from above.
                    let over = if r.start < at.start && !s.code { s.above } else { 0.0 };
                    for n in 0..l.rows.len() {
                        let up = if n == 0 { over } else { 0.0 };
                        for (x, w) in l.stretches(n, &part) {
                            let top = ty + l.rows[n].top - up;
                            pen.fill(Rect::new(tx + x, top, w, l.line + up), 0.0, Tone::Picked, 1.0);
                        }
                    }
                    if r.end > at.end {
                        let n = l.rows.len() - 1;
                        let up = if n == 0 { over } else { 0.0 };
                        pen.fill(
                            Rect::new(tx + l.rows[n].width, ty + l.rows[n].top - up, 7.0, l.line + up),
                            0.0,
                            Tone::Picked,
                            1.0,
                        );
                    }
                }
            }
            if was.is_none() {
                self.live_under(pen, p, i, (&s, &l), ty, front);
            }
            let tick = p.ticks.iter().find(|t| t.0 == i).map_or_else(
                || Ticked::still(&s),
                |t| Ticked {
                    full: t.1.value as f32,
                    glow: (t.2.value as f32 * 2.2).clamp(0.0, 1.0),
                    other: (!t.1.still()).then(|| {
                        Page::toned(
                            &mut self.words,
                            &s,
                            width,
                            if s.lead == Lead::Tick(true) { Tone::Text } else { Tone::Faint },
                        )
                    }),
                },
            );
            line(
                pen,
                &s,
                &l,
                y as f32,
                &found_in(p, &s, i),
                (&tick, if state == Was::Since || held(p, i) { 0.38 } else { 1.0 }),
                width,
            );
            if state == Was::Since {
                for r in l.rows.iter().filter(|r| r.width > 0.0) {
                    pen.fill(Rect::new(tx, ty + r.foot - 5.0, r.width, 1.0), 0.0, Tone::Faint, 0.8);
                }
            }
            if let Some(f) = &s.picture {
                self.picture(pen, f, Rect::new(s.indent, ty + l.height, width - s.indent, 0.0));
            }
            if mine {
                if matches!(s.lead, Lead::Tick(_)) {
                    hots.push((hot(Page::box_place(&s, ty + l.rows[0].foot).within(-5.0)), Hot::Box(i), right));
                }
                // A bullet or a number can be taken, as the box can.
                let sign = if s.lead == Lead::Dot {
                    Some(Rect::new(s.indent - 25.0, ty + l.rows[0].top, 21.0, l.line))
                } else if s.lead == Lead::None && i > 0 && !s.code && s.cells.is_empty() {
                    number(&s.text).map(|n| Rect::new(tx, ty + l.rows[0].top, l.x_of(0, n), l.line))
                } else {
                    None
                };
                if let Some(r) = sign {
                    hots.push((hot(r), Hot::Grip(i), right));
                }
                for (r, to) in &s.links {
                    let r = s.range(r);
                    for n in 0..l.rows.len() {
                        for (x, w) in l.stretches(n, &r) {
                            hots.push((
                                hot(Rect::new(tx + x, ty + l.rows[n].top, w, l.line)),
                                Hot::Link(to.clone()),
                                right,
                            ));
                        }
                    }
                }
            }
            let row = &l.rows[l.rows.len() - 1];
            let place = |w: f32| Rect::new(width - w - 9.0, ty + row.top + (l.line - 25.0) / 2.0, w + 18.0, 25.0);
            let at = p.at(i);
            let timer = p.reading().clocks.iter().find(|c| c.at.start >= at.start && c.at.start <= at.end).cloned();
            if let Some(c) = timer {
                let run = self.run_of(&p.id, &c.name).filter(|r| r.what == c.what).cloned();
                let (said, part) =
                    run.as_ref().map_or_else(|| (clocks::waiting(&c.what, self.now), 0.0), |r| r.face(self.now));
                let on = run.as_ref().is_some_and(|r| r.held.is_none());
                let t = self.words.label(
                    &said,
                    Hand::new(Face::Figures, 500, if run.is_some() { Tone::Mark } else { Tone::Soft }),
                    15.0,
                    None,
                );
                let b = place(t.width() + 24.0);
                if mine {
                    let r = hot(b);
                    if self.over().is_some_and(|q| r.has(q.0, q.1)) {
                        pen.fill(b, 7.0, Tone::Picked, 1.0);
                    }
                    hots.push((r, Hot::Clock(i), right));
                }
                pen.words(&t, b.x + 9.0, ty + row.foot - t.rows[0].foot, 1.0);
                let d = Rect::new(b.x + b.w - 25.0, b.y + 4.5, 16.0, 16.0);
                if on {
                    pen.ring(d, 8.0, 1.5, Tone::Line, 1.0);
                    pen.arc(d, part, 1.0, 1.6, Tone::Accent, 1.0);
                    for x in [5.6, 8.9] {
                        pen.fill(Rect::new(d.x + x, d.y + 5.0, 1.6, 6.0), 0.0, Tone::Mark, 1.0);
                    }
                } else {
                    let q = |x: f32, y: f32| (d.x + x, d.y + y);
                    for (a, b) in
                        [(q(5.0, 3.5), q(12.5, 8.0)), (q(12.5, 8.0), q(5.0, 12.5)), (q(5.0, 12.5), q(5.0, 3.5))]
                    {
                        pen.stroke(a, b, 1.5, Tone::Mark, 1.0);
                    }
                }
            } else {
                let copied = mine && self.copied.is_some_and(|c| c.0 == i && c.2.is_none()) && right == self.right;
                let (text, kind) = match s.answer.as_ref().filter(|a| !a.shown.is_empty()) {
                    _ if copied => ("Copied", 2),
                    Some(a) => (a.shown.as_str(), u8::from(a.good)),
                    None => ("", 1),
                };
                // An answer that comes into view does not animate.
                let t = p.said.entry(i).or_insert_with(|| Turn::new(text, kind));
                t.comma = self.taste.ways.comma();
                if t.to(text, kind) && self.taste.still {
                    t.rest();
                }
                let hand = |kind| {
                    (
                        Hand::new(
                            Face::Text,
                            if kind == 0 { 400 } else { 500 },
                            [Tone::Faint, Tone::Mark, Tone::Green][kind as usize],
                        ),
                        if kind == 0 { 13.0 } else { BODY },
                    )
                };
                if kind > 0 && !text.is_empty() && mine && was.is_none() {
                    let b = place(self.words.label(text, hand(kind).0, BODY, Some(width * 0.5)).width());
                    let r = hot(b);
                    if self.over().is_some_and(|q| r.has(q.0, q.1)) {
                        pen.fill(b, 7.0, Tone::Picked, 1.0);
                    }
                    hots.push((r, Hot::Answer(i), right));
                }
                if !(t.still() && t.new.is_empty()) {
                    turning(pen, &mut self.words, t, hand, (width, ty + row.foot), width * 0.5, true);
                }
            }
            y += p.high(i) as f64;
            i += 1;
        }
        // Forget the answers of lines out of view.
        if p.said.len() > 200 {
            let (a, b) = (p.line_at(up.max(0.0)), i);
            p.said.retain(|l, _| (a..b).contains(l));
        }
        code_ground(pen, items, code, width);
        if written {
            self.lift_mark(pen, p, width);
        }
        if written && !(self.two() && right != self.right) {
            let block = self.orders().then(|| self.modes.at(&p.ink));
            if p.caret.is_none() || p.block != block {
                p.block = block;
                p.glide(&mut self.words);
            }
            if let (Some(c), true) = (
                p.caret,
                self.active && !p.ticked && !self.aiming() && self.find.as_ref().is_none_or(|f| f.open.goal == 0.0),
            ) {
                let (x, y, h) = (c[0].value as f32, c[1].value as f32, c[2].value as f32);
                if let Some(at) = block {
                    let next = p.text()[at..].chars().next().filter(|c| *c != '\n').map_or(at, |c| at + c.len_utf8());
                    let wide = p.spot(&mut self.words, next).0 - p.spot(&mut self.words, at).0;
                    let wide = if wide.abs() < 2.0 || next == at { 8.0 } else { wide };
                    pen.float(Rect::new(x + wide.min(0.0), y, wide.abs(), h), 2.0, Tone::Accent, 0.42);
                } else {
                    pen.float(Rect::new(x - 1.0, y, 2.0, h), 1.0, Tone::Accent, 1.0);
                }
                let lead = p.lead();
                for o in carets.iter().filter(|o| o.at != lead) {
                    let (x, y, h) = p.spot(&mut self.words, o.at);
                    pen.float(Rect::new(x - 1.0, y as f32, 2.0, h), 1.0, Tone::Companion, 1.0);
                }
            }
        }
        self.hots.extend(hots);
    }

    /// The last two rows of a note that does not fit, by line and row, and how pale they are: they say that it goes on.
    fn goes_on(&mut self, p: &mut Page, width: f32, high: f32) -> Vec<(usize, usize, f32)> {
        let (mut y, mut all) = (0.0f32, vec![]);
        for i in 0..p.lines() {
            let (s, l) = p.lay(&mut self.words, i, width, true);
            let blank = s.text.trim().is_empty() && s.cells.is_empty() && s.lead == Lead::None && s.picture.is_none();
            let rows = ((high - y - s.above) / l.line).floor().max(0.0) as usize;
            if !blank {
                all.extend((0..l.rows.len().min(rows)).map(|r| (i, r)));
                if rows < l.rows.len() {
                    let last = all.len().saturating_sub(2);
                    return all[last..].iter().zip([0.7, 0.35]).map(|(r, a)| (r.0, r.1, a)).collect();
                }
            }
            y += l.height + s.above + if i == 0 { 2.0 } else { 0.0 };
            if let Some(f) = &s.picture {
                y += self.words.pictures.height(f, width - s.indent);
            }
        }
        vec![]
    }

    /// The beginning of a note, small, with as many whole rows as fit into `r`.
    pub(crate) fn small(&mut self, pen: &mut Pen, p: &mut Page, r: Rect, zoom: f32) {
        let scale = pen.scale;
        let (width, high) = (r.w / zoom, r.h / zoom);
        pen.scale = scale * zoom;
        self.words.scale = scale * zoom;
        pen.inside((r.x / zoom) as f64, (r.y / zoom) as f64, None, 1.0, |pen| {
            let (mut y, mut code) = (0.0f32, None);
            let items = pen.items.len();
            let pale = self.goes_on(p, width, high);
            for i in 0..p.lines() {
                let (s, l) = p.lay(&mut self.words, i, width, true);
                let rows = ((high - y - s.above) / l.line).floor();
                if rows < 1.0 {
                    break;
                }
                let seen = (l.height.min(rows * l.line) + s.above).round();
                if s.code {
                    code = Some((code.map_or(y as f64, |c: (f64, f64)| c.0), (y + seen) as f64));
                }
                let found = found_in(p, &s, i);
                let said = answer(&mut self.words, &s, width);
                let mut part = |from: f32, to: f32, alpha: f32| {
                    pen.inside(0.0, 0.0, Some(Rect::new(-12.0, y + from, width + 24.0, to - from)), alpha, |pen| {
                        line(pen, &s, &l, y, &found, (&Ticked::still(&s), 1.0), width);
                        if let Some((t, _)) = &said {
                            let row = &l.rows[l.rows.len() - 1];
                            pen.words(t, width - t.width(), y + s.above + row.foot - t.rows[0].foot, 1.0);
                        }
                    })
                };
                let mut from = 0.0;
                for &(_, row, alpha) in pale.iter().filter(|r| r.0 == i) {
                    let top = (s.above + l.rows[row].top).round();
                    if top > from {
                        part(from, top, 1.0);
                    }
                    from = (top + l.line).min(seen);
                    part(top, from, alpha);
                }
                if from < seen {
                    part(from, seen, 1.0);
                }
                y += l.height + s.above + if i == 0 { 2.0 } else { 0.0 };
                if let Some(f) = &s.picture {
                    let h = self.words.pictures.height(f, width - s.indent);
                    pen.inside(0.0, 0.0, Some(Rect::new(0.0, y, width, (high - y).max(0.0))), 1.0, |pen| {
                        self.picture(pen, f, Rect::new(s.indent, y, width - s.indent, 0.0))
                    });
                    y += h;
                }
            }
            code_ground(pen, items, code, width);
        });
        self.words.scale = scale;
        pen.scale = scale;
    }
}
