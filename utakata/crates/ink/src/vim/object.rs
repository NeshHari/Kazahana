//! Text objects, like the word, the quotes or the brackets around the caret: where they begin and
//! end.
use super::{
    Vim,
    go::{PAIRS, breaks, class, closing},
};
use crate::walk::*;
use std::ops::Range;

impl Vim {
    pub(super) fn object(&self, t: &str, p: usize, how: char, o: char, n: usize) -> Option<(Range<usize>, bool)> {
        let around = how == 'a';
        match o {
            'w' | 'W' => {
                let big = o == 'W';
                let (s, e) = (line_start(t, p), line_end(t, p));
                if s == e && !around {
                    return Some((s..s, false));
                }
                let run = |mut q: usize| {
                    let c = class(t, q, big);
                    while q < line_end(t, q) && class(t, q, big) == c {
                        q = next(t, q);
                        if breaks(t, q) {
                            break;
                        }
                    }
                    q
                };
                let c = class(t, p, big);
                let mut from = p;
                while from > s && class(t, prev(t, from), big) == c {
                    from = prev(t, from);
                }
                let mut to = from;
                let mut white = false;
                for i in 0..n {
                    if i > 0 && breaks(t, to) {
                        if to >= t.len() || !around {
                            return None;
                        }
                        to = next(t, to);
                    }
                    if around && class(t, to, big) == 0 {
                        // The white space before a word, also across line ends.
                        while to < t.len() && class(t, to, big) == 0 {
                            to = next(t, to);
                        }
                        if to >= t.len() {
                            return None;
                        }
                        to = run(to);
                        white = true;
                    } else {
                        to = run(to);
                        if around {
                            white = !breaks(t, to) && class(t, to, big) == 0;
                            if white {
                                to = run(to);
                            }
                        }
                    }
                }
                if around && !white {
                    let mut q = from;
                    while q > s && class(t, prev(t, q), big) == 0 {
                        q = prev(t, q);
                    }
                    if q > s {
                        from = q;
                    }
                }
                Some((from..to, false))
            }
            'p' => {
                let is = |l: usize| t[l..line_end(t, l)].trim().is_empty();
                let mut s = line_start(t, p);
                let kind = is(s);
                while s > 0 && is(line_start(t, s - 1)) == kind {
                    s = line_start(t, s - 1);
                }
                let last = |l: usize| line_after(t, l) >= t.len() && !(t.ends_with('\n') && l < t.len());
                let run = |mut l: usize| {
                    let k = is(l);
                    loop {
                        if last(l) {
                            return (l, true);
                        }
                        let m = line_after(t, l);
                        if is(m) != k {
                            return (l, false);
                        }
                        l = m;
                    }
                };
                let mut at = s;
                let mut end = false;
                for i in 0..n {
                    if i > 0 {
                        if end {
                            return None;
                        }
                        at = line_after(t, at);
                    }
                    (at, end) = run(at);
                    if around {
                        if end {
                            // No empty lines after it: those before it are taken instead.
                            if is(at) && i == 0 {
                                return None;
                            }
                            while i == 0 && s > 0 && is(line_start(t, s - 1)) {
                                s = line_start(t, s - 1);
                            }
                        } else {
                            (at, end) = run(line_after(t, at));
                        }
                    }
                }
                Some((s..line_end(t, at), true))
            }
            '"' | '\'' | '`' => {
                let (s, e, q) = (line_start(t, p), line_end(t, p), o as u8);
                let b = t.as_bytes();
                let mut marks = vec![];
                let mut i = s;
                while i < e {
                    if b[i] == b'\\' {
                        i += 1;
                    } else if b[i] == q {
                        marks.push(i);
                    }
                    i += 1;
                }
                let on = marks.iter().position(|m| *m == p);
                let (a, z) = match on {
                    Some(i) if i % 2 == 0 => (p, *marks.get(i + 1)?),
                    Some(i) => (marks[i - 1], p),
                    // Between two quotes, even of different pairs; before the first quote, the first pair.
                    None => match marks.iter().rposition(|m| *m < p) {
                        Some(i) if marks.len() > i + 1 => (marks[i], marks[i + 1]),
                        Some(_) => return None,
                        None => (*marks.first()?, *marks.get(1)?),
                    },
                };
                if !around {
                    return Some((a + 1..z, false));
                }
                let space = |b: Option<&u8>| matches!(b, Some(b' ' | b'\t'));
                let (mut from, mut to) = (a, z + 1);
                while to < e && space(b.get(to)) {
                    to += 1;
                }
                if to == z + 1 {
                    while from > s && space(b.get(from - 1)) {
                        from -= 1;
                    }
                }
                Some((from..to, false))
            }
            _ => {
                let (a, z) = match o {
                    '(' | ')' | 'b' => PAIRS[0],
                    '[' | ']' => PAIRS[1],
                    '{' | '}' | 'B' => PAIRS[2],
                    _ => PAIRS[3],
                };
                let b = t.as_bytes();
                let (mut deep, mut left) = (0, n);
                let mut i = p.min(t.len().checked_sub(1)?);
                if b[i] == z && i > 0 {
                    i -= 1;
                }
                let open = loop {
                    if b[i] == z {
                        deep += 1;
                    } else if b[i] == a {
                        if deep == 0 {
                            left -= 1;
                            if left == 0 {
                                break Some(i);
                            }
                        } else {
                            deep -= 1;
                        }
                    }
                    if i == 0 {
                        break None;
                    }
                    i -= 1;
                };
                // Not inside a pair: the next one in the line.
                let open = open.or_else(|| (p..t.len()).find(|i| b[*i] == a))?;
                let close = closing(t, open, a, z)?;
                if around {
                    return Some((open..close + 1, false));
                }
                let (mut from, mut to) = (open + 1, close);
                // Brackets on lines of their own stay on them.
                if b.get(from) == Some(&b'\n') {
                    from += 1;
                    let l = line_start(t, close);
                    if from <= l && t[l..close].trim().is_empty() {
                        to = l.max(from);
                        if to > from {
                            return Some((from..to - 1, true));
                        }
                    }
                }
                Some((from..to.max(from), false))
            }
        }
    }
}
