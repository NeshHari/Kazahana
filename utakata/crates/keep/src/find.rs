//! Search. Every word of every note is kept once, in one long string, with the notes it is in: a
//! search goes through that string and not through ten thousand notes. Case and accents are
//! ignored, and one wrong letter is forgiven.
use crate::{Hit, Id, Note};
use std::{collections::HashMap, ops::Range};
use unicode_normalization::char::{decompose_canonical, is_combining_mark};

/// How much text is searched for the places of the hits. More would be a wait one can see.
const PLACES: usize = 512 * 1024;

fn fold(c: char, out: &mut String) {
    if c.is_ascii() {
        out.push(c.to_ascii_lowercase());
        return;
    }
    let plain = match c {
        'ß' | 'ẞ' => "ss",
        'æ' | 'Æ' => "ae",
        'œ' | 'Œ' => "oe",
        'ø' | 'Ø' => "o",
        'đ' | 'Đ' | 'ð' | 'Ð' => "d",
        'ł' | 'Ł' => "l",
        'þ' | 'Þ' => "th",
        'ı' => "i",
        _ => "",
    };
    if !plain.is_empty() {
        out.push_str(plain);
        return;
    }
    decompose_canonical(c, |d| {
        if !is_combining_mark(d) {
            out.extend(d.to_lowercase().filter(|l| !is_combining_mark(*l)))
        }
    });
}

pub fn folded(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        fold(c, &mut o)
    }
    o
}

/// Calls `each` with every word, folded, and where it is. `false` stops.
fn words(text: &str, mut each: impl FnMut(Range<usize>, &str) -> bool) {
    let (mut word, mut from) = (String::new(), 0);
    let b = text.as_bytes();
    let mut at = 0;
    loop {
        // Most words are plain ASCII from end to end, and are taken in one piece.
        if word.is_empty() {
            let long = b[at..].iter().take_while(|x| x.is_ascii_alphanumeric()).count();
            if long > 0 && b.get(at + long).is_none_or(u8::is_ascii) {
                word.push_str(&text[at..at + long.min(64)]);
                word.make_ascii_lowercase();
                if !each(at..at + long, &word) {
                    return;
                }
                word.clear();
                at += long;
            }
        }
        let c = match b.get(at) {
            None => None,
            Some(x) if x.is_ascii() => Some(*x as char),
            Some(_) => text[at..].chars().next(),
        };
        if let Some(c) = c.filter(|c| c.is_alphanumeric() || (!c.is_ascii() && is_combining_mark(*c))) {
            if word.is_empty() {
                from = at
            }
            // Nobody searches for the end of a word this long.
            if word.len() < 64 {
                fold(c, &mut word)
            }
        } else if !word.is_empty() {
            if !each(from..at, &word) {
                return;
            }
            word.clear();
        }
        match c {
            Some(c) => at += c.len_utf8(),
            None => return,
        }
    }
}

/// `#word` where a word may begin.
pub fn tags(text: &str) -> Vec<Range<usize>> {
    let mut v = vec![];
    for (i, _) in text.match_indices('#') {
        if text[..i].chars().next_back().is_some_and(|c| !c.is_whitespace() && !"([{,;".contains(c)) {
            continue;
        }
        let rest = &text[i + 1..];
        let end = rest
            .find(|c: char| !c.is_alphanumeric() && !"_-/".contains(c) && !is_combining_mark(c))
            .unwrap_or(rest.len());
        let tag = rest[..end].trim_end_matches(['-', '/']);
        if tag.chars().any(char::is_alphabetic) {
            v.push(i..i + 1 + tag.len())
        }
    }
    v
}

/// `[[title]]` or `[[title|shown]]`: where it is, and the title.
pub fn links(text: &str) -> Vec<(Range<usize>, &str)> {
    let mut v = vec![];
    let mut at = 0;
    while let Some(i) = text[at..].find("[[").map(|i| i + at) {
        let rest = &text[i + 2..];
        let line = &rest[..rest.find('\n').unwrap_or(rest.len())];
        let Some(end) = line.find("]]") else {
            at = i + 2;
            continue;
        };
        // The innermost brackets count.
        let open = line[..end].rfind("[[").map_or(0, |o| o + 2);
        let title = line[open..end].split('|').next().unwrap_or("").trim();
        at = i + 2 + end + 2;
        if !title.is_empty() {
            v.push((i + open..at, title))
        }
    }
    v
}

