//! The strips above and below the notes: the notes with a number, the dots, the buttons, the count
//! of words, the timers and the messages.
use super::{sheet, turning, two};
use crate::{
    app::{App, FOOT, Hot},
    keys::Do,
    look::Tone,
    menu::BUTTONS,
    paint::Rect,
    pen::Pen,
    roll::Turn,
    words::{Face, Hand, Laid, Wish},
};
use std::sync::Arc;
use utakata_keep::Id;
use utakata_think::Ways;

impl App {
    /// The slots, with a mark on that of the current note, and the dots for its place in the row.
    pub(super) fn head(&mut self, pen: &mut Pen, seen: &[(Id, f32)]) {
        let (x0, _) = self.column(false);
        let mut slots: Vec<(u8, Id)> = self.keep.notes().iter().filter_map(|n| Some((n.slot?, n.id.clone()))).collect();
        slots.sort();
        let mut x = x0 - 6.0;
        slots.truncate(self.slots_fit());
        for (n, id) in slots {
            let r = Rect::new(x, 12.0, 24.0, 22.0);
            let near = seen.iter().filter(|s| s.0 == id).map(|s| s.1).fold(0.0, f32::max);
            if self.over().is_some_and(|p| r.has(p.0, p.1)) {
                pen.fill(r, 7.0, Tone::Hover, 1.0 - near);
            }
            pen.fill(r, 7.0, Tone::Hover, near);
            for (tone, a) in [(Tone::Faint, 1.0 - near), (Tone::Text, near)] {
                if a <= 0.0 {
                    continue;
                }
                let l = self.words.label(&n.to_string(), Hand::new(Face::Text, 500, tone), 12.0, None);
                pen.words(&l, r.x + (r.w - l.width()) / 2.0, r.y + (r.h - l.height) / 2.0, a);
            }
            self.hots.push((r, Hot::Go(id), false));
            x += 27.0;
        }
        self.dots(pen);
    }
    /// Where the buttons in the corner begin, on the left side.
    fn before_buttons(&self) -> f32 {
        let (x0, width) = self.column(false);
        x0 + width - BUTTONS - 8.0
    }
    /// How many slots there is room for beside the buttons.
    fn slots_fit(&self) -> usize {
        ((self.before_buttons() - self.column(false).0 + 6.0) / 27.0).max(0.0) as usize
    }
    /// The middle of the dots and half their width: in the middle of the window, or else between the slots
    /// and the buttons. None where they do not fit.
    fn dots_at(&self) -> Option<(f32, f32)> {
        let n = self.keep.notes().len();
        if n < 2 {
            return None;
        }
        let half = (n as f32 - 1.0).min(2.0 * self.dots_most() + 2.0) * 6.0 + 9.5;
        let (px, pw) = self.pane(false);
        let slots = self.keep.notes().iter().filter(|n| n.slot.is_some()).count().min(self.slots_fit());
        let (low, high) = (self.column(false).0 - 6.0 + 27.0 * slots as f32 + 8.0 + half, self.before_buttons() - half);
        (low <= high).then(|| ((px + pw / 2.0).clamp(low, high), half))
    }
    fn dots_most(&self) -> f32 {
        if self.beside.is_some() { 2.0 } else { 4.0 }
    }
    /// When a note was last changed, and whatever else there is to say about it.
    pub(super) fn corner(&mut self, pen: &mut Pen, id: &str, right: bool, alpha: f32) {
        let (x0, width) = self.column(right);
        let quiet = self.two() && right != self.right;
        let Some(n) = self.keep.note(id) else { return };
        let mut said = vec![];
        if self.collecting && !quiet {
            said.push("Collecting".to_string());
        }
        if n.locked {
            said.push("Locked".into());
        }
        let (locked, when) = (n.locked, ago(n.changed.max(n.made), self.now, self.taste.offset, &self.taste.ways));
        // While the pointer is in the window, its buttons take the place of the time.
        let hands = if quiet || !(right || id == self.current) { 0.0 } else { self.hands.value as f32 };
        let mut end = x0 + width;
        if hands > 0.0 {
            end = self.head_buttons(pen, id, right, end, alpha * hands);
        }
        if hands < 1.0 {
            said.push(when);
        }
        let (words, there) = if hands >= 1.0 { (1.0, end - 8.0) } else { ((1.0 - 2.0 * hands).max(0.0), x0 + width) };
        // What does not fit beside the slots and the dots is left out, the time first.
        let from = if right {
            x0
        } else {
            let slots = self.keep.notes().iter().filter(|n| n.slot.is_some()).count().min(self.slots_fit());
            self.dots_at().map_or(x0 - 6.0 + 27.0 * slots as f32, |(mid, half)| mid + half) + 10.0
        };
        let l = loop {
            if said.is_empty() {
                return;
            }
            let l = self.words.label(&said.join("  ·  "), Hand::new(Face::Text, 400, Tone::Faint), 12.0, None);
            if l.width() <= there - from {
                break l;
            }
            said.pop();
        };
        pen.words(&l, there - l.width(), 23.0 - l.height / 2.0, alpha * words);
        if locked && hands >= 1.0 {
            self.hots.push((
                Rect::new(there - l.width() - 6.0, 12.0, l.width() + 10.0, 22.0),
                Hot::Do(Do::Lock),
                right,
            ));
        }
    }
    /// A dot for each note near by. That of the current note is longer.
    fn dots(&mut self, pen: &mut Pen) {
        let n = self.keep.notes().len();
        if n < 2 {
            return;
        }
        const STEP: f32 = 12.0;
        let most = self.dots_most();
        let Some((middle, _)) = self.dots_at() else { return };
        let at = self.flow.value as f32;
        let mid =
            if n as f32 <= 2.0 * most + 1.0 { (n as f32 - 1.0) / 2.0 } else { at.clamp(most, n as f32 - 1.0 - most) };
        for i in (mid - most - 1.0).floor().max(0.0) as usize..n.min((mid + most + 2.0).ceil() as usize) {
            let off = i as f32 - mid;
            let seen = (most + 1.0 - off.abs()).clamp(0.0, 1.0);
            let near = (1.0 - (i as f32 - at).abs()).clamp(0.0, 1.0);
            let w = 5.0 + 9.0 * near;
            // The long one pushes the others aside, so that the gaps stay the same.
            let push = ((i as f32 - at).clamp(-1.0, 1.0)) * 4.5;
            let x = middle + off * STEP + push - w / 2.0;
            let r = Rect::new(x, 20.5, w, 5.0);
            pen.float(r, 2.5, Tone::Line, seen * (1.0 - near));
            let id = self.keep.notes()[i].id.clone();
            self.hots.push((Rect::new(x - 3.0, 12.0, w + 6.0, 22.0), Hot::Go(id), false));
        }
        // The current one is a drop that runs over: its front is there first, its back follows, and it is thin between.
        let (low, part) = (at.floor(), at - at.floor());
        let ease = |t: f32| {
            let t = t.clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let (back, front) = (low + ease(part * 1.7 - 0.7), low + ease(part * 1.7));
        let (a, b) = (middle + (back - mid) * STEP - 7.0, middle + (front - mid) * STEP + 7.0);
        let high = 5.0 - 1.8 * ((b - a - 14.0) / STEP).clamp(0.0, 1.0);
        pen.float(Rect::new(a, 23.0 - high / 2.0, b - a, high), high / 2.0, Tone::Accent, 1.0);
    }

    /// The total of a note, and its number of words.
    pub(super) fn foot(&mut self, pen: &mut Pen, id: &str, right: bool, alpha: f32) {
        let (x0, width) = self.column(right);
        let line = self.low() - FOOT + (FOOT - 6.0) / 2.0;
        let faint = Hand::new(Face::Text, 400, Tone::Faint);
        let Some(p) = self.pages.get(id) else { return };
        let (comes, kind) =
            p.reading().foot.as_ref().map_or((String::new(), 1), |f| (f.shown.clone(), u8::from(f.good)));
        let mine = right == (self.right && self.two());
        let count = self.counted.as_ref().filter(|c| c.0 == id && c.1 > 0).map_or(String::new(), |c| {
            if c.1 == 1 { "1 word".into() } else { format!("{} words", self.taste.ways.parted(&c.1.to_string())) }
        });
        // What links here, or which of the places found this is, stands before the number of words.
        let linked = self.foot_links(id).filter(|_| mine || !self.two());
        let count = match &linked {
            Some((l, _)) if count.is_empty() => l.clone(),
            Some((l, _)) => format!("{l}  ·  {count}"),
            None => count,
        };
        let mut feet = std::mem::take(&mut self.feet);
        let mut turn = |name: String, text: &str, kind: u8, first: &str| {
            let t = feet.entry(name).or_insert_with(|| Turn::new(first, kind));
            t.comma = self.taste.ways.comma();
            if t.to(text, kind) && self.taste.still {
                t.rest();
            }
            t.clone()
        };
        // Where both do not fit, the total comes first.
        let left = if mine {
            self.mode_said().map_or(0.0, |m| {
                self.words.label(&m, Hand::new(Face::Text, 500, Tone::Soft), 12.0, Some(160.0)).width() + 18.0
            })
        } else {
            0.0
        };
        let need = left + self.words.label(&comes, Hand::new(Face::Text, 500, Tone::Mark), 13.0, None).width();
        let counted = self.words.label(&count, faint, 12.0, None).width();
        let (count, counted) = if need + 18.0 + counted > width { (String::new(), 0.0) } else { (count, counted) };
        let (comes, count) = (turn(id.into(), &comes, kind, &comes), turn(format!("{id} words"), &count, 0, ""));
        self.feet = feet;
        if let Some((l, d)) = linked.filter(|l| alpha == 1.0 && count.new.starts_with(&l.0)) {
            let w = self.words.label(&l, faint, 12.0, None).width();
            let r = Rect::new(x0 + width - counted - 7.0, line - 13.0, w + 14.0, 26.0);
            if self.over().is_some_and(|q| r.has(q.0, q.1)) {
                pen.fill(r, 7.0, Tone::Hover, 0.6);
            }
            self.hots.push((r, Hot::Do(d), right));
        }
        // Where a message lies over the foot, and how much of it is there.
        let told = self.said_place().map(|(_, r)| r).filter(|r| r.y + r.h > line - 8.0);
        let told = told.zip(self.said.as_ref().map(|s| s.2.value.clamp(0.0, 1.0) as f32));
        pen.inside(0.0, 0.0, None, alpha, |pen| {
            turning(pen, &mut self.words, &count, |_| (faint, 12.0), (x0 + width, line + 4.3), width, true);
            let mut x = x0;
            if let Some(m) = self.mode_said().filter(|_| mine) {
                let l = self.words.label(&m, Hand::new(Face::Text, 500, Tone::Soft), 12.0, Some(160.0));
                pen.words(&l, x, line - l.height / 2.0, 1.0);
                x += l.width() + 18.0;
            }
            // All that the number of words leaves.
            let room = (width - (x - x0) - if counted > 0.0 { counted + 18.0 } else { 0.0 }).max(40.0);
            // A hint stands behind the total, whole or not at all.
            if let Some((says, seen)) =
                self.teach.now.as_ref().filter(|n| n.2 == id && mine).map(|n| (n.1.clone(), n.4.value as f32))
            {
                let l = self.words.label(&says, faint, 12.0, None);
                let from = if comes.new.is_empty() {
                    0.0
                } else {
                    self.words.label(&comes.new, Hand::new(Face::Text, 500, Tone::Mark), 13.0, None).width() + 18.0
                };
                if from + l.width() <= room {
                    // It gives way to a message that would cut it off in the middle of a word.
                    let cut = told.filter(|(r, _)| r.x < x + from + l.width() + 12.0).map_or(0.0, |(_, part)| part);
                    pen.words(&l, x + from, line - l.height / 2.0, seen * (1.0 - cut));
                }
            }
            turning(
                pen,
                &mut self.words,
                &comes,
                |k| (if k == 0 { faint } else { Hand::new(Face::Text, 500, Tone::Mark) }, 13.0),
                (x, line + 4.7),
                room,
                false,
            );
        });
    }
    /// Running timers, shown in every note.
    pub(super) fn runs_said(&mut self, pen: &mut Pen) {
        let (x0, width) = self.column(false);
        let y = self.low() - FOOT;
        let mid = |l: &Laid| y + (FOOT - 6.0 - l.height) / 2.0;
        let faint = Hand::new(Face::Text, 400, Tone::Faint);
        let words = self.feet.get(&format!("{} words", self.current)).map(|t| t.new.clone()).filter(|t| !t.is_empty());
        let mut x = x0 + width - words.map_or(0.0, |t| self.words.label(&t, faint, 12.0, None).width() + 18.0);
        // The total and the mode stand at the left.
        let total = self.feet.get(&self.current).map(|t| t.new.clone()).filter(|t| !t.is_empty());
        let mut from = x0
            + total.map_or(0.0, |t| {
                self.words.label(&t, Hand::new(Face::Text, 500, Tone::Mark), 13.0, None).width() + 18.0
            });
        if let Some(m) = self.mode_said().filter(|_| !(self.right && self.two())) {
            from += self.words.label(&m, Hand::new(Face::Text, 500, Tone::Soft), 12.0, None).width() + 18.0;
        }
        let runs: Vec<_> = self.runs.iter().rev().take(2).cloned().collect();
        let most = if runs.len() > 1 { width * 0.3 } else { width };
        for r in runs {
            let (said, part) = r.face(self.now);
            let t = self.words.label(
                &said,
                Hand::new(Face::Text, 500, if r.held.is_none() { Tone::Mark } else { Tone::Faint }),
                12.0,
                None,
            );
            // Its name has the room that is left, and goes where that is too little for it.
            let room = x - from - 26.0 - t.width();
            if room < -7.0 {
                break;
            }
            let title = if room < 40.0 { String::new() } else { r.title() };
            let name = self.words.label(&title, faint, 12.0, Some(room.clamp(40.0, most.max(40.0))));
            let w = 19.0 + name.width() + if name.width() > 0.0 { 7.0 } else { 0.0 } + t.width();
            x -= w;
            let d = Rect::new(x, y + (FOOT - 6.0 - 12.0) / 2.0, 12.0, 12.0);
            pen.ring(d, 6.0, 1.4, Tone::Line, 1.0);
            if r.held.is_none() {
                pen.arc(d, part, 1.0, 1.5, Tone::Accent, 1.0);
            }
            pen.words(&name, x + 19.0, mid(&name), 1.0);
            pen.words(&t, x + w - t.width(), mid(&t), 1.0);
            self.hots.push((Rect::new(x - 6.0, y, w + 12.0, FOOT - 4.0), Hot::Go(r.note.clone()), false));
            x -= 20.0;
        }
    }

    /// The words of the message about what was just done, and its place once it is there.
    pub(crate) fn said_place(&mut self) -> Option<(Arc<Laid>, Rect)> {
        let (text, _, _) = self.said.as_ref()?;
        // In a narrow window it takes more than one line.
        let l = self.words.lay(Wish {
            text,
            hands: &[],
            base: Hand::new(Face::Text, 500, Tone::Text),
            size: 13.0,
            line: 18.0,
            width: Some(self.w - 80.0),
            cut: false,
            hang: None,
        });
        let above = if self.slide.is_some() {
            60.0
        } else if self.grid.is_some() {
            30.0
        } else {
            0.0
        };
        let r = Rect::new(
            ((self.w - l.width()) / 2.0 - 16.0).round(),
            self.low() - 34.0 - l.height - above,
            l.width() + 32.0,
            l.height + 18.0,
        );
        Some((l, r))
    }
    pub(super) fn told(&mut self, pen: &mut Pen) {
        let (Some((l, r)), Some((_, _, s))) = (self.said_place(), &self.said) else { return };
        let (part, goal) = (s.value as f32, s.goal);
        // What was thrown away brings its own sheet along, and what comes back takes it with it.
        let falls = self.fall.as_ref().map(|f| if f.back { f.words() * part } else { f.words() });
        let (ground, words) = two(part);
        let (ground, words, r) = match falls {
            Some(w) => (w, w, r),
            None => (ground, words, r.moved(0.0, 14.0 * (1.0 - part))),
        };
        let light = self.look.light;
        if falls.is_none() {
            pen.inside(0.0, 0.0, None, ground, |pen| sheet(pen, r, 12.0, light));
        }
        if let Some(d) = self.said_do.filter(|_| goal == 1.0) {
            if self.over().is_some_and(|q| r.has(q.0, q.1)) {
                pen.fill(r, 12.0, Tone::Hover, 0.6 * ground);
            }
            self.hots.push((r, Hot::Do(d), self.right));
        }
        pen.words(&l, r.x + 16.0, r.y + (r.h - l.height) / 2.0, words);
    }
}

/// When something was, in words.
pub fn ago(then: u64, now: u64, offset: i32, ways: &Ways) -> String {
    let day = |t: u64| (t as i64 / 1000 + offset as i64).div_euclid(86400);
    let second = (then as i64 / 1000 + offset as i64).rem_euclid(86400);
    let time = utakata_think::clock(second - second % 60, ways);
    // "Sunday 20 December": the day of the week, and the rest.
    let whole = utakata_think::day(day(then), day(now), ways);
    let (name, date) = whole.split_once(' ').unwrap_or((&whole, ""));
    match day(now) - day(then) {
        i64::MIN..=0 => format!("Today, {time}"),
        1 => format!("Yesterday, {time}"),
        n if n < 7 => format!("{}, {time}", name.trim_end_matches(',')),
        _ => date.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn days() {
        let ago = |a, b, c| super::ago(a, b, c, &Ways::default());
        let now = 1_798_000_000_000; // 23 December 2026, 04:26:40
        assert_eq!(ago(now, now, 0), "Today, 04:26");
        assert_eq!(ago(now - 5 * 3_600_000, now, 0), "Yesterday, 23:26");
        assert_eq!(ago(now - 5 * 3_600_000, now, 3600), "Today, 00:26");
        assert_eq!(ago(now - 3 * 86_400_000, now, 0), "Sunday, 04:26");
        assert_eq!(ago(951_782_400_000, now, 0), "29 February 2000");
        assert_eq!(ago(now - 30 * 86_400_000, now, 0), "23 November");
        let other = Ways { half_day: true, first: utakata_think::First::Month, ..Ways::default() };
        assert_eq!(
            [super::ago(now, now, 0, &other), super::ago(951_782_400_000, now, 0, &other)],
            ["Today, 4:26 am", "February 29, 2000"]
        );
    }
}
