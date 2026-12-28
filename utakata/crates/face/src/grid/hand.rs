//! The keys, the pointer and the touchpad on the table of notes.
use super::Lift;
use crate::{
    app::{App, Hot},
    keys::{self, Do, Key},
    panel::Field,
    water::{self, Hand as Finger, Spring},
};
use smithay_client_toolkit::seat::keyboard::Keysym;
use utakata_keep::Id;

impl App {
    pub(crate) fn grid_key(&mut self, k: &Key) {
        let n = self.table().n as i64;
        let Some(g) = &mut self.grid else { return };
        let (at, len, empty) = (g.at as i64, g.order.len() as i64, g.field.text().is_empty());
        let to = match k.sym {
            Keysym::Left if !k.ctrl && !k.alt => Some(at - 1),
            Keysym::Right if !k.ctrl && !k.alt => Some(at + 1),
            Keysym::Up => Some(if at < n { at } else { at - n }),
            Keysym::Down => Some(if at + n < len { at + n } else { len - 1 }),
            Keysym::Home => Some(0),
            Keysym::End => Some(len - 1),
            Keysym::Prior => Some((at - 3 * n).max(at % n)),
            Keysym::Next => Some((at + 3 * n).min(len - 1)),
            Keysym::Tab => Some((at + 1) % len.max(1)),
            Keysym::ISO_Left_Tab => Some((at + len - 1) % len.max(1)),
            _ => None,
        };
        if let Some(to) = to {
            if len == 0 {
                return;
            }
            let to = to.clamp(0, len - 1) as usize;
            // With Shift all cards on the way are chosen as well.
            if k.shift && !matches!(k.sym, Keysym::ISO_Left_Tab) {
                for i in (at as usize).min(to)..=(at as usize).max(to) {
                    let id = g.order[i].clone();
                    if !g.chosen.contains(&id) {
                        g.chosen.push(id);
                    }
                }
            }
            g.at = to;
            return self.grid_follow(false);
        }
        match (k.sym, keys::action(k)) {
            (Keysym::Return | Keysym::KP_Enter, _) => {
                if let Some(id) = g.order.get(g.at).cloned() {
                    self.grid_into(&id);
                }
            }
            (Keysym::Escape, _) => {
                if !g.chosen.is_empty() {
                    g.chosen.clear();
                } else if !empty {
                    g.field = Field::new("");
                    self.grid_fill();
                    self.grid_follow(false);
                } else {
                    let id = self.current.clone();
                    self.grid_into(&id);
                }
            }
            (Keysym::Delete, _) if empty || !g.chosen.is_empty() => self.grid_throw(),
            (Keysym::question, _) if empty => self.palette(),
            (_, Some(Do::All)) => {
                let id = g.order.get(g.at).cloned().unwrap_or_else(|| self.current.clone());
                self.grid_into(&id);
            }
            (_, Some(Do::Search)) => g.field.act(utakata_ink::Act::All),
            (_, Some(Do::Throw)) => self.grid_throw(),
            (_, Some(Do::Whole)) if empty => {
                g.chosen = g.order.clone();
            }
            (_, Some(Do::Copy)) => {
                let all = self.grid_picked();
                let t: Vec<String> =
                    all.iter().filter_map(|i| self.keep.note(i)).map(|n| n.text.trim_end().to_string()).collect();
                let n = t.len();
                self.copy(t.join("\n\n"));
                self.say(if n == 1 { "The note is copied".into() } else { format!("{n} notes are copied") });
            }
            (_, Some(Do::Lock)) => {
                let all = self.grid_picked();
                let to = !all.iter().all(|i| self.keep.note(i).is_some_and(|n| n.locked));
                for i in all {
                    let r = self.keep.lock(&i, to);
                    self.failed(r, "It could not be locked or unlocked");
                }
            }
            (_, Some(Do::Front)) => {
                let all = self.grid_picked();
                for i in all.iter().rev() {
                    let r = self.keep.to_front(i);
                    self.failed(r, "It could not be moved");
                }
                self.grid_moved();
            }
            (_, Some(Do::PutSlot(s))) => {
                if let Some(i) = g.order.get(g.at).cloned() {
                    let r = self.keep.slot(&i, Some(s));
                    self.failed(r, "It could not be put into the slot");
                }
            }
            (_, Some(Do::NoSlot)) => {
                for i in self.grid_picked() {
                    let r = self.keep.slot(&i, None);
                    self.failed(r, "It could not be taken out of its slot");
                }
            }
            (_, Some(Do::BringBack)) => {
                self.bring_back();
                self.grid_moved();
            }
            (_, Some(Do::Slot(s))) => {
                if let Some(i) = self.keep.in_slot(s).map(|n| n.id.clone()) {
                    self.grid_into(&i);
                }
            }
            (_, Some(Do::New)) => {
                let r = self.make_new();
                match r {
                    Ok(id) => {
                        self.grid_moved();
                        self.grid_into(&id);
                        self.at_beginning(&id);
                    }
                    Err(e) => self.say(format!("The note could not be made: {e}")),
                }
            }
            (_, Some(d @ (Do::Palette | Do::Settings | Do::Paste | Do::Bigger | Do::Smaller | Do::Usual))) => {
                self.act_on(d)
            }
            _ => {
                let was = g.field.text().to_string();
                if g.field.key(k) && g.field.text() != was {
                    g.at = 0;
                    g.order.clear();
                    g.chosen.clear();
                    self.grid_fill();
                    self.grid_follow(false);
                }
            }
        }
    }

