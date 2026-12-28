//! The names of a note: its id, its title, and its file name, which has both: `Shopping list
//! ~0a3kd92fq.md`.
use crate::Id;
use std::{
    ffi::{OsStr, OsString},
    os::unix::ffi::{OsStrExt, OsStringExt},
};

const LETTERS: &[u8; 32] = b"0123456789abcdefghijklmnopqrstuv";
/// 1 January 2026. Ids count from here, and last until 2060.
const FROM: u64 = 1_767_225_600_000;

fn spell(mut n: u64, long: usize) -> String {
    let mut s = vec![b'0'; long];
    for c in s.iter_mut().rev() {
        *c = LETTERS[(n % 32) as usize];
        n /= 32;
    }
    s.into_iter().map(char::from).collect()
}

/// An id contains the time the note was made, so that this is not lost with `.utakata`.
pub fn id(made: u64, more: u64) -> Id {
    spell(made.saturating_sub(FROM), 8) + &spell(more, 1)
}

/// A free id for a note made at that time. Times before 2026 (an old file, a clock that is not set)
/// are spread over the first days, so that many of them quickly find a free one.
pub fn free(at: u64, taken: impl Fn(&str) -> bool) -> Id {
    let from = if at < FROM { FROM + at % (1 << 30) } else { at };
    let mut n = 0;
    loop {
        let id = id(from + n / 32, n % 32);
        if !taken(&id) {
            return id;
        }
        n += 1;
    }
}

pub fn made(id: &str) -> Option<u64> {
    let n = id.get(..8)?.bytes().try_fold(0u64, |n, c| Some(n * 32 + LETTERS.iter().position(|l| *l == c)? as u64))?;
    Some(FROM + n)
}

/// The id of a file that others named: always the same for the same name. Ids made here never have
/// an x.
pub fn id_of(name: &OsStr, more: u64) -> Id {
    format!("x{}", spell(sum(name.as_bytes()) ^ more, 8))
}

/// FNV-1a: small, and it will never change.
pub fn sum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3))
}

pub fn short(bytes: &[u8], more: u64) -> String {
    spell(sum(bytes).wrapping_add(more), 8)
}

pub fn is_id(s: &str) -> bool {
    s.len() == 9 && s.bytes().enumerate().all(|(i, c)| LETTERS.contains(&c) || (i == 0 && c == b'x'))
}

/// The first line with something on it, without the marks before it.
pub fn title(text: &str) -> &str {
    let Some(line) = text.trim_start_matches('\u{feff}').lines().map(str::trim).find(|l| !l.is_empty()) else {
        return "";
    };
    let mut t = line.trim_start_matches('#');
    if !t.is_empty() && !t.starts_with(char::is_whitespace) {
        t = line
    }
    for mark in ["- [ ] ", "- [x] ", "- [X] ", "- ", "* ", "+ ", "> "] {
        if let Some(rest) = t.trim_start().strip_prefix(mark) {
            t = rest;
            break;
        }
    }
    let t = t.trim();
    if t.is_empty() { line } else { t }
}

/// The file name, without anything that a system or a shell stumbles over.
pub fn file(text: &str, id: &str) -> OsString {
    let mut name = String::new();
    for c in title(text).chars() {
        let c = if c.is_control() || c.is_whitespace() || "/\\:*?\"<>|`~".contains(c) { ' ' } else { c };
        if c == ' ' && (name.is_empty() || name.ends_with(' ')) || c == '.' && name.is_empty() {
            continue;
        }
        if name.len() + c.len_utf8() > 120 || name.chars().count() >= 60 {
            break;
        }
        name.push(c);
    }
    let name = name.trim_end_matches([' ', '.']);
    format!("{} ~{id}.md", if name.is_empty() { "Note" } else { name }).into()
}

pub fn is_note(name: &OsStr) -> bool {
    let b = name.as_bytes();
    b.len() > 3 && b.ends_with(b".md") && b[0] != b'.'
}

pub fn id_in(name: &OsStr) -> Option<Id> {
    let stem = name.as_bytes().strip_suffix(b".md")?;
    let at = stem.len().checked_sub(10)?;
    let id = std::str::from_utf8(&stem[at + 1..]).ok()?;
    (stem[at] == b'~' && is_id(id)).then(|| id.into())
}

/// Syncthing keeps a conflicting version beside the file, as `name.sync-conflict-DAY-TIME-WHO.md`.
/// This is the original name.
pub fn conflict(name: &OsStr) -> Option<OsString> {
    let b = name.as_bytes();
    let mark = b".sync-conflict-";
    let at = b.windows(mark.len()).rposition(|w| w == mark)?;
    let rest = &b[at + mark.len()..];
    let end = rest.iter().position(|c| *c == b'.').unwrap_or(rest.len());
    let mut parts = rest[..end].split(|c| *c == b'-');
    let digits = |p: Option<&[u8]>, n| p.is_some_and(|p| p.len() == n && p.iter().all(u8::is_ascii_digit));
    let good = digits(parts.next(), 8)
        && digits(parts.next(), 6)
        && parts.next().is_some_and(|p| p.len() == 7 && p.iter().all(u8::is_ascii_alphanumeric))
        && parts.next().is_none();
    good.then(|| {
        let mut n = b[..at].to_vec();
        n.extend_from_slice(&rest[end..]);
        OsString::from_vec(n)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names() {
        let made_at = FROM + 123_456_789;
        let i = id(made_at, 7);
        assert_eq!(made(&i), Some(made_at));
        let f = file("\n## Shopping: milk/eggs \u{7} ~x\nmore", &i);
        assert_eq!(f, *format!("Shopping milk eggs x ~{i}.md"));
        assert_eq!(id_in(&f), Some(i.clone()));
        assert_eq!(file("...", &i), *format!("Note ~{i}.md"));
        assert_eq!(id_in(&file(&"ü".repeat(500), &i)), Some(i.clone()));
        assert!(file(&"漢".repeat(500), &i).len() < 200);
        for (t, w) in [
            ("- [ ] milk", "milk"),
            ("#tag one", "#tag one"),
            ("# One", "One"),
            ("", ""),
            ("  \n", ""),
            ("-", "-"),
            ("###", "###"),
        ] {
            assert_eq!(title(t), w)
        }
        let c = OsString::from(format!("A.b ~{i}.sync-conflict-20261222-101112-ABCDEF7.md"));
        assert_eq!(conflict(&c), Some(format!("A.b ~{i}.md").into()));
        assert_eq!(conflict(OsStr::new("a.sync-conflict-x.md")), None);
        assert_eq!(conflict(OsStr::new("about.sync-conflict-20261222-101112-ABCDEF7")), Some("about".into()));
        assert!(id_of(OsStr::from_bytes(b"\xff.md"), 0).starts_with('x'));
    }
}
