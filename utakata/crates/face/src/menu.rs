//! What is only for the pointer: the context menu, the buttons in the head, the hints that can
//! be clicked, and the scroll bar.
use crate::{
    app::{App, HEAD, Hot},
    keys::{ACTIONS, Do, Key, written},
    look::Tone,
    page::Page,
    paint::Rect,
    pen::Pen,
    pour::Pour,
    water,
    words::{Face, Hand},
};
use smithay_client_toolkit::seat::keyboard::Keysym;
use utakata_ink::Act;

struct Item {
    hot: Hot,
    name: String,
    keys: String,
    can: bool,
}
/// `at`: the marked line, by pointer or key.
pub(crate) struct Menu {
    items: Vec<Item>,
    corner: (f32, f32),
    pub at: Option<usize>,
    pub open: Pour,
}

/// Icons, drawn as strokes.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Glyph {
    Undo,
    Redo,
    Plus,
    All,
    More,
    Up,
    Down,
    Cross,
}

const ROW: f32 = 28.0;
/// How wide the five buttons in the corner are.
pub(crate) const BUTTONS: f32 = 26.0 * 5.0 - 6.0;
type Hots = Vec<(Rect, Hot, bool)>;

fn named(d: Do) -> Item {
    Item {
        hot: Hot::Do(d),
        name: ACTIONS.iter().find(|a| a.act == d).map_or("Everything it can do", |a| a.name).into(),
        keys: written(d),
        can: true,
    }
}

impl App {
    pub(crate) fn hands_goal(&self) -> f64 {
        if self.pointer.is_some() { 1.0 } else { 0.0 }
    }
    /// Whether the note can undo, and redo.
    fn can(&mut self, id: &str) -> (bool, bool) {
        let t = self.page().text().len();
        let stamp = self.typed_at();
        if let Some(w) = self.ways.as_ref().filter(|w| w.0 == id && w.1 == stamp && w.2 == t) {
            return (w.3, w.4);
        }
        let all = self.page().ink.steps();
        let now = all.iter().position(|s| s.now).unwrap_or(0);
        let can = (now > 0, all.iter().enumerate().any(|(i, s)| i > 0 && s.up == now));
        self.ways = Some((id.into(), stamp, t, can.0, can.1));
        can
    }

    // --- The menu ---------------------------------------------------------------

