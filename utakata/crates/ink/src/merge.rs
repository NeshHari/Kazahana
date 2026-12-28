//! The difference between two texts as small edits, and how to swap the order of two changes.
use crate::{past::Turn, text::Change};
use std::{collections::HashMap, hash::Hash, ops::Range};
use unicode_segmentation::UnicodeSegmentation;

/// Swaps two changes: `a` was done first and `b` after it; the result does the same with `b` first.
/// `None` if they touch each other.
pub(crate) fn pass(a: &[Change], b: &[Change]) -> Option<(Turn, Turn)> {
    let (mut first, mut second) = (Vec::with_capacity(b.len()), Vec::with_capacity(a.len()));
    // How much longer the changes of `a` and of `b` have made the text so far.
    let (mut i, mut j, mut by_a, mut by_b) = (0, 0, 0isize, 0isize);
    let shift = |p: usize, by: isize| (p as isize + by) as usize;
    while i < a.len() || j < b.len() {
        let a_now = a.get(i).map(|c| {
            let s = shift(c.at, by_a);
            s..s + c.new.len()
        });
        let b_now = b.get(j).map(Change::range);
        let a_first = match (&a_now, &b_now) {
            (Some(x), Some(y)) if x.end < y.start => true,
            (Some(x), Some(y)) if y.end < x.start => false,
            (Some(_), Some(_)) => return None,
            (x, _) => x.is_some(),
        };
        if a_first {
            let c = &a[i];
            second.push(Change { at: shift(c.at, by_b), ..c.clone() });
            by_a += c.new.len() as isize - c.old.len() as isize;
            i += 1;
        } else {
            let c = &b[j];
            first.push(Change { at: shift(c.at, -by_a), ..c.clone() });
            by_b += c.new.len() as isize - c.old.len() as isize;
            j += 1;
        }
    }
    Some((first, second))
}

type Pair = (Range<usize>, Range<usize>);

/// The shortest way from one sequence to the other (Myers), if it takes fewer than `most` steps.
fn shortest(a: &[u32], b: &[u32], most: usize) -> Option<Vec<Pair>> {
    let (n, m) = (a.len() as isize, b.len() as isize);
    let most = most.min(a.len() + b.len()) as isize;
    let off = most + 1;
    let mut far = vec![0isize; 2 * off as usize + 1];
    let mut trace = vec![];
    let mut steps = None;
    'all: for d in 0..=most {
        trace.push(far[(off - d) as usize..=(off + d) as usize].to_vec());
        for k in (-d..=d).step_by(2) {
            let i = (off + k) as usize;
            let mut x = if k == -d || (k != d && far[i - 1] < far[i + 1]) { far[i + 1] } else { far[i - 1] + 1 };
            while x < n && x - k < m && x >= 0 && x - k >= 0 && a[x as usize] == b[(x - k) as usize] {
                x += 1;
            }
            far[i] = x;
            if x >= n && x - k >= m {
                steps = Some(d);
                break 'all;
            }
        }
    }
    let (mut x, mut y) = (n, m);
    let mut out: Vec<Pair> = vec![];
    for d in (1..=steps?).rev() {
        // As it was before step d; it holds the diagonals -d to d.
        let was = |k: isize| trace[d as usize][(k + d) as usize];
        let k = x - y;
        let down = k == -d || (k != d && was(k - 1) < was(k + 1));
        let (px, py) = if down { (was(k + 1), was(k + 1) - k - 1) } else { (was(k - 1), was(k - 1) - k + 1) };
        let (ex, ey) = if down { (px, py + 1) } else { (px + 1, py) };
        let (r, s) = (px as usize..ex as usize, py as usize..ey as usize);
        match out.last_mut() {
            Some(l) if l.0.start == r.end && l.1.start == s.end => {
                l.0.start = r.start;
                l.1.start = s.start;
            }
            _ => out.push((r, s)),
        }
        (x, y) = (px, py);
    }
    out.reverse();
    Some(out)
}

