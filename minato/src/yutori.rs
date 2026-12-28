//! Yutori (ゆとり, room to spare): where frames take too long, or the computer is short of memory or
//! nearly out of battery, Minato leaves out decoration, the costliest first, and puts it back once
//! there is room. Movements never change.
//!
//! How long frames take Minato knows itself. The rest Watari finds out for the whole desktop and
//! writes to $XDG_RUNTIME_DIR/watari/yutori; without that file nothing is short.
//!
//! Until the island has started, everything serves the first picture and the opening: nothing goes and
//! nothing is given back, unless memory is really about to run out. The island then writes `started-`
//! and its display into the same folder.
//!
//! MINATO_YUTORI: 0 always draws everything, for films and for checks that compare pictures; 1 and 2
//! stay at that step; `on` follows; `room` follows Watari alone, not the drawing times, which without
//! a graphics card depend on what else the computer does. Without it a screen follows, and
//! `--headless` draws everything.

use crate::Minato;
use calloop::{Interest, Mode as Poll, PostAction, generic::Generic};
use std::ffi::CString;
use std::os::fd::{FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;

/// The steps: 1, glass over windows shows only the wallpaper, whose blur is there already and costs
/// nothing while things move; 2, no shadows either.
const MOST: u8 = 2;
/// Seconds without a slow frame before something comes back, and the most this grows to where it
/// soon has to go again.
const CALM: f64 = 20.0;
const LONGEST: f64 = 960.0;
/// It had to go again within this many seconds.
const SOON: f64 = 600.0;
/// The most seconds a start takes: where no island says that it is done, it is over then.
const START: f64 = 30.0;
/// Seconds that glass or shadows take to come or go.
const FADES: f64 = 0.8;

/// How much of the decoration is drawn, from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Full {
    /// Of the blur of what is really behind the glass of a window or menu.
    pub glass: f32,
    pub shadow: f32,
}

impl Full {
    pub const ALL: Full = Full { glass: 1.0, shadow: 1.0 };
}

/// Decides by the drawing times alone.
#[derive(Debug, Default)]
struct Judge {
    step: u8,
    /// Since when no frame was slow.
    calm: Option<f64>,
    /// How long it has to be calm.
    wait: f64,
    /// When something last came back.
    back: Option<f64>,
}

impl Judge {
    /// Called once a second. `slow`: too many of the last frames took too long; `None` if there were
    /// too few to say.
    fn look(&mut self, slow: Option<bool>, now: f64) {
        if slow == Some(true) {
            self.calm = Some(now);
            if self.step < MOST {
                self.step += 1;
                self.wait = match self.back.take() {
                    Some(b) if now - b < SOON => (self.wait * 2.0).min(LONGEST),
                    _ => CALM,
                };
            }
        } else if self.step > 0 && now - *self.calm.get_or_insert(now) >= self.wait {
            self.step -= 1;
            (self.calm, self.back) = (Some(now), Some(now));
        }
    }
}

/// What Watari says.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Told {
    /// Memory is short.
    room: bool,
    /// It is about to run out.
    out: bool,
    /// The battery is nearly empty.
    low: bool,
}

impl Told {
    fn read(text: &str) -> Told {
        let word = |name: &str| {
            text.split_once(&format!("\"{name}\":\"")).and_then(|(_, t)| t.split_once('"')).map(|(w, _)| w)
        };
        Told {
            room: matches!(word("room"), Some("tight" | "none")),
            out: word("room") == Some("none"),
            low: word("power") == Some("low"),
        }
    }
}

#[derive(Debug)]
pub struct Yutori {
    hold: Option<u8>,
    /// Drawing times count.
    times: bool,
    judge: Judge,
    told: Told,
    /// The desktop still starts.
    starting: bool,
    /// When Minato was first asked, by its clock.
    began: Option<f64>,
    /// The step the picture is at, or on its way to.
    step: u8,
    /// How far glass and shadows are there, evenly in time.
    at: [f64; 2],
}

