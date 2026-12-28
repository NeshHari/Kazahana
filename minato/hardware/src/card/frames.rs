//! From a commit to the screen: a frame waits for its vblank and for what is still being drawn, is shown, and the
//! program is told. `photo` is what a screen shows by then.

use super::buffers::{Fb, yuv};
use super::{ASYNC, Card, Desk, EVENT, NONBLOCK, Refused, State, TEST, clock, no};
use crate::profile::Kind;
use drm_sys::*;
use libc::{EACCES, EBUSY};
use std::sync::atomic::Ordering::SeqCst;
use std::sync::{Arc, MutexGuard};
use std::time::Duration;

struct Flip {
    event: Option<u64>,
    due: Duration,
    /// how long after its vblank the event is sent
    told: Duration,
    state: State,
    fbs: Vec<(u32, Arc<Fb>)>,
    fence: Vec<i32>,
    out: Option<i32>,
    looks: Vec<(u32, u64)>,
    /// lost, stuck or twice
    fault: Option<&'static str>,
}

#[derive(Default)]
pub(super) struct Pipe {
    seq: u64,
    /// frames that were shown
    pub(super) came: u64,
    /// the last vblank and the time between two; none while the CRTC is off
    pub(super) beat: Option<(Duration, Duration)>,
    pending: Option<Flip>,
    pub(super) shown: State,
    pub(super) fbs: Vec<(u32, Arc<Fb>)>,
    pub(super) looks: Vec<(u32, u64)>,
    pub(super) table: Option<Vec<[u16; 3]>>,
}

impl Card {
    pub(super) fn next_beat(&self, crtc: u32, at: Duration) -> Duration {
        let Some((last, each)) = self.pipes[&crtc].beat else { return at };
        if self.val(&self.now, crtc, "VRR_ENABLED") != 0 {
            return at.max(last + each);
        }
        let n = at.saturating_sub(last).as_nanos() / each.as_nanos() + 1;
        last + Duration::from_nanos((each.as_nanos() * n) as u64)
    }

