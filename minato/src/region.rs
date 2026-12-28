//! Regions of a screen: lists of rectangles in whole pixels that do not overlap.

use smallvec::{SmallVec, smallvec};
use smithay::utils::{Physical, Rectangle};

pub type Px = Rectangle<i32, Physical>;

pub fn px(l: i32, t: i32, r: i32, b: i32) -> Px {
    Rectangle::new((l, t).into(), ((r - l).max(0), (b - t).max(0)).into())
}

/// Left, top, right, bottom.
pub fn sides(r: &Px) -> [i32; 4] {
    [r.loc.x, r.loc.y, r.loc.x + r.size.w, r.loc.y + r.size.h]
}

/// The intersection. Smithay's version returns an empty one for rectangles that only touch.
pub fn both(a: &Px, b: &Px) -> Option<Px> {
    let ([l, t, r, d], [l2, t2, r2, d2]) = (sides(a), sides(b));
    let c = px(l.max(l2), t.max(t2), r.min(r2), d.min(d2));
    (c.size.w > 0 && c.size.h > 0).then_some(c)
}

fn space(r: &Px) -> u64 {
    r.size.w as u64 * r.size.h as u64
}

#[derive(Clone, Debug, Default)]
pub struct Region(SmallVec<[Px; 4]>);

impl From<Px> for Region {
    fn from(r: Px) -> Self {
        Region(if r.size.w > 0 && r.size.h > 0 { smallvec![r] } else { smallvec![] })
    }
}

impl Region {
    pub fn rects(&self) -> &[Px] {
        &self.0
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn space(&self) -> u64 {
        self.0.iter().map(space).sum()
    }

    pub fn take(&mut self, cut: &Px) {
        // most cuts miss
        if !self.0.iter().any(|r| both(r, cut).is_some()) {
            return;
        }
        let mut left = SmallVec::new();
        for r in &self.0 {
            let Some(c) = both(r, cut) else {
                left.push(*r);
                continue;
            };
            let ([l, t, e, d], [cl, ct, ce, cd]) = (sides(r), sides(&c));
            left.extend(
                [px(l, t, e, ct), px(l, ct, cl, cd), px(ce, ct, e, cd), px(l, cd, e, d)]
                    .into_iter()
                    .filter(|p| p.size.w > 0 && p.size.h > 0),
            );
        }
        self.0 = left;
    }
    pub fn take_all(&mut self, other: &Region) {
        if !self.is_empty() {
            other.0.iter().for_each(|r| self.take(r));
        }
    }

    pub fn add(&mut self, r: Px) {
        if self.0.iter().any(|o| o.contains_rect(r)) {
            return;
        }
        let mut new = Region::from(r);
        for old in &self.0 {
            new.take(old);
            if new.is_empty() {
                return;
            }
        }
        self.0.append(&mut new.0);
    }
    pub fn add_all(&mut self, other: &Region) {
        other.0.iter().for_each(|r| self.add(*r));
    }

    pub fn within(&self, r: &Px) -> Region {
        Region(self.0.iter().filter_map(|a| both(a, r)).collect())
    }
    pub fn and(&self, other: &Region) -> Region {
        Region(self.0.iter().flat_map(|a| other.0.iter().filter_map(|b| both(a, b))).collect())
    }
    pub fn without(&self, other: &Region) -> Region {
        let mut r = self.clone();
        r.take_all(other);
        r
    }

    /// Grown by `by` pixels on every side, then out to multiples of `step`, but not beyond `all`.
    pub fn grown(&self, by: i32, step: i32, all: &Px) -> Region {
        let mut out = Region::default();
        for r in &self.0 {
            let [l, t, e, d] = sides(r);
            let up = |v: i32| (v + by).div_euclid(step) * step + if (v + by).rem_euclid(step) > 0 { step } else { 0 };
            let down = |v: i32| (v - by).div_euclid(step) * step;
            if let Some(r) = both(&px(down(l), down(t), up(e), up(d)), all) {
                out.add(r);
            }
        }
        out.tidy();
        out
    }

    /// Merges rectangles that share a whole edge.
    pub fn tidy(&mut self) {
        let mut n = 0;
        while n < self.0.len() {
            let a = sides(&self.0[n]);
            let next = (n + 1..self.0.len()).find(|m| {
                let b = sides(&self.0[*m]);
                (a[0], a[2]) == (b[0], b[2]) && (a[3] == b[1] || b[3] == a[1])
                    || (a[1], a[3]) == (b[1], b[3]) && (a[2] == b[0] || b[2] == a[0])
            });
            if let Some(m) = next {
                let b = self.0.swap_remove(m);
                self.0[n] = self.0[n].merge(b);
            } else {
                n += 1;
            }
        }
    }
}

/// Collects rectangles that may overlap. `cover` makes a region of them.
#[derive(Default)]
pub struct Pile(Vec<Px>);

impl Pile {
    pub fn add(&mut self, r: &Region) {
        self.0.extend_from_slice(&r.0);
    }

