//! The timers that notes have started. Their end times are kept in a file, so they
//! ring while the window is closed, and after a restart.
use crate::util::*;
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Clock {
    pub note: String,
    pub name: String,
    /// When it ends, in milliseconds since 1970.
    pub end: Option<u64>,
    pub running: bool,
}

pub struct Clocks {
    pub all: Vec<Clock>,
    file: PathBuf,
    retry: u64,
}

/// A timer that ended longer ago than this is only shown, and does not ring.
pub const LATE: u64 = 15 * 60 * 1000;

pub fn file() -> PathBuf {
    state().join("clocks.json")
}

impl Clocks {
    pub fn open(file: PathBuf) -> Clocks {
        let known: Value = fs::read(&file).ok().and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default();
        let one = |v: &Value| {
            Some(Clock {
                note: v["note"].as_str()?.into(),
                name: v["name"].as_str()?.into(),
                end: v["end"].as_u64(),
                running: v["running"].as_bool()?,
            })
        };
        Clocks { all: known.as_array().into_iter().flatten().filter_map(one).collect(), file, retry: 0 }
    }
    /// Started, paused or set again. One that neither runs nor has an end is removed.
    pub fn set(&mut self, c: Clock) -> std::io::Result<()> {
        let before = self.all.clone();
        self.all.retain(|o| (&o.note, &o.name) != (&c.note, &c.name));
        if c.running || c.end.is_some() {
            self.all.push(c);
        }
        if let Err(e) = self.keep() {
            self.all = before;
            return Err(e);
        }
        self.retry = 0;
        Ok(())
    }
    pub fn next(&self) -> Option<u64> {
        self.all.iter().filter(|c| c.running).filter_map(|c| c.end).chain((self.retry != 0).then_some(self.retry)).min()
    }
    /// Takes out the timers that have ended, so that each rings once.
    pub fn over(&mut self, now: u64) -> Vec<Clock> {
        if self.next().is_none_or(|at| at > now) {
            return vec![];
        }
        let (over, rest) = self.all.drain(..).partition(|c| c.running && c.end.is_some_and(|e| e <= now));
        self.all = rest;
        // The save is tried again, the bell is not. Another timer may end first.
        match self.keep() {
            Ok(()) => self.retry = 0,
            Err(e) => {
                if self.retry == 0 {
                    eprintln!("utakata: {e}");
                }
                self.retry = now.saturating_add(1000);
            }
        }
        over
    }
    fn keep(&self) -> std::io::Result<()> {
        write_own(&self.file, self.json().to_string().as_bytes())
    }
    pub fn json(&self) -> Value {
        self.all.iter().map(|c| json!({"note": c.note, "name": c.name, "end": c.end, "running": c.running})).collect()
    }
}

/// "4 min 10 s", "2 h 5 min"
pub fn length(ms: u64) -> String {
    let s = ms.div_ceil(1000);
    match (s / 3600, s / 60 % 60, s % 60) {
        (0, 0, s) => format!("{s} s"),
        (0, m, 0) => format!("{m} min"),
        (0, m, s) => format!("{m} min {s} s"),
        (h, 0, _) => format!("{h} h"),
        (h, m, _) => format!("{h} h {m} min"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_failed_save_does_not_silence_a_clock() {
        let dir = std::env::temp_dir().join(format!("utakata-retry-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let file = dir.join("clocks");
        let mut c = Clocks::open(file.clone());
        let tea = Clock { note: "n".into(), name: "tea".into(), end: Some(10), running: true };
        c.set(tea.clone()).unwrap();
        fs::rename(&file, dir.join("saved")).unwrap();
        fs::create_dir(&file).unwrap();
        assert!(c.set(Clock { end: None, running: false, ..tea.clone() }).is_err());
        assert_eq!(c.next(), Some(10));
        let woke = 3_600_000;
        assert_eq!(c.over(woke), [tea]);
        assert!(c.all.is_empty());
        let retry = c.next().unwrap();
        assert!(retry > woke && retry <= woke + 5000);
        for _ in 0..3 {
            let at = c.next().unwrap();
            assert!(c.over(at).is_empty());
            assert!(c.next().unwrap() > at);
        }
        fs::remove_dir(&file).unwrap();
        fs::rename(dir.join("saved"), &file).unwrap();
        let at = c.next().unwrap();
        assert!(c.over(at).is_empty());
        assert_eq!(c.next(), None);
        assert!(Clocks::open(file).over(at).is_empty());
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn each_rings_once_and_is_there_after_a_new_start() {
        let file = std::env::temp_dir().join(format!("utakata-clocks-{}.json", std::process::id()));
        let mut c = Clocks::open(file.clone());
        let clock = |name: &str, end, running| Clock { note: "n".into(), name: name.into(), end, running };
        c.set(clock("tea", Some(500), true)).unwrap();
        c.set(clock("eggs", Some(300), true)).unwrap();
        c.set(clock("still", Some(100), false)).unwrap();
        c.set(clock("up", None, true)).unwrap();
        assert_eq!(c.next(), Some(300));
        let mut c = Clocks::open(file.clone());
        assert_eq!(c.over(299), []);
        assert_eq!(c.over(300), [clock("eggs", Some(300), true)]);
        assert_eq!(c.next(), Some(500));
        c.set(clock("tea", None, false)).unwrap();
        assert_eq!((c.next(), c.all.len()), (None, 2));
        assert_eq!(Clocks::open(file.clone()).all, c.all);
        fs::write(&file, "not json").unwrap();
        assert_eq!(Clocks::open(file.clone()).all, []);
        fs::remove_file(file).unwrap();
    }
    #[test]
    fn lengths() {
        assert_eq!(
            [1, 60_000, 61_000, 3_600_000, 7_500_000].map(length),
            ["1 s", "1 min", "1 min 1 s", "1 h", "2 h 5 min"]
        );
    }
}
