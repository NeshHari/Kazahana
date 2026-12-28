//! The pointer, the wheel and the touchpad: what they click, drag and scroll.
use crate::{
    app::{App, FOOT, GAP, HEAD, Hot},
    keys::{Do, Key},
    page::Page,
    water::{self, Hand as Finger},
};
use std::ops::Range;
use utakata_ink::Act;

/// The second click of a double click comes sooner than this, in seconds.
const SECOND: f64 = 0.25;

/// The shape of the pointer: over text, over what can be clicked, over a number that can be dragged, and elsewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Text,
    Hand,
    Sideways,
    Plain,
}
/// A selection being dragged. `field`: in a text field over the note, not in the note.
pub(crate) struct Drag {
    from: usize,
    unit: u8,
    first: Range<usize>,
    field: bool,
}
/// Two fingers on the touchpad. Whether they go sideways is known after a few pixels.
#[derive(Default)]
pub(crate) struct Swipe {
    x: f64,
    y: f64,
    pub sideways: Option<bool>,
    hand: Finger,
    start: f64,
}

impl App {
    fn note_place(&self, x: f32, y: f32) -> (f32, f32) {
        let (x0, _) = self.column(self.right);
        ((x - x0) / self.taste.size, (y - HEAD) / self.taste.size)
    }
    pub(crate) fn hot(&self, x: f32, y: f32) -> Option<(Hot, bool)> {
        self.hots.iter().rev().find(|h| h.0.has(x, y)).map(|h| (h.1.clone(), h.2))
    }
    pub(crate) fn byte_under(&mut self, x: f32, y: f32) -> Option<usize> {
        let (px, py) = self.note_place(x, y);
        let id = self.front();
        self.open(&id);
        let p = self.pages.get_mut(&id)?;
        Some(p.under(&mut self.words, px, p.top.value + py as f64))
    }

    /// Moves the pointer, and returns its shape there.
    pub fn point(&mut self, x: f32, y: f32) -> Shape {
        (self.pointer, self.unseen) = (Some((x, y)), false);
        if self.grid_point(x, y) || self.lift_point(x, y) {
            return Shape::Hand;
        }
        if let Some((grip, right)) = self.bar {
            self.bar_to(y - grip, right);
            return Shape::Plain;
        }
        // Dragging on a link selects its text instead of following it.
        if let Some(((Hot::Link(_), _), (a, b))) = self.held
            && (x - a).hypot(y - b) > 4.0
        {
            self.held = None;
            self.writes(a, b, false, false);
        }
        if self.sliding {
            let bar = self.hots.iter().rev().find_map(|h| if let Hot::Past(b, s) = h.1 { Some((b, s)) } else { None });
            if let Some((now, step)) = bar {
                self.past_to(((now - x) / step).round().max(0.0) as usize);
            }
            return Shape::Hand;
        }
        if let Some(d) = self.drag.as_ref().filter(|d| d.field) {
            let unit = d.unit;
            if unit == 1
                && let Some(f) = self.field()
            {
                let at = f.at(x);
                f.act(Act::Put { at, select: true });
            }
            return Shape::Text;
        }
        if let Some(shape) = self.hold_drag(x, y) {
            return shape;
        }
        if self.drag.is_some() {
            let Some(at) = self.byte_under(x, y) else { return Shape::Text };
            let Some(d) = &self.drag else { return Shape::Text };
            let (from, first, unit) = (d.from, d.first.clone(), d.unit);
            if unit == 1 {
                if at != from || self.page().lead() != at {
                    self.act(Act::Put { at, select: true });
                }
            } else {
                // Selecting whole words or lines: the first one stays selected.
                let back = at < first.start;
                self.act(Act::Put { at: if back { first.end } else { first.start }, select: false });
                self.act(Act::Put { at: if back { at } else { at.max(first.end) }, select: true });
            }
            return Shape::Text;
        }
        self.peek_over(x, y);
        let hot = self.hot(x, y);
        if self.hold_over(x, y, hot.as_ref()) {
            return Shape::Sideways;
        }
        match hot {
            None | Some((Hot::Nothing | Hot::Outside | Hot::Bar, _)) => Shape::Plain,
            Some((Hot::Note | Hot::Finder(_) | Hot::Field, _)) => Shape::Text,
            Some((Hot::Link(_), right)) if !self.opens(x, y, right) => Shape::Text,
            Some((Hot::Item(i), _)) => {
                if let Some(m) = &mut self.menu {
                    m.at = Some(i);
                }
                Shape::Hand
            }
            _ => Shape::Hand,
        }
    }
    /// Where the pointer lies on something, as far as one sees it: desktops hide it while one types.
    pub(crate) fn over(&self) -> Option<(f32, f32)> {
        self.pointer.filter(|_| !self.unseen)
    }
    /// A key was pressed: nothing looks pointed at until the pointer moves again.
    pub fn typing(&mut self) {
        if self.pointer.is_none()
            || self.unseen
            || self.held.is_some()
            || self.drag.is_some()
            || self.live.hold.is_some()
        {
            return;
        }
        self.unseen = true;
        self.hold_over(0.0, 0.0, None);
    }
    pub fn left(&mut self) {
        self.pointer = None;
        self.peek_leave();
        self.hold_over(0.0, 0.0, None);
    }
    /// Whether a click on a link there opens it. In the line with the caret it is only text.
    fn opens(&mut self, x: f32, y: f32, right: bool) -> bool {
        if self.peeks(x, y) || self.two() && right != self.right {
            return true;
        }
        let Some(at) = self.byte_under(x, y) else { return false };
        let p = self.page();
        !p.used(p.line_of(at))
    }

