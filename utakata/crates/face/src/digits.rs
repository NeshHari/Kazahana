//! A number that changes into another: its digits roll there, like those of a meter. If the number
//! grows they roll up, if it falls they roll down, so the direction says what happened. Changed
//! again on the way, as under a finger, each digit goes on from where it is.
//!
//! `Turn` in roll.rs uses this by itself wherever two texts differ only in their numbers.
use crate::water::{self, Feel, Spring};
use std::ops::Range;

/// Units, and what each place before them takes longer: the big digits are heavier.
const FEEL: Feel = (0.3, 0.02);
const HEAVIER: f64 = 0.035;
/// A digit that is no longer there is out of the way soon.
const LEAVES: Feel = (0.12, 0.0);
/// Longer texts are not worth the letters.
const LONG: usize = 40;

/// What a character of a number is: which number of the text, its place (0 the units, 1 the tens,
/// -1 the first decimal), and whether it only separates.
type Place = (usize, i32, bool);
#[derive(Clone, Debug)]
pub struct Cell {
    pub at: Range<usize>,
    pub place: Place,
    /** Where its digit is: 3.4 is between a 3 and a 4. */
    pub spin: Option<Spring>,
    pub seen: Spring,
    /** How far it has risen on its way out. */
    pub rise: Spring,
}
/// A character that the new text does not have, on its way out. It goes along with the units of its number.
#[derive(Clone, Debug)]
pub struct Gone {
    /** Its place in `text`. */
    pub cell: Cell,
    /// The old text from it to the units, or from the units to it, and where in that the units are.
    pub text: String,
    pub unit: usize,
}
#[derive(Clone, Debug)]
pub struct Digits {
    pub cells: Vec<Cell>,
    /// The texts between the numbers, which both share.
    pub words: Vec<Range<usize>>,
    /// The characters that the new text does not have, also those of a text before the last.
    pub gone: Vec<Gone>,
    /// The number that has got longer or shorter, if one has.
    pub longer: usize,
    /// By how many digits and separators the old text was longer there, at the left of the units and
    /// at the right. It goes to 0, and what stands beside them moves along.
    pub by: [Spring; 4],
}

/// The numbers in a text: a digit, and digits and separators up to the last digit.
fn numbers(t: &str) -> Vec<Range<usize>> {
    let (mut out, mut last): (Vec<Range<usize>>, usize) = (vec![], usize::MAX);
    for (i, c) in t.char_indices() {
        if c.is_ascii_digit() {
            match out.last_mut() {
                Some(r) if last == r.end || r.end == i => r.end = i + 1,
                _ => out.push(i..i + 1),
            }
            last = usize::MAX;
        }
        // One separator between two digits belongs to the number.
        else if ".,'\u{2009}".contains(c) && out.last().is_some_and(|r| r.end == i) {
            last = i;
        } else {
            last = usize::MAX;
        }
    }
    out
}
fn cells(t: &str, comma: bool) -> Vec<(Range<usize>, Place, Option<u8>)> {
    let mut out = vec![];
    for (n, r) in numbers(t).into_iter().enumerate() {
        let s = &t[r.clone()];
        let point = s.rfind(if comma { ',' } else { '.' }).unwrap_or(s.len());
        let mut place = s[..point].bytes().filter(u8::is_ascii_digit).count() as i32;
        for (i, c) in s.char_indices() {
            let digit = c.is_ascii_digit();
            if digit {
                place -= 1;
            }
            out.push((r.start + i..r.start + i + c.len_utf8(), (n, place, !digit), digit.then(|| c as u8 - b'0')));
        }
    }
    out
}
fn between(t: &str) -> Vec<Range<usize>> {
    let (mut from, mut out) = (0, vec![]);
    for r in numbers(t) {
        out.push(from..r.start);
        from = r.end;
    }
    out.push(from..t.len());
    out
}
/// How many digits and separators each number has before its decimals, and behind.
fn sizes(all: &[(Range<usize>, Place, Option<u8>)], n: usize) -> [f64; 4] {
    let count = |f: &dyn Fn(&Place) -> bool| all.iter().filter(|c| c.1.0 == n && f(&c.1)).count() as f64;
    [count(&|p| p.1 >= 0 && !p.2), count(&|p| p.1 > 0 && p.2), count(&|p| p.1 < 0 && !p.2), count(&|p| p.1 <= 0 && p.2)]
}

