//! The crossing from one desktop to the next: close the windows, keep the picture, let the old desktop go.
//! It ends where the new one is started; how that goes on is in session.rs.

use super::*;
use crate::{back, hold, keep, resume, seat, still, timeline};
use serde_json::Value;
use std::io::Write;
use std::os::unix::net::UnixStream;
use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};
use std::{io, thread};

/// Where each desktop takes the card by itself: after how many ms the old one, which was asked to
/// end, gets SIGTERM, is killed, is killed again, and is left behind. One that has not gone by then
/// is stuck in the kernel, and waiting longer only keeps its last picture on the screen.
const STEPS: [u64; 4] = [1500, 3000, 4500, timeline::LEAVE.longest];
/// How long the next desktop waits for the old one to end where that cannot be cut off (`Old::cut`): usually
/// some 50 ms, and if the old one hangs, until it is killed. The picture is up all the while. If it started at once it would get
/// another WAYLAND_DISPLAY, but programs in kept terminals know only the old one, and so do the
/// portals: every new window would wait 20 s for them. One stuck in the kernel is not waited for.
const SAME_NAME: u64 = 1500;
pub(super) fn hung(wm: Wm, after: u64) -> (String, String) {
    (
        format!("{} did not end by itself", wm.name()),
        format!("It was stopped after {} s, once its windows were closed.", patience(after).as_secs()),
    )
}