    pub fn press(&mut self, x: f32, y: f32, shift: bool, alt: bool, ctrl: bool) {
        let near = self.t - self.clicks.0 < 0.4 && (x - self.clicks.2).abs() < 5.0 && (y - self.clicks.3).abs() < 5.0;
        self.clicks = (self.t, if near { self.clicks.1 % 3 + 1 } else { 1 }, x, y);
        self.held = None;
        // The second click opens the answer: that the first one has copied it is not said any more.
        if near {
            self.copied = None;
        }
        self.hold_end();
        // A click beside an open menu only closes it.
        if self.menu.as_ref().is_some_and(|m| m.open.goal == 1.0) && !matches!(self.hot(x, y), Some((Hot::Item(_), _)))
        {
            return self.menu_leave();
        }
        let Some((hot, right)) = self.hot(x, y) else { return };
        // Earlier versions cannot be changed.
        if self.slide.is_some()
            && matches!(hot, Hot::Answer(_) | Hot::Box(_) | Hot::Grip(_) | Hot::Clock(_) | Hot::Link(_))
        {
            return;
        }
        if !matches!(hot, Hot::Offer(_)) {
            self.offers = None;
        }
        if self.two()
            && right != self.right
            && matches!(hot, Hot::Note | Hot::Answer(_) | Hot::Box(_) | Hot::Grip(_) | Hot::Clock(_) | Hot::Link(_))
        {
            self.right = right;
            self.count = None;
            self.find_leave();
        }
        match hot {
            Hot::Card(i) => self.grid_press(i, x, y, ctrl, shift),
            Hot::Finder(second) => {
                if let Some(f) = &mut self.find {
                    f.second = f.both && y > second;
                }
                self.field_press(x, shift);
            }
            Hot::Field => self.field_press(x, shift),
            Hot::Past(now, step) => {
                self.sliding = true;
                self.past_to(((now - x) / step).round().max(0.0) as usize);
            }
            Hot::Bar => self.bar_press(y, right),
            Hot::Outside => {
                if let Some(p) = &mut self.palette {
                    p.open.go(0.0);
                }
                self.choose_leave();
                self.aim_leave();
            }
            Hot::Nothing => {}
            Hot::Note => {
                self.find_leave();
                if shift || alt || !self.hold_press(x, y) {
                    self.writes(x, y, shift, alt);
                }
            }
            Hot::Link(_) if !ctrl && (shift || alt || !self.opens(x, y, right)) => {
                self.find_leave();
                self.writes(x, y, shift, alt);
            }
            // The rest acts on release.
            _ => self.held = Some(((hot, right), (x, y))),
        }
    }
    /// A press in the note: moves the caret there, or selects a word or a line. Dragging selects more.
    pub(crate) fn writes(&mut self, x: f32, y: f32, shift: bool, alt: bool) {
        let Some(at) = self.byte_under(x, y) else { return };
        match self.clicks.1 {
            _ if alt => self.act(Act::AddCaret(at)),
            1 => self.act(Act::Put { at, select: shift }),
            2 => self.act(Act::Word(at)),
            _ => self.act(Act::Line(at)),
        }
        let first = self.page().ink.leading().range();
        self.drag = Some(Drag { from: at, unit: self.clicks.1, first, field: false });
    }
    /// The same in a text field over the note.
    fn field_press(&mut self, x: f32, shift: bool) {
        let unit = self.clicks.1;
        let Some(f) = self.field() else { return };
        let at = f.at(x);
        f.act(match unit {
            1 => Act::Put { at, select: shift },
            2 => Act::Word(at),
            _ => Act::All,
        });
        let first = f.ink.leading().range();
        self.drag = Some(Drag { from: at, unit, first, field: true });
    }
    /// Does what was clicked. The second click of a double click does not undo the first.
    pub(crate) fn fire(&mut self, hot: Hot) {
        let again = self.clicks.1 > 1;
        match hot {
            Hot::Box(_) | Hot::Clock(_) if again => {}
            Hot::Answer(line) if again => self.aim(line),
            Hot::Aim(line) => self.aim(line),
            Hot::Way(i) => self.aim_take(i),
            Hot::Answer(line) => {
                self.copy_answer(line);
                // Copied at once, but said only when no second click opens it instead.
                if let Some(c) = &mut self.copied {
                    *c = (line, self.t + SECOND + 1.1, Some(self.t + SECOND));
                }
                self.learned("answer");
            }
            Hot::Box(line) => {
                self.tick_box(line);
                self.learned("box");
            }
            // Only pressed, it is a place in the text like any other.
            Hot::Grip(line) => {
                let p = self.page();
                let at = p.at(line).start + p.shown(line, false).real(0);
                self.act(Act::Put { at, select: false });
            }
            Hot::Clock(line) => self.clock_in(line),
            Hot::Link(to) => self.follow_link(to),
            Hot::Go(id) => self.go_to(&id),
            Hot::Pick(i) => {
                let pick = self.palette.as_ref().and_then(|p| p.list.get(i)).map(|e| e.pick.clone());
                if let Some(p) = pick {
                    self.palette_take(p);
                }
            }
            Hot::Offer(i) => self.offer_take(i),
            Hot::Setting(_) | Hot::Step(..) | Hot::Choice(_) | Hot::Back => self.choose_press(&hot),
            Hot::Do(Do::BringBack) if self.grid.is_some() => {
                self.bring_back();
                self.grid_moved();
            }
            Hot::Do(d) => self.act_on(d),
            Hot::Key(sym, mods) => self.key(&Key {
                sym,
                ctrl: mods.contains('c'),
                alt: mods.contains('a'),
                shift: mods.contains('s'),
                ..Key::default()
            }),
            Hot::Item(i) => self.menu_take(i),
            Hot::Could => self.write_could(),
            Hot::Swap(all) => self.replace(all),
            Hot::Seek(words) => self.grid_words(&words),
            Hot::Card(_)
            | Hot::Finder(_)
            | Hot::Field
            | Hot::Past(..)
            | Hot::Bar
            | Hot::Outside
            | Hot::Nothing
            | Hot::Note => {}
        }
    }
    /// The button is released. What was pressed acts if the pointer is still on it.
    pub fn release(&mut self) {
        (self.drag, self.bar) = (None, None);
        self.lift_drop();
        self.sliding = false;
        self.hold_release();
        self.grid_release();
        let Some((hot, (x, y))) = self.held.take() else { return };
        let (x, y) = self.pointer.unwrap_or((x, y));
        if self.hot(x, y).as_ref() == Some(&hot) {
            self.pressed = self.hots.iter().rev().find(|h| h.0.has(x, y)).map(|h| h.0);
            self.fire(hot.0);
            self.pressed = None;
        }
    }
    /// Ticks a box. The caret stays where it is, as long as it is in view and its line does not move.
    fn tick_box(&mut self, line: usize) {
        let sink = self.taste.sink;
        let p = self.page();
        let (c, y) = (p.ink.leading(), p.y_of(p.line_of(p.lead())));
        let (from, back, len) = (c.from, c.at, p.text().len());
        let seen = !sink && p.ink.carets().len() == 1 && y >= p.top.value && y + 24.0 < p.top.value + p.view as f64;
        let at = p.at(line).end;
        self.act(Act::Put { at, select: false });
        self.act(Act::Tick);
        let ticked = self.page().ticked;
        if !seen || self.page().text().len() != len {
            return;
        }
        self.act(Act::Put { at: from, select: false });
        if back != from {
            self.act(Act::Put { at: back, select: true });
        }
        self.page().ticked = ticked;
    }

