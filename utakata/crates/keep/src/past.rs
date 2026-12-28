//! Earlier versions of a note. Each machine has one file for each note, `past/ID/MACHINE`, that
//! only grows until it is thinned out: each piece holds the difference to the one before it.
//!
//! A piece: its length, its checksum, its flags, its time, and the text or the changes.
use crate::{
    Past,
    merge::{diff, span},
    name,
};
use std::{collections::HashSet, path::Path};

const DELTA: u8 = 1;
/// The version before a join or a step back: it stays for thirty days.
pub const KEEP: u8 = 2;
/// It came from elsewhere, and was not made from the piece before it.
pub const START: u8 = 4;
/// Theirs, from a join. The next version contains it, but it was not made from the one before.
pub const ASIDE: u8 = 8;
/// Nothing here was made from it.
pub const APART: u8 = 16;
/// It has no words in it.
const BLANK: u8 = 32;

const MINUTE: u64 = 60_000;
const DAY: u64 = 24 * 60 * MINUTE;

pub struct Piece<'a> {
    pub at: u64,
    pub what: u8,
    pub text: &'a str,
}

fn starts(lines: &[&str], len: usize) -> Vec<usize> {
    let mut at = 0;
    let mut v: Vec<usize> = lines
        .iter()
        .map(|l| {
            let s = at;
            at += l.len();
            s
        })
        .collect();
    v.push(len);
    v
}

/// Which bytes of the old text became which of the new.
fn changes(old: &str, new: &str) -> Vec<(std::ops::Range<usize>, std::ops::Range<usize>)> {
    let (from, end) = span(old, new);
    let (a, b) = (&old[from..old.len() - end], &new[from..new.len() - end]);
    if a.is_empty() || b.is_empty() {
        return vec![(from..from + a.len(), from..from + b.len())];
    }
    let (x, y): (Vec<&str>, Vec<&str>) = (a.split_inclusive('\n').collect(), b.split_inclusive('\n').collect());
    let (sx, sy) = (starts(&x, a.len()), starts(&y, b.len()));
    diff(&x, &y)
        .into_iter()
        .map(|h| (from + sx[h.old.start]..from + sx[h.old.end], from + sy[h.new.start]..from + sy[h.new.end]))
        .collect()
}

pub fn write(before: Option<&str>, at: u64, what: u8, text: &str, out: &mut Vec<u8>) {
    let start = out.len();
    out.extend([0; 12]);
    let mut what = what & !(DELTA | BLANK) | if text.trim().is_empty() { BLANK } else { 0 };
    let mut body = vec![];
    if let Some(before) = before {
        let all = changes(before, text);
        if all.iter().map(|c| c.1.len() + 12).sum::<usize>() < text.len() {
            what |= DELTA;
            for (a, b) in all {
                for n in [a.start, a.end, b.len()] {
                    body.extend((n as u32).to_le_bytes())
                }
                body.extend(&text.as_bytes()[b]);
            }
        }
    }
    out.push(what);
    out.extend(at.to_le_bytes());
    if what & DELTA != 0 {
        out.extend(body)
    } else {
        out.extend(text.as_bytes())
    }
    let sum = name::sum(&out[start + 12..]);
    let long = (out.len() - start - 12) as u32;
    out[start..start + 4].copy_from_slice(&long.to_le_bytes());
    out[start + 4..start + 12].copy_from_slice(&sum.to_le_bytes());
}

/// In place, from the end: in a long note hardly anything has to move.
fn apply(mut text: String, mut body: &[u8]) -> Option<String> {
    let mut all = vec![];
    while !body.is_empty() {
        let n = |i: usize| Some(u32::from_le_bytes(body.get(i..i + 4)?.try_into().ok()?) as usize);
        let (from, to, long) = (n(0)?, n(4)?, n(8)?);
        all.push((from..to, std::str::from_utf8(body.get(12..12 + long)?).ok()?));
        body = &body[12 + long..];
    }
    for (at, with) in all.into_iter().rev() {
        text.get(at.clone())?;
        text.replace_range(at, with);
    }
    Some(text)
}

/// Passes on every version, the oldest first. Leaves out damaged pieces and those that build on
/// them. Returns the end of the last whole piece, and the last text if another piece may build on
/// it.
pub fn read(mut bytes: &[u8], mut each: impl FnMut(Piece)) -> (usize, Option<String>) {
    let (mut now, mut whole) = (None::<String>, 0);
    while let Some(head) = bytes.get(..12) {
        let long = u32::from_le_bytes([head[0], head[1], head[2], head[3]]) as usize;
        let Some(piece) = bytes.get(12..12 + long) else { break };
        whole += 12 + long;
        let good = long >= 9 && name::sum(piece).to_le_bytes() == head[4..12];
        now = if !good {
            None
        } else if piece[0] & DELTA != 0 {
            now.take().and_then(|b| apply(b, &piece[9..]))
        } else {
            std::str::from_utf8(&piece[9..]).ok().map(String::from)
        };
        if let Some(text) = &now {
            let mut at = [0; 8];
            at.copy_from_slice(&piece[1..9]);
            each(Piece { at: u64::from_le_bytes(at), what: piece[0], text });
        }
        bytes = &bytes[12 + long..];
    }
    (whole, now)
}

