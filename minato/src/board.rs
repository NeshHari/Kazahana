//! Damage tracking: which pixels of a screen changed since the last frame, and which part of each
//! item is visible. Smithay tracks whole elements: if one moves by a pixel, or a new one comes in
//! front of it, all of it is redrawn, and so is everything below it.

use crate::paint::{Cut, Item, What};
use crate::region::{Pile, Px, Region};
use smithay::backend::renderer::{
    Frame,
    element::{Element, Id},
    gles::{GlesError, GlesFrame},
    utils::CommitCounter,
};
use smithay::utils::{Buffer, Rectangle, Transform};
use std::collections::VecDeque;
use std::rc::Rc;

/// Everything that decides how an item looks, except the client's content and the clipping.
/// Two items with equal faces have the same colour in every pixel they share.
#[derive(Clone, Debug, PartialEq)]
enum Face {
    Surface(Px, Rectangle<f64, Buffer>, Transform, f32),
    Picture(Px, u32),
    // these two look the same at any position
    Glass(u32, [f32; 4], f32),
    Flat([f32; 4], f32),
    Edge {
        color: [[f32; 4]; 2],
        outer: crate::paint::Box,
        hole: crate::paint::Box,
        about: [f64; 3],
        alpha: f32,
    },
    /// Glass that has no texture yet.
    Empty(f32),
}

fn face(i: &Item) -> Face {
    match &i.what {
        What::Surface(s, _) => Face::Surface(i.rect, s.src(), s.transform(), i.alpha),
        What::Picture { tex, .. } => Face::Picture(i.rect, tex.tex_id()),
        What::Glass(_, Some((tex, look))) => Face::Glass(tex.tex_id(), *look, i.alpha),
        What::Flat(c) => Face::Flat(*c, i.alpha),
        What::Edge { color, end, outer, outer_radius, hole, hole_radius, soft } => Face::Edge {
            color: [*color, *end],
            outer: *outer,
            hole: *hole,
            about: [*outer_radius, *hole_radius, *soft],
            alpha: i.alpha,
        },
        What::Glass(_, None) | What::Board(_) => Face::Empty(i.alpha),
    }
}

/// Remembers a list of items, to notice when the next one is identical.
#[derive(Default)]
pub struct Stamp(Vec<(Id, u8, CommitCounter, Face, Option<Cut>)>);

impl Stamp {
    /// True if `items` equal those of the last call.
    pub fn same(&mut self, items: &[Item]) -> bool {
        let is = |((id, part, commit, f, cut), i): (&(Id, u8, CommitCounter, Face, Option<Cut>), &Item)| {
            *part == i.part && *cut == i.cut && *commit == i.current_commit() && *id == i.id && *f == face(i)
        };
        let same = self.0.len() == items.len() && self.0.iter().zip(items).all(is);
        if !same {
            self.0.clear();
            self.0.extend(items.iter().map(|i| (i.id.clone(), i.part, i.current_commit(), face(i), i.cut)));
        }
        same
    }
}

/// An item's regions, computed once per frame.
#[derive(Debug)]
pub struct Shape {
    pub covers: Region,
    whole_in: Region,
    hides: Region,
}

pub fn shapes(items: &[Item]) -> Vec<Rc<Shape>> {
    items
        .iter()
        .map(|i| {
            let whole_in = i.whole_in();
            Rc::new(Shape { covers: i.covers(), hides: i.hides(&whole_in), whole_in })
        })
        .collect()
}

/// What is remembered of an item until the next frame. It holds no client buffer, so that the
/// client gets its buffers back.
#[derive(Clone, Debug)]
pub struct Shown {
    id: Id,
    part: u8,
    commit: CommitCounter,
    face: Face,
    cut: Option<Cut>,
    shape: Rc<Shape>,
    /// The part that is not behind anything opaque.
    pub seen: Region,
}

impl Shown {
    /// Its id, if it is a surface and any of it is visible.
    fn surface(&self) -> Option<&Id> {
        (matches!(self.face, Face::Surface(..)) && !self.seen.is_empty()).then_some(&self.id)
    }
    /// Updates the face of a glass once it has its texture.
    pub fn filled(&mut self, i: &Item) {
        if matches!(i.what, What::Glass(..)) {
            self.face = face(i);
        }
    }
}

/// The visible part of each of `items` (the bottom one first) within `area`, and the rest of
/// `area` that nothing opaque covers.
pub fn look(items: &[Item], shapes: &[Rc<Shape>], area: &Region) -> (Vec<Shown>, Region) {
    let mut open = area.clone();
    let mut out: Vec<Shown> = items
        .iter()
        .zip(shapes)
        .rev()
        .map(|(i, shape)| {
            let mut seen = if open.is_empty() { Region::default() } else { open.and(&shape.covers) };
            seen.tidy();
            if !seen.is_empty() {
                open.take_all(&shape.hides);
            }
            Shown {
                id: i.id.clone(),
                part: i.part,
                commit: i.current_commit(),
                face: face(i),
                cut: i.cut,
                shape: shape.clone(),
                seen,
            }
        })
        .collect();
    out.reverse();
    (out, open)
}

