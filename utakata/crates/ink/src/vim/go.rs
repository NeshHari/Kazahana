//! Where a movement goes: by letters, words, lines and brackets, to a letter and to what is
//! searched. It only finds the place; the caret is put there in `vim`.
use super::Vim;
use crate::{find::Find, list, walk::*};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Before,
    On,
    Lines,
}

pub(super) fn class(t: &str, p: usize, big: bool) -> u8 {
    match t[p..].chars().next() {
        None => 0,
        Some(c) if c.is_whitespace() => 0,
        _ if big => 1,
        Some(c) if c.is_alphanumeric() || c == '_' => match c as u32 {
            0x3040..=0x309f => 4,
            0x30a0..=0x30ff => 5,
            0x3400..=0x9fff => 6,
            0xac00..=0xd7a3 => 7,
            _ => 2,
        },
        Some(c) if c as u32 >= 0x1f000 => 3,
        _ => 1,
    }
}
pub(super) fn breaks(t: &str, p: usize) -> bool {
    matches!(t.as_bytes().get(p), None | Some(b'\n')) || t[p..].starts_with("\r\n")
}
/// The last character of the line: the furthest the caret goes.
fn last_of(t: &str, p: usize) -> usize {
    let (s, e) = (line_start(t, p), line_end(t, p));
    if e > s { prev(t, e) } else { s }
}
pub(super) fn hold_in(t: &str, p: usize) -> usize {
    let p = p.min(t.len());
    if breaks(t, p) { last_of(t, p) } else { p }
}
fn empty(t: &str, p: usize) -> bool {
    line_start(t, p) == p && breaks(t, p)
}
pub(super) fn column(t: &str, p: usize) -> usize {
    let (mut q, mut n) = (line_start(t, p), 0);
    while q < p {
        q = next(t, q);
        n += 1;
    }
    n
}
pub(super) fn at_column(t: &str, line: usize, n: usize) -> usize {
    let end = last_of(t, line);
    if n == usize::MAX {
        return end;
    }
    let mut p = line;
    for _ in 0..n {
        if p >= end {
            break;
        }
        p = next(t, p);
    }
    p.min(end)
}
pub(super) fn first_word(t: &str, p: usize) -> usize {
    let s = line_start(t, p);
    hold_in(t, s + list::indent(t, s))
}

fn word_on(t: &str, p: usize, big: bool, stay: bool) -> usize {
    let (c, mut q) = (class(t, p, big), p);
    if empty(t, p) {
        return next(t, p);
    }
    if c != 0 {
        while q < t.len() && class(t, q, big) == c {
            q = next(t, q);
            if stay && breaks(t, q) {
                return q;
            }
        }
    }
    while q < t.len() && class(t, q, big) == 0 {
        if empty(t, q) || (stay && q > p && breaks(t, q)) {
            break;
        }
        q = next(t, q);
    }
    q
}
fn word_back(t: &str, p: usize, big: bool) -> usize {
    if p == 0 {
        return 0;
    }
    let mut q = prev(t, p);
    while q > 0 && class(t, q, big) == 0 {
        if empty(t, q) {
            return q;
        }
        q = prev(t, q);
    }
    let c = class(t, q, big);
    while c != 0 && q > 0 && class(t, prev(t, q), big) == c {
        q = prev(t, q);
    }
    q
}
fn word_end(t: &str, p: usize, big: bool, stay: bool) -> usize {
    let mut q = p;
    if !stay {
        q = next(t, q);
        while q < t.len() && class(t, q, big) == 0 {
            q = next(t, q);
        }
    }
    if q >= t.len() {
        return hold_in(t, t.len());
    }
    let c = class(t, q, big);
    loop {
        let n = next(t, q);
        if n >= t.len() || class(t, n, big) != c || breaks(t, n) {
            return q;
        }
        q = n;
    }
}
fn end_back(t: &str, p: usize, big: bool) -> usize {
    let (c, mut q) = (class(t, p, big), p);
    if c != 0 {
        while q > 0 && class(t, q, big) == c {
            q = prev(t, q);
        }
        if q == 0 && class(t, 0, big) == c {
            return 0;
        }
    } else if q > 0 {
        if !empty(t, q) || c == 0 {
            q = prev(t, q);
        }
    } else {
        return 0;
    }
    while q > 0 && class(t, q, big) == 0 {
        if empty(t, q) {
            return q;
        }
        q = prev(t, q);
    }
    q
}

