//! niri's columns: the steps from those that are there to those that are wanted.

use super::*;
use serde_json::{Value, json};
use std::io;

#[allow(dead_code)]
impl Wm {
    /// Set niri's columns on one workspace, from left to right and each from top to bottom. Windows
    /// not named go behind them. On a workspace that is not visible the window used last stays that,
    /// and nothing is seen of the work. On a visible one another window may have the keyboard
    /// afterwards, because a column moves far in one step only if it is focused.
    pub fn columns(self, env: &Env, ws: usize, goal: &[Vec<String>]) -> io::Result<()> {
        if self != Niri {
            return Err(io::Error::other(format!("{} has no columns", self.name())));
        }
        // What did not work the first time is tried again.
        for _ in 0..3 {
            let to_do = niri_columns(&self.desk(env)?, ws, goal);
            if to_do.is_empty() {
                return Ok(());
            }
            self.actions(env, &to_do)?.into_iter().collect::<io::Result<Vec<()>>>()?;
        }
        if niri_columns(&self.desk(env)?, ws, goal).is_empty() {
            Ok(())
        } else {
            Err(io::Error::other("niri did not arrange its columns as asked"))
        }
    }
}

/// The actions that give niri these columns.
pub fn niri_columns(desk: &Value, ws: usize, goal: &[Vec<String>]) -> Vec<(&'static str, Value)> {
    let seen = desk["screens"].as_array().is_some_and(|s| s.iter().any(|s| s["ws"] == json!(ws)));
    let mut now: Vec<Vec<String>> = vec![];
    let mut here: Vec<Win> = windows(desk).into_iter().filter(|w| w.ws == ws && w.column.is_some()).collect();
    here.sort_by_key(|w| w.column);
    for (i, w) in here.iter().enumerate() {
        if i == 0 || here[i - 1].column.map(|c| c.0) != w.column.map(|c| c.0) {
            now.push(vec![]);
        }
        now.last_mut().unwrap().push(w.id.clone());
    }
    let mut all = vec![];
    for step in steps(&now, goal) {
        match step {
            Step::Out(id) => all.push(("ConsumeOrExpelWindowRight", json!({"id": number(&id)}))),
            Step::To(id, i, far) if seen && far > 1 => {
                all.push(("FocusWindow", json!({"id": number(&id)})));
                all.push(("MoveColumnToIndex", json!({"index": i + 1})));
            }
            // Into the column on its left, then out of it on the other side.
            Step::To(id, _, far) => {
                all.extend((0..2 * far).map(|_| ("ConsumeOrExpelWindowLeft", json!({"id": number(&id)}))))
            }
            Step::Join(id) => all.push(("ConsumeOrExpelWindowLeft", json!({"id": number(&id)}))),
        }
    }
    all
}
/// The steps that turn the columns there are into those that are wanted.
#[derive(Clone, Debug, PartialEq)]
enum Step {
    /// Out of its column, into one of its own to the right.
    Out(String),
    /// Its column to that place, counted from 0; the last number is how many places to the left.
    To(String, usize, usize),
    /// Into the column on its left, below the others there.
    Join(String),
}
fn steps(now: &[Vec<String>], goal: &[Vec<String>]) -> Vec<Step> {
    let (mut now, mut all) = (now.to_vec(), vec![]);
    // Windows that are gone are left out.
    let there: Vec<&String> = now.iter().flatten().collect();
    let goal: Vec<Vec<String>> = goal
        .iter()
        .map(|c| c.iter().filter(|w| there.contains(w)).cloned().collect())
        .filter(|c: &Vec<String>| !c.is_empty())
        .collect();
    for (i, column) in goal.iter().enumerate() {
        if now.get(i) == Some(column) {
            continue;
        }
        for (n, w) in column.iter().enumerate() {
            let mut at = now.iter().position(|c| c.contains(w)).unwrap();
            if now[at].len() > 1 {
                now[at].retain(|x| x != w);
                at += 1;
                now.insert(at, vec![w.clone()]);
                all.push(Step::Out(w.clone()));
            }
            let to = i + (n > 0) as usize;
            if at != to {
                let c = now.remove(at);
                now.insert(to, c);
                all.push(Step::To(w.clone(), to, at - to));
            }
            if n > 0 {
                now.remove(to);
                now[i].push(w.clone());
                all.push(Step::Join(w.clone()));
            }
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    /// From any columns to any others, in steps niri knows, whose effects are played through here.
    #[test]
    fn columns_come_to_be_as_wanted() {
        let mut seed = 7u64;
        let mut dice = |n: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        for _ in 0..3000 {
            let n = 1 + dice(7);
            let mut deal = |mut left: Vec<usize>| {
                let mut all: Vec<Vec<String>> = vec![];
                while !left.is_empty() {
                    let w = left.remove(dice(left.len())).to_string();
                    if all.is_empty() || dice(3) > 0 { all.push(vec![w]) } else { all.last_mut().unwrap().push(w) }
                }
                all
            };
            let (now, goal) = (deal((0..n).collect()), deal((0..n).collect()));
            let mut is = now.clone();
            for step in steps(&now, &goal) {
                let at = |is: &[Vec<String>], w: &String| is.iter().position(|c| c.contains(w)).unwrap();
                match step {
                    Step::Out(w) => {
                        let i = at(&is, &w);
                        assert!(is[i].len() > 1);
                        is[i].retain(|x| *x != w);
                        is.insert(i + 1, vec![w]);
                    }
                    Step::To(w, to, far) => {
                        let i = at(&is, &w);
                        assert!(is[i].len() == 1 && far > 0 && i - far == to, "only to the left");
                        let c = is.remove(i);
                        is.insert(to, c);
                    }
                    Step::Join(w) => {
                        let i = at(&is, &w);
                        assert!(is[i].len() == 1 && i > 0);
                        is.remove(i);
                        is[i - 1].push(w);
                    }
                }
            }
            assert_eq!(is, goal, "from {now:?}");
        }
        let w = |s: &str| vec![s.to_string()];
        assert!(steps(&[w("1"), w("2")], &[w("1"), w("2")]).is_empty(), "nothing to do, nothing done");
        assert_eq!(steps(&[w("1"), w("2")], &[w("9"), w("2")]), [Step::To("2".into(), 0, 1)], "one that is gone");
    }
}
