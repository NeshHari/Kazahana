//! Frame scheduling. A frame is begun as late before the next vblank as is safe, so that what it
//! shows is fresh. Also counts how smooth and how quick the frames were.

use crate::{Minato, sync::Told};
use calloop::timer::{TimeoutAction, Timer};
use smithay::backend::renderer::{
    element::{Id, RenderElementStates},
    utils::RendererSurfaceStateUserData,
};
use smithay::desktop::utils::send_frames_surface_tree;
use smithay::reexports::wayland_protocols::wp::presentation_time::server::wp_presentation_feedback::Kind;
use smithay::utils::Monotonic;
use smithay::wayland::presentation::Refresh;
use std::collections::{HashSet, VecDeque};
use std::time::Duration;
use wayland_server::protocol::wl_surface::WlSurface;

/// The processor time this thread has used so far. Unlike the time that has passed, it is the same on a busy machine.
pub fn processor() -> Duration {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: a plain call with a place for the answer.
    unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut t) };
    Duration::new(t.tv_sec as u64, t.tv_nsec as u32)
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn of_ms(v: f64) -> Duration {
    Duration::from_secs_f64(v.max(0.0) / 1000.0)
}

/// When a screen shows a frame it is given.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Beat {
    /// At a fixed refresh rate.
    #[default]
    Steady,
    /// At once, without vblank, as the screens of virtual machines do.
    AtOnce,
    /// When the frame arrives (variable refresh), but not sooner than one refresh interval after the last.
    Waits,
    /// When the host of our window sends its frame callback.
    Told,
}

/// The least time left before the vblank, in milliseconds: timers wake us a little late.
const LEAST_MARGIN: f64 = 1.5;
/// The first frames are each drawn right after the last, until it is known how long drawing takes.
const LEARNS: u32 = 12;
/// How many frames the drawing time is judged by.
const RECENT: usize = 240;

/// How long frames of one kind take to draw, in milliseconds.
#[derive(Default)]
struct Costs {
    recent: VecDeque<f64>,
    /// The second longest of `recent`, because the longest may have been an accident, and the median.
    most: f64,
    usual: f64,
    /// The time of a rare frame that took longer and was late. Fades within about a minute of motion.
    once: f64,
}

impl Costs {
    fn judge(&mut self, keep: usize) {
        self.recent.drain(..self.recent.len().saturating_sub(keep));
        let mut all: Vec<f64> = self.recent.iter().copied().collect();
        all.sort_by(f64::total_cmp);
        self.usual = all.get(all.len() / 2).copied().unwrap_or(0.0);
        self.most = all.get(all.len().saturating_sub(2)).copied().unwrap_or(0.0);
    }
    fn ready_for(&self) -> f64 {
        self.most.max(self.once)
    }
}

/// Learns how long drawing takes on this screen, and plans when to begin.
#[derive(Default)]
pub struct Latch {
    pub beat: Beat,
    /// When the last frame was shown.
    pub seen: Option<Duration>,
    /// First for frames in which only the pointer or a program's content changes, second for frames
    /// with windows moving.
    costs: [Costs; 2],
    /// The next frame is of the second kind.
    pub busy: bool,
    /// Time left between the end of drawing and the vblank, in milliseconds.
    margin: f64,
    learned: u32,
    /// Rises with every late frame and falls with every punctual one.
    strain: u32,
    /// The next frame is drawn while the last still waits for its vblank.
    pub ahead: bool,
    /// The longest drawing time in the current run of up to 60 frames, and how many frames that run has.
    lately: (f64, u32),
}

/// When to begin a frame.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Plan {
    pub begin: Duration,
    /// When it will be shown.
    pub aim: Duration,
    /// False if it may well be shown one vblank later. Waiting would not have made it any sooner.
    pub sure: bool,
}

/// When a frame is shown that is begun while the last one, planned for `aim` and drawn at `since`, still
/// waits for its vblank. Without the vblanks that one has missed, slow drawing would leave the plans, and
/// with them every movement, further behind the clock with each frame.
fn after(aim: Duration, since: Duration, refresh: Duration) -> Duration {
    let missed = since.saturating_sub(aim).as_nanos().div_ceil(refresh.as_nanos());
    aim + refresh * (missed as u32 + 1)
}

impl Latch {
    /// How many milliseconds before the vblank to begin.
    pub fn early(&self) -> f64 {
        self.costs[self.busy as usize].ready_for() + self.margin.max(LEAST_MARGIN)
    }