pub(super) fn cross(
    s: &mut Session,
    to: Wm,
    now: bool,
    told: &Receiver<Event>,
    guest: &mut UnixStream,
) -> Result<(), String> {
    let wm = s.wm;
    if to == wm {
        return Err(format!("you are on {} already", to.name()));
    }
    to.there()?;
    // Or this one is about to be, because the last one was.
    if s.locked || locked() {
        return Err(LOCKED.into());
    }
    // The old desktop of the last crossing may still be ending.
    if let Some(old) = s.old.take().filter(|o| o.runs()) {
        old.kill();
    }
    let env = s.env.clone().filter(|_| s.from.is_none()).ok_or("the desktop is still starting")?;
    let asked = Instant::now();
    // Asking the old desktop and preparing the next one run at the same time.
    let leaving = still::Leaving::of(&env, still::Sign::put(wm, &env, to));
    let made = beside(move || ready(to, false));
    let known = env.clone();
    let mut desk = match beside(move || wm.desk(&known))
        .recv_timeout(timeline::ASK.patience())
        .unwrap_or_else(|_| Err(io::ErrorKind::TimedOut.into()))
    {
        Ok(desk) => desk,
        // It hangs, and "now" leaves it whatever is open on it.
        Err(e) if now => {
            log(&format!("{} does not answer ({e}) and is left as it is", wm.name()));
            Value::Null
        }
        Err(e) => {
            leaving.nothing();
            still::Sign::away(wm, &env);
            let why =
                format!("{} does not answer: {e}. \"watari to {} now\" goes without asking it", wm.name(), to.name());
            say(&env, &format!("Still on {}", wm.name()), &why);
            return Err(why);
        }
    };
    if !s.landed {
        // Windows of the last crossing are still being opened. That stops here: the rest open on
        // the next desktop.
        s.enough.store(true, SeqCst);
        thread::sleep(Duration::from_millis(20));
        desk = wm.desk(&env).unwrap_or(desk);
    }
    // Not earlier: a crossing that is refused must not end the timeline of the one before.
    timeline::begin_at(&format!("{} to {}", wm.name(), to.name()), asked);
    timeline::mark("asked");
    let listed = |wins: &[Win], kept: &keep::crossing::Kept| {
        let mut open = resume::list(wins, kept);
        if !s.landed {
            // A terminal that had no window yet has been told of this crossing as well.
            open.extend(resume::missing(&s.open, &open).into_iter().map(|mut o| {
                o.keep.iter_mut().for_each(|seat| seat.crossing = kept.crossing);
                o
            }));
        }
        open
    };
    let mut wins = all(&desk);
    back::know(&wins);
    let mut open = listed(&wins, &Default::default());
    timeline::stage(&timeline::PICTURE);
    let picture = leaving.picture(&desk, timeline::PICTURE.patience().saturating_sub(asked.elapsed()));
    timeline::mark(if picture.is_some() { "picture" } else { "no picture" });
    // It covers everything, so that nobody sees the windows close. The next desktop starts
    // under the same picture.
    timeline::stage(&timeline::COVER);
    let still::Leaving { client, screens, .. } = leaving;
    let mut over = picture.as_ref().map(|p| still::Over::put(client, env.clone(), p, timeline::COVER.patience()));
    timeline::mark(if over.as_ref().is_some_and(|o| o.1) { "covered" } else { "not covered" });
    // The panel this was chosen in has stood still for the picture. It goes now: were a program to object
    // and the picture to be taken away, the panel would lie over what the program asks.
    let _ = crate::bridge::tell(wm, &env, "covered");
    // If the picture of the last crossing is still up, it is under this one by now.
    s.given_up.store(true, SeqCst);
    // A desktop that does not answer is not asked where its windows are.
    if !desk.is_null() {
        // Under the picture, the windows that deep focus had moved go back to their places.
        if crate::focus::leave(wm, &env)
            && let Ok(now) = wm.desk(&env)
        {
            desk = now;
            wins = all(&desk);
        }
        back::leave(wm, &env, &desk);
    }
    // Nobody sees the terminals from here on. Each has another title for a moment, by which it is
    // recognised, and what runs in it goes on when its window closes.
    let kept = keep::crossing::hold(&env, &|| if desk.is_null() { None } else { wm.desk(&env).ok().map(|d| all(&d)) });
    // Listed again: a new window is there a moment before its shell is in its folder. If the
    // desktop has crashed meanwhile, its programs are gone and the first list counts.
    let there: Vec<u64> = wins.iter().map(|w| back::who(&w.id)).collect();
    open = resume::again(open, listed(&wins, &kept), &|who| there.contains(&who));
    timeline::mark("terminals kept");
    // Prepared while the windows close.
    let shown =
        picture.clone().unwrap_or_else(|| Arc::new(still::Picture::plain(hold::of_theme().unwrap_or_default())));
    let ready = hold::on_a_card().then(|| {
        beside(move || {
            let screens = screens.recv_timeout(patience(1000)).unwrap_or_default();
            (hold::prepare(&shown, &screens), screens)
        })
    });
    // Nothing is lost: what did close opens again, and we stay.
    let stay = |s: &mut Session, over: Option<(still::Over, bool)>, open: &[resume::Open], why: &str| {
        let here = resume::list(&wm.windows(&env).unwrap_or_else(|_| wins.clone()), &Default::default());
        if now {
            kept.stay();
        }
        drop(over);
        still::forget();
        timeline::end("stayed");
        s.open = resume::missing(open, &here);
        s.restore();
        // If the key was pressed again meanwhile, the answer is the same: no second try.
        for event in told.try_iter() {
            match event {
                Event::Asked(line, mut g) if line.starts_with("to ") => drop(writeln!(g, "error: {why}")),
                other => s.later.push_back(other),
            }
        }
    };
    let (mut why, mut last) = (String::new(), String::new());
    if !now {
        timeline::stage(&timeline::CLOSE);
        // If the desktop crashes now, its windows are all gone. That is seen by its process: xmonad's
        // list of windows is a file, and still there after a crash.
        let gone = || !resume::runs(s.pid) && !resume::runs(s.shows);
        let here = || if gone() { Some(vec![]) } else { wm.windows(&env).ok() };
        let (parts, kept) = (s.parts, &kept);
        // What `watari parts` started is left out: it is started there as well.
        let mut new = |mut late: Vec<Win>| {
            late.retain(|w| {
                !wins.iter().any(|o| o.id == w.id)
                    && !resume::child_of(w.pid, parts)
                    && !resume::list(std::slice::from_ref(w), kept).is_empty()
            });
            back::know(&late);
            resume::later(&mut open, resume::list(&late, kept));
            late
        };
        // A terminal that was told to leave closes by itself. Were the desktop to ask Ghostty in the same moment, it
        // would close the window twice and crash, and the window stay until its memory is written down: about a second.
        let told = std::cell::Cell::new(Instant::now());
        let its_turn = |w: &Win| !kept.has(&w.id) || told.get().elapsed() > patience(200);
        let mut close = |these: &[Win]| {
            empty_all(
                these,
                timeline::CLOSE.patience().saturating_sub(timeline::ASK.patience()),
                &here,
                &|w| its_turn(w) && wm.close(&env, &w.id).is_ok(),
                &mut || over = None,
                &mut |app| last = app.into(),
                &mut new,
            )
        };
        // The terminals come last, on their own: if a program objects, they have not been closed.
        let (terminals, others): (Vec<Win>, Vec<Win>) = wins.iter().cloned().partition(|w| kept.has(&w.id));
        let mut left = close(&others);
        if left.is_empty() {
            told.set(Instant::now());
            kept.leave();
            left = close(&terminals);
        } else {
            kept.stay();
        }
        if !left.is_empty() {
            why = format!("still open: {}", left.join(", "));
        }
    }
    // The screens may have been locked meanwhile.
    if why.is_empty() && locked() {
        why = LOCKED.into();
    }
    if !why.is_empty() {
        stay(s, over, &open, &why);
        // Whoever chose it in the card or by a key sees no other answer.
        say(&env, &format!("Still on {}", wm.name()), &format!("{} was not started: {why}.", to.name()));
        return Err(why);
    }
    if !now {
        // Only the program's name: titles are nobody's business in a file that is kept.
        timeline::mark(&if last.is_empty() {
            "windows closed".to_string()
        } else {
            format!("windows closed ({last} last)")
        });
        resume::let_end(&open, Duration::from_millis(300));
    }
    let _ = writeln!(guest, "ok");
    let _ = guest.shutdown(std::net::Shutdown::Both);
    timeline::mark("programs ended");
    timeline::stage(&timeline::LEAVE);
    let (ready, screens) = ready
        .and_then(|r| r.recv_timeout(patience(1000)).ok())
        .map_or((None, vec![]), |(held, screens)| (Some(held).filter(|h| !h.is_empty()), screens));
    s.screens = screens;
    in_front_again(s, told);
    // They may have been at another console for long, and this desktop locked meanwhile.
    if locked() {
        stay(s, over, &open, LOCKED);
        say(
            &env,
            &format!("Still on {}", wm.name()),
            &format!("The screens were locked on the way to {}. Try it again.", to.name()),
        );
        return Err(LOCKED.into());
    }
    s.console = None;
    s.settles = None;
    s.known(false);
    s.env = None;
    s.parts = 0;
    let (began, old, known) = (Instant::now(), s.pid, env.clone());
    let quit = move || drop(thread::spawn(move || drop(wm.quit(&known))));
    if let Some((ready, picture)) = ready.as_ref().zip(picture.as_ref()) {
        ready.point(picture);
    }
    if let Some(seat) = s.seated().cloned() {
        // In one step the old desktop stops, the picture takes its place and the card is free.
        let held = seat.hold(ready.as_ref());
        match &held {
            Ok(()) => timeline::mark("card held"),
            Err(e) => log(&format!("the picture could not stay on the screen: {e}")),
        }
        s.held = ready;
        let gone = Arc::new(Old { wm, pid: old, shows: s.shows, gone: s.gone.clone() });
        let cut = held.is_ok() && gone.cut(&env);
        if !cut {
            quit();
        }
        see_out(gone.clone(), cut, s.tell.clone());
        while !cut
            && gone.runs()
            && let Some(left) = patience(SAME_NAME).checked_sub(began.elapsed())
        {
            match told.recv_timeout(left.min(Duration::from_millis(5))) {
                Ok(Event::Asked(_, mut g)) => drop(writeln!(g, "error: on the way to {}", to.name())),
                // It had to be killed. The next desktop is told once it stands.
                Ok(hung @ Event::Hung(_)) => s.later.push_back(hung),
                Ok(_) | Err(RecvTimeoutError::Timeout) => {}
                Err(e) => return Err(e.to_string()),
            }
            s.locked |= locked();
        }
        timeline::mark(&if gone.runs() { format!("{} still ends", wm.name()) } else { format!("{} gone", wm.name()) });
        s.old = Some(gone);
        // In a thread: if the old desktop hangs, dropping this waits half a second for it.
        thread::spawn(move || drop(over));
    } else {
        leave_the_card(s, wm, to, picture.as_ref(), ready, quit, told, began)?;
        drop(over);
    }
    keep::crossing::off();
    s.from = Some(wm);
    s.wm = to;
    s.open = open;
    s.landed = false;
    s.picture = picture;
    // Locked at the last moment, as the old desktop ended.
    if left_locked() || s.locked {
        s.seal();
    }
    if in_front_again(s, told)
        && let Some(seat) = s.seated()
    {
        let _ = seat.hold(s.held.as_ref());
    }
    s.begin(made.recv_timeout(patience(2000)).ok(), false);
    Ok(())
}
/// If the user has gone to another console, waits until they are back: no desktop starts without a
/// screen, and the new one would be given up for the old. Returns whether they had gone.
fn in_front_again(s: &mut Session, told: &Receiver<Event>) -> bool {
    let mut away = false;
    while !(hold::in_front() && s.seated().is_none_or(seat::Keeper::front)) && !TOLD.load(SeqCst) {
        away = true;
        match told.recv_timeout(Duration::from_millis(20)) {
            Ok(Event::Asked(line, mut g)) => {
                let said = if line == "status" {
                    s.status(false)
                } else {
                    "error: on the way, and waiting until you are back on the desktop's console".into()
                };
                let _ = writeln!(g, "{said}");
            }
            Ok(other) => s.later.push_back(other),
            Err(_) => {}
        }
    }
    away
}
/// For an old desktop that has the card by itself, and lets go of it only as it ends.
#[allow(clippy::too_many_arguments)]
fn leave_the_card(
    s: &mut Session,
    wm: Wm,
    to: Wm,
    picture: Option<&Arc<still::Picture>>,
    ready: Option<hold::Held>,
    quit: impl FnOnce(),
    told: &Receiver<Event>,
    began: Instant,
) -> Result<(), String> {
    // The console paints over everything once this desktop has gone (hold.rs), so it is given the
    // picture's colour. The `Console` of the last crossing was dropped before: that resets the colours.
    if hold::on_a_card() {
        s.console = picture.map(|p| hold::main_colour(p)).or_else(hold::of_theme).and_then(hold::Console::hide);
    }
    let old = s.pid;
    quit();
    let holding = ready.map(|mut held| beside(move || held.show(patience(3000)).map(|()| held)));
    let mut step = 0;
    while step < STEPS.len() && !s.gone.load(SeqCst) {
        // By the clock, so that events do not make it longer.
        let left = patience(STEPS[step]).saturating_sub(began.elapsed());
        if left.is_zero() {
            step += 1;
            match step {
                1 => kill(old, libc::SIGTERM),
                2 | 3 => {
                    kill_all(old);
                    kill_all(s.shows);
                }
                _ => log(&format!("{} would not end; on to {} without it", wm.name(), to.name())),
            }
            continue;
        }
        match told.recv_timeout(left) {
            Ok(Event::Ended(pid, ..)) if pid == old => break,
            Ok(Event::Asked(_, mut g)) => drop(writeln!(g, "error: on the way to {}", to.name())),
            Ok(_) | Err(RecvTimeoutError::Timeout) => {}
            Err(e) => return Err(e.to_string()),
        }
    }
    // If its guard was killed, the compositor still has the screen.
    if s.shows != old && resume::runs(s.shows) {
        kill_all(s.shows);
    }
    // Minato's guard has just reset the console's colours.
    if let Some(console) = &mut s.console {
        console.again();
    }
    log(&format!("{} left after {} ms", wm.name(), began.elapsed().as_millis()));
    timeline::mark(&format!("{} gone", wm.name()));
    if step > 1 {
        s.sorry = Some(hung(wm, STEPS[1]));
    }
    if let Some(holding) = holding {
        timeline::stage(&timeline::CARD);
        match holding
            .recv_timeout(timeline::CARD.patience().saturating_sub(began.elapsed()).max(Duration::from_millis(300)))
        {
            Ok(Ok(held)) => {
                s.held = Some(held);
                timeline::mark("card held");
            }
            Ok(Err(e)) => log(&format!("the picture could not stay on the screen: {e}")),
            Err(_) => log("the graphics card does not answer; the picture could not stay on the screen"),
        }
    }
    Ok(())
}