    /// Makes the changes; the screens show them from their next vblank on.
    fn go(&mut self, (mut new, crtcs, full): (State, Vec<u32>, bool), flags: u32, user: u64, outs: &[(u32, u64)]) {
        self.count(if full { "modesets" } else { "flips" });
        let at = clock();
        let fence_props: Vec<(u32, u32)> =
            self.p.all(Kind::Plane).filter_map(|p| Some((p.id, self.p.find(p.id, "IN_FENCE_FD")?))).collect();
        let fences: Vec<(u32, i32)> = fence_props
            .iter()
            .filter_map(|(o, p)| Some((*o, new.insert((*o, *p), u64::MAX)? as i32)))
            .filter(|f| f.1 >= 0)
            .collect();
        // A link is trained again when its connector's crtc is lit again, or when the program sets link-status to good.
        let made: Vec<u32> = self
            .broken
            .iter()
            .copied()
            .filter(|b| {
                let (was, is) = (self.val(&self.now, *b, "CRTC_ID") as u32, self.val(&new, *b, "CRTC_ID") as u32);
                is != 0
                    && self.val(&new, is, "ACTIVE") != 0
                    && (was != is || self.val(&self.now, is, "ACTIVE") == 0 || self.val(&new, *b, "link-status") == 0)
            })
            .collect();
        for b in made {
            self.broken.remove(&b);
            if let Some(p) = self.p.find(b, "link-status") {
                new.insert((b, p), 0);
            }
        }
        self.now = new.clone();
        for crtc in crtcs {
            let on = self.val(&self.now, crtc, "ACTIVE") != 0;
            let mode = self.mode(&self.now, crtc);
            if let (true, Some(m)) = (on, mode) {
                let each = Duration::from_nanos(m.htotal as u64 * m.vtotal as u64 * 1_000_000 / m.clock.max(1) as u64);
                let p = self.pipes.get_mut(&crtc).unwrap();
                if p.beat.is_none_or(|b| b.1 != each) {
                    p.beat = Some((at, each));
                }
            }
            // NVIDIA's driver sends the event at once if only the cursor changed, and for the first frame
            let early = self.p.habit("early-event") > 0
                && (self.pipes[&crtc].fbs.is_empty()
                    || self.p.all(Kind::Plane).all(|p| {
                        p.sort == 2
                            || ["FB_ID", "CRTC_X", "CRTC_Y"]
                                .iter()
                                .all(|n| self.val(&self.pipes[&crtc].shown, p.id, n) == self.val(&new, p.id, n))
                    }));
            let mut due = if early || flags & ASYNC != 0 || !on || self.p.habit("shows-at-once") > 0 {
                at
            } else {
                self.next_beat(crtc, at)
            };
            if let (Some(k), Some((_, each))) = (if on { self.hit("late") } else { None }, self.pipes[&crtc].beat) {
                due += each * k as u32;
            }
            // for frames in a row: how long after the vblank this one was committed, and how many vblanks passed without one
            if let Some((last, each)) = self.pipes[&crtc].beat.filter(|_| on && !full) {
                let (since, went) = (at.saturating_sub(last), due.saturating_sub(last).as_nanos() / each.as_nanos());
                if went < 6 {
                    *self.counts.entry("us into the beat".into()).or_default() += since.as_micros() as u64;
                    *self.counts.entry("beats passed over".into()).or_default() += went.saturating_sub(1) as u64;
                    self.count("frames in a row");
                }
            }
            let told = Duration::from_millis(if on { self.hit("told").unwrap_or(0) as u64 } else { 0 });
            let fault = (flags & EVENT != 0)
                .then(|| self.hit("event"))
                .flatten()
                .map(|n| ["lost", "stuck", "twice"][n as usize % 3]);
            let mut fbs = vec![];
            let mut fence = vec![];
            for p in self.p.all(Kind::Plane).filter(|p| self.val(&self.now, p.id, "CRTC_ID") == crtc as u64) {
                fbs.extend(self.fbs.get(&(self.val(&self.now, p.id, "FB_ID") as u32)).map(|f| (p.id, f.clone())));
                // SAFETY: a file number from the program; if it is not one, this only fails.
                fence.extend(
                    fences
                        .iter()
                        .filter(|f| f.0 == p.id)
                        .map(|f| unsafe { libc::fcntl(f.1, libc::F_DUPFD_CLOEXEC, 100) })
                        .filter(|f| *f >= 0),
                );
            }
            fbs.iter().for_each(|(_, f): &(u32, Arc<Fb>)| f.sent.store(true, SeqCst));
            if on && self.val(&new, crtc, "VRR_ENABLED") != 0 {
                self.count("flips that the screen waited for")
            }
            if fbs.iter().any(|(_, f)| f.buf.foreign) {
                self.count("flips with a program's own picture")
            }
            if fbs.iter().any(|(p, f)| {
                self.p.object(*p).is_some_and(|p| p.sort == 1)
                    && f.w > 0
                    && self.num(&new, *p, "SRC_W") >> 16 != self.num(&new, *p, "CRTC_W")
            }) {
                self.count("flips with a scaled primary plane")
            }
            if fbs.iter().any(|(p, _)| self.p.object(*p).is_some_and(|p| p.sort == 2)) {
                self.count("flips with the pointer on its own plane")
            }
            if !fence.is_empty() {
                self.count("flips with a fence")
            }
            let looks = if fence.is_empty() { fbs.iter().map(|(p, f)| (*p, f.look())).collect() } else { vec![] };
            let out = outs.iter().find(|o| o.0 == crtc).map(|o| {
                // SAFETY: a new file: one end for the program, a copy to signal it with.
                unsafe {
                    let fd = libc::eventfd(0, libc::EFD_CLOEXEC);
                    (o.1 as *mut i32).write_unaligned(fd);
                    libc::fcntl(fd, libc::F_DUPFD_CLOEXEC, 100)
                }
            });
            self.pipes.get_mut(&crtc).unwrap().pending = Some(Flip {
                event: (flags & EVENT != 0).then_some(user),
                due,
                told,
                state: new.clone(),
                fbs,
                fence,
                out,
                looks,
                fault,
            });
        }
    }