    /// When to begin the next frame.
    pub fn plan(&self, now: Duration, refresh: Duration) -> Plan {
        let sure = |begin, aim| Plan { begin, aim, sure: true };
        // The host's frame callback just came, or came when nothing was new: draw at once.
        if self.beat == Beat::Told {
            return Plan { begin: now, aim: now + refresh, sure: false };
        }
        let Some(seen) = self.seen else { return Plan { begin: now, aim: now + refresh, sure: false } };
        let early = if self.learned < LEARNS { refresh } else { of_ms(self.early()).min(refresh) };
        if self.beat != Beat::Steady {
            let due = seen + refresh;
            return if now >= due {
                sure(now, now + of_ms(self.costs[self.busy as usize].usual).min(refresh))
            } else {
                sure(now.max(due.saturating_sub(early)), due)
            };
        }
        let since = now.saturating_sub(seen);
        let due = seen + refresh * (since.as_nanos() / refresh.as_nanos() + 1) as u32;
        let left = due.saturating_sub(now);
        if left >= early {
            sure(due - early, due)
        } else if since < refresh / 8 {
            // Right after a vblank there is no better time, however long drawing takes.
            sure(now, due)
        } else {
            // It may miss this vblank. Then it is shown at the next, as it would have been
            // if it had waited.
            Plan { begin: now, aim: due, sure: false }
        }
    }

    /// A frame was drawn `time` after its planned beginning.
    pub fn took(&mut self, busy: bool, time: Duration, refresh: Duration) {
        // beyond 1.5 refresh intervals the exact time makes no difference
        self.costs[busy as usize].recent.push_back(ms(time).min(1.5 * ms(refresh)));
        self.judge(busy);
    }

    /// The same frame, once the graphics card has finished it too.
    pub fn took_in_all(&mut self, busy: bool, time: Duration, refresh: Duration) {
        if let Some(last) = self.costs[busy as usize].recent.back_mut() {
            *last = last.max(ms(time).min(1.5 * ms(refresh)));
            self.judge(busy);
        }
    }

    fn judge(&mut self, busy: bool) {
        let c = &mut self.costs[busy as usize];
        c.judge(RECENT);
        self.lately.0 = self.lately.0.max(*c.recent.back().unwrap());
    }

    /// A frame planned for `aim` was shown at `at`. True if that is late.
    pub fn came(&mut self, busy: bool, aim: Duration, sure: bool, at: Duration, refresh: Duration) -> bool {
        let late = sure && at > aim + refresh / 2;
        let beat = ms(refresh);
        self.learned = self.learned.saturating_add(1);
        if self.learned <= LEARNS {
            // the first frames compile shaders and upload textures, so only the last 4 count
            if self.learned == LEARNS {
                self.costs.iter_mut().for_each(|c| c.judge(4));
            }
            self.margin = LEAST_MARGIN;
            return late;
        }
        if late {
            let c = &mut self.costs[busy as usize];
            let took = c.recent.back().copied().unwrap_or(0.0);
            if took <= c.ready_for() + self.margin {
                // It was drawn in time, but the card needed it sooner.
                self.margin = (self.margin * 2.0 + 1.0).min(beat / 2.0);
            } else if took < beat {
                // It took unusually long. A frame that takes a whole interval is late with any margin.
                c.once = c.once.max(took);
            }
            self.strain = (self.strain + 3).min(12);
        } else {
            // halves in about a minute of motion at 60 Hz
            self.margin = (self.margin * 0.9998).max(LEAST_MARGIN);
            self.costs.iter_mut().for_each(|c| c.once *= 0.9998);
            self.strain = self.strain.saturating_sub(1);
        }
        if self.strain >= 8 && self.costs[busy as usize].most > 0.8 * beat {
            self.ahead = true;
        }
        self.lately.1 += 1;
        if self.lately.1 >= 60 {
            if self.ahead && self.lately.0 < 0.65 * beat {
                // drawing is fast again: forget what the slow frames taught
                (self.ahead, self.strain) = (false, 0);
                self.costs.iter_mut().for_each(|c| {
                    c.judge(50);
                    c.once = 0.0;
                });
                self.margin = self.margin.min(2.0 * LEAST_MARGIN);
            }
            self.lately = (0.0, 0);
        }
        late
    }
}

/// Where the time of one frame went, to say why it was late.
#[derive(Clone, Copy, Default)]
pub struct Spent {
    /// It was begun so long after its plan, because something else kept Minato busy.
    pub kept: Duration,
    /// Taking in new content of programs. Part of `drawing`.
    pub taking_in: Duration,
    pub drawing: Duration,
    /// What the graphics card still had to do after that. `None` if it did not say in time.
    pub card: Option<Duration>,
}

/// A frame that is drawn but not on the screen yet.
pub struct Sent {
    pub aim: Duration,
    pub sure: bool,
    pub busy: bool,
    /// When the first input came that this frame answers.
    pub answers: Option<Duration>,
    /// The lock covers everything in it.
    pub veiled: bool,
    pub told: Told,
    /// When it was submitted.
    pub since: Duration,
    /// When drawing began. Its content is as old as that.
    pub begun: Duration,
    pub spent: Spent,
}