impl Yutori {
    pub fn new(headless: bool) -> Self {
        let asked = std::env::var("MINATO_YUTORI");
        let hold = match asked.as_deref() {
            Ok("on" | "room") => None,
            Ok(n) => Some(n.parse().unwrap_or(0).min(MOST)),
            Err(_) => headless.then_some(0),
        };
        let step = hold.unwrap_or(0);
        Yutori {
            hold,
            times: asked.as_deref() != Ok("room"),
            judge: Judge::default(),
            told: Told::default(),
            starting: hold.is_none(),
            began: None,
            step,
            at: Self::goal(step),
        }
    }
    fn goal(step: u8) -> [f64; 2] {
        [1, 2].map(|gone_at| if step >= gone_at { 0.0 } else { 1.0 })
    }
    fn wanted(&self) -> u8 {
        self.hold.unwrap_or_else(|| self.judge.step.max((self.short() || self.told.low && !self.starting) as u8))
    }
    /// Memory is so short that what no one sees is better given back.
    pub fn short(&self) -> bool {
        self.hold.is_none() && if self.starting { self.told.out } else { self.told.room }
    }
    pub fn full(&self) -> Full {
        let [glass, shadow] = self.at.map(|a| (a * a * (3.0 - 2.0 * a)) as f32);
        Full { glass, shadow }
    }
    /// True while something comes or goes.
    pub fn fade(&mut self, dt: f64) -> bool {
        let goal = Self::goal(self.step);
        let was = self.at;
        for (a, to) in self.at.iter_mut().zip(goal) {
            *a = if *a < to { (*a + dt / FADES).min(to) } else { (*a - dt / FADES).max(to) };
        }
        self.at != was
    }
    pub fn said(&self) -> String {
        let f = self.full();
        format!(
            "yutori: step {} glass {:.2} shadow {:.2} | frames {} room {} battery {}",
            self.step,
            f.glass,
            f.shadow,
            self.judge.step,
            if self.told.room { "short" } else { "fine" },
            if self.told.low { "low" } else { "fine" }
        )
    }
}

impl Minato {
    /// Once a second.
    pub fn look_at_yutori(&mut self) {
        let now = self.now().as_secs_f64();
        // Asked during the start too: its slow frames are not to count afterwards.
        let slow = self.heads.iter_mut().filter_map(|h| h.pace.slow()).max();
        self.yutori.starting &= now - *self.yutori.began.get_or_insert(now) < START;
        self.yutori.judge.look(slow.filter(|_| self.yutori.times && !self.yutori.starting), now);
        self.follow_yutori();
    }

    fn follow_yutori(&mut self) {
        let y = &mut self.yutori;
        let to = y.wanted();
        // It goes at once, and comes back only when nothing moves.
        if to > y.step || to < y.step && !self.moving {
            y.step = to;
            println!("minato: {}", y.said());
            self.redraw();
        }
    }
}

