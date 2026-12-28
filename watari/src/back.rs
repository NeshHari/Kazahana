//! Puts every window back where it was, whichever desktop you go to. This keeps what is remembered
//! of each desktop from one crossing to the next, and places the windows as they appear.
//!
//! They appear one after the other, and each would push the others about. So the island shows
//! pictures of them where they stood (Curtain.qml, Arrival.qml) for as long as
//! $XDG_RUNTIME_DIR/watari/arriving says 1. Once all the visible windows are there, they are
//! arranged in one go and the 1 is removed; only then does each picture move, straight to its place.

use crate::keep::crossing;
use crate::places::{Kept, after, lies, matched};
use crate::put::{Ids, Now, bring_over, heads, look, put, quiet, strip_there};
use crate::session::log;
use crate::util::*;
use crate::wm::*;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use std::{io, thread};

/// All desktops of this session. Never written to disk, because it contains window titles.
#[derive(Default)]
struct Trail {
    /// The last number given to a window.
    given: u64,
    /// How the windows of each desktop are to be arranged when you come back to it.
    kept: Vec<(Wm, Kept)>,
    /// How the last desktop was arranged when you left it, and its ids for its windows.
    left: Option<Left>,
    /// How this desktop was arranged once everything was in its place.
    came: Option<Kept>,
    /// How it was asked to arrange them.
    put: Option<Kept>,
    /// The ids of this desktop for its windows, and our numbers.
    ids: Ids,
    /// The processes started here for a window, and its number.
    started: Vec<(i32, u64)>,
    /// How this desktop is to be arranged, while windows are still missing.
    waits: Option<Kept>,
    /// A desktop has been left, and the next has not arrived yet.
    under_way: bool,
    /// Goes up with each crossing, so that whatever still waits for the last one gives up.
    turn: u64,
}
struct Left {
    kept: Kept,
    ids: Ids,
    /// The process of each window.
    pids: HashMap<u64, i32>,
}
static TRAIL: Mutex<Option<Trail>> = Mutex::new(None);
fn trail<T>(f: impl FnOnce(&mut Trail) -> T) -> T {
    f(TRAIL.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default())
}

/// So long terminals that are in their places and still empty are waited for. The island opens 400 ms after the last
/// window came, whatever we say (Arrival.qml); it is to hear of this before.
const DRAWN: u64 = 300;
/// From when a terminal knows what to show until it can be seen. A Ghostty that has just started took 60 to 110 ms.
const FRAMES: Duration = Duration::from_millis(100);
/// True once all of these keepers' windows show what runs in them.
fn drawn(ids: Vec<String>) -> Arc<AtomicBool> {
    let all = Arc::new(AtomicBool::new(ids.is_empty()));
    let to = all.clone();
    // Beside the rest, as a keeper that hangs answers late.
    thread::spawn(move || {
        let until = Instant::now() + patience(DRAWN);
        while !ids.iter().all(|id| crossing::knows(id).is_some_and(|long| long >= FRAMES)) {
            if Instant::now() > until {
                return;
            }
            thread::sleep(Duration::from_millis(5));
        }
        to.store(true, SeqCst);
    });
    all
}

fn arriving(yes: bool) {
    let _ = write(&own().join("arriving"), if yes { "1\n" } else { "\n" });
}

/// Our number for a window of this desktop; 0 if it has none.
pub fn who(id: &str) -> u64 {
    trail(|t| t.ids.get(id).copied().unwrap_or(0))
}

/// This process was started to bring this window back.
pub fn started(pid: i32, who: u64) {
    trail(|t| t.started.push((pid, who)));
}
/// Gives a number to each window of this desktop that has none. One that has just come back keeps its
/// own, also if a crossing begins before `came` has heard of it: with a new number it would count as
/// another window, and the old one as still on its way, and be opened once more.
fn number(t: &mut Trail, wins: &[Win]) {
    for w in wins {
        if !t.ids.contains_key(&w.id) {
            let own = t
                .started
                .iter()
                .find(|(pid, who)| *who > 0 && w.pid > 1 && crate::resume::comes_from(w.pid, *pid))
                .map(|s| s.1);
            let who = own.filter(|who| !t.ids.values().any(|has| has == who)).unwrap_or_else(|| {
                t.given += 1;
                t.given
            });
            t.ids.insert(w.id.clone(), who);
        }
    }
}
/// The same, before `leave`: session.rs lists the program of each window under its number right away,
/// because after a crash of the desktop the programs are gone and cannot be listed any more.
pub fn know(wins: &[Win]) {
    trail(|t| number(t, wins));
}