    // --- Scrolling: past the edge, and the scroll bar --------------------------

    /// How fast the note scrolls while a selection is dragged past the edge, in pixels a second.
    fn pace(&self) -> f64 {
        let Some((_, y)) = self.pointer.filter(|_| self.lift.is_some() || self.drag.as_ref().is_some_and(|d| !d.field))
        else {
            return 0.0;
        };
        let over = if y < HEAD { y - HEAD } else { (y - (self.h - FOOT)).max(0.0) };
        (over as f64 * 12.0).clamp(-1600.0, 1600.0)
    }
    pub(crate) fn pulls(&self) -> bool {
        let pace = self.pace();
        pace != 0.0
            && self
                .pages
                .get(&self.front())
                .is_some_and(|p| if pace < 0.0 { p.top.value > 0.0 } else { p.top.value < p.end() })
    }
    pub(crate) fn pull(&mut self, dt: f64) {
        if !self.pulls() {
            return;
        }
        let (by, id) = (self.pace() * dt / self.taste.size as f64, self.front());
        let Some(p) = self.pages.get_mut(&id) else { return };
        let to = (p.top.value + by).clamp(0.0, p.end());
        p.top.put(to);
        if let Some((x, y)) = self.pointer {
            self.point(x, y);
        }
        // It scrolls at this pace, not to where the caret would have it.
        if let Some(p) = self.pages.get_mut(&id) {
            p.top.put(to);
        }
    }
    /// The scroll bar of a note longer than its window: where its track begins, the length of the track, and that of the bar.
    pub(crate) fn bar_place(&self, p: &Page) -> Option<(f32, f32, f32)> {
        let (track, end) = (self.h - HEAD - FOOT - 8.0, p.end());
        if end <= 0.0 {
            return None;
        }
        let long = (track as f64 * p.view as f64 / (end + p.view as f64)).max(30.0) as f32;
        Some((HEAD + 4.0, track - long, long))
    }
    fn side(&mut self, right: bool) -> &mut Page {
        let id = match &self.beside {
            Some(b) if right => b.id.clone(),
            _ => self.current.clone(),
        };
        self.page_of(id)
    }
    fn bar_press(&mut self, y: f32, right: bool) {
        let (top, end) = {
            let p = self.side(right);
            (p.top.value, p.end())
        };
        let id = match &self.beside {
            Some(b) if right => b.id.clone(),
            _ => self.current.clone(),
        };
        let place = match (&self.slide, self.pages.get(&id)) {
            (Some(s), _) => self.bar_place(&s.page),
            (None, Some(p)) => self.bar_place(p),
            _ => None,
        };
        let Some((from, way, long)) = place else { return };
        let at = from + way * (top / end) as f32;
        // A press beside the bar brings it to the pointer.
        let grip = if y >= at && y <= at + long { y - at } else { long / 2.0 };
        self.bar = Some((grip, right));
        self.bar_to(y - grip, right);
    }
    fn bar_to(&mut self, y: f32, right: bool) {
        let track = self.h - HEAD - FOOT - 8.0;
        let p = self.side(right);
        let (end, view) = (p.end(), p.view as f64);
        let long = (track as f64 * view / (end + view)).max(30.0) as f32;
        let to = ((y - HEAD - 4.0) / (track - long).max(1.0)).clamp(0.0, 1.0) as f64 * end;
        p.top.put(to);
    }