    /// Shows every frame that is due by now, and returns when the next one is.
    fn beat(&mut self) -> Option<Duration> {
        let now = clock();
        let due: Vec<u32> = self
            .pipes
            .iter()
            .filter(|(_, p)| p.pending.as_ref().is_some_and(|f| f.due + f.told <= now))
            .map(|(c, _)| *c)
            .collect();
        for crtc in due {
            let pipe = self.pipes.get_mut(&crtc).unwrap();
            let mut f = pipe.pending.take().unwrap();
            // a driver waits this many seconds for a flip, then gives up on it
            if f.fault == Some("stuck") {
                // or never by itself, where only a blocking commit clears it: see `wait`
                let long = if self.p.habit("stuck-until-waited-ms") > 0 { 86_400 } else { 10 };
                (f.fault, f.told, f.due) = (Some("gave up"), Duration::ZERO, now + Duration::from_secs(long));
                pipe.pending = Some(f);
                continue;
            }
            // SAFETY: files of our own, asked only whether they are ready.
            let waits = f.fence.iter().any(
                |fd| unsafe { libc::poll(&mut libc::pollfd { fd: *fd, events: libc::POLLIN, revents: 0 }, 1, 0) } == 0,
            );
            if waits {
                let each = pipe.beat.map_or(Duration::from_millis(16), |b| b.1);
                f.due += each;
                pipe.pending = Some(f);
                self.count("beats waited for a fence");
                continue;
            }
            // Most drivers wait until the drawing has ended, even without a fence.
            let looks: Vec<_> = f.fbs.iter().map(|(p, f)| (*p, f.look())).collect();
            if !f.looks.is_empty() && f.looks != looks && f.fence.is_empty() && self.p.habit("waits-for-drawing") > 0 {
                (f.looks, f.due) = (looks, f.due + pipe.beat.map_or(Duration::from_millis(16), |b| b.1));
                pipe.pending = Some(f);
                self.count("beats waited for drawing");
                continue;
            }
            if let Some((last, each)) = &mut pipe.beat {
                pipe.seq += (f.due.saturating_sub(*last).as_nanos() / each.as_nanos()) as u64;
                *last = f.due;
            }
            // Did anyone draw into a buffer that was queued, or on the screen?
            let was: Vec<_> = pipe.fbs.iter().map(|(p, f)| (*p, f.look())).collect();
            let late = !f.looks.is_empty() && f.looks != looks;
            // Where the driver waits this cannot be told apart from drawing that only began late.
            let drawn_on = pipe.looks != was && self.p.habit("waits-for-drawing") == 0;
            (pipe.shown, pipe.fbs, pipe.looks) = (f.state, f.fbs, looks);
            if pipe.shown.is_empty()
                || self.p.find(crtc, "ACTIVE").is_some_and(|p| pipe.shown.get(&(crtc, p)) == Some(&0))
            {
                pipe.beat = None;
            }
            pipe.came += 1;
            let seq = pipe.seq;
            for fd in f.fence {
                // SAFETY: ours, made in `go`.
                unsafe { libc::close(fd) };
            }
            if let Some(fd) = f.out {
                // SAFETY: the same.
                unsafe { (libc::write(fd, (&1u64 as *const u64).cast(), 8), libc::close(fd)) };
            }
            self.count("shown");
            if late {
                self.count("PICTURE NOT READY when it was sent")
            }
            if drawn_on {
                self.count("DRAWN INTO WHILE ON THE SCREEN")
            }
            if let Some(user) = f.event {
                match f.fault {
                    Some("lost") => {}
                    Some("twice") => (self.tell(crtc, user, f.due, seq), self.tell(crtc, user, f.due, seq)).1,
                    _ => self.tell(crtc, user, f.due, seq),
                }
            }
        }
        self.pipes.values().filter_map(|p| p.pending.as_ref()).map(|f| f.due + f.told).min()
    }