/// What a note may be called in a link: its title, and for "list: Market" also "Market".
pub fn names(title: &str) -> Vec<String> {
    let mut v = vec![folded(title.trim())];
    if let Some((kind, name)) = title.split_once(':')
        && !name.trim().is_empty()
        && kind.trim().chars().all(char::is_alphabetic)
    {
        v.push(folded(name.trim()))
    }
    v
}

fn mask(s: &str) -> u64 {
    s.chars().fold(0, |m, c| m | 1 << (c as u32 % 64))
}

/// One letter wrong, missing or too many, or two swapped; the word may be a little longer.
fn near(q: &[char], w: &str) -> bool {
    let w: Vec<char> = w.chars().take(q.len() + 3).collect();
    let i = q.iter().zip(&w).take_while(|(a, b)| a == b).count();
    let most = if i + 1 >= q.len() { q.len() + 1 } else { q.len() + 2 };
    if w.len() > most || w.len() + 1 < q.len() || i == q.len() {
        return false;
    }
    let on = |a: usize, b: usize| b <= w.len() && w[b..].starts_with(&q[a.min(q.len())..]);
    on(i + 1, i + 1)
        || on(i + 1, i)
        || on(i, i + 1)
        || (i + 1 < q.len() && i + 1 < w.len() && q[i] == w[i + 1] && q[i + 1] == w[i] && on(i + 2, i + 2))
}

/// Two of these slips at most, and the first letter right.
fn twice(q: &[char], w: &str) -> bool {
    let w: Vec<char> = w.chars().take(q.len() + 3).collect();
    if w.len().abs_diff(q.len()) > 2 || w.first() != q.first() {
        return false;
    }
    let (mut before, mut last): (Vec<usize>, Vec<usize>) = (vec![], (0..=w.len()).collect());
    for i in 1..=q.len() {
        let mut row = vec![i];
        for j in 1..=w.len() {
            let mut d = (last[j] + 1).min(row[j - 1] + 1).min(last[j - 1] + usize::from(q[i - 1] != w[j - 1]));
            if i > 1 && j > 1 && q[i - 1] == w[j - 2] && q[i - 2] == w[j - 1] {
                d = d.min(before[j - 2] + 1)
            }
            row.push(d);
        }
        if row.iter().all(|d| *d > 2) {
            return false;
        }
        before = std::mem::replace(&mut last, row);
    }
    last[w.len()] <= 2
}

#[derive(Default)]
struct Doc {
    id: Id,
    words: Vec<u32>,
    marks: Vec<String>,
    seen: u32,
    here: bool,
}

#[derive(Default)]
pub struct Index {
    /// All words, with a line break before and after each.
    all: String,
    starts: Vec<u32>,
    masks: Vec<u64>,
    /// The notes each word is in: twice the number, plus one if it is in the title.
    notes: Vec<Vec<u32>>,
    by: HashMap<Box<str>, u32>,
    docs: Vec<Doc>,
    of: HashMap<Id, u32>,
    free: Vec<u32>,
    /// `#tag` and `[[title`, with the notes that have them.
    marks: HashMap<String, Vec<u32>>,
    round: u32,
}

const EXACT: f32 = 1.0;
const BEGINS: f32 = 0.8;
const INSIDE: f32 = 0.45;
const NEAR: f32 = 0.3;
const TWICE: f32 = 0.2;
const MEANT: f32 = 0.7;
/// From this length on a word may have two slips.
const LONG: usize = 8;

/// A piece of what is looked for. `is`: a note that fits it without having its words.
pub struct Part<'a> {
    pub words: &'a str,
    pub is: Option<&'a dyn Fn(&Note) -> bool>,
}

impl Index {
    pub fn has(&self, id: &str) -> bool {
        self.of.contains_key(id)
    }

    fn word(&mut self, w: &str) -> u32 {
        if let Some(i) = self.by.get(w) {
            return *i;
        }
        let i = self.starts.len() as u32;
        if self.all.is_empty() {
            self.all.push('\n')
        }
        self.starts.push(self.all.len() as u32);
        self.all.push_str(w);
        self.all.push('\n');
        self.masks.push(mask(w));
        self.notes.push(vec![]);
        self.by.insert(w.into(), i);
        i
    }