/// How many frames used which hardware planes.
#[derive(Default, Clone, Copy)]
pub struct Planes {
    /// Direct scanout: a program's buffer was the whole frame.
    pub direct: u32,
    pub overlays: u32,
    pub pointer: u32,
}

/// One screen's frame timing: when the next frame is due, and the numbers `report` prints.
#[derive(Default)]
pub struct Pace {
    pub wanted: bool,
    /// Variable refresh is allowed for a fullscreen program, if the screen has it.
    pub vrr: bool,
    pub moving: bool,
    pub latch: Latch,
    /// The next frame, while a timer waits for its beginning.
    plan: Option<Plan>,
    pub on_way: VecDeque<Sent>,
    /// The last frame had no damage. Until this time none is drawn; on a screen without vblank, input ends the wait.
    rests: Option<Duration>,
    /// Whether the lock covers everything in that last frame.
    same_veiled: bool,
    /// A frame was refused. Until this time none is tried, not even for new input.
    retry: Duration,
    /// Rises with every `give_up`, so that timers set before it are ignored.
    pub round: u32,
    /// The surfaces visible in the last frame.
    shown: HashSet<Id>,
    pub frames: u32,
    pub empty: u32,
    late: u32,
    shown_last: Option<Duration>,
    gaps: Vec<f64>,
    /// The waits of more than 1.5 frames, in words.
    hitches: Vec<String>,
    /// The same waits while nothing of Minato's own moves, but a program draws one frame after the other: a film, or
    /// the island's curtain when the theme changes. With the last frame, and how many before it came in a row.
    theirs: Vec<f64>,
    row: (Option<Duration>, u32),
    work: Vec<f64>,
    /// The processor time of everything Minato does for one frame in motion: messages, plans and drawing. And how
    /// much the thread had used when the frame before it was sent.
    effort: Vec<f64>,
    effort_from: Option<Duration>,
    /// When the first input came that is not yet passed on. From here its time goes to `inside`,
    /// `answered` and `answers`, and then into the `Sent` frame.
    pub asked: Option<Duration>,
    /// The window manager is working on it.
    inside: Option<Duration>,
    /// The window manager has answered it.
    pub answered: Option<Duration>,
    /// The frame being drawn answers it.
    pub answers: Option<Duration>,
    delays: Vec<f64>,
    ages: Vec<f64>,
    /// Pixels redrawn.
    pub drawn: u64,
    pub planes: Planes,
    /// For yutori.rs: frames since it was last told, and how many of them took too long to draw.
    timed: (u32, u32),
}

/// So many are kept until somebody asks.
const MANY_HITCHES: usize = 32;

/// Why frame `s` came to the screen at `came`, long after the one before it at `last`.
fn hitch(s: &Sent, last: Duration, came: Duration) -> String {
    let Spent { kept, taking_in, drawing, card } = s.spent;
    format!(
        "{:.1} ms: begun {:.1} ms after the last was shown ({:.1} late), drawing {:.1} ({:.1} of it new content), the card {}, shown {:.1} ms after it was sent",
        ms(came.saturating_sub(last)),
        ms(s.begun.saturating_sub(last)),
        ms(kept),
        ms(drawing),
        ms(taking_in),
        card.map_or("did not say".into(), |c| format!("{:.1} more", ms(c))),
        ms(came.saturating_sub(s.begun + drawing)),
    )
}

/// So many frames without a wait between them, and a program is drawing a movement.
const IN_A_ROW: u32 = 3;

/// So many frames say how fast this computer draws.
const ENOUGH: u32 = 15;

/// Nobody may ever ask for the report, so only the last 32,768 to 65,536 values are kept.
fn note(list: &mut Vec<f64>, took: Duration) {
    if list.len() >= 1 << 16 {
        list.drain(..1 << 15);
    }
    list.push(ms(took));
}

impl Pace {
    fn waiting(&self, now: Duration) -> bool {
        now < self.retry || (self.rests.is_some() && (self.latch.beat == Beat::Steady || self.asked.is_none()))
    }

    /// Whether a third of the last frames took nearly a whole refresh interval to draw or longer.
    /// `None` while there are too few new ones.
    pub fn slow(&mut self) -> Option<bool> {
        let (all, slow) = self.timed;
        (all >= ENOUGH).then(|| {
            self.timed = (0, 0);
            slow * 3 >= all
        })
    }