    fn tell(&mut self, crtc: u32, user: u64, at: Duration, seq: u64) {
        // 2: a flip is done
        let mut e = drm_event_vblank {
            base: drm_event { type_: 2, length: 32 },
            user_data: user,
            tv_sec: at.as_secs() as u32,
            tv_usec: at.subsec_micros(),
            sequence: seq as u32,
            crtc_id: crtc,
        };
        // drm_vblank.c, drm_crtc_send_vblank_event: a driver without vblanks has no count of them, and
        // the time is when the event is sent
        if self.p.habit("no-beats") > 0 {
            let now = clock();
            (e.tv_sec, e.tv_usec, e.sequence) = (now.as_secs() as u32, now.subsec_micros(), 0);
        }
        // 1: a time without meaning, as some virtual cards give
        if self.p.habit("no-time") > 0 {
            (e.tv_sec, e.tv_usec) = (0, 0);
        }
        // SAFETY: a file of our own and a plain value of 32 bytes.
        unsafe { libc::send(self.events, (&e as *const drm_event_vblank).cast(), 32, libc::MSG_DONTWAIT) };
        self.count("events");
    }

    /// What screen N shows: its planes composed and its gamma table (GAMMA_LUT) applied.
    pub fn photo(&self, n: usize) -> Option<(u32, u32, Vec<u8>)> {
        let plug = *self.screens.keys().nth(n).filter(|p| !self.broken.contains(p))?;
        let find = |s: &State| self.val(s, plug, "CRTC_ID") as u32;
        let crtc = find(&self.now);
        let pipe = self.pipes.get(&crtc)?;
        let s = &pipe.shown;
        let mode = self.mode(s, crtc).filter(|_| self.val(s, crtc, "ACTIVE") != 0)?;
        let (w, h) = (mode.hdisplay as u32, mode.vdisplay as u32);
        let mut out = vec![0u8; (w * h * 3) as usize];
        let mut planes: Vec<_> = pipe.fbs.iter().map(|(p, f)| (self.p.object(*p).unwrap(), f)).collect();
        planes
            .sort_by_key(|(p, _)| self.p.find(p.id, "zpos").map_or([1, 0, 2][p.sort as usize % 3], |z| s[&(p.id, z)]));
        for (p, f) in planes {
            let get = |n| self.num(s, p.id, n);
            let (sx, sy, sw, sh) = (get("SRC_X"), get("SRC_Y"), get("SRC_W"), get("SRC_H"));
            let (cx, cy, cw, ch) = (get("CRTC_X"), get("CRTC_Y"), get("CRTC_W"), get("CRTC_H"));
            // The letters of the format: X is without alpha, A with it; then R or B, whichever comes first.
            let (alpha, swapped) = (f.format as u8 == b'A' && p.sort != 1, f.format.to_le_bytes()[1] == b'B');
            let deep = f.format.to_le_bytes()[2] == b'3';
            for y in cy.max(0)..(cy + ch).min(h as i64) {
                for x in cx.max(0)..(cx + cw).min(w as i64) {
                    let (fx, fy) = (((sx + (x - cx) * sw / cw) >> 16) as u32, ((sy + (y - cy) * sh / ch) >> 16) as u32);
                    if yuv(f.format) {
                        out[((y as u32 * w + x as u32) * 3) as usize..][..3].copy_from_slice(&f.film(fx, fy));
                        continue;
                    }
                    let v = f.at(fx, fy);
                    let (mut c, a) = if deep {
                        ([(v >> 22) as u8, (v >> 12) as u8, (v >> 2) as u8], 255)
                    } else {
                        ([(v >> 16) as u8, (v >> 8) as u8, v as u8], if alpha { v >> 24 } else { 255 })
                    };
                    if swapped {
                        c.swap(0, 2)
                    }
                    let to = &mut out[((y as u32 * w + x as u32) * 3) as usize..][..3];
                    to.iter_mut()
                        .zip(c)
                        .for_each(|(t, c)| *t = (c as u32 + *t as u32 * (255 - a) / 255).min(255) as u8);
                }
            }
        }
        let table: Option<Vec<[u16; 3]>> = match self.blobs.get(&(self.val(s, crtc, "GAMMA_LUT") as u32)) {
            Some(b) => Some(
                b.as_chunks::<8>().0.iter().map(|c| [0, 2, 4].map(|n| u16::from_ne_bytes([c[n], c[n + 1]]))).collect(),
            ),
            None => pipe.table.clone().filter(|_| self.p.habit("table-does-nothing") == 0),
        };
        if let Some(t) = table.filter(|t| t.len() > 1) {
            out.iter_mut().enumerate().for_each(|(n, v)| *v = (t[*v as usize * (t.len() - 1) / 255][n % 3] >> 8) as u8);
        }
        Some((w, h, out))
    }
}

