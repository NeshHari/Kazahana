//! The session lock (ext-session-lock-v1). While it is on, a screen shows the lock's surface or
//! black, and keys and the pointer reach nothing else: no other window, no binding of the window
//! manager. If the lock program dies, the screens stay locked until another one takes its place and
//! unlocks. Smithay's version is not used: there a program that was refused the lock can unlock
//! someone else's.

pub use self::manager::ExtSessionLockManagerV1;
use crate::{
    Minato, Screens,
    guard::{self, Mark},
    head::{Back, tell_scale},
};
use smithay::input::pointer::CursorImageStatus;
use smithay::output::Output;
use smithay::utils::{SERIAL_COUNTER, Serial};
use smithay::wayland::compositor;
use std::time::{Duration, Instant};
use wayland_protocols::ext::session_lock::v1::server::{
    ext_session_lock_manager_v1 as manager,
    ext_session_lock_surface_v1::{self as face, ExtSessionLockSurfaceV1},
    ext_session_lock_v1::{self as lock, ExtSessionLockV1},
};
use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
    backend::{ClientId, protocol::ProtocolError},
    protocol::wl_surface::WlSurface,
};

const ROLE: &str = "ext_session_lock_surface_v1";

pub struct Lock {
    /// None while there is no lock program, after a crash of Minato or of the program.
    obj: Option<ExtSessionLockV1>,
    /// Tells the guard and the next Minato that the screens are locked, see guard.rs. None in a window.
    mark: Option<Mark>,
    /// `locked` was sent: nothing else is on any screen.
    told: bool,
    hiding: bool,
    since: Instant,
    /// Took over from a lock that died: destroying this one does not unlock.
    again: bool,
    faces: Vec<Face>,
    asks: Asks,
}

impl Lock {
    // Once the first covered frame is on its way, even a newly connected
    // screen without a lock surface must not queue a frame of the desktop.
    fn hide(&mut self, ready: bool) -> bool {
        self.hiding |= self.told || self.again || ready;
        self.hiding
    }
}

/// Whether the lock program still responds, see `is_the_lock_there`.
#[derive(Default)]
struct Asks {
    /// Somebody typed or pointed since it was last asked.
    used: bool,
    last: Option<Instant>,
    /// How many checks, one a second, have gone by without an answer.
    silent: u32,
}

/// It is asked at most this often.
const ASKED: Duration = Duration::from_secs(10);
/// After so many checks without an answer it is killed. That is generous: a good lock on a slow
/// machine must survive. When Minato itself hardly gets to run, the checks come later as well.
const SILENT: u32 = 40;

struct Face {
    obj: ExtSessionLockSurfaceV1,
    surface: WlSurface,
    output: Output,
    size: (i32, i32),
    target: (i32, i32),
    asked: Vec<(Serial, (i32, i32))>,
    drawn: bool,
    full: bool,
    /// Its screen was unplugged. If that comes back, this surface still counts until the program
    /// makes another one for what looks like a new screen to it.
    left: bool,
}

fn covers(commit: Option<(i32, i32)>, acknowledged: (i32, i32), current: (i32, i32)) -> bool {
    current.0 > 0 && current.1 > 0 && acknowledged == current && commit == Some(current)
}

// A surface smaller than the screen still takes input. Its size only decides
// whether black is drawn behind it, never whether the password field can be reached.
fn face_state(buffer: bool, commit: Option<(i32, i32)>, acknowledged: (i32, i32), current: (i32, i32)) -> (bool, bool) {
    (buffer, buffer && covers(commit, acknowledged, current))
}

impl Face {
    fn ask(&mut self, size: (i32, i32)) {
        let serial = SERIAL_COUNTER.next_serial();
        self.asked.push((serial, size));
        self.obj.configure(serial.into(), size.0 as u32, size.1 as u32);
    }
}

/// The lock program Minato starts itself while the screens are locked and there is none.
#[derive(Default)]
pub struct Starter {
    child: Option<std::process::Child>,
    /// The sessions of those started so far. What one starts stays in its session (setsid), even after
    /// it has ended. A process in one of these may take over while the screens stay locked.
    ours: Vec<i32>,
    began: Option<Instant>,
    next: Option<Instant>,
    tried: u32,
}

