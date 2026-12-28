//! Everything about the notes that is not text, in one small file, `.utakata/about`. Only notes
//! with something to say have a line. If the file is lost, no text is lost. When two machines wrote
//! it, the later line for each note wins.
use crate::Id;
use std::{
    collections::BTreeMap,
    ffi::OsString,
    fmt::Write,
    os::unix::ffi::{OsStrExt, OsStringExt},
};

#[derive(Clone, Debug, Default, PartialEq, PartialOrd)]
pub struct Line {
    /// Counts up over all lines, so that "later" does not depend on clocks.
    pub set: u64,
    pub made: Option<u64>,
    pub front: Option<i64>,
    /// While it is thrown away: the slot it was in.
    pub slot: Option<u8>,
    pub locked: bool,
    /// It is thrown away this long after it was last touched.
    pub after: Option<u64>,
    /// That time counts from here at the earliest: the note came back, or came from elsewhere and
    /// was old already.
    pub from: Option<u64>,
    pub thrown: Option<u64>,
    /// The name others gave the file: it is kept.
    pub file: Option<OsString>,
}

#[derive(Clone, Debug, Default)]
pub struct About {
    pub lines: BTreeMap<Id, Line>,
    pub top: u64,
    /// The rule for all notes: its counter, how long after the last touch a note goes, and when the rule was set.
    pub rule: (u64, Option<u64>, u64),
}

fn safe(name: &OsString) -> String {
    name.as_bytes().iter().fold(String::new(), |mut s, b| {
        if b.is_ascii_alphanumeric() || b"._-~".contains(b) {
            s.push(*b as char)
        } else {
            let _ = write!(s, "%{b:02x}");
        }
        s
    })
}

fn unsafe_(s: &str) -> Option<OsString> {
    let (mut out, mut b) = (vec![], s.bytes());
    while let Some(c) = b.next() {
        out.push(if c == b'%' {
            let h = [b.next()?, b.next()?];
            u8::from_str_radix(std::str::from_utf8(&h).ok()?, 16).ok()?
        } else {
            c
        });
    }
    // A plain name, never a path.
    (!out.is_empty() && !out.contains(&b'/') && !out.contains(&0) && out != b".." && out != b".")
        .then(|| OsString::from_vec(out))
}

impl About {
    pub fn read(text: &str) -> About {
        let mut a = About::default();
        for l in text.lines() {
            let mut words = l.split(' ');
            let Some(id) = words.next().filter(|i| !i.is_empty()) else { continue };
            let mut line = Line::default();
            for w in words {
                let (k, v) = w.split_once('=').unwrap_or((w, ""));
                match k {
                    "set" => line.set = v.parse().unwrap_or(0),
                    "made" => line.made = v.parse().ok(),
                    "front" => line.front = v.parse().ok(),
                    "slot" => line.slot = v.parse().ok().filter(|s| (1..=9).contains(s)),
                    "locked" => line.locked = true,
                    "after" => line.after = v.parse().ok(),
                    "from" => line.from = v.parse().ok(),
                    "thrown" => line.thrown = v.parse().ok(),
                    "file" => line.file = unsafe_(v),
                    _ => {}
                }
            }
            a.top = a.top.max(line.set);
            if id == "all" {
                a.rule = (line.set, line.after, line.made.unwrap_or(0))
            } else {
                a.lines.insert(id.into(), line);
            }
        }
        a
    }

    pub fn print(&self) -> String {
        let mut s = String::new();
        if self.rule.0 > 0 {
            let _ = write!(s, "all set={} made={}", self.rule.0, self.rule.2);
            if let Some(n) = self.rule.1 {
                let _ = write!(s, " after={n}");
            }
            s.push('\n');
        }
        for (id, l) in &self.lines {
            let _ = write!(s, "{id} set={}", l.set);
            if let Some(n) = l.made {
                let _ = write!(s, " made={n}");
            }
            if let Some(n) = l.front {
                let _ = write!(s, " front={n}");
            }
            if let Some(n) = l.slot {
                let _ = write!(s, " slot={n}");
            }
            if l.locked {
                s.push_str(" locked")
            }
            if let Some(n) = l.after {
                let _ = write!(s, " after={n}");
            }
            if let Some(n) = l.from {
                let _ = write!(s, " from={n}");
            }
            if let Some(n) = l.thrown {
                let _ = write!(s, " thrown={n}");
            }
            if let Some(n) = &l.file {
                let _ = write!(s, " file={}", safe(n));
            }
            s.push('\n');
        }
        s
    }

    /// Changes one line and makes it the latest.
    pub fn set(&mut self, id: &str, f: impl FnOnce(&mut Line)) {
        self.top += 1;
        let l = self.lines.entry(id.into()).or_default();
        f(l);
        l.set = self.top;
    }

    /// Takes over the lines that are later in `other`. True if that changed anything.
    pub fn join(&mut self, other: About) -> bool {
        let mut new = false;
        for (id, l) in other.lines {
            // For equal counters any fixed order will do, as long as every machine uses the same.
            if self.lines.get(&id).is_none_or(|own| *own < l) {
                self.lines.insert(id, l);
                new = true
            }
        }
        if other.rule > self.rule {
            self.rule = other.rule;
            new = true
        }
        self.top = self.top.max(other.top);
        new
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn there_and_back() {
        let mut a = About::default();
        a.set("one", |l| {
            l.slot = Some(3);
            l.locked = true;
            l.file = Some(OsString::from_vec(b"a b%\xff=\n.md".to_vec()))
        });
        a.set("two", |l| {
            l.front = Some(-5);
            l.after = Some(7);
            l.from = Some(8);
            l.thrown = Some(9);
            l.made = Some(1)
        });
        a.rule = (3, Some(4), 5);
        let b = About::read(&a.print());
        assert_eq!((&a.lines, a.rule), (&b.lines, b.rule));
        let mut c = b.clone();
        c.set("one", |l| l.slot = None);
        assert!(a.join(c.clone()));
        assert!(!a.join(b));
        assert_eq!(a.lines, c.lines);
        About::read("\n \nx slot=99 file=.. set=k =\nall\n%% locked=1");
        assert_eq!(About::read("x file=../../etc slot=12").lines["x"].file, None);
    }
}