    /// At most `most` rectangles that cover them all, and little more. Stays fast however many
    /// slivers come in.
    pub fn cover(mut self, most: usize) -> Region {
        // The large ones first: most of the others lie within them.
        self.0.sort_unstable_by_key(|r| std::cmp::Reverse(space(r)));
        let Some(all) = self.0.iter().copied().reduce(|a, b| a.merge(b)) else { return Region::default() };
        let mut out = Region::default();
        for (n, r) in self.0.iter().enumerate() {
            out.add(*r);
            // Nine tenths covered: take the whole box, as Smithay does, and skip the remaining slivers.
            if n < 12 && out.space() * 10 > space(&all) * 9 {
                return all.into();
            }
            if out.0.len() > 2 * most {
                out.at_most(most);
            }
        }
        out.at_most(most);
        out
    }
}

impl Region {
    /// Keeps its `most` largest rectangles: for areas that may be too small but never too large.
    pub fn largest(&mut self, most: usize) {
        self.tidy();
        if self.0.len() > most {
            self.0.sort_unstable_by_key(|r| std::cmp::Reverse(space(r)));
            self.0.truncate(most);
        }
    }

    /// Reduces it to at most `most` rectangles that still cover it, and as little else as possible.
    pub fn at_most(&mut self, most: usize) {
        self.tidy();
        while self.0.len() > most {
            // Merge the smallest one into the one that grows least by it.
            let small = (0..self.0.len()).min_by_key(|n| space(&self.0[*n])).unwrap();
            let r = self.0.swap_remove(small);
            let more = |n: &usize| space(&self.0[*n].merge(r)) - space(&self.0[*n]);
            let Some(best) = (0..self.0.len()).min_by_key(more) else { return self.0.push(r) };
            let mut one = self.0.swap_remove(best).merge(r);
            // and merge in whatever that one now overlaps
            while let Some(n) = self.0.iter().position(|r| both(r, &one).is_some()) {
                one = one.merge(self.0.swap_remove(n));
            }
            self.0.push(one);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same with a picture of 40 by 40 pixels.
    fn dots(r: &Region) -> Vec<u8> {
        let mut all = vec![0; 1600];
        for a in r.rects() {
            for (x, y) in (a.loc.y..a.loc.y + a.size.h).flat_map(|y| (a.loc.x..a.loc.x + a.size.w).map(move |x| (x, y)))
            {
                all[(y * 40 + x) as usize] += 1;
            }
        }
        assert!(all.iter().all(|n| *n < 2), "two lie over each other: {r:?}");
        all
    }

    #[test]
    fn regions_are_what_dots_say() {
        let mut seed = 7u32;
        let mut any = |below: i32| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 16) as i32 % below
        };
        for _ in 0..400 {
            let mut some = || {
                let mut r = Region::default();
                for _ in 0..any(6) {
                    let (l, t) = (any(39), any(39));
                    r.add(px(l, t, l + 1 + any(40 - l), t + 1 + any(40 - t)));
                }
                r
            };
            let (a, b) = (some(), some());
            let (x, y) = (dots(&a), dots(&b));
            let is = |r: &Region, f: fn(u8, u8) -> bool| {
                dots(r).iter().zip(x.iter().zip(&y)).all(|(d, (x, y))| (*d == 1) == f(*x, *y))
            };
            assert!(is(&a.without(&b), |x, y| x == 1 && y == 0));
            assert!(is(&a.and(&b), |x, y| x == 1 && y == 1));
            let mut sum = a.clone();
            sum.add_all(&b);
            assert!(is(&sum, |x, y| x + y > 0));
            sum.tidy();
            assert!(is(&sum, |x, y| x + y > 0));
            let mut pile = Pile::default();
            [&a, &b].iter().for_each(|r| pile.add(r));
            let cover = pile.cover(1000);
            assert!(dots(&cover).iter().zip(x.iter().zip(&y)).all(|(d, (x, y))| *d == 1 || x + y == 0));
            assert!(cover.space() * 9 <= sum.space() * 10);
            sum.at_most(2);
            assert!(
                sum.rects().len() <= 2
                    && dots(&sum).iter().zip(x.iter().zip(&y)).all(|(d, (x, y))| *d == 1 || x + y == 0)
            );
            let far = a.grown(3, 4, &px(0, 0, 40, 40));
            let near = |n: usize| {
                (0..1600).any(|m| x[m] == 1 && (m % 40).abs_diff(n % 40) <= 3 && (m / 40).abs_diff(n / 40) <= 3)
            };
            assert!(dots(&far).iter().enumerate().all(|(n, d)| *d == 1 || !near(n)));
        }
    }
}