/// Versions are kept close together while they are new: one a minute for an hour, one every ten
/// minutes for a day, one an hour for a week, one a day for three months, then one a week.
fn step(age: u64) -> u64 {
    match age {
        a if a < 60 * MINUTE => 1,
        a if a < DAY => 10 * MINUTE,
        a if a < 7 * DAY => 60 * MINUTE,
        a if a < 90 * DAY => DAY,
        _ => 7 * DAY,
    }
}

/// Which versions stay, given the time and the flags of each.
fn stay(all: &[(u64, u8)], now: u64) -> Vec<bool> {
    (0..all.len())
        .map(|i| {
            let (at, what) = all[i];
            let age = now.saturating_sub(at);
            if what & KEEP != 0 && age < 30 * DAY {
                return true;
            }
            // The last one in each interval stays.
            let s = step(age);
            !all[i + 1..]
                .iter()
                .take_while(|n| n.0 / s <= at / s)
                .any(|n| n.0 / s == at / s && step(now.saturating_sub(n.0)) == s)
        })
        .collect()
}

/// The file without the versions that are too many by now; `None` if there are none of those.
pub fn thin(bytes: &[u8], now: u64) -> Option<Vec<u8>> {
    let mut all = vec![];
    read(bytes, |p| all.push((p.at, p.what)));
    let stay = stay(&all, now);
    if stay.iter().all(|s| *s) {
        return None;
    }
    // If a version with START goes, the next one has to have it.
    let mut start = 0;
    for (a, s) in all.iter_mut().zip(&stay) {
        a.1 |= start;
        start = if *s { 0 } else { a.1 & START }
    }
    let (mut out, mut before, mut i) = (vec![], None::<String>, 0);
    read(bytes, |p| {
        if stay[i] {
            write(before.as_deref(), p.at, all[i].1, p.text, &mut out);
            before = Some(p.text.into())
        }
        i += 1;
    });
    Some(out)
}

/// The files of one note, one for each machine, without those that Syncthing is still writing.
pub fn files(folder: &Path) -> Vec<std::path::PathBuf> {
    std::fs::read_dir(folder)
        .map(|d| {
            d.flatten()
                .map(|e| e.path())
                .filter(|p| !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(['.', '~'])))
                .collect()
        })
        .unwrap_or_default()
}

/// One machine can store two versions with the same time, as when it joins two texts. The second
/// then gets a slightly later time, so that both can be chosen. `had` holds the times so far in
/// this file.
fn apart(had: &mut HashSet<u64>, mut at: u64) -> u64 {
    while !had.insert(at) {
        at += 1
    }
    at
}

/// From all machines, the newest first, leaving out repeats of the same text.
pub fn all(folder: &Path) -> Vec<Past> {
    let mut v = vec![];
    for f in files(folder) {
        let mut had = HashSet::new();
        read(&std::fs::read(f).unwrap_or_default(), |p| {
            if !p.text.trim().is_empty() {
                v.push(Past { at: apart(&mut had, p.at), text: p.text.into() })
            }
        });
    }
    v.sort_by_key(|p| std::cmp::Reverse(p.at));
    v.dedup_by(|a, b| a.text == b.text);
    v
}

/// Reads only the headers.
pub fn times(folder: &Path) -> Vec<u64> {
    let mut v = vec![];
    for f in files(folder) {
        let all = std::fs::read(f).unwrap_or_default();
        let (mut b, mut had) = (&all[..], HashSet::new());
        while let Some(h) = b.get(..21) {
            let long = u32::from_le_bytes([h[0], h[1], h[2], h[3]]) as usize;
            if long < 9 || b.len() < 12 + long {
                break;
            }
            let mut at = [0; 8];
            at.copy_from_slice(&h[13..21]);
            if h[12] & BLANK == 0 {
                v.push(apart(&mut had, u64::from_le_bytes(at)))
            }
            b = &b[12 + long..];
        }
    }
    v.sort_unstable_by(|a, b| b.cmp(a));
    v.dedup();
    v
}

