//! Lists as Markdown writes them: bullets, numbers, boxes to tick, and what is nested below them.
use crate::{
    text::Change,
    walk::{line_after, line_end, line_start},
};
use std::{collections::HashMap, ops::Range};

/// How a list item begins. All positions are in the whole text.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Item {
    pub line: usize,
    /// Where the bullet or number is.
    pub point: usize,
    pub number: Option<(u64, char)>,
    /// Where the character in the box is, and whether it is ticked.
    pub tick: Option<(usize, bool)>,
    /// The width at which nested items begin.
    pub inner: usize,
    /// Where its words begin.
    pub head: usize,
}

pub(crate) fn indent(t: &str, line: usize) -> usize {
    t.as_bytes()[line..].iter().take_while(|b| matches!(b, b' ' | b'\t')).count()
}
/// The width of this white space: a tab counts as four.
pub(crate) fn width(s: &str) -> usize {
    s.bytes().fold(0, |w, b| if b == b'\t' { w / 4 * 4 + 4 } else { w + 1 })
}
pub(crate) fn blank(t: &str, line: usize) -> bool {
    t[line..line_end(t, line)].trim().is_empty()
}

pub(crate) fn item(t: &str, line: usize) -> Option<Item> {
    let end = line_end(t, line);
    let point = line + indent(t, line);
    let b = &t.as_bytes()[..end];
    let mut p = point;
    let mut number = None;
    let digits = b[p..].iter().take(10).take_while(|b| b.is_ascii_digit()).count();
    if (1..=9).contains(&digits) && matches!(b.get(p + digits), Some(b'.' | b')')) {
        number = Some((t[p..p + digits].parse().ok()?, b[p + digits] as char));
        p += digits + 1;
    } else if matches!(b.get(p), Some(b'-' | b'*' | b'+')) {
        p += 1;
    } else if t[p..end].starts_with('•') {
        p += '•'.len_utf8();
    }
    let bare = p == point;
    if !bare {
        if b.get(p) != Some(&b' ') {
            return None;
        }
        p += 1;
    }
    let inner = width(&t[line..point]) + if bare { 2 } else { t[point..p].chars().count() };
    let mut tick = None;
    if b.len() >= p + 3
        && b[p] == b'['
        && b[p + 2] == b']'
        && matches!(b[p + 1], b' ' | b'x' | b'X')
        && matches!(b.get(p + 3), None | Some(b' '))
    {
        tick = Some((p + 1, b[p + 1] != b' '));
        p = (p + 4).min(end);
    }
    (!bare || tick.is_some()).then_some(Item { line, point, number, tick, inner, head: p })
}

/// What a new item below it begins with, without the indent.
pub(crate) fn point_after(t: &str, i: &Item, number: Option<u64>) -> String {
    let mut s = match (i.number, number) {
        (Some((n, c)), to) => format!("{}{c} ", to.unwrap_or(n + 1)),
        _ => t[i.point..i.tick.map_or(i.head, |(p, _)| p - 1)].to_string(),
    };
    if i.tick.is_some() {
        s += "[ ] ";
    }
    s
}

fn wide(t: &str, line: usize) -> usize {
    width(&t[line..line + indent(t, line)])
}

/// The end of all that belongs to this line: everything below it that is indented further. Lines
/// outside of lists own nothing.
pub(crate) fn below(t: &str, line: usize) -> usize {
    if item(t, line).is_none() {
        return line_after(t, line);
    }
    deeper(t, line)
}
/// The same for any line.
pub(crate) fn deeper(t: &str, line: usize) -> usize {
    let mut end = line_after(t, line);
    let (mine, mut l) = (wide(t, line), end);
    while l < t.len() {
        let n = line_after(t, l);
        if blank(t, l) {
            l = n;
            continue;
        }
        if wide(t, l) <= mine {
            break;
        }
        (l, end) = (n, n);
    }
    end
}

/// The item before it in the same list, and the one after it.
pub(crate) fn sibling_before(t: &str, line: usize) -> Option<Item> {
    let (mine, mut l, mut gap) = (wide(t, line), line, 0);
    while l > 0 {
        l = line_start(t, l - 1);
        if blank(t, l) {
            gap += 1;
            if gap > 1 {
                return None;
            }
            continue;
        }
        let w = wide(t, l);
        if w > mine {
            gap = 0;
            continue;
        }
        return if w == mine { item(t, l) } else { None };
    }
    None
}
pub(crate) fn sibling_after(t: &str, line: usize) -> Option<Item> {
    let (mine, mut l, mut gap) = (wide(t, line), line_after(t, line), 0);
    while l < t.len() {
        if blank(t, l) {
            gap += 1;
            if gap > 1 {
                return None;
            }
        } else {
            let w = wide(t, l);
            if w == mine {
                return item(t, l);
            }
            if w < mine {
                return None;
            }
            gap = 0;
        }
        l = line_after(t, l);
    }
    None
}
/// The item it is nested under.
pub(crate) fn parent(t: &str, line: usize) -> Option<Item> {
    let (mine, mut l) = (wide(t, line), line);
    while l > 0 {
        l = line_start(t, l - 1);
        if !blank(t, l) && wide(t, l) < mine {
            if let Some(i) = item(t, l) {
                return Some(i);
            }
            if wide(t, l) == 0 {
                return None;
            }
        }
    }
    None
}

