//! The settings page: every setting with an example of what it does. A choice applies at once
//! and is written into the file; the comments there stay.
use crate::{
    Setting, Wish,
    app::{App, Ask, Hot},
    keys::{self, Do, Key},
    look::Tone,
    paint::Rect,
    panel::{Field, fits},
    pen::Pen,
    pour::Pour,
    roll::{Roll, Turn},
    view,
    water::{self, Spring},
    words::{Face, Hand, Wish as Text},
};
use smithay_client_toolkit::seat::keyboard::Keysym;

const HEAD: f32 = 50.0;
const PART: f32 = 34.0;
const ROW: f32 = 36.0;
/// The height of a row with an example under it.
const TALL: f32 = 50.0;
/// The foot without the lines of the description, and one of these.
const FOOT: f32 = 44.0;
const LINE: f32 = 17.0;
/// The height of the page where there is room for it.
const MOST: f32 = 620.0;
/// How far one page moves aside for the other, in pixels.
const ASIDE: f64 = 28.0;

pub struct Choose {
    pub field: Field,
    pub open: Pour,
    /// The settings shown, as indices into `Taste::settings`, and which one is marked.
    list: Vec<usize>,
    pub at: usize,
    roll: Roll,
    /// The choices of one setting while they are open, and how far that page has come in.
    pub inner: Option<Inner>,
    deep: Spring,
    /// The value and the example of each setting as they change, and from which side.
    turns: Vec<Option<(Turn, Turn, f64)>>,
    /// The row that was pushed past its last choice, and shakes.
    nudge: Spring,
    about: (String, Spring),
    undo: Vec<(String, String)>,
}
pub struct Inner {
    of: usize,
    pub field: Field,
    list: Vec<Choice>,
    pub at: usize,
    roll: Roll,
}
/// A choice by its index, or what was typed.
#[derive(Clone, PartialEq)]
enum Choice {
    At(usize),
    Typed(String),
}

/// What was chosen here and is not in the file yet.
#[derive(Default)]
pub(crate) struct Sent {
    waits: usize,
    names: Vec<String>,
}

/// Where a row is, its height, and what it is: a setting by its index in the list, or a heading.
type Line<'a> = (f32, f32, Result<usize, &'a str>);

fn tall(s: &Setting) -> bool {
    s.choices.iter().any(|c| !c.example.is_empty())
}
fn high(s: &Setting) -> f32 {
    if tall(s) { TALL } else { ROW }
}

impl Choose {
    pub fn still(&self) -> bool {
        self.open.still()
            && self.roll.still()
            && self.deep.still()
            && self.nudge.still()
            && self.about.1.still()
            && self.inner.as_ref().is_none_or(|i| i.roll.still())
            && self.turns.iter().flatten().all(|t| t.0.part.still() && t.1.part.still())
    }
    pub fn tick(&mut self, dt: f64) {
        self.open.tick(dt);
        for s in [&mut self.deep, &mut self.nudge, &mut self.about.1] {
            s.tick(dt);
        }
        self.roll.tick(dt);
        if let Some(i) = &mut self.inner {
            i.roll.tick(dt);
        }
        for t in self.turns.iter_mut().flatten() {
            t.0.tick(dt);
            t.1.tick(dt);
        }
        if self.deep.still() && self.deep.goal == 0.0 {
            self.inner = None;
        }
    }
    pub fn gone(&self) -> bool {
        self.open.gone()
    }
    pub fn deep(&self) -> bool {
        self.deep.goal == 1.0 && self.inner.is_some()
    }
    /// The rows: headings, and settings by their index in the list.
    fn rows<'a>(&self, all: &'a [Setting]) -> (Vec<Line<'a>>, f32) {
        let (mut y, mut part, mut out) = (4.0, "", vec![]);
        for (n, i) in self.list.iter().enumerate() {
            let s = &all[*i];
            // A search puts the best match first and has no headings.
            if self.field.text().trim().is_empty() && s.part != part {
                part = &s.part;
                out.push((y, PART, Err(part)));
                y += PART;
            }
            out.push((y, high(s), Ok(n)));
            y += high(s);
        }
        (out, y + 4.0)
    }
}

