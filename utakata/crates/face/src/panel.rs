//! What opens over a note: the palette with every action, the find bar, and the completions
//! at the caret.
use crate::{
    app::{App, Ask, FOOT, HEAD, Hot},
    keys::{self, ACTIONS, Do, Key},
    look::Tone,
    menu::Glyph,
    paint::Rect,
    pen::Pen,
    pour::Pour,
    roll::Roll,
    water,
    words::{Face, Hand, Laid, Wish as Text, Words},
};
use smithay_client_toolkit::seat::keyboard::Keysym;
use std::{cell::RefCell, ops::Range, sync::Arc};
use utakata_ink::{Act, Composed, Ink, To};
use utakata_keep::Id;
use utakata_think::{Kind, Offer};

/// A text field of one line.
pub struct Field {
    pub ink: Ink,
    /** Where its text began when it was last drawn, its layout, and its caret. */
    seen: RefCell<Option<(f32, Arc<Laid>, Rect)>>,
}
impl Field {
    pub fn new(text: &str) -> Field {
        Field { ink: Ink::new(text), seen: RefCell::new(None) }
    }
    /// The byte nearest to x.
    pub(crate) fn at(&self, x: f32) -> usize {
        let at = self.seen.borrow().as_ref().map_or(0, |(from, l, _)| l.at_x(0, x - from));
        let t = self.text();
        let mut at = at.min(t.len());
        while !t.is_char_boundary(at) {
            at -= 1;
        }
        at
    }
    pub(crate) fn caret(&self) -> Option<Rect> {
        self.seen.borrow().as_ref().map(|s| s.2)
    }
    pub fn text(&self) -> &str {
        self.ink.text()
    }
    pub fn act(&mut self, a: Act) {
        let a = match a {
            Act::Write(t) => Act::Write(t),
            Act::Paste(t) => Act::Paste(t.replace(['\n', '\r', '\t'], " ")),
            a => a,
        };
        self.ink.act(a, &|_, _| None);
    }
    /// Handles a key. Returns whether it was for the field.
    pub fn key(&mut self, k: &Key) -> bool {
        let a = match keys::action(k) {
            Some(Do::Undo) => Act::Back,
            Some(Do::Redo) => Act::Again,
            Some(Do::Whole) => Act::All,
            Some(_) => return false,
            None => match keys::typing(k) {
                Some(a) => a,
                None => return false,
            },
        };
        if matches!(
            a,
            Act::Enter | Act::In | Act::Out | Act::Go { to: To::Up | To::Down | To::BlockUp | To::BlockDown, .. }
        ) {
            return false;
        }
        self.act(a);
        true
    }
    pub fn picked(&self) -> String {
        self.text()[self.ink.leading().range()].to_string()
    }
    pub fn compose(&mut self, said: Composed) {
        self.ink.compose(said);
    }

    pub(crate) fn draw(&self, pen: &mut Pen, words: &mut Words, r: Rect, size: f32, hint: &str, on: bool) {
        let c = self.ink.leading();
        let compose = &self.ink.preedit().text;
        let mut text = self.text().to_string();
        text.insert_str(c.at, compose);
        let at = c.at + compose.len();
        let line = (size * 1.5).round();
        let l = words.lay(Text {
            text: &text,
            hands: &[],
            base: Hand::new(Face::Text, 400, Tone::Text),
            size,
            line,
            width: None,
            cut: false,
            hang: None,
        });
        let x = l.x_of(0, at);
        // A long text is scrolled so that the caret stays in view.
        let off = (x - r.w + 4.0).max(0.0);
        let y = r.y + (r.h - line) / 2.0;
        *self.seen.borrow_mut() = Some((r.x - off, l.clone(), Rect::new(r.x - off + x, y, 1.0, line)));
        pen.inside(0.0, 0.0, Some(Rect::new(r.x - 1.0, r.y, r.w + 2.0, r.h)), 1.0, |pen| {
            if text.is_empty() {
                let h = words.label(hint, Hand::new(Face::Text, 400, Tone::Faint), size, Some(r.w));
                pen.words(&h, r.x + 3.0, r.y + (r.h - h.height) / 2.0, 1.0);
            }
            if !c.is_empty() && on {
                for (sx, w) in l.stretches(0, &c.range()) {
                    pen.fill(Rect::new(r.x - off + sx, y, w, line), 2.0, Tone::Picked, 1.0);
                }
            }
            if !compose.is_empty() {
                for (sx, w) in l.stretches(0, &(c.at..at)) {
                    pen.fill(Rect::new(r.x - off + sx, y + line - 3.0, w, 1.0), 0.0, Tone::Mark, 1.0);
                }
            }
            pen.words(&l, r.x - off, y, 1.0);
            if on {
                pen.fill(
                    Rect::new(r.x - off + x - 0.5, r.y + (r.h - size * 1.35) / 2.0, 2.0, size * 1.35),
                    1.0,
                    Tone::Accent,
                    1.0,
                );
            }
        });
    }
}

