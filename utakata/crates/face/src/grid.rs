//! All notes as cards on one wide table. The view zooms out from the open note to its card
//! among the others, and back in.
//!
//! This file opens and closes it, searches in it and moves it. Keys and pointer are in
//! `grid/hand.rs`, and it is drawn in `grid/draw.rs`.
mod draw;
mod hand;

use crate::{
    app::App,
    keys::{self, Do},
    paint::{Scene, Sheet},
    panel::Field,
    pen::Pen,
    seek,
    water::{self, Hand as Finger, Spring},
};
use std::{collections::HashMap, sync::Arc};
use utakata_keep::Id;

const TOP: f32 = 60.0;
const FOOT: f32 = 34.0;
const GAP: f32 = 14.0;
/// The text size on a card, against that in a note.
const SMALL: f32 = 0.72;
/// So few notes need no suggestions for a search.
const FEW: usize = 6;
const HINT: &str = "Search in all notes";

struct Place {
    x: Spring,
    y: Spring,
    seen: Spring,
}
struct Lift {
    id: Id,
    from: (f32, f32),
    at: (f32, f32),
    grip: (f32, f32),
    up: Spring,
    off: bool,
}

pub struct Grid {
    /// 0 is one note, 1 is all notes.
    pub open: Spring,
    scroll: Spring,
    pub field: Field,
    /// The notes in the order shown. In a search the best match is first.
    pub order: Vec<Id>,
    places: HashMap<Id, Place>,
    pub at: usize,
    pub chosen: Vec<Id>,
    /// The note that fills the window when zoomed in.
    anchor: Id,
    /// What a change of anchor would have moved the table by, going back to 0.
    shift: [Spring; 2],
    lift: Option<Lift>,
    cards: HashMap<Id, Arc<Sheet>>,
    page: Option<Arc<Sheet>>,
    pinch: Option<(f64, Finger)>,
    size: (f32, f32),
    /// What a search understood, or had to leave out.
    said: String,
    /// Searches that would find something, each with how many notes; and those still to try.
    chips: Vec<(String, usize)>,
    untried: Vec<String>,
}

/// Where the cards lie: how many in a row, how big, how far from the left.
#[derive(Clone, Copy)]
struct Table {
    n: usize,
    w: f32,
    h: f32,
    left: f32,
}
impl Table {
    fn of(w: f32, h: f32) -> Table {
        let side = (w * 0.035).clamp(16.0, 40.0);
        let n = (((w - 2.0 * side + GAP) / (224.0 + GAP)) as usize).max(2);
        let cw = ((w - 2.0 * side - (n as f32 - 1.0) * GAP) / n as f32).floor();
        Table { n, w: cw, h: (cw * h / w).round(), left: ((w - n as f32 * cw - (n as f32 - 1.0) * GAP) / 2.0).round() }
    }
    fn place(&self, i: usize) -> (f64, f64) {
        ((self.left + (i % self.n) as f32 * (self.w + GAP)) as f64, (TOP + (i / self.n) as f32 * (self.h + GAP)) as f64)
    }
    fn high(&self, n: usize) -> f64 {
        n.div_ceil(self.n) as f64 * (self.h + GAP) as f64 - GAP as f64
    }
}

impl App {
    fn table(&self) -> Table {
        Table::of(self.w, self.h)
    }
    /// How far the table can be scrolled.
    fn table_end(&self, n: usize) -> f64 {
        (self.table().high(n) - (self.h - TOP - FOOT) as f64).max(0.0)
    }