impl Digits {
    /// From one text to another. None if more than numbers differ. `was`: how the last change
    /// is getting on. `comma`: it stands before the decimals.
    pub fn new(old: &str, new: &str, comma: bool, was: Option<&Digits>) -> Option<Digits> {
        if old.len().max(new.len()) > LONG {
            return None;
        }
        let (a, b) = (cells(old, comma), cells(new, comma));
        let (x, y) = (between(old), between(new));
        if b.is_empty() || x.len() != y.len() || x.iter().zip(&y).any(|(x, y)| old[x.clone()] != new[y.clone()]) {
            return None;
        }
        let other: Vec<usize> = (0..x.len() - 1).filter(|n| sizes(&a, *n) != sizes(&b, *n)).collect();
        if other.len() > 1 {
            return None;
        }
        let longer = other.first().copied().unwrap_or_else(|| was.map_or(0, |w| w.longer));
        // Two numbers cannot both be on their way to another length: what is seen would leap.
        if was.is_some_and(|w| w.longer != longer && w.by.iter().any(|b| b.value.abs() > 0.02)) {
            return None;
        }
        let still = |v: f64, feel| Spring::new(v, feel, 0.004);
        let (s, t) = (sizes(&a, longer), sizes(&b, longer));
        let by = std::array::from_fn(|i| {
            let mut p = still(was.filter(|w| w.longer == longer).map_or(0.0, |w| w.by[i].value) + s[i] - t[i], FEEL);
            if let Some(w) = was.filter(|w| w.longer == longer) {
                p.velocity = w.by[i].velocity;
            }
            p.go(0.0);
            p
        });
        // What each number is, to see whether it grows. Only the first digit that differs counts.
        let up = |n: usize| {
            let first = |all: &[(Range<usize>, Place, Option<u8>)]| {
                let mut v: Vec<(i32, u8)> = all
                    .iter()
                    .filter(|c| c.1.0 == n)
                    .filter_map(|c| Some((c.1.1, c.2?)))
                    .skip_while(|c| c.1 == 0 && c.0 > 0)
                    .collect();
                v.sort_by_key(|c| -c.0);
                v
            };
            first(&b) >= first(&a)
        };
        let ups: Vec<bool> = (0..x.len() - 1).map(up).collect();
        let cells = b
            .iter()
            .map(|(at, place, digit)| {
                let had = a.iter().find(|c| c.1 == *place);
                let before = was.and_then(|w| {
                    let gone = || w.gone.iter().map(|g| &g.cell).find(|c| c.place == *place);
                    if had.is_some() { w.cells.iter().find(|c| c.place == *place) } else { gone() }
                });
                let feel = (FEEL.0 + HEAVIER * place.1.clamp(0, 4) as f64, FEEL.1);
                let up = ups[place.0];
                let spin = digit.map(|d| {
                    let d = d as f64;
                    let mut s = before
                        .and_then(|c| c.spin)
                        .unwrap_or_else(|| still(had.and_then(|c| c.2).map_or(d, |o| o as f64), feel));
                    s.feel = feel;
                    let on = (d - s.goal).rem_euclid(10.0);
                    s.go(s.goal
                        + if on == 0.0 {
                            0.0
                        } else if up {
                            on
                        } else {
                            on - 10.0
                        });
                    // Whole turns are left out where nobody could count them.
                    while (s.goal - s.value).abs() > 12.0 {
                        s.value += 10.0 * (s.goal - s.value).signum();
                    }
                    s
                });
                let mut seen = before.map_or_else(|| still(if had.is_some() { 1.0 } else { 0.0 }, FEEL), |c| c.seen);
                seen.feel = FEEL;
                seen.go(1.0);
                let mut rise = before.map_or_else(|| still(0.0, water::SNAP), |c| c.rise);
                rise.go(0.0);
                Cell { at: at.clone(), place: *place, spin, seen, rise }
            })
            .collect();
        let stays = |place: &Place| b.iter().any(|d| d.1 == *place);
        let mut gone: Vec<Gone> =
            was.map_or(vec![], |w| w.gone.iter().filter(|g| !stays(&g.cell.place)).cloned().collect());
        for (at, place, digit) in a.iter().filter(|c| !stays(&c.1)) {
            let Some(unit) = a.iter().find(|c| c.1 == (place.0, 0, false)).map(|c| c.0.clone()) else { continue };
            let from = at.start.min(unit.start);
            let mut cell =
                was.and_then(|w| w.cells.iter().find(|c| c.place == *place)).cloned().unwrap_or_else(|| Cell {
                    at: at.clone(),
                    place: *place,
                    spin: digit.map(|d| still(d as f64, FEEL)),
                    seen: still(1.0, FEEL),
                    rise: still(0.0, water::SNAP),
                });
            cell.at = at.start - from..at.end - from;
            cell.seen.feel = LEAVES;
            cell.seen.go(0.0);
            cell.rise.go(1.0);
            // One that comes from an earlier text at the same place has gone on in this one.
            gone.retain(|g| g.cell.place != *place);
            gone.push(Gone { cell, text: old[from..at.end.max(unit.end)].into(), unit: unit.start - from });
        }
        Some(Digits { cells, words: y.into_iter().filter(|r| !r.is_empty()).collect(), gone, longer, by })
    }
    fn springs(&mut self) -> impl Iterator<Item = &mut Spring> {
        let all = self.cells.iter_mut().chain(self.gone.iter_mut().map(|g| &mut g.cell));
        all.flat_map(|c| c.spin.iter_mut().chain([&mut c.seen, &mut c.rise])).chain(&mut self.by)
    }
    pub fn tick(&mut self, dt: f64) {
        for s in self.springs() {
            s.tick(dt);
        }
        self.gone.retain(|g| g.cell.seen.value > 0.0);
    }
    pub fn still(&self) -> bool {
        self.gone.is_empty()
            && self.cells.iter().all(|c| c.seen.still() && c.rise.still() && c.spin.is_none_or(|s| s.still()))
            && self.by.iter().all(Spring::still)
    }
    /// How far something is from its place, in the widths of a digit and of a separator. `right`: the
    /// text ends at a fixed place, and otherwise it begins there.
    pub fn off(&self, at: usize, right: bool, digit: f32, point: f32) -> f32 {
        let b = self.by.each_ref().map(|s| s.value as f32);
        let (left, behind) = (b[0] * digit + b[1] * point, b[2] * digit + b[3] * point);
        let (mut first, mut last) = (usize::MAX, 0);
        for c in self.cells.iter().filter(|c| c.place.0 == self.longer) {
            first = first.min(c.at.start);
            last = c.at.end;
        }
        match (right, at < first, at >= last) {
            (true, true, _) => -left - behind,
            (true, _, true) => 0.0,
            (true, ..) => -behind,
            (false, true, _) => 0.0,
            (false, _, true) => left + behind,
            (false, ..) => left,
        }
    }
}
/// The digit that is there, the one coming from below, and how far it has come.
pub fn faces(s: &Spring) -> (u8, u8, f32) {
    // It gives a little past its goal, but never shows the next digit for that.
    let v = s.value.clamp(s.goal.min(s.value.round()) - 0.12, s.goal.max(s.value.round()) + 0.12);
    let low = (v + 0.0005).floor();
    // Slower where a digit stands straight: the end of a spring is long, and a number whose digits
    // stand a pixel apart for a quarter of a second looks badly set.
    let on = (v - low).clamp(0.0, 1.0);
    (low.rem_euclid(10.0) as u8, (low + 1.0).rem_euclid(10.0) as u8, (on * on * (3.0 - 2.0 * on)) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn goals(d: &Digits) -> Vec<(i32, f64, f64)> {
        d.cells.iter().filter_map(|c| c.spin.map(|s| (c.place.1, s.value, s.goal))).collect()
    }
    #[test]
    fn digits_know_their_place() {
        let d = Digits::new("285.00 EUR", "1\u{2009}380.50 EUR", false, None).unwrap();
        assert_eq!(
            goals(&d),
            [(3, 1.0, 1.0), (2, 2.0, 3.0), (1, 8.0, 8.0), (0, 5.0, 10.0), (-1, 0.0, 5.0), (-2, 0.0, 0.0)]
        );
        assert_eq!((d.by[0].value, d.by[1].value, d.by[2].value), (-1.0, -1.0, 0.0));
        // Falling, they go down.
        assert_eq!(
            goals(&Digits::new("290", "289", false, None).unwrap()),
            [(2, 2.0, 2.0), (1, 9.0, 8.0), (0, 0.0, -1.0)]
        );
        // With a comma before the decimals.
        assert_eq!(goals(&Digits::new("1.234,5", "1.234,6", true, None).unwrap()).last(), Some(&(-1, 5.0, 6.0)));
        assert_eq!(Digits::new("9", "10", false, None).unwrap().gone.len(), 0);
        assert_eq!(Digits::new("10.5 m", "9 m", false, None).unwrap().gone.len(), 3);
        // Several numbers, of which one gets longer.
        assert!(Digits::new("1 h 5 min", "1 h 10 min", false, None).is_some());
        for (a, b) in [("5 km", "5 kg"), ("9 h 5 min", "10 h 10 min"), ("-5", "5"), ("Monday", "Tuesday"), ("", "4")] {
            assert!(Digits::new(a, b, false, None).is_none(), "{a} {b}");
        }
    }
    /// How far each character is to the left of where the number ends, in digits, and how well it is seen.
    fn places(d: &Digits) -> Vec<(Place, f64, f64)> {
        let behind = d.by[2].value + d.by[3].value;
        let from = |c: &Cell, all: f64| (c.place, all + behind, c.seen.value);
        let last = d.cells.last().unwrap().at.end;
        let unit = d.cells.iter().find(|c| c.place == (0, 0, false)).unwrap().at.start;
        let mut all: Vec<_> = d.cells.iter().map(|c| from(c, (last - c.at.start) as f64)).collect();
        all.extend(d.gone.iter().map(|g| from(&g.cell, (last - unit) as f64 + g.unit as f64 - g.cell.at.start as f64)));
        all
    }
    #[test]
    fn changed_halfway_nothing_leaps_and_nothing_lies_on_another() {
        let texts = ["6.4", "64", "173.97", "64", "6.4", "1064.5", "9", "64.00"];
        for frames in [1, 2, 3, 5, 9] {
            let mut d: Option<Digits> = None;
            for w in texts.windows(2) {
                let new = Digits::new(w[0], w[1], false, d.as_ref()).unwrap();
                if let Some(d) = &d {
                    let now = places(&new);
                    for (place, x, seen) in places(d) {
                        let same = now.iter().find(|n| n.0 == place).unwrap_or_else(|| panic!("{place:?} is lost"));
                        assert!(
                            (same.1 - x).abs() < 1e-6 && (same.2 - seen).abs() < 1e-6,
                            "{w:?} {place:?}: {x} {same:?}"
                        );
                    }
                }
                let mut new = new;
                for _ in 0..frames {
                    new.tick(1.0 / 60.0);
                    let all = places(&new);
                    for (i, a) in all.iter().enumerate() {
                        assert!(all[..i].iter().all(|b| (a.1 - b.1).abs() > 0.99), "{w:?}: {all:?}");
                    }
                }
                d = Some(new);
            }
        }
    }
    #[test]
    fn dragged_it_goes_on_from_where_it_is() {
        let mut d = Digits::new("100", "101", false, None).unwrap();
        let mut last = d.cells[2].spin.unwrap().value;
        for n in 102..260 {
            d.tick(1.0 / 60.0);
            let (a, b) = (n - 1, n);
            let new = Digits::new(&a.to_string(), &b.to_string(), false, Some(&d)).unwrap();
            assert_eq!(new.cells[2].spin.unwrap().value, d.cells[2].spin.unwrap().value);
            d = new;
            let v = d.cells[2].spin.unwrap().value;
            assert!(v >= last, "it went back");
            last = v;
        }
        for _ in 0..90 {
            d.tick(1.0 / 60.0);
        }
        assert!(d.still());
        assert_eq!(d.cells.iter().map(|c| faces(&c.spin.unwrap()).0).collect::<Vec<_>>(), [2, 5, 9]);
    }
}