/// Before the windows close, and once there is a picture of them: note how everything stands
/// here, and what that means for the other desktops.
pub fn leave(wm: Wm, env: &Env, desk: &Value) {
    let wins = all(desk);
    let ids: Ids = trail(|t| {
        t.turn += 1;
        number(t, &wins);
        t.ids.retain(|id, _| wins.iter().any(|w| w.id == *id));
        t.ids.clone()
    });
    let mut left = look(wm, env, desk, &ids);
    trail(|t| {
        let mut came = t.came.take();
        if let (Some(came), Some(put), true) = (&came, t.put.take(), wm == Niri) {
            lies(&mut left, came, &put);
        }
        // Some may not have appeared yet. They go on from here as if they had.
        if let Some(want) = t.waits.take() {
            for w in want.all().filter(|w| !ids.values().any(|i| *i == w.who)) {
                left.learn(w.who, &want);
                came.iter_mut().for_each(|c| c.learn(w.who, &want));
            }
        }
        remember(&mut t.kept, wm, &left, came.as_ref());
        let pids = wins.iter().filter_map(|w| Some((*ids.get(&w.id)?, w.pid))).collect();
        t.left = Some(Left { kept: left, ids, pids });
        t.under_way = true;
    });
    arriving(true);
}
/// This desktop is remembered as it is; the others as they were, plus what was done here since.
fn remember(all: &mut Vec<(Wm, Kept)>, wm: Wm, left: &Kept, came: Option<&Kept>) {
    all.retain(|(o, _)| *o != wm);
    for (o, kept) in all.iter_mut() {
        *kept = after(kept, came.unwrap_or(left), left, *o == Xmonad);
    }
    all.push((wm, left.clone()));
}

struct State {
    ids: HashMap<u64, String>,
    /// The windows that were there before, or have been dealt with.
    seen: HashSet<String>,
    /// The workspaces of this desktop, as `Win::ws` counts them.
    names: Vec<String>,
    /// The window in front on each workspace, and what was visible, before the last one appeared.
    fronts: HashMap<String, String>,
    view: Option<(Vec<String>, usize)>,
    /// The window this code put in front on each workspace. If another one is, the user chose it.
    set: HashMap<String, String>,
    /// Another window that is in front instead, and since when.
    other: HashMap<String, (String, Instant)>,
    /// The visible windows are in their places.
    put: bool,
    /// The island has been told so.
    told: bool,
    /// Since when they are, and whether the terminals among them show what runs in them.
    drawn: Option<(Instant, Arc<AtomicBool>)>,
    gone: Gone,
    /// You have gone to another window or workspace before the windows were arranged.
    chose: bool,
    began: Instant,
    last: Instant,
    /// Appeared, but not arranged yet.
    fresh: Vec<u64>,
    /// For each program with several windows: its process now, and when its first window appeared.
    first: HashMap<usize, (i32, Instant)>,
}
pub struct Back {
    wm: Wm,
    env: Env,
    want: Kept,
    /// The window you were in when you left.
    used: Option<u64>,
    /// Programs that open their windows themselves: for each, the numbers of all of them.
    several: Vec<Vec<u64>>,
    /// Which keeper (keep.rs) has the terminal in front in this window.
    kept: Vec<(u64, String)>,
    turn: u64,
    filled: Mutex<HashSet<String>>,
    state: Mutex<State>,
}

/// Whether the window in front was put there by us or chosen by the user. While surfaces come and
/// go, Hyprland gives the keyboard to others for a moment (curtain.lua), so a window we did not put
/// in front counts only once it has stayed there.
fn chosen(
    set: Option<&String>,
    other: &mut HashMap<String, (String, Instant)>,
    name: &str,
    id: &str,
    stays: Duration,
) -> bool {
    if set.is_none_or(|s| s == id) {
        other.remove(name);
        return true;
    }
    match other.get(name) {
        Some((o, since)) if o == id => since.elapsed() >= stays,
        _ => {
            other.insert(name.into(), (id.into(), Instant::now()));
            false
        }
    }
}

