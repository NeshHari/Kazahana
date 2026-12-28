//! The text, in one buffer with room at both ends. Readers want a single `&str` at every key, which
//! a rope would have to copy together. Only the shorter side is moved, so a key in 10 MB costs a
//! fraction of a millisecond.
use std::ops::Range;

/// One change. `at` is its position in the text before.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Change {
    pub at: usize,
    pub old: String,
    pub new: String,
}
impl Change {
    pub fn range(&self) -> Range<usize> {
        self.at..self.at + self.old.len()
    }
}

pub(crate) struct Text {
    bytes: Vec<u8>,
    from: usize,
    to: usize,
}

fn room(len: usize) -> usize {
    (len / 16).max(256)
}

impl Text {
    pub fn new(text: &str) -> Text {
        let side = room(text.len());
        let mut bytes = vec![0; text.len() + 2 * side];
        bytes[side..side + text.len()].copy_from_slice(text.as_bytes());
        Text { bytes, from: side, to: side + text.len() }
    }

    pub fn as_str(&self) -> &str {
        // Only whole `str`s are ever put in, and `fits` lets them in between characters only.
        unsafe { std::str::from_utf8_unchecked(&self.bytes[self.from..self.to]) }
    }

    /// Whether these changes apply to this text: in order, not overlapping, and with `old` really
    /// there.
    pub fn fits(&self, changes: &[Change]) -> bool {
        let (text, mut end) = (self.as_str(), 0);
        changes.iter().all(|c| {
            let ok = c.at >= end && text.get(c.range()) == Some(c.old.as_str());
            end = c.at + c.old.len();
            ok
        })
    }

    /// Applies them all at once: each piece between two of them is moved only once.
    pub fn change(&mut self, changes: &[Change]) {
        let (Some(first), Some(last)) = (changes.first(), changes.last()) else { return };
        assert!(self.fits(changes), "a change that does not belong to this text");
        let len = self.to - self.from;
        let more = changes.iter().map(|c| c.new.len() as isize - c.old.len() as isize).sum::<isize>();
        let behind = self.to as isize + more <= self.bytes.len() as isize;
        let before = self.from as isize - more >= 0;
        if !behind && !before {
            let all = (len as isize + more) as usize;
            let side = room(all);
            let mut bytes = vec![0; all + 2 * side + len];
            bytes[side..side + len].copy_from_slice(&self.bytes[self.from..self.to]);
            (self.bytes, self.from, self.to) = (bytes, side, side + len);
            return self.change(changes);
        }
        let short_end = len - first.at <= last.at + last.old.len();
        let base = if behind && (short_end || !before) { 0 } else { -more };

        // Every piece that stays, and how far it moves. Those going left are moved first to last
        // and those going right last to first, so none is overwritten before it has moved.
        let from = self.from;
        let mut pieces = Vec::with_capacity(changes.len() + 1);
        let (mut start, mut by) = (0, base);
        for c in changes {
            pieces.push((from + start..from + c.at, by));
            start = c.at + c.old.len();
            by += c.new.len() as isize - c.old.len() as isize;
        }
        pieces.push((from + start..self.to, by));
        for (r, by) in pieces.iter().filter(|p| p.1 < 0) {
            self.bytes.copy_within(r.clone(), (r.start as isize + by) as usize);
        }
        for (r, by) in pieces.iter().rev().filter(|p| p.1 > 0) {
            self.bytes.copy_within(r.clone(), (r.start as isize + by) as usize);
        }
        for (c, (r, by)) in changes.iter().zip(&pieces) {
            let at = (r.end as isize + by) as usize;
            self.bytes[at..at + c.new.len()].copy_from_slice(c.new.as_bytes());
        }
        self.from = (self.from as isize + base) as usize;
        self.to = (self.to as isize + base + more) as usize;
    }
}

/// The changes that undo these.
pub(crate) fn turned(changes: &[Change]) -> Vec<Change> {
    let mut by = 0isize;
    changes
        .iter()
        .map(|c| {
            let at = (c.at as isize + by) as usize;
            by += c.new.len() as isize - c.old.len() as isize;
            Change { at, old: c.new.clone(), new: c.old.clone() }
        })
        .collect()
}

/// Where a position is after the changes. At an insertion it stays before the new text, or goes
/// behind it with `after`. Inside a replaced part it goes to the beginning of the new text, or to
/// its end with `after`.
pub(crate) fn moved(changes: &[Change], place: usize, after: bool) -> usize {
    let mut by = 0isize;
    for c in changes {
        let end = c.at + c.old.len();
        if place < c.at || (place == c.at && !(after && c.old.is_empty())) {
            break;
        }
        if place < end {
            return (c.at as isize + by) as usize + if after { c.new.len() } else { 0 };
        }
        by += c.new.len() as isize - c.old.len() as isize;
    }
    (place as isize + by) as usize
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn many_at_once_and_back() {
        let mut t = Text::new("one two three");
        let c = [
            Change { at: 0, old: "one".into(), new: "1".into() },
            Change { at: 4, old: "two".into(), new: "zwei und".into() },
            Change { at: 13, old: "".into(), new: "!".into() },
        ];
        t.change(&c);
        assert_eq!(t.as_str(), "1 zwei und three!");
        t.change(&turned(&c));
        assert_eq!(t.as_str(), "one two three");
        assert_eq!(moved(&c, 5, true), 10);
        assert_eq!(moved(&c, 8, true), 11);
    }
    #[test]
    fn grows_at_the_front() {
        let mut t = Text::new(&"x".repeat(5000));
        for _ in 0..3000 {
            t.change(&[Change { at: 1, old: "".into(), new: "ab".into() }]);
        }
        assert_eq!(t.as_str().len(), 11000);
        assert!(t.as_str().starts_with("xabab"));
    }
}
