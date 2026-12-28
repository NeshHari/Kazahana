//! What the session does with the desktop it is on: start it under the last picture, give it up when its
//! time is over, and open the windows again. session.rs decides when.

use super::*;
use crate::{hold, resume, seat, still, timeline};
use serde_json::json;
use std::collections::VecDeque;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;
use std::sync::mpsc::Sender;
use std::thread;
use std::time::{Duration, Instant};

/// The first desktop after a login gets longer to start than the next ones (timeline::START): it reads
/// everything from the disk, and there is no old desktop to go back to.
const FIRST: u64 = 30_000;
/// How long a desktop has to end when the session does.
const FAREWELL: u64 = 5000;

impl Session {
    pub(super) fn new(wm: Wm, tell: Sender<Event>) -> Session {
        let now = Instant::now();
        Session {
            wm,
            pid: 0,
            shows: 0,
            began: now,
            until: now,
            killed: false,
            locked: false,
            env: None,
            parts: 0,
            open: vec![],
            from: None,
            sorry: None,
            failed: None,
            held: None,
            seat: None,
            gone: Arc::default(),
            old: None,
            console: None,
            settles: None,
            picture: None,
            screens: vec![],
            landed: true,
            under: false,
            given_up: Arc::default(),
            enough: Arc::default(),
            starts: Arc::default(),
            turns: 0,
            later: VecDeque::new(),
            tell,
            farewell: None,
        }
    }
    /// Starts `self.wm`, under the picture of the old desktop if there is one. If it cannot even be
    /// started, it is reported as ended, so that both are handled in one place.
    pub(super) fn begin(&mut self, made: Option<Command>, plain: bool) {
        self.given_up.store(true, SeqCst);
        self.enough.store(true, SeqCst);
        self.given_up = Arc::default();
        // Windows opened on the last desktop do not count for this one.
        self.turns += 1;
        let nth = self.starts.fetch_add(1, SeqCst) + 1;
        (self.env, self.shows, self.failed, self.killed) = (None, 0, None, false);
        let wm = self.wm;
        let mut made =
            made.or_else(|| beside(move || ready(wm, plain)).recv_timeout(patience(2000)).ok()).unwrap_or_else(|| {
                log(&format!("the settings for {} were not written in time; it starts without them", wm.name()));
                bare(wm)
            });
        self.settles = None;
        if let Some(colour) = self.colour() {
            hold::ground(wm, colour, &mut made);
        }
        // Hyprland's own first picture is black. It is not shown before ours is over the desktop.
        if wm == Hyprland && self.picture.is_some() && hold::on_a_card() && hold::veil(&mut made) {
            load(&mut made, hold::VEIL);
        }
        let seated = self.seat.as_ref().is_some_and(|s| s.tell(&mut made));
        let old = still::doors();
        if let Some(held) = &mut self.held {
            held.let_go();
        }
        if let Some(console) = &mut self.console {
            console.again();
        }
        timeline::stage(&timeline::START);
        self.began = Instant::now();
        self.until = self.began + if nth == 1 { patience(FIRST) } else { timeline::START.patience() };
        // The others draw their bare ground first, so they sleep until our picture lies over it.
        let sleeper = self.seat.clone().filter(|_| seated && wm != Hyprland && self.picture.is_some());
        self.pid = match start(wm, made, &self.tell) {
            Ok((pid, gone)) => {
                if let Some(seat) = self.seat.as_ref().filter(|_| seated) {
                    seat.expect(pid, wm == Xmonad, sleeper.is_some());
                }
                self.gone = gone;
                pid
            }
            Err(e) => {
                self.failed = Some(e.to_string());
                let _ = self.tell.send(Event::Ended(0, None, None));
                0
            }
        };
        self.known(false);
        self.under = self.picture.is_some() && self.pid != 0;
        if let Some(picture) = self.picture.clone().filter(|_| self.under) {
            still::renew();
            let (tell, given_up) = (self.tell.clone(), self.given_up.clone());
            thread::spawn(move || {
                let sleeper = std::cell::Cell::new(sleeper);
                let wake = || sleeper.take().iter().for_each(seat::Keeper::wake);
                let told = still::arrive(&old, &picture, &given_up, &wake, &|word| {
                    // Its first word is that the picture is there.
                    hold::unveil();
                    let _ = tell.send(Event::Seen(nth, word.into()));
                });
                wake();
                if let Err(e) = told {
                    hold::unveil();
                    log(&format!("the picture of the last desktop: {e}"));
                    let _ = tell.send(Event::Seen(nth, still::ALONE.into()));
                }
            });
        }
    }
    /// Says to the guard what the next session needs if this one crashes. A desktop that does not stand yet, or
    /// is being left, is not taken over.
    pub(super) fn known(&self, stands: bool) {
        guard::desk(json!({
            "wm": self.wm.name(), "pid": self.pid, "shows": self.shows, "env": self.env, "stands": stands,
            "locked": self.locked,
            "old": self.old.as_ref().filter(|o| o.runs()).map(|o| o.shows),
        }));
    }
    /// The desktop of a session that crashed goes on in this one. Its `watari parts` comes by itself.
    pub(super) fn take_over(&mut self, left: guard::Left) {
        let n = |k: &str| left.desk[k].as_i64().unwrap_or(0) as i32;
        (self.pid, self.shows) = (n("pid"), n("shows"));
        self.env = serde_json::from_value(left.desk["env"].clone()).ok();
        self.starts.store(1, SeqCst);
        DESKTOP.store(self.pid, SeqCst);
        guard::hears(self.tell.clone(), self.pid, self.gone.clone());
        if TOLD.load(SeqCst) {
            kill(self.pid, libc::SIGTERM);
        }
        self.seat = left.seat.map(|(line, pid)| seat::Keeper::again(line, pid, self.pid, self.wm == Xmonad));
        self.known(true);
    }
    pub(super) fn status(&self, ready: bool) -> String {
        json!({
            "desktop": self.wm.name(), "ready": ready, "pid": self.pid,
            "installed": ALL.iter().filter(|w| w.installed()).map(|w| w.name()).collect::<Vec<_>>()
        })
        .to_string()
    }
    /// The colour of the screen where there is no picture.
    fn colour(&self) -> Option<hold::Colour> {
        self.picture.as_ref().map(|p| hold::main_colour(p)).or_else(hold::of_theme)
    }
    /// `watari seat`, if it has the card.
    pub(super) fn seated(&self) -> Option<&seat::Keeper> {
        self.seat.as_ref().filter(|s| s.there())
    }
    /// Whether `late` has a deadline to act on. At rest there is none.
    pub(super) fn waits(&self) -> bool {
        self.settles.is_some() || self.env.is_none() || TOLD.load(SeqCst)
    }
    /// Acts on whatever has run out of time, and returns whether the session is over. Called on every
    /// turn, not only when nothing happens: otherwise somebody who asks for the status every second
    /// would keep a hung desktop from being given up.
    pub(super) fn late(&mut self) -> bool {
        let now = Instant::now();
        if self.settles.is_some_and(|at| now > at) {
            self.settles = None;
            if let Some(console) = self.console.take().filter(|_| self.wm == Xmonad) {
                // Minato's guard keeps it black, in case Minato crashes while the screens are locked.
                console.leave_it();
            }
            hold::ground_again(self.wm);
        }
        if self.env.is_none() {
            // While the user is on another console it has no screen to come up on: that time does not count.
            if !hold::in_front() && !self.killed {
                self.until = self.until.max(now + timeline::START.patience());
            } else if now > self.until {
                if self.killed {
                    // It is stuck in the kernel, and counts as ended.
                    let _ = self.tell.send(Event::Ended(self.pid, None, Some(libc::SIGKILL)));
                } else {
                    log(&format!("{} does not come up", self.wm.name()));
                    self.failed = Some(format!("it was not up after {} s", self.began.elapsed().as_secs()));
                }
                self.drop_it();
            }
        }
        if TOLD.load(SeqCst) {
            let since = self.farewell.get_or_insert(now).elapsed();
            if since > patience(FAREWELL) {
                log(&format!("{} does not end with the session and is killed", self.wm.name()));
                self.drop_it();
                return since > patience(FAREWELL) + Duration::from_secs(2);
            }
        }
        false
    }
    /// The desktop was locked, so the next one is locked too, and nobody sees a picture from before
    /// that again: where one is on the graphics card, black takes its place.
    pub(super) fn seal(&mut self) {
        self.locked = true;
        self.known(false);
        self.picture = None;
        still::forget();
        if self.held.is_some() {
            let screens = self.screens.clone();
            let black = beside(move || hold::prepare(&still::Picture::plain([0; 3]), &screens))
                .recv_timeout(patience(1000))
                .ok();
            if let Some(seat) = self.seated() {
                let _ = seat.hold(black.as_ref());
            }
            self.held = black;
        }
    }
    /// Kills the desktop. The event that it has ended comes next, or `late` sends it.
    pub(super) fn drop_it(&mut self) {
        if locked() {
            self.seal();
        }
        // The picture takes its place while it still has the card, so the screen does not go dark.
        if let Some((seat, held)) = self.seated().zip(self.held.as_ref()) {
            let _ = seat.hold(Some(held));
        }
        kill_all(self.pid);
        if self.shows != self.pid && resume::runs(self.shows) {
            kill_all(self.shows);
        }
        (self.env, self.killed, self.until) = (None, true, Instant::now() + Duration::from_secs(2));
    }
    /// Asks the desktop in a thread whether it is ready, and locks it first if it has to be.
    pub(super) fn ask_if_it_stands(&self) {
        let Some(env) = self.env.clone() else { return };
        let (wm, nth, given_up, tell, locked) =
            (self.wm, self.starts.load(SeqCst), self.given_up.clone(), self.tell.clone(), self.locked);
        thread::spawn(move || {
            let lock = if locked { lock_again(&env) } else { Ok(()) };
            drop(tell.send(
                lock.map_or_else(|why| Event::Open(nth, why), |()| Event::Stands(nth, stands(wm, &env, &given_up))),
            ));
        });
    }
    /// Opens what is in `open`. The list is kept until everything is back, so that nothing is lost if
    /// the desktop crashes or is left in the middle of it.
    pub(super) fn restore(&mut self) {
        let Some(env) = self.env.clone() else { return };
        self.enough.store(true, SeqCst);
        self.enough = Arc::default();
        self.turns += 1;
        self.landed = false;
        let (wm, turn, open, enough, tell) =
            (self.wm, self.turns, self.open.clone(), self.enough.clone(), self.tell.clone());
        thread::spawn(move || {
            let (all, back) = (open.len(), resume::restore(wm, &env, open, &enough));
            // If it was told to stop there is nothing to report: the windows are opened elsewhere.
            if !enough.load(SeqCst) {
                let _ = tell.send(Event::Landed(turn, back, all));
            }
        });
    }
}