/// The damage between `old` and `new`, in at most `most` rectangles. `items` belong to `new`, and
/// `fresh` returns the parts of a glass whose backdrop has changed.
pub fn differ(old: &[Shown], new: &[Shown], items: &[Item], most: usize, fresh: impl Fn(&Item) -> Region) -> Region {
    let mut out = Pile::default();
    let mut gone = vec![true; old.len()];
    let mut order = Vec::with_capacity(new.len());
    let mut next = 0;
    for (n, item) in new.iter().zip(items) {
        // Usually the order is the same, so the search starts after the last match.
        let is = |o: &usize| gone[*o] && old[*o].part == n.part && old[*o].id == n.id;
        let Some(o) = (next..old.len()).chain(0..next.min(old.len())).find(is) else {
            out.add(&n.seen);
            continue;
        };
        gone[o] = false;
        next = o + 1;
        order.push((o, n));
        let o = &old[o];
        if o.seen.is_empty() && n.seen.is_empty() {
            continue;
        }
        if o.face != n.face || matches!(n.face, Face::Empty(_)) {
            out.add(&o.seen);
            out.add(&n.seen);
            continue;
        }
        if o.cut != n.cut || o.shape.covers.rects() != n.shape.covers.rects() {
            let same = o.shape.whole_in.and(&n.shape.whole_in);
            out.add(&o.seen.without(&same));
            out.add(&n.seen.without(&same));
        }
        if o.commit != n.commit {
            out.add(&item.changed(o.commit).and(&n.seen));
        }
        // A client may change its opaque region without any damage.
        if !n.seen.is_empty() && !o.seen.is_empty() && o.shape.hides.rects() != n.shape.hides.rects() {
            out.add(&o.shape.hides.without(&n.shape.hides).and(&n.seen));
        }
        if matches!(n.face, Face::Glass(..)) {
            out.add(&fresh(item).and(&n.seen));
        }
    }
    old.iter().zip(&gone).filter(|(_, g)| **g).for_each(|(o, _)| out.add(&o.seen));
    // Two items that swapped their order look different where they overlap.
    if order.windows(2).any(|w| w[0].0 > w[1].0) {
        for (n, (a, x)) in order.iter().enumerate() {
            for (_, y) in order[n + 1..].iter().filter(|(b, _)| b < a) {
                out.add(&x.seen.and(&y.shape.covers));
                out.add(&y.seen.and(&x.shape.covers));
            }
        }
    }
    out.cover(most)
}

/// The oldest buffer age, in frames, that damage is kept for.
const KEPT: usize = 8;

#[derive(Default)]
pub struct Memory {
    id: Option<Id>,
    shown: Vec<Shown>,
    changes: VecDeque<Region>,
    commit: CommitCounter,
    bare: Region,
    surfaces: Rc<Vec<Id>>,
}

/// A frame, ready to be drawn: every visible item and its visible part.
pub struct Board {
    items: Vec<(Item, Region)>,
    bare: Region,
    changes: VecDeque<Region>,
    pub commit: CommitCounter,
    /// Every visible surface, including those seen only blurred behind glass.
    pub surfaces: Rc<Vec<Id>>,
}

impl Memory {
    /// `items` have the bottom one first; `behind` is what is visible through glass.
    pub fn board<'a>(
        &mut self,
        items: Vec<Item>,
        behind: impl Iterator<Item = &'a Shown>,
        shapes: &[Rc<Shape>],
        all: Px,
        fresh: impl Fn(&Item) -> Region,
    ) -> (Id, Board) {
        let (shown, bare) = look(&items, shapes, &all.into());
        let new = differ(&self.shown, &shown, &items, 24, fresh);
        if !new.is_empty() {
            self.commit.increment();
            self.changes.push_front(new);
            self.changes.truncate(KEPT);
        }
        let mut surfaces: Vec<Id> = shown.iter().filter_map(Shown::surface).cloned().collect();
        surfaces.extend(behind.filter_map(Shown::surface).cloned());
        self.surfaces = Rc::new(surfaces);
        (self.shown, self.bare) = (shown, bare);
        self.again(items)
    }

    /// The same frame again: `items` look the same as last time.
    pub fn again(&mut self, items: Vec<Item>) -> (Id, Board) {
        let seen = items
            .into_iter()
            .zip(&self.shown)
            .filter(|(_, s)| !s.seen.is_empty())
            .map(|(i, s)| (i, s.seen.clone()))
            .collect();
        let id = self.id.get_or_insert_with(Id::new).clone();
        (
            id,
            Board {
                items: seen,
                bare: self.bare.clone(),
                changes: self.changes.clone(),
                commit: self.commit,
                surfaces: self.surfaces.clone(),
            },
        )
    }
}

impl Board {
    /// The damage since the commit `since`; `None` if that is too long ago.
    pub fn changed(&self, since: CommitCounter) -> Option<Region> {
        let back = self.commit.distance(Some(since)).filter(|b| *b <= self.changes.len())?;
        let mut all = Pile::default();
        self.changes.iter().take(back).for_each(|c| all.add(c));
        Some(all.cover(32))
    }

    pub fn paint(&self, frame: &mut GlesFrame<'_, '_>, parts: &[Px]) -> Result<(), GlesError> {
        let within = |r: &Region| parts.iter().flat_map(|p| r.within(p).rects().to_vec()).collect::<Vec<Px>>();
        frame.clear([0.0, 0.0, 0.0, 1.0].into(), &within(&self.bare))?;
        self.items.iter().try_for_each(|(i, seen)| i.paint(frame, &within(seen)))
    }

    /// The surfaces themselves, the top one first, if only a few are visible and none is clipped,
    /// faded or scaled. They may then go to hardware planes without a copy.
    pub fn alone(&self) -> Option<Vec<Item>> {
        let fine = self.bare.is_empty()
            && !self.items.is_empty()
            && self.items.len() <= 3
            && self.items.iter().all(|(i, _)| i.untouched());
        fine.then(|| self.items.iter().rev().map(|(i, _)| i.clone()).collect())
    }
}