    pub fn add(&mut self, id: &str, text: &str) {
        let title = crate::title(text);
        let head = title.as_ptr() as usize - text.as_ptr() as usize * usize::from(!title.is_empty());
        let head = if title.is_empty() { 0..0 } else { head..head + title.len() };
        let mut new: HashMap<u32, bool> = HashMap::new();
        words(text, |at, w| {
            let i = self.word(w);
            *new.entry(i).or_default() |= head.contains(&at.start);
            true
        });
        let mut new: Vec<u32> = new.into_iter().map(|(w, t)| w * 2 + u32::from(t)).collect();
        new.sort_unstable();
        let mut marks: Vec<String> = tags(text)
            .into_iter()
            .map(|t| folded(&text[t]))
            .chain(links(text).into_iter().map(|l| format!("[[{}", folded(l.1))))
            .collect();
        marks.sort_unstable();
        marks.dedup();
        let d = match self.of.get(id) {
            Some(d) => *d,
            None => {
                let d = self.free.pop().unwrap_or_else(|| {
                    self.docs.push(Doc::default());
                    self.docs.len() as u32 - 1
                });
                self.docs[d as usize] = Doc { id: id.into(), here: true, seen: self.round, ..Doc::default() };
                self.of.insert(id.into(), d);
                d
            }
        };
        self.exchange(d, new, marks);
    }

    /// Changes only the entries that differ.
    fn exchange(&mut self, d: u32, new: Vec<u32>, marks: Vec<String>) {
        let old = std::mem::take(&mut self.docs[d as usize].words);
        for w in old.iter().filter(|w| new.binary_search(w).is_err()) {
            let v = &mut self.notes[(w / 2) as usize];
            if let Ok(i) = v.binary_search(&(d * 2 + w % 2)) {
                v.remove(i);
            }
        }
        for w in new.iter().filter(|w| old.binary_search(w).is_err()) {
            let v = &mut self.notes[(w / 2) as usize];
            if let Err(i) = v.binary_search(&(d * 2 + w % 2)) {
                v.insert(i, d * 2 + w % 2)
            }
        }
        let old = std::mem::take(&mut self.docs[d as usize].marks);
        for m in old.iter().filter(|m| !marks.contains(m)) {
            if let Some(v) = self.marks.get_mut(m) {
                v.retain(|x| *x != d);
                if v.is_empty() {
                    self.marks.remove(m);
                }
            }
        }
        for m in marks.iter().filter(|m| !old.contains(m)) {
            self.marks.entry(m.clone()).or_default().push(d)
        }
        let doc = &mut self.docs[d as usize];
        (doc.words, doc.marks) = (new, marks);
    }

    /// Brings the index up to date with the notes. `stale` are those whose text has changed.
    pub fn renew(&mut self, notes: &[Note], stale: &mut std::collections::HashSet<Id>) {
        self.round += 1;
        for n in notes {
            match self.of.get(&n.id) {
                Some(d) if stale.is_empty() || !stale.contains(&n.id) => self.docs[*d as usize].seen = self.round,
                _ => {
                    self.add(&n.id, &n.text);
                    let d = self.of[&n.id];
                    self.docs[d as usize].seen = self.round
                }
            }
        }
        stale.clear();
        if self.of.len() > notes.len() {
            for d in 0..self.docs.len() as u32 {
                if self.docs[d as usize].here && self.docs[d as usize].seen != self.round {
                    self.exchange(d, vec![], vec![]);
                    let doc = std::mem::take(&mut self.docs[d as usize]);
                    self.of.remove(&doc.id);
                    self.free.push(d);
                }
            }
        }
    }

