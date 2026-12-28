//! The other way round: an answer that is set, by typing what it should be or by dragging it. The
//! number that leads there changes, and if there are several one chooses.
use crate::{
    app::{App, FOOT, HEAD, Hot},
    hold::{Hold, Toward},
    keys::{Do, Key},
    look::Tone,
    page::{LINE, Page, Shown},
    paint::Rect,
    panel::Field,
    pen::Pen,
    pour::Pour,
    water,
    words::{Face, Hand, Laid},
};
use smithay_client_toolkit::seat::keyboard::Keysym;
use utakata_ink::Act;
use utakata_keep::Id;
use utakata_think::solve::{self, Way};

const ROW: f32 = 30.0;
/// The strip with the field.
const TOP: f32 = 44.0;

pub(crate) struct Aim {
    id: Id,
    pub line: usize,
    pub field: Field,
    /// The answer as it is, which is what the field begins with.
    was: String,
    pub ways: Vec<Way>,
    /// What there is to say instead of ways.
    word: String,
    pub at: usize,
    pub open: Pour,
    /// The text for which the ways were looked up, by its length and the time of its last change.
    of: (usize, f64),
}

impl App {
    pub(crate) fn aiming(&self) -> bool {
        self.live.aim.as_ref().is_some_and(|a| a.open.goal == 1.0)
    }
    /// Opens the field at the answer of a line.
    pub(crate) fn aim(&mut self, line: usize) {
        if self.aiming() {
            return self.aim_leave();
        }
        let id = self.front();
        if self.slide.is_some() || !self.may_change(&id) {
            return;
        }
        self.find_leave();
        self.hold_end();
        self.offers = None;
        let Some(a) = self
            .page()
            .reading()
            .lines
            .get(line)
            .and_then(|l| l.answer.clone())
            .filter(|a| a.good && !a.shown.is_empty())
        else {
            return self.say("There is no answer in this line");
        };
        self.copied = None;
        let was = a.shown.replace(['\u{2009}', '\u{a0}', '\u{202f}'], " ");
        let mut field = Field::new(&was);
        field.act(Act::All);
        let mut open = Pour::new(Some(self.answer_place(line)), water::SNAP);
        open.go(1.0);
        self.live.aim =
            Some(Aim { id, line, field, was, ways: vec![], word: String::new(), at: 0, open, of: (0, 0.0) });
        self.aim_seek();
        self.fit();
    }
    pub(crate) fn aim_leave(&mut self) {
        if let Some(a) = &mut self.live.aim {
            a.open.go(0.0);
        }
    }
    /// Looks for the numbers that lead to what is in the field.
    fn aim_seek(&mut self) {
        let Some(a) = &self.live.aim else { return };
        let (id, line, goal, was) = (a.id.clone(), a.line, a.field.text().trim().to_string(), a.was.clone());
        let stamp = self.typed_at();
        let Some(p) = self.pages.get(&id) else { return };
        let of = (p.text().len(), stamp);
        let (ways, word) = if goal.is_empty() || goal == was {
            (vec![], "Type what it should be".to_string())
        } else {
            match self.with_world(|w| solve::seek(p.text(), line, &goal, None, w)) {
                Err(e) => (vec![], e),
                Ok(w) if w.is_empty() => (vec![], "No single number leads there".into()),
                Ok(w) => (w, String::new()),
            }
        };
        if let Some(a) = &mut self.live.aim {
            (a.ways, a.word, a.at, a.of) = (ways, word, 0, of);
        }
    }
    /// Handles a key. Returns whether it was for the field.
    pub(crate) fn aim_key(&mut self, k: &Key, d: Option<Do>) -> bool {
        if !self.aiming() || k.sym.is_modifier_key() {
            return false;
        }
        let Some(a) = &mut self.live.aim else { return false };
        let n = a.ways.len().max(1);
        match k.sym {
            _ if d == Some(Do::Aim) => self.aim_leave(),
            Keysym::Escape => self.aim_leave(),
            Keysym::Return | Keysym::KP_Enter => {
                let i = a.at;
                self.aim_take(i);
            }
            Keysym::Down | Keysym::Tab if !k.ctrl && !k.alt => a.at = (a.at + 1) % n,
            Keysym::Up | Keysym::ISO_Left_Tab if !k.ctrl && !k.alt => a.at = (a.at + n - 1) % n,
            _ if matches!(d, Some(Do::Paste | Do::Copy | Do::Cut)) => return false,
            _ => {
                let was = a.field.text().to_string();
                if !a.field.key(k) {
                    self.aim_leave();
                    return false;
                }
                if a.field.text() != was {
                    self.aim_seek();
                }
            }
        }
        true
    }
    /// Puts the number there. The rest of the note follows, and one undo brings it all back.
    pub(crate) fn aim_take(&mut self, i: usize) {
        // Something else may have changed the note since.
        let now =
            (self.live.aim.as_ref().and_then(|a| self.pages.get(&a.id)).map_or(0, |p| p.text().len()), self.typed_at());
        if self.live.aim.as_ref().is_some_and(|a| a.of != now) {
            self.aim_seek();
        }
        let Some(a) = &self.live.aim else { return };
        // Enter without having typed anything closes it.
        if a.field.text() == a.was {
            return self.aim_leave();
        }
        let (id, Some(w)) = (a.id.clone(), a.ways.get(i).cloned()) else { return };
        self.aim_leave();
        if self.pages.get(&id).is_none_or(|p| p.text().get(w.at.clone()) != Some(w.was.as_str())) {
            return;
        }
        self.put_in(&id, w.at.clone(), &w.to);
        // Where one cannot see the number it is said.
        let Some(p) = self.pages.get(&id) else { return };
        let y = p.y_of(w.line);
        if y < p.top.value || y + LINE as f64 > p.top.value + p.view as f64 {
            self.say(format!(
                "{}: {} is {} now",
                w.name.unwrap_or_else(|| format!("Line {}", w.line + 1)),
                w.was,
                w.to
            ));
        }
    }

