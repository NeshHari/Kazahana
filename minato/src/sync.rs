//! When a commit takes effect: once its buffer is drawn (explicit sync), once the commit before
//! it was shown (fifo), or not before a given time (commit timing). None of these makes Minato
//! wait: a blocker holds back that client's commits and nobody else's.

use crate::{ClientState, Minato};
use calloop::{
    RegistrationToken,
    timer::{TimeoutAction, Timer},
};
use smithay::backend::drm::DrmDeviceFd;
use smithay::desktop::utils::OutputPresentationFeedback;
use smithay::utils::{Monotonic, Time, user_data::UserDataMap};
use smithay::wayland::{
    commit_timing::{CommitTimerBarrierStateUserData, CommitTimingManagerState},
    compositor::{Barrier, TraversalAction, add_blocker, add_pre_commit_hook, with_states, with_surface_tree_downward},
    drm_syncobj::{
        DrmSyncobjCachedState, DrmSyncobjGlobalData, DrmSyncobjHandler, DrmSyncobjState, DrmSyncobjSurfaceData,
        DrmSyncobjTimelineData, supports_syncobj_eventfd,
    },
    fifo::{FifoBarrierCachedState, FifoManagerState},
};
use std::{cell::Cell, rc::Rc, time::Duration};
use wayland_protocols::wp::{
    commit_timing::v1::server::{
        wp_commit_timer_v1::WpCommitTimerV1,
        wp_commit_timing_manager_v1::{self as timing, WpCommitTimingManagerV1},
    },
    linux_drm_syncobj::v1::server::{
        wp_linux_drm_syncobj_manager_v1::{self as manager, WpLinuxDrmSyncobjManagerV1},
        wp_linux_drm_syncobj_surface_v1::WpLinuxDrmSyncobjSurfaceV1,
        wp_linux_drm_syncobj_timeline_v1::WpLinuxDrmSyncobjTimelineV1,
    },
};
use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, Resource, Weak, backend::GlobalId, protocol::wl_surface::WlSurface,
};

pub struct Sync {
    syncobj: Option<DrmSyncobjState>,
    old: Option<GlobalId>,
    /// A client uses explicit sync, so buffers are held until the graphics card has read them.
    pub used: bool,
    waits: Vec<Wait>,
    _others: (FifoManagerState, CommitTimingManagerState),
}

/// The event source that wakes Minato for a commit that is held back. A client may name a time
/// years ahead and then exit, so this holds only a weak reference and is removed with the surface.
struct Wait {
    whose: Weak<WlSurface>,
    over: Rc<Cell<bool>>,
    source: RegistrationToken,
}

impl Sync {
    pub fn new(dh: &DisplayHandle) -> Self {
        Sync {
            syncobj: None,
            old: None,
            used: false,
            waits: vec![],
            _others: (FifoManagerState::new::<Minato>(dh), CommitTimingManagerState::new::<Minato>(dh)),
        }
    }

    /// Offers explicit sync if the driver can signal a syncobj through an eventfd.
    pub fn offer(&mut self, dh: &DisplayHandle, card: &DrmDeviceFd) {
        self.withdraw(dh);
        if supports_syncobj_eventfd(card) {
            self.syncobj = Some(DrmSyncobjState::new::<Minato>(dh, card.clone()));
            println!("minato: explicit sync is on (linux-drm-syncobj-v1)");
        }
    }

    /// The card is gone, and its syncobjs with it: disables the global.
    pub fn withdraw(&mut self, dh: &DisplayHandle) {
        if let Some(s) = self.syncobj.take() {
            // A client may be binding the global right now, so it is removed only when the next one is
            // withdrawn.
            let old = self.old.replace(s.into_global());
            old.into_iter().for_each(|g| dh.remove_global::<Minato>(g));
            self.old.iter().for_each(|g| dh.disable_global::<Minato>(g.clone()));
        }
    }
}

/// A blocker of this surface's client was cleared: applies the commits that are due.
fn go_on(q: &mut Minato, s: &WlSurface) {
    if let Some(client) = s.client() {
        let dh = q.dh.clone();
        if let Some(state) = client.get_data::<ClientState>() {
            state.compositor.blocker_cleared(q, &dh);
        }
    }
}