    pub fn worked(&mut self, took: Duration) {
        note(&mut self.work, took);
        let used = processor();
        if let Some(from) = self.effort_from.replace(used).filter(|_| self.moving) {
            note(&mut self.effort, used.saturating_sub(from));
        }
        self.effort_from.take_if(|_| !self.moving);
    }
    /// Frame `s` is on the screen. `at` is the vblank, `came` is when we heard of it, which a late
    /// timer may delay.
    pub fn arrived(&mut self, s: &Sent, at: Duration, came: Duration, refresh: Duration) {
        self.frames += 1;
        self.late += self.latch.came(s.busy, s.aim, s.sure, at, refresh) as u32;
        if self.latch.learned > LEARNS {
            let took = self.latch.costs[s.busy as usize].recent.back().copied().unwrap_or(0.0);
            self.timed = (self.timed.0 + 1, self.timed.1 + (took > 0.8 * ms(refresh)) as u32);
        }
        self.latch.seen = Some(at);
        if let Some(l) = self.shown_last {
            let gap = came.saturating_sub(l);
            note(&mut self.gaps, gap);
            if gap > refresh * 3 / 2 && self.hitches.len() < MANY_HITCHES {
                self.hitches.push(hitch(s, l, came));
            }
        }
        if let Some(gap) = self.row.0.filter(|_| !self.moving).map(|l| came.saturating_sub(l)) {
            // After half a second it was a rest, and no wait.
            if self.row.1 >= IN_A_ROW && gap < Duration::from_millis(500) {
                note(&mut self.theirs, gap);
            }
            self.row.1 = if gap > refresh * 3 / 2 { 0 } else { self.row.1 + 1 };
        }
        self.row.0 = Some(came);
        self.shown_last = self.moving.then_some(came);
        note(&mut self.ages, came.saturating_sub(s.begun));
        if let Some(a) = s.answers {
            note(&mut self.delays, came.saturating_sub(a));
        }
    }
    /// A frame without damage. It counts as shown, so that it leaves no gap in a motion.
    fn same(&mut self, at: Duration) {
        self.empty += 1;
        self.row.0 = Some(at);
        self.shown_last = self.moving.then_some(at);
    }
    /// A new lock begins. A frame that is still on its way may cover everything too, but for the lock
    /// before this one, and one of the open desktop can be queued behind it.
    pub fn nothing_covers(&mut self) {
        self.on_way.iter_mut().for_each(|s| s.veiled = false);
        self.same_veiled = false;
    }
    /// Forgets every submitted frame and every plan.
    pub fn give_up(&mut self) {
        self.on_way.clear();
        self.retry = Duration::ZERO;
        (self.plan, self.rests, self.latch.seen) = (None, None, None);
        self.round += 1;
    }
    /// Notes which input the next frame answers. `still`: nothing is pending with the window manager.
    pub fn answer(&mut self, still: bool) {
        let all = [self.answered.take(), still.then(|| self.asked.take()).flatten()];
        self.answers = all.into_iter().flatten().min();
    }
    /// Takes the visible elements of the frame that was just drawn.
    pub fn shows(&mut self, states: &RenderElementStates) {
        self.shown = states.states.keys().filter(|id| states.element_was_presented((*id).clone())).cloned().collect();
    }
    pub fn is_shown(&self, s: &WlSurface) -> bool {
        self.shown.contains(&Id::from(s))
    }
    /// And the surfaces inside its composed element, which Smithay does not know of.
    pub fn shows_too(&mut self, ids: impl Iterator<Item = Id>) {
        self.shown.extend(ids);
    }
    /// The long waits since the last time, for the statistics.
    pub fn hitches(&mut self) -> Vec<String> {
        std::mem::take(&mut self.hitches)
    }
    /// The graphics card has finished the frame that was begun at `begun`, `took` after it was sent.
    pub fn card_took(&mut self, begun: Duration, took: Duration) {
        self.on_way.iter_mut().filter(|s| s.begun == begun).for_each(|s| s.spent.card = Some(took));
    }
    pub fn report(&mut self, refresh: Duration) -> String {
        let sum = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
        let max = |v: &[f64]| v.iter().cloned().fold(0.0, f64::max);
        let slow = |v: &[f64]| v.iter().filter(|g| **g > ms(refresh) * 1.5).count();
        self.delays.sort_by(f64::total_cmp);
        let most = self.delays.get(self.delays.len() * 95 / 100).copied().unwrap_or(0.0);
        let text = format!(
            "frames {} empty {} | in motion: {} waits, mean {:.2} ms, longest {:.2} ms, {} over 1.5 frames | drawing: mean {:.2} ms, longest {:.2} ms | input to picture: {} times, mean {:.2} ms, 95 in 100 under {:.2} ms, longest {:.2} ms | pixels {} | late {}, begins {:.1} ms before{}, seen {:.1} ms old | alone {} overlays {} pointer {} | processor: mean {:.2} ms, longest {:.2} ms a frame | programs: {} waits, longest {:.2} ms, {} over 1.5 frames",
            self.frames,
            self.empty,
            self.gaps.len(),
            sum(&self.gaps),
            max(&self.gaps),
            slow(&self.gaps),
            sum(&self.work),
            max(&self.work),
            self.delays.len(),
            sum(&self.delays),
            most,
            max(&self.delays),
            self.drawn,
            self.late,
            self.latch.early().min(ms(refresh)),
            if self.latch.ahead { ", two ahead" } else { "" },
            sum(&self.ages),
            self.planes.direct,
            self.planes.overlays,
            self.planes.pointer,
            sum(&self.effort),
            max(&self.effort),
            self.theirs.len(),
            max(&self.theirs),
            slow(&self.theirs)
        );
        self.effort.clear();
        self.theirs.clear();
        (self.frames, self.empty, self.late, self.drawn, self.planes) = (0, 0, 0, 0, Planes::default());
        (self.gaps, self.work, self.delays, self.ages, self.shown_last) = (vec![], vec![], vec![], vec![], None);
        text
    }
}

