//! Which note a step has, and how loud a sound may be when many come at once. Times are in milliseconds.

use crate::score::{BELL, DONE, STEPS};
use std::collections::VecDeque;

/// The most sounds in any second. The rest are the shortest gaps: between two of one kind, between
/// any two, between two notices, from a picture taken to its notice, between two splashes or two
/// bursts, and from choosing a workspace to going there.
const MOST: usize = 12;
const SAME: f64 = 84.0;
const ANY: f64 = 30.0;
const NOTICE: f64 = 1500.0;
const TAKEN: f64 = 3000.0;
const SPLASH: f64 = 300.0;
const CHOSEN: f64 = 400.0;

/// Steps closer than QUICK tire the ear, slower ones rest it, and a pause of REST ends the run. The
/// silent ones count too, so that a held key is one run however fast it repeats. After TIRED the gap between two has grown from SAME to SLOW and the loudness is down to SOFT.
const QUICK: f64 = 240.0;
const REST: f64 = 600.0;
const TIRED: f64 = 7.0;
const SLOW: f64 = 190.0;
const SOFT: f64 = 0.3;
/// A splash rings for most of a second, and a bubble is popped by hand. So these are in a row when they come within ROW, and
/// the row is over after CALM. Each is a little softer and darker than the one before, down to RIPPLE.
const ROW: f64 = 1500.0;
const CALM: f64 = 4000.0;
const RIPPLE: f64 = 0.4;

/// The melody of a list starts around this step again after a pause of BREATH.
const MIDDLE: i32 = 5;
const BREATH: f64 = 1200.0;

/// What counts as one kind: the steps of a list, and the workspaces, whichever way they go.
fn family(kind: &str) -> &str {
    match kind {
        "up" | "down" => "move",
        "next" | "previous" => "space",
        _ => kind,
    }
}
fn tire(tired: f64, gap: f64, quick: f64, rest: f64) -> f64 {
    if gap >= rest {
        0.0
    } else if gap < quick {
        (tired + 1.0).min(TIRED)
    } else {
        (tired - 1.0).max(0.0)
    }
}

struct Past {
    family: String,
    at: f64,
}
#[derive(Clone, Copy)]
struct Note {
    step: i32,
    at: f64,
    /// It walks the other way since it met an end.
    turned: bool,
}
/// The sound that a kind gets.
#[derive(Debug)]
pub struct Turn {
    pub name: String,
    /// How loud it may be, up to 1, and how tired the ear is of it, 0 to 1.
    pub share: f64,
    pub tired: f64,
}

/// The steps of a list, the workspaces, the splashes or the bubbles: when the last was asked for, heard or not, and how tired the ear is of them.
#[derive(Clone, Copy)]
struct Run {
    asked: f64,
    tired: f64,
}
impl Default for Run {
    fn default() -> Run {
        Run { asked: f64::NEG_INFINITY, tired: 0.0 }
    }
}

#[derive(Default)]
pub struct Turns {
    past: VecDeque<Past>,
    steps: Run,
    spaces: Run,
    splashes: Run,
    bursts: Run,
    note: Option<Note>,
}
impl Turns {
    /// None if it is not to be heard, because too much was just before.
    pub fn take(&mut self, kind: &str, now: f64) -> Option<Turn> {
        // Somebody waits for the bell, whatever else is going on.
        if kind == BELL {
            return Some(Turn { name: kind.into(), share: 1.0, tired: 0.0 });
        }
        let (share, tired) = self.share(family(kind), now)?;
        let name = match kind {
            "up" | "down" => format!("step{}", self.walk(if kind == "up" { 1 } else { -1 }, now)),
            _ => kind.into(),
        };
        if self.past.len() == 20 {
            self.past.pop_front();
        }
        self.past.push_back(Past { family: family(kind).into(), at: now });
        Some(Turn { name, share, tired })
    }

    /// The longer the highlight runs, the fewer steps are heard and the softer they get.
    fn share(&mut self, kind: &str, now: f64) -> Option<(f64, f64)> {
        let mut run = match kind {
            "move" => Some(&mut self.steps),
            "space" => Some(&mut self.spaces),
            "splash" => Some(&mut self.splashes),
            "burst" => Some(&mut self.bursts),
            _ => None,
        };
        let asked = run.as_mut().map_or(f64::INFINITY, |r| now - std::mem::replace(&mut r.asked, now));
        let since = |p: &Past| now - p.at;
        let last = self.past.back().map_or(f64::INFINITY, since);
        if kind != DONE && (last < ANY || self.past.iter().filter(|p| since(p) < 1000.0).count() >= MOST) {
            return None;
        }
        let gap = self.past.iter().rfind(|p| p.family == kind).map_or(f64::INFINITY, since);
        let tired = run.as_ref().map_or(0.0, |r| r.tired);
        let least = match kind {
            "notice" => NOTICE,
            "splash" | "burst" => SPLASH,
            _ => SAME + (SLOW - SAME) * tired / TIRED,
        };
        let just = |these: &[&str], within: f64| {
            self.past.iter().any(|p| these.contains(&p.family.as_str()) && since(p) < within)
        };
        // The notice of a picture is silent, as taking it was heard already. So is going to a workspace that was just chosen.
        if gap < least
            || kind == "notice" && just(&["take"], TAKEN)
            || kind == "space" && just(&["choose", "close", "press"], CHOSEN)
        {
            return None;
        }
        let (quick, rest, soft) = match kind {
            "splash" | "burst" => (ROW, CALM, RIPPLE),
            _ => (QUICK, REST, SOFT),
        };
        let tired = run.map_or(0.0, |r| {
            r.tired = tire(r.tired, asked, quick, rest);
            r.tired / TIRED
        });
        Some((1.0 - (1.0 - soft) * tired, tired))
    }