/// A started program that has not locked yet, but still runs, gets this long before the next try.
const AT_IT: Duration = Duration::from_secs(60);

fn presented(safe: bool, awake: bool) -> bool {
    safe && awake
}

fn trusted_session(ours: &[i32], session: i32) -> bool {
    session > 0 && ours.contains(&session)
}

impl Starter {
    /// Kills it, with what it started.
    fn end(&mut self) {
        if let Some(mut old) = self.child.take() {
            // SAFETY: it has not been waited for, so the pid is still its own.
            unsafe { libc::kill(-(old.id() as i32), libc::SIGKILL) };
            let _ = old.wait();
        }
    }
}

impl Minato {
    /// If the last Minato of this session ended while locked, this one starts locked.
    pub fn locked_before(&mut self) {
        if let Some(mark) = guard::was_locked() {
            println!("minato: begins locked, as the last one ended");
            self.lock = Some(Lock {
                obj: None,
                mark: Some(mark),
                told: true,
                hiding: true,
                since: Instant::now(),
                again: true,
                faces: vec![],
                asks: Default::default(),
            });
        }
    }

    /// Once a second.
    pub fn see_to_the_lock(&mut self) {
        self.darken_what_shows_too_much();
        self.is_the_lock_there();
        self.start_a_lock();
    }

    /// A lock program can hang with its connection open, and then nobody can unlock. The protocol has
    /// no ping, but every configure has to be acknowledged, so while somebody types the current size
    /// is configured once more. If nothing at all comes back, the program is killed. So is one that
    /// answers and shows nothing on any lit screen: no key reaches it, and there is no way in. This is
    /// only done if Minato can start another (MINATO_LOCK); otherwise the hanging one may still recover.
    fn is_the_lock_there(&mut self) {
        let none = self.lock_focus().is_none() && self.heads.iter().any(|h| h.lit());
        let Some(l) = self.lock.as_mut().filter(|_| std::env::var_os("MINATO_LOCK").is_some()) else { return };
        let Some(who) = l.obj.as_ref().and_then(|o| o.client()) else { return };
        let owes = l.faces.iter().filter(|f| f.obj.is_alive()).any(|f| !f.asked.is_empty());
        if !owes && !none {
            l.asks.silent = 0;
            // a surface whose screen went before its first configure has no size to repeat
            let face = l.faces.iter_mut().find(|f| f.obj.is_alive() && f.size != (0, 0));
            if let Some(f) = face.filter(|_| l.asks.used && l.asks.last.is_none_or(|a| a.elapsed() > ASKED)) {
                l.asks = Asks { last: Some(Instant::now()), ..Default::default() };
                f.ask(f.size);
            }
            return;
        }
        l.asks.silent += 1;
        if l.asks.silent < SILENT {
            return;
        }
        println!("minato: the lock program {} and is replaced", if owes { "does not answer" } else { "shows nothing" });
        let why = ProtocolError {
            code: 0,
            object_id: 0,
            object_interface: "ext_session_lock_v1".into(),
            message: "it did not answer".into(),
        };
        who.kill(&self.dh, why);
        self.lock_starter.end();
        self.lock_died();
    }

    /// Somebody typed or pointed.
    pub fn lock_used(&mut self) {
        self.lock.iter_mut().for_each(|l| l.asks.used = true);
    }

