//! How notes hang together: following a link and going back, a look at the note behind a link, and
//! the list of all that is linked with this one.
use crate::{
    app::{App, HEAD, Hot},
    keys::Do,
    look::Tone,
    paint::Rect,
    panel::{Entry, Pick},
    pen::Pen,
    pour::Pour,
    water,
    words::{Face, Hand},
};
use std::{collections::HashSet, ops::Range};
use utakata_ink::Act;
use utakata_keep::{Id, title};

/// How long the pointer rests on a link before the note behind it shows.
const REST: f64 = 0.32;
/// The way back is no longer than this.
const WAY: usize = 100;
/// A shorter title stands in too many notes by chance.
const NAMED: usize = 4;

/// The note behind a link, shown small beside it.
pub(crate) struct Peek {
    title: String,
    link: Rect,
    pub open: Pour,
}

#[derive(Default)]
pub(crate) struct Links {
    pub peek: Option<Peek>,
    /// Which one opens, and when.
    pub soon: Option<(f64, String, Rect)>,
    /// The notes one came from, the last one at the end.
    way: Vec<Id>,
    /// How many notes link to this one, when that was last looked up.
    pub here: Option<(Id, usize)>,
}

fn named(to: &str) -> Option<&str> {
    to.strip_prefix("[[").map(|t| t.trim_end_matches("]]").split('|').next().unwrap_or("").trim())
}
/// The line round a place, without the marks before it.
fn line(text: &str, at: usize) -> String {
    let from = text[..at].rfind('\n').map_or(0, |n| n + 1);
    let l = text[from..].lines().next().unwrap_or("").trim();
    l.trim_start_matches(['#', '-', '*', '>', ' '])
        .trim_start_matches("[ ] ")
        .trim_start_matches("[x] ")
        .replace("[[", "")
        .replace("]]", "")
        .chars()
        .take(160)
        .collect()
}
/// What stands under the title.
fn more(text: &str) -> String {
    text.lines().map(str::trim).filter(|l| !l.is_empty()).nth(1).map_or(String::new(), |l| line(l, 0))
}

impl App {
    /// Follows a link to another note by its title, or opens it outside Utakata. A note that is not there yet is made.
    pub(crate) fn follow_link(&mut self, to: String) {
        self.peek_leave();
        let Some(name) = named(&to).map(str::to_string) else {
            let _ = self.wishes.send(crate::Wish::Open(to));
            return;
        };
        match self.keep.titled(&name).map(|n| n.id.clone()) {
            Some(id) => {
                self.leaves_for(&id);
                self.go_to(&id);
            }
            None => {
                self.leaves_for("");
                // Left as it is, it goes again like any empty note.
                self.make(&format!("{name}\n"));
                let id = self.front();
                if self.keep.note(&id).is_some_and(|n| n.text.trim() == name) {
                    self.begins(&id);
                }
            }
        }
    }
    /// Remembers the note in front, for the way back.
    pub(crate) fn leaves_for(&mut self, id: &str) {
        let from = self.front();
        if from == id {
            return;
        }
        self.links.way.retain(|w| *w != from);
        self.links.way.push(from);
        if self.links.way.len() > WAY {
            self.links.way.remove(0);
        }
    }
    /// To the note one came from by a link, the list of links or a search.
    pub(crate) fn go_back(&mut self) {
        let front = self.front();
        while let Some(id) = self.links.way.pop() {
            if id != front && self.index(&id).is_some() {
                return self.go_to(&id);
            }
        }
        self.say("You have not come here from another note");
    }
    /// Shows the note in front at the first of these places, and marks them all.
    pub(crate) fn land(&mut self, mut at: Vec<Range<usize>>) {
        let id = self.front();
        self.open(&id);
        let Some(p) = self.pages.get_mut(&id) else { return };
        at.retain(|r| p.text().get(r.clone()).is_some());
        let Some(first) = at.first().map(|r| r.end) else { return };
        p.found = at;
        p.meant = Some(0);
        self.act_in(&id, Act::Put { at: first, select: false });
        let Some(p) = self.pages.get_mut(&id) else { return };
        p.bring(&mut self.words, 0.3);
        p.top.put(p.top.goal);
        p.caret = None;
    }

    // --- The list ---------------------------------------------------------------

    /// All that this note leads to, all that leads here, and where its title stands without a link.
    pub(crate) fn linked(&self) -> Vec<Entry> {
        let id = self.front();
        let Some(n) = self.keep.note(&id) else { return vec![] };
        let (mut out, mut had): (Vec<Entry>, HashSet<Id>) = (vec![], [id.clone()].into());
        let entry = |id: &Id, at: Range<usize>, keys: &str, more: String| Entry {
            pick: Pick::Go(id.clone(), at),
            name: self.keep.note(id).map_or(String::new(), |n| title(&n.text).to_string()),
            keys: keys.into(),
            more,
        };
        for from in self.keep.linking(&id) {
            if !had.insert(from.clone()) {
                continue;
            }
            let at = self.keep.links(&from).into_iter().find(|l| l.1.as_ref() == Some(&id)).map_or(0..0, |l| l.0);
            let said = self.keep.note(&from).map_or(String::new(), |f| line(&f.text, at.start));
            out.push(entry(&from, at, "links here", said));
        }
        for (at, to) in self.keep.links(&id) {
            match to {
                Some(to) => {
                    if had.insert(to.clone()) {
                        let said = self.keep.note(&to).map_or(String::new(), |t| more(&t.text));
                        out.push(entry(&to, 0..0, "linked from here", said));
                    }
                }
                None => {
                    let name = named(&n.text[at.clone()]).unwrap_or("").to_string();
                    if !out.iter().any(|e| e.name == name) {
                        out.push(Entry {
                            pick: Pick::Follow(name.clone()),
                            name,
                            keys: "not written yet".into(),
                            more: String::new(),
                        });
                    }
                }
            }
        }
        let own = title(&n.text);
        // The word for a kind is no name.
        let kind = self.pages.get(&id).is_some_and(|p| p.kind != utakata_think::Kind::Plain) && !own.contains(':');
        if own.chars().count() >= NAMED && !kind {
            for h in self.keep.saying(own).into_iter().take(50) {
                if had.insert(h.id.clone()) {
                    let said = self.keep.note(&h.id).map_or(String::new(), |t| line(&t.text, h.at[0].start));
                    out.push(entry(&h.id, h.at[0].clone(), "names it", said));
                }
            }
        }
        out
    }
    pub(crate) fn count_links(&mut self) {
        let id = self.front();
        self.links.here = Some((id.clone(), self.keep.linking(&id).iter().filter(|l| **l != id).count()));
    }