pub(super) const PAIRS: [(u8, u8); 4] = [(b'(', b')'), (b'[', b']'), (b'{', b'}'), (b'<', b'>')];
pub(super) fn closing(t: &str, open: usize, a: u8, z: u8) -> Option<usize> {
    let mut deep = 0;
    for (i, b) in t.bytes().enumerate().skip(open) {
        if b == a {
            deep += 1;
        } else if b == z {
            deep -= 1;
            if deep == 0 {
                return Some(i);
            }
        }
    }
    None
}
fn opening(t: &str, close: usize, a: u8, z: u8) -> Option<usize> {
    let mut deep = 0;
    for i in (0..=close).rev() {
        let b = t.as_bytes()[i];
        if b == z {
            deep += 1;
        } else if b == a {
            deep -= 1;
            if deep == 0 {
                return Some(i);
            }
        }
    }
    None
}

impl Vim {
    pub(super) fn go(
        &mut self,
        t: &str,
        p: usize,
        key: &str,
        arg: &str,
        count: Option<usize>,
        op: Option<char>,
    ) -> Option<(usize, Kind)> {
        let n = count.unwrap_or(1);
        let many = |f: &dyn Fn(usize) -> usize| {
            let mut q = p;
            for _ in 0..n {
                let r = f(q);
                if r == q {
                    break;
                }
                q = r;
            }
            q
        };
        let moved = |q: usize| (q != p).then_some(q);
        use Kind::*;
        Some(match key {
            "h" => {
                let q = many(&|q| if q > line_start(t, p) { prev(t, q) } else { q });
                (if op.is_some() { q } else { moved(q)? }, Before)
            }
            "l" => {
                let end = if op.is_some() || self.visual() { line_end(t, p) } else { last_of(t, p) };
                let q = many(&|q| if q < end { next(t, q) } else { q });
                (if op.is_some() { q } else { moved(q)? }, Before)
            }
            "\u{8}" => (
                moved(many(&|q| {
                    let r = prev(t, q);
                    if op.is_none() && breaks(t, r) && !empty(t, r) { prev(t, r) } else { r }
                }))?,
                Before,
            ),
            " " => (
                moved(many(&|q| {
                    let r = next(t, q);
                    if op.is_none() && breaks(t, r) && !empty(t, r) && r < t.len() { next(t, r) } else { r }
                }))?,
                Before,
            ),
            "0" => (line_start(t, p), Before),
            "^" => (first_word(t, p), Before),
            "|" => {
                self.column = Some(n - 1);
                (at_column(t, line_start(t, p), n - 1), Before)
            }
            "$" | "g_" => {
                let mut l = line_start(t, p);
                for i in 1..n {
                    let m = line_after(t, l);
                    if m >= t.len() && !(t.ends_with('\n') && l < t.len()) {
                        if i == 1 {
                            return None;
                        }
                        break;
                    }
                    l = m;
                }
                if key == "$" {
                    self.column = Some(usize::MAX);
                    return Some((last_of(t, l), if n == 1 && empty(t, l) { Before } else { On }));
                }
                self.column = Some(usize::MAX);
                let words = t[l..line_end(t, l)].trim_end();
                (if words.is_empty() { l } else { prev(t, l + words.len()) }, On)
            }
            "j" | "k" | "+" | "\r" | "-" | "_" => {
                let mut l = line_start(t, p);
                let down = !matches!(key, "k" | "-");
                let steps = if key == "_" { n - 1 } else { n };
                for i in 0..steps {
                    let m = if down {
                        let m = line_after(t, l);
                        if m >= t.len() && !(t.ends_with('\n') && l < t.len()) { l } else { m }
                    } else if l == 0 {
                        l
                    } else {
                        line_start(t, l - 1)
                    };
                    if m == l {
                        if i == 0 {
                            return None;
                        }
                        break;
                    }
                    l = m;
                }
                if matches!(key, "j" | "k") {
                    let c = *self.column.get_or_insert_with(|| column(t, p));
                    let q = at_column(t, l, c);
                    (if self.visual() && c > column(t, q) { line_end(t, l) } else { q }, Lines)
                } else {
                    (first_word(t, l), Lines)
                }
            }
            "G" | "gg" => {
                let l = match count {
                    Some(n) => {
                        let mut l = 0;
                        for _ in 1..n {
                            let m = line_after(t, l);
                            if m >= t.len() && !t.ends_with('\n') {
                                break;
                            }
                            l = m;
                        }
                        l
                    }
                    None if key == "G" => line_start(t, t.len()),
                    None => 0,
                };
                (at_column(t, l, self.column.unwrap_or_else(|| column(t, p))), Lines)
            }
            "w" | "W" | "e" | "E" if op == Some('c') && key.eq_ignore_ascii_case("w") && class(t, p, false) != 0 => {
                let big = key == "W";
                let mut q = word_end(t, p, big, true);
                for _ in 1..n {
                    q = word_end(t, q, big, false);
                }
                (q, On)
            }
            "w" | "W" => {
                let big = key == "W";
                let mut q = p;
                for i in 0..n {
                    q = word_on(t, q, big, op.is_some() && i + 1 == n);
                }
                if op.is_none() && q >= t.len() && !empty(t, t.len()) {
                    q = last_of(t, t.len());
                }
                (if op.is_some() { q } else { moved(q)? }, Before)
            }
            "b" | "B" | "ge" | "gE" => {
                let mut q = p;
                for i in 0..n {
                    if q == 0 {
                        if i == 0 {
                            return None;
                        }
                        break;
                    }
                    q = if key.starts_with('g') { end_back(t, q, key == "gE") } else { word_back(t, q, key == "B") };
                }
                (moved(q)?, if key.starts_with('g') { On } else { Before })
            }
            "e" | "E" => (many(&|q| word_end(t, q, key == "E", false)), On),
            "f" | "F" | "t" | "T" => {
                self.found = Some((key.chars().next()?, arg.into()));
                let on = matches!(key, "f" | "t");
                (self.letter(t, p, key.chars().next()?, arg, n, false)?, if on { On } else { Before })
            }
            ";" | "," => {
                let (k, a) = self.found.clone()?;
                let k = if key == ";" {
                    k
                } else if k.is_lowercase() {
                    k.to_ascii_uppercase()
                } else {
                    k.to_ascii_lowercase()
                };
                (self.letter(t, p, k, &a, n, true)?, if k.is_lowercase() { On } else { Before })
            }
            "}" => {
                let mut q = p;
                for i in 0..n {
                    let mut l = line_start(t, q);
                    while l < t.len() && empty(t, l) {
                        l = line_after(t, l);
                    }
                    while l < t.len() && !empty(t, l) {
                        l = line_after(t, l);
                    }
                    q = l;
                    if q >= t.len() {
                        if i + 1 < n {
                            return None;
                        }
                        break;
                    }
                }
                if q >= t.len() && !empty(t, t.len()) {
                    let e = last_of(t, t.len());
                    return if e == p && op.is_none() { None } else { Some((e, On)) };
                }
                (q, Before)
            }
            "{" => {
                let mut q = p;
                for i in 0..n {
                    let mut l = line_start(t, q);
                    while l > 0 && empty(t, l) {
                        l = line_start(t, l - 1);
                    }
                    while l > 0 && !empty(t, l) {
                        l = line_start(t, l - 1);
                    }
                    q = l;
                    if q == 0 && !empty(t, 0) && i + 1 < n {
                        return None;
                    }
                }
                (if op.is_some() { q } else { moved(q)? }, Before)
            }
            "%" if count.is_some() => {
                // That many per cent of the way down.
                let all = t.matches('\n').count() + 1;
                if n > 100 {
                    return None;
                }
                return self.go(t, p, "G", "", Some((n * all).div_ceil(100)), op);
            }
            "%" => {
                let end = line_end(t, p);
                let i = (p..end).find(|i| PAIRS[..3].iter().any(|(a, z)| [*a, *z].contains(&t.as_bytes()[*i])))?;
                let b = t.as_bytes()[i];
                let (a, z) = *PAIRS.iter().find(|x| x.0 == b || x.1 == b)?;
                (if b == a { closing(t, i, a, z)? } else { opening(t, i, a, z)? }, On)
            }
            "/" | "?" => {
                let back = key == "?";
                if !arg.is_empty() {
                    self.search = Some((Find { exact: true, pattern: true, ..Find::plain(arg) }.ready().ok()?, back));
                } else if let Some(s) = &mut self.search {
                    s.1 = back;
                }
                (self.search_on(t, p, n, false)?, Before)
            }
            "*" | "#" => {
                let end = line_end(t, p);
                let mut q = p;
                while q < end && class(t, q, false) != 2 {
                    q = next(t, q);
                }
                if q >= end {
                    return None;
                }
                while q > line_start(t, p) && class(t, prev(t, q), false) == 2 {
                    q = prev(t, q);
                }
                let mut e = q;
                while e < end && class(t, e, false) == 2 {
                    e = next(t, e);
                }
                self.search =
                    Some((Find { exact: true, words: true, ..Find::plain(&t[q..e]) }.ready().ok()?, key == "#"));
                (self.search_on(t, q, n, false)?, Before)
            }
            "n" => (self.search_on(t, p, n, false)?, Before),
            "N" => (self.search_on(t, p, n, true)?, Before),
            _ => return None,
        })
    }