    /// After a crash the lock program is gone too, and a black screen that nothing can unlock is safe
    /// but useless. MINATO_LOCK is the command that locks.
    fn start_a_lock(&mut self) {
        let there = self.lock.as_ref().is_none_or(|l| l.obj.as_ref().is_some_and(|o| o.is_alive()));
        let s = &mut self.lock_starter;
        if s.child.as_mut().is_some_and(|c| !matches!(c.try_wait(), Ok(None))) {
            s.child = None;
        }
        if there {
            // if it dies, it gets as long again to come back by itself
            (s.next, s.tried, s.began) = (None, 0, self.lock.as_ref().map(|_| Instant::now()));
            return;
        }
        let Some(command) = std::env::var_os("MINATO_LOCK") else { return };
        let now = Instant::now();
        // If the first try does not lock, the next ones follow after 2, 4 and up to 32 s, for ever.
        let at_it = s.child.is_some() && s.began.is_some_and(|b| b.elapsed() < AT_IT);
        if at_it || now < *s.next.get_or_insert(now) {
            return;
        }
        s.tried += 1;
        s.next = Some(now + Duration::from_secs(1 << s.tried.min(5)));
        s.end();
        println!("minato: starts the lock program");
        let mut sh = std::process::Command::new("sh");
        crate::hears_signals(&mut sh);
        use std::os::unix::process::CommandExt;
        // SAFETY: a call that is allowed between fork and exec.
        unsafe { sh.pre_exec(|| if libc::setsid() < 0 { Err(std::io::Error::last_os_error()) } else { Ok(()) }) };
        // Tells it that the lock before it is gone, whatever state that left behind.
        sh.arg("-c").arg(command).env("MINATO_LOCKED", "1");
        s.child = sh.spawn().map_err(|e| eprintln!("minato: the lock program did not start: {e}")).ok();
        s.began = Some(now);
        s.ours.extend(s.child.as_ref().map(|c| c.id() as i32));
    }

    /// Whoever takes over from a lock that died can unlock. With MINATO_LOCK only the program Minato
    /// started may. Without it any program may, or a crash of the lock would
    /// lock you out for good. `watari run` sets it.
    fn may_take_over(&self, who: &Client) -> bool {
        let pid = who.get_credentials(&self.dh).map_or(0, |c| c.pid);
        // SAFETY: a plain query. Pid 0 is a process not visible from here, and would mean Minato itself.
        std::env::var_os("MINATO_LOCK").is_none()
            || pid > 0 && trusted_session(&self.lock_starter.ours, unsafe { libc::getsid(pid) })
    }

    /// Whether black goes behind the lock on this screen, because its surface does not cover it.
    pub fn lock_needs_black(&self, on: &Output) -> bool {
        !self
            .lock
            .iter()
            .flat_map(|l| &l.faces)
            .any(|f| f.output == *on && f.full && f.obj.is_alive() && f.surface.is_alive())
    }

    /// The lock's surface on a screen, once it has drawn something.
    pub fn lock_face(&self, on: &Output) -> Option<WlSurface> {
        let l = self.lock.as_ref()?;
        l.faces
            .iter()
            .find(|f| f.output == *on && f.drawn && f.obj.is_alive() && f.surface.is_alive())
            .map(|f| f.surface.clone())
    }

    /// Whether a frame has to hide the desktop. The desktop stays visible until the lock has drawn
    /// itself, for a fifth of a second at most: input does not reach it any more, and there is no
    /// black flash.
    pub fn hides(&mut self) -> bool {
        self.lock.as_mut().is_some_and(|l| {
            let all =
                self.heads.iter().filter(|h| h.lit()).all(|h| l.faces.iter().any(|f| f.output == h.output && f.drawn));
            // with a lock that takes over the desktop is never shown, not even for a moment
            l.hide(all || l.since.elapsed() > Duration::from_millis(200))
        })
    }

    /// The surface with the keyboard focus while locked: one that has drawn something, on the
    /// pointer's screen if that is lit, else on another. While there is none, keys go nowhere.
    pub fn lock_focus(&self) -> Option<WlSurface> {
        let l = self.lock.as_ref()?;
        let here = self.head_at(self.pointer.current_location());
        let seen = self.heads.iter().enumerate().filter(|(_, h)| h.lit()).filter_map(|(n, h)| {
            let f =
                l.faces.iter().find(|f| f.output == h.output && f.drawn && f.surface.is_alive() && f.obj.is_alive())?;
            Some((n != here, f))
        });
        seen.min_by_key(|s| s.0).map(|s| s.1.surface.clone())
    }