    /// The right button: opens the menu for what is there.
    pub fn menu_at(&mut self, x: f32, y: f32) {
        (self.held, self.drag) = (None, None);
        (self.pointer, self.unseen) = (Some((x, y)), false);
        if self.menu.as_ref().is_some_and(|m| m.open.goal == 1.0) {
            return self.menu_leave();
        }
        let Some((hot, right)) = self.hot(x, y) else { return };
        self.offers = None;
        let key = |name: &str, keys: &str, sym, mods| Item {
            hot: Hot::Key(sym, mods),
            name: name.into(),
            keys: keys.into(),
            can: true,
        };
        let items = match hot {
            Hot::Card(i) => {
                self.grid_mark(i);
                vec![
                    key("Open", "Enter", Keysym::Return, ""),
                    key("Copy", "Ctrl C", Keysym::c, "c"),
                    key("Lock or unlock", "Ctrl L", Keysym::l, "c"),
                    key("Put first", "Alt Shift Home", Keysym::Home, "as"),
                    key("Throw away", "Ctrl W", Keysym::w, "c"),
                ]
            }
            Hot::Field | Hot::Finder(_) => {
                if let (Hot::Finder(second), Some(f)) = (&hot, &mut self.find) {
                    f.second = f.both && y > *second;
                }
                let Some(f) = self.field() else { return };
                let at = f.at(x);
                if !f.ink.leading().range().contains(&at) {
                    f.act(Act::Put { at, select: false });
                }
                let some = !f.picked().is_empty();
                [Do::Cut, Do::Copy, Do::Paste, Do::Whole]
                    .into_iter()
                    .map(|d| Item { can: some || matches!(d, Do::Paste | Do::Whole), ..named(d) })
                    .collect()
            }
            Hot::Note | Hot::Link(_) | Hot::Answer(_) | Hot::Box(_) | Hot::Grip(_) | Hot::Clock(_)
                if self.slide.is_none() =>
            {
                if self.two() && right != self.right {
                    self.right = right;
                    self.count = None;
                }
                self.find_leave();
                // A press on the selection keeps it.
                if let Some(at) = self.byte_under(x, y)
                    && !self.page().ink.carets().iter().any(|c| c.range().contains(&at))
                {
                    self.act(Act::Put { at, select: false });
                }
                self.note_items(Some(hot))
            }
            _ => return,
        };
        self.menu_open(items, (x, y));
    }
    fn note_items(&mut self, hot: Option<Hot>) -> Vec<Item> {
        let mut all = vec![];
        let set = if let Some(Hot::Answer(i)) = hot { Some(i) } else { None };
        match hot {
            Some(h @ Hot::Link(_)) => {
                all.push(Item { hot: h, name: "Open the link".into(), keys: "Ctrl click".into(), can: true })
            }
            Some(h @ Hot::Answer(_)) => {
                all.push(Item { hot: h, name: "Copy the answer".into(), keys: written(Do::CopyAnswer), can: true })
            }
            _ => {}
        }
        let id = self.front();
        let (back, on) = self.can(&id);
        let free = !self.keep.note(&id).is_some_and(|n| n.locked);
        if let Some(i) = set {
            all.push(Item { hot: Hot::Aim(i), name: "Set the answer".into(), keys: written(Do::Aim), can: free });
        }
        for d in
            [Do::Undo, Do::Redo, Do::Cut, Do::Copy, Do::Paste, Do::Whole, Do::Find, Do::Lock, Do::Throw, Do::Palette]
        {
            let can = match d {
                Do::Undo => back && free,
                Do::Redo => on && free,
                Do::Cut | Do::Paste | Do::Throw => free,
                _ => true,
            };
            all.push(Item { can, ..named(d) });
        }
        all
    }
    fn menu_open(&mut self, items: Vec<Item>, corner: (f32, f32)) {
        // Opened by a key it hangs under the caret, by the pointer it begins there.
        let home = Rect::new(corner.0 - 4.0, corner.1 - 4.0, 8.0, 8.0);
        let mut open = Pour::new(Some(home), water::SNAP);
        open.go(1.0);
        self.menu = Some(Menu { items, corner, at: None, open });
        self.fit();
    }
    pub(crate) fn menu_leave(&mut self) {
        if let Some(m) = &mut self.menu {
            m.open.go(0.0);
        }
    }
    pub(crate) fn menu_take(&mut self, i: usize) {
        let Some(m) = &mut self.menu else { return };
        m.open.go(0.0);
        let Some(hot) = m.items.get(i).filter(|i| i.can).map(|i| i.hot.clone()) else { return };
        self.fire(hot);
    }
    /// Handles a key. Returns whether it was for the menu. The Menu key opens it at the caret.
    pub(crate) fn menu_key(&mut self, k: &Key) -> bool {
        let asks = k.sym == Keysym::Menu || k.sym == Keysym::F10 && k.shift;
        let Some(m) = self.menu.as_mut().filter(|m| m.open.goal == 1.0) else {
            if !asks || self.grid.is_some() || self.slide.is_some() || self.field().is_some() {
                return false;
            }
            self.offers = None;
            let c = self.caret_place();
            let items = self.note_items(None);
            self.menu_open(items, (c.x, c.y + c.h));
            return true;
        };
        let n = m.items.len();
        let next = |from: usize, by: usize| (1..=n).map(|i| (from + i * by) % n).find(|i| m.items[*i].can);
        match k.sym {
            Keysym::Down => m.at = next(m.at.unwrap_or(n - 1), 1),
            Keysym::Up => m.at = next(m.at.unwrap_or(0), n - 1),
            Keysym::Return | Keysym::KP_Enter => match m.at {
                Some(i) => self.menu_take(i),
                None => self.menu_leave(),
            },
            Keysym::Escape => self.menu_leave(),
            _ if asks => self.menu_leave(),
            _ => {
                self.menu_leave();
                return false;
            }
        }
        true
    }
    /// The height the window needs for it.
    pub(crate) fn menu_high(&self) -> Option<f32> {
        self.menu.as_ref().filter(|m| m.open.goal == 1.0).map(|m| m.corner.1 + m.items.len() as f32 * ROW + 20.0)
    }
    pub(crate) fn menu_draw(&mut self, pen: &mut Pen) {
        let Some(mut m) = self.menu.take() else { return };
        let rows: Vec<_> = m
            .items
            .iter()
            .enumerate()
            .map(|(i, it)| {
                let tone = if !it.can { Tone::Faint } else { Tone::Text };
                (
                    self.words.label(&it.name, Hand::new(Face::Text, 400, tone), 13.0, Some(260.0)),
                    self.words.label(
                        &it.keys,
                        Hand::new(Face::Text, 500, if m.at == Some(i) && it.can { Tone::Mark } else { Tone::Faint }),
                        11.5,
                        None,
                    ),
                )
            })
            .collect();
        let w = rows.iter().map(|r| r.0.width() + r.1.width()).fold(0.0, f32::max) + 60.0;
        let h = rows.len() as f32 * ROW + 10.0;
        // It opens towards the side with room.
        let x = if m.corner.0 + w + 8.0 > self.w { (m.corner.0 - w).max(8.0) } else { m.corner.0 };
        let y = if m.corner.1 + h + 8.0 > self.h { (self.h - h - 8.0).max(4.0) } else { m.corner.1 + 2.0 };
        let r = Rect::new(x.round(), y.round(), w.round(), h);
        let r = m.open.to(r, false);
        let mut hots: Hots = vec![(self.whole(), Hot::Outside, false), (r, Hot::Nothing, false)];
        m.open.draw(pen, 10.0, self.look.light, |pen| {
            for (i, (name, keys)) in rows.iter().enumerate() {
                let q = Rect::new(r.x + 5.0, r.y + 5.0 + i as f32 * ROW, r.w - 10.0, ROW);
                if m.items[i].can {
                    if m.at == Some(i) {
                        pen.fill(q, 6.0, Tone::Picked, 1.0);
                    }
                    hots.push((q, Hot::Item(i), false));
                }
                pen.words(name, q.x + 10.0, q.y + (ROW - name.height) / 2.0, if m.items[i].can { 1.0 } else { 0.6 });
                pen.words(
                    keys,
                    q.x + q.w - 10.0 - keys.width(),
                    q.y + (ROW - keys.height) / 2.0,
                    if m.items[i].can { 1.0 } else { 0.5 },
                );
            }
        });
        if m.open.goal == 1.0 {
            self.hots.extend(hots);
        }
        self.menu = Some(m);
    }