impl App {
    /// Where the page is, and how much of a list fits in it.
    pub(crate) fn choose_place(&self) -> (Rect, f32) {
        let w = (self.w - 40.0).min(560.0);
        // The longest description decides how many lines it has: two, or more in a narrow window.
        let long = self.taste.settings.iter().map(|s| s.about.chars().count()).max().unwrap_or(0) as f32 * 5.8;
        let foot = FOOT + LINE * (long / (w - 65.0).max(100.0)).ceil().clamp(2.0, 5.0);
        let h = (self.h - 78.0).clamp(HEAD + foot + ROW, MOST);
        (
            Rect::new(((self.w - w) / 2.0).round(), ((self.h - h) / 2.0).min(54.0).round(), w, h.round()),
            h.round() - HEAD - foot,
        )
    }
    /// How high the window has to be to show all of it.
    pub(crate) fn choose_high(&self) -> Option<f32> {
        self.choosing().then_some(78.0 + MOST)
    }
    pub(crate) fn choosing(&self) -> bool {
        self.choose.as_ref().is_some_and(|c| c.open.goal == 1.0)
    }
    pub(crate) fn settings(&mut self) {
        if self.choosing() {
            return self.choose_leave();
        }
        if self.taste.settings.is_empty() {
            return self.say("There are no settings here");
        }
        self.offers = None;
        if let Some(p) = &mut self.palette {
            p.open.go(0.0);
        }
        let open = self.poured(water::OPEN);
        let still = |v| Spring::new(v, water::SNAP, 0.004);
        self.choose = Some(Choose {
            field: Field::new(""),
            open,
            list: vec![],
            at: 0,
            roll: Roll::default(),
            inner: None,
            deep: Spring::new(0.0, water::OPEN, 0.002),
            turns: self.taste.settings.iter().map(|_| None).collect(),
            nudge: Spring::new(0.0, (0.3, 0.1), 0.02),
            about: (String::new(), still(1.0)),
            undo: vec![],
        });
        self.fit();
        self.choose_list();
    }
    pub(crate) fn choose_leave(&mut self) {
        if let Some(c) = &mut self.choose {
            c.open.go(0.0);
        }
    }

    fn choose_list(&mut self) {
        let Some(c) = &mut self.choose else { return };
        let typed = c.field.text().trim().to_string();
        let mut found: Vec<(i32, usize)> = self
            .taste
            .settings
            .iter()
            .enumerate()
            .filter_map(|(i, s)| {
                Some((
                    fits(&format!("{} {} {} {}", s.title, s.name, s.part, s.about), &typed)?
                        + 9 * fits(&s.title, &typed).unwrap_or(0),
                    i,
                ))
            })
            .collect();
        if !typed.is_empty() {
            found.sort_by_key(|f| -f.0);
        }
        c.list = found.into_iter().map(|f| f.1).collect();
        c.at = 0;
        if let Some((y, h, _)) = c.rows(&self.taste.settings).0.into_iter().find(|r| r.2.is_ok()) {
            c.roll.put(y, h);
        }
    }
    /// The choices of the marked setting that match what is typed.
    fn choose_inner(&mut self) {
        let Some(i) = self.choose.as_mut().and_then(|c| c.inner.as_mut()) else { return };
        let Some(s) = self.taste.settings.get(i.of) else { return };
        let typed = i.field.text().trim().to_string();
        let mut found: Vec<(i32, usize)> = s
            .choices
            .iter()
            .enumerate()
            .filter_map(|(n, c)| Some((fits(&format!("{} {}", c.shows, c.value), &typed)?, n)))
            .collect();
        if !typed.is_empty() {
            found.sort_by_key(|f| -f.0);
        }
        i.list = found.into_iter().map(|f| Choice::At(f.1)).collect();
        // A size or a font that is not on the list.
        if s.free && !typed.is_empty() && !s.choices.iter().any(|c| c.value.eq_ignore_ascii_case(&typed)) {
            i.list.push(Choice::Typed(typed.clone()));
        }
        i.at = if typed.is_empty() { s.at.min(i.list.len().saturating_sub(1)) } else { 0 };
        i.roll.put(4.0 + i.at as f32 * ROW, ROW);
        let (at, whole) = (i.at, i.list.len() as f32 * ROW + 8.0);
        let view = self.choose_place().1;
        if let Some(i) = self.choose.as_mut().and_then(|c| c.inner.as_mut()) {
            i.roll.to(4.0 + at as f32 * ROW, ROW, if typed.is_empty() { view * 0.4 } else { 4.0 }, view, whole);
            let to = i.roll.top.goal;
            i.roll.top.put(to);
        }
    }
    fn choose_to(&mut self, at: i64) {
        let view = self.choose_place().1;
        let Some(c) = &mut self.choose else { return };
        if c.deep() {
            let Some(i) = &mut c.inner else { return };
            let n = i.list.len() as i64;
            if n == 0 {
                return;
            }
            i.at = (if at < 0 {
                n - 1
            } else if at >= n {
                0
            } else {
                at
            }) as usize;
            return i.roll.to(4.0 + i.at as f32 * ROW, ROW, 4.0, view, n as f32 * ROW + 8.0);
        }
        let n = c.list.len() as i64;
        if n == 0 {
            return;
        }
        c.at = (if at < 0 {
            n - 1
        } else if at >= n {
            0
        } else {
            at
        }) as usize;
        let (rows, whole) = c.rows(&self.taste.settings);
        let Some(p) = rows.iter().position(|r| r.2 == Ok(c.at)) else { return };
        let (y, h, _) = rows[p];
        // The heading above it should be in view too.
        let over = if p > 0 && rows[p - 1].2.is_err() { PART } else { 0.0 };
        c.roll.to(y, h, 4.0 + over, view, whole);
    }
    fn choose_deep(&mut self) {
        let Some(c) = &mut self.choose else { return };
        let Some(of) = c.list.get(c.at).copied() else { return };
        c.inner = Some(Inner { of, field: Field::new(""), list: vec![], at: 0, roll: Roll::default() });
        c.deep.go(1.0);
        self.choose_inner();
    }