// --- The palette -------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    Do(Do),
    Run(String),
    Kind(&'static str),
    /** To a note, at a place in it. */
    Go(Id, Range<usize>),
    /** To a note by its name, made if it is not there. */
    Follow(String),
}
#[derive(Clone, Debug)]
pub struct Entry {
    pub pick: Pick,
    pub name: String,
    pub keys: String,
    /** Small, after the name. */
    pub more: String,
}
pub struct Palette {
    pub field: Field,
    pub list: Vec<Entry>,
    pub at: usize,
    pub open: Pour,
    roll: Roll,
    /** It lists the notes linked with this one, not what can be done. */
    links: bool,
}

const ROW: f32 = 34.0;
const SEEN: usize = 9;
/// Completions: the height of a row, and how many rows are shown at once.
const OFFER: f32 = 28.0;
const OFFERS: usize = 6;

/// How well a name fits what was typed. Every word typed has to be in it. More is better.
pub(crate) fn fits(name: &str, typed: &str) -> Option<i32> {
    let name = name.to_lowercase();
    typed
        .to_lowercase()
        .split_whitespace()
        .map(|w| match name.find(w) {
            Some(0) => Some(3),
            Some(i) if name[..i].ends_with([' ', '(']) => Some(2),
            Some(_) => Some(1),
            None => None,
        })
        .sum()
}

const KINDS: [(&str, &str); 8] = [
    ("list", "Make it a list"),
    ("math", "Make it a note of sums"),
    ("sum", "Add up its numbers"),
    ("avg", "Average its numbers"),
    ("count", "Count its lines"),
    ("code", "Make it code"),
    ("timer", "Make it a note of timers"),
    ("paste", "Make it collect what you copy"),
];