    pub(crate) fn grid_open(&mut self) {
        self.offers = None;
        self.find_leave();
        self.past_leave();
        if let Some(g) = &mut self.grid {
            g.open.go(1.0);
            return;
        }
        // The cards take all the room there is.
        if let Some(room) = self.room {
            self.h = room;
        }
        let quick = water::OVERVIEW;
        let mut open = Spring::new(0.0, quick, 0.0008);
        open.go(1.0);
        let anchor = self.current.clone();
        self.right = false;
        self.grid = Some(Box::new(Grid {
            open,
            scroll: Spring::new(0.0, water::SNAP, 0.05),
            field: Field::new(""),
            order: vec![],
            places: HashMap::new(),
            at: 0,
            chosen: vec![],
            anchor,
            shift: [Spring::new(0.0, quick, 0.05), Spring::new(0.0, quick, 0.05)],
            lift: None,
            cards: HashMap::new(),
            page: None,
            pinch: None,
            size: (self.w, self.h),
            said: String::new(),
            chips: vec![],
            untried: vec![],
        }));
        self.grid_fill();
        let i = self.here();
        if let Some(g) = &mut self.grid {
            g.at = i;
        }
        self.grid_follow(true);
        self.grid_page();
        let tags: Vec<String> = self.keep.tags().into_iter().take(4).map(|t| format!("#{}", t.0)).collect();
        let tag = |i: usize| tags.get(i).cloned();
        let word = |w: &str| Some(w.to_string());
        if self.keep.notes().len() > FEW
            && let Some(g) = &mut self.grid
        {
            g.untried = [
                tag(3),
                tag(2),
                word("photos"),
                word("code"),
                word("lists"),
                tag(1),
                tag(0),
                word("todo"),
                word("last month"),
                word("last week"),
                word("today"),
            ]
            .into_iter()
            .flatten()
            .collect();
        }
    }
    /// Opens all notes to search in them, with the last search ready to go on or to write over.
    pub(crate) fn grid_seek(&mut self) {
        let new = self.grid.is_none();
        self.grid_open();
        let sought = self.sought.clone();
        let Some(g) = &mut self.grid else { return };
        if new && !sought.is_empty() {
            g.field = Field::new(&sought);
            g.at = 0;
            g.order.clear();
        }
        g.field.act(utakata_ink::Act::All);
        if new {
            self.grid_fill();
            self.grid_follow(true);
        }
    }
    /// Searches for these words, as if they were typed.
    pub(crate) fn grid_words(&mut self, words: &str) {
        let Some(g) = &mut self.grid else { return };
        g.field = Field::new(words);
        g.field.act(utakata_ink::Act::Go { to: utakata_ink::To::End, select: false });
        g.at = 0;
        g.order.clear();
        g.chosen.clear();
        self.grid_fill();
        self.grid_follow(false);
    }
    fn seeks(&self, typed: &str) -> seek::Found {
        seek::seek(&self.keep, typed, &self.seeking())
    }
    fn seeking(&self) -> seek::Now<'_> {
        seek::Now {
            now: self.now,
            offset: self.taste.offset,
            ahead: self.taste.ahead,
            words: &self.taste.words,
            ways: self.taste.ways,
        }
    }
    /// Tries one search in each frame, so that none waits for all of them.
    fn grid_try(&mut self) {
        let Some(typed) = self.grid.as_mut().and_then(|g| g.untried.pop()) else { return };
        let (n, all) = (seek::count(&self.keep, &typed, &self.seeking()), self.keep.notes().len());
        let Some(g) = &mut self.grid else { return };
        // What finds everything says nothing, nor does a longer time in which there was nothing more.
        if n > 0 && n < all && !(typed.starts_with("last") && g.chips.last().is_some_and(|c| c.1 == n)) {
            g.chips.push((typed, n));
        }
    }
    /// Keeps a picture of the window, to show while it shrinks to a card.
    fn grid_page(&mut self) {
        let (w, h) = (self.w, self.h);
        let sheet = self.raster(w, h, |a, pen| a.near(pen));
        if let Some(g) = &mut self.grid {
            g.page = Some(Arc::new(Sheet::flat(sheet.0, sheet.1, sheet.2)));
        }
    }
    pub(crate) fn raster(&mut self, w: f32, h: f32, f: impl FnOnce(&mut App, &mut Pen)) -> (i32, i32, Vec<u32>) {
        let (w, h, scene) = self.plan(w, h, f);
        (w, h, scene.alone(w, h, &self.tones))
    }
    /// What is to be painted for a picture of its own, which any thread can do then.
    fn plan(&mut self, w: f32, h: f32, f: impl FnOnce(&mut App, &mut Pen)) -> (i32, i32, Scene) {
        let scale = self.words.scale;
        let mut pen = Pen::new(scale);
        let hots = std::mem::take(&mut self.hots);
        f(self, &mut pen);
        self.hots = hots;
        let (pw, ph) = ((w * scale).round().max(1.0) as i32, (h * scale).round().max(1.0) as i32);
        (pw, ph, Scene::new(pen.items))
    }

    /// Works out which cards there are and where each belongs.
    pub(crate) fn grid_fill(&mut self) {
        let table = self.table();
        let typed = self.grid.as_ref().map_or(String::new(), |g| g.field.text().trim().to_string());
        let found = if typed.is_empty() { seek::Found::default() } else { self.seeks(&typed) };
        let Some(g) = &mut self.grid else { return };
        let without = found.without.iter().map(|w| format!("“{w}”")).collect::<Vec<_>>().join(", ");
        g.said = if without.is_empty() {
            found.said
        } else if found.hits.is_empty() {
            String::new()
        } else {
            format!("Without {without}")
        };
        self.marks = found.hits.iter().filter(|h| !h.at.is_empty()).map(|h| (h.id.clone(), h.at.clone())).collect();
        let was = g.order.get(g.at).cloned();
        g.order = if typed.is_empty() {
            self.keep.notes().iter().map(|n| n.id.clone()).collect()
        } else {
            found.hits.into_iter().map(|h| h.id).collect()
        };
        // A card being dragged gets the place where it would be dropped.
        if let Some(l) = g.lift.as_ref().filter(|l| l.off) {
            let (x, y) = (l.at.0 - l.grip.0 + table.w / 2.0, l.at.1 - l.grip.1 + table.h / 2.0 + g.scroll.value as f32);
            let col = ((x - table.left) / (table.w + GAP)).floor().clamp(0.0, table.n as f32 - 1.0) as usize;
            let row = ((y - TOP) / (table.h + GAP)).floor().max(0.0) as usize;
            let id = l.id.clone();
            let held: Vec<Id> = if g.chosen.contains(&id) {
                g.order.iter().filter(|o| g.chosen.contains(o)).cloned().collect()
            } else {
                vec![id]
            };
            g.order.retain(|o| !held.contains(o));
            let to = (row * table.n + col).min(g.order.len());
            for (i, h) in held.into_iter().enumerate() {
                g.order.insert(to + i, h);
            }
        }
        if let Some(i) = was.and_then(|w| g.order.iter().position(|o| *o == w)) {
            g.at = i;
        }
        g.at = g.at.min(g.order.len().saturating_sub(1));
        for (i, id) in g.order.iter().enumerate() {
            let (x, y) = table.place(i);
            match g.places.get_mut(id) {
                Some(p) => {
                    p.x.go(x);
                    p.y.go(y);
                    p.seen.go(1.0);
                }
                None => {
                    let mut seen = Spring::new(if g.open.value < 0.5 { 1.0 } else { 0.0 }, water::STILL, 0.004);
                    seen.go(1.0);
                    g.places.insert(
                        id.clone(),
                        Place { x: Spring::new(x, water::DROP, 0.02), y: Spring::new(y, water::DROP, 0.02), seen },
                    );
                }
            }
        }
        let here: std::collections::HashSet<&Id> = g.order.iter().collect();
        for (id, p) in &mut g.places {
            if !here.contains(id) {
                p.seen.go(0.0);
            }
        }
        g.chosen.retain(|c| here.contains(c));
    }
    fn grid_follow(&mut self, at_once: bool) {
        let table = self.table();
        let view = (self.h - TOP - FOOT) as f64;
        let Some(n) = self.grid.as_ref().map(|g| g.order.len()) else { return };
        let end = self.table_end(n);
        let Some(g) = &mut self.grid else { return };
        let y = table.place(g.at).1 - TOP as f64;
        let to = g.scroll.goal.min(y - 12.0).max(y + table.h as f64 + 12.0 - view).clamp(0.0, end);
        g.scroll.feel = water::SNAP;
        if at_once { g.scroll.put(to) } else { g.scroll.go(to) }
    }

    /// Zooms into one note.
    pub(crate) fn grid_into(&mut self, id: &str) {
        if self.index(id).is_none() {
            return;
        }
        let before = self.grid_origin();
        let table = self.table();
        if let Some(g) = &mut self.grid {
            // The table must not jump when another note becomes the anchor.
            if g.anchor != id {
                g.anchor = id.into();
                if !g.places.contains_key(id) {
                    let (x, y) = table.place(0);
                    g.places.insert(
                        id.into(),
                        Place {
                            x: Spring::new(x, water::DROP, 0.02),
                            y: Spring::new(y, water::DROP, 0.02),
                            seen: Spring::new(1.0, water::STILL, 0.004),
                        },
                    );
                }
            }
            g.open.go(0.0);
            g.lift = None;
        }
        let after = self.grid_origin();
        if let Some(g) = &mut self.grid {
            g.shift[0].value += (before.0 - after.0) as f64;
            g.shift[1].value += (before.1 - after.1) as f64;
            for s in &mut g.shift {
                s.go(0.0);
            }
        }
        self.detour = None;
        // From a search it opens at the place that was found.
        let typed = self.grid.as_ref().map_or(String::new(), |g| g.field.text().trim().to_string());
        let at = if typed.is_empty() { None } else { self.marks.remove(id) };
        if !typed.is_empty() {
            self.leaves_for(id);
            self.sought = typed;
        }
        self.show(id.into());
        let i = self.here() as f64;
        self.flow.put(i);
        if let Some(at) = at {
            self.land(at);
        }
        self.grid_page();
    }
    /// Where the corner of the table is in the window, and the zoom.
    fn grid_origin(&self) -> (f32, f32, f32) {
        let Some(g) = &self.grid else { return (0.0, 0.0, 1.0) };
        let k = self.table().w / self.w;
        let u = k.powf(g.open.value as f32 - 1.0);
        let scroll = g.scroll.value as f32;
        let (ax, ay) = g.places.get(&g.anchor).map_or((0.0, 0.0), |p| (p.x.value as f32, p.y.value as f32 - scroll));
        // The point that stays where it is while zooming.
        let (fx, fy) = (ax / (1.0 - k), ay / (1.0 - k));
        (fx * (1.0 - u) + g.shift[0].value as f32, fy * (1.0 - u) + g.shift[1].value as f32, u)
    }
    /// The chosen notes, or else the marked one.
    fn grid_picked(&self) -> Vec<Id> {
        let Some(g) = &self.grid else { return vec![] };
        if g.chosen.is_empty() {
            g.order.get(g.at).cloned().into_iter().collect()
        } else {
            g.order.iter().filter(|o| g.chosen.contains(o)).cloned().collect()
        }
    }
    /// The row has changed, so the current note may be at another place in it.
    pub(crate) fn grid_moved(&mut self) {
        let i = self.here() as f64;
        self.flow.put(i);
        self.detour = None;
        self.grid_fill();
        self.grid_follow(false);
    }
    fn grid_throw(&mut self) {
        let all = self.grid_picked();
        let (mut n, mut kept) = (0, 0);
        for id in &all {
            if self.keep.note(id).is_some_and(|n| n.locked) {
                kept += 1;
                continue;
            }
            match self.keep.throw(id, self.now) {
                Ok(()) => n += 1,
                Err(e) => {
                    self.say(format!("It could not be thrown away: {e}"));
                    break;
                }
            }
        }
        if self.keep.notes().is_empty() {
            let r = self.make_new().map(|_| ());
            self.failed(r, "The note could not be made");
        }
        if self.index(&self.current).is_none() {
            if let Some(n) = self.keep.notes().first() {
                self.current = n.id.clone();
            }
            let id = self.current.clone();
            if let Some(g) = &mut self.grid {
                g.anchor = id;
            }
        }
        if self.beside.as_ref().is_some_and(|b| self.index(&b.id).is_none()) {
            self.beside = None;
        }
        if let Some(g) = &mut self.grid {
            g.chosen.clear();
        }
        self.grid_moved();
        let back = keys::written(Do::BringBack);
        let what = match (n, kept) {
            (0, 0) => return,
            (0, _) => "Locked notes stay".into(),
            (1, 0) => format!("Thrown away. {back} brings it back"),
            (n, 0) => format!("{n} notes thrown away. {back} brings them back one by one"),
            (n, _) => format!("{n} thrown away. Locked notes stay"),
        };
        if n > 0 {
            self.say_do(what, Do::BringBack);
        } else {
            self.say(what);
        }
    }

    pub(crate) fn grid_still(&self) -> bool {
        self.grid.as_ref().is_none_or(|g| {
            g.open.still()
                && g.open.value == 1.0
                && g.untried.is_empty()
                && g.scroll.still()
                && g.shift.iter().all(Spring::still)
                && g.lift.as_ref().is_none_or(|l| l.up.still())
                && g.places.values().all(|p| p.x.still() && p.y.still() && p.seen.still())
        })
    }
    pub(crate) fn grid_tick(&mut self, dt: f64) {
        self.grid_try();
        let Some(g) = &mut self.grid else { return };
        let held = g.pinch.is_some();
        if !held {
            g.open.tick(dt);
        }
        g.scroll.tick(dt);
        for s in &mut g.shift {
            s.tick(dt);
        }
        if let Some(l) = &mut g.lift {
            l.up.tick(dt);
        }
        for p in g.places.values_mut() {
            p.x.tick(dt);
            p.y.tick(dt);
            p.seen.tick(dt);
        }
        g.places.retain(|_, p| p.seen.goal > 0.0 || !p.seen.still());
        if g.open.still() && !held {
            if g.open.value == 0.0 {
                self.grid = None;
            } else {
                g.cards.clear();
                g.page = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_table_fills_the_window() {
        for (w, h) in [(360.0, 280.0), (760.0, 580.0), (1280.0, 800.0), (1920.0, 1080.0)] {
            let t = Table::of(w, h);
            assert!(t.left >= 16.0 && t.place(t.n - 1).0 as f32 + t.w <= w - 16.0 + 0.5);
            assert!((t.h / t.w - h / w).abs() < 0.01);
        }
    }
}