    /// Sets it here at once, and asks for it to be written into the file.
    fn choose_set(&mut self, of: usize, to: Option<usize>, typed: Option<String>, keep: bool) {
        let Some(s) = self.taste.settings.get_mut(of) else { return };
        let old = s.choices.get(s.at).map_or(String::new(), |c| c.value.clone());
        let side = to.map_or(1.0, |n| if n < s.at { -1.0 } else { 1.0 });
        if let Some(n) = to {
            if n == s.at {
                return;
            }
            s.at = n;
        }
        let value = typed.or_else(|| to.and_then(|n| s.choices.get(n)).map(|c| c.value.clone()));
        let name = s.name.clone();
        if let Some(c) = &mut self.choose {
            if keep {
                c.undo.push((name.clone(), old));
            }
            if let Some(Some(t)) = c.turns.get_mut(of) {
                t.2 = side;
            }
        }
        self.sent.waits += 1;
        if to.is_some() && !self.sent.names.contains(&name) {
            self.sent.names.push(name.clone());
        }
        let _ = self.wishes.send(Wish::Set { name, value });
    }
    fn choose_step(&mut self, by: i64) {
        let Some(c) = &mut self.choose else { return };
        let Some(s) = c.list.get(c.at).and_then(|i| self.taste.settings.get(*i)) else { return };
        let to = s.at as i64 + by;
        if to < 0 || to >= s.choices.len() as i64 {
            c.nudge.velocity += 190.0 * by as f64;
            c.nudge.value += 0.05 * by as f64;
            return;
        }
        let of = c.list[c.at];
        self.choose_set(of, Some(to as usize), None, true);
    }
    /// Back to its default.
    fn choose_reset(&mut self) {
        let Some(c) = &self.choose else { return };
        let Some(of) = c.list.get(c.at).copied() else { return };
        let Some(s) = self.taste.settings.get(of) else { return };
        if s.first == Some(s.at) {
            return self.say("This is the default already");
        }
        match s.first {
            Some(n) => self.choose_set(of, Some(n), None, true),
            None => {
                let name = s.name.clone();
                self.sent.waits += 1;
                let _ = self.wishes.send(Wish::Set { name, value: None });
            }
        }
    }
    fn choose_back(&mut self) {
        let Some((name, value)) = self.choose.as_mut().and_then(|c| c.undo.pop()) else {
            return self.say("There is nothing to undo");
        };
        let Some(of) = self.taste.settings.iter().position(|s| s.name == name) else { return };
        let to = self.taste.settings[of].choices.iter().position(|c| c.value == value);
        // Show the setting that changes back.
        if let Some(n) = self.choose.as_ref().and_then(|c| c.list.iter().position(|l| *l == of)) {
            if let Some(c) = &mut self.choose {
                c.deep.go(0.0);
            }
            self.choose_to(n as i64);
        }
        self.choose_set(of, to, Some(value), false);
    }
    fn choose_take(&mut self) {
        let Some(c) = &mut self.choose else { return };
        if c.deep() {
            let Some((of, what)) = c.inner.as_ref().and_then(|i| Some((i.of, i.list.get(i.at)?.clone()))) else {
                return;
            };
            c.deep.go(0.0);
            return match what {
                Choice::At(n) => self.choose_set(of, Some(n), None, true),
                Choice::Typed(t) => self.choose_set(of, None, Some(t), true),
            };
        }
        let Some(s) = c.list.get(c.at).and_then(|i| self.taste.settings.get(*i)) else { return };
        // With two choices there is no page to open: Enter switches.
        if s.choices.len() == 2 && !s.free {
            let by = if s.at == 0 { 1 } else { -1 };
            self.choose_step(by);
        } else {
            self.choose_deep();
        }
    }