    /// After a lock surface or a screen came or went.
    fn lock_focus_again(&mut self) {
        self.keyboard_again();
        self.pointer_focus_again();
    }

    /// Called when a screen shows its first safe frame: once all do, `locked` is sent. A lock that
    /// takes over finds them black already, and has to have a surface first.
    pub fn lock_shown(&mut self) {
        let awake = self.awake();
        if !awake && self.lock.is_some() {
            // A session pause gets here before the card is released. A frame that is still
            // pending says nothing about what the screen shows when the session resumes.
            for h in &mut self.heads {
                h.safe = presented(h.safe, awake);
                h.pace.give_up();
                h.open = 0;
            }
        }
        let safe = !awake || self.heads.iter().all(|h| h.safe || !h.lit());
        if let Some(l) = self.lock.as_mut().filter(|l| safe && !l.told && !(l.again && l.faces.is_empty())) {
            l.told = true;
            l.obj.iter().for_each(|o| o.locked());
            println!("minato: locked");
        }
    }

    pub fn lock_loses(&mut self, screen: &Output) {
        self.lock.iter_mut().flat_map(|l| &mut l.faces).filter(|f| f.output == *screen).for_each(|f| {
            f.left = true;
            f.full = false;
            f.target = (0, 0);
            f.size = (0, 0);
        });
    }

    pub fn lock_sizes(&mut self) {
        let Some(l) = &mut self.lock else { return };
        for f in &mut l.faces {
            let Some(h) = self.heads.iter().find(|h| h.output == f.output) else { continue };
            let size = (h.size().w, h.size().h);
            if f.obj.is_alive() && f.target != size {
                // The old surface may redraw, but still makes way for a
                // new one if the client saw the screen go.
                f.target = size;
                f.full = false;
                f.ask(size);
            }
        }
        self.lock_focus_again();
    }

    pub fn lock_commit(&mut self, s: &WlSurface) {
        if compositor::get_role(s) != Some(ROLE) {
            return;
        }
        // `dst` is the size in logical units, after viewport and scale.
        let (buffer, committed) = smithay::backend::renderer::utils::with_renderer_surface_state(s, |st| {
            (st.buffer().is_some(), st.view().map(|v| (v.dst.w, v.dst.h)))
        })
        .unwrap_or_default();
        let mut other = false;
        if let Some((f, asks)) =
            self.lock.as_mut().and_then(|l| Some((l.faces.iter_mut().find(|f| f.surface == *s)?, &mut l.asks)))
        {
            let (some, full) = face_state(buffer, committed, f.size, f.target);
            f.full = full;
            if some {
                asks.silent = 0;
            }
            other = some != f.drawn;
            f.drawn = some;
            f.output.enter(s);
            tell_scale(s, &f.output);
        }
        if other {
            self.lock_focus_again();
        }
    }

    /// The screens stay locked and black until another lock program comes.
    fn lock_died(&mut self) {
        println!("minato: the lock ended without being opened; still locked");
        if let Some(l) = &mut self.lock {
            (l.obj, l.told) = (None, true);
            l.faces.clear();
        }
        self.lock_focus_again();
        self.redraw();
        // Not right here: the dead client is still being cleaned up.
        self.handle.insert_idle(|q| q.start_a_lock());
    }

    /// A screen goes on showing its last frame until the next one is presented. If none can be drawn,
    /// because memory runs out or the card fails, that last frame may be the desktop, so the screen
    /// is switched off. The first frame that works lights it again. This holds as long as the session
    /// is locked, also after the lock program died and for a screen that was lit later. Each screen
    /// gets two seconds: this runs once a second.
    fn darken_what_shows_too_much(&mut self) {
        let locked = self.lock.is_some() && self.awake();
        for h in &mut self.heads {
            h.open = if locked && h.lit() && !h.safe { h.open.saturating_add(1) } else { 0 };
            if h.open < 3 {
                continue;
            }
            if let Back::Drm(d) = &mut h.back {
                eprintln!("minato: screen {} cannot show the lock and is switched off", h.output.name());
                d.dark();
                d.light();
                // Clearing it or asking for a frame proves nothing. This goes on
                // until frame_over confirms that a covered frame was presented.
                h.pace.give_up();
                (h.safe, h.pace.wanted, h.open) = (false, true, 0);
            }
        }
        if locked {
            self.lock_shown();
        }
    }