    /// Marks the card under the right button. The menu acts on it, or on all chosen if it is one of them.
    pub(crate) fn grid_mark(&mut self, i: usize) {
        if let Some(g) = &mut self.grid
            && let Some(id) = g.order.get(i)
        {
            if !g.chosen.contains(id) {
                g.chosen.clear();
            }
            g.at = i;
        }
    }
    pub(crate) fn grid_press(&mut self, i: usize, x: f32, y: f32, ctrl: bool, shift: bool) {
        let Some(g) = &mut self.grid else { return };
        let Some(id) = g.order.get(i).cloned() else { return };
        if shift {
            for j in g.at.min(i)..=g.at.max(i) {
                let id = g.order[j].clone();
                if !g.chosen.contains(&id) {
                    g.chosen.push(id);
                }
            }
            g.at = i;
            return;
        }
        g.at = i;
        if ctrl {
            if let Some(c) = g.chosen.iter().position(|c| *c == id) {
                g.chosen.remove(c);
            } else {
                g.chosen.push(id);
            }
            return;
        }
        let Some(p) = g.places.get(&id) else { return };
        let grip = (x - p.x.value as f32, y - (p.y.value - g.scroll.value) as f32);
        g.lift =
            Some(Lift { id, from: (x, y), at: (x, y), grip, up: Spring::new(0.0, water::SNAP, 0.004), off: false });
    }
    /// Moves a held card along. Returns whether one is held.
    pub(crate) fn grid_point(&mut self, x: f32, y: f32) -> bool {
        let Some(g) = &mut self.grid else { return false };
        let sorted = g.field.text().is_empty();
        let Some(l) = &mut g.lift else { return false };
        l.at = (x, y);
        if !l.off && sorted && (x - l.from.0).hypot(y - l.from.1) > 6.0 {
            l.off = true;
            l.up.go(1.0);
        }
        if l.off {
            self.grid_fill();
        }
        true
    }
    pub(crate) fn grid_release(&mut self) {
        let Some(g) = &mut self.grid else { return };
        let Some(l) = g.lift.take() else { return };
        if !l.off {
            return self.grid_into(&l.id);
        }
        // It moves on from where it was dropped.
        if let Some(p) = g.places.get_mut(&l.id) {
            p.x.value = (l.at.0 - l.grip.0) as f64;
            p.y.value = (l.at.1 - l.grip.1) as f64 + g.scroll.value;
        }
        let held: Vec<Id> = if g.chosen.contains(&l.id) {
            g.order.iter().filter(|o| g.chosen.contains(o)).cloned().collect()
        } else {
            vec![l.id.clone()]
        };
        let next =
            held.last().and_then(|h| g.order.iter().position(|o| o == h)).and_then(|i| g.order.get(i + 1)).cloned();
        for h in &held {
            let r = self.keep.put_before(h, next.as_deref());
            self.failed(r, "It could not be moved");
        }
        self.grid_moved();
    }
    pub(crate) fn grid_wheel(&mut self, dy: f64, at_once: bool) {
        let Some(n) = self.grid.as_ref().map(|g| g.order.len()) else { return };
        let end = self.table_end(n);
        let Some(g) = &mut self.grid else { return };
        if at_once {
            let to = water::between(g.scroll.value + dy, 0.0, end, 60.0);
            g.scroll.put(to);
        } else {
            g.scroll.feel = water::SNAP;
            let to = (g.scroll.goal + dy).clamp(0.0, end);
            g.scroll.go(to);
        }
        if g.lift.as_ref().is_some_and(|l| l.off) {
            self.grid_fill();
        }
    }
    pub(crate) fn grid_thrown(&mut self, speed: f64) {
        let Some(n) = self.grid.as_ref().map(|g| g.order.len()) else { return };
        let end = self.table_end(n);
        let Some(g) = &mut self.grid else { return };
        let to = (g.scroll.value + water::glide(speed)).clamp(0.0, end);
        g.scroll.feel = (if speed.abs() > 100.0 { 0.9 } else { 0.3 }, 0.0);
        g.scroll.velocity = speed;
        g.scroll.go(to);
        if (g.scroll.value - to).abs() < 0.05 {
            g.scroll.put(to);
        }
    }