    pub(crate) fn choose_key(&mut self, k: &Key) {
        let Some(c) = &mut self.choose else { return };
        let deep = c.deep();
        let (at, empty) = match &c.inner {
            Some(i) if deep => (i.at as i64, i.field.text().is_empty()),
            _ => (c.at as i64, c.field.text().is_empty()),
        };
        let plain = !k.ctrl && !k.alt;
        match (k.sym, keys::action(k)) {
            (Keysym::Escape, _) => {
                if deep {
                    c.deep.go(0.0);
                } else if !empty {
                    c.field = Field::new("");
                    self.choose_list();
                } else {
                    self.choose_leave();
                }
            }
            (Keysym::Return | Keysym::KP_Enter, _) if plain => self.choose_take(),
            (Keysym::Down | Keysym::Tab, _) if plain => self.choose_to(at + 1),
            (Keysym::Up | Keysym::ISO_Left_Tab, _) if plain => self.choose_to(at - 1),
            (Keysym::Next, _) if plain => {
                let n = match &c.inner {
                    Some(i) if deep => i.list.len(),
                    _ => c.list.len(),
                } as i64;
                self.choose_to((at + 7).min(n - 1));
            }
            (Keysym::Prior, _) if plain => self.choose_to((at - 7).max(0)),
            (Keysym::Left, _) if plain && deep && empty => c.deep.go(0.0),
            (Keysym::Left, _) if plain && !deep => self.choose_step(-1),
            (Keysym::Right, _) if plain && !deep => self.choose_step(1),
            (Keysym::Delete, _) if plain && !deep => self.choose_reset(),
            (_, Some(Do::Settings)) => self.choose_leave(),
            (_, Some(Do::Palette)) => {
                self.choose_leave();
                self.palette();
            }
            (_, Some(Do::Undo)) => self.choose_back(),
            (_, Some(Do::Paste)) => self.asks.push(Ask::Paste),
            _ => {
                let field = match &mut c.inner {
                    Some(i) if deep => &mut i.field,
                    _ => &mut c.field,
                };
                let was = field.text().to_string();
                if field.key(k) && field.text() != was {
                    if deep {
                        self.choose_inner();
                    } else {
                        self.choose_list();
                    }
                }
            }
        }
    }
    /// The field that has the keys.
    pub(crate) fn choose_field(&mut self) -> Option<&mut Field> {
        let c = self.choose.as_mut().filter(|c| c.open.goal == 1.0)?;
        if c.deep() { c.inner.as_mut().map(|i| &mut i.field) } else { Some(&mut c.field) }
    }
    pub(crate) fn choose_press(&mut self, hot: &Hot) {
        match hot {
            Hot::Setting(i) => {
                let on = self.choose.as_ref().is_some_and(|c| c.at == *i);
                self.choose_to(*i as i64);
                if on {
                    self.choose_take();
                }
            }
            Hot::Step(i, by) => {
                self.choose_to(*i as i64);
                self.choose_step(*by);
            }
            Hot::Choice(i) => {
                self.choose_to(*i as i64);
                self.choose_take();
            }
            Hot::Back => {
                if let Some(c) = &mut self.choose {
                    c.deep.go(0.0);
                }
            }
            _ => {}
        }
    }
    /// The list under the pointer, how much of it is in view, and its length.
    pub(crate) fn choose_roll(&mut self) -> Option<(&mut Roll, f32, f32)> {
        let view = self.choose_place().1;
        let c = self.choose.as_mut()?;
        if c.deep() {
            let i = c.inner.as_mut()?;
            let whole = i.list.len() as f32 * ROW + 8.0;
            return Some((&mut i.roll, view, whole));
        }
        let whole = c.rows(&self.taste.settings).1;
        Some((&mut c.roll, view, whole))
    }
    /// Takes the settings from the file. What was chosen here since then stays.
    pub(crate) fn choose_again(&mut self, was: Vec<Setting>) {
        if self.sent.waits > 0 {
            for s in &mut self.taste.settings {
                if !self.sent.names.contains(&s.name) {
                    continue;
                }
                let mine = was.iter().find(|w| w.name == s.name).and_then(|w| w.choices.get(w.at));
                if let Some(n) = mine.and_then(|m| s.choices.iter().position(|c| c.value == m.value)) {
                    s.at = n;
                }
            }
        }
        let same = was.len() == self.taste.settings.len();
        if !same {
            if self.choose.is_some() {
                self.choose = None;
            }
            return;
        }
        let deep = self.choose.as_ref().is_some_and(|c| c.deep());
        // The list of choices may have grown.
        if deep && let Some(i) = self.choose.as_mut().and_then(|c| c.inner.as_mut()) {
            let n = self.taste.settings[i.of].choices.len();
            i.list.retain(|c| !matches!(c, Choice::At(a) if *a >= n));
            i.at = i.at.min(i.list.len().saturating_sub(1));
        }
    }
    pub(crate) fn kept(&mut self) {
        self.sent.waits = self.sent.waits.saturating_sub(1);
        if self.sent.waits == 0 {
            self.sent.names.clear();
        }
    }