    fn unlock(&mut self) {
        if let Some(mark) = self.lock.take().and_then(|l| l.mark) {
            mark.clear();
        }
        self.lock_starter.ours.clear();
        self.heads.iter_mut().for_each(|h| (h.safe, h.veiled) = (false, false));
        println!("minato: unlocked");
        self.river.touch();
        self.keyboard_again();
        self.pointer_focus_again();
        self.redraw();
    }
}

impl GlobalDispatch<ExtSessionLockManagerV1, ()> for Minato {
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        new: New<ExtSessionLockManagerV1>,
        _: &(),
        init: &mut DataInit<'_, Self>,
    ) {
        init.init(new, ());
    }
    crate::not_for_the_boxed!(());
}
impl Dispatch<ExtSessionLockManagerV1, ()> for Minato {
    fn request(
        q: &mut Self,
        who: &Client,
        _: &ExtSessionLockManagerV1,
        req: manager::Request,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        let manager::Request::Lock { id } = req else { return };
        let obj = init.init(id, ());
        if q.lock.as_ref().and_then(|l| l.obj.as_ref()).is_some_and(|o| o.is_alive()) {
            obj.finished();
            return;
        }
        // After a lock that died the screens are still hidden.
        let again = q.lock.is_some();
        if again && !q.may_take_over(who) {
            println!("minato: another program tried to take over the lock and was refused: Minato did not start it");
            obj.finished();
            return;
        }
        if !again {
            q.heads.iter_mut().for_each(|h| {
                (h.safe, h.veiled) = (false, false);
                h.pace.nothing_covers();
            });
        }
        // a lock in a window is no reason for the next Minato on a screen to start locked
        let fresh = || if matches!(q.screens, Screens::Window(_)) { None } else { Some(Mark::set()) };
        let mark = q.lock.take().and_then(|l| l.mark).or_else(fresh);
        q.lock = Some(Lock {
            obj: Some(obj),
            mark,
            told: false,
            hiding: again,
            since: Instant::now(),
            again,
            faces: vec![],
            asks: Default::default(),
        });
        q.river.touch();
        q.close_popups();
        q.let_go();
        q.keyboard_again();
        q.pointer_focus_again();
        q.release_input();
        // a program could go on changing the cursor surface it set
        q.cursor = CursorImageStatus::default_named();
        q.lock_shown();
        q.redraw();
        // hides the desktop even if the lock draws nothing
        let _ = q.handle.insert_source(
            calloop::timer::Timer::from_duration(Duration::from_millis(201)),
            |_, _, q: &mut Minato| {
                q.redraw();
                calloop::timer::TimeoutAction::Drop
            },
        );
    }
}

