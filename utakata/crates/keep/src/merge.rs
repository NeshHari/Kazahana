//! The difference between two texts, and one text out of two that were changed apart. A line that
//! anybody wrote is always in the result.
use std::{collections::HashMap, ops::Range};

/// These old lines became these new lines.
#[derive(Clone, Debug, PartialEq)]
pub struct Hunk {
    pub old: Range<usize>,
    pub new: Range<usize>,
}

/// The equal lines, in order.
fn same(
    a: &[&str],
    b: &[&str],
    mut from: (usize, usize),
    mut to: (usize, usize),
    deep: usize,
    out: &mut Vec<(usize, usize)>,
) {
    while from.0 < to.0 && from.1 < to.1 && a[from.0] == b[from.1] {
        out.push(from);
        from = (from.0 + 1, from.1 + 1)
    }
    let end = to;
    while from.0 < to.0 && from.1 < to.1 && a[to.0 - 1] == b[to.1 - 1] {
        to = (to.0 - 1, to.1 - 1)
    }
    let (n, m) = (to.0 - from.0, to.1 - from.1);
    if n > 0 && m > 0 && deep < 64 {
        // Lines that occur once on both sides hold the rest together.
        let mut seen: HashMap<&str, (u32, usize, u32, usize)> = HashMap::new();
        for (i, l) in (from.0..).zip(&a[from.0..to.0]) {
            let s = seen.entry(l).or_default();
            s.0 += 1;
            s.1 = i
        }
        for (i, l) in (from.1..).zip(&b[from.1..to.1]) {
            if let Some(s) = seen.get_mut(l) {
                s.2 += 1;
                s.3 = i
            }
        }
        let mut once: Vec<_> = seen.values().filter(|s| s.0 == 1 && s.2 == 1).map(|s| (s.1, s.3)).collect();
        once.sort_unstable();
        let once = rising(&once);
        if !once.is_empty() {
            let mut at = from;
            for o in once {
                same(a, b, at, o, deep + 1, out);
                out.push(o);
                at = (o.0 + 1, o.1 + 1);
            }
            same(a, b, at, to, deep + 1, out);
        } else if n * m <= 250_000 {
            longest(a, b, from, to, out);
        }
    }
    out.extend((0..end.0 - to.0).map(|i| (to.0 + i, to.1 + i)));
}

/// The longest increasing subsequence.
fn rising(all: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let (mut tops, mut before) = (Vec::<usize>::new(), vec![usize::MAX; all.len()]);
    for (i, p) in all.iter().enumerate() {
        let k = tops.partition_point(|t| all[*t].1 < p.1);
        if k > 0 {
            before[i] = tops[k - 1]
        }
        if k == tops.len() { tops.push(i) } else { tops[k] = i }
    }
    let (mut out, mut at) = (vec![], tops.last().copied().unwrap_or(usize::MAX));
    while at != usize::MAX {
        out.push(all[at]);
        at = before[at]
    }
    out.reverse();
    out
}

fn longest(a: &[&str], b: &[&str], from: (usize, usize), to: (usize, usize), out: &mut Vec<(usize, usize)>) {
    let (n, m) = (to.0 - from.0, to.1 - from.1);
    let mut best = vec![0u32; (n + 1) * (m + 1)];
    let at = |i: usize, j: usize| i * (m + 1) + j;
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            best[at(i, j)] = if a[from.0 + i] == b[from.1 + j] {
                best[at(i + 1, j + 1)] + 1
            } else {
                best[at(i + 1, j)].max(best[at(i, j + 1)])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        if a[from.0 + i] == b[from.1 + j] {
            out.push((from.0 + i, from.1 + j));
            i += 1;
            j += 1
        } else if best[at(i + 1, j)] >= best[at(i, j + 1)] {
            i += 1
        } else {
            j += 1
        }
    }
}

pub fn diff(a: &[&str], b: &[&str]) -> Vec<Hunk> {
    let mut pairs = vec![];
    same(a, b, (0, 0), (a.len(), b.len()), 0, &mut pairs);
    pairs.push((a.len(), b.len()));
    let (mut out, mut at) = (vec![], (0, 0));
    for p in pairs {
        if p != at {
            out.push(Hunk { old: at.0..p.0, new: at.1..p.1 })
        }
        at = (p.0 + 1, p.1 + 1);
    }
    out
}

fn lines(text: &str) -> Vec<&str> {
    if text.is_empty() { vec![] } else { text.split('\n').collect() }
}

/// Both, one after the other, with common lines only once, even if they are in another order.
fn both<'a>(x: &[&'a str], y: &[&'a str], out: &mut Vec<&'a str>) {
    if x.is_empty() || y.is_empty() {
        out.extend(x);
        out.extend(y);
        return;
    }
    let mut more: HashMap<&str, i64> = HashMap::new();
    for l in y {
        *more.entry(l).or_default() += 1
    }
    for l in x {
        *more.entry(l).or_default() -= 1
    }
    let mut at = 0;
    for h in diff(x, y) {
        out.extend(&x[at..h.old.end]);
        for l in &y[h.new] {
            if l.trim().is_empty() {
                out.push(l);
                continue;
            }
            if let Some(n) = more.get_mut(l)
                && *n > 0
            {
                *n -= 1;
                out.push(l)
            }
        }
        at = h.old.end;
    }
    out.extend(&x[at..]);
}