/// The window you were in, once it has had the keyboard here; and since when it has it no more.
#[derive(Default)]
struct Gone {
    had: Option<String>,
    off: Option<Instant>,
}
impl Gone {
    /// Whether you have gone elsewhere: another window (`now`) has had the keyboard for this long, or
    /// another workspace is seen (not `home`).
    fn elsewhere(&mut self, used: &str, home: bool, now: Option<&str>, stays: Duration) -> bool {
        if self.had.as_deref() != Some(used) {
            self.had = now.filter(|n| home && *n == used).map(String::from);
            self.off = None;
        } else if home && now.is_none_or(|n| n == used) {
            self.off = None;
        } else {
            return self.off.get_or_insert_with(Instant::now).elapsed() >= stays;
        }
        false
    }
}

impl Back {
    /// `apps`: the programs whose windows will open. `terminal`: whether each window of a program is opened separately.
    /// `kept`: the windows with a kept terminal, and its keeper.
    pub fn new(
        wm: Wm,
        env: &Env,
        apps: &[&str],
        terminal: &dyn Fn(&str) -> bool,
        kept: Vec<(u64, String)>,
    ) -> Arc<Back> {
        let here = wm.windows(env).unwrap_or_default();
        let (want, several, ids, stayed, turn) = trail(|t| {
            let coming = std::mem::take(&mut t.under_way);
            let left = t.left.as_ref().filter(|_| coming || !apps.is_empty());
            let want = match (left, t.kept.iter().find(|(o, _)| *o == wm)) {
                (None, _) => Kept::default(),
                (_, Some((_, k))) => k.clone(),
                (Some(l), None) => after(&Kept::default(), &l.kept, &l.kept, wm == Xmonad),
            };
            let mut programs: HashMap<i32, Vec<u64>> = HashMap::new();
            for (w, pid) in left
                .iter()
                .flat_map(|l| l.kept.all().filter_map(|w| Some((w, *l.pids.get(&w.who)?))))
                .filter(|(w, _)| !terminal(&w.app))
            {
                programs.entry(pid).or_default().push(w.who);
            }
            // The crossing was called off, and the windows that refused to close are still there.
            let ids: HashMap<u64, String> = left
                .iter()
                .flat_map(|l| {
                    here.iter().filter_map(|w| {
                        Some((*l.ids.get(&w.id).filter(|who| l.pids.get(who) == Some(&w.pid))?, w.id.clone()))
                    })
                })
                .collect();
            t.ids = ids.iter().map(|(who, id)| (id.clone(), *who)).collect();
            t.started.clear();
            t.waits = Some(want.clone()).filter(|w| !w.spaces.is_empty());
            let several = programs.into_values().filter(|p| p.len() > 1).collect();
            (want, several, ids.clone(), !ids.is_empty(), t.turn)
        });
        let state = State {
            ids,
            seen: here.into_iter().map(|w| w.id).collect(),
            names: vec![],
            fronts: HashMap::new(),
            view: None,
            set: HashMap::new(),
            other: HashMap::new(),
            gone: Gone::default(),
            chose: false,
            put: stayed,
            told: stayed,
            drawn: None,
            began: Instant::now(),
            last: Instant::now(),
            fresh: vec![],
            first: HashMap::new(),
        };
        let used = want.shown.get(want.used).and_then(|n| want.spaces.iter().find(|s| s.name == *n)?.front);
        let back = Arc::new(Back {
            wm,
            env: env.clone(),
            want,
            used,
            several,
            kept,
            turn,
            filled: Mutex::default(),
            state: Mutex::new(state),
        });
        back.quiet(if back.idle() { &[] } else { apps });
        if back.idle() || stayed {
            arriving(false);
        } else {
            wm.get_ready(env);
            // Before the first of them appears, so that no change of workspace is seen.
            let view = Some((back.want.shown.clone(), back.want.used));
            back.tried(put(
                wm,
                env,
                &Now {
                    want: &back.want,
                    ids: &HashMap::new(),
                    only: None,
                    fronts: &HashMap::new(),
                    view,
                    first: true,
                    whole: false,
                    filled: &back.filled,
                },
            ));
        }
        back
    }
    /// The windows of these programs open without the keyboard, except the first.
    fn quiet(&self, apps: &[&str]) {
        quiet(self.wm, &self.env, apps)
            .unwrap_or_else(|e| log(&format!("the windows that come back may take the keyboard: {e}")));
    }
    /// Said just before this one is started: on Hyprland it opens on its workspace at once, if that is not seen. It
    /// would open on the one you look at otherwise, and shine through it as it goes (hypr/quiet.lua).
    pub fn heads(&self, app: &str, who: u64) {
        if self.wm != Hyprland || self.idle() || self.several.iter().any(|all| all.contains(&who)) {
            return;
        }
        let there = self.want.of(who).filter(|s| s.name != crate::places::AWAY && !self.want.shown.contains(&s.name));
        self.tried(heads(&self.env, app, there.map(|s| &s.name[..])));
    }
    /// Whether this is the window you were in, or its program opens that one.
    pub fn is_used(&self, who: u64) -> bool {
        self.used.is_some_and(|u| u == who || self.several.iter().any(|all| all.contains(&u) && all.contains(&who)))
    }
    fn idle(&self) -> bool {
        self.want.spaces.is_empty()
    }
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn tried<T: Default>(&self, r: io::Result<T>) -> T {
        r.unwrap_or_else(|e| {
            log(&format!("could not put the windows of {} back where they were: {e}", self.wm.name()));
            T::default()
        })
    }