impl App {
    pub(crate) fn palette(&mut self) {
        if let Some(p) = &mut self.palette
            && p.open.goal == 1.0
        {
            p.open.go(0.0);
            return;
        }
        self.offers = None;
        self.choose_leave();
        let open = self.poured(water::OPEN);
        self.palette =
            Some(Palette { field: Field::new(""), list: vec![], at: 0, open, roll: Roll::default(), links: false });
        self.fit();
        self.palette_list();
    }
    /// The same sheet with the notes linked with this one.
    pub(crate) fn palette_links(&mut self) {
        self.palette();
        if let Some(p) = &mut self.palette {
            p.links = p.open.goal == 1.0;
        }
        self.palette_list();
    }
    fn everything(&self) -> Vec<Entry> {
        let entry = |pick, name: String, keys: String| Entry { pick, name, keys, more: String::new() };
        let mut all: Vec<Entry> = ACTIONS
            .iter()
            .filter(|a| !matches!(a.act, Do::Palette | Do::Slot(_) | Do::PutSlot(_)))
            .map(|a| {
                entry(Pick::Do(a.act), a.name.into(), a.keys.first().map_or(String::new(), |_| keys::written(a.act)))
            })
            .collect();
        for n in 1..=9 {
            all.push(entry(Pick::Do(Do::Slot(n)), format!("Go to slot {n}"), keys::written(Do::Slot(n))));
            all.push(entry(
                Pick::Do(Do::PutSlot(n)),
                format!("Put this note in slot {n}"),
                keys::written(Do::PutSlot(n)),
            ));
        }
        all.extend(KINDS.iter().map(|(k, n)| entry(Pick::Kind(k), (*n).into(), (*k).into())));
        all.extend(self.taste.commands.iter().map(|(n, about)| {
            entry(Pick::Run(n.clone()), if about.is_empty() { n.clone() } else { about.clone() }, format!("::{n}"))
        }));
        all
    }
    fn palette_list(&mut self) {
        let Some(links) = self.palette.as_ref().map(|p| p.links) else { return };
        let all = if links { self.linked() } else { self.everything() };
        let Some(p) = &mut self.palette else { return };
        let typed = p.field.text().trim().to_string();
        let mut found: Vec<(i32, Entry)> =
            all.into_iter().filter_map(|e| Some((fits(&format!("{} {}", e.name, e.keys), &typed)?, e))).collect();
        if !typed.is_empty() {
            found.sort_by_key(|f| -f.0);
        }
        p.list = found.into_iter().map(|f| f.1).collect();
        p.at = 0;
        p.roll.put(0.0, ROW);
    }
    pub(crate) fn palette_to(&mut self, at: i64) {
        let view = self.palette_view();
        let Some(p) = &mut self.palette else { return };
        let n = p.list.len() as i64;
        if n == 0 {
            return;
        }
        // Down from the last goes to the first. A page stops at the ends.
        p.at = (if at < 0 {
            n - 1
        } else if at >= n {
            0
        } else {
            at
        }) as usize;
        let whole = n as f32 * ROW;
        p.roll.to(p.at as f32 * ROW, ROW, 0.0, view, whole);
    }
    /// How much of the list there is room for.
    fn palette_view(&self) -> f32 {
        (SEEN as f32 * ROW).min(self.h - 122.0).max(ROW)
    }
    /// The height the window needs for it, however short the list is just now.
    pub(crate) fn palette_high(&self) -> Option<f32> {
        self.palette.as_ref().filter(|p| p.open.goal == 1.0).map(|_| 122.0 + SEEN as f32 * ROW)
    }
    pub(crate) fn palette_roll(&mut self) -> Option<(&mut Roll, f32, f32)> {
        let view = self.palette_view();
        self.palette.as_mut().map(|p| {
            let whole = p.list.len() as f32 * ROW;
            (&mut p.roll, view, whole)
        })
    }
    pub(crate) fn palette_key(&mut self, k: &Key) {
        let Some(p) = &mut self.palette else { return };
        let at = p.at as i64;
        match k.sym {
            Keysym::Escape => {
                p.open.go(0.0);
            }
            Keysym::Return | Keysym::KP_Enter => {
                let e = p.list.get(p.at).cloned();
                if let Some(e) = e {
                    self.palette_take(e.pick);
                }
            }
            Keysym::Down | Keysym::Tab => self.palette_to(at + 1),
            Keysym::Up | Keysym::ISO_Left_Tab => self.palette_to(at - 1),
            Keysym::Next => {
                let n = p.list.len() as i64;
                self.palette_to((at + 8).min(n - 1));
            }
            Keysym::Prior => self.palette_to((at - 8).max(0)),
            _ if keys::action(k) == Some(if p.links { Do::Links } else { Do::Palette }) => {
                p.open.go(0.0);
            }
            _ if keys::action(k) == Some(Do::Paste) => self.asks.push(Ask::Paste),
            _ => {
                let was = p.field.text().to_string();
                if p.field.key(k) && p.field.text() != was {
                    self.palette_list();
                }
            }
        }
    }
    pub(crate) fn palette_take(&mut self, pick: Pick) {
        if let Some(p) = &mut self.palette {
            p.open.go(0.0);
        }
        match pick {
            Pick::Do(Do::Hide) => self.asks.push(Ask::Hide),
            Pick::Do(d) => self.act_on(d),
            Pick::Run(name) => self.command(&name, vec![], None),
            Pick::Go(id, at) => {
                self.leaves_for(&id);
                self.go_to(&id);
                if !at.is_empty() {
                    self.land(vec![at]);
                }
            }
            Pick::Follow(name) => self.follow_link(format!("[[{name}]]")),
            Pick::Kind(word) => {
                // The first word of a note decides its kind.
                let p = self.page();
                let first = p.at(0).end;
                let old = p.kind != Kind::Plain;
                let title = p.text()[..first].split_whitespace().next().unwrap_or("").len();
                self.act(Act::Put { at: 0, select: false });
                if old {
                    self.act(Act::Put { at: title, select: true });
                    self.act(Act::Write(word.into()));
                } else {
                    self.act(Act::Write(if first == 0 { word.into() } else { format!("{word}\n") }));
                }
            }
        }
    }
    pub(crate) fn palette_draw(&mut self, pen: &mut Pen) {
        let Some(mut p) = self.palette.take() else { return };
        let w = (self.w - 40.0).min(480.0);
        let h = 58.0 + (p.list.len().max(1) as f32 * ROW).min(self.palette_view());
        let r = Rect::new(((self.w - w) / 2.0).round(), 54.0, w, h);
        let r = p.open.to(r, false);
        p.open.veil(pen, self.whole());
        let light = self.look.light;
        let mut hots = vec![
            (self.whole(), Hot::Outside, false),
            (r, Hot::Nothing, false),
            (Rect::new(r.x + 8.0, r.y + 6.0, r.w - 16.0, 40.0), Hot::Field, false),
        ];
        p.open.draw(pen, 14.0, light, |pen| {
            p.field.draw(
                pen,
                &mut self.words,
                Rect::new(r.x + 20.0, r.y + 8.0, r.w - 40.0, 34.0),
                15.0,
                if p.links { "Notes linked with this one" } else { "What would you like to do?" },
                self.active,
            );
            pen.fill(Rect::new(r.x, r.y + 49.0, r.w, 1.0), 0.0, Tone::Line, 0.7);
            let list = Rect::new(r.x, r.y + 54.0, r.w, r.h - 58.0);
            if p.list.is_empty() {
                let l = self.words.label(
                    if p.links && p.field.text().is_empty() {
                        "None yet. Write [[ and the name of a note"
                    } else {
                        "Nothing found"
                    },
                    Hand::new(Face::Text, 400, Tone::Faint),
                    13.0,
                    Some(r.w - 40.0),
                );
                pen.words(&l, r.x + 20.0, list.y + 8.0, 1.0);
                return;
            }
            pen.inside(0.0, 0.0, Some(list), 1.0, |pen| {
                let y0 = list.y - p.roll.top.value as f32;
                let over = self
                    .over()
                    .filter(|q| list.has(q.0, q.1))
                    .map(|q| ((q.1 - y0) / ROW) as usize)
                    .filter(|i| *i != p.at && *i < p.list.len());
                if let Some(i) = over {
                    pen.fill(Rect::new(r.x + 8.0, y0 + i as f32 * ROW, r.w - 16.0, ROW), 8.0, Tone::Hover, 0.6);
                }
                let (y, h) = p.roll.mark();
                pen.float(Rect::new(r.x + 8.0, y0 + y, r.w - 16.0, h), 8.0, Tone::Picked, 1.0);
                let first = (p.roll.top.value as f32 / ROW).max(0.0) as usize;
                for (i, e) in p.list.iter().enumerate().skip(first).take(SEEN + 2) {
                    let y = y0 + i as f32 * ROW;
                    if y > list.y + list.h {
                        break;
                    }
                    let k = self.words.label(
                        &e.keys,
                        Hand::new(Face::Text, 500, if i == p.at { Tone::Mark } else { Tone::Faint }),
                        12.0,
                        None,
                    );
                    pen.words(&k, r.x + r.w - 20.0 - k.width(), y + (ROW - k.height) / 2.0, 1.0);
                    let l = self.words.label(
                        &e.name,
                        Hand::new(Face::Text, 400, Tone::Text),
                        13.5,
                        Some(r.w - 60.0 - k.width()),
                    );
                    pen.words(&l, r.x + 20.0, y + (ROW - l.height) / 2.0, 1.0);
                    let room = r.w - 40.0 - k.width() - l.width() - 28.0;
                    if !e.more.is_empty() && room > 50.0 {
                        let m = self.words.label(&e.more, Hand::new(Face::Text, 400, Tone::Faint), 12.0, Some(room));
                        pen.words(
                            &m,
                            r.x + 32.0 + l.width(),
                            y + (ROW - l.height) / 2.0 + l.rows[0].foot - m.rows[0].foot,
                            1.0,
                        );
                    }
                    let seen =
                        Rect::new(r.x + 8.0, y.max(list.y), r.w - 16.0, (y + ROW).min(list.y + list.h) - y.max(list.y));
                    if seen.h > 0.0 {
                        hots.push((seen, Hot::Pick(i), false));
                    }
                }
            });
        });
        if p.open.goal == 1.0 {
            self.hots.extend(hots);
        }
        self.palette = Some(p);
    }

