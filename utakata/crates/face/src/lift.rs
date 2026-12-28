//! Taking a list item by its bullet, its number or its box and putting it elsewhere, with all that is
//! nested below it. Up and down is its place, sideways how deep it is nested.
use crate::{
    app::{App, FOOT, HEAD, Hot},
    look::Tone,
    page::Page,
    paint::Rect,
    pen::Pen,
    view::sheet,
    water::{self, Spring},
    words::{Face, Hand},
};
use std::ops::Range;
use utakata_ink::Act;
use utakata_think::Kind;

/// A step inwards, as in `page.rs`.
const STEP: f32 = 24.0;

pub(crate) struct Lift {
    /// The item and all below it.
    pub at: Range<usize>,
    /// Where it was taken, and how deep it was then.
    x: f32,
    deep: usize,
    /// Before which line it would go, and with which indent.
    to: usize,
    wide: usize,
    /// Where the mark for that place is drawn.
    mark: [Spring; 2],
    said: String,
}
impl Lift {
    pub fn still(&self) -> bool {
        self.mark.iter().all(Spring::still)
    }
    pub fn tick(&mut self, dt: f64) {
        for s in &mut self.mark {
            s.tick(dt);
        }
    }
}

/// What can be taken: the number at the beginning of a line as shown. A bullet or a box has its own place.
pub(crate) fn number(text: &str) -> Option<usize> {
    let at = text.len() - text.trim_start().len();
    let n = text[at..].bytes().take_while(u8::is_ascii_digit).count();
    let rest = &text[at + n..];
    (n > 0 && n < 5 && (rest.starts_with(". ") || rest.starts_with(") "))).then_some(at + n + 1)
}

impl App {
    /// The pointer moves with a bullet held: the item comes along. Returns whether one does.
    pub(crate) fn lift_point(&mut self, x: f32, y: f32) -> bool {
        if let Some(((Hot::Box(i) | Hot::Grip(i), _), (a, b))) = self.held
            && (x - a).hypot(y - b) > 4.0
        {
            self.held = None;
            let id = self.front();
            if !self.may_change(&id) {
                return true;
            }
            let p = self.page();
            if i >= p.lines() {
                return false;
            }
            let start = p.at(i).start;
            let Some(end) = p.ink.item(start) else { return false };
            let (deep, wide) = p
                .ink
                .rungs(start, start)
                .into_iter()
                .find(|r| r.1 == p.ink.indent(start))
                .unwrap_or((p.reading().lines.get(i).map_or(0, |l| l.depth as usize), p.ink.indent(start)));
            let said = p.shown(i, true).text;
            let mark =
                [Spring::new(p.y_of(i), water::SNAP, 0.1), Spring::new((deep as f32 * STEP) as f64, water::SNAP, 0.1)];
            self.lift = Some(Lift { at: start..end, x: a, deep, to: start, wide, mark, said });
        }
        if self.lift.is_none() {
            return false;
        }
        self.lift_to(x, y);
        true
    }
    fn lift_to(&mut self, x: f32, y: f32) {
        let z = self.taste.size;
        let Some(mut l) = self.lift.take() else { return };
        let p = self.page();
        let y = p.top.value + ((y - HEAD) / z) as f64;
        let i = p.line_at(y);
        let i = if y > p.y_of(i) + p.high(i) as f64 / 2.0 { i + 1 } else { i };
        // The title stays the title.
        let first = usize::from(p.kind == Kind::List || p.ink.item(0).is_none());
        let i = i.max(first);
        let mut to = if i < p.lines() { p.at(i).start } else { p.text().len() };
        if l.at.contains(&to) || to == l.at.end {
            to = l.at.start;
        }
        let rungs = p.ink.rungs(l.at.start, to);
        let want = l.deep as f32 + (x - l.x) / z / STEP;
        let Some((deep, wide)) =
            rungs.into_iter().min_by(|a, b| (a.0 as f32 - want).abs().total_cmp(&(b.0 as f32 - want).abs()))
        else {
            self.lift = Some(l);
            return;
        };
        (l.to, l.wide) = (to, wide);
        l.mark[0].go(if to == p.text().len() && i >= p.lines() { p.height() } else { p.y_of(p.line_of(to)) });
        l.mark[1].go((deep as f32 * STEP) as f64);
        self.lift = Some(l);
    }
    /// The button is released: the item goes there, in one step of undo.
    pub(crate) fn lift_drop(&mut self) {
        let Some(l) = self.lift.take() else { return };
        let p = self.page();
        if l.at.end > p.text().len()
            || p.ink.item(l.at.start) != Some(l.at.end)
            || l.to == l.at.start && l.wide == p.ink.indent(l.at.start)
        {
            return;
        }
        // The caret goes along, so that one sees where it went.
        let at = p.at(p.line_of(l.at.start)).end;
        self.act(Act::Put { at, select: false });
        self.act(Act::Carry { line: l.at.start, to: l.to, wide: l.wide });
        self.learned("nest");
    }
    /// Draws the place it would go to, in the note.
    pub(crate) fn lift_mark(&self, pen: &mut Pen, p: &Page, width: f32) {
        let Some(l) = self.lift.as_ref().filter(|l| l.at.end <= p.text().len()) else { return };
        let (x, y) = (l.mark[1].value as f32, l.mark[0].value as f32);
        pen.float(Rect::new(x + 7.0, y - 1.0, (width - x - 7.0).max(20.0), 2.0), 1.0, Tone::Accent, 1.0);
        pen.float(Rect::new(x, y - 3.5, 7.0, 7.0), 3.5, Tone::Accent, 1.0);
    }
    /// Draws the item at the pointer.
    pub(crate) fn lift_draw(&mut self, pen: &mut Pen) {
        let (Some(l), Some((x, y))) = (&self.lift, self.pointer) else { return };
        let said = self.words.label(
            l.said.trim(),
            Hand::new(Face::Text, 500, Tone::Text),
            13.0,
            Some((self.w * 0.5).min(280.0)),
        );
        let w = said.width().max(12.0) + 24.0;
        let r = Rect::new(
            (x + 12.0).min(self.w - w - 8.0).max(8.0).round(),
            (y + 8.0).min(self.h - FOOT).round(),
            w,
            said.height + 12.0,
        );
        sheet(pen, r, 9.0, self.look.light);
        pen.words(&said, r.x + 12.0, r.y + 6.0, 1.0);
    }
}