    /// The melody of the highlight: always the neighbour of the note before, so that no step stands
    /// out. Down a list it falls, up it rises. At an end of the scale the line turns and walks back,
    /// in long waves.
    fn walk(&mut self, by: i32, now: f64) -> i32 {
        let next = match self.note {
            Some(n) if now - n.at < BREATH => {
                let way = if n.turned { -by } else { by };
                let over = !(1..=STEPS.len() as i32).contains(&(n.step + way));
                Note { step: n.step + if over { -way } else { way }, at: now, turned: n.turned != over }
            }
            _ => Note { step: MIDDLE - by, at: now, turned: false },
        };
        self.note = Some(next);
        next.step
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is heard of a sound that comes every `gap` milliseconds, for `long` milliseconds: when, and how loud.
    fn run(turns: &mut Turns, kind: &str, from: f64, gap: f64, long: f64) -> Vec<(f64, f64)> {
        let times = (0..).map(|i| from + i as f64 * gap).take_while(|at| *at < from + long);
        times.filter_map(|at| turns.take(kind, at).map(|t| (at, t.share))).collect()
    }
    /// Whether a kind is heard at `now`, after these.
    fn heard(before: &[(&str, f64)], kind: &str, now: f64) -> bool {
        let past = before.iter().map(|(k, at)| Past { family: family(k).into(), at: *at }).collect();
        Turns { past, ..Turns::default() }.take(kind, now).is_some()
    }
    fn walk(ways: impl IntoIterator<Item = i32>) -> Vec<i32> {
        let mut turns = Turns::default();
        ways.into_iter().enumerate().map(|(i, by)| turns.walk(by, i as f64 * 100.0)).collect()
    }
    fn limited(at: &[f64]) {
        for a in at {
            assert!(at.iter().filter(|b| **b >= *a && *b - a < 1000.0).count() <= MOST);
        }
    }

    #[test]
    fn a_key_that_is_held_is_heard_about_five_times_a_second_and_soft() {
        for kind in ["up", "next"] {
            for gap in (5..=120).map(f64::from) {
                let heard = run(&mut Turns::default(), kind, 0.0, gap, 3000.0);
                let at: Vec<f64> = heard.iter().map(|h| h.0).collect();
                limited(&at);
                let late = at.iter().filter(|a| **a >= 2000.0).count();
                assert!((if gap <= 60.0 { 4 } else { 3 }..=6).contains(&late), "{gap} ms: {late}");
                assert_eq!(heard[0].1, 1.0);
                for w in heard.windows(2) {
                    assert!(w[1].1 <= w[0].1 && w[0].1 - w[1].1 < 0.11, "it sinks smoothly");
                }
                assert!((heard.last().unwrap().1 - SOFT).abs() < 1e-9);
                // The gaps grow from 84 to about 190.
                let gaps: Vec<f64> = at.windows(2).map(|w| w[1] - w[0]).collect();
                assert!(
                    gaps[0] >= SAME
                        && gaps[0] < SAME + gap
                        && gaps[gaps.len() - 1] >= SLOW
                        && gaps[gaps.len() - 1] < SLOW + gap
                );
            }
        }
    }
    #[test]
    fn separate_steps_are_all_at_full_loudness() {
        for kind in ["down", "previous"] {
            assert!(run(&mut Turns::default(), kind, 0.0, 500.0, 2500.0).iter().map(|h| h.1).eq([1.0; 5]));
        }
    }
    #[test]
    fn a_pause_restores_the_loudness_and_the_gap() {
        for (pause, whole) in [(599.0, false), (600.0, true)] {
            let mut turns = Turns::default();
            run(&mut turns, "up", 0.0, 30.0, 3000.0);
            let end = 2970.0;
            assert_eq!(turns.take("up", end + pause).unwrap().share == 1.0, whole);
            assert!(turns.take("up", end + pause + 83.0).is_none());
            assert_eq!(turns.take("up", end + pause + 84.0).is_some_and(|t| t.share > 0.8), whole);
        }
    }
    #[test]
    fn slow_steps_after_a_held_key_grow_louder_again() {
        let mut turns = Turns::default();
        let end = run(&mut turns, "up", 0.0, 30.0, 3000.0).last().unwrap().0;
        let slow = run(&mut turns, "up", end + 500.0, 500.0, 5000.0);
        assert!(slow.windows(2).all(|w| w[1].1 >= w[0].1) && slow.last().unwrap().1 == 1.0);
        // And the steps do not tire the workspaces.
        let end = run(&mut turns, "up", 9000.0, 30.0, 3000.0).last().unwrap().0;
        assert_eq!(turns.take("next", end + 40.0).unwrap().share, 1.0);
    }
    #[test]
    fn splashes_in_a_row_become_ripples() {
        for kind in ["splash", "burst"] {
            // One a beat, as in the film.
            let mut turns = Turns::default();
            let shares: Vec<f64> = run(&mut turns, kind, 0.0, 535.7, 6428.0).iter().map(|h| h.1).collect();
            assert!(shares.len() == 12 && shares[0] == 1.0, "{shares:?}");
            assert!(shares[..8].windows(2).all(|w| w[1] < w[0] - 0.08), "{shares:?}");
            assert!(shares[7..].iter().all(|s| (s - RIPPLE).abs() < 1e-9), "{shares:?}");
            // Each by itself is whole, and so is the next after a pause.
            assert_eq!(turns.take(kind, 11.0 * 535.7 + 4000.0).unwrap().share, 1.0);
            assert!(run(&mut Turns::default(), kind, 0.0, 1500.0, 9000.0).iter().all(|h| h.1 == 1.0));
        }
        // The two do not tire each other.
        let mut turns = Turns::default();
        run(&mut turns, "burst", 0.0, 500.0, 3000.0);
        assert_eq!(turns.take("splash", 3000.0).unwrap().share, 1.0);
    }
    #[test]
    fn different_kinds_together_keep_to_the_limit_too() {
        let kinds = [
            "up", "release", "press", "close", "open", "overview", "next", "off", "on", "choose", "take", "burst",
            "splash", "notice", "no",
        ];
        for gap in [5, 10, 31, 45] {
            let mut turns = Turns::default();
            let at: Vec<f64> = (0..3000 / gap)
                .filter_map(|i| turns.take(kinds[i % kinds.len()], (i * gap) as f64).map(|_| (i * gap) as f64))
                .collect();
            limited(&at);
            assert!(at.len() > MOST && at.windows(2).all(|w| w[1] - w[0] >= ANY));
        }
        let full: Vec<_> = kinds[..MOST].iter().enumerate().map(|(i, k)| (*k, i as f64 * 40.0)).collect();
        assert!(!heard(&full, "no", 999.0) && heard(&full, "no", 1000.0));
        // But a list that is finished says so.
        assert!(heard(&full, DONE, 441.0));
    }
    #[test]
    fn what_comes_too_soon_after_another() {
        for (before, kind, gap) in [
            ("press", "press", SAME),
            ("up", "down", SAME),
            ("press", "release", ANY),
            ("splash", "splash", SPLASH),
            ("burst", "burst", SPLASH),
            ("burst", "splash", ANY),
            ("notice", "notice", NOTICE),
            ("take", "notice", TAKEN),
            ("choose", "next", CHOSEN),
            ("close", "previous", CHOSEN),
            ("press", "next", CHOSEN),
            ("open", "next", ANY),
        ] {
            assert!(
                !heard(&[(before, 0.0)], kind, gap - 1.0) && heard(&[(before, 0.0)], kind, gap),
                "{kind} after {before}"
            );
        }
        // Also with something else in between.
        assert!(!heard(&[("press", 0.0), ("release", 60.0)], "next", 200.0));
        assert!(heard(&[("press", 0.0), ("press", 1.0)], BELL, 2.0));
    }
    #[test]
    fn the_melody_of_a_long_list_is_a_line_in_waves() {
        assert_eq!(walk([-1; 12]), [6, 5, 4, 3, 2, 1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(walk([1; 12]), [4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2, 1]);
        // It turns with the highlight, also after an end: the other way is always the note before.
        assert_eq!(walk([-1, -1, -1, 1, 1, -1]), [6, 5, 4, 5, 6, 5]);
        assert_eq!(walk([-1, -1, -1, -1, -1, -1, -1, -1, 1, 1, 1]), [6, 5, 4, 3, 2, 1, 2, 3, 2, 1, 2]);
    }
    #[test]
    fn from_every_note_every_way_the_next_is_its_neighbour() {
        for step in 1..=8 {
            for (by, turned) in [(1, false), (1, true), (-1, false), (-1, true)] {
                let mut turns = Turns { note: Some(Note { step, at: 0.0, turned }), ..Turns::default() };
                let next = turns.walk(by, BREATH - 1.0);
                assert!((1..=8).contains(&next) && (next - step).abs() == 1);
                // After a pause it starts in the middle.
                turns.note = Some(Note { step, at: 0.0, turned });
                assert_eq!(turns.walk(by, BREATH), MIDDLE - by);
            }
        }
    }
}