    /// The order in which to open them: the one you were in, then the visible ones, and each so that
    /// it opens where it belongs. The first one keeps the keyboard, and on niri a new window goes
    /// behind the one in front.
    pub fn first(&self, who: u64) -> (bool, bool, usize, usize) {
        let later = !self.is_used(who);
        let Some(i) = self.want.spaces.iter().position(|s| s.wins.iter().any(|w| w.who == who)) else {
            return (later, true, usize::MAX, 0);
        };
        let s = &self.want.spaces[i];
        let at = |who: u64| s.wins.iter().position(|w| w.who == who).unwrap_or(0);
        let (shown, mine) = (self.want.shown.contains(&s.name), at(who));
        let front = s.front.map_or(0, at);
        let n = match self.wm != Niri {
            true => mine,
            false if mine == front => 0,
            false if mine > front => s.wins.len() - mine,
            false => s.wins.len() + mine,
        };
        (later, !shown, i, n)
    }

    /// Every window there is. This also notes which one has been put in front.
    pub fn windows(&self) -> Vec<Win> {
        let Ok(desk) = self.wm.desk(&self.env) else { return vec![] };
        let wins = all(&desk);
        let names: Vec<String> =
            desk["ws"].as_array().into_iter().flatten().map(|w| w["name"].as_str().unwrap_or("").to_string()).collect();
        let mut s = self.state();
        s.names = names.clone();
        let shown = desk["screens"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|x| names.get(x["ws"].as_u64()? as usize).cloned())
            .collect();
        let view = (shown, desk["focus"].as_u64().unwrap_or(0) as usize);
        if s.put {
            // Windows that open do not change what is seen: that was you.
            s.view = Some(view.clone());
        } else {
            self.watch(&mut s, &wins, &view);
        }
        if !s.put && s.chose {
            for w in wins.iter().filter(|w| w.front && w.ws != PAD) {
                s.fronts.extend(names.get(w.ws).map(|name| (name.clone(), w.id.clone())));
            }
            s.view = Some(view);
            return wins;
        }
        // A window that has just opened has the keyboard only for that reason.
        if s.fresh.is_empty() && wins.iter().all(|w| s.seen.contains(&w.id)) {
            for w in wins.iter().filter(|w| w.front && w.ws != PAD) {
                let Some(name) = names.get(w.ws) else { continue };
                let State { set, other, fronts, .. } = &mut *s;
                if chosen(set.get(name), other, name, &w.id, patience(100)) || !fronts.contains_key(name) {
                    fronts.insert(name.clone(), w.id.clone());
                }
            }
            s.fronts.retain(|name, id| wins.iter().any(|w| w.id == *id && names.get(w.ws) == Some(name)));
            s.view = Some(view);
        }
        wins
    }
    /// Notes whether you have gone elsewhere before all windows are there. No window that opens
    /// takes the keyboard, so if the one you were in has had it and another one has it now, or you
    /// see another workspace, that was you.
    fn watch(&self, s: &mut State, wins: &[Win], view: &(Vec<String>, usize)) {
        let Some(used) = self.used.and_then(|u| s.ids.get(&u).cloned()) else { return };
        // Hyprland gives the keyboard to another for a moment when the curtain goes (curtain.lua).
        let stays = if self.wm == Hyprland { patience(100) } else { Duration::ZERO };
        let home = view.0 == self.want.shown && view.1 == self.want.used;
        let now = wins.iter().find(|w| w.focus).map(|w| &w.id[..]);
        if s.gone.elsewhere(&used, home, now, stays) && !s.chose {
            s.chose = true;
            // The window to compare with: another one in front there is your choice.
            s.set.insert(self.want.shown[self.want.used].clone(), used);
        }
    }
    /// The one you were in gets the keyboard as soon as it is there, if another one was sooner.
    fn give(&self, news: &[(Win, u64)], all: &[Win]) {
        let s = self.state();
        let used = self.used.and_then(|u| s.ids.get(&u).cloned()).filter(|_| !s.put && !s.chose);
        drop(s);
        if let Some(used) = used.filter(|u| news.iter().any(|(w, _)| w.id == *u))
            && !all.iter().any(|w| w.focus && w.id == used)
        {
            self.tried(self.wm.focus(&self.env, &used));
        }
    }