    // --- A look at the note behind a link -----------------------------------------

    /// The pointer has moved: over a link, onto the note shown beside it, or away from both.
    pub(crate) fn peek_over(&mut self, x: f32, y: f32) {
        let over = self
            .hots
            .iter()
            .rev()
            .find(|h| h.0.has(x, y))
            .and_then(|h| if let Hot::Link(to) = &h.1 { Some((named(to)?.to_string(), h.0)) } else { None });
        let open = self.links.peek.as_ref().filter(|p| p.open.goal == 1.0);
        match over {
            Some((name, at)) => {
                if open.is_some_and(|p| p.title == name) {
                    self.links.soon = None;
                    return;
                }
                if self.links.soon.as_ref().is_some_and(|s| s.1 == name) {
                    return;
                }
                // From one link to the next it does not wait again.
                self.links.soon = Some((self.t + if open.is_some() { 0.08 } else { REST }, name, at));
            }
            None => {
                self.links.soon = None;
                // On the way from the link to the note there is a gap.
                if !open.is_some_and(|p| p.open.now.within(-10.0).has(x, y)) {
                    self.peek_leave();
                }
            }
        }
    }
    pub(crate) fn peek_leave(&mut self) {
        self.links.soon = None;
        if let Some(p) = &mut self.links.peek {
            p.open.go(0.0);
        }
    }
    pub(crate) fn peeks(&self, x: f32, y: f32) -> bool {
        self.links.peek.as_ref().is_some_and(|p| p.open.goal == 1.0 && p.open.now.has(x, y))
    }
    /// Opens the one that waited long enough. Returns whether it did.
    pub(crate) fn peek_now(&mut self) -> bool {
        let Some((_, title, link)) = self.links.soon.take_if(|s| s.0 <= self.t) else { return false };
        if self.grid.is_some()
            || self.field().is_some()
            || self.menu.is_some()
            || self.slide.is_some()
            || self.drag.is_some()
            || self.lift.is_some()
        {
            return false;
        }
        let mut open = Pour::new(Some(link), water::OPEN);
        open.go(1.0);
        self.links.peek = Some(Peek { title, link, open });
        true
    }
    pub(crate) fn peek_draw(&mut self, pen: &mut Pen) {
        let Some(mut p) = self.links.peek.take() else { return };
        let note = self.keep.titled(&p.title);
        let short = note.is_some_and(|n| n.text.len() < 160 && n.text.lines().count() < 4);
        let id = note.map(|n| n.id.clone());
        let none =
            self.words.label("Not written yet. A click makes it", Hand::new(Face::Text, 400, Tone::Soft), 12.5, None);
        let (w, high) = if id.is_some() {
            ((self.w - 32.0).min(320.0), if short { 124.0 } else { 206.0 })
        } else {
            (none.width() + 28.0, 36.0)
        };
        // Below the link, or above it where there is more room.
        let (below, above) = (self.h - 10.0 - (p.link.y + p.link.h + 5.0), p.link.y - 5.0 - HEAD);
        let under = below >= high || below >= above;
        let h = high.min(if under { below } else { above }.max(36.0));
        let r = Rect::new(
            (p.link.x - 10.0).min(self.w - w - 12.0).max(12.0).round(),
            if under { p.link.y + p.link.h + 5.0 } else { p.link.y - 5.0 - h }.round(),
            w.round(),
            h.round(),
        );
        let r = p.open.to(r, false);
        let over = self.over().is_some_and(|q| r.has(q.0, q.1));
        p.open.draw(pen, 12.0, self.look.light, |pen| {
            pen.inside(r.x as f64, r.y as f64, None, 1.0, |pen| match &id {
                Some(id) => self.card(pen, id, Rect::new(0.0, 0.0, r.w, r.h), "", over, false, false),
                None => pen.words(&none, 14.0, (r.h - none.height) / 2.0, 1.0),
            })
        });
        if p.open.goal == 1.0 {
            self.hots.push((r, Hot::Link(format!("[[{}]]", p.title)), self.right));
        }
        self.links.peek = Some(p);
    }
    /// The words at the foot about places found and links, and what a click on them does.
    pub(crate) fn foot_links(&self, id: &str) -> Option<(String, Do)> {
        if self.find.as_ref().is_none_or(|f| f.open.goal != 1.0)
            && let Some(p) = self.pages.get(id).filter(|p| p.found.len() > 1)
        {
            return Some((format!("{} of {}, F3 for the next", p.meant.map_or(1, |m| m + 1), p.found.len()), Do::Next));
        }
        match self.links.here.as_ref().filter(|h| h.0 == id)?.1 {
            0 => None,
            1 => Some(("1 note links here".into(), Do::Links)),
            n => Some((format!("{n} notes link here"), Do::Links)),
        }
    }
}
