//! Steps through a text: whole characters, words, lines. Each looks only at what is near.
use memchr::{memchr, memrchr};
use std::ops::Range;
use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};

pub(crate) fn next(t: &str, p: usize) -> usize {
    let b = t.as_bytes();
    if p >= b.len() {
        return b.len();
    }
    if b[p] < 128 && b[p] != b'\r' && b.get(p + 1).is_none_or(|c| *c < 128) {
        return p + 1;
    }
    GraphemeCursor::new(p, t.len(), true).next_boundary(t, 0).ok().flatten().unwrap_or(t.len())
}
pub(crate) fn prev(t: &str, p: usize) -> usize {
    let b = t.as_bytes();
    if p == 0 {
        return 0;
    }
    // A sign before it may belong to it, as the Arabic one for numbers does.
    if b[p - 1] < 128 && b[p - 1] != b'\n' && (p == 1 || b[p - 2] < 128) {
        return p - 1;
    }
    GraphemeCursor::new(p, t.len(), true).prev_boundary(t, 0).ok().flatten().unwrap_or(0)
}
pub(crate) fn whole(t: &str, p: usize) -> bool {
    let b = t.as_bytes();
    if p == 0 || p == b.len() {
        return true;
    }
    if p > b.len() || !t.is_char_boundary(p) {
        return false;
    }
    if b[p - 1] < 128 && b[p] < 128 {
        return !(b[p - 1] == b'\r' && b[p] == b'\n');
    }
    GraphemeCursor::new(p, t.len(), true).is_boundary(t, 0).unwrap_or(true)
}
/// The nearest boundary between two whole characters, from here on.
pub(crate) fn snug(t: &str, mut p: usize) -> usize {
    if p >= t.len() {
        return t.len();
    }
    while !t.is_char_boundary(p) {
        p += 1;
    }
    if whole(t, p) { p } else { next(t, p) }
}