/// The lines one side added here that the other has not added yet; `by` counts up for one side and
/// down for the other. If only blank lines are left, they are dropped as well.
fn not_yet<'a>(new: &[&'a str], by: i64, open: &mut HashMap<&'a str, i64>) -> Vec<&'a str> {
    let left: Vec<&str> = new
        .iter()
        .filter(|l| {
            l.trim().is_empty()
                || match open.get_mut(**l) {
                    Some(n) if *n * by < 0 => {
                        *n += by;
                        false
                    }
                    _ => true,
                }
        })
        .copied()
        .collect();
    if left.len() < new.len() && left.iter().all(|l| l.trim().is_empty()) { vec![] } else { left }
}

/// `ours` and `theirs` both began as `base`. A line one side deleted is gone, a line one side added
/// is there, and a line that both changed is there twice. The order of the two does not matter:
/// machines that each join them alone get the same result, or they would go on joining for ever.
pub fn merge(base: &str, ours: &str, theirs: &str) -> String {
    if ours == theirs || base == theirs {
        return ours.into();
    }
    if base == ours {
        return theirs.into();
    }
    let (ours, theirs) = if ours <= theirs { (ours, theirs) } else { (theirs, ours) };
    let (b, o, t) = (lines(base), lines(ours), lines(theirs));
    let (ho, ht) = (diff(&b, &o), diff(&b, &t));
    let (mut io, mut it) = (ho.iter().peekable(), ht.iter().peekable());
    let (mut gone_o, mut gone_t) = (0, 0);
    let mut out = vec![];
    // Lines added since the last line that both left alone.
    let mut open = HashMap::new();
    for i in 0..=b.len() {
        let new = |it: &mut std::iter::Peekable<std::slice::Iter<Hunk>>, gone: &mut usize| match it
            .next_if(|h| h.old.start == i)
        {
            Some(h) => {
                *gone = h.old.end;
                h.new.clone()
            }
            None => 0..0,
        };
        let (x, y) = (new(&mut io, &mut gone_o), new(&mut it, &mut gone_t));
        let (x, y) = (not_yet(&o[x], 1, &mut open), not_yet(&t[y], -1, &mut open));
        for (l, by) in x.iter().map(|l| (*l, 1)).chain(y.iter().map(|l| (*l, -1))) {
            *open.entry(l).or_default() += by
        }
        both(&x, &y, &mut out);
        if i < b.len() && i >= gone_o && i >= gone_t {
            out.push(b[i]);
            open.clear()
        }
    }
    out.join("\n")
}