    // --- Dragging ------------------------------------------------------------------

    /// A press on an answer that has moved sideways holds the number behind it.
    pub(crate) fn aim_drag(&mut self, line: usize, from: (f32, f32), by: f32) {
        self.held = None;
        let id = self.front();
        if self.slide.is_some() || !self.may_change(&id) {
            return;
        }
        let Some(p) = self.pages.get(&id) else { return };
        let text = p.text().to_string();
        let Some(a) = p.reading().lines.get(line).and_then(|l| l.answer.clone()).filter(|a| a.good) else { return };
        // The number that a small step would change is the one it goes on with.
        let way = self.with_world(|w| {
            [by.signum() as i64, -by.signum() as i64, 5, -5]
                .into_iter()
                .find_map(|n| solve::seek(&text, line, &solve::further(&a, n, w)?, None, w).ok()?.into_iter().next())
        });
        let Some(w) = way else { return self.say("No number in this note leads to this answer") };
        let Some(p) = self.pages.get(&id) else { return };
        let start = p.at(w.line).start;
        let (raw, spans) = (&p.text()[p.at(w.line)], p.reading().lines[w.line].spans.clone());
        let Some(g) =
            self.with_world(|v| solve::grips(raw, &spans, v)).into_iter().find(|g| start + g.at.start == w.at.start)
        else {
            return;
        };
        self.hold_begin(id, w.line, g, Some(from));
        if let Some(h) = &mut self.live.hold {
            h.toward = Some(Toward { text, line, only: w.at.start });
        }
    }
    /// What the held number is so many steps of its answer further.
    pub(crate) fn aim_steps(&self, h: &Hold, steps: i64) -> Option<String> {
        let t = h.toward.as_ref()?;
        if steps == 0 {
            return Some(h.grip.text().into());
        }
        self.with_world(|w| solve::pull(&t.text, t.line, steps, t.only, w)).map(|w| w.to)
    }

    // --- Drawing -------------------------------------------------------------------