impl Minato {
    pub fn now(&self) -> Duration {
        self.clock.now().into()
    }

    /// A manage sequence starts. It answers all input up to now.
    pub fn thinks(&mut self) {
        for p in self.heads.iter_mut().map(|h| &mut h.pace) {
            p.inside = [p.inside, p.asked.take()].into_iter().flatten().min();
        }
    }
    /// The window manager has finished its render sequence.
    pub fn has_answered(&mut self) {
        for p in self.heads.iter_mut().map(|h| &mut h.pace) {
            p.answered = [p.answered, p.inside.take()].into_iter().flatten().min();
        }
    }

    /// Runs `what` for screen `id` at `when`, unless its pace gave up in between.
    pub fn at(&mut self, id: u32, when: Duration, what: impl Fn(&mut Minato, usize) + 'static) {
        let Some(round) = self.head(id).map(|h| h.pace.round) else { return };
        let wait = when.saturating_sub(self.now());
        let _ = self.handle.insert_source(Timer::from_duration(wait), move |_, _, q: &mut Minato| {
            if let Some(n) = q.heads.iter().position(|h| h.id == id && h.pace.round == round) {
                what(q, n);
            }
            TimeoutAction::Drop
        });
    }

    /// The plan for screen `n` if it is to be drawn now. If it is too early, a timer wakes the loop.
    pub fn due(&mut self, n: usize) -> Option<Plan> {
        let now = self.now();
        // the window manager's answer usually starts a movement
        let busy = self.moving || self.river.busy() || self.river.gate.is_some();
        let h = &mut self.heads[n];
        let (id, refresh, lit) = (h.id, h.refresh(), h.lit());
        let p = &mut h.pace;
        if !p.wanted || !lit || p.on_way.len() > p.latch.ahead as usize {
            return None;
        }
        if p.waiting(now) {
            return None;
        }
        if std::mem::replace(&mut p.latch.busy, busy) != busy {
            p.plan = None;
        }
        let plan = match p.on_way.back() {
            Some(last) => Plan { begin: now, aim: after(last.aim, last.since, refresh), sure: true },
            None => p.plan.filter(|p| now < p.aim).unwrap_or_else(|| p.latch.plan(now, refresh)),
        };
        if plan.begin > now + Duration::from_micros(50) {
            if p.plan.replace(plan) != Some(plan) {
                // waking the loop is enough: it calls `due` after every event
                self.at(id, plan.begin, |_, _| {});
            }
            return None;
        }
        p.plan = None;
        Some(plan)
    }

    /// The frame for `aim` had no damage.
    pub fn nothing_new(&mut self, n: usize, aim: Duration, veiled: bool, told: Told, answers: Option<Duration>) {
        let (now, refresh) = (self.now(), self.heads[n].refresh());
        let more = self.moving || self.river.busy() || self.river.gate.is_some();
        let p = &mut self.heads[n].pace;
        p.same(aim);
        p.same_veiled = veiled;
        // The window manager is not done, or the first step of a movement changed no pixel:
        // a later frame will answer this input.
        if more {
            p.answered = [p.answered, answers].into_iter().flatten().min();
        }
        // This frame equals the one still on its way, so both are equally safe for the lock.
        if let Some(last) = p.on_way.back_mut() {
            last.veiled = veiled;
        }
        // not more often than the screen could show it
        let until = match p.latch.seen {
            Some(s) => aim.max(s + refresh),
            None => aim,
        }
        .max(now + refresh / 4);
        p.rests = Some(until);
        let (id, told) = (self.heads[n].id, std::cell::RefCell::new(Some(told)));
        self.at(id, until, move |q, n| {
            let h = &mut q.heads[n];
            h.pace.rests = None;
            let veiled = if h.pace.on_way.is_empty() { h.pace.same_veiled } else { h.safe };
            if let Some(told) = told.borrow_mut().take() {
                q.frame_over(n, veiled, told, None);
            }
        });
    }