    fn letter(&self, t: &str, p: usize, key: char, arg: &str, n: usize, again: bool) -> Option<usize> {
        let (s, e) = (line_start(t, p), line_end(t, p));
        let is = |q: usize| t[q..next(t, q)] == *arg;
        let mut q = p;
        if key.is_lowercase() {
            // Repeated right before a match, `t` goes on to the next one.
            if again && key == 't' && n == 1 && next(t, q) < e && is(next(t, q)) {
                q = next(t, q);
            }
            for _ in 0..n {
                loop {
                    q = next(t, q);
                    if q >= e {
                        return None;
                    } else if is(q) {
                        break;
                    }
                }
            }
            Some(if key == 't' { prev(t, q) } else { q })
        } else {
            if again && key == 'T' && n == 1 && q > s && is(prev(t, q)) {
                q = prev(t, q);
            }
            for _ in 0..n {
                loop {
                    if q <= s {
                        return None;
                    }
                    q = prev(t, q);
                    if is(q) {
                        break;
                    }
                }
            }
            Some(if key == 'T' { next(t, q) } else { q })
        }
    }
    fn search_on(&self, t: &str, p: usize, n: usize, turn: bool) -> Option<usize> {
        let (f, back) = self.search.as_ref()?;
        let mut q = p;
        for _ in 0..n {
            q = if *back != turn {
                f.all(t).take_while(|r| r.start < q).last().or_else(|| f.all(t).last())?.start
            } else {
                let on = next(t, q);
                f.from(t, on).find(|r| r.start > q).or_else(|| f.all(t).next())?.start
            };
        }
        Some(q)
    }
}