    /// How well each known word matches this one.
    fn answers(&self, q: &str) -> Vec<(u32, f32)> {
        let mut v = vec![];
        let long = q.chars().count();
        let (look, more) = if long < 2 { (format!("\n{q}"), 1) } else { (q.to_string(), 0) };
        let bytes = self.all.as_bytes();
        let mut last = u32::MAX;
        for (at, _) in self.all.match_indices(&look) {
            let at = at + more;
            let i = self.starts.partition_point(|s| *s as usize <= at) as u32 - 1;
            if i == last {
                continue;
            }
            last = i;
            // No note uses this word any more.
            if self.notes[i as usize].is_empty() {
                continue;
            }
            let begins = self.starts[i as usize] as usize == at;
            v.push((
                i,
                if begins && bytes[at + q.len()] == b'\n' {
                    EXACT
                } else if begins {
                    BEGINS
                } else {
                    INSIDE
                },
            ));
        }
        // A word that is written like this somewhere is no slip.
        if (long > 4 || long == 4 && v.is_empty()) && !v.iter().any(|f| f.1 == EXACT) {
            let (m, q): (u64, Vec<char>) = (mask(q), q.chars().collect());
            for (i, w) in self.masks.iter().enumerate() {
                if (m & !w).count_ones() > 1 || self.notes[i].is_empty() {
                    continue;
                }
                let from = self.starts[i] as usize;
                let end = self.starts.get(i + 1).map_or(self.all.len(), |s| *s as usize) - 1;
                if end - from + 1 >= q.len() && near(&q, &self.all[from..end]) {
                    v.push((i as u32, NEAR))
                }
            }
        }
        v
    }

    pub fn search(&self, query: &str, notes: &[Note]) -> Vec<Hit> {
        self.search_by(&[Part { words: query, is: None }], notes)
    }

