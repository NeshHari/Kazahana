//! How every window stands, and how it is to stand after a crossing.
//!
//! Every window gets a number the first time you leave a desktop, and keeps it on all of them,
//! whatever each desktop calls it. For each desktop Watari remembers how things stood when you
//! left it, in that desktop's own terms: its layouts, its columns. That is what you find when
//! you go back, and not what the desktop in between made of it. What was opened, closed or
//! moved in between counts as well, because it is newer: `after` puts the two together.
//! All of it is kept in memory and ends with the session; none of it is written to disk.
//!
//! This file only calculates: put.rs asks the desktops and gives them their orders.

use std::collections::{HashMap, HashSet};

/// A length as a fraction of the screen: numerator, denominator.
pub type Part = (i64, i64);
/// Left, top, width and height.
pub type Spot = [Part; 4];

/// The workspace for windows that are put away, on a desktop that cannot hide them.
pub const AWAY: &str = "away";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Was {
    pub who: u64,
    pub app: String,
    pub title: String,
    /// Its place, if it floats.
    pub float: Option<Spot>,
    /// Its height among the floating windows, from the bottom, where the order of all does not say.
    pub over: usize,
    /// When it was last focused (wm.rs).
    pub used: u64,
    pub full: bool,
    /// Put away (M--), but still belonging to this workspace.
    pub away: bool,
    /// Windows with the same number share a column, or are tabs of one tile. 0 is alone.
    pub with: u64,
    /// Those that share are tabs.
    pub tabs: bool,
    /// Its place, if it is a tile.
    pub tile: Option<Spot>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Space {
    pub name: String,
    pub front: Option<u64>,
    /// In the desktop's own order.
    pub wins: Vec<Was>,
    /// The layout, as the desktop writes it.
    pub own: String,
    /// How the row is scrolled: the first column that is fully visible, or (`true`) the last, if the
    /// row stands at its end.
    pub strip: Option<(u64, bool)>,
    /// The screen it belongs to, on desktops where workspaces have one.
    pub screen: Option<usize>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kept {
    pub spaces: Vec<Space>,
    /// Scratchpads that are out of sight.
    pub pads: Vec<Was>,
    /// Put away, the most recent first.
    pub away: Vec<u64>,
    /// The workspace on each screen, from left to right, and the focused screen.
    pub shown: Vec<String>,
    pub used: usize,
    /// Whatever else the desktop remembers about its windows.
    pub more: Vec<(String, String)>,
    /// The desktop does not tell the order of its tiles, so `wins` is sorted by their position.
    pub by_place: bool,
}

/// Where a window belongs.
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    On(String),
    Away,
    Pad,
}

impl Kept {
    pub fn all(&self) -> impl Iterator<Item = &Was> {
        self.spaces.iter().flat_map(|s| &s.wins).chain(&self.pads)
    }
    pub fn get(&self, who: u64) -> Option<&Was> {
        self.all().find(|w| w.who == who)
    }
    pub fn space(&self, name: &str) -> Option<&Space> {
        self.spaces.iter().find(|s| s.name == name)
    }
    pub fn of(&self, who: u64) -> Option<&Space> {
        self.spaces.iter().find(|s| s.wins.iter().any(|w| w.who == who))
    }
    pub fn place(&self, who: u64) -> Option<Place> {
        if self.pads.iter().any(|w| w.who == who) {
            return Some(Place::Pad);
        }
        let s = self.of(who)?;
        Some(if s.name == AWAY || s.wins.iter().any(|w| w.who == who && w.away) {
            Place::Away
        } else {
            Place::On(s.name.clone())
        })
    }
    fn flat(&self) -> Vec<u64> {
        self.all().map(|w| w.who).collect()
    }
    /// Add a window that appeared late, the way it stands here now.
    pub fn learn(&mut self, who: u64, now: &Kept) {
        if self.get(who).is_some() {
            return;
        }
        let Some(w) = now.get(who).cloned() else { return };
        match now.of(who) {
            Some(s) => {
                // Behind the window it stands behind now, if that is known.
                let before = s.wins.iter().take_while(|o| o.who != who).last().map(|o| o.who);
                if self.space(&s.name).is_none() {
                    self.spaces.push(Space { wins: vec![], ..s.clone() });
                }
                let mine = self.spaces.iter_mut().find(|m| m.name == s.name).unwrap();
                let at = before.and_then(|b| mine.wins.iter().position(|o| o.who == b)).map_or(0, |i| i + 1);
                mine.wins.insert(at, w);
            }
            None => self.pads.push(w),
        }
    }
}

/// Whether two places are the same. They may differ a little, because sizes are rounded.
fn same(a: &Option<Spot>, b: &Option<Spot>) -> bool {
    let part = |p: &Part| p.0 as f64 / p.1.max(1) as f64;
    match (a, b) {
        (Some(a), Some(b)) => a.iter().zip(b).all(|(a, b)| (part(a) - part(b)).abs() < 0.004),
        (None, None) => true,
        _ => false,
    }
}

/// The windows that belong there, in their old order, unless somebody changed it; a new one goes
/// behind the one it stands behind now. The `loose` ones float: their place among the others
/// means nothing, so they stay behind the one they were behind.
fn order(old: &[u64], came: &[u64], left: &[u64], still: &HashSet<u64>, loose: &HashSet<u64>) -> Vec<u64> {
    let known = |w: &&u64| still.contains(w) && old.contains(w) && left.contains(w) && !loose.contains(w);
    let both = |all: &[u64], other: &[u64]| {
        all.iter().filter(known).filter(|w| other.contains(w)).copied().collect::<Vec<_>>()
    };
    let changed = both(left, came) != both(came, left);
    // Behind the nearest one before it that is there already; else in front of the first after it.
    let insert = |all: &mut Vec<u64>, by: &[u64], w: u64| {
        let i = by.iter().position(|b| *b == w).unwrap_or(0);
        let at = |o: &u64| all.iter().position(|x| x == o);
        let to = by[..i]
            .iter()
            .rev()
            .find_map(at)
            .map(|n| n + 1)
            .or_else(|| by[i..].iter().find_map(at))
            .unwrap_or(all.len());
        all.insert(to, w);
    };
    let mut all: Vec<u64> = if changed {
        left.iter().filter(|w| !loose.contains(w)).copied().collect()
    } else {
        old.iter().filter(|w| left.contains(w)).copied().collect()
    };
    for w in left {
        if all.contains(w) {
            continue;
        } else if loose.contains(w) {
            if old.contains(w) { insert(&mut all, old, *w) } else { all.push(*w) }
        } else {
            let tiles: Vec<u64> = left.iter().filter(|w| !loose.contains(w)).copied().collect();
            insert(&mut all, &tiles, *w);
        }
    }
    all
}

/// How floating windows overlap: niri only tells when each was last focused, and after a crossing
/// that is the order they opened in. So they lie as they were `put`, except those used since they
/// `came`: those are on top, and so is one that floats only now.
pub fn lies(left: &mut Kept, came: &Kept, put: &Kept) {
    let mut laid: Vec<&Was> = put.spaces.iter().flat_map(|s| &s.wins).filter(|w| w.float.is_some()).collect();
    laid.sort_by_key(|w| w.over);
    for s in &mut left.spaces {
        let mut floats: Vec<(bool, usize, u64)> = s
            .wins
            .iter()
            .filter(|w| w.float.is_some())
            .map(|w| {
                let still = came.get(w.who).is_some_and(|c| c.float.is_some() && c.used == w.used);
                let was = laid.iter().position(|l| l.who == w.who).filter(|_| still);
                (was.is_none(), was.unwrap_or(w.over), w.who)
            })
            .collect();
        floats.sort();
        for w in &mut s.wins {
            if let Some(i) = floats.iter().position(|f| f.2 == w.who) {
                w.over = i + 1;
            }
        }
    }
}

/// How a desktop is to stand: as it stood, `old`, plus what was done since on another one, which
/// stood like `came` when you got there and like `left` when you left it.
/// `hides`: this desktop can put a window away and keep a scratchpad out of sight.
pub fn after(old: &Kept, came: &Kept, left: &Kept, hides: bool) -> Kept {
    let now = |w: u64| left.place(w);
    let rests = |w: u64| old.get(w).is_some() && came.place(w) == now(w);
    // A workspace may have another name there: go by the windows that stayed on it. Each stands for one
    // here: if one was split there, for the part with most of its windows.
    let mut other: HashMap<&str, String> = HashMap::new();
    let free =
        |was: &String, other: &HashMap<&str, String>| left.space(was).is_none() && !other.values().any(|o| o == was);
    let mut parts: Vec<(usize, &str, String)> = vec![];
    for l in left.spaces.iter().filter(|l| old.space(&l.name).is_none()) {
        for w in l.wins.iter().filter(|w| rests(w.who)) {
            let Some(Place::On(was)) = old.place(w.who) else { continue };
            match parts.iter_mut().find(|p| p.1 == l.name && p.2 == was) {
                Some(p) => p.0 += 1,
                None => parts.push((1, &l.name, was)),
            }
        }
    }
    parts.sort_by_key(|p| std::cmp::Reverse(p.0));
    for (_, name, was) in parts {
        if !other.contains_key(name) && free(&was, &other) {
            other.insert(name, was);
        }
    }
    // If none stayed: by those that were on it on arrival, or by its screen.
    for l in left.spaces.iter().filter(|l| old.space(&l.name).is_none()) {
        let held = came.space(&l.name).into_iter().flat_map(|s| &s.wins).find_map(|w| match old.place(w.who) {
            Some(Place::On(was)) => Some(was),
            _ => None,
        });
        let seen = || {
            came.shown
                .iter()
                .zip(&old.shown)
                .find(|(c, _)| **c == l.name && came.shown.len() == old.shown.len())
                .map(|(_, o)| o.clone())
        };
        if let Some(was) = held.filter(|was| free(was, &other)).or_else(|| seen().filter(|was| free(was, &other))) {
            other.entry(&l.name).or_insert(was);
        }
    }
    let named = |name: &str| other.get(name).cloned().unwrap_or_else(|| name.to_string());
    let screens = left.shown.len();
    let mut shown: Vec<String> = (0..screens)
        .map(|i| {
            if old.shown.len() == screens && came.shown.get(i) == left.shown.get(i) {
                old.shown[i].clone()
            } else {
                named(&left.shown[i])
            }
        })
        .collect();
    if (1..shown.len()).any(|i| shown[..i].contains(&shown[i])) {
        shown = left.shown.iter().map(|n| named(n)).collect();
    }
    let used = left.used.min(screens.saturating_sub(1));
    let in_front = shown.get(used).cloned().unwrap_or_else(|| "one".into());
    // The workspace each belongs on, and whether it is put away there.
    let home = |w: u64| -> (Option<String>, bool) {
        let was = old.of(w).map(|s| s.name.clone());
        if rests(w) {
            return (was, old.get(w).is_some_and(|w| w.away));
        }
        match now(w) {
            Some(Place::On(s)) => (Some(named(&s)), false),
            Some(Place::Away) if hides => (
                was.or_else(|| came.of(w).map(|s| named(&s.name)))
                    .or_else(|| left.of(w).map(|s| named(&s.name)))
                    .filter(|n| n != AWAY)
                    .or(Some(in_front.clone())),
                true,
            ),
            Some(Place::Away) => (Some(AWAY.into()), false),
            Some(Place::Pad) if hides => (None, false),
            _ => (Some(AWAY.into()), false),
        }
    };
    let seq = left.flat();
    // Another layout puts them elsewhere, although nobody has changed their order.
    let laid_anew = |w: u64| left.by_place && left.of(w).map(|s| &s.own) != came.of(w).map(|s| &s.own);
    let still: HashSet<u64> = seq.iter().copied().filter(|w| came.place(*w) == now(*w) && !laid_anew(*w)).collect();
    // A fullscreen window has no place among the tiles, so where they are listed by position it
    // comes after them all.
    let fills = |k: &Kept, w: u64| k.by_place && k.get(w).is_some_and(|w| w.full);
    let loose: HashSet<u64> =
        left.all().filter(|w| w.float.is_some() || fills(left, w.who) || fills(came, w.who)).map(|w| w.who).collect();
    let arrived = came.flat();
    let highest = old.all().map(|w| w.over).max().unwrap_or(0);
    let one = |who: u64, away: bool, home: Option<&str>| -> Was {
        let (l, c, o) = (left.get(who).unwrap(), came.get(who), old.get(who));
        let mut w = o.cloned().unwrap_or(Was { who, ..Was::default() });
        (w.app, w.title, w.away) = (l.app.clone(), l.title.clone(), away);
        // Columns are numbered on each workspace separately: on another one that number means another column.
        if o.is_some() && old.of(who).map(|s| s.name.as_str()) != home {
            (w.with, w.tabs, w.tile) = (0, false, None);
        }
        if o.is_none() || c.is_none_or(|c| !same(&c.float, &l.float)) {
            w.float = l.float;
        }
        if o.is_none() || c.is_none_or(|c| c.full != l.full) {
            w.full = l.full;
            // On xmonad a fullscreen window floats over the whole screen. That ends with it.
            if !l.full && !same(&w.float, &l.float) {
                w.float = l.float;
            }
        }
        // A window that floats only since then lies above those that did before.
        if w.float.is_some() && o.is_none_or(|o| o.float.is_none()) {
            w.over = highest + 1 + l.over;
        }
        w
    };
    let share = |p: Part| p.0 as f64 / p.1.max(1) as f64;
    let whole = old.all().filter_map(|w| w.tile).map(|t| t[3]).max_by(|a, b| share(*a).total_cmp(&share(*b)));
    let in_column = |all: &[Was], with: u64| {
        all.iter().filter(|w| w.with == with && !w.away && (w.float.is_none() || w.full)).count()
    };
    let mut names: Vec<String> = old.spaces.iter().map(|s| s.name.clone()).collect();
    for n in left
        .spaces
        .iter()
        .map(|s| named(&s.name))
        .chain(seq.iter().filter_map(|w| home(*w).0))
        .chain(shown.iter().cloned())
    {
        if !names.contains(&n) {
            names.push(n);
        }
    }
    let spaces = names
        .into_iter()
        .filter_map(|name| {
            let here: Vec<u64> = seq.iter().copied().filter(|w| home(*w).0.as_deref() == Some(&name)).collect();
            let was = old.space(&name).cloned().unwrap_or_default();
            if here.is_empty() && old.space(&name).is_none() && !shown.contains(&name) {
                return None;
            }
            let before: Vec<u64> = was.wins.iter().map(|w| w.who).collect();
            let mut wins: Vec<Was> = order(&before, &arrived, &here, &still, &loose)
                .into_iter()
                .map(|w| one(w, home(w).1, Some(&name)))
                .collect();
            // The last window in a column gets its full height.
            let last: Vec<usize> = (0..wins.len())
                .filter(|i| {
                    !old.by_place
                        && wins[*i].with != 0
                        && !wins[*i].tabs
                        && in_column(&was.wins, wins[*i].with) > 1
                        && in_column(&wins, wins[*i].with) < 2
                })
                .collect();
            for i in last {
                if let (Some(tile), Some(high)) = (&mut wins[i].tile, whole) {
                    tile[3] = high;
                }
            }
            let front = |k: &Kept| k.spaces.iter().find(|s| named(&s.name) == name).and_then(|s| s.front);
            let (then, last) = (front(came), front(left));
            let mine = |w: &u64| wins.iter().any(|x| x.who == *w && !x.away);
            let front = last
                .filter(|l| then != Some(*l) || was.front.is_none())
                .filter(mine)
                .or(was.front.filter(mine))
                .or(last.filter(mine))
                .or(wins.iter().find(|w| !w.away).map(|w| w.who));
            Some(Space { name, front, wins, own: was.own, strip: was.strip, screen: was.screen })
        })
        .collect::<Vec<_>>();
    let pads = seq.iter().filter(|w| home(**w).0.is_none()).map(|w| one(*w, false, None)).collect();
    let is_away: Vec<u64> = seq.iter().copied().filter(|w| home(*w).1).collect();
    // The most recently put away comes first: new ones before the old ones.
    let away = is_away
        .iter()
        .filter(|w| !old.away.contains(w))
        .chain(old.away.iter().filter(|w| is_away.contains(w)))
        .copied()
        .collect();
    Kept { spaces, pads, away, shown, used, more: old.more.clone(), by_place: old.by_place }
}

/// The columns, or tiles with their tabs, in order: windows with the same number stand together,
/// where the first of them does.
pub fn groups(wins: &[&Was]) -> Vec<Vec<u64>> {
    let mut all: Vec<(u64, Vec<u64>)> = vec![];
    for w in wins {
        match all.iter_mut().find(|(with, _)| w.with != 0 && *with == w.with) {
            Some((_, g)) => g.push(w.who),
            None => all.push((w.with, vec![w.who])),
        }
    }
    all.into_iter().map(|(_, g)| g).collect()
}

/// A row of tiles cut in two, and each part again, until each tile is alone: how Hyprland's BSP
/// builds it. `at` is where the first part ends, as a fraction of the whole.
#[derive(Clone, Debug, PartialEq)]
pub enum Cut {
    One(usize),
    Two { beside: bool, at: f64, first: Box<Cut>, then: Box<Cut> },
}
impl Cut {
    pub fn first(&self) -> usize {
        match self {
            Cut::One(i) => *i,
            Cut::Two { first, .. } => first.first(),
        }
    }
    pub fn count(&self) -> usize {
        match self {
            Cut::One(_) => 1,
            Cut::Two { first, then, .. } => first.count() + then.count(),
        }
    }
}
/// None if cutting cannot produce those places, as while one tile lies over others. Of several
/// possible cuts the one nearest the middle is taken: Hyprland gives no part less than a twentieth.
/// The fractions are Hyprland's: it cuts a part in the middle of the gap, which makes the two beside
/// the cut smaller by half a gap each. Those at the outside have no gap to give.
pub fn cuts(tiles: &[(usize, [f64; 4])]) -> Option<Cut> {
    let end = |k: usize| tiles.iter().map(|t| t.1[k] + t.1[k + 2]).fold(f64::MIN, f64::max);
    let from = |k: usize| tiles.iter().map(|t| t.1[k]).fold(f64::MAX, f64::min);
    cuts_of(tiles, [[from(0), end(0)], [from(1), end(1)]])
}
/// `part`: from where to where it reaches, across and down.
fn cuts_of(tiles: &[(usize, [f64; 4])], part: [[f64; 2]; 2]) -> Option<Cut> {
    if let [one] = tiles {
        return Some(Cut::One(one.0));
    }
    for k in [0, 1] {
        let mut all = tiles.to_vec();
        all.sort_by(|a, b| a.1[k].total_cmp(&b.1[k]));
        let far = |to: f64, t: &(usize, [f64; 4])| to.max(t.1[k] + t.1[k + 2]);
        let [from, to] = part[k];
        let (mut end, mut best) = (0.0, None::<(f64, f64, usize)>);
        for i in 1..all.len() {
            end = far(end, &all[i - 1]);
            let e = all[i].1[k];
            // Up to half a gap may be missing, because positions are rounded.
            if all[i - 1].1[k] >= e - 1e-4 || end > e + 1e-3 {
                continue;
            }
            let mid = (e + end) / 2.0;
            let at = (mid - from) / (to - from).max(1e-9);
            if best.is_none_or(|b| (at - 0.5).abs() < (b.0 - 0.5).abs() - 1e-6) {
                best = Some((at, mid, i));
            }
        }
        if let Some((at, mid, i)) = best {
            let (a, b) = all.split_at(i);
            let (mut one, mut two) = (part, part);
            (one[k][1], two[k][0]) = (mid, mid);
            return Some(Cut::Two {
                beside: k == 0,
                at,
                first: Box::new(cuts_of(a, one)?),
                then: Box::new(cuts_of(b, two)?),
            });
        }
    }
    None
}

/// How well a title fits an earlier one: 1 if it is the same, else by how much of it matches at the
/// start and the end. "Inbox (3) – Mail" was "Inbox – Mail".
pub fn likeness(was: &str, now: &str) -> f64 {
    if was == now {
        return 1.0;
    }
    let (a, b): (Vec<char>, Vec<char>) = (was.chars().collect(), now.chars().collect());
    let most = a.len().max(b.len()).max(1);
    let begins = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let ends = a[begins..].iter().rev().zip(b[begins..].iter().rev()).take_while(|(x, y)| x == y).count();
    0.9 * (begins + ends) as f64 / most as f64
}

/// Which old window is which new one: the best match first, and the order decides between equal ones.
pub fn matched(was: &[(u64, String)], now: &[(String, String)]) -> Vec<(u64, String)> {
    let mut all: Vec<(f64, usize, usize)> = vec![];
    for (i, w) in was.iter().enumerate() {
        all.extend(now.iter().enumerate().map(|(j, n)| (likeness(&w.1, &n.1), i, j)));
    }
    all.sort_by(|a, b| b.0.total_cmp(&a.0).then((a.1, a.2).cmp(&(b.1, b.2))));
    let (mut a, mut b, mut found) = (HashSet::new(), HashSet::new(), vec![]);
    for (_, i, j) in all {
        if !a.contains(&i) && !b.contains(&j) {
            (a.insert(i), b.insert(j));
            found.push((was[i].0, now[j].0.clone()));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    fn was(who: u64) -> Was {
        Was { who, app: "a".into(), title: format!("t{who}"), ..Was::default() }
    }
    fn space(name: &str, wins: &[u64], front: u64) -> Space {
        Space {
            name: name.into(),
            front: Some(front).filter(|f| *f > 0),
            wins: wins.iter().map(|w| was(*w)).collect(),
            ..Space::default()
        }
    }
    fn desk(spaces: Vec<Space>, shown: &[&str]) -> Kept {
        Kept { spaces, shown: shown.iter().map(|s| s.to_string()).collect(), ..Kept::default() }
    }
    fn on(k: &Kept, name: &str) -> Vec<u64> {
        k.space(name).map(|s| s.wins.iter().map(|w| w.who).collect()).unwrap_or_default()
    }
    /// The window that has the keyboard.
    fn focus(k: &Kept) -> Option<u64> {
        k.space(&k.shown[k.used])?.front
    }
    fn change(k: &mut Kept, who: u64, f: impl FnOnce(&mut Was)) {
        f(k.spaces.iter_mut().flat_map(|s| &mut s.wins).find(|w| w.who == who).unwrap());
    }
    /// xmonad as it was left: three tiles, one floating window, one put away, a scratchpad.
    fn xmonad() -> Kept {
        let mut k = desk(
            vec![
                Space { own: "Tall #=2=".into(), ..space("one", &[2, 1, 3, 4, 5], 1) },
                Space { own: "BSP".into(), ..space("two", &[6], 6) },
            ],
            &["one"],
        );
        change(&mut k, 4, |w| w.float = Some([(1, 6), (1, 6), (2, 3), (2, 3)]));
        change(&mut k, 5, |w| w.away = true);
        (k.away, k.pads, k.more) = (vec![5], vec![was(7)], vec![("Adopted".into(), "x".into())]);
        k
    }
    /// niri after that crossing.
    fn niri() -> Kept {
        let mut k =
            desk(vec![space("one", &[2, 1, 3, 4], 1), space("two", &[6], 6), space(AWAY, &[5, 7], 5)], &["one"]);
        change(&mut k, 4, |w| w.float = Some([(267, 1600), (167, 1000), (1067, 1600), (667, 1000)]));
        k
    }
    #[test]
    fn there_and_back_is_as_it_was() {
        assert_eq!(
            after(&xmonad(), &niri(), &niri(), true),
            xmonad(),
            "to the last part of a place, and with its own words"
        );
        assert_eq!(after(&niri(), &xmonad(), &xmonad(), false), niri());
    }
    /// "mail" is "6" elsewhere. Both of its windows close there, another opens, and nobody changes
    /// workspace: the new one belongs on "mail", and that is the workspace shown.
    #[test]
    fn a_workspace_keeps_its_name_when_all_on_it_is_new() {
        let old = desk(vec![space("one", &[1], 1), space("mail", &[2, 3], 2)], &["mail"]);
        let came = desk(vec![space("one", &[1], 1), space("6", &[2, 3], 2)], &["6"]);
        let k = after(&old, &came, &desk(vec![space("one", &[1], 1), space("6", &[4], 4)], &["6"]), true);
        assert_eq!(
            (on(&k, "mail"), on(&k, "6"), k.shown.clone(), focus(&k)),
            (vec![4], vec![], vec!["mail".to_string()], Some(4))
        );
        // It was empty there already.
        let (old, came) = (
            desk(vec![space("one", &[1], 1), space("mail", &[], 0)], &["mail"]),
            desk(vec![space("one", &[1], 1), space("6", &[], 0)], &["6"]),
        );
        let k = after(&old, &came, &desk(vec![space("one", &[1], 1), space("6", &[4], 4)], &["6"]), true);
        assert_eq!((on(&k, "mail"), focus(&k)), (vec![4], Some(4)));
        // But a new workspace beside "mail", which has that name here too, is a different one.
        let old = desk(vec![space("mail", &[2], 2)], &["mail"]);
        let k = after(&old, &old, &desk(vec![space("mail", &[2], 2), space("6", &[4], 4)], &["6"]), true);
        assert_eq!((on(&k, "mail"), on(&k, "6"), k.shown.clone()), (vec![2], vec![4], vec!["6".to_string()]));
    }
    /// "mail" was split there: one of its windows arrived late and stood on "7". Only one of the two
    /// workspaces can be "mail" here, and the other is the one that screen showed.
    #[test]
    fn two_workspaces_do_not_become_one() {
        let old = desk(vec![space("mail", &[1, 2, 3], 1), space("other", &[], 0)], &["mail", "other"]);
        let came = desk(vec![space("6", &[1, 3], 1), space("7", &[2], 2)], &["6", "7"]);
        let left = Kept { used: 1, ..desk(vec![space("6", &[1, 3], 1), space("7", &[2], 2)], &["7", "6"]) };
        let k = after(&old, &came, &left, true);
        assert_eq!((k.shown.clone(), k.used), (vec!["other".to_string(), "mail".into()], 1));
        assert_eq!(on(&k, "mail"), [1, 2, 3], "each window is still at home");
        // Whichever is listed first, "mail" is where most of its windows are.
        let turned = |k: &Kept| Kept { spaces: k.spaces.iter().rev().cloned().collect(), ..k.clone() };
        assert_eq!(after(&old, &turned(&came), &turned(&left), true).shown, ["other", "mail"]);
        // A new window on "7" does not go to "mail" either.
        let left = Kept { used: 1, ..desk(vec![space("6", &[1, 3], 1), space("7", &[2, 4], 4)], &["7", "6"]) };
        let k = after(&old, &came, &left, true);
        assert_eq!((on(&k, "mail"), on(&k, "other")), (vec![1, 2, 3], vec![4]));
        // Nor does one whose window came from "mail", if "mail" is there too.
        let came = desk(vec![space("mail", &[1, 3], 1), space("7", &[2], 2)], &["mail", "7"]);
        let k = after(&old, &came, &Kept { shown: vec!["7".into(), "mail".into()], ..came.clone() }, true);
        assert_eq!(k.shown, ["other", "mail"]);
    }
    #[test]
    fn what_floats_lies_as_it_was_put() {
        // Put with 3 on top, and they opened in the order 3, 1, 2. 4 is a tile.
        let floats = |used: &[(u64, u64)]| {
            let mut k = desk(vec![space("one", &used.iter().map(|w| w.0).chain([4]).collect::<Vec<_>>(), 4)], &["one"]);
            for (who, when) in used {
                change(&mut k, *who, |w| {
                    (w.float, w.used, w.over) =
                        (Some([(1, 9), (1, 9), (1, 3), (1, 3)]), *when, used.iter().filter(|o| o.1 <= *when).count())
                });
            }
            k
        };
        let (put, came) = (floats(&[(1, 1), (2, 2), (3, 3)]), floats(&[(1, 20), (2, 30), (3, 10)]));
        let then = |used: &[(u64, u64)]| {
            let mut left = floats(used);
            lies(&mut left, &came, &put);
            let mut all: Vec<&Was> = left.spaces[0].wins.iter().filter(|w| w.float.is_some()).collect();
            all.sort_by_key(|w| w.over);
            all.iter().map(|w| w.who).collect::<Vec<_>>()
        };
        assert_eq!(then(&[(1, 20), (2, 30), (3, 10)]), [1, 2, 3], "nothing was done");
        assert_eq!(then(&[(1, 20), (2, 40), (3, 10)]), [1, 3, 2], "one was used, and that was the last one before too");
        assert_eq!(then(&[(1, 50), (2, 40), (3, 10)]), [3, 2, 1]);
        assert_eq!(then(&[(1, 20), (2, 30), (3, 10), (5, 40)]), [1, 2, 3, 5], "a new one");
        assert_eq!(then(&[(1, 20), (3, 10)]), [1, 3], "one was closed");
    }
    #[test]
    fn the_first_time_there() {
        let k = after(&Kept::default(), &xmonad(), &xmonad(), false);
        assert_eq!((on(&k, "one"), on(&k, "two"), on(&k, AWAY)), (vec![2, 1, 3, 4], vec![6], vec![5, 7]));
        assert_eq!(
            (focus(&k), k.get(4).unwrap().float, k.get(5).unwrap().away),
            (Some(1), xmonad().get(4).unwrap().float, false)
        );
        assert!(k.space("one").unwrap().own.is_empty() && k.more.is_empty(), "nobody else knows xmonad's words");
        let hides = after(&Kept::default(), &niri(), &niri(), true);
        assert_eq!(
            hides.space("one").unwrap().wins.iter().filter(|w| w.away).count(),
            2,
            "what stood on that workspace is put away there"
        );
    }
    #[test]
    fn what_was_done_in_between_is_the_newer_truth() {
        let mut left = niri();
        // 3 closed, 8 opened behind 2, 6 went to the first workspace, 5 was taken out again, 1 now floats.
        left.spaces = vec![space("one", &[2, 8, 1, 4, 6], 8), space("two", &[5], 5), space(AWAY, &[7], 0)];
        change(&mut left, 4, |w| w.float = niri().get(4).unwrap().float);
        change(&mut left, 1, |w| w.float = Some([(0, 1), (0, 1), (1, 2), (1, 2)]));
        left.shown = vec!["two".into()];
        let k = after(&xmonad(), &niri(), &left, true);
        assert_eq!(
            (on(&k, "one"), on(&k, "two")),
            (vec![2, 8, 6, 1, 4], vec![5]),
            "those that float have no place among them"
        );
        assert_eq!(
            (k.get(1).unwrap().float.is_some(), k.get(4).unwrap().float),
            (true, xmonad().get(4).unwrap().float)
        );
        assert_eq!(
            (k.get(5).unwrap().away, k.away.len(), k.pads.len(), &k.shown[0][..], focus(&k)),
            (false, 0, 1, "two", Some(5))
        );
        assert_eq!((k.space("one").unwrap().front, &k.space("one").unwrap().own[..]), (Some(8), "Tall #=2="));
    }
    #[test]
    fn an_order_somebody_changed_stays_changed() {
        let old = desk(vec![space("one", &[1, 2, 3, 4], 1)], &["one"]);
        // The other desktop had its own order from the start: that is not a change.
        let came = desk(vec![space("one", &[4, 3, 2, 1], 1)], &["one"]);
        assert_eq!(on(&after(&old, &came, &came, false), "one"), [1, 2, 3, 4]);
        let left = desk(vec![space("one", &[3, 4, 2, 1], 1)], &["one"]);
        assert_eq!(on(&after(&old, &came, &left, false), "one"), [3, 4, 2, 1]);
        let left = desk(vec![space("one", &[9, 4, 3, 1], 9)], &["one"]);
        assert_eq!(on(&after(&old, &came, &left, false), "one"), [1, 3, 9, 4], "one new in front of 4, one gone");
    }
    #[test]
    fn one_that_floats_has_no_say_in_the_order() {
        let floats = |k: &mut Kept, all: &[u64]| {
            all.iter().for_each(|w| change(k, *w, |w| w.float = Some([(1, 4), (1, 4), (1, 2), (1, 2)])))
        };
        let mut old = desk(vec![space("one", &[1, 2, 5, 3], 1)], &["one"]);
        let (mut came, mut left) = (
            desk(vec![space("one", &[5, 1, 2, 3], 1)], &["one"]),
            desk(vec![space("one", &[6, 5, 2, 1, 3], 1)], &["one"]),
        );
        (floats(&mut old, &[5]), floats(&mut came, &[5]), floats(&mut left, &[5, 6]));
        assert_eq!(on(&after(&old, &came, &left, true), "one"), [2, 5, 1, 3, 6], "niri says them first");
        assert_eq!(on(&after(&old, &came, &came, true), "one"), [1, 2, 5, 3]);
    }
    #[test]
    fn another_layout_is_not_another_order() {
        let old = desk(vec![space("one", &[1, 2, 3], 1)], &["one"]);
        let came = Kept {
            by_place: true,
            ..desk(vec![Space { own: "Tall".into(), ..space("one", &[1, 2, 3], 1) }], &["one"])
        };
        let mut left = Kept {
            by_place: true,
            ..desk(vec![Space { own: "Tall".into(), ..space("one", &[3, 1, 2], 1) }], &["one"])
        };
        assert_eq!(on(&after(&old, &came, &left, true), "one"), [3, 1, 2]);
        left.spaces[0].own = "BSP".into();
        assert_eq!(on(&after(&old, &came, &left, true), "one"), [1, 2, 3], "it only stands elsewhere");
    }
    #[test]
    fn one_that_fills_the_screen_is_not_out_of_order() {
        let old = desk(vec![space("one", &[1, 2, 3], 1)], &["one"]);
        let came = Kept { by_place: true, ..desk(vec![space("one", &[1, 2, 3], 1)], &["one"]) };
        // Hyprland lists by position, and this one has none among the tiles just then.
        let mut left = Kept { by_place: true, ..desk(vec![space("one", &[2, 3, 1], 1)], &["one"]) };
        change(&mut left, 1, |w| w.full = true);
        let k = after(&old, &came, &left, true);
        assert_eq!((on(&k, "one"), k.get(1).unwrap().full), (vec![1, 2, 3], true));
        assert_eq!(on(&after(&old, &left, &came, true), "one"), [1, 2, 3], "nor when that is over");
    }
    #[test]
    fn no_longer_full_is_no_longer_over_all_of_it() {
        let mut old = desk(vec![space("one", &[1, 2], 1)], &["one"]);
        change(&mut old, 1, |w| (w.full, w.float) = (true, Some([(0, 1), (0, 1), (1, 1), (1, 1)])));
        let left = desk(vec![space("one", &[1, 2], 1)], &["one"]);
        let mut came = left.clone();
        change(&mut came, 1, |w| w.full = true);
        assert_eq!(after(&old, &came, &came, true), old);
        let k = after(&old, &came, &left, true);
        assert_eq!((k.get(1).unwrap().full, k.get(1).unwrap().float), (false, None));
    }
    /// niri's columns: 1 and 2 share the first of one workspace, 3 and 4 the first of another.
    fn columns() -> Kept {
        let mut k = desk(vec![space("one", &[1, 2, 5], 1), space("two", &[3, 4], 3)], &["one"]);
        for w in 1..=5 {
            change(&mut k, w, |x| {
                (x.with, x.tile) = if w == 5 {
                    (2, Some([(0, 1), (0, 1), (1, 2), (9, 10)]))
                } else {
                    (1, Some([(0, 1), (0, 1), (1, 2), (4, 10)]))
                }
            });
        }
        k
    }
    #[test]
    fn a_window_on_another_workspace_is_in_none_of_its_columns() {
        let came = desk(vec![space("one", &[1, 2, 5], 1), space("two", &[3, 4], 3)], &["one"]);
        let left = desk(vec![space("one", &[1, 5], 1), space("two", &[2, 3, 4], 2)], &["one"]);
        let k = after(&columns(), &came, &left, false);
        assert_eq!(on(&k, "two"), [2, 3, 4], "where it was put, and not behind them");
        let of = |name: &str| groups(&k.space(name).unwrap().wins.iter().collect::<Vec<_>>());
        assert_eq!((of("one"), of("two")), (vec![vec![1], vec![5]], vec![vec![2], vec![3, 4]]));
        assert_eq!(
            (k.get(1).unwrap().tile.unwrap()[3], k.get(3).unwrap().tile.unwrap()[3]),
            ((9, 10), (4, 10)),
            "who is left alone in a column has all of its height"
        );
        assert_eq!(after(&columns(), &came, &came, false), columns());
    }
    #[test]
    fn a_new_one_that_floats_lies_on_top() {
        let place = Some([(1, 4), (1, 4), (1, 2), (1, 2)]);
        let mut old = desk(vec![space("one", &[1, 2], 1)], &["one"]);
        for w in [1, 2] {
            change(&mut old, w, |x| (x.float, x.over) = (place, 3 - w as usize));
        }
        let mut left = desk(vec![space("one", &[1, 2, 3], 3)], &["one"]);
        for w in 1..=3 {
            change(&mut left, w, |x| x.float = place);
        }
        let mut came = left.clone();
        came.spaces[0].wins.pop();
        let k = after(&old, &came, &left, false);
        let mut all: Vec<&Was> = k.all().collect();
        all.sort_by_key(|w| w.over);
        assert_eq!(all.iter().map(|w| w.who).collect::<Vec<_>>(), [2, 1, 3]);
    }
    #[test]
    fn put_away_and_taken_out_elsewhere() {
        let mut left = niri();
        left.spaces[0] = space("one", &[2, 1, 4], 2);
        change(&mut left, 4, |w| w.float = niri().get(4).unwrap().float);
        left.spaces[2] = space(AWAY, &[5, 7, 3], 5);
        let k = after(&xmonad(), &niri(), &left, true);
        assert_eq!(
            (k.away.clone(), on(&k, "one")),
            (vec![3, 5], vec![2, 1, 3, 4, 5]),
            "3 was put with those, so it is put away; the last one first"
        );
    }
    #[test]
    fn a_workspace_with_another_name_there() {
        let old = desk(vec![space("one", &[1], 1), space("mail", &[2, 3], 2)], &["mail", "one"]);
        let came = desk(vec![space("one", &[1], 1), space("6", &[2, 3], 2)], &["6", "one"]);
        let mut left = came.clone();
        left.spaces[1] = space("6", &[2, 3, 4], 4);
        let k = after(&old, &came, &left, true);
        assert_eq!(
            (on(&k, "mail"), on(&k, "6"), &k.shown[..], focus(&k)),
            (vec![2, 3, 4], vec![], &["mail".to_string(), "one".into()][..], Some(4))
        );
        left.shown = vec!["one".into(), "6".into()];
        assert_eq!(after(&old, &came, &left, true).shown, ["one", "mail"]);
        left.shown = vec!["one".into()];
        left.used = 1;
        assert_eq!(
            (after(&old, &came, &left, true).shown, after(&old, &came, &left, true).used),
            (vec!["one".to_string()], 0),
            "a screen was pulled out"
        );
    }
    /// Whatever was opened, closed, moved and put away on the way through three desktops: no window
    /// is lost or there twice, and one that nobody touched is where it was.
    #[test]
    fn nothing_is_lost_whatever_was_done() {
        let mut seed = 11u64;
        let mut dice = move |n: u64| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) % n
        };
        for round in 0..2000 {
            let names = ["one", "two", "three", AWAY];
            let mut deal = |hides: bool, all: &[u64]| {
                let mut k = desk(
                    names[..3 + !hides as usize].iter().map(|n| space(n, &[], 0)).collect(),
                    &[names[dice(3) as usize]],
                );
                for w in all {
                    let mut x = was(*w);
                    x.float = (dice(4) == 0).then(|| [(dice(50) as i64, 100), (dice(50) as i64, 100), (1, 2), (1, 2)]);
                    x.away = hides && dice(5) == 0;
                    if x.away {
                        k.away.push(*w);
                    }
                    let n = dice(k.spaces.len() as u64) as usize;
                    let at = dice(k.spaces[n].wins.len() as u64 + 1) as usize;
                    k.spaces[n].wins.insert(at, x);
                }
                for s in &mut k.spaces {
                    s.front = s.wins.iter().find(|w| !w.away).map(|w| w.who);
                }
                k
            };
            let all: Vec<u64> = (1..=1 + round % 9).collect();
            let old = deal(true, &all);
            let came = deal(false, &all);
            let same = after(&old, &came, &came, true);
            let told = |k: &Kept| {
                let mut a: Vec<_> = k.all().map(|w| w.who).collect();
                a.sort();
                a
            };
            assert_eq!((told(&same), &same.spaces, &same.away), (all.clone(), &old.spaces, &old.away));
            let new: Vec<u64> = all.iter().copied().filter(|w| w % 3 != round % 3).chain([20, 21]).collect();
            let left = deal(false, &new);
            let k = after(&old, &came, &left, true);
            let mut want = new.clone();
            want.sort();
            assert_eq!(told(&k), want);
            for w in &new {
                if old.get(*w).is_some() && came.place(*w) == left.place(*w) {
                    assert_eq!(k.place(*w), old.place(*w));
                } else if let Some(Place::On(s)) = left.place(*w) {
                    assert_eq!(k.place(*w), Some(Place::On(s)));
                } else {
                    assert_eq!(k.place(*w), Some(Place::Away));
                }
            }
            for s in &k.spaces {
                assert!(s.front.is_none_or(|f| s.wins.iter().any(|w| w.who == f)), "in front is one that is there");
            }
        }
    }
    #[test]
    fn a_window_that_came_late_is_known_from_then_on() {
        let mut came = desk(vec![space("one", &[1, 3], 1)], &["one"]);
        let now = desk(vec![space("one", &[1, 2, 3], 1), space("two", &[4], 4)], &["one"]);
        for w in [2, 4, 1, 9] {
            came.learn(w, &now);
        }
        assert_eq!((on(&came, "one"), on(&came, "two")), (vec![1, 2, 3], vec![4]));
    }
    #[test]
    fn columns_stand_where_their_first_window_does() {
        let mut wins: Vec<Was> = [1, 2, 3, 4, 5].map(was).to_vec();
        (wins[0].with, wins[1].with, wins[3].with) = (7, 8, 7);
        assert_eq!(groups(&wins.iter().collect::<Vec<_>>()), [vec![1, 4], vec![2], vec![3], vec![5]]);
    }
    #[test]
    fn how_the_tiles_came_to_be_cut() {
        // One on the left, a third as wide; beside it two above one.
        let tiles = [
            (1, [0.0, 0.0, 0.3, 1.0]),
            (2, [0.32, 0.0, 0.33, 0.5]),
            (3, [0.67, 0.0, 0.33, 0.5]),
            (4, [0.32, 0.52, 0.68, 0.48]),
        ];
        let Some(Cut::Two { beside: true, at, first, then }) = cuts(&tiles) else { panic!() };
        assert!((at - 0.32 / 1.02).abs() < 0.01 && *first == Cut::One(1), "{at}");
        let Cut::Two { beside: false, first: upper, then: lower, .. } = *then else { panic!() };
        assert_eq!((upper.first(), *lower), (2, Cut::One(4)));
        // Four around a hole in the middle: no cut produces that.
        assert_eq!(
            cuts(&[
                (1, [0.0, 0.0, 0.6, 0.3]),
                (2, [0.7, 0.0, 0.3, 0.6]),
                (3, [0.4, 0.7, 0.6, 0.3]),
                (4, [0.0, 0.4, 0.3, 0.6])
            ]),
            None
        );
    }
    /// Measured on Hyprland 0.57 with "mfact exact 0.66" at 1280 by 800.
    #[test]
    fn shares_are_as_hyprland_counts_them() {
        let dots = |x: f64, y: f64, w: f64, h: f64| [x / 1280.0, y / 800.0, w / 1280.0, h / 800.0];
        let tiles = [
            (1, dots(10.0, 56.0, 827.0, 734.0)),
            (2, dots(847.0, 56.0, 423.0, 362.0)),
            (3, dots(847.0, 428.0, 423.0, 362.0)),
        ];
        let Some(Cut::Two { at, then, .. }) = cuts(&tiles) else { panic!() };
        assert!((at * 1260.0 - 0.66 * 1260.0).abs() < 0.5, "{at}");
        let Cut::Two { beside: false, at, .. } = *then else { panic!() };
        assert!((at - 0.5).abs() < 1e-9, "{at}");
    }
    /// Hyprland makes no part smaller than a twentieth, so a row of thin ones is not peeled one by one.
    #[test]
    fn many_thin_columns_are_cut_in_halves() {
        fn deep(c: &Cut) -> usize {
            match c {
                Cut::One(_) => 0,
                Cut::Two { first, then, .. } => 1 + deep(first).max(deep(then)),
            }
        }
        fn walk(c: &Cut, from: f64, wide: f64, all: &mut Vec<(usize, f64)>) {
            match c {
                Cut::One(i) => all.push((*i, from)),
                Cut::Two { at, first, then, .. } => {
                    walk(first, from, wide * at, all);
                    walk(then, from + wide * at, wide * (1.0 - at), all);
                }
            }
        }
        for n in [3_usize, 40, 300] {
            // Listed in reverse: position is what counts.
            let tiles: Vec<(usize, [f64; 4])> =
                (0..n).rev().map(|i| (i, [i as f64 / n as f64, 0.0, 1.0 / n as f64, 1.0])).collect();
            let cut = cuts(&tiles).unwrap();
            let mut all = vec![];
            walk(&cut, 0.0, 1.0, &mut all);
            assert!(
                all.iter().enumerate().all(|(i, (who, from))| *who == i && (from - i as f64 / n as f64).abs() < 1e-6),
                "{n} in their places"
            );
            assert!(cut.count() == n && deep(&cut) <= n.ilog2() as usize + 1, "{n} are {} deep", deep(&cut));
        }
    }
    #[test]
    fn windows_of_one_program_by_their_titles() {
        let t = |s: &str| s.to_string();
        let was = [(1, t("Inbox (3) - Mail")), (2, t("Maps")), (3, t("New Tab"))];
        let ids = |now: &[(&str, &str)]| {
            let mut m = matched(&was, &now.iter().map(|(i, s)| (t(i), t(s))).collect::<Vec<_>>());
            m.sort();
            m
        };
        assert_eq!(ids(&[("x", "Maps"), ("y", "Inbox (12) - Mail")]), [(1, t("y")), (2, t("x"))]);
        assert_eq!(
            ids(&[("x", ""), ("y", ""), ("z", "")]),
            [(1, t("x")), (2, t("y")), (3, t("z"))],
            "no titles yet: in their order"
        );
        assert_eq!(ids(&[("x", "Maps")]), [(2, t("x"))], "nothing waits for the others");
    }
}