    /// A pinch: `scale` is the distance of the fingers against that at the start.
    pub fn pinch(&mut self, scale: f64) {
        if self.palette.is_some() || self.choose.is_some() || self.slide.is_some() || scale <= 0.0 {
            return;
        }
        if self.grid.is_none() {
            if scale >= 1.0 {
                return;
            }
            self.grid_open();
            if let Some(g) = &mut self.grid {
                g.open.put(0.0);
            }
        }
        let (t, k) = (self.t, (self.table().w / self.w) as f64);
        // From all notes it zooms into the one under the pointer.
        let under = self.pointer.and_then(|(x, y)| match self.hot(x, y) {
            Some((Hot::Card(i), _)) => Some(i),
            _ => None,
        });
        if let Some(g) = &mut self.grid
            && g.pinch.is_none()
        {
            g.pinch = Some((g.open.value, Finger::default()));
            if let Some(i) = under.filter(|_| g.open.value > 0.99) {
                g.at = i;
                let id = g.order[i].clone();
                if g.anchor != id {
                    g.anchor = id.clone();
                    self.show(id);
                    let i = self.here() as f64;
                    self.flow.put(i);
                    self.grid_page();
                }
            }
        }
        let Some(g) = &mut self.grid else { return };
        let Some((from, hand)) = &mut g.pinch else { return };
        let to = water::between(*from + scale.ln() / k.ln(), 0.0, 1.0, 0.12);
        hand.touched(to, t);
        g.open.put(to);
    }
    pub fn pinched(&mut self) {
        let t = self.t;
        let Some(g) = &mut self.grid else { return };
        let Some((_, hand)) = g.pinch.take() else { return };
        let v = hand.speed(t);
        g.open.velocity = v;
        if g.open.value + v * 0.15 > 0.5 {
            g.open.go(1.0);
        } else {
            let id = g.anchor.clone();
            self.grid_into(&id);
            if let Some(g) = &mut self.grid {
                g.open.velocity = v;
            }
        }
    }
}