    /// A note has to fit every part: by its words, or by what the part means. The words of a part
    /// with a meaning have to stand in the text as they are, next to each other.
    pub fn search_by(&self, parts: &[Part], notes: &[Note]) -> Vec<Hit> {
        self.search_in(parts, notes, PLACES)
    }
    /// `room`: how much text is searched for the places of the hits. With none they are only found.
    pub fn search_in(&self, parts: &[Part], notes: &[Note], room: usize) -> Vec<Hit> {
        let order: Vec<(u32, &Note)> = notes.iter().filter_map(|n| Some((*self.of.get(&n.id)?, n))).collect();
        let late = |i: usize| 0.1 * (1.0 - i as f32 / order.len().max(1) as f32);
        let mut tagged: Option<Vec<u32>> = None;
        // All words looked for, and which of them belong to a part with a meaning.
        let (mut qs, mut meant): (Vec<String>, Vec<bool>) = (vec![], vec![]);
        let mut sum = vec![(0f32, 0usize); self.docs.len()];
        let mut k = 0;
        for part in parts {
            if let Some(is) = part.is {
                let mut own = vec![];
                words(part.words, |_, w| {
                    own.push(w.to_string());
                    true
                });
                let mut has = vec![0usize; if own.is_empty() { 0 } else { self.docs.len() }];
                let mut title = vec![false; has.len()];
                for (j, w) in own.iter().enumerate() {
                    let Some(w) = self.by.get(w.as_str()) else { break };
                    for d in &self.notes[*w as usize] {
                        let i = (d / 2) as usize;
                        if has[i] == j {
                            has[i] = j + 1;
                            title[i] = d % 2 == 1 && (j == 0 || title[i]);
                        }
                    }
                }
                for (d, n) in &order {
                    let i = *d as usize;
                    if sum[i].1 != k {
                        continue;
                    }
                    let there = !own.is_empty() && has[i] == own.len() && (own.len() == 1 || phrase(&n.text, &own));
                    let s = if there && title[i] {
                        2.0
                    } else if there {
                        EXACT
                    } else if is(n) {
                        MEANT
                    } else {
                        continue;
                    };
                    sum[i] = (sum[i].0 + s, k + 1);
                }
                k += 1;
                meant.resize(qs.len() + own.len(), true);
                qs.extend(own);
                continue;
            }
            let mut plain: Vec<String> = vec![];
            for piece in part.words.split_whitespace() {
                if piece.starts_with('#')
                    && let Some(t) = tags(piece).first()
                {
                    let t = folded(&piece[t.clone()]);
                    let mut v: Vec<u32> =
                        self.marks.iter().filter(|(m, _)| m.starts_with(&t)).flat_map(|(_, d)| d).copied().collect();
                    v.sort_unstable();
                    v.dedup();
                    tagged = Some(match tagged {
                        None => v,
                        Some(o) => o.into_iter().filter(|d| v.binary_search(d).is_ok()).collect(),
                    });
                } else {
                    words(piece, |_, w| {
                        if !qs.iter().chain(&plain).any(|q| q == w) {
                            plain.push(w.into())
                        }
                        true
                    })
                }
            }
            for q in plain {
                let mut found = self.answers(&q);
                let mut both = vec![];
                if found.is_empty() {
                    both = self.halves(&q);
                }
                if found.is_empty() && both.is_empty() {
                    found = self.nearly(&q);
                }
                let mut best = vec![0f32; self.docs.len()];
                for (w, s) in found {
                    for d in &self.notes[w as usize] {
                        let b = &mut best[(d / 2) as usize];
                        *b = b.max(if d % 2 == 1 { s * 2.0 } else { s });
                    }
                }
                for (a, b) in &both {
                    let other = &self.notes[self.by[b.as_str()] as usize];
                    for d in &self.notes[self.by[a.as_str()] as usize] {
                        if let Some(o) = [d & !1, d | 1].iter().find(|o| other.binary_search(o).is_ok()) {
                            best[(d / 2) as usize] = if d % 2 == 1 && o % 2 == 1 { 1.2 } else { 0.6 };
                        }
                    }
                }
                for (s, b) in sum.iter_mut().zip(best) {
                    if b > 0.0 && s.1 == k {
                        *s = (s.0 + b, k + 1)
                    }
                }
                k += 1;
                if both.is_empty() { qs.push(q) } else { qs.extend(both.into_iter().flat_map(|(a, b)| [a, b])) }
            }
            meant.resize(qs.len(), false);
        }
        if k == 0 && tagged.is_none() {
            // Only punctuation, which is not in the index: searches the texts themselves.
            let all: Vec<&str> = parts.iter().map(|p| p.words.trim()).collect();
            let q = all.join(" ");
            let q = q.trim();
            if q.is_empty() {
                return vec![];
            }
            return order
                .iter()
                .enumerate()
                .filter_map(|(i, (_, n))| {
                    let at: Vec<_> = n.text.match_indices(q).take(50).map(|(a, _)| a..a + q.len()).collect();
                    (!at.is_empty()).then(|| Hit { id: n.id.clone(), at, score: late(i) })
                })
                .collect();
        }
        let mut hits: Vec<(f32, usize)> = order
            .iter()
            .enumerate()
            .filter(|(_, (d, _))| sum[*d as usize].1 == k && tagged.as_ref().is_none_or(|t| t.binary_search(d).is_ok()))
            .map(|(i, (d, _))| (sum[*d as usize].0 + late(i), i))
            .collect();
        hits.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let only: Vec<String> = qs.iter().zip(&meant).filter(|m| !m.1).map(|q| q.0.clone()).collect();
        let mut room = room;
        let mut out: Vec<Hit> = hits
            .into_iter()
            .enumerate()
            .map(|(k, (mut score, i))| {
                let n = order[i].1;
                let mut at = vec![];
                if k < 200 && n.text.len() <= room {
                    room -= n.text.len();
                    let (p, together) = places(&n.text, &only);
                    at = p;
                    // The words of a meaning are marked only where they stand as they are.
                    for p in parts.iter().filter(|p| p.is.is_some()) {
                        at.extend(phrases(&n.text, p.words));
                    }
                    at.sort_by_key(|r| (r.start, r.end));
                    at.dedup_by(|b, a| b.start < a.end);
                    if together {
                        score += 0.5
                    }
                }
                Hit { id: n.id.clone(), at, score }
            })
            .collect();
        let top = out.len().min(200);
        out[..top].sort_by(|a, b| b.score.total_cmp(&a.score));
        out
    }

    /// Two words written as one: the ways to part it that some note answers.
    fn halves(&self, q: &str) -> Vec<(String, String)> {
        let used = |w: &str| self.by.get(w).map(|i| &self.notes[*i as usize]).filter(|n| !n.is_empty());
        q.char_indices()
            .map(|(i, _)| i)
            .filter(|i| *i > 2 && q.len() - i > 2)
            .filter_map(|i| {
                let (a, b) = q.split_at(i);
                let (x, y) = (used(a)?, used(b)?);
                x.iter()
                    .any(|d| y.binary_search(&(d & !1)).is_ok() || y.binary_search(&(d | 1)).is_ok())
                    .then(|| (a.into(), b.into()))
            })
            .take(1)
            .collect()
    }