pub(crate) fn line_start(t: &str, p: usize) -> usize {
    memrchr(b'\n', &t.as_bytes()[..p]).map_or(0, |i| i + 1)
}
/// The end of the line, before `\n` or `\r\n`.
pub(crate) fn line_end(t: &str, p: usize) -> usize {
    let b = t.as_bytes();
    let e = memchr(b'\n', &b[p..]).map_or(b.len(), |i| p + i);
    if e > p && e < b.len() && b[e - 1] == b'\r' { e - 1 } else { e }
}
/// Where the next line begins, or the end of the text.
pub(crate) fn line_after(t: &str, p: usize) -> usize {
    memchr(b'\n', &t.as_bytes()[p..]).map_or(t.len(), |i| p + i + 1)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Sort {
    Space,
    Break,
    Sign,
    Word,
}
pub(crate) fn sort(piece: &str) -> Sort {
    let c = piece.chars().next().unwrap_or(' ');
    if c == '\n' || c == '\r' {
        return Sort::Break;
    }
    if c.is_whitespace() {
        return Sort::Space;
    }
    // Pictures count as words, signs of any script do not.
    let picture = c as u32 >= 0x2190
        && !matches!(c as u32, 0x2e00..=0x2e7f | 0x3000..=0x303f | 0xfe10..=0xfe6f | 0xff00..=0xff65);
    if piece.chars().any(|c| c.is_alphanumeric() || c == '_') || picture { Sort::Word } else { Sort::Sign }
}

pub(crate) fn word_right(t: &str, p: usize) -> usize {
    for (i, s) in t[p..].split_word_bound_indices() {
        if sort(s) == Sort::Word {
            return snug(t, p + i + s.len());
        }
    }
    t.len()
}
pub(crate) fn word_left(t: &str, p: usize) -> usize {
    for (i, s) in t[..p].split_word_bound_indices().rev() {
        if sort(s) == Sort::Word {
            return snug(t, i);
        }
    }
    0
}
/// How far one press deletes: a word with the space beside it, or a run of punctuation, and never
/// more than one line break.
pub(crate) fn erase_right(t: &str, p: usize) -> usize {
    let (mut end, mut seen) = (p, None);
    for (i, s) in t[p..].split_word_bound_indices() {
        let is = sort(s);
        match (seen, is) {
            (None, Sort::Break) if end == p => return snug(t, p + i + s.len()),
            (_, Sort::Break) | (Some(_), Sort::Space) | (Some(Sort::Word), _) => break,
            (None, Sort::Space) => {}
            (Some(was), is) if was != is => break,
            (_, is) => seen = Some(is),
        }
        end = p + i + s.len();
    }
    snug(t, end)
}
pub(crate) fn erase_left(t: &str, p: usize) -> usize {
    let (mut start, mut seen) = (p, None);
    for (i, s) in t[..p].split_word_bound_indices().rev() {
        let is = sort(s);
        match (seen, is) {
            (None, Sort::Break) if start == p => return snug(t, i),
            (_, Sort::Break) | (Some(_), Sort::Space) | (Some(Sort::Word), _) => break,
            (None, Sort::Space) => {}
            (Some(was), is) if was != is => break,
            (_, is) => seen = Some(is),
        }
        start = i;
    }
    if whole(t, start) { start } else { prev(t, start) }
}

/// The word here, or the run of other characters; on the border between the two, the word.
pub(crate) fn word_at(t: &str, p: usize) -> Range<usize> {
    let (line, end) = (line_start(t, p), line_end(t, p.min(t.len())));
    if p > end {
        return p..p;
    }
    // Far enough back to begin at a safe boundary, but not all the way in a line without end.
    let mut from = p.saturating_sub(400).max(line);
    while !t.is_char_boundary(from) {
        from += 1;
    }
    if from > line {
        from = t[from..p].find(char::is_whitespace).map_or(from, |i| from + i);
    }
    let mut before = None;
    for (i, s) in t[from..end].split_word_bound_indices() {
        let r = from + i..from + i + s.len();
        if r.end == p && sort(s) == Sort::Word {
            before = Some(r);
            continue;
        }
        if r.contains(&p) {
            return if sort(s) == Sort::Word { r } else { before.unwrap_or(r) };
        }
        if r.start > p {
            break;
        }
    }
    before.unwrap_or(p..p)
}

/// The next empty line, for going from paragraph to paragraph.
pub(crate) fn block_down(t: &str, p: usize) -> usize {
    let (mut l, mut words) = (line_start(t, p), false);
    loop {
        let e = line_end(t, l);
        if t[l..e].trim().is_empty() {
            if words && l > p {
                return l;
            }
        } else {
            words = true;
        }
        let n = line_after(t, l);
        if n >= t.len() {
            return t.len();
        }
        l = n;
    }
}
pub(crate) fn block_up(t: &str, p: usize) -> usize {
    let (mut l, mut words) = (line_start(t, p), false);
    loop {
        let e = line_end(t, l);
        if t[l..e].trim().is_empty() {
            if words && l < p {
                return l;
            }
        } else if l < p {
            words = true;
        }
        if l == 0 {
            return 0;
        }
        l = line_start(t, l - 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn characters_as_people_see_them() {
        let t = "a🇦🇹🇫🇷e\u{301}👩‍👩‍👧\r\nक्षि";
        let mut stops = vec![0];
        while *stops.last().unwrap() < t.len() {
            stops.push(next(t, *stops.last().unwrap()));
        }
        let pieces: Vec<_> = stops.windows(2).map(|w| &t[w[0]..w[1]]).collect();
        assert_eq!(pieces, ["a", "🇦🇹", "🇫🇷", "e\u{301}", "👩‍👩‍👧", "\r\n", "क्षि"]);
        let mut back = vec![t.len()];
        while *back.last().unwrap() > 0 {
            back.push(prev(t, *back.last().unwrap()));
        }
        back.reverse();
        assert_eq!(stops, back);
        assert!(stops.iter().all(|p| whole(t, *p)));
    }
    #[test]
    fn words() {
        let t = "don't  stop, café naïve_x 3.14 🎉 привет";
        let mut p = 0;
        let mut ends = vec![];
        while p < t.len() {
            let n = word_right(t, p);
            ends.push(t[p..n].trim().to_string());
            p = n;
        }
        assert_eq!(ends, ["don't", "stop", ", café", "naïve_x", "3.14", "🎉", "привет"]);
        assert_eq!(&t[word_left(t, 11)..], &t[7..]);
        assert_eq!(&t[word_at(t, 2)], "don't");
        assert_eq!(&t[word_at(t, 5)], "don't");
        assert_eq!(erase_left("ab cd  ", 7), 3);
        assert_eq!(erase_left("ab()", 4), 2);
        assert_eq!(erase_left("ab\n", 3), 2);
        assert_eq!(erase_left("ab\n  ", 5), 3);
        assert_eq!(erase_right("  ab cd", 0), 4);
    }
    #[test]
    fn paragraphs() {
        let t = "a\nb\n\nc\n\n\nd";
        assert_eq!((block_down(t, 0), block_down(t, 4), block_down(t, 9)), (4, 7, 10));
        assert_eq!((block_up(t, 10), block_up(t, 8), block_up(t, 4)), (8, 4, 0));
    }
}