/// The length of the common start and end.
pub fn span(a: &str, b: &str) -> (usize, usize) {
    let (x, y) = (a.as_bytes(), b.as_bytes());
    let most = x.len().min(y.len());
    let run = |at: &dyn Fn(usize) -> bool, whole: &dyn Fn(usize, usize) -> bool, most: usize| {
        let mut n = 0;
        while n + 4096 <= most && whole(n, n + 4096) {
            n += 4096
        }
        while n < most && at(n) {
            n += 1
        }
        n
    };
    let mut from = run(&|i| x[i] == y[i], &|i, j| x[i..j] == y[i..j], most);
    while !a.is_char_boundary(from) || !b.is_char_boundary(from) {
        from -= 1
    }
    let (n, m) = (x.len(), y.len());
    let mut end = run(&|i| x[n - 1 - i] == y[m - 1 - i], &|i, j| x[n - j..n - i] == y[m - j..m - i], most - from);
    while !a.is_char_boundary(n - end) || !b.is_char_boundary(m - end) {
        end -= 1
    }
    (from, end)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chance::Chance;

    #[test]
    fn merges() {
        let m = merge;
        assert_eq!(m("a\nb\nc\n", "a\nB\nc\n", "a\nb\nC\n"), "a\nB\nC\n");
        assert_eq!(m("a\nb", "a\nb\nx", "a\nb\ny"), "a\nb\nx\ny");
        assert_eq!(m("a\nb\nc", "a\nb1\nc", "a\nb2\nc"), "a\nb1\nb2\nc");
        assert_eq!(m("a\nb\nc", "a\nc", "a\nb2\nc"), "a\nb2\nc");
        assert_eq!(m("a", "", "a\nb"), "b");
        assert_eq!(m("", "x\ny", "x\nz"), "x\ny\nz");
        assert_eq!(m("", "x\ny", "y\nx").matches('x').count(), 1);
        assert_eq!(m("a\n", "a\nx\n", "a\nx\n"), "a\nx\n");
        assert_eq!(m("a\nb\nc\nd", "a\nc\nd", "a\nb\nc"), "a\nc");
    }

    /// One only wrote a line, the other also changed what stands beside it.
    #[test]
    fn what_both_wrote_is_there_once() {
        let same = |base: &str, ours: &str, theirs: &str, want: &str| {
            assert_eq!(merge(base, ours, theirs), want);
            assert_eq!(merge(base, theirs, ours), want);
        };
        same("Title\nEnd", "Title\nCall Jo\nEnd", "New title\nCall Jo\nEnd", "New title\nCall Jo\nEnd");
        same("Title\nEnd", "Title\nCall Jo\nEnd", "Title\nCall Jo\nNew end", "Title\nCall Jo\nNew end");
        same("Title\nEnd", "Title\n\nCall Jo\nEnd", "New title\n\nCall Jo\nEnd", "New title\n\nCall Jo\nEnd");
        same("a\nb\nc", "a1\nCall Jo\nb\nc", "a\nCall Jo\nb2\nc", "a1\nCall Jo\nb2\nc");
        same("a\nb\nc", "x\nCall Jo\nc", "a\ny\nCall Jo\nc", "x\nCall Jo\ny\nc");
        // Only one wrote it more than once, or it stands elsewhere: both are kept as they are.
        same("Title\nEnd", "Title\nmilk\nmilk\nEnd", "New title\nmilk\nEnd", "New title\nmilk\nmilk\nEnd");
        same("a\nb\nc", "a\nmilk\nb\nc", "a\nb\nmilk\nc", "a\nmilk\nb\nmilk\nc");
        same("Title\nEnd", "Title\n\nCall Jo\nEnd", "New title\n\nmilk\nEnd", "New title\n\nmilk\n\nCall Jo\nEnd");
    }

    fn edit(c: &mut Chance, base: &[String], who: &str, n: &mut usize) -> (Vec<String>, Vec<String>, Vec<String>) {
        let (mut t, mut wrote, mut took) = (base.to_vec(), vec![], vec![]);
        for _ in 0..c.below(6) {
            let at = c.below(t.len() + 1);
            if c.below(3) == 0 && at < t.len() {
                took.push(t.remove(at))
            } else {
                *n += 1;
                let w = format!("{who}{n}");
                if c.below(2) == 0 && at < t.len() {
                    took.push(t[at].clone());
                    t[at] = w.clone()
                } else {
                    t.insert(at, w.clone())
                }
                wrote.push(w);
            }
        }
        wrote.retain(|w| t.contains(w));
        (t, wrote, took)
    }

    /// 20 000 pairs of random edits: all that was written is there, and what nobody took away.
    #[test]
    fn no_line_vanishes() {
        let mut c = Chance(1);
        let mut n = 0;
        for _ in 0..20_000 {
            // Some lines are there more than once, as empty ones are.
            let base: Vec<String> =
                (0..c.below(12)).map(|i| if c.below(4) == 0 { String::new() } else { format!("b{i}") }).collect();
            let (o, wo, to) = edit(&mut c, &base, "o", &mut n);
            let (t, wt, tt) = edit(&mut c, &base, "t", &mut n);
            let out = merge(&base.join("\n"), &o.join("\n"), &t.join("\n"));
            let has: Vec<&str> = out.split('\n').collect();
            for w in wo.iter().chain(&wt) {
                assert!(has.contains(&w.as_str()), "{w} is gone: {base:?} {o:?} {t:?} {has:?}")
            }
            for b in base.iter().filter(|b| !b.is_empty() && !to.contains(b) && !tt.contains(b)) {
                assert!(has.contains(&b.as_str()), "{b} is gone: {base:?} {o:?} {t:?} {has:?}")
            }
            assert_eq!(out, merge(&base.join("\n"), &t.join("\n"), &o.join("\n")));
            // Joined with either of the two again, or with both the other way round, it does not grow.
            for x in [&o, &t] {
                assert_eq!(
                    merge("", &out, &x.join("\n")).split('\n').filter(|l| !l.is_empty()).count(),
                    has.iter().filter(|l| !l.is_empty()).count().max(
                        x.iter().filter(|l| !l.is_empty()).count()
                            + has.iter().filter(|l| !l.is_empty() && !x.contains(&l.to_string())).count()
                    )
                )
            }
            for w in wo.iter().chain(&wt) {
                assert_eq!(has.iter().filter(|h| *h == w).count(), 1)
            }
        }
    }

    #[test]
    fn hunks_make_the_new_text() {
        let mut c = Chance(2);
        for _ in 0..5000 {
            let mut make = || (0..c.below(30)).map(|_| ["a", "b", "c", "d", "e", ""][c.below(6)]).collect::<Vec<_>>();
            let (a, b) = (make(), make());
            let (mut out, mut at) = (Vec::<&str>::new(), 0);
            for h in diff(&a, &b) {
                out.extend(&a[at..h.old.start]);
                out.extend(&b[h.new]);
                at = h.old.end
            }
            out.extend(&a[at..]);
            assert_eq!(out, b);
            let (x, y) = (a.join("é"), b.join("é"));
            let (from, end) = span(&x, &y);
            assert_eq!(format!("{}{}{}", &x[..from], &y[from..y.len() - end], &x[x.len() - end..]), y);
        }
    }
}