    /// Two slips in a long word, where nothing else answers.
    fn nearly(&self, q: &str) -> Vec<(u32, f32)> {
        let (m, q): (u64, Vec<char>) = (mask(q), q.chars().collect());
        if q.len() < LONG {
            return vec![];
        }
        (0..self.starts.len())
            .filter(|i| (m & !self.masks[*i]).count_ones() <= 2 && !self.notes[*i].is_empty())
            .filter(|i| {
                let from = self.starts[*i] as usize;
                let end = self.starts.get(i + 1).map_or(self.all.len(), |s| *s as usize) - 1;
                end - from + 2 >= q.len() && twice(&q, &self.all[from..end])
            })
            .map(|i| (i as u32, TWICE))
            .collect()
    }

    /// All tags, and the number of notes each is in.
    pub fn tags(&self) -> Vec<(String, usize)> {
        let mut v: Vec<_> =
            self.marks.iter().filter(|m| m.0.starts_with('#')).map(|(m, d)| (m[1..].to_string(), d.len())).collect();
        v.sort_unstable_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        v
    }

    /// The notes with a link to any of these names.
    pub fn linking(&self, names: &[String]) -> Vec<Id> {
        let mut v: Vec<u32> =
            names.iter().filter_map(|n| self.marks.get(&format!("[[{n}"))).flatten().copied().collect();
        v.sort_unstable();
        v.dedup();
        v.into_iter().map(|d| self.docs[d as usize].id.clone()).collect()
    }
}

/// Where the words are in this text, at most a hundred, and whether they stand next to each other
/// somewhere.
fn places(text: &str, qs: &[String]) -> (Vec<Range<usize>>, bool) {
    let qc: Vec<(Vec<char>, u64)> = qs.iter().map(|q| (q.chars().collect(), mask(q))).collect();
    let (mut v, mut together, mut last) = (vec![], false, (usize::MAX, 0));
    // Which words are there as typed, and which of the places are only like one.
    let (mut there, mut like) = (vec![false; qs.len()], vec![]);
    words(text, |at, w| {
        let mut hit = None;
        for (k, q) in qs.iter().enumerate() {
            let long = qc[k].0.len();
            if let Some(i) = if long < 2 { w.starts_with(q.as_str()).then_some(0) } else { w.find(q.as_str()) } {
                hit = Some((k, part(text, &at, i, q.len())));
                there[k] = true;
                break;
            }
        }
        if hit.is_none() {
            let m = mask(w);
            hit = qc
                .iter()
                .position(|(q, qm)| q.len() >= 4 && (qm & !m).count_ones() <= 1 && near(q, w))
                .map(|k| (k, at.clone()));
            if let Some((k, _)) = &hit {
                like.push((v.len(), *k));
            }
        }
        if let Some((k, r)) = hit {
            together |= last.0 != usize::MAX && last.0 + 1 == k && at.start - last.1 <= 2;
            last = (k, at.end);
            v.push(r);
        }
        v.len() < 100
    });
    for (i, k) in like.into_iter().rev() {
        if there[k] {
            v.remove(i);
        }
    }
    if v.is_empty() && qs.iter().any(|q| q.len() >= LONG) {
        words(text, |at, w| {
            if qc.iter().any(|(q, _)| q.len() >= LONG && twice(q, w)) {
                v.push(at)
            }
            v.len() < 100
        });
    }
    (v, together)
}

/// Where these words stand next to each other, each whole. At most a hundred.
pub fn phrases(text: &str, query: &str) -> Vec<Range<usize>> {
    let mut qs = vec![];
    words(query, |_, w| {
        qs.push(w.to_string());
        true
    });
    let mut v = vec![];
    each_phrase(text, &qs, |r| {
        v.push(r);
        v.len() < 100
    });
    v
}
fn phrase(text: &str, qs: &[String]) -> bool {
    let mut there = false;
    each_phrase(text, qs, |_| {
        there = true;
        false
    });
    there
}
fn each_phrase(text: &str, qs: &[String], mut each: impl FnMut(Range<usize>) -> bool) {
    if qs.is_empty() {
        return;
    }
    // Where the last words began, as many as are looked for.
    let mut past: std::collections::VecDeque<usize> = Default::default();
    let mut last: std::collections::VecDeque<String> = Default::default();
    words(text, |at, w| {
        let mut next = String::new();
        if last.len() == qs.len() {
            next = last.pop_front().unwrap_or_default();
            past.pop_front();
        }
        next.clear();
        next.push_str(w);
        last.push_back(next);
        past.push_back(at.start);
        !(last.len() == qs.len() && last.iter().eq(qs.iter())) || each(past[0]..at.end)
    });
}