/// Where to renumber from.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Count {
    pub line: usize,
    /// The number this item gets; without it, one more than the item before it.
    pub first: Option<u64>,
    /// Up to there every number is renumbered; after it, a 1 begins a list of its own.
    pub until: usize,
}

/// Renumbers, changing only the numbers that are wrong. After `until` it stops at the first right
/// one, as the rest is right too.
pub(crate) fn count(t: &str, spots: &[Count]) -> Vec<Change> {
    let mut now: HashMap<usize, u64> = HashMap::new();
    let mut spots = spots.to_vec();
    spots.sort_by_key(|s| s.line);
    for s in spots {
        let Some(it) = (s.line < t.len()).then(|| item(t, s.line)).flatten() else { continue };
        let (Some((had, _)), read) = (it.number, |i: &Item, now: &HashMap<usize, u64>| {
            i.number.map(|n| now.get(&i.line).copied().unwrap_or(n.0))
        }) else {
            continue;
        };
        let before = sibling_before(t, it.line).and_then(|b| Some((read(&b, &now)?, b)));
        let mut want = match (s.first, &before) {
            (Some(n), _) => n,
            (None, None) => 1,
            // Some write 1. 1. 1. and let the renderer count.
            (None, Some((n, b))) if sibling_before(t, b.line).and_then(|c| read(&c, &now)) == Some(*n) => {
                if had != *n {
                    now.insert(it.line, *n);
                }
                continue;
            }
            (None, Some((n, _))) => n + 1,
        };
        now.insert(it.line, want);
        let mut line = it.line;
        while let Some(i) = sibling_after(t, line) {
            let Some(n) = read(&i, &now) else { break };
            want += 1;
            if i.line >= s.until && (n == want || n == 1) {
                break;
            }
            now.insert(i.line, want);
            line = i.line;
        }
    }
    let mut all: Vec<_> = now
        .into_iter()
        .filter_map(|(line, n)| {
            let i = item(t, line)?;
            let (had, _) = i.number?;
            let old = &t[i.point..i.point + t[i.point..].bytes().take_while(u8::is_ascii_digit).count()];
            (had != n).then(|| Change { at: i.point, old: old.into(), new: n.to_string() })
        })
        .collect();
    all.sort_by_key(|c| c.at);
    all
}

/// Every line that a selection touches; one that ends at the beginning of a line does not
/// touch that one.
pub(crate) fn lines(t: &str, r: Range<usize>) -> Vec<usize> {
    let mut l = line_start(t, r.start);
    let mut all = vec![l];
    loop {
        let n = line_after(t, l);
        if n >= r.end || n >= t.len() {
            return all;
        }
        all.push(n);
        l = n;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_is_a_point() {
        let head = |t: &str| item(t, 0).map(|i| (i.head, i.number.map(|n| n.0), i.tick.map(|t| t.1), i.inner));
        assert_eq!(head("- a"), Some((2, None, None, 2)));
        assert_eq!(head("  12. [x] a"), Some((10, Some(12), Some(true), 6)));
        assert_eq!(head("- [ ]"), Some((5, None, Some(false), 2)));
        assert_eq!(head("[ ] a"), Some((4, None, Some(false), 2)));
        for no in ["-a", "---", "3.5 kg", "**b**", "", "-", "1234567890. a", "[link] a", "word"] {
            assert_eq!(head(no), None, "{no}");
        }
    }
    #[test]
    fn who_belongs_to_whom() {
        let t = "- a\n  - b\n\n    more\n- c\n\n\n- d\nplain\n";
        assert_eq!(&t[..below(t, 0)], "- a\n  - b\n\n    more\n");
        assert_eq!(sibling_after(t, 0).unwrap().line, 20);
        assert_eq!(sibling_after(t, 20), None);
        assert_eq!(parent(t, 4).unwrap().line, 0);
        assert_eq!(lines(t, 0..4), [0]);
        assert_eq!(lines(t, 0..5), [0, 4]);
    }
}