    /// Some windows have appeared: asked for by Watari, or opened by a program or the user. Each comes with the
    /// number of the one that was asked for.
    pub fn came(&self, news: &[(Win, u64)], all: &[Win]) {
        if news.is_empty() || self.idle() {
            return;
        }
        let mut s = self.state();
        s.seen.extend(news.iter().map(|(w, _)| w.id.clone()));
        let (mut over, mut touched, mut before) = (vec![], vec![], None);
        for (w, was) in news {
            // Another window of a program that is there already, or the first of one that had several.
            let program = s
                .first
                .iter()
                .find(|(_, f)| f.0 == w.pid)
                .map(|(i, _)| *i)
                .or_else(|| self.several.iter().position(|all| all.contains(was)));
            let who = match program {
                Some(i) => {
                    s.first.entry(i).or_insert_with(|| (w.pid, Instant::now()));
                    self.tell_apart(&mut s, i, w.pid, all);
                    s.ids.iter().find(|(_, id)| **id == w.id).map(|(who, _)| *who)
                }
                None => Some(*was).filter(|w| *w > 0),
            };
            let Some(who) = who else { continue };
            s.ids.insert(who, w.id.clone());
            s.last = Instant::now();
            if !s.fresh.contains(&who) {
                s.fresh.push(who);
            }
            trail(|t| {
                if t.turn == self.turn {
                    t.ids.insert(w.id.clone(), who);
                }
            });
            // On the workspace where it opened, another one gets the keyboard back.
            touched.extend(s.names.get(w.ws).cloned());
            if let Some(x) = self.want.of(who) {
                if let Some(on) = s.names.get(w.ws).filter(|on| **on != x.name && s.put) {
                    before = s.fronts.get(on).filter(|f| **f != w.id).cloned();
                }
                touched.push(x.name.clone());
                over.push((x.name.clone(), w.id.clone()));
            }
        }
        drop(s);
        // Straight to its workspace, which for most of them is not a visible one.
        if self.wm == Xmonad {
            self.settle(touched, false);
            return self.give(news, all);
        }
        self.tried(bring_over(self.wm, &self.env, &over));
        self.give(news, all);
        // The new window had the focus because it opened. When it leaves for its workspace, Hyprland
        // focuses any other window, which would look as if the user had chosen it.
        if let (Hyprland, Some(f)) = (self.wm, before) {
            self.tried(self.wm.focus(&self.env, &f));
        }
    }
    /// Which window of a program is which, as far as their titles say. Titles can change while they
    /// load, so the windows already dealt with are looked at again.
    fn tell_apart(&self, s: &mut State, program: usize, pid: i32, all: &[Win]) {
        let mine = &self.several[program];
        let titles: Vec<(u64, String)> =
            self.want.all().filter(|w| mine.contains(&w.who)).map(|w| (w.who, w.title.clone())).collect();
        let here: Vec<(String, String)> = all
            .iter()
            .filter(|w| w.pid == pid && s.seen.contains(&w.id))
            .map(|w| (w.id.clone(), w.title.clone()))
            .collect();
        for (who, id) in matched(&titles, &here) {
            if s.ids.get(&who) != Some(&id) {
                s.ids.retain(|_, i| *i != id);
                s.ids.insert(who, id.clone());
                s.fresh.push(who);
                trail(|t| {
                    if t.turn == self.turn {
                        t.ids.insert(id, who);
                    }
                });
            }
        }
    }