fn wait<'a>(d: &'static Desk, g: MutexGuard<'a, Card>, crtcs: &[u32]) -> MutexGuard<'a, Card> {
    let busy = |c: &mut Card| !c.gone && crtcs.iter().any(|p| c.pipes[p].pending.is_some());
    let most = g.p.habit("stuck-until-waited-ms") as u64;
    if most == 0 {
        return d.woken.wait_while(g, busy).unwrap();
    }
    let (mut g, over) = d.woken.wait_timeout_while(g, Duration::from_millis(most), busy).unwrap();
    if over.timed_out() {
        g.count("flips given up by a commit that waited");
        g.say("a flip never ended, and the next commit goes on without it");
        // a real driver sends its event with that of the next one; here it is lost
        crtcs.iter().for_each(|p| g.pipes.get_mut(p).unwrap().pending = None);
    }
    g
}

/// A commit, with what the kernel does around it.
pub(super) fn commit(
    d: &'static Desk,
    changes: &[(u32, u32, u64)],
    flags: u32,
    user: u64,
    outs: &[(u32, u64)],
) -> Result<(), Refused> {
    let mut c = d.card.lock().unwrap();
    if !c.master {
        return no(EACCES, "another program has the screens");
    }
    if flags & TEST != 0 {
        c.count("tests");
        c.trip("test")?;
        return c.weigh(changes, flags).map(drop);
    }
    let weighed = c.weigh(changes, flags)?;
    let crtcs = weighed.1.clone();
    if crtcs.iter().any(|p| c.pipes[p].pending.is_some()) {
        if flags & NONBLOCK != 0 {
            return no(EBUSY, "the frame before is not on the screen yet");
        }
        c = wait(d, c, &crtcs);
    }
    c.trip(if weighed.2 { "modeset" } else { "flip" })?;
    let slow = if weighed.2 { c.p.habit("modeset-takes-ms") as u64 } else { 0 };
    let dark = weighed.2 && c.hit("dark").is_some();
    c.go(weighed, flags, user, outs);
    if dark {
        // the driver could not do it after all, reports nothing, and the screen stays dark
        c.pipes.values_mut().for_each(|p| {
            if let Some(f) = &mut p.pending {
                (f.state, f.fbs, f.looks) = (State::new(), vec![], vec![])
            }
        });
    }
    d.woken.notify_all();
    if flags & NONBLOCK == 0 {
        c = wait(d, c, &crtcs);
        drop(c);
        std::thread::sleep(Duration::from_millis(slow));
    }
    Ok(())
}

/// The clock of the screens. It runs in a thread of its own.
pub fn beats(d: &'static Desk) {
    let mut c = d.card.lock().unwrap();
    loop {
        let next = c.beat();
        d.woken.notify_all();
        c = match next {
            None => d.woken.wait(c).unwrap(),
            Some(t) => d.woken.wait_timeout(c, t.saturating_sub(clock())).unwrap().0,
        };
    }
}
