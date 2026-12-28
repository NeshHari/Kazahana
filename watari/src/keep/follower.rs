//! Follows what a terminal shows, beside the passing on of it: somebody who reads a hundred
//! megabytes past must not wait for the picture of them. And a mistake here costs the
//! picture, and nobody's shell.

use super::screen::Screen;
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::Duration;

/// So far it may be behind; then who writes waits.
const BEHIND: usize = 4 << 20;
/// So much is worth being woken for.
const ENOUGH: usize = 1 << 18;
/// One that is lost cannot always say so in time.
const LOOK: Duration = Duration::from_millis(50);

struct Shared {
    /// What has come and is not looked at yet, and whether some of it is being looked at now.
    new: Mutex<(Vec<u8>, bool)>,
    turn: Condvar,
    screen: Mutex<Screen>,
    lost: AtomicBool,
}
pub struct Follower(Arc<Shared>);

thread_local!(static FOLLOWS: Cell<bool> = const { Cell::new(false) });

impl Follower {
    pub fn new(screen: Screen) -> Follower {
        let shared = Arc::new(Shared {
            new: Mutex::default(),
            turn: Condvar::new(),
            screen: Mutex::new(screen),
            lost: AtomicBool::new(false),
        });
        let (mine, to) = (shared.clone(), shared.clone());
        // watari is built to end at once with a mistake. This one stops here for good instead:
        // the terminal goes on without a picture, and after a crossing its window is empty
        // until the program draws again.
        let usual = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |why| {
            // Where in our code, and nothing of what was on the screen.
            let at = why.location().map_or(String::new(), |l| format!("{}:{}", l.file(), l.line()));
            let log = |what: String| drop(crate::util::write(&crate::util::state().join("watari/keep.log"), &what));
            if !FOLLOWS.get() {
                // The keeper itself, which has no window to say it in.
                if !cfg!(test) {
                    log(format!("the keeper of a terminal fell at {at}, and what ran in it has ended\n"));
                }
                return usual(why);
            }
            to.lost.store(true, SeqCst);
            to.turn.notify_all();
            if cfg!(panic = "unwind") {
                // Built as the tests are, only this thread ends.
                return;
            }
            log(format!("the picture of a terminal was lost at {at}; the program in it goes on\n"));
            loop {
                thread::park();
            }
        }));
        let _ = thread::Builder::new().name("picture".into()).spawn(move || {
            FOLLOWS.set(true);
            let mut part = vec![];
            loop {
                let mut new = mine.new.lock().unwrap();
                new.1 = false;
                mine.turn.notify_all();
                while new.0.is_empty() {
                    new = mine.turn.wait(new).unwrap();
                }
                std::mem::swap(&mut new.0, &mut part);
                new.1 = true;
                drop(new);
                mine.turn.notify_all();
                mine.screen.lock().unwrap().feed(&part);
                part.clear();
                part.shrink_to(1 << 16);
            }
        });
        Follower(shared)
    }
    /// Takes it down, and says whether somebody has still to `wake` this one for it. To do that for
    /// every few kilobytes would take the processor from those who pass them on.
    pub fn feed(&self, what: &[u8]) -> bool {
        let Ok(mut new) = self.0.new.lock() else { return false };
        while new.0.len() > BEHIND && !self.0.lost.load(SeqCst) {
            self.0.turn.notify_all();
            new = self.0.turn.wait_timeout(new, LOOK).unwrap().0;
        }
        if self.0.lost.load(SeqCst) {
            new.0 = vec![];
            return false;
        }
        new.0.extend_from_slice(what);
        let enough = new.0.len() > ENOUGH;
        drop(new);
        if enough {
            self.wake();
        }
        !enough
    }
    pub fn wake(&self) {
        self.0.turn.notify_all();
    }
    /// The picture as it is once everything has been looked at. None if it is lost.
    pub fn now<R>(&self, with: impl FnOnce(&mut Screen) -> R) -> Option<R> {
        let mut new = self.0.new.lock().ok()?;
        self.0.turn.notify_all();
        while (new.1 || !new.0.is_empty()) && !self.0.lost.load(SeqCst) {
            new = self.0.turn.wait_timeout(new, LOOK).ok()?.0;
        }
        drop(new);
        if self.0.lost.load(SeqCst) { None } else { Some(with(&mut *self.0.screen.lock().ok()?)) }
    }
}
#[cfg(test)]
impl Follower {
    pub fn fall(&self) {
        self.0.new.lock().unwrap().0 = b"\x1b_fall\x1b\\".to_vec();
        self.0.turn.notify_all();
    }
}