/// Marks a surface that has the hook of that name.
struct CardHook;
struct TimeHook;

/// Whether this surface is marked with `T` only now. A program may make and destroy any number of timers
/// and sync objects for one surface, a new one each time its window changes size. The hook stays with the
/// surface, and one is enough for all of them.
fn first<T: 'static>(of: &UserDataMap, mark: T) -> bool {
    of.insert_if_missing(|| mark)
}

/// Holds this commit back until its acquire point is signalled.
fn wait_for_card(q: &mut Minato, s: &WlSurface) {
    let point = with_states(s, |st| st.cached_state.get::<DrmSyncobjCachedState>().pending().acquire_point.clone());
    let Some(point) = point else { return };
    use smithay::backend::renderer::sync::Fence;
    if point.is_signaled() {
        return;
    }
    match point.generate_blocker() {
        Ok((blocker, source)) => {
            let (whose, over) = (s.downgrade(), Rc::new(Cell::new(false)));
            let (surface, done) = (whose.clone(), over.clone());
            let put = q.handle.insert_source(source, move |_, _, q| {
                done.set(true);
                if let Ok(s) = surface.upgrade() {
                    go_on(q, &s);
                }
                Ok(())
            });
            if let Ok(source) = put {
                q.sync.waits.push(Wait { whose, over, source });
                add_blocker(s, blocker);
            }
        }
        Err(e) => eprintln!("minato: cannot wait until a program's buffer is ready, so it is shown at once: {e}"),
    }
}

/// Holds this commit back until its target time.
fn wait_for_time(q: &mut Minato, s: &WlSurface) {
    let next = with_states(s, |st| {
        st.data_map
            .get::<CommitTimerBarrierStateUserData>()
            .and_then(|b| b.lock().unwrap_or_else(std::sync::PoisonError::into_inner).next_deadline())
    });
    let Some(next) = next else { return };
    let due: Duration = Time::<Monotonic>::from(next).into();
    let near = half_a_beat(q);
    let wait = due.saturating_sub(q.now() + near);
    let (whose, over) = (s.downgrade(), Rc::new(Cell::new(false)));
    let (surface, done) = (whose.clone(), over.clone());
    let put = q.handle.insert_source(Timer::from_duration(wait), move |_, _, q: &mut Minato| {
        done.set(true);
        if let Ok(surface) = surface.upgrade() {
            let until: Time<Monotonic> = (q.now() + half_a_beat(q)).into();
            let some = with_states(&surface, |st| {
                st.data_map
                    .get::<CommitTimerBarrierStateUserData>()
                    .is_some_and(|b| b.lock().unwrap_or_else(std::sync::PoisonError::into_inner).signal_until(until))
            });
            if some {
                go_on(q, &surface);
            }
        }
        TimeoutAction::Drop
    });
    if let Ok(source) = put {
        q.sync.waits.push(Wait { whose, over, source });
    }
}

/// A target time means the vblank nearest to it, so a commit may come half an interval early.
fn half_a_beat(q: &Minato) -> Duration {
    q.heads.iter().map(|h| h.refresh()).min().unwrap_or_default() / 2
}

/// What is due to clients once a frame is shown: presentation feedback, and the fifo barriers
/// that let their next commit through.
pub struct Told {
    pub when: OutputPresentationFeedback,
    turns: Vec<(Barrier, WlSurface)>,
}

impl Drop for Told {
    /// A frame that was never shown clears its barriers too, so that no client waits for ever.
    /// `look_at_waiting` then applies the commits.
    fn drop(&mut self) {
        self.turns.iter().for_each(|(b, _)| b.signal());
    }
}

fn turns_of(root: &WlSurface, list: &mut Vec<(Barrier, WlSurface)>) {
    with_surface_tree_downward(
        root,
        (),
        |_, _, _| TraversalAction::DoChildren(()),
        |s, st, _| {
            list.extend(
                st.cached_state.get::<FifoBarrierCachedState>().current().barrier.take().map(|b| (b, s.clone())),
            );
        },
        |_, _, _| true,
    );
}