    /// This frame failed. It is tried again after `wait`.
    pub fn try_again(&mut self, n: usize, wait: Duration) {
        let until = self.now() + wait;
        let id = self.heads[n].id;
        let p = &mut self.heads[n].pace;
        (p.wanted, p.retry, p.plan) = (true, until, None);
        // the input it was for no longer counts for the latency
        p.asked = None;
        self.at(id, until, |_, _| {});
    }

    /// A frame is on screen `n`, or had no damage: visible programs get their frame callbacks and
    /// presentation feedback. `at` is the time the hardware reported.
    pub fn frame_over(&mut self, n: usize, veiled: bool, mut told: Told, at: Option<Duration>) {
        self.heads[n].safe = veiled;
        if veiled {
            self.lock_shown();
        }
        self.tell_frames(n, None);
        self.heads[n].count += 1;
        let refresh = self.heads[n].refresh();
        let refresh = if self.heads[n].pace.latch.beat == Beat::Waits {
            Refresh::variable(refresh)
        } else {
            Refresh::fixed(refresh)
        };
        let kind = if at.is_some() { Kind::Vsync | Kind::HwClock | Kind::HwCompletion } else { Kind::Vsync };
        told.when.presented::<_, Monotonic>(at.unwrap_or(self.now()), refresh, self.heads[n].count, kind);
        told.next_may_come(self);
    }

    /// Whether a screen has painted the surface in its last frame.
    pub fn is_painted(&self, s: &WlSurface) -> bool {
        let id = Id::from(s);
        self.heads.iter().any(|h| h.pace.shown.contains(&id))
    }

    /// Sends frame callbacks. A surface that is not visible, for example under a fullscreen window,
    /// gets one only if `overdue` is given and its last was longer ago than that.
    pub fn tell_frames(&mut self, n: usize, overdue: Option<Duration>) {
        let now = self.now();
        let output = self.heads[n].output.clone();
        // a window may be hidden or shown by its old content while its size changes, and still has to draw
        let changing: Vec<_> =
            self.river.wins.iter().filter(|w| w.changes()).map(|w| w.top.wl_surface().clone()).collect();
        for s in self.surfaces_of(n) {
            let all = changing.contains(&s);
            send_frames_surface_tree(&s, &output, now, overdue, |s, states| {
                let bare = || {
                    states
                        .data_map
                        .get::<RendererSurfaceStateUserData>()
                        .is_none_or(|d| d.lock().unwrap_or_else(std::sync::PoisonError::into_inner).buffer().is_none())
                };
                (all || self.is_painted(s) || bare()).then(|| output.clone())
            });
        }
    }

