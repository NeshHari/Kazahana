//! Draws the table and the cards on it.
use super::{FOOT, Grid, HINT, Place, SMALL, TOP, Table};
use crate::{
    app::{App, Hot},
    keys::Do,
    look::Tone,
    paint::{self, Rect},
    pen::Pen,
    view,
    words::{Face, Hand},
};
use smithay_client_toolkit::seat::keyboard::Keysym;
use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
    ops::Range,
    sync::Arc,
};
use utakata_keep::Id;

impl App {
    pub(crate) fn grid_scene(&mut self, pen: &mut Pen) {
        let table = self.table();
        if self.grid.as_ref().is_some_and(|g| g.size != (self.w, self.h)) {
            self.grid_fill();
            if let Some(g) = &mut self.grid {
                g.size = (self.w, self.h);
                for p in g.places.values_mut() {
                    p.x.put(p.x.goal);
                    p.y.put(p.y.goal);
                }
            }
            self.grid_follow(true);
        }
        let (ox, oy, u) = self.grid_origin();
        // Nothing has moved yet, so it is still the note: as it was, and not as a picture painted over all of the window.
        if self.grid.as_ref().is_some_and(|g| g.open.value == 0.0 && g.page.is_some()) {
            let hots = std::mem::take(&mut self.hots);
            self.near(pen);
            self.hots = hots;
            return;
        }
        let Some(mut g) = self.grid.take() else { return };
        let t = g.open.value as f32;
        let far = g.open.value == 1.0;
        let scroll = g.scroll.value as f32;
        // The note's text fades out before the card's fades in, so that they never overlap.
        let (near, blank) = (1.0 - water_step(t, 0.12, 0.42), 1.0 - water_step(t, 0.36, 0.66));
        let typed = g.field.text().trim().to_string();
        let mut drawn: Vec<(usize, Id, Rect, f32)> = vec![];
        let mut seen: Vec<(&Id, &Place)> = g.places.iter().collect();
        seen.sort_by(|a, b| {
            (a.1.y.goal, a.1.x.goal, a.0)
                .partial_cmp(&(b.1.y.goal, b.1.x.goal, b.0))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let index: HashMap<&Id, usize> = g.order.iter().enumerate().map(|(i, o)| (o, i)).collect();
        for (id, p) in seen {
            let r =
                Rect::new(ox + p.x.value as f32 * u, oy + (p.y.value as f32 - scroll) * u, table.w * u, table.h * u);
            if r.y > self.h || r.y + r.h < 0.0 || r.x > self.w || r.x + r.w < 0.0 {
                continue;
            }
            drawn.push((index.get(id).copied().unwrap_or(usize::MAX), id.clone(), r, p.seen.value as f32));
        }
        // The card that becomes the window is on top, and only a held one is above it.
        let rank = |id: &Id| {
            if g.lift.as_ref().is_some_and(|l| l.id == *id && l.off) { 2 } else { usize::from(!far && *id == g.anchor) }
        };
        drawn.sort_by_key(|d| (rank(&d.1), d.0));
        if !far {
            self.pictures_of_cards(&mut g, &table, &typed, &drawn);
        }
        let mut hots = vec![];
        for (i, id, r, alpha) in drawn {
            let anchor = !far && id == g.anchor;
            let on = i == g.at && far && self.active;
            let chosen = g.chosen.contains(&id);
            if far {
                let mut r = Rect::new(r.x, r.y, table.w, table.h);
                let mut up = 0.0;
                if let Some(l) = g.lift.as_ref().filter(|l| l.id == id && l.off) {
                    up = l.up.value as f32;
                    r = Rect::new(l.at.0 - l.grip.0, l.at.1 - l.grip.1 - 4.0 * up, r.w, r.h);
                }
                let held = up > 0.0;
                if held {
                    pen.shadow(r.moved(0.0, 10.0 * up), 12.0, 24.0, if self.look.light { 0.3 } else { 0.6 } * up);
                }
                let over = !held && self.over().is_some_and(|p| r.has(p.0, p.1) && p.1 > TOP && p.1 < self.h - FOOT);
                pen.inside((r.x) as f64, (r.y) as f64, None, alpha, |pen| {
                    self.card(pen, &id, Rect::new(0.0, 0.0, table.w, table.h), &typed, over, on, chosen)
                });
                if alpha > 0.5 && i != usize::MAX {
                    let seen = Rect::new(r.x, r.y.max(TOP), r.w, (r.y + r.h).min(self.h - FOOT) - r.y.max(TOP));
                    if seen.h > 0.0 {
                        hots.push((seen, Hot::Card(i), false));
                    }
                }
                continue;
            }
            let round = 12.0 * u.min(1.5);
            match g.cards.get(&id) {
                Some(s) => pen.sheet(s, r, round, alpha),
                None => pen.float(r, round, Tone::Raised, alpha),
            }
            if anchor && let Some(p) = &g.page {
                pen.float(r.within(1.0), round, Tone::Raised, blank);
                pen.sheet(p, r, 12.0 * t.clamp(0.0, 1.0) * u, near);
            }
        }
        self.hots.extend(hots);
        // The search field and the hints appear towards the end of zooming out.
        let edge = water_step(t, 0.55, 1.0);
        let (x, w) = (table.left, self.w - 2.0 * table.left);
        // The ground first, so that no text lies on other text.
        let (ground, edge) = view::two(edge);
        pen.fill(Rect::new(0.0, 0.0, self.w, TOP - 8.0), 0.0, Tone::Ground, ground);
        pen.fill(Rect::new(0.0, self.h - FOOT, self.w, FOOT), 0.0, Tone::Ground, ground);
        pen.inside(0.0, 0.0, None, edge, |pen| {
            if scroll > 1.0 {
                pen.fill(Rect::new(0.0, TOP - 9.0, self.w, 1.0), 0.0, Tone::Line, 0.5);
            }
            let count = if typed.is_empty() {
                let n = g.order.len();
                if n == 1 { "1 note".into() } else { format!("{} notes", self.taste.ways.parted(&n.to_string())) }
            } else {
                match g.order.len() {
                    // "Nothing found" stands in the middle.
                    0 => String::new(),
                    1 => "in 1 note".into(),
                    n => format!("in {} notes", self.taste.ways.parted(&n.to_string())),
                }
            };
            let count = match (g.said.is_empty(), count.is_empty()) {
                (true, _) => count,
                (_, true) => g.said.clone(),
                _ => format!("{}  ·  {}", g.said, count.trim_start_matches("in ")),
            };
            let l = self.words.label(&count, Hand::new(Face::Text, 400, Tone::Faint), 12.0, Some(w * 0.55));
            pen.words(&l, x + w - l.width() - 4.0, (TOP - 8.0 - l.height) / 2.0, 1.0);
            g.field.draw(
                pen,
                &mut self.words,
                Rect::new(x + 4.0, 8.0, w - l.width() - 40.0, TOP - 24.0),
                17.0,
                HINT,
                self.active,
            );
            let mut at = x - 6.0;
            let y = self.h - FOOT + FOOT / 2.0;
            if !g.chosen.is_empty() {
                let l = self.words.label(
                    &format!("{} chosen", g.chosen.len()),
                    Hand::new(Face::Text, 500, Tone::Mark),
                    12.0,
                    None,
                );
                pen.words(&l, x + 4.0, y - l.height / 2.0, 1.0);
                at += l.width() + 18.0;
            }
            let some: &[(&str, &str, Hot)] = if g.order.is_empty() {
                &[
                    ("Clear", "Esc", Hot::Key(Keysym::Escape, "")),
                    ("New", "Ctrl N", Hot::Key(Keysym::n, "c")),
                    ("Everything", "Ctrl /", Hot::Do(Do::Palette)),
                ]
            } else if g.chosen.is_empty() {
                &[
                    ("Open", "Enter", Hot::Key(Keysym::Return, "")),
                    ("New", "Ctrl N", Hot::Key(Keysym::n, "c")),
                    ("Copy", "Ctrl C", Hot::Key(Keysym::c, "c")),
                    ("Throw away", "Ctrl W", Hot::Key(Keysym::w, "c")),
                    ("Everything", "Ctrl /", Hot::Do(Do::Palette)),
                ]
            } else {
                &[
                    ("Copy", "Ctrl C", Hot::Key(Keysym::c, "c")),
                    ("Lock", "Ctrl L", Hot::Key(Keysym::l, "c")),
                    ("Throw away", "Delete", Hot::Key(Keysym::Delete, "")),
                    ("Clear selection", "Esc", Hot::Key(Keysym::Escape, "")),
                ]
            };
            let mut hots = vec![];
            self.strip(pen, (at, y), x + w, some, &mut hots);
            // Beside the empty field: what could be asked, by words that can also be typed.
            let mut chips = vec![];
            if g.field.text().is_empty() {
                let mut at =
                    x + 28.0 + self.words.label(HINT, Hand::new(Face::Text, 400, Tone::Faint), 17.0, None).width();
                for (name, n) in &g.chips {
                    let (a, b) = (
                        self.words.label(name, Hand::new(Face::Text, 500, Tone::Soft), 12.0, None),
                        self.words.label(
                            &self.taste.ways.parted(&n.to_string()),
                            Hand::new(Face::Text, 400, Tone::Faint),
                            11.0,
                            None,
                        ),
                    );
                    let r = Rect::new(at, (TOP - 8.0) / 2.0 - 12.0, a.width() + b.width() + 25.0, 24.0);
                    if r.x + r.w > x + w - l.width() - 24.0 {
                        break;
                    }
                    let over = self.over().is_some_and(|q| r.has(q.0, q.1));
                    pen.fill(r, 12.0, if over { Tone::Hover } else { Tone::Raised }, 1.0);
                    pen.words(&a, r.x + 10.0, r.y + (r.h - a.height) / 2.0, 1.0);
                    pen.words(&b, r.x + 15.0 + a.width(), r.y + (r.h - b.height) / 2.0, 1.0);
                    chips.push((r, Hot::Seek(name.clone()), false));
                    at += r.w + 6.0;
                }
            }
            hots.push((Rect::new(x + 4.0, 8.0, w - l.width() - 40.0, TOP - 24.0), Hot::Field, false));
            hots.extend(chips);
            if far {
                self.hots.extend(hots);
            }
            if g.order.is_empty() {
                let l = self.words.label("Nothing found", Hand::new(Face::Display, 500, Tone::Faint), 22.0, Some(w));
                pen.words(&l, (self.w - l.width()) / 2.0, self.h * 0.42, 1.0);
            }
        });
        self.grid = Some(g);
    }

    /// While zooming each card is a cached picture. Only so many are laid out in each frame that none waits for all of
    /// them, and several threads paint them.
    fn pictures_of_cards(&mut self, g: &mut Grid, table: &Table, typed: &str, drawn: &[(usize, Id, Rect, f32)]) {
        let began = std::time::Instant::now();
        let (mut ids, mut plans) = (vec![], vec![]);
        // First the one that becomes the window, which is the last and always there, then from the middle outwards.
        let far = |r: &Rect| (r.x + r.w / 2.0 - self.w / 2.0).hypot(r.y + r.h / 2.0 - self.h / 2.0);
        let last = drawn.len().saturating_sub(1);
        let mut order: Vec<(usize, f32)> = drawn.iter().map(|d| far(&d.2)).enumerate().collect();
        order.retain(|o| !g.cards.contains_key(&drawn[o.0].1));
        order.sort_by(|a, b| (a.0 != last).cmp(&(b.0 != last)).then(a.1.total_cmp(&b.1)));
        for (i, _) in order {
            if i != last && began.elapsed().as_secs_f32() > 0.002 {
                break;
            }
            let id = &drawn[i].1;
            let (all, chosen) = (Rect::new(0.0, 0.0, table.w, table.h), g.chosen.contains(id));
            plans.push(self.plan(table.w, table.h, |a, pen| {
                pen.fill(all, 0.0, Tone::Ground, 1.0);
                a.card(pen, id, all, typed, false, false, chosen);
            }));
            ids.push(id.clone());
        }
        if !plans.is_empty() {
            g.cards.extend(ids.into_iter().zip(paint::many(&plans, &self.tones).into_iter().map(Arc::new)));
        }
    }

    /// One note as a card with its corner at 0, 0.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn card(&mut self, pen: &mut Pen, id: &str, r: Rect, typed: &str, over: bool, on: bool, chosen: bool) {
        let Some(n) = self.keep.note(id) else { return };
        let (slot, locked) = (n.slot, n.locked);
        let when = view::ago(n.changed.max(n.made), self.now, self.taste.offset, &self.taste.ways);
        let mut h = DefaultHasher::new();
        (n.changed, n.text.len(), typed).hash(&mut h);
        let stamp = h.finish();
        if self.previews.get(id).is_none_or(|p| p.0 != stamp) {
            let at = if typed.is_empty() { &[][..] } else { self.marks.get(id).map_or(&[][..], |m| m) };
            let (text, found) = part(&n.text, at);
            self.learn(&text);
            let mut p = self.fresh(id, &text);
            p.card = true;
            p.found = found;
            if self.previews.len() > 400 {
                // Not those in sight, or all of them would be laid out again in one frame.
                let now = self.t;
                self.previews.retain(|_, p| now - p.2 < 1.0);
            }
            self.previews.insert(id.into(), (stamp, p, self.t));
        }
        let Some((stamp, mut p, _)) = self.previews.remove(id) else { return };
        pen.fill(r, 12.0, if over { Tone::Surface } else { Tone::Raised }, 1.0);
        let pad = 15.0;
        let inner = Rect::new(pad, 11.0, r.w - 2.0 * pad, r.h - 42.0);
        if p.empty() {
            let l = self.words.label("Empty", Hand::new(Face::Display, 500, Tone::Faint), 17.0, None);
            pen.words(&l, inner.x, inner.y, 1.0);
        } else {
            self.small(pen, &mut p, inner, SMALL);
        }
        self.previews.insert(id.into(), (stamp, p, self.t));
        let l = self.words.label(&when, Hand::new(Face::Text, 400, Tone::Faint), 10.5, Some(r.w - 2.0 * pad - 20.0));
        pen.words(&l, pad, r.h - 11.0 - l.height, 1.0);
        // At the foot, across from the day: at the top a long title would run into them. The tick of a chosen card is at the edge.
        let (mut x, mid) = (if chosen { r.w - 32.0 } else { r.w - pad }, r.h - 11.0 - l.height / 2.0);
        if let Some(s) = slot {
            let l = self.words.label(&s.to_string(), Hand::new(Face::Text, 500, Tone::Mark), 11.0, None);
            x -= 18.0;
            pen.fill(Rect::new(x, mid - 9.0, 18.0, 18.0), 6.0, Tone::Picked, 1.0);
            pen.words(&l, x + (18.0 - l.width()) / 2.0, mid - l.height / 2.0, 1.0);
            x -= 5.0;
        }
        if locked {
            x -= 16.0;
            pen.ring(Rect::new(x + 3.5, mid - 7.0, 9.0, 11.0), 4.5, 1.4, Tone::Faint, 1.0);
            pen.fill(Rect::new(x + 2.0, mid - 2.0, 12.0, 9.0), 2.5, Tone::Faint, 1.0);
        }
        if chosen {
            pen.fill(r, 12.0, Tone::Accent, 0.12);
        }
        if on || chosen {
            pen.ring(r, 12.0, 2.0, Tone::Accent, 1.0);
        } else {
            pen.ring(r, 12.0, 1.0, Tone::Line, 0.6);
        }
        if chosen {
            let b = Rect::new(r.w - 26.0, r.h - 26.0, 17.0, 17.0);
            pen.fill(b, 8.5, Tone::Accent, 1.0);
            pen.tick(b, 1.0, 1.8, Tone::OverAccent);
        }
    }
}

/// Smoothstep: from 0 to 1 while t goes from a to b.
fn water_step(t: f32, a: f32, b: f32) -> f32 {
    let t = ((t - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// As much of a note as a card can show: its beginning, or its first line and the part with the
/// first match. Also returns the matches in that text.
fn part(text: &str, at: &[Range<usize>]) -> (String, Vec<Range<usize>>) {
    // The note may have changed since it was searched.
    let at: Vec<_> = at.iter().filter(|r| text.get((*r).clone()).is_some()).cloned().collect();
    let until = |from: usize, most: usize| {
        let mut e = text.len().min(from + most);
        while !text.is_char_boundary(e) {
            e -= 1;
        }
        e
    };
    let seen = text.match_indices('\n').nth(6).map_or(text.len(), |n| n.0);
    let far = at.first().map(|r| r.start).filter(|s| *s > seen);
    let Some(far) = far else {
        let end = until(0, 3000);
        return (text[..end].into(), at.iter().filter(|r| r.end <= end).cloned().collect());
    };
    let first = text.find('\n').unwrap_or(0).min(until(0, 300));
    // One line before the match, and only the near part of a very long line.
    let line = text[..far].rfind('\n').map_or(0, |n| text[..n].rfind('\n').map_or(0, |n| n + 1));
    let from = line.max(until(0, far.saturating_sub(300)));
    let end = until(from, 3000);
    let lead = format!("{}\n…\n", &text[..first]);
    let on = lead.len();
    (
        lead + &text[from..end],
        at.iter().filter(|r| r.start >= from && r.end <= end).map(|r| r.start - from + on..r.end - from + on).collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[allow(clippy::single_range_in_vec_init)]
    fn a_card_shows_what_was_looked_for() {
        let text = format!("Title\n{}the word\nafter", "x\n".repeat(50));
        let at = text.find("word").unwrap();
        let (seen, found) = part(&text, &[at..at + 4]);
        assert_eq!(seen, "Title\n…\nx\nthe word\nafter");
        assert_eq!(found.iter().map(|r| &seen[r.clone()]).collect::<Vec<_>>(), ["word"]);
        assert!(part(&text, &[]).0.starts_with("Title\nx\n"));
        assert_eq!(part("Title\nword", &[6..10]), ("Title\nword".into(), vec![6..10]));
        // The note got shorter since it was searched.
        assert_eq!(part("Title\né", &[50..53, 7..8]), ("Title\né".into(), vec![]));
    }
}