    /// Arranges the windows if it is time to. Called again and again while windows open; `waits`: more
    /// are on their way.
    pub fn turn(&self, waits: bool) {
        if self.idle() {
            return;
        }
        self.tell();
        let s = self.state();
        if s.put {
            // A workspace that is not visible can wait until the last window has appeared.
            let shown = s.view.as_ref().map_or(&self.want.shown, |v| &v.0);
            let spaces: Vec<String> = s
                .fresh
                .iter()
                .filter_map(|w| self.want.of(*w))
                .map(|x| x.name.clone())
                .filter(|n| shown.contains(n) || !waits)
                .collect();
            if !spaces.is_empty() && s.last.elapsed() > patience(120) {
                drop(s);
                self.settle(spaces, false);
            }
            return;
        }
        // The visible ones. A program that does not open all of its windows again is only waited
        // for so long, counted from its first window.
        let late = |w: &u64| {
            self.several
                .iter()
                .enumerate()
                .any(|(i, all)| all.contains(w) && s.first.get(&i).is_some_and(|f| f.1.elapsed() > patience(400)))
        };
        let seen = self
            .want
            .spaces
            .iter()
            .filter(|x| self.want.shown.contains(&x.name))
            .flat_map(|x| &x.wins)
            .filter(|w| !w.away);
        let missing = seen.filter(|w| !s.ids.contains_key(&w.who) && !late(&w.who)).count();
        if missing == 0 || s.last.elapsed() > patience(1200) {
            drop(s);
            self.settle(
                if self.wm == Xmonad {
                    self.want.spaces.iter().map(|s| s.name.clone()).collect()
                } else {
                    self.want.shown.clone()
                },
                false,
            );
            self.state().put = true;
            crate::timeline::mark(&match missing {
                0 => "in place".to_string(),
                n => format!("in place ({n} missing)"),
            });
            self.tell();
        }
    }
    /// Let the island move the pictures. On niri, floating windows shift down when the island's strip
    /// takes its room, so they are placed once more after that; and without the strip the pictures
    /// would have nowhere to be.
    fn tell(&self) {
        let (put, told, began) = {
            let s = self.state();
            (s.put, s.told, s.began)
        };
        if !put || told {
            return;
        }
        let Some(drawn) = self.drawn() else { return };
        let floats: Vec<String> = self
            .want
            .spaces
            .iter()
            .filter(|x| x.wins.iter().any(|w| w.float.is_some()))
            .map(|x| x.name.clone())
            .collect();
        if self.wm == Niri && !floats.is_empty() {
            if !strip_there(&self.env) && began.elapsed() < patience(4000) {
                return;
            }
            self.settle(floats, false);
        }
        self.state().told = true;
        arriving(false);
        crate::timeline::mark(if drawn { "drawn" } else { "not all drawn" });
    }