/// Where two sequences differ. When the shortest way would take too long, they are split at the
/// items that occur exactly once on both sides.
fn differ(a: &[u32], b: &[u32], at: (usize, usize), out: &mut Vec<Pair>) {
    let head = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let tail = a[head..].iter().rev().zip(b[head..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (a, b, at) = (&a[head..a.len() - tail], &b[head..b.len() - tail], (at.0 + head, at.1 + head));
    if a.is_empty() && b.is_empty() {
        return;
    }
    if !a.is_empty() && !b.is_empty() {
        if let Some(found) = shortest(a, b, 300) {
            out.extend(found.into_iter().map(|(r, s)| (r.start + at.0..r.end + at.0, s.start + at.1..s.end + at.1)));
            return;
        }
        let same = once(a, b);
        if !same.is_empty() {
            let mut from = (0, 0);
            for (i, j) in same.into_iter().chain([(a.len(), b.len())]) {
                differ(&a[from.0..i], &b[from.1..j], (at.0 + from.0, at.1 + from.1), out);
                from = (i + 1, j + 1);
            }
            return;
        }
    }
    out.push((at.0..at.0 + a.len(), at.1..at.1 + b.len()));
}

/// Pairs of items that occur exactly once on both sides, as many as are in the same order.
fn once(a: &[u32], b: &[u32]) -> Vec<(usize, usize)> {
    let mut seen: HashMap<u32, (usize, usize, usize, usize)> = HashMap::new();
    for (i, x) in a.iter().enumerate() {
        let e = seen.entry(*x).or_default();
        e.0 += 1;
        e.2 = i;
    }
    for (i, x) in b.iter().enumerate() {
        if let Some(e) = seen.get_mut(x) {
            e.1 += 1;
            e.3 = i;
        }
    }
    let mut all: Vec<_> = seen.values().filter(|e| e.0 == 1 && e.1 == 1).map(|e| (e.2, e.3)).collect();
    all.sort();
    // The longest increasing subsequence.
    let (mut ends, mut came): (Vec<usize>, Vec<Option<usize>>) = (vec![], vec![None; all.len()]);
    for i in 0..all.len() {
        let p = ends.partition_point(|e| all[*e].1 < all[i].1);
        came[i] = p.checked_sub(1).map(|p| ends[p]);
        if p == ends.len() { ends.push(i) } else { ends[p] = i }
    }
    let (mut out, mut at) = (vec![], ends.last().copied());
    while let Some(i) = at {
        out.push(all[i]);
        at = came[i];
    }
    out.reverse();
    out
}

fn names<'a, T: Hash + Eq + ?Sized>(rows: [&[&'a T]; 2]) -> [Vec<u32>; 2] {
    let mut known: HashMap<&'a T, u32> = HashMap::new();
    rows.map(|r| {
        r.iter()
            .map(|x| {
                let n = known.len() as u32;
                *known.entry(x).or_insert(n)
            })
            .collect()
    })
}

fn same_bytes(a: impl Iterator<Item = (u8, u8)>) -> usize {
    let mut a = a;
    let mut n = 0;
    while a.next().is_some_and(|(x, y)| x == y) {
        n += 1;
    }
    n
}

/// The length of the common start and end, each cut back to the nearest `up_to`.
fn ends(a: &str, b: &str, up_to: u8) -> (usize, usize) {
    let (x, y) = (a.as_bytes(), b.as_bytes());
    let big = x.chunks(4096).zip(y.chunks(4096)).take_while(|(p, q)| p.len() == 4096 && p == q).count() * 4096;
    let head = big + same_bytes(x[big..].iter().copied().zip(y[big..].iter().copied()));
    let head = memchr::memrchr(up_to, &x[..head]).map_or(0, |i| i + 1);
    let (xr, yr) = (&x[head..], &y[head..]);
    let big = xr.rchunks(4096).zip(yr.rchunks(4096)).take_while(|(p, q)| p.len() == 4096 && p == q).count() * 4096;
    let tail =
        big + same_bytes(xr[..xr.len() - big].iter().rev().copied().zip(yr[..yr.len() - big].iter().rev().copied()));
    (head, memchr::memchr(up_to, &x[x.len() - tail..]).map_or(0, |i| tail - i - 1))
}