impl Told {
    pub fn new(when: OutputPresentationFeedback, seen: &[WlSurface]) -> Self {
        let mut turns = vec![];
        seen.iter().for_each(|s| turns_of(s, &mut turns));
        Told { when, turns }
    }
    pub fn next_may_come(mut self, q: &mut Minato) {
        for (b, s) in std::mem::take(&mut self.turns) {
            b.signal();
            go_on(q, &s);
        }
    }
}

impl Minato {
    /// Once a second: clears all fifo barriers, so that hidden windows go on and no client waits for a
    /// frame that was given up.
    pub fn look_at_waiting(&mut self) {
        let hidden = self.river.wins.iter().filter(|w| !w.visible()).map(|w| w.top.wl_surface().clone());
        let all: Vec<_> =
            (0..self.heads.len()).flat_map(|n| self.surfaces_of(n)).chain(hidden).filter(|s| s.is_alive()).collect();
        let mut turns = vec![];
        all.iter().for_each(|s| turns_of(s, &mut turns));
        turns.iter().for_each(|(b, _)| b.signal());
        all.iter().for_each(|s| go_on(self, s));
        let handle = self.handle.clone();
        self.sync.waits.retain(|w| {
            let gone = !w.whose.is_alive();
            if gone && !w.over.get() {
                handle.remove(w.source);
            }
            !gone && !w.over.get()
        });
    }
}

impl DrmSyncobjHandler for Minato {
    fn drm_syncobj_state(&mut self) -> Option<&mut DrmSyncobjState> {
        self.sync.syncobj.as_mut()
    }
}

wayland_server::delegate_global_dispatch!(Minato: [WpLinuxDrmSyncobjManagerV1: DrmSyncobjGlobalData] => DrmSyncobjState);
wayland_server::delegate_dispatch!(Minato: [WpLinuxDrmSyncobjSurfaceV1: DrmSyncobjSurfaceData] => DrmSyncobjState);
wayland_server::delegate_dispatch!(Minato: [WpLinuxDrmSyncobjTimelineV1: DrmSyncobjTimelineData] => DrmSyncobjState);

/// Smithay's handler, plus a hook that looks at every commit of the surface.
impl Dispatch<WpLinuxDrmSyncobjManagerV1, ()> for Minato {
    fn request(
        q: &mut Self,
        client: &Client,
        m: &WpLinuxDrmSyncobjManagerV1,
        req: manager::Request,
        data: &(),
        dh: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        let surface =
            if let manager::Request::GetSurface { surface, .. } = &req { Some(surface.clone()) } else { None };
        <DrmSyncobjState as Dispatch<_, _, Minato>>::request(q, client, m, req, data, dh, init);
        if let Some(s) = surface {
            q.sync.used = true;
            if with_states(&s, |st| first(&st.data_map, CardHook)) {
                add_pre_commit_hook::<Minato, _>(&s, |q, _, s| wait_for_card(q, s));
            }
        }
    }
}

smithay::delegate_fifo!(Minato);

wayland_server::delegate_global_dispatch!(Minato: [WpCommitTimingManagerV1: bool] => CommitTimingManagerState);
wayland_server::delegate_dispatch!(Minato: [WpCommitTimerV1: Weak<WlSurface>] => CommitTimingManagerState);

impl Dispatch<WpCommitTimingManagerV1, bool> for Minato {
    fn request(
        q: &mut Self,
        client: &Client,
        m: &WpCommitTimingManagerV1,
        req: timing::Request,
        data: &bool,
        dh: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        let surface = if let timing::Request::GetTimer { surface, .. } = &req { Some(surface.clone()) } else { None };
        <CommitTimingManagerState as Dispatch<_, _, Minato>>::request(q, client, m, req, data, dh, init);
        if let Some(s) = surface
            && with_states(&s, |st| first(&st.data_map, TimeHook))
        {
            add_pre_commit_hook::<Minato, _>(&s, |q, _, s| wait_for_time(q, s));
        }
    }
}

#[test]
fn a_surface_gets_each_hook_once() {
    let surface = UserDataMap::new();
    assert!(first(&surface, TimeHook) && first(&surface, CardHook));
    assert!(!first(&surface, TimeHook) && !first(&surface, CardHook));
    assert!(first(&UserDataMap::new(), TimeHook));
}