    pub(crate) fn choose_draw(&mut self, pen: &mut Pen) {
        let (whole, view) = self.choose_place();
        let Some(mut c) = self.choose.take() else { return };
        let all = std::mem::take(&mut self.taste.settings);
        let r = c.open.to(whole, false);
        let foot = whole.h - HEAD - view;
        let view = view + r.h - whole.h;
        c.open.veil(pen, self.whole());
        let light = self.look.light;
        let mut hots = vec![
            (self.whole(), Hot::Outside, false),
            (r, Hot::Nothing, false),
            (Rect::new(r.x + 8.0, r.y + 6.0, r.w - 16.0, 38.0), Hot::Field, false),
        ];
        let list = Rect::new(r.x, r.y + HEAD, r.w, view);
        let deep = c.deep.value as f32;
        // One fades out before the other fades in, so that texts never overlap.
        let (near, far) = ((1.0 - deep * 2.2).clamp(0.0, 1.0), ((deep - 0.35) / 0.65).clamp(0.0, 1.0));
        let open = std::mem::replace(&mut c.open, Pour::new(None, water::OPEN));
        open.draw(pen, 14.0, light, |pen| {
            let on = c.deep();
            pen.inside(-ASIDE * deep as f64, 0.0, None, near, |pen| {
                c.field.draw(
                    pen,
                    &mut self.words,
                    Rect::new(r.x + 20.0, r.y + 8.0, r.w - 40.0, 34.0),
                    15.0,
                    "What would you like to change?",
                    self.active && !on,
                )
            });
            pen.fill(Rect::new(r.x, r.y + HEAD - 1.0, r.w, 1.0), 0.0, Tone::Line, 0.7);
            let within = Rect::new(r.x + 1.0, list.y, r.w - 2.0, list.h);
            if deep < 1.0 || !c.deep.still() {
                pen.inside(0.0, 0.0, Some(within), 1.0, |pen| self.choose_rows(pen, &mut c, &all, list, &mut hots));
            }
            if let Some(i) = c.inner.as_ref() {
                // The choices come out of their row, and go back into it.
                let (y, h) = c.roll.mark();
                let top = (list.y - c.roll.top.value as f32 + y).clamp(list.y, list.y + list.h - h);
                let grown = Rect::new(list.x + 8.0, top, list.w - 16.0, h).towards(within, deep);
                let round = 8.0 * (1.0 - deep).max(0.0);
                pen.inside(0.0, 0.0, Some(within), 1.0, |pen| {
                    pen.fill(grown, round, Tone::Surface, (deep * 6.0).min(1.0));
                    pen.fill(grown, round, Tone::Picked, 1.0 - deep);
                });
                pen.inside(0.0, 0.0, Some(within), 1.0, |pen| {
                    pen.inside(0.0, 0.0, Some(grown), far, |pen| {
                        self.choose_many(pen, i, &all[i.of], r, list, on, &mut hots)
                    })
                });
                pen.inside(
                    ASIDE * (1.0 - deep as f64),
                    0.0,
                    Some(Rect::new(r.x + 1.0, r.y, r.w - 2.0, HEAD)),
                    far,
                    |pen| self.choose_named(pen, i, &all[i.of], r, on, &mut hots),
                );
            }
            // The description, and the keys.
            pen.fill(Rect::new(r.x, r.y + r.h - foot, r.w, 1.0), 0.0, Tone::Line, 0.7);
            let about = c.list.get(c.at).map_or("Nothing found", |i| &all[*i].about);
            if c.about.0 != about {
                let first = c.about.0.is_empty();
                c.about.0 = about.into();
                if !first && !self.taste.still {
                    c.about.1.put(0.0);
                    c.about.1.go(1.0);
                }
            }
            let l = self.words.lay(Text {
                text: &c.about.0,
                hands: &[],
                base: Hand::new(Face::Text, 400, Tone::Soft),
                size: 12.0,
                line: LINE,
                width: Some(r.w - 40.0),
                cut: false,
                hang: None,
            });
            pen.inside(
                0.0,
                0.0,
                Some(Rect::new(r.x, r.y + r.h - foot, r.w, foot - 32.0)),
                c.about.1.value as f32,
                |pen| pen.words(&l, r.x + 20.0, r.y + r.h - foot + 9.0, 1.0),
            );
            let one = [
                ("Show all", "Enter", Hot::Key(Keysym::Return, "")),
                ("Default", "Delete", Hot::Key(Keysym::Delete, "")),
                ("Undo", "Ctrl Z", Hot::Key(Keysym::z, "c")),
                ("Close", "Esc", Hot::Key(Keysym::Escape, "")),
            ];
            let inner = [("Use it", "Enter", Hot::Key(Keysym::Return, "")), ("Back", "Esc", Hot::Back)];
            for (some, a, live) in [(&one[..], near, !on), (&inner[..], far, on)] {
                if a <= 0.0 {
                    continue;
                }
                let mut these = vec![];
                pen.inside(0.0, 0.0, None, a, |pen| {
                    self.strip(pen, (r.x + 10.0, r.y + r.h - 17.0), r.x + r.w - 6.0, some, &mut these)
                });
                if live {
                    hots.extend(these);
                }
            }
        });
        c.open = open;
        if c.open.goal == 1.0 {
            self.hots.extend(hots);
        }
        self.taste.settings = all;
        self.choose = Some(c);
    }
    fn choose_rows(
        &mut self,
        pen: &mut Pen,
        c: &mut Choose,
        all: &[Setting],
        list: Rect,
        hots: &mut Vec<(Rect, Hot, bool)>,
    ) {
        let y0 = list.y - c.roll.top.value as f32;
        let faint = Hand::new(Face::Text, 400, Tone::Faint);
        let over = self.over().filter(|p| list.has(p.0, p.1));
        let (rows, _) = c.rows(all);
        let row = |y: f32, h: f32| Rect::new(list.x + 8.0, y0 + y, list.w - 16.0, h);
        if let Some(p) = over
            && !c.deep()
            && let Some((y, h, _)) = rows.iter().find(|r| r.2.is_ok_and(|n| n != c.at) && row(r.0, r.1).has(p.0, p.1))
        {
            pen.fill(row(*y, *h), 8.0, Tone::Hover, 0.6);
        }
        if !c.list.is_empty() {
            let (y, h) = c.roll.mark();
            pen.float(row(y, h), 8.0, Tone::Picked, 1.0);
        }
        for (y, h, what) in rows {
            let q = row(y, h);
            if q.y > list.y + list.h || q.y + q.h < list.y {
                continue;
            }
            let n = match what {
                Ok(n) => n,
                Err(part) => {
                    let l = self.words.label(part, Hand::new(Face::Text, 500, Tone::Mark), 12.0, Some(q.w - 24.0));
                    pen.words(&l, q.x + 12.0, q.y + h - l.height - 5.0, 1.0);
                    continue;
                }
            };
            let (s, on) = (&all[c.list[n]], n == c.at);
            let Some(now) = s.choices.get(s.at) else { continue };
            let turn =
                c.turns[c.list[n]].get_or_insert_with(|| (Turn::new(&now.shows, 1), Turn::new(&now.example, 1), 1.0));
            for (t, new) in [(&mut turn.0, &now.shows), (&mut turn.1, &now.example)] {
                t.comma = self.taste.ways.comma();
                if t.to(new, 1) && self.taste.still {
                    t.rest();
                }
            }
            // Arrows, but none past the last choice.
            let mid = q.y + if tall(s) { 17.0 } else { h / 2.0 };
            let right = q.x + q.w - 12.0;
            for (by, x) in [(-1i64, right - 32.0), (1, right - 8.0)] {
                let can = by < 0 && s.at > 0 || by > 0 && s.at + 1 < s.choices.len();
                let b = Rect::new(x - 11.0, mid - 12.0, 22.0, 24.0);
                let under = can && over.is_some_and(|p| b.has(p.0, p.1));
                if under {
                    pen.fill(b, 7.0, Tone::Hover, 1.0);
                }
                let (tone, a) = if !can {
                    (Tone::Faint, 0.28)
                } else if on || under {
                    (Tone::Mark, 1.0)
                } else {
                    (Tone::Faint, 0.7)
                };
                let d = 2.6 * by as f32;
                pen.stroke((x - d, mid - 4.6), (x + d, mid), 1.5, tone, a);
                pen.stroke((x + d, mid), (x - d, mid + 4.6), 1.5, tone, a);
            }
            let x = right - 54.0;
            let title = self.words.label(&s.title, Hand::new(Face::Text, 400, Tone::Text), 13.5, Some(q.w * 0.46));
            pen.words(&title, q.x + 12.0, mid - title.height / 2.0, 1.0);
            let room = x - q.x - 28.0 - title.width();
            // The value slides in the direction it was changed.
            let hand = Hand::new(Face::Text, 500, if on { Tone::Mark } else { Tone::Soft });
            let (p, side) = (turn.0.part.value, turn.2);
            let push = if on { c.nudge.value } else { 0.0 };
            for (text, to, a) in
                [(&turn.0.old, -side * p, 1.0 - 1.8 * p), (&turn.0.new, side * (1.0 - p), (p - 0.2) / 0.8)]
            {
                if a <= 0.0 || p >= 1.0 && text.as_str() != turn.0.new {
                    continue;
                }
                let l = self.words.label(text, hand, 13.5, Some(room));
                pen.inside(to * 14.0 + push, 0.0, None, a as f32, |pen| {
                    pen.words(&l, x - l.width(), mid - l.height / 2.0, 1.0)
                });
                if p >= 1.0 {
                    break;
                }
            }
            if tall(s) {
                let l = &turn.1;
                view::turning(
                    pen,
                    &mut self.words,
                    l,
                    |_| (faint, 12.0),
                    (x, mid + 19.0 + 4.3),
                    (q.w - 90.0).max(60.0),
                    true,
                );
            }
            let seen = Rect::new(q.x, q.y.max(list.y), q.w, (q.y + h).min(list.y + list.h) - q.y.max(list.y));
            if seen.h > 0.0 && !c.deep() {
                hots.push((seen, Hot::Setting(n), false));
                for (by, bx) in [(-1i64, right - 44.0), (1, right - 20.0)] {
                    let b = Rect::new(
                        bx,
                        (mid - 13.0).max(list.y),
                        24.0,
                        (mid + 13.0).min(list.y + list.h) - (mid - 13.0).max(list.y),
                    );
                    if b.h > 0.0 {
                        hots.push((b, Hot::Step(n, by), false));
                    }
                }
            }
        }
    }
    /// The setting's name above its choices.
    fn choose_named(
        &mut self,
        pen: &mut Pen,
        i: &Inner,
        s: &Setting,
        r: Rect,
        on: bool,
        hots: &mut Vec<(Rect, Hot, bool)>,
    ) {
        let title = self.words.label(&s.title, Hand::new(Face::Text, 500, Tone::Text), 15.0, Some(r.w * 0.5));
        let mid = r.y + 25.0;
        pen.stroke((r.x + 26.0, mid - 5.0), (r.x + 21.0, mid), 1.6, Tone::Mark, 1.0);
        pen.stroke((r.x + 21.0, mid), (r.x + 26.0, mid + 5.0), 1.6, Tone::Mark, 1.0);
        pen.words(&title, r.x + 36.0, mid - title.height / 2.0, 1.0);
        let x = r.x + 36.0 + title.width() + 18.0;
        if on {
            hots.push((Rect::new(r.x + 8.0, r.y + 6.0, 30.0 + title.width() + 8.0, 38.0), Hot::Back, false));
        }
        i.field.draw(
            pen,
            &mut self.words,
            Rect::new(x, r.y + 8.0, r.x + r.w - 20.0 - x, 34.0),
            15.0,
            if s.free {
                "Find one, or type your own"
            } else if s.choices.len() > 8 {
                "Find one"
            } else {
                ""
            },
            self.active && on,
        );
    }
    #[allow(clippy::too_many_arguments)]
    fn choose_many(
        &mut self,
        pen: &mut Pen,
        i: &Inner,
        s: &Setting,
        r: Rect,
        list: Rect,
        on: bool,
        hots: &mut Vec<(Rect, Hot, bool)>,
    ) {
        pen.inside(0.0, 0.0, Some(list), 1.0, |pen| {
            if i.list.is_empty() {
                let l = self.words.label("Nothing found", Hand::new(Face::Text, 400, Tone::Faint), 13.0, None);
                pen.words(&l, r.x + 20.0, list.y + 12.0, 1.0);
                return;
            }
            let y0 = list.y - i.roll.top.value as f32;
            let over = self.over().filter(|p| list.has(p.0, p.1));
            let row = |n: usize| Rect::new(r.x + 8.0, y0 + 4.0 + n as f32 * ROW, r.w - 16.0, ROW);
            if let Some(n) = over.and_then(|p| (0..i.list.len()).find(|n| *n != i.at && row(*n).has(p.0, p.1))) {
                pen.fill(row(n), 8.0, Tone::Hover, 0.6);
            }
            let (y, h) = i.roll.mark();
            pen.float(Rect::new(r.x + 8.0, y0 + y, r.w - 16.0, h), 8.0, Tone::Picked, 1.0);
            for (n, what) in i.list.iter().enumerate() {
                let q = row(n);
                if q.y > list.y + list.h {
                    break;
                }
                if q.y + q.h < list.y {
                    continue;
                }
                let (shows, example, now) = match what {
                    Choice::At(a) => {
                        let c = &s.choices[*a];
                        (c.shows.clone(), c.example.as_str(), *a == s.at)
                    }
                    Choice::Typed(t) => (format!("“{t}”"), "", false),
                };
                if now {
                    pen.tick(Rect::new(q.x + 10.0, q.y + ROW / 2.0 - 8.0, 16.0, 16.0), 1.0, 1.8, Tone::Mark);
                }
                let e = self.words.label(
                    example,
                    Hand::new(Face::Text, 400, if n == i.at { Tone::Mark } else { Tone::Faint }),
                    12.5,
                    Some(q.w * 0.5),
                );
                pen.words(&e, q.x + q.w - 12.0 - e.width(), q.y + (ROW - e.height) / 2.0, 1.0);
                let l = self.words.label(
                    &shows,
                    Hand::new(Face::Text, if now { 500 } else { 400 }, Tone::Text),
                    13.5,
                    Some(q.w - 66.0 - e.width()),
                );
                pen.words(&l, q.x + 34.0, q.y + (ROW - l.height) / 2.0, 1.0);
                let seen = Rect::new(q.x, q.y.max(list.y), q.w, (q.y + ROW).min(list.y + list.h) - q.y.max(list.y));
                if on && seen.h > 0.0 {
                    hots.push((seen, Hot::Choice(n), false));
                }
            }
        });
    }
}