    /// Called once a second: hidden surfaces get frame callbacks at that rate.
    pub fn tell_hidden(&mut self) {
        for n in 0..self.heads.len() {
            if self.heads[n].lit() {
                self.tell_frames(n, Some(Duration::from_millis(900)));
            }
        }
        self.look_at_waiting();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smithay::output::{Output, PhysicalProperties, Subpixel};
    #[test]
    fn input_cannot_shorten_a_retry() {
        let mut p = Pace::default();
        p.asked = Some(Duration::ZERO);
        p.latch.beat = Beat::AtOnce;
        p.rests = Some(BEAT);
        assert!(!p.waiting(Duration::ZERO));
        p.retry = BEAT * 2;
        p.rests = None;
        assert!(p.waiting(BEAT));
        assert!(!p.waiting(BEAT * 2));
        p.give_up();
        assert!(!p.waiting(Duration::ZERO));
    }

    const BEAT: Duration = Duration::from_micros(16_667);

    fn output() -> Output {
        let about = PhysicalProperties {
            size: (0, 0).into(),
            subpixel: Subpixel::Unknown,
            make: String::new(),
            model: String::new(),
        };
        Output::new("TEST".into(), about)
    }

    #[test]
    fn a_frame_of_the_lock_before_says_nothing_of_the_next() {
        let (output, mut p) = (output(), Pace::default());
        let sent = |veiled| {
            let told = Told::new(smithay::desktop::utils::OutputPresentationFeedback::new(&output), &[]);
            Sent {
                aim: BEAT,
                sure: true,
                busy: false,
                answers: None,
                veiled,
                told,
                since: BEAT,
                begun: BEAT,
                spent: Spent::default(),
            }
        };
        // the last one of the first lock, and one of the desktop, which was open for a moment
        p.on_way.extend([sent(true), sent(false)]);
        p.same_veiled = true;
        p.nothing_covers();
        p.on_way.push_back(sent(true));
        assert!(!p.same_veiled);
        assert_eq!(p.on_way.iter().map(|s| s.veiled).collect::<Vec<_>>(), [false, false, true]);
    }

    #[test]
    fn a_long_wait_says_why() {
        let (output, mut p) = (output(), Pace { moving: true, ..Default::default() });
        for (begun, shown) in [(0, 1), (1, 2), (2, 5)].map(|(a, b)| (BEAT * a, BEAT * b)) {
            let told = Told::new(smithay::desktop::utils::OutputPresentationFeedback::new(&output), &[]);
            let spent = Spent { drawing: of_ms(30.0), taking_in: of_ms(25.0), ..Default::default() };
            let (aim, since) = (begun + BEAT, begun);
            let s = Sent { aim, sure: true, busy: true, answers: None, veiled: false, told, since, begun, spent };
            p.arrived(&s, shown, shown, BEAT);
        }
        let said = p.hitches();
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].starts_with("50.0 ms: ") && said[0].contains("drawing 30.0 (25.0 of it"), "{said:?}");
        assert!(p.hitches().is_empty());
        assert!(p.report(BEAT).ends_with("programs: 0 waits, longest 0.00 ms, 0 over 1.5 frames"));
    }
    #[test]
    fn a_program_that_stops_in_a_movement_is_counted() {
        let (output, mut p) = (output(), Pace::default());
        // Four frames in a row, a stop of six, four again, a rest of two seconds, and one alone.
        for beat in [1, 2, 3, 4, 10, 11, 12, 13, 133, 170] {
            let told = Told::new(smithay::desktop::utils::OutputPresentationFeedback::new(&output), &[]);
            let (at, begun) = (BEAT * beat, BEAT * (beat - 1));
            let s = Sent {
                aim: at,
                sure: true,
                busy: true,
                answers: None,
                veiled: false,
                told,
                since: begun,
                begun,
                spent: Spent::default(),
            };
            p.arrived(&s, at, at, BEAT);
        }
        let said = p.report(BEAT);
        assert!(said.contains("in motion: 0 waits"), "{said}");
        assert!(said.ends_with("programs: 1 waits, longest 100.00 ms, 1 over 1.5 frames"), "{said}");
    }

    #[test]
    fn it_says_when_frames_take_too_long() {
        let output = output();
        let mut p = Pace::default();
        let mut now = BEAT;
        // so many frames of so many ms, each on the screen one beat later; every `nth` of them only
        let mut draw = |p: &mut Pace, frames: usize, cost: f64, nth: usize| {
            for n in 0..frames {
                p.latch.took(false, of_ms(if n % nth == 0 { cost } else { 1.0 }), BEAT);
                let told = Told::new(smithay::desktop::utils::OutputPresentationFeedback::new(&output), &[]);
                let s = Sent {
                    aim: now,
                    sure: true,
                    busy: false,
                    answers: None,
                    veiled: false,
                    told,
                    since: now,
                    begun: now,
                    spent: Spent::default(),
                };
                p.arrived(&s, now, now, BEAT);
                now += BEAT;
            }
        };
        draw(&mut p, LEARNS as usize, 30.0, 1);
        assert_eq!(p.slow(), None, "the first ones compile shaders");
        draw(&mut p, 10, 30.0, 1);
        assert_eq!(p.slow(), None);
        draw(&mut p, 10, 30.0, 1);
        assert_eq!(p.slow(), Some(true));
        assert_eq!(p.slow(), None, "each frame counts once");
        draw(&mut p, 100, 30.0, 5);
        assert_eq!(p.slow(), Some(false), "now and then is no reason");
        draw(&mut p, 100, 9.0, 1);
        assert_eq!(p.slow(), Some(false));
    }

    /// Simulates a screen with a steady refresh where frame `n` takes `cost(n)` ms to draw. Returns how
    /// many frames were late, how many refreshes it took, and the mean age of a frame in ms.
    fn run(l: &mut Latch, frames: usize, cost: impl Fn(usize) -> f64) -> (usize, u32, f64) {
        let beat_after = |t: Duration| BEAT * (t.as_nanos() / BEAT.as_nanos() + 1) as u32;
        let (mut now, mut late, mut age) = (l.seen.unwrap_or(BEAT), 0, 0.0);
        let first = now;
        l.seen = Some(now);
        // the frame submitted last: when it will be shown, for when it was planned, and when it was drawn
        let mut waits: Option<(Duration, Duration, Duration)> = None;
        for n in 0..frames {
            let (begin, aim) = match waits {
                Some((_, aim, since)) => (now, after(aim, since, BEAT)),
                None => {
                    let p = l.plan(now, BEAT);
                    (p.begin, p.aim)
                }
            };
            let done = begin + of_ms(cost(n));
            l.took(false, done - begin, BEAT);
            let mut comes = beat_after(done);
            if let Some((at, aim, _)) = waits.take() {
                late += l.came(false, aim, true, at, BEAT) as usize;
                l.seen = Some(at);
                comes = comes.max(at + BEAT);
            }
            age += ms(comes - begin);
            if l.ahead {
                now = done;
                waits = Some((comes, aim, done));
                // at most two are queued: the next waits until this one is next in line
                now = now.max(comes.saturating_sub(BEAT));
            } else {
                late += l.came(false, aim, true, comes, BEAT) as usize;
                l.seen = Some(comes);
                now = comes;
            }
        }
        if let Some((at, aim, _)) = waits {
            l.came(false, aim, true, at, BEAT);
            (l.seen, now) = (Some(at), at);
        }
        (late, ((now - first).as_nanos() / BEAT.as_nanos()) as u32, age / frames as f64)
    }

    #[test]
    fn it_begins_late_and_is_never_late() {
        let mut l = Latch::default();
        run(&mut l, 50, |_| 1.0);
        let (late, beats, age) = run(&mut l, 1000, |n| 1.0 + (n % 7) as f64 * 0.3);
        assert_eq!((late, beats), (0, 1000));
        assert!(age < 5.0, "{age}");
    }

    #[test]
    fn a_slow_moment_that_comes_again_is_learned() {
        let mut l = Latch::default();
        run(&mut l, 50, |_| 1.0);
        let (late, ..) = run(&mut l, 1000, |n| if n > 100 && n % 50 == 0 { 9.0 } else { 1.0 });
        assert!(late <= 2, "{late}");
        // and is forgotten when it does not happen again
        let (late, _, _) = run(&mut l, 5000, |_| 1.0);
        let (.., age) = run(&mut l, 100, |_| 1.0);
        assert!(late == 0 && age < 6.0, "{late} {age}");
    }

    #[test]
    fn a_movement_does_not_make_the_pointer_slow() {
        let mut l = Latch::default();
        run(&mut l, 50, |_| 1.0);
        (0..50).for_each(|_| l.took(true, Duration::from_millis(7), BEAT));
        assert!(l.early() < 3.0);
        l.busy = true;
        assert!(l.early() > 8.0);
    }

    #[test]
    fn slow_drawing_goes_two_ahead_and_comes_back() {
        let mut l = Latch::default();
        run(&mut l, 50, |_| 1.0);
        let (_, beats, _) = run(&mut l, 600, |_| 20.0);
        assert!(l.ahead);
        // 600 frames of 20 ms are 720 refreshes, and would be 1200 at half the rate
        assert!(beats < 800, "{beats}");
        run(&mut l, 200, |_| 2.0);
        assert!(!l.ahead);
        let (late, beats, age) = run(&mut l, 200, |_| 2.0);
        assert!(late == 0 && beats == 200 && age < 7.0, "{late} {beats} {age}");
    }

    #[test]
    fn slow_drawing_does_not_leave_the_plans_behind() {
        assert_eq!(after(BEAT * 5, BEAT * 5 - Duration::from_millis(2), BEAT), BEAT * 6);
        let (mut aim, mut since) = (BEAT, BEAT);
        for _ in 0..100 {
            aim = after(aim, since, BEAT);
            since += Duration::from_millis(30);
            assert!(since.saturating_sub(aim) < BEAT, "{since:?} {aim:?}");
        }
    }

    #[test]
    fn a_window_is_drawn_when_the_host_asks() {
        let l = Latch { beat: Beat::Told, learned: LEARNS, seen: Some(BEAT), ..Default::default() };
        let now = BEAT + Duration::from_millis(3);
        assert_eq!(l.plan(now, BEAT), Plan { begin: now, aim: now + BEAT, sure: false });
    }

    #[test]
    fn what_nearly_fills_a_beat_keeps_the_rate() {
        let mut l = Latch::default();
        let (_, beats, _) = run(&mut l, 500, |_| 15.8);
        assert!(beats <= 502, "{beats}");
    }

    #[test]
    fn a_screen_without_a_beat_shows_it_at_once() {
        let mut l = Latch { beat: Beat::AtOnce, learned: LEARNS, seen: Some(BEAT), ..Default::default() };
        l.took(false, Duration::from_millis(1), BEAT);
        let later = BEAT * 3 + Duration::from_millis(5);
        assert_eq!(l.plan(later, BEAT).begin, later);
        // but not two within one refresh interval
        let soon = BEAT + Duration::from_millis(1);
        let p = l.plan(soon, BEAT);
        assert!(p.begin > soon + Duration::from_millis(12) && p.aim == BEAT * 2);
        l.beat = Beat::Steady;
        assert!(l.plan(later, BEAT).begin > later);
        // just before a vblank it tries all the same
        let p = l.plan(BEAT * 2 - Duration::from_millis(2), BEAT);
        assert!(p.aim == BEAT * 2 && !p.sure);
    }
}
