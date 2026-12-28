//! Closing every window before a crossing: each is asked, asked again if the desktop did not pass it on,
//! and named if it stays.

use super::*;
use std::collections::HashSet;
use std::thread;
use std::time::{Duration, Instant};

/// Asks every window to close, so that each program can save or object, and returns the names of
/// those still open at the end. A dialog that a program opens meanwhile counts too. If the desktop
/// did not pass a request on, it is made again; if it does not answer, the windows count as open.
/// It ends after `patience`, with one last look.
///
/// `wait` is called once if it takes long, so that the user can see what a program asks. `last` is
/// given the program that closed last.
fn empty(
    wins: &[Win],
    patience: Duration,
    windows: &dyn Fn() -> Option<Vec<Win>>,
    close: &dyn Fn(&Win) -> bool,
    wait: &mut dyn FnMut(),
    last: &mut dyn FnMut(&str),
) -> Vec<String> {
    let (began, mut waited) = (Instant::now(), false);
    let mut unheard: Vec<&Win> = wins.iter().filter(|w| began.elapsed() > patience || !close(w)).collect();
    let (mut here, mut asked) = (wins.to_vec(), Instant::now());
    loop {
        let before = here.clone();
        here = windows().unwrap_or(here);
        let left = left(wins, &here);
        if left.is_empty()
            && let Some(w) = before.last()
        {
            last(&w.app);
        }
        if left.is_empty() || began.elapsed() > patience {
            return left;
        }
        if asked.elapsed() > patience / 24 {
            unheard.retain(|w| here.iter().any(|h| h.id == w.id) && (began.elapsed() > patience || !close(w)));
            asked = Instant::now();
        }
        if !waited && began.elapsed() > patience / 4 {
            waited = true;
            wait();
        }
        thread::sleep(Duration::from_millis(8));
    }
}
/// The same, and again for windows that opened meanwhile: they would end with the desktop, and
/// nobody would open them again. `new` gets them and returns those that are to open again on the
/// next desktop. No more than `LATE` times, so that a window which comes back each time it is closed
/// cannot keep you here. If the desktop does not say whether there are any, that counts as open too.
pub(super) fn empty_all(
    wins: &[Win],
    patience: Duration,
    windows: &dyn Fn() -> Option<Vec<Win>>,
    close: &dyn Fn(&Win) -> bool,
    wait: &mut dyn FnMut(),
    last: &mut dyn FnMut(&str),
    new: &mut dyn FnMut(Vec<Win>) -> Vec<Win>,
) -> Vec<String> {
    let began = Instant::now();
    let rest = || patience.saturating_sub(began.elapsed()).max(patience / 4);
    let mut left = empty(wins, patience, windows, close, wait, last);
    let mut known: HashSet<String> = wins.iter().map(|w| w.id.clone()).collect();
    for _ in 0..LATE {
        if !left.is_empty() {
            break;
        }
        let until = Instant::now() + rest();
        let mut late = loop {
            match windows() {
                Some(here) => break here,
                None if Instant::now() > until => return vec!["the desktop does not say what".into()],
                None => thread::sleep(Duration::from_millis(8)),
            }
        };
        late.retain(|w| known.insert(w.id.clone()));
        if !late.is_empty() {
            late = new(late);
        }
        if late.is_empty() {
            break;
        }
        left = empty(&late, rest(), windows, close, wait, last);
    }
    left
}
const LATE: usize = 3;
/// The names of those that are still open, and of what their programs have opened since.
fn left(asked: &[Win], here: &[Win]) -> Vec<String> {
    here.iter()
        .filter(|w| asked.iter().any(|o| o.id == w.id || o.pid == w.pid && o.pid > 1))
        .map(|w| if w.title.is_empty() { w.app.clone() } else { w.title.clone() })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn win(id: &str, pid: i32, title: &str) -> Win {
        Win { id: id.into(), app: "app".into(), title: title.into(), pid, ..Win::default() }
    }
    #[test]
    fn one_that_opens_while_the_others_close_comes_along() {
        let there = std::cell::RefCell::new(vec![win("1", 10, "a"), win("2", 20, "b")]);
        let (asked, sticks) = (std::cell::RefCell::new(vec![]), std::cell::Cell::new(false));
        let close = |w: &Win| {
            asked.borrow_mut().push(w.id.clone());
            let mut there = there.borrow_mut();
            if !(sticks.get() && w.id == "9") {
                there.retain(|o| o.id != w.id)
            }
            // These open while the others close.
            if w.id == "2" {
                there.push(win("9", 90, "late"));
                there.push(win("8", 80, "of the parts"))
            }
            true
        };
        let mut along = vec![];
        let windows = || Some(there.borrow().clone());
        let mut new = |mut late: Vec<Win>| {
            late.retain(|w| w.id != "8");
            along.extend(late.iter().map(|w| w.id.clone()));
            late
        };
        let wins = there.borrow().clone();
        let soon = Duration::from_millis(200);
        assert!(empty_all(&wins, soon, &windows, &close, &mut || (), &mut |_| (), &mut new).is_empty());
        assert_eq!(*asked.borrow(), ["1", "2", "9"]);
        // If it objects it is named, like any other.
        sticks.set(true);
        *there.borrow_mut() = wins.clone();
        assert_eq!(empty_all(&wins, soon, &windows, &close, &mut || (), &mut |_| (), &mut new), ["late"]);
        assert_eq!(along, ["9", "9"]);
        // A window that opens another each time it closes holds nobody up.
        let n = std::cell::Cell::new(100);
        *there.borrow_mut() = wins.clone();
        let close = |_: &Win| {
            n.set(n.get() + 1);
            *there.borrow_mut() = vec![win(&n.get().to_string(), n.get(), "again")];
            true
        };
        assert!(empty_all(&wins, soon, &windows, &close, &mut || (), &mut |_| (), &mut |late| late).is_empty());
        assert!(n.get() < 110, "{}", n.get());
    }
    /// Two slow programs: the window of the second appears only while that of the first closes.
    #[test]
    fn a_second_one_that_opens_late_comes_along_too() {
        let there = std::cell::RefCell::new(vec![win("1", 10, "a")]);
        let close = |w: &Win| {
            let mut there = there.borrow_mut();
            there.retain(|o| o.id != w.id);
            match w.id.as_str() {
                "1" => there.push(win("8", 80, "late")),
                "8" => there.push(win("9", 90, "later")),
                _ => {}
            }
            true
        };
        let (soon, wins) = (Duration::from_millis(200), there.borrow().clone());
        let mut along = vec![];
        assert!(
            empty_all(&wins, soon, &|| Some(there.borrow().clone()), &close, &mut || (), &mut |_| (), &mut |late| {
                along.extend(late.iter().map(|w| w.id.clone()));
                late
            })
            .is_empty()
        );
        assert_eq!((along, there.borrow().len()), (vec!["8".to_string(), "9".into()], 0));
        // The desktop does not say at once whether there is another: it is asked again.
        *there.borrow_mut() = wins.clone();
        let (n, mut along) = (std::cell::Cell::new(0), 0);
        let windows = || {
            n.set(n.get() + 1);
            (n.get() != 2).then(|| there.borrow().clone())
        };
        assert!(
            empty_all(&wins, soon, &windows, &close, &mut || (), &mut |_| (), &mut |late| {
                along += late.len();
                late
            })
            .is_empty()
        );
        assert_eq!(along, 2);
        // And if it never says, nobody can know that all are closed.
        *there.borrow_mut() = wins.clone();
        n.set(0);
        let windows = || {
            n.set(n.get() + 1);
            (n.get() == 1).then(|| there.borrow().clone())
        };
        assert!(!empty_all(&wins, soon, &windows, &close, &mut || (), &mut |_| (), &mut |late| late).is_empty());
    }
    #[test]
    fn a_program_that_asks_has_objected() {
        let asked = [win("1", 10, "letter"), win("2", 20, "mail")];
        assert_eq!(left(&asked, &[win("3", 10, "Save changes?"), win("4", 30, "new")]), ["Save changes?"]);
        assert_eq!(left(&asked, &[win("2", 20, "")]), ["app"]);
        assert!(left(&asked, &[]).is_empty());
        // Not every desktop gives a window's pid.
        assert!(left(&[win("1", 0, "a")], &[win("2", 0, "b")]).is_empty());
    }
    #[test]
    fn a_window_is_gone_when_the_desktop_says_so() {
        use std::cell::{Cell, RefCell};
        let wins = [win("1", 10, "letter"), win("2", 20, "mail")];
        let soon = Duration::from_millis(600);
        // The desktop passes on the first request for the one and the third for the other, and
        // answers only every second question.
        let (here, asked, n) = (RefCell::new(wins.to_vec()), Cell::new(0), Cell::new(0));
        let close = |w: &Win| {
            asked.set(asked.get() + (w.id == "2") as u32);
            let heard = w.id == "1" || asked.get() == 3;
            here.borrow_mut().retain(|h| !heard || h.id != w.id);
            heard
        };
        let windows = || {
            n.set(n.get() + 1);
            (n.get() % 2 == 0).then(|| here.borrow().clone())
        };
        assert!(empty(&wins, soon, &windows, &close, &mut || (), &mut |_| ()).is_empty());
        assert_eq!(asked.get(), 3);
        // If it never answers, its windows count as open.
        let mut waited = 0;
        assert_eq!(empty(&wins, soon, &|| None, &|_| false, &mut || waited += 1, &mut |_| ()), ["letter", "mail"]);
        assert_eq!(waited, 1);
    }
}