/// Which bytes of the text these bytes of the folded word are.
fn part(text: &str, at: &Range<usize>, from: usize, long: usize) -> Range<usize> {
    let (mut f, mut n, mut start, mut end) = (String::new(), 0, None, at.end);
    for (i, c) in text[at.clone()].char_indices() {
        f.clear();
        fold(c, &mut f);
        if start.is_none() && n + f.len() > from {
            start = Some(at.start + i)
        }
        if n >= from + long && !f.is_empty() {
            end = at.start + i;
            break;
        }
        n += f.len();
    }
    start.unwrap_or(at.start)..end
}

pub fn all_places(text: &str, query: &str) -> Vec<Range<usize>> {
    let mut qs = vec![];
    words(query, |_, w| {
        qs.push(w.to_string());
        true
    });
    if qs.is_empty() {
        return vec![];
    }
    places(text, &qs).0
}

#[cfg(test)]
mod tests {
    use super::*;
    fn notes(all: &[&str]) -> Vec<Note> {
        all.iter()
            .enumerate()
            .map(|(i, t)| Note {
                id: i.to_string(),
                text: t.to_string(),
                made: 0,
                changed: 0,
                slot: None,
                locked: false,
                goes: None,
                thrown: None,
            })
            .collect()
    }
    fn ask(n: &[Note], q: &str) -> Vec<String> {
        let mut i = Index::default();
        i.renew(n, &mut Default::default());
        i.search(q, n).into_iter().map(|h| h.id).collect()
    }

    #[test]
    fn finds() {
        let n = notes(&[
            "Shopping\nmilk, eggs",
            "Café in Zürich\ncrème brûlée",
            "list of shopping\nmany words",
            "the shopping list",
            "東京の天気",
            "price € 30",
            "Recipes\npancakes",
            "Straße 5",
        ]);
        assert_eq!(ask(&n, "milk"), ["0"]);
        assert_eq!(ask(&n, "CAFE zurich"), ["1"]);
        assert_eq!(ask(&n, "cafe\u{301}"), ["1"]);
        assert_eq!(ask(&n, "brul"), ["1"]);
        assert_eq!(ask(&n, "shopping list")[0], "3");
        assert_eq!(ask(&n, "shoping"), ["0", "2", "3"]);
        assert_eq!(ask(&n, "hsopping"), ["0", "2", "3"]);
        assert_eq!(ask(&n, "天気"), ["4"]);
        assert_eq!(ask(&n, "€"), ["5"]);
        assert_eq!(ask(&n, "recpies pan"), ["6"]);
        assert_eq!(ask(&n, "strasse"), ["7"]);
        // Two words as one, one word with two slips.
        assert_eq!(ask(&n, "shoppinglist"), ["3", "2"]);
        assert_eq!(ask(&n, "pnacaeks"), ["6"]);
        assert!(ask(&n, "milk pancakes").is_empty());
        assert!(ask(&n, "").is_empty());
        let t = "Zürich, Straße, brûlée";
        assert_eq!(all_places(t, "uri").iter().map(|r| &t[r.clone()]).collect::<Vec<_>>(), ["üri"]);
        assert_eq!(
            all_places(t, "stras brulee").iter().map(|r| &t[r.clone()]).collect::<Vec<_>>(),
            ["Straß", "brûlée"]
        );
    }