    /// Whether one can see what runs in the terminals in sight. Ghostty opens a window before it has drawn anything
    /// in it: with the pictures gone by then, one would look through an empty frame. None while it is waited for, and
    /// false if that took too long. To be asked once they are in their places.
    fn drawn(&self) -> Option<bool> {
        let mut s = self.state();
        let seen = |who: &u64| self.want.of(*who).is_some_and(|x| self.want.shown.contains(&x.name));
        let ids: Vec<String> =
            self.kept.iter().filter(|(who, _)| s.ids.contains_key(who) && seen(who)).map(|k| k.1.clone()).collect();
        let (since, all) = s.drawn.get_or_insert_with(|| (Instant::now(), drawn(ids)));
        let all = all.load(SeqCst);
        (all || since.elapsed() > patience(DRAWN)).then_some(all)
    }

    /// Whether a terminal is not to be asked for this window yet, as it will be out of sight and those in sight are
    /// still empty: while Ghostty opens a window it draws in none, for 0.1 to 0.3 s each.
    pub fn holds(&self, who: u64) -> bool {
        let shown = self.want.of(who).is_some_and(|x| self.want.shown.contains(&x.name));
        let put = self.state().put;
        put && !self.idle() && !shown && self.drawn().is_none()
    }

    /// Arrange these workspaces as they are to be, with the windows that are there.
    fn settle(&self, only: Vec<String>, whole: bool) {
        let mut s = self.state();
        let first = !s.put && !s.chose;
        let (mut fronts, mut yours) = (HashMap::new(), vec![]);
        for x in self.want.spaces.iter().filter(|x| only.contains(&x.name)) {
            let id = |w: u64| s.ids.get(&w).cloned();
            let wished = x.front.and_then(id);
            let now = s.fronts.get(&x.name).cloned();
            // Later, it only gets the keyboard back if nobody has done anything since.
            let front = if first || now.is_none() || s.set.get(&x.name).is_none_or(|f| Some(f) == now.as_ref()) {
                wished.or(now)
            } else {
                yours.push(x.name.clone());
                now
            };
            if let Some(f) =
                front.or_else(|| x.wins.iter().find(|w| !w.away && s.ids.contains_key(&w.who)).and_then(|w| id(w.who)))
            {
                fronts.insert(x.name.clone(), f);
            }
        }
        let view = if first { Some((self.want.shown.clone(), self.want.used)) } else { s.view.clone() };
        let ids = s.ids.clone();
        s.fresh.retain(|w| !self.want.of(*w).is_none_or(|x| only.contains(&x.name)));
        drop(s);
        let chosen = self.tried(put(
            self.wm,
            &self.env,
            &Now {
                want: &self.want,
                ids: &ids,
                only: Some(&only),
                fronts: &fronts,
                view,
                first,
                whole,
                filled: &self.filled,
            },
        ));
        let mut s = self.state();
        // What you chose does not become ours, or it would be taken back the next time.
        s.set.extend(fronts.clone().into_iter().filter(|(name, _)| !yours.contains(name)));
        s.fronts.extend(fronts);
        // The next time it is not taken from you either.
        if let Some(id) = chosen {
            s.fronts.insert(self.want.shown[self.want.used].clone(), id);
        }
    }