    /// The page under the pointer, which scrolls even if it does not have the keys.
    fn under_hand(&mut self) -> &mut Page {
        let right = if self.two() { self.pointer.map_or(self.right, |p| p.0 > self.w / 2.0) } else { false };
        let id = match &self.beside {
            Some(b) if right => b.id.clone(),
            _ => self.current.clone(),
        };
        self.page_of(id)
    }
    /// The wheel: in steps, with a spring.
    pub fn wheel(&mut self, dx: f64, dy: f64) {
        self.peek_leave();
        self.offers = None;
        self.menu_leave();
        if let Some((r, view, whole)) = self.over_roll() {
            return r.wheel(dy, view, whole);
        }
        if self.grid.is_some() {
            return self.grid_wheel(dy, false);
        }
        if dx.abs() > dy.abs() {
            if let Some(at) = self.slide.as_ref().map(|s| s.at) {
                return self.past_to(if dx < 0.0 { at + 1 } else { at.saturating_sub(1) });
            }
            return self.step(if dx > 0.0 { 1 } else { -1 });
        }
        let z = self.taste.size as f64;
        let p = self.under_hand();
        let to = (p.top.goal + dy / z).clamp(0.0, p.end());
        p.top.feel = water::SNAP;
        p.top.go(to);
    }
    /// Two fingers on the touchpad: what is under them moves with them.
    pub fn fingers(&mut self, dx: f64, dy: f64) {
        self.peek_leave();
        self.offers = None;
        let (flow, t, wide) = (self.flow.value, self.t, (self.pane(false).1 + GAP) as f64);
        let only_down = self.grid.is_some() || self.palette.is_some() || self.choose.is_some() || self.slide.is_some();
        let s = self.swipe.get_or_insert_with(|| Swipe { start: flow, ..Swipe::default() });
        s.x += dx;
        s.y += dy;
        if s.sideways.is_none() && s.x.hypot(s.y) > 7.0 {
            s.sideways = Some(!only_down && s.x.abs() > s.y.abs() * 1.2);
            s.hand = Finger::default();
            if s.sideways == Some(true) {
                s.x = 0.0;
            }
        }
        match s.sideways {
            Some(true) => {
                s.hand.touched(s.x, t);
                let (x, start) = (s.x, s.start);
                let last = self.keep.notes().len() as f64 - 1.0;
                let low = if self.new_waits() { -1.0 } else { 0.0 };
                self.flow.put(water::between(start + x / wide, low, last, 0.22));
            }
            Some(false) => {
                s.hand.touched(s.y, t);
                if let Some((r, view, whole)) = self.over_roll() {
                    return r.fingers(dy, view, whole, t);
                }
                if self.grid.is_some() {
                    return self.grid_wheel(dy, true);
                }
                let z = self.taste.size as f64;
                let p = self.under_hand();
                let to = water::between(p.top.value + dy / z, 0.0, p.end(), 90.0);
                p.top.put(to);
            }
            None => {}
        }
    }
    /// The list over the notes: the palette's or the settings'.
    fn over_roll(&mut self) -> Option<(&mut crate::roll::Roll, f32, f32)> {
        if self.palette.is_some() { self.palette_roll() } else { self.choose_roll() }
    }
    /// Whether going past the newest note would make a new one.
    pub(crate) fn new_waits(&self) -> bool {
        self.keep.notes().first().is_some_and(|n| !self.bare(&n.id))
    }
    pub fn fingers_up(&mut self) {
        let Some(s) = self.swipe.take() else { return };
        let speed = s.hand.speed(self.t);
        match s.sideways {
            Some(true) => {
                let wide = (self.pane(false).1 + GAP) as f64;
                let end = self.flow.value + water::glide(speed) / wide;
                // One note at a time, however hard the swipe.
                let from = s.start.round();
                let mut to = end.round().clamp(from - 1.0, from + 1.0).min(self.keep.notes().len() as f64 - 1.0);
                if !self.new_waits() {
                    to = to.max(0.0);
                }
                self.right = false;
                self.flow.feel = water::FLOW;
                self.flow.velocity = speed / wide;
                if to < 0.0 {
                    self.make("");
                    return;
                }
                self.flow.go(to);
                if let Some(id) = self.keep.notes().get(to as usize).map(|n| n.id.clone()) {
                    self.show(id);
                    let i = self.here() as f64;
                    self.flow.go(i);
                }
            }
            Some(false) => {
                let t = self.t;
                if let Some((r, view, whole)) = self.over_roll() {
                    return r.let_go(view, whole, t);
                }
                if self.grid.is_some() {
                    return self.grid_thrown(speed);
                }
                let z = self.taste.size as f64;
                let p = self.under_hand();
                let to = (p.top.value + water::glide(speed) / z).clamp(0.0, p.end());
                p.top.feel = (if speed.abs() > 100.0 { 0.9 } else { 0.3 }, 0.0);
                p.top.velocity = speed / z;
                p.top.go(to);
                if (p.top.value - to).abs() < 0.01 {
                    p.top.put(to);
                }
            }
            None => {}
        }
    }
}