    // --- Finding -------------------------------------------------------------

    pub(crate) fn find(&mut self, both: bool) {
        // Search for what is selected.
        let picked = {
            let p = self.page();
            p.text()[p.ink.leading().range()].to_string()
        };
        let picked = if picked.contains('\n') { String::new() } else { picked };
        self.offers = None;
        match &mut self.find {
            Some(f) if f.open.goal == 1.0 => {
                if both == f.both && !f.second {
                    return self.find_leave();
                }
                f.both = both;
                f.second = false;
            }
            _ => {
                // Opened by a key, it comes out of the edge above its place.
                let mut old = self.find.take();
                let mut open = self.going(water::OPEN).unwrap_or_else(|| {
                    let new = Pour::new(None, water::OPEN);
                    match &mut old {
                        Some(f) => std::mem::replace(&mut f.open, new),
                        None => new,
                    }
                });
                open.go(1.0);
                let words = if picked.is_empty() {
                    old.as_ref().map_or(String::new(), |f| f.field.text().to_string())
                } else {
                    picked
                };
                let mut field = Field::new(&words);
                field.act(Act::All);
                self.find = Some(Find {
                    field,
                    with: old.map_or_else(|| Field::new(""), |f| f.with),
                    both,
                    second: false,
                    open,
                });
            }
        }
        self.find_again(true);
    }
    pub(crate) fn find_leave(&mut self) {
        if let Some(f) = &mut self.find {
            f.open.go(0.0);
        }
        let id = self.front();
        if let Some(p) = self.pages.get_mut(&id) {
            p.found.clear();
            p.meant = None;
        }
    }
    /// Searches again. `go`: go to the first match after the caret.
    pub(crate) fn find_again(&mut self, go: bool) {
        let Some(words) = self.find.as_ref().filter(|f| f.open.goal == 1.0).map(|f| f.field.text().to_string()) else {
            return;
        };
        let p = self.page();
        p.found = if words.is_empty() { vec![] } else { p.ink.find(&words, false) };
        let from = p.ink.leading().range().start;
        p.meant = p.found.iter().position(|r| r.start >= from).or(if p.found.is_empty() { None } else { Some(0) });
        if go {
            self.find_show();
        }
    }
    fn find_show(&mut self) {
        let p = self.page();
        let Some(r) = p.meant.and_then(|i| p.found.get(i).cloned()) else { return };
        self.act(Act::Put { at: r.start, select: false });
        self.act(Act::Put { at: r.end, select: true });
    }
    pub(crate) fn find_step(&mut self, by: i64) {
        // The places of a search in all notes are gone through without the bar.
        if self.find.as_ref().is_none_or(|f| f.open.goal != 1.0) && self.page().found.is_empty() {
            let Some(f) = &mut self.find else { return self.find(false) };
            f.open.go(1.0);
            self.find_again(false);
        }
        let p = self.page();
        let n = p.found.len() as i64;
        if n == 0 {
            return;
        }
        // From where the caret is now.
        let here = p.ink.leading().range();
        let on = p.found.iter().position(|r| *r == here);
        let i = match (on, by > 0) {
            (Some(i), _) => i as i64 + by,
            (None, true) => p.found.partition_point(|r| r.start < here.end) as i64,
            (None, false) => p.found.partition_point(|r| r.end <= here.start) as i64 - 1,
        };
        p.meant = Some(i.rem_euclid(n) as usize);
        self.find_show();
    }
    pub(crate) fn replace(&mut self, all: bool) {
        let Some(with) = self.find.as_ref().map(|f| f.with.text().to_string()) else { return };
        let p = self.page();
        let here = p.ink.leading().range();
        let at: Vec<Range<usize>> = if all {
            p.found.clone()
        } else if p.found.contains(&here) {
            vec![here]
        } else {
            return self.find_step(1);
        };
        if at.is_empty() {
            return;
        }
        let n = at.len();
        self.change(|p| p.ink.replace(&at, &with));
        self.find_again(!all);
        if all {
            self.say(if n == 1 { "Replaced in 1 place".into() } else { format!("Replaced in {n} places") });
        }
    }
    pub(crate) fn find_key(&mut self, k: &Key) -> bool {
        let Some(f) = &mut self.find else { return false };
        match k.sym {
            Keysym::Escape => self.find_leave(),
            Keysym::Return | Keysym::KP_Enter => match (f.both && f.second, k.ctrl || k.alt) {
                (true, all) => self.replace(all),
                (false, _) => self.find_step(if k.shift { -1 } else { 1 }),
            },
            Keysym::Down => self.find_step(1),
            Keysym::Up => self.find_step(-1),
            Keysym::Tab | Keysym::ISO_Left_Tab if !k.ctrl => {
                if f.both {
                    f.second = !f.second;
                } else {
                    f.both = true;
                    f.second = true;
                }
            }
            _ => {
                let second = f.second;
                let field = if second { &mut f.with } else { &mut f.field };
                let was = field.text().to_string();
                if !field.key(k) {
                    return false;
                }
                if !second && f.field.text() != was {
                    self.find_again(true);
                }
            }
        }
        true
    }
    pub(crate) fn find_draw(&mut self, pen: &mut Pen) {
        let Some(mut f) = self.find.take() else { return };
        let pane = self.pane(self.right);
        let w = (pane.1 - 24.0).min(380.0);
        let r = Rect::new((pane.0 + pane.1 - w - 12.0).round(), 48.0, w, if f.both { 80.0 } else { 44.0 });
        let id = self.front();
        let (n, meant) = self.pages.get(&id).map_or((0, None), |p| (p.found.len(), p.meant));
        let light = self.look.light;
        let r = f.open.to(r, false);
        let mut hots = vec![(r, Hot::Finder(r.y + 43.0), self.right)];
        let side = self.right;
        f.open.draw(pen, 12.0, light, |pen| {
            let count = if f.field.text().is_empty() {
                String::new()
            } else if n == 0 {
                "not found".into()
            } else {
                format!("{} of {}", meant.map_or(0, |m| m + 1), self.taste.ways.parted(&n.to_string()))
            };
            let l = self.words.label(&count, Hand::new(Face::Text, 400, Tone::Faint), 12.0, None);
            for (i, (g, hot)) in [
                (Glyph::Up, Hot::Do(Do::Before)),
                (Glyph::Down, Hot::Do(Do::Next)),
                (Glyph::Cross, Hot::Key(Keysym::Escape, "")),
            ]
            .into_iter()
            .enumerate()
            {
                self.glyph(
                    pen,
                    Rect::new(r.x + r.w - 84.0 + i as f32 * 26.0, r.y + 9.0, 26.0, 26.0),
                    g,
                    i == 2 || n > 0,
                    (hot, side),
                    &mut hots,
                );
            }
            pen.words(&l, r.x + r.w - 92.0 - l.width(), r.y + (44.0 - l.height) / 2.0, 1.0);
            f.field.draw(
                pen,
                &mut self.words,
                Rect::new(r.x + 16.0, r.y + 6.0, (r.w - 120.0 - l.width()).max(40.0), 32.0),
                14.0,
                "Find",
                self.active && !f.second,
            );
            if f.both {
                pen.fill(Rect::new(r.x, r.y + 42.0, r.w, 1.0), 0.0, Tone::Line, 0.6);
                let some = [("Replace", "Enter", Hot::Swap(false)), ("All", "Ctrl Enter", Hot::Swap(true))];
                let wide = self.strip_width(&some);
                self.strip(pen, (r.x + r.w - 6.0 - wide, r.y + 61.0), r.x + r.w, &some, &mut hots);
                f.with.draw(
                    pen,
                    &mut self.words,
                    Rect::new(r.x + 16.0, r.y + 45.0, (r.w - 34.0 - wide).max(40.0), 32.0),
                    14.0,
                    "Replace with",
                    self.active && f.second,
                );
            }
        });
        if f.open.goal == 1.0 {
            self.hots.extend(hots);
        }
        self.find = Some(f);
    }