    /// Stop waiting. Windows that a program still opens by itself are put in their places as they
    /// appear.
    pub fn done(self: Arc<Back>) {
        if self.idle() {
            return;
        }
        // A program with several windows may still open some of them (`follow`).
        if !self.missing() {
            self.quiet(&[]);
        }
        let put = self.state().put;
        let fresh = self.state().fresh.clone();
        let late = |s: &str| fresh.iter().any(|w| self.want.of(*w).is_some_and(|x| x.name == s));
        self.settle(self.want.spaces.iter().map(|s| s.name.clone()).filter(|s| !put || late(s)).collect(), true);
        self.state().put = true;
        let now = self.stands();
        trail(|t| {
            if t.turn == self.turn {
                (t.came, t.put, t.waits) = (now, Some(self.want.clone()), None);
            }
        });
        thread::spawn(move || {
            while !self.state().told && trail(|t| t.turn) == self.turn {
                self.tell();
                thread::sleep(Duration::from_millis(5));
            }
            // Some were still changing to their size.
            thread::sleep(patience(500));
            let now = self.stands();
            trail(|t| {
                if t.turn == self.turn {
                    t.came = now;
                }
            });
            if self.missing() {
                self.follow();
                if trail(|t| t.turn) == self.turn {
                    self.quiet(&[]);
                }
            }
        });
    }
    fn stands(&self) -> Option<Kept> {
        let desk = self.wm.desk(&self.env).ok()?;
        let ids = trail(|t| t.ids.clone());
        Some(look(self.wm, &self.env, &desk, &ids))
    }
    fn missing(&self) -> bool {
        let s = self.state();
        self.several
            .iter()
            .enumerate()
            .any(|(i, all)| s.first.contains_key(&i) && all.iter().any(|w| !s.ids.contains_key(w)))
    }
    fn follow(&self) {
        let until = Instant::now() + patience(6000);
        while Instant::now() < until && trail(|t| t.turn) == self.turn && self.missing() {
            thread::sleep(Duration::from_millis(40));
            let all = self.windows();
            let new: Vec<Win> =
                all.iter().filter(|w| !w.app.is_empty() && !self.state().seen.contains(&w.id)).cloned().collect();
            self.came(&new.into_iter().map(|w| (w, 0)).collect::<Vec<_>>(), &all);
            let fresh = self.state().fresh.clone();
            self.turn(false);
            if self.state().fresh.is_empty() && !fresh.is_empty() {
                let now = self.stands();
                trail(|t| {
                    if let (true, Some(came), Some(now)) = (t.turn == self.turn, &mut t.came, now) {
                        fresh.iter().for_each(|w| came.learn(*w, &now));
                    }
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_that_has_just_come_back_keeps_its_number() {
        let me = std::process::id() as i32;
        let w = |id: &str, pid| Win { id: id.into(), app: "pane".into(), pid, ..Win::default() };
        let mut t = Trail { given: 7, started: vec![(me, 3), (4_000_001, 4)], ..Trail::default() };
        number(&mut t, &[w("a", me), w("b", me), w("c", 4_000_002)]);
        number(&mut t, &[w("a", me), w("d", 4_000_001)]);
        assert_eq!(["a", "b", "c", "d"].map(|id| t.ids[id]), [3, 8, 9, 4], "its second window is another one");
    }
    #[test]
    fn one_that_is_in_front_for_a_moment_was_chosen_by_nobody() {
        let (put, stays) = ("used".to_string(), Duration::from_millis(30));
        let mut other = HashMap::new();
        let mut is = |id: &str| chosen(Some(&put), &mut other, "one", id, stays);
        assert!(is("used"));
        assert!(!is("floats"), "the curtain goes, and Hyprland gives the keyboard to another");
        assert!(is("used") && !is("floats"), "it had it back, so this is a new one");
        thread::sleep(Duration::from_millis(40));
        assert!(is("floats"), "it stayed: somebody works there");
        assert!(!is("beside"), "each for itself");
        assert!(chosen(None, &mut HashMap::new(), "two", "any", stays), "nothing was put there");
    }
    #[test]
    fn another_window_you_go_to_while_some_are_missing_is_your_choice() {
        let went = |g: &mut Gone, now: Option<&str>, home| g.elsewhere("used", home, now, Duration::ZERO);
        let mut g = Gone::default();
        assert!(!went(&mut g, None, true), "none is there yet");
        assert!(!went(&mut g, Some("sooner"), true), "another one was sooner: nobody chose it");
        assert!(!went(&mut g, Some("used"), true));
        assert!(!went(&mut g, None, true), "a panel has the keyboard");
        assert!(went(&mut g, Some("sooner"), true), "two are there, more are missing, and you go to the other");
        let mut g = Gone::default();
        assert!(!went(&mut g, Some("used"), false), "its workspace is not seen yet");
        assert!(!went(&mut g, Some("used"), true));
        assert!(went(&mut g, None, false), "you go to an empty workspace");
        // Hyprland: only if it stays there.
        let (mut g, stays) = (Gone::default(), Duration::from_millis(30));
        assert!(!g.elsewhere("used", true, Some("used"), stays) && !g.elsewhere("used", true, Some("b"), stays));
        thread::sleep(Duration::from_millis(40));
        assert!(g.elsewhere("used", true, Some("b"), stays));
    }
}