/// The changes that turn `a` into `b`: whole lines where lines came or went, words where a line was
/// changed.
pub(crate) fn difference(a: &str, b: &str) -> Turn {
    if a == b {
        return vec![];
    }
    // The common start and end, in whole lines.
    let (head, tail) = ends(a, b, b'\n');
    let (am, bm) = (&a[head..a.len() - tail], &b[head..b.len() - tail]);

    let (al, bl): (Vec<&str>, Vec<&str>) = (am.split_inclusive('\n').collect(), bm.split_inclusive('\n').collect());
    let [an, bn] = names([&al, &bl]);
    let mut pairs = vec![];
    differ(&an, &bn, (0, 0), &mut pairs);
    let starts = |rows: &[&str], from: usize| {
        let mut p = from;
        let mut s = vec![p];
        for r in rows {
            p += r.len();
            s.push(p);
        }
        s
    };
    let (sa, sb) = (starts(&al, head), starts(&bl, head));
    let mut out = vec![];
    for (r, s) in pairs {
        let (mut from, mut old, mut new) = (sa[r.start], &a[sa[r.start]..sa[r.end]], &b[sb[s.start]..sb[s.end]]);
        if old.len().min(new.len()) > 4096 {
            // In very long lines only what differs is taken apart.
            let (head, tail) = ends(old, new, b' ');
            (from, old, new) = (from + head, &old[head..old.len() - tail], &new[head..new.len() - tail]);
        }
        if old.is_empty() || new.is_empty() {
            out.push(Change { at: from, old: old.into(), new: new.into() });
            continue;
        }
        let (aw, bw): (Vec<&str>, Vec<&str>) = (old.split_word_bounds().collect(), new.split_word_bounds().collect());
        let [an, bn] = names([&aw, &bw]);
        let mut words = vec![];
        differ(&an, &bn, (0, 0), &mut words);
        let (wa, wb) = (starts(&aw, 0), starts(&bw, 0));
        for (r, s) in words {
            out.push(Change {
                at: from + wa[r.start],
                old: old[wa[r.start]..wa[r.end]].into(),
                new: new[wb[s.start]..wb[s.end]].into(),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{rand::Rand, text::Text};
    fn done(a: &str, t: &[Change]) -> String {
        let mut x = Text::new(a);
        x.change(t);
        x.as_str().into()
    }
    #[test]
    fn small_edits() {
        let (a, b) = ("one\ntwo words here\nthree\nfour\n", "zero\none\ntwo other here\nthree\nfour\nfive");
        let d = difference(a, b);
        assert_eq!(done(a, &d), b);
        let said: Vec<_> = d.iter().map(|c| (c.old.as_str(), c.new.as_str())).collect();
        assert_eq!(said, [("", "zero\n"), ("words", "other"), ("", "five")]);
    }
    #[test]
    fn any_two_texts() {
        let (mut r, mut seen_long) = (Rand(7), false);
        for round in 0..20_000 {
            let many = if round % 200 == 0 { 900 } else { 12 };
            // Now and then lines that are very long.
            let long = round % 400 == 0;
            let (many, br) = if long { (2500, " ") } else { (many, "\n") };
            let make = |r: &mut Rand| {
                (0..r.to(many))
                    .map(|_| {
                        *r.of(&[
                            "a",
                            "b",
                            " ",
                            br,
                            br,
                            "é",
                            "🇦🇹",
                            "word",
                            "1. ",
                            "\u{301}",
                            if long { "many words in one line" } else { "" },
                        ])
                    })
                    .collect::<String>()
            };
            let a = make(&mut r);
            let b = if r.to(3) == 0 {
                make(&mut r)
            } else {
                let mut p = r.to(a.len() + 1);
                while !a.is_char_boundary(p) {
                    p -= 1;
                }
                format!("{}{}{}", &a[..p], make(&mut r), &a[p..])
            };
            let d = difference(&a, &b);
            seen_long |= long && a.len().min(b.len()) > 4096;
            assert_eq!(done(&a, &d), b, "{a:?}");
            assert!(d.iter().all(|c| c.old != c.new));
        }
        assert!(seen_long);
    }
    #[test]
    fn passing_by() {
        let a = [Change { at: 2, old: "".into(), new: "XX".into() }];
        let b =
            [Change { at: 0, old: "a".into(), new: "".into() }, Change { at: 6, old: "e".into(), new: "EE".into() }];
        let start = "abcdefg";
        let (first, second) = pass(&a, &b).unwrap();
        assert_eq!(done(&done(start, &a), &b), done(&done(start, &first), &second));
        assert_eq!(pass(&a, &[Change { at: 4, old: "".into(), new: "!".into() }]), None);
    }
}