    // --- Completions -------------------------------------------------------------

    /// Where some are `there` they go along with each letter. New ones wait until the hand rests for a moment:
    /// after every letter of a word they would only flicker beside it.
    pub(crate) fn offer_soon(&mut self, there: bool) {
        if there {
            return self.offer();
        }
        let id = self.front();
        self.offers_at = self.pages.get(&id).map(|p| (self.t + 0.18, id.clone(), p.lead()));
    }
    /// Says whether there are any, if it is still about the same place.
    pub(crate) fn offer_now(&mut self) -> bool {
        let Some((_, id, at)) = self.offers_at.take() else { return false };
        if id != self.front()
            || self.field().is_some()
            || self.menu.is_some()
            || self.pages.get(&id).is_none_or(|p| p.lead() != at)
        {
            return false;
        }
        self.offer();
        self.offers.is_some()
    }
    fn offer(&mut self) {
        let id = self.front();
        (self.offers, self.offers_at) = (None, None);
        let Some(p) = self.pages.get(&id) else { return };
        let at = p.lead();
        if p.ink.carets().len() > 1 || !p.ink.leading().is_empty() {
            return;
        }
        let line = p.at(p.line_of(at));
        let before = &p.text()[line.start..at];
        let list: Vec<Offer> = match before.strip_prefix("::") {
            Some(typed) if !matches!(p.kind, Kind::Code(_)) && !typed.contains(' ') => self
                .taste
                .commands
                .iter()
                .chain([&("settings".to_string(), "Open the settings".to_string())])
                .filter(|c| c.0.starts_with(typed) && c.0 != typed)
                .map(|(n, about)| Offer {
                    at: line.start..at,
                    with: format!("::{n} "),
                    shown: format!("::{n}"),
                    about: about.clone(),
                })
                .collect(),
            _ => self.offers_of(&id, at),
        };
        if !list.is_empty() {
            let mut roll = Roll::default();
            roll.put(0.0, OFFER);
            self.offers = Some(Offers { list, at: 0, chosen: false, roll });
        }
    }
    /// Handles a key. Returns whether it was for the completions.
    pub(crate) fn offer_key(&mut self, k: &Key) -> bool {
        // Who takes the first of them does not wait for it to be seen.
        if k.sym == Keysym::Tab && self.offers_at.is_some() {
            self.offer_now();
        } else {
            self.offers_at = None;
        }
        let Some(o) = &mut self.offers else { return false };
        if k.ctrl || k.alt {
            return false;
        }
        let n = o.list.len();
        match k.sym {
            Keysym::Down => {
                o.at = if o.chosen { (o.at + 1) % n } else { 1 % n };
                o.go();
            }
            Keysym::Up => {
                o.at = (o.at + n - 1) % n;
                o.go();
            }
            Keysym::Tab => {
                let i = o.at;
                self.offer_take(i);
            }
            Keysym::Return | Keysym::KP_Enter if o.chosen => {
                let i = o.at;
                self.offer_take(i);
            }
            Keysym::Escape => self.offers = None,
            _ => return false,
        }
        true
    }
    pub(crate) fn offer_take(&mut self, i: usize) {
        let Some(o) = self.offers.take() else { return };
        let Some(o) = o.list.get(i) else { return };
        self.act(Act::Put { at: o.at.start, select: false });
        self.act(Act::Put { at: o.at.end, select: true });
        self.act(Act::Write(o.with.clone()));
        self.offers = None;
    }
    /// The height the window needs for them, if there is no room above the caret either.
    pub(crate) fn offers_high(&mut self, now: f32) -> Option<f32> {
        let h = self.offers.as_ref()?.list.len().min(OFFERS) as f32 * OFFER + 10.0;
        let c = self.caret_place();
        let low = c.y + c.h + h + 15.0;
        (low > now && c.y - h - 6.0 < HEAD).then_some(low)
    }
    pub(crate) fn offers_draw(&mut self, pen: &mut Pen) {
        // The completions move with the caret. While they fade they stay where they were.
        if let Some(o) = &self.offers {
            let o = o.clone();
            let c = self.caret_place();
            self.offers_were = Some((o, c));
        }
        let live = self.offers.is_some();
        let Some((o, c)) = &self.offers_were else { return };
        let (list, at, (mark_y, mark_h), top, c) = (o.list.clone(), o.at, o.roll.mark(), o.roll.top.value as f32, *c);
        let rows: Vec<_> = list
            .iter()
            .enumerate()
            .map(|(i, o)| {
                let on = i == at;
                (
                    self.words.label(
                        &o.shown,
                        Hand::new(Face::Text, 500, if on { Tone::Mark } else { Tone::Text }),
                        13.0,
                        Some(220.0),
                    ),
                    self.words.label(&o.about, Hand::new(Face::Text, 400, Tone::Faint), 12.0, Some(240.0)),
                )
            })
            .collect();
        // As wide as the widest of all rows, so that the width stays the same while scrolling.
        let (a, b) = rows.iter().fold((0f32, 0f32), |m, r| (m.0.max(r.0.width()), m.1.max(r.1.width())));
        let (w, h) = (a + if b > 0.0 { b + 24.0 } else { 0.0 } + 28.0, rows.len().min(OFFERS) as f32 * OFFER + 10.0);
        let below = c.y + c.h + 6.0;
        let above = c.y - h - 6.0;
        // Not over the note's total at the foot, unless there is no room above.
        let under = below + h < self.h - FOOT || above < HEAD && below + h < self.h - 8.0;
        let y = if under { below } else { above };
        let r = Rect::new((c.x - 12.0).min(self.w - w - 8.0).max(8.0).round(), y.round(), w.round(), h);
        self.offered.from(Rect::new(c.x - 5.0, c.y, 10.0, c.h));
        self.offered.to(r, true);
        let list = Rect::new(r.x + 5.0, r.y + 5.0, r.w - 10.0, h - 10.0);
        let mut hots = vec![];
        self.offered.draw(pen, 10.0, self.look.light, |pen| {
            pen.inside(0.0, 0.0, Some(list), 1.0, |pen| {
                pen.float(Rect::new(list.x, list.y - top + mark_y, list.w, mark_h), 6.0, Tone::Picked, 1.0);
                for (i, (name, about)) in rows.iter().enumerate() {
                    let q = Rect::new(list.x, list.y - top + i as f32 * OFFER, list.w, OFFER);
                    if q.y + q.h <= list.y || q.y >= list.y + list.h {
                        continue;
                    }
                    pen.words(name, q.x + 9.0, q.y + (OFFER - name.height) / 2.0, 1.0);
                    pen.words(about, q.x + q.w - 9.0 - about.width(), q.y + (OFFER - about.height) / 2.0, 1.0);
                    let seen = Rect::new(q.x, q.y.max(list.y), q.w, (q.y + q.h).min(list.y + list.h) - q.y.max(list.y));
                    if live {
                        hots.push((seen, Hot::Offer(i), self.right));
                    }
                }
            })
        });
        self.hots.extend(hots);
    }
}

pub struct Find {
    pub field: Field,
    pub with: Field,
    pub both: bool,
    /** One writes in the second line. */
    pub second: bool,
    pub open: Pour,
}
#[derive(Clone)]
pub struct Offers {
    pub list: Vec<Offer>,
    pub at: usize,
    /** One went to it by a key, so Enter takes it. */
    pub chosen: bool,
    pub roll: Roll,
}
impl Offers {
    fn go(&mut self) {
        self.chosen = true;
        self.roll.to(
            self.at as f32 * OFFER,
            OFFER,
            0.0,
            (self.list.len().min(OFFERS)) as f32 * OFFER,
            self.list.len() as f32 * OFFER,
        );
    }
}

impl Palette {
    pub fn still(&self) -> bool {
        self.open.still() && self.roll.still()
    }
    pub fn tick(&mut self, dt: f64) {
        self.open.tick(dt);
        self.roll.tick(dt);
    }
    pub fn gone(&self) -> bool {
        self.open.gone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_that_fit() {
        assert_eq!(fits("New note", "no"), Some(2));
        assert_eq!(fits("New note", "note new"), Some(5));
        assert_eq!(fits("New note", "old"), None);
        assert_eq!(fits("New note", ""), Some(0));
    }
}