    #[test]
    #[allow(clippy::single_range_in_vec_init)]
    fn by_words_or_by_what_they_mean() {
        let n = notes(&["Milk\nlast week it was sour", "Bread\nthe last of the week", "Milk again", "Eggs"]);
        let mut i = Index::default();
        i.renew(&n, &mut Default::default());
        let by = |words: &str, old: &[&str]| {
            let is = |n: &Note| old.contains(&n.id.as_str());
            i.search_by(&[Part { words, is: None }, Part { words: "last week", is: Some(&is) }], &n)
                .into_iter()
                .map(|h| (h.id, h.at))
                .collect::<Vec<_>>()
        };
        assert_eq!(by("", &["2"]), [("0".into(), vec![5..14]), ("2".into(), vec![])]);
        assert_eq!(by("milk", &["2", "3"]), [("0".into(), vec![0..4, 5..14]), ("2".into(), vec![0..4])]);
        assert_eq!(phrases("a b, A-B ab", "a b"), [0..3, 5..8]);
    }

    #[test]
    fn words_in_one_piece_or_letter_by_letter() {
        let all = |t: &str| {
            let mut v = vec![];
            words(t, |at, w| {
                v.push((at, w.to_string()));
                true
            });
            v
        };
        let long = "Ab".repeat(50);
        let t = format!("One, TWO2 na\u{ef}ve cafe\u{301} {long} \u{6771}x x\u{6771} end");
        let whole: Vec<&str> = t.split([',', ' ']).filter(|w| !w.is_empty()).collect();
        let found = all(&t);
        assert_eq!(found.iter().map(|w| &t[w.0.clone()]).collect::<Vec<_>>(), whole);
        assert_eq!(found[..4].iter().map(|w| &w.1[..]).collect::<Vec<_>>(), ["one", "two2", "naive", "cafe"]);
        assert_eq!(found[4].1, "ab".repeat(32));
        assert_eq!(all(""), []);
    }

    #[test]
    fn tags_and_links() {
        let t = "# Head\n#work and #to-do, a#no #12 (#Ideas) see [[Shopping list]] and [[a [[b|shown]] [[open\n[[]]";
        assert_eq!(tags(t).iter().map(|r| &t[r.clone()]).collect::<Vec<_>>(), ["#work", "#to-do", "#Ideas"]);
        assert_eq!(
            links(t).iter().map(|l| (l.1, &t[l.0.clone()])).collect::<Vec<_>>(),
            [("Shopping list", "[[Shopping list]]"), ("b", "[[b|shown]]")]
        );
        let n = notes(&["Shopping list\n#work", t, "other #workshop"]);
        let mut i = Index::default();
        i.renew(&n, &mut Default::default());
        assert_eq!(i.linking(&names("shopping LIST")), ["1"]);
        assert_eq!(ask(&n, "#work"), ["0", "1", "2"]);
        assert_eq!(ask(&n, "#work #ideas"), ["1"]);
        assert_eq!(i.tags()[0], ("work".into(), 2));
        // What is gone is not found any more, what is new is.
        let mut n = n[1..].to_vec();
        n[1].text = "now about cheese".into();
        i.renew(&n, &mut [n[1].id.clone()].into());
        assert!(i.search("workshop", &n).is_empty());
        assert_eq!(i.search("cheese", &n).len(), 1);
        assert_eq!(i.tags().iter().find(|t| t.0 == "work").map(|t| t.1), Some(1));
    }

    /// After any changes the index says the same as one made anew.
    #[test]
    fn stays_right() {
        let mut c = crate::chance::Chance(5);
        let w = ["one", "two", "tree", "three", "#tag", "[[one]]", "über", "uber", "house", "horse", "mouse"];
        let mut n = notes(&[""; 12]);
        let mut i = Index::default();
        for _ in 0..500 {
            let k = c.below(12);
            n[k].text = (0..c.below(8)).map(|_| w[c.below(w.len())]).collect::<Vec<_>>().join(" ");
            let shown = &n[c.below(4)..];
            // One that is not shown now has to be read again when it is back.
            i.renew(shown, &mut [n[k].id.clone()].into());
            if !shown.iter().any(|s| s.id == n[k].id) {
                assert!(!i.has(&n[k].id))
            }
            let mut fresh = Index::default();
            fresh.renew(shown, &mut Default::default());
            for q in ["one", "hous", "uber tree", "#tag", "tw", "horze"] {
                assert_eq!(i.search(q, shown), fresh.search(q, shown), "{q}")
            }
        }
    }
}