    /// Where an answer is in the window.
    fn answer_place(&mut self, line: usize) -> Rect {
        let id = self.front();
        let ((x0, _), z) = (self.column(self.right), self.taste.size);
        let Some(mut p) = self.pages.remove(&id) else { return Rect::default() };
        let line = line.min(p.lines() - 1);
        let width = p.width();
        let (s, l) = p.lay(&mut self.words, line, width, false);
        let r = self.answer_in(&s, &l, 0.0, width);
        let y = (p.y_of(line) - p.top.value) as f32;
        self.pages.insert(id, p);
        Rect::new(x0 + r.x * z, HEAD + (y + s.above + r.y) * z, r.w * z, r.h * z)
    }
    fn answer_in(&mut self, s: &Shown, l: &Laid, ty: f32, width: f32) -> Rect {
        let w = s.answer.as_ref().map_or(40.0, |a| {
            self.words
                .label(&a.shown, Hand::new(Face::Text, 500, Tone::Mark), crate::page::BODY, Some(width * 0.5))
                .width()
        });
        Rect::new(width - w - 9.0, ty + l.rows[l.rows.len() - 1].top + (l.line - 25.0) / 2.0, w + 18.0, 25.0)
    }
    /// Under the letters of a line: the answer that is being set, and the number that would change for it.
    pub(crate) fn aim_under(&mut self, pen: &mut Pen, p: &mut Page, i: usize, (s, l): (&Shown, &Laid), ty: f32) {
        let (set, way) = match (&self.live.aim, &self.live.hold) {
            (Some(a), _) if a.open.goal == 1.0 && a.id == p.id => {
                (a.line, a.ways.get(a.at).filter(|w| w.line == i).map(|w| w.at.clone()))
            }
            (_, Some(h)) if h.id == p.id && h.toward.is_some() => (h.toward.as_ref().map_or(0, |t| t.line), None),
            _ => return,
        };
        if set == i {
            let r = self.answer_in(s, l, ty, p.width());
            pen.fill(r, 7.0, Tone::Picked, 1.0);
        }
        let line = p.at(i);
        let Some(r) = way.filter(|r| line.start <= r.start && r.end <= line.end) else { return };
        for q in self.spots(p, i, (s, l), &(r.start - line.start..r.end - line.start)) {
            Self::grip_drawn(pen, q.moved(0.0, ty - s.above));
        }
    }
    /// The height the window needs for it.
    pub(crate) fn aim_high(&mut self) -> Option<f32> {
        if !self.aiming() {
            return None;
        }
        let (line, n) = self.live.aim.as_ref().map(|a| (a.line, a.ways.len()))?;
        let r = self.answer_place(line);
        Some(r.y + r.h + 6.0 + TOP + n.max(1) as f32 * ROW + 20.0)
    }
    pub(crate) fn aim_draw(&mut self, pen: &mut Pen) {
        let Some(mut a) = self.live.aim.take() else { return };
        if a.id != self.front() {
            return;
        }
        let place = self.answer_place(a.line);
        let pane = self.pane(self.right);
        let w = (pane.1 - 24.0).min(340.0);
        let h = TOP + a.ways.len().max(1) as f32 * ROW + 5.0;
        let (low, high) = (place.y + place.h + 6.0, place.y - h - 6.0);
        let y = if low + h < self.h - 8.0 || high < HEAD { low.min(self.h - h - 8.0) } else { high };
        // Its text ends where the answer ends.
        let r = Rect::new(
            (place.x + place.w + 7.0 - w).min(pane.0 + pane.1 - w - 12.0).max(pane.0 + 12.0).round(),
            y.max(4.0).round(),
            w,
            h.min(self.h - FOOT),
        );
        a.open.from(place);
        let r = a.open.to(r, false);
        let side = self.right;
        let mut hots = vec![
            (self.whole(), Hot::Outside, false),
            (r, Hot::Nothing, side),
            (Rect::new(r.x, r.y, r.w, TOP), Hot::Field, side),
        ];
        a.open.draw(pen, 12.0, self.look.light, |pen| {
            let l = self.words.label("Make it", Hand::new(Face::Text, 400, Tone::Soft), 14.0, None);
            pen.words(&l, r.x + 16.0, r.y + (TOP - l.height) / 2.0 - 1.0, 1.0);
            let x = r.x + 16.0 + l.width() + 9.0;
            a.field.draw(
                pen,
                &mut self.words,
                Rect::new(x, r.y + 5.0, r.x + r.w - 16.0 - x, 32.0),
                14.0,
                "1500",
                self.active,
            );
            pen.fill(Rect::new(r.x, r.y + TOP - 3.0, r.w, 1.0), 0.0, Tone::Line, 0.6);
            if a.ways.is_empty() {
                let l = self.words.label(&a.word, Hand::new(Face::Text, 400, Tone::Faint), 13.0, Some(r.w - 32.0));
                pen.words(&l, r.x + 16.0, r.y + TOP + (ROW - l.height) / 2.0, 1.0);
            }
            for (i, v) in a.ways.iter().enumerate() {
                let q = Rect::new(r.x + 5.0, r.y + TOP + i as f32 * ROW, r.w - 10.0, ROW);
                if self.over().is_some_and(|p| q.has(p.0, p.1)) && i != a.at {
                    pen.fill(q, 7.0, Tone::Hover, 0.6);
                }
                if i == a.at {
                    pen.fill(q, 7.0, Tone::Picked, 1.0);
                }
                let to = self.words.label(
                    &v.to,
                    Hand::new(Face::Text, 500, if i == a.at { Tone::Mark } else { Tone::Text }),
                    13.5,
                    None,
                );
                let from = self.words.label(
                    &format!("{} \u{2192} ", v.was),
                    Hand::new(Face::Text, 400, Tone::Soft),
                    13.5,
                    None,
                );
                let (end, foot) = (q.x + q.w - 11.0, |l: &Laid| q.y + (ROW - l.height) / 2.0);
                pen.words(&to, end - to.width(), foot(&to), 1.0);
                let x = end - to.width() - from.width() - 4.0;
                pen.words(&from, x, foot(&from), 1.0);
                // What only comes near says what it comes to.
                let name = v.name.clone().unwrap_or_else(|| {
                    self.pages.get(&a.id).filter(|p| v.line < p.lines()).map_or(String::new(), |p| {
                        p.text()[p.at(v.line)].trim_matches([' ', '-', '*', '+', '=']).to_string()
                    })
                });
                let name = if v.exact { name } else { format!("{name}, for {}", v.gives) };
                let l = self.words.label(
                    &name,
                    Hand::new(Face::Text, 400, Tone::Text),
                    13.0,
                    Some((x - q.x - 23.0).max(30.0)),
                );
                pen.words(&l, q.x + 11.0, foot(&l), 1.0);
                hots.push((q, Hot::Way(i), side));
            }
        });
        if a.open.goal == 1.0 {
            self.hots.extend(hots);
        }
        self.live.aim = Some(a);
    }
}
