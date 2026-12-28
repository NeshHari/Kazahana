//! Timers in notes: showing, starting and pausing them. The resident process keeps them and
//! rings. All times are wall-clock time in milliseconds.
use crate::{Wish, app::App};
use utakata_keep::Id;
use utakata_think::ClockKind;

#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub note: Id,
    pub name: String,
    pub what: ClockKind,
    /// When it ends. A stopwatch has none.
    pub end: Option<u64>,
    /// When it started, moved on by the time it was paused.
    pub from: u64,
    /// Paused, with this much left, or gone by on a stopwatch.
    pub held: Option<u64>,
    /// Which round it is in. Work and rest count one each.
    pub round: u32,
}

/// The length of a round, in milliseconds.
fn long(what: &ClockKind, round: u32, now: u64) -> u64 {
    match what {
        ClockKind::Down { seconds } => seconds * 1000,
        ClockKind::Until { at } => at.saturating_sub(now),
        ClockKind::Up => 0,
        ClockKind::Rounds { work, rest, .. } => {
            if round.is_multiple_of(2) {
                work * 1000
            } else {
                rest * 1000
            }
        }
    }
}
pub fn said(ms: u64) -> String {
    let s = ms / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}
/// What the line shows before the timer is started.
pub fn waiting(what: &ClockKind, now: u64) -> String {
    match what {
        ClockKind::Rounds { work, rest, times } => format!("{times} × {}/{}", work / 60, rest / 60),
        ClockKind::Up => "0:00".into(),
        _ => said(long(what, 0, now)),
    }
}

impl Run {
    /// The time to show, and how much of it is gone (0 to 1).
    pub fn face(&self, now: u64) -> (String, f32) {
        if self.what == ClockKind::Up {
            return (said(self.held.unwrap_or(now.saturating_sub(self.from))), 0.0);
        }
        let left = self.held.unwrap_or_else(|| self.end.unwrap_or(now).saturating_sub(now));
        let whole = match self.what {
            ClockKind::Until { .. } => self.end.unwrap_or(now).saturating_sub(self.from),
            _ => long(&self.what, self.round, now),
        };
        // Seconds are rounded up, so that it begins with the full time and ends with 0:00.
        (said(left.div_ceil(1000) * 1000), 1.0 - (left as f32 / whole.max(1) as f32).clamp(0.0, 1.0))
    }
    pub fn title(&self) -> String {
        match &self.what {
            ClockKind::Rounds { times, .. } => format!(
                "{}{} {} of {times}",
                self.name,
                if self.name.is_empty() { "" } else { "," },
                if self.round.is_multiple_of(2) { "round" } else { "rest" }.to_string()
                    + &format!(" {}", self.round / 2 + 1)
            )
            .trim()
            .to_string(),
            _ => self.name.clone(),
        }
    }
}

impl App {
    pub(crate) fn run_of(&self, note: &str, name: &str) -> Option<&Run> {
        self.runs.iter().find(|r| r.note == note && r.name == name)
    }
    fn tell(&self, r: &Run) {
        let _ = self.wishes.send(Wish::Clock {
            note: r.note.clone(),
            name: r.name.clone(),
            end: r.end.filter(|_| r.held.is_none()),
            running: r.held.is_none(),
        });
    }

    /// Starts, pauses or resumes the timer in a line.
    pub(crate) fn clock_in(&mut self, line: usize) {
        let now = self.now;
        let p = self.page();
        let at = p.at(line);
        let Some(c) = p.reading().clocks.iter().find(|c| c.at.start >= at.start && c.at.start <= at.end).cloned()
        else {
            return self.say("There is no timer in this line. Write “timer 10 tea”");
        };
        let note = self.front();
        let r = match self.runs.iter_mut().find(|r| r.note == note && r.name == c.name) {
            Some(r) if r.what == c.what => {
                match r.held.take() {
                    Some(h) => {
                        if r.what == ClockKind::Up {
                            r.from = now.saturating_sub(h);
                        } else {
                            r.end = Some(now + h);
                        }
                    }
                    None => {
                        r.held = Some(if r.what == ClockKind::Up {
                            now.saturating_sub(r.from)
                        } else {
                            r.end.unwrap_or(now).saturating_sub(now)
                        })
                    }
                }
                r.clone()
            }
            _ => {
                self.runs.retain(|r| r.note != note || r.name != c.name);
                let end = (c.what != ClockKind::Up).then(|| now + long(&c.what, 0, now));
                let r = Run { note, name: c.name, what: c.what, end, from: now, held: None, round: 0 };
                self.runs.push(r.clone());
                r
            }
        };
        self.tell(&r);
    }
    /// A timer has ended. Rounds go on with the next one.
    pub(crate) fn rang(&mut self, note: &str, name: &str) {
        let now = self.now;
        let Some(i) = self.runs.iter().position(|r| r.note == note && r.name == name) else { return };
        let r = &mut self.runs[i];
        if let ClockKind::Rounds { times, .. } = r.what
            && r.round + 1 < times * 2 - 1
        {
            r.round += 1;
            r.end = Some(now + long(&r.what, r.round, now));
            r.from = now;
            let r = r.clone();
            self.say(if r.round % 2 == 1 { "Time for a rest" } else { "Back to work" });
            return self.tell(&r);
        }
        self.runs.remove(i);
        self.say(if name.is_empty() { "Time’s up".into() } else { format!("{name}: time’s up") });
    }
    /// When a running timer next shows another second, in the app's own time.
    pub(crate) fn next_second(&self) -> Option<f64> {
        self.runs
            .iter()
            .filter(|r| r.held.is_none())
            .map(|r| {
                let into = match r.end {
                    Some(e) => e.saturating_sub(self.now) % 1000,
                    None => 1000 - self.now.saturating_sub(r.from) % 1000,
                };
                self.t + (into.max(20) as f64 + 5.0) / 1000.0
            })
            .reduce(f64::min)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn faces() {
        let mut r = Run {
            note: "a".into(),
            name: "tea".into(),
            what: ClockKind::Down { seconds: 600 },
            end: Some(1_600_000),
            from: 1_000_000,
            held: None,
            round: 0,
        };
        assert_eq!(r.face(1_000_000).0, "10:00");
        assert_eq!(r.face(1_300_001), ("5:00".into(), 0.50000167));
        assert_eq!(r.face(1_600_000).0, "0:00");
        r.held = Some(61_000);
        assert_eq!(r.face(9_000_000).0, "1:01");
        assert_eq!(said(3_725_000), "1:02:05");
        assert_eq!(waiting(&ClockKind::Rounds { work: 1500, rest: 300, times: 4 }, 0), "4 × 25/5");
    }
}