/// Reads what Watari says now, and again each time it says something else. `display` is Minato's own.
pub fn listen(q: &mut Minato, display: &str) -> Result<(), Box<dyn std::error::Error>> {
    let Some(folder) = std::env::var_os("XDG_RUNTIME_DIR").map(|d| PathBuf::from(d).join("watari")) else {
        return Ok(());
    };
    if q.yutori.hold.is_some() {
        return Ok(());
    }
    // Watari may start later, and replaces the file whole. So the folder is watched.
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&folder)?;
    // Nobody can have started on this display yet, so such a file is an earlier desktop's.
    let started = folder.join(format!("started-{display}"));
    let _ = std::fs::remove_file(&started);
    let name = CString::new(folder.as_os_str().as_bytes())?;
    // SAFETY: plain calls with a valid string; the new descriptor is owned here and nowhere else.
    let watch = unsafe {
        let fd = libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC);
        if fd < 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        let fd = OwnedFd::from_raw_fd(fd);
        if libc::inotify_add_watch(
            std::os::fd::AsRawFd::as_raw_fd(&fd),
            name.as_ptr(),
            libc::IN_MOVED_TO | libc::IN_CLOSE_WRITE | libc::IN_DELETE,
        ) < 0
        {
            return Err(std::io::Error::last_os_error().into());
        }
        std::fs::File::from(fd)
    };
    let file = folder.join("yutori");
    let read = move |q: &mut Minato| {
        q.yutori.told = std::fs::read_to_string(&file).map(|t| Told::read(&t)).unwrap_or_default();
        // An island that starts again later does not make it a new start.
        q.yutori.starting &= !started.exists();
        q.follow_yutori();
    };
    read(q);
    q.handle.insert_source(Generic::new(watch, Interest::READ, Poll::Level), move |_, watch, q| {
        let mut events = [0u8; 4096];
        // SAFETY: the file is read, never replaced or closed.
        while std::io::Read::read(unsafe { watch.get_mut() }, &mut events).is_ok_and(|n| n > 0) {}
        read(q);
        Ok(PostAction::Continue)
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Looks once a second from `from` on, and returns when the step changed and to what.
    fn looks(j: &mut Judge, from: u32, seconds: u32, slow: impl Fn(u32, u8) -> Option<bool>) -> Vec<(u32, u8)> {
        (from..from + seconds)
            .filter_map(|s| {
                let was = j.step;
                j.look(slow(s, was), s as f64);
                (j.step != was).then_some((s, j.step))
            })
            .collect()
    }

    #[test]
    fn a_machine_that_keeps_up_draws_everything() {
        assert_eq!(looks(&mut Judge::default(), 0, 5000, |s, _| (s % 3 > 0).then_some(false)), []);
    }

    #[test]
    fn slow_frames_cost_one_step_at_a_time_and_it_comes_back() {
        let mut j = Judge::default();
        assert_eq!(looks(&mut j, 0, 100, |s, _| Some(s < 5)), [(0, 1), (1, 2), (24, 1), (44, 0)]);
    }

    #[test]
    fn rest_brings_it_back_too() {
        let mut j = Judge::default();
        assert_eq!(looks(&mut j, 0, 100, |s, _| (s == 0).then_some(true)), [(0, 1), (20, 0)]);
    }

    #[test]
    fn a_machine_that_is_always_too_slow_is_asked_less_and_less_often() {
        let mut j = Judge::default();
        // without glass over windows it keeps up
        let all = looks(&mut j, 0, 4 * 3600, |_, step| Some(step == 0));
        let ups: Vec<u32> = all.iter().filter(|(_, to)| *to == 0).map(|(s, _)| *s).collect();
        assert_eq!(ups[..4], [20, 61, 142, 303]);
        assert!(ups.windows(2).all(|w| w[1] - w[0] <= LONGEST as u32 + 1) && ups.len() < 25, "{ups:?}");
        // once that machine has time again, it is not held against it for ever
        let later = 4 * 3600 + 2000;
        looks(&mut j, 4 * 3600, 2000, |_, _| Some(false));
        assert_eq!(looks(&mut j, later, 60, |s, _| Some(s == later)), [(later, 1), (later + 20, 0)]);
    }

    #[test]
    fn it_reads_what_watari_writes() {
        let told = |room: &str, power: &str| {
            Told::read(&format!(
                "{{\"room\":\"{room}\",\"work\":\"free\",\"power\":\"{power}\",\"full\":false,\"why\":\"2.0 of 8 GB are free\"}}\n"
            ))
        };
        assert_eq!(told("ample", "mains"), Told::default());
        assert_eq!(told("usual", "battery"), Told::default());
        assert_eq!(told("tight", "mains"), Told { room: true, out: false, low: false });
        assert_eq!(told("none", "low"), Told { room: true, out: true, low: true });
        for bad in ["", "{", "{\"room\":\"", "{\"room\":5}", "nonsense \"room\":\"new word\""] {
            assert_eq!(Told::read(bad), Told::default(), "{bad}");
        }
    }

    #[test]
    fn nothing_goes_while_the_desktop_starts_unless_memory_runs_out() {
        let mut y = Yutori {
            hold: None,
            times: true,
            judge: Judge::default(),
            told: Told { room: true, out: false, low: true },
            starting: true,
            began: None,
            step: 0,
            at: [1.0; 2],
        };
        assert!(y.wanted() == 0 && !y.short());
        y.told.out = true;
        assert!(y.wanted() == 1 && y.short());
        y.told.out = false;
        y.starting = false;
        assert!(y.wanted() == 1 && y.short());
    }

    #[test]
    fn decoration_goes_and_comes_without_a_jump() {
        let mut y = Yutori {
            hold: None,
            times: true,
            judge: Judge::default(),
            told: Told { room: true, ..Told::default() },
            starting: false,
            began: None,
            step: 0,
            at: [1.0; 2],
        };
        assert_eq!(y.wanted(), 1);
        assert!(!y.fade(0.016) && y.full() == Full::ALL);
        for (to, end) in [(1, [0.0, 1.0]), (2, [0.0, 0.0]), (0, [1.0, 1.0])] {
            y.step = to;
            let (mut last, mut frames) = (y.full(), 0);
            while y.fade(1.0 / 60.0) {
                let now = y.full();
                assert!(
                    (now.glass - last.glass).abs() < 0.04 && (now.shadow - last.shadow).abs() < 0.04,
                    "{last:?} {now:?}"
                );
                (last, frames) = (now, frames + 1);
            }
            assert_eq!([last.glass, last.shadow], end);
            assert!((47..=49).contains(&frames), "{frames}");
        }
    }
}