    // --- Buttons -----------------------------------------------------------------

    /// An icon button. It is faint while it can do nothing.
    pub(crate) fn glyph(
        &mut self,
        pen: &mut Pen,
        r: Rect,
        g: Glyph,
        can: bool,
        (hot, right): (Hot, bool),
        hots: &mut Hots,
    ) {
        let over = can && self.over().is_some_and(|q| r.has(q.0, q.1));
        if over {
            pen.fill(r, 7.0, Tone::Hover, 1.0);
        }
        let (tone, a) = if over {
            (Tone::Mark, 1.0)
        } else if can {
            (Tone::Soft, 0.9)
        } else {
            (Tone::Faint, 0.4)
        };
        let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
        let mut line = |points: &[(f32, f32)]| {
            for p in points.windows(2) {
                pen.stroke((cx + p[0].0, cy + p[0].1), (cx + p[1].0, cy + p[1].1), 1.4, tone, a);
            }
        };
        match g {
            Glyph::Undo | Glyph::Redo => {
                let s = if g == Glyph::Undo { 1.0 } else { -1.0 };
                line(&[(-1.8 * s, -5.4), (-4.6 * s, -2.6), (-1.8 * s, 0.2)]);
                line(&[(-4.6 * s, -2.6), (1.4 * s, -2.6)]);
                line(&[(1.4 * s, 4.4), (-2.6 * s, 4.4)]);
                let c = Rect::new(cx + 1.4 * s - 4.2, cy + 0.9 - 4.2, 8.4, 8.4);
                if s > 0.0 {
                    pen.arc(c, 0.0, 0.5, 1.4, tone, a);
                } else {
                    pen.arc(c, 0.5, 1.0, 1.4, tone, a);
                }
            }
            Glyph::Plus => {
                line(&[(-4.8, 0.0), (4.8, 0.0)]);
                line(&[(0.0, -4.8), (0.0, 4.8)]);
            }
            Glyph::Cross => {
                line(&[(-3.8, -3.8), (3.8, 3.8)]);
                line(&[(3.8, -3.8), (-3.8, 3.8)]);
            }
            Glyph::Up => line(&[(-4.0, 2.0), (0.0, -2.0), (4.0, 2.0)]),
            Glyph::Down => line(&[(-4.0, -2.0), (0.0, 2.0), (4.0, -2.0)]),
            Glyph::All => {
                for (x, y) in [(-5.0, -5.0), (0.8, -5.0), (-5.0, 0.8), (0.8, 0.8)] {
                    pen.float(Rect::new(cx + x, cy + y, 4.2, 4.2), 1.3, tone, a);
                }
            }
            Glyph::More => {
                for x in [-5.6, -1.2, 3.2] {
                    pen.float(Rect::new(cx + x, cy - 1.2, 2.4, 2.4), 1.2, tone, a);
                }
            }
        }
        if can {
            hots.push((r, hot, right));
        }
    }
    /// The buttons in a note's head, ending at `end`. Returns where they begin.
    pub(crate) fn head_buttons(&mut self, pen: &mut Pen, id: &str, right: bool, end: f32, alpha: f32) -> f32 {
        let (back, on) = self.can(id);
        let free = !self.keep.note(id).is_some_and(|n| n.locked);
        let all = [
            (Glyph::Undo, Do::Undo, back && free),
            (Glyph::Redo, Do::Redo, on && free),
            (Glyph::Plus, Do::New, true),
            (Glyph::All, Do::All, true),
            (Glyph::More, Do::Palette, true),
        ];
        let from = end - BUTTONS;
        let mut hots = vec![];
        pen.inside(0.0, 0.0, None, alpha, |pen| {
            for (i, (g, d, can)) in all.into_iter().enumerate() {
                self.glyph(
                    pen,
                    Rect::new(from + 26.0 * i as f32, 10.0, 26.0, 26.0),
                    g,
                    can,
                    (Hot::Do(d), right),
                    &mut hots,
                );
            }
        });
        self.hots.extend(hots);
        from
    }