/// The version from one of the `times`.
pub fn at(folder: &Path, at: u64) -> Option<Past> {
    let mut found = None;
    for f in files(folder) {
        let mut had = HashSet::new();
        read(&std::fs::read(f).unwrap_or_default(), |p| {
            if !p.text.trim().is_empty() && apart(&mut had, p.at) == at {
                found = Some(p.text.to_string())
            }
        });
    }
    found.map(|text| Past { at, text })
}

/// The last text both were made from, as far as it was stored. `ours` is known to be made from
/// `known` (the newest first), and from the end of this machine's file if `own`.
pub fn beginning(
    folder: &Path,
    machine: &str,
    (ours, theirs): (&str, &str),
    known: &[&str],
    own: bool,
) -> Option<String> {
    let mut lines = vec![];
    let mut mine = None;
    for f in files(folder) {
        let mut v = vec![];
        read(&std::fs::read(&f).ok()?, |p| {
            if p.what & APART == 0 {
                v.push((p.what, name::sum(p.text.as_bytes()), p.text.to_string()))
            }
        });
        if f.file_name().is_some_and(|n| n == machine) {
            mine = Some(lines.len())
        }
        lines.push(v);
    }
    let back = |v: &[(u8, u64, String)], to: usize| {
        let from = v[..to].iter().rposition(|p| p.0 & START != 0).unwrap_or(0);
        from..to
    };
    let made_from = |text: &str| {
        let sum = name::sum(text.as_bytes());
        let mut out = vec![text.to_string()];
        for v in &lines {
            for (i, p) in v.iter().enumerate().filter(|(_, p)| p.1 == sum && p.0 & ASIDE == 0) {
                if p.0 & START == 0 {
                    out.extend(v[back(v, i)].iter().rev().map(|p| p.2.clone()))
                }
            }
        }
        out
    };
    let theirs: HashSet<String> = made_from(theirs).into_iter().collect();
    let mut all: Vec<String> = std::iter::once(ours).chain(known.iter().copied()).map(String::from).collect();
    if own && let Some(m) = mine {
        let v = &lines[m];
        all.extend(v[back(v, v.len())].iter().rev().map(|p| p.2.clone()))
    }
    all.extend(made_from(ours).into_iter().skip(1));
    all.into_iter().find(|t| theirs.contains(t))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chance::Chance;

    fn list(bytes: &[u8]) -> Vec<(u64, String)> {
        let mut v = vec![];
        read(bytes, |p| v.push((p.at, p.text.into())));
        v
    }

    #[test]
    fn comes_back_the_same() {
        let mut c = Chance(3);
        let (mut text, mut bytes, mut want) = (String::new(), vec![], vec![]);
        for at in 0..400u64 {
            for _ in 0..1 + c.below(4) {
                let from =
                    text.char_indices().map(|p| p.0).nth(c.below(text.chars().count() + 1)).unwrap_or(text.len());
                if c.below(5) == 0 {
                    text.truncate(from)
                } else {
                    text.insert_str(from, ["é\n", "one ", "\n", "漢", "a line\n"][c.below(5)])
                }
            }
            let before = want.last().map(|p: &(u64, String)| p.1.clone());
            write(before.as_deref(), at, 0, &text, &mut bytes);
            want.push((at, text.clone()));
        }
        assert_eq!(list(&bytes), want);
        // Cut off anywhere, what came before is whole.
        for _ in 0..200 {
            let cut = c.below(bytes.len());
            let got = list(&bytes[..cut]);
            assert_eq!(got, want[..got.len()]);
        }
        // One bad byte never makes a wrong text or a crash.
        for _ in 0..200 {
            let mut bad = bytes.clone();
            let at = c.below(bad.len());
            bad[at] ^= 1 << c.below(8);
            for p in list(&bad) {
                assert!(want.contains(&p))
            }
        }
    }

    #[test]
    fn gets_thinner() {
        let now = 1_800_000_000_000;
        let (mut bytes, mut before, mut n) = (vec![], None::<String>, 0);
        let mut at = now - 200 * DAY;
        while at < now {
            let text = format!("{}line {n}\n", "the same\n".repeat(50));
            write(before.as_deref(), at, if n % 1000 == 0 { KEEP } else { 0 }, &text, &mut bytes);
            before = Some(text);
            at += if now - at > DAY { 30 * MINUTE } else { MINUTE };
            n += 1;
        }
        let thin1 = thin(&bytes, now).unwrap();
        let left = list(&thin1);
        assert!((430..460).contains(&left.len()), "{}", left.len());
        assert_eq!(left.last(), list(&bytes).last());
        assert!(thin(&thin1, now).is_none());
        let every: std::collections::HashSet<_> = list(&bytes).into_iter().collect();
        for l in &left {
            assert!(every.contains(l))
        }
        println!("{n} versions, {} bytes; thinned to {}, {} bytes", bytes.len(), left.len(), thin1.len());
    }
}