impl Dispatch<ExtSessionLockV1, ()> for Minato {
    fn request(
        q: &mut Self,
        _: &Client,
        obj: &ExtSessionLockV1,
        req: lock::Request,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        let ours = q.lock.as_ref().is_some_and(|l| l.obj.as_ref() == Some(obj));
        match req {
            lock::Request::GetLockSurface { id, surface, output } => {
                let new = init.init(id, surface.clone());
                if compositor::give_role(&surface, ROLE).is_err() {
                    obj.post_error(lock::Error::Role, "the surface has a role already");
                    return;
                }
                if smithay::backend::renderer::utils::with_renderer_surface_state(&surface, |s| s.buffer().is_some())
                    .unwrap_or(false)
                {
                    obj.post_error(lock::Error::AlreadyConstructed, "the surface shows something already");
                    return;
                }
                let Some(output) = Output::from_resource(&output) else { return };
                let Some(l) = q.lock.as_mut().filter(|_| ours) else { return };
                l.faces.retain(|f| f.obj.is_alive() && !(f.left && f.output == output));
                if l.faces.iter().any(|f| f.output == output) {
                    obj.post_error(lock::Error::DuplicateOutput, "this screen has its lock surface");
                    return;
                }
                l.faces.push(Face {
                    obj: new,
                    surface,
                    output,
                    size: (0, 0),
                    target: (0, 0),
                    asked: vec![],
                    drawn: false,
                    full: false,
                    left: false,
                });
                q.lock_sizes();
                q.lock_shown();
            }
            lock::Request::UnlockAndDestroy => {
                if ours && q.lock.as_ref().is_some_and(|l| l.told) {
                    q.unlock();
                } else {
                    obj.post_error(lock::Error::InvalidUnlock, "this lock is not on");
                }
            }
            lock::Request::Destroy => {
                if ours && q.lock.as_ref().is_some_and(|l| l.told) {
                    obj.post_error(lock::Error::InvalidDestroy, "a lock that is on has to be opened");
                } else if ours && q.lock.as_ref().is_some_and(|l| l.again) {
                    q.lock_died();
                } else if ours {
                    q.unlock();
                }
            }
            _ => {}
        }
    }
    fn destroyed(q: &mut Self, _: ClientId, obj: &ExtSessionLockV1, _: &()) {
        if q.lock.as_ref().is_some_and(|l| l.obj.as_ref() == Some(obj)) {
            q.lock_died();
        }
    }
}

impl Dispatch<ExtSessionLockSurfaceV1, WlSurface> for Minato {
    fn request(
        q: &mut Self,
        _: &Client,
        obj: &ExtSessionLockSurfaceV1,
        req: face::Request,
        _: &WlSurface,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        let Some(f) = q.lock.as_mut().and_then(|l| l.faces.iter_mut().find(|f| f.obj == *obj)) else { return };
        if let face::Request::AckConfigure { serial } = req {
            match f.asked.iter().position(|a| a.0 == Serial::from(serial)) {
                Some(n) => {
                    f.size = f.asked[n].1;
                    f.asked.drain(..=n);
                }
                None => obj.post_error(face::Error::InvalidSerial, "no configure had this serial"),
            }
        }
    }
    fn destroyed(q: &mut Self, _: ClientId, obj: &ExtSessionLockSurfaceV1, _: &WlSurface) {
        if let Some(l) = &mut q.lock {
            l.faces.retain(|f| f.obj != *obj);
            q.lock_focus_again();
            q.redraw();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_screen_cannot_uncover_a_pending_lock() {
        let mut lock = Lock {
            obj: None,
            mark: None,
            told: false,
            hiding: false,
            since: Instant::now(),
            again: false,
            faces: vec![],
            asks: Default::default(),
        };
        assert!(!lock.hide(false));
        assert!(lock.hide(true));
        assert!(lock.hide(false));
        assert!(!lock.told);
    }

    #[test]
    fn waking_needs_a_new_presentation() {
        assert!(!presented(true, false));
        assert!(!presented(false, true));
        assert!(presented(true, true));
    }

    #[test]
    fn recovery_requires_a_session_we_started() {
        assert!(!trusted_session(&[], 42));
        assert!(!trusted_session(&[42], -1));
        assert!(!trusted_session(&[42], 43));
        assert!(trusted_session(&[42], 42));
    }

    #[test]
    fn a_partial_face_stays_usable_over_black() {
        let size = (800, 600);
        assert_eq!(face_state(true, Some((200, 100)), size, size), (true, false));
        assert_eq!(face_state(true, Some(size), size, (0, 0)), (true, false));
        assert_eq!(face_state(false, None, size, size), (false, false));
        assert_eq!(face_state(true, Some(size), size, size), (true, true));
    }

    #[test]
    fn a_face_must_cover_the_current_configure() {
        let old = (800, 600);
        let new = (600, 800);
        assert!(!covers(Some(old), old, (0, 0)), "disconnected");
        assert!(!covers(Some(old), (0, 0), old), "back, not yet acknowledged");
        assert!(!covers(Some(old), old, new));
        assert!(!covers(Some(old), new, new));
        assert!(!covers(None, new, new));
        assert!(covers(Some(new), new, new));
    }
}