    /// Hints that can be clicked, each with its key beside it, from x on and centred on y.
    pub(crate) fn strip(
        &mut self,
        pen: &mut Pen,
        (mut x, y): (f32, f32),
        end: f32,
        some: &[(&str, &str, Hot)],
        hots: &mut Hots,
    ) {
        for (name, keys, hot) in some {
            let l = self.words.label(name, Hand::new(Face::Text, 500, Tone::Soft), 12.0, None);
            let k = self.words.label(keys, Hand::new(Face::Text, 400, Tone::Faint), 11.5, None);
            let r = Rect::new(x, y - 13.0, l.width() + k.width() + 26.0, 26.0);
            if r.x + r.w > end {
                return;
            }
            if self.over().is_some_and(|q| r.has(q.0, q.1)) {
                pen.fill(r, 7.0, Tone::Hover, 1.0);
            }
            pen.words(&l, x + 10.0, y - l.height / 2.0, 1.0);
            pen.words(&k, x + 16.0 + l.width(), y - k.height / 2.0, 1.0);
            hots.push((r, hot.clone(), self.right));
            x += r.w + 2.0;
        }
    }
    pub(crate) fn strip_width(&mut self, some: &[(&str, &str, Hot)]) -> f32 {
        some.iter()
            .map(|(name, keys, _)| {
                self.words.label(name, Hand::new(Face::Text, 500, Tone::Soft), 12.0, None).width()
                    + self.words.label(keys, Hand::new(Face::Text, 400, Tone::Faint), 11.5, None).width()
                    + 28.0
            })
            .sum()
    }

    /// The scroll bar of a long note, thin at its right edge while the pointer is in the window.
    pub(crate) fn bar_draw(&mut self, pen: &mut Pen, p: &Page, view: Rect, right: bool) {
        let seen = self.hands.value as f32;
        let Some((from, way, long)) = self.bar_place(p).filter(|_| seen > 0.0) else { return };
        let y = from + way * (p.top.value / p.end()).clamp(0.0, 1.0) as f32;
        let track = Rect::new(view.x + view.w - 14.0, HEAD, 14.0, view.h);
        let on = self.bar.is_some_and(|b| b.1 == right)
            || self.bar.is_none() && self.drag.is_none() && self.over().is_some_and(|q| track.has(q.0, q.1));
        let w = if on { 6.0 } else { 3.0 };
        pen.float(
            Rect::new(view.x + view.w - 4.0 - w, y, w, long),
            w / 2.0,
            if on { Tone::Mark } else { Tone::Faint },
            seen * if on { 0.8 } else { 0.5 },
        );
        self.hots.push((track, Hot::Bar, right));
    }
}
