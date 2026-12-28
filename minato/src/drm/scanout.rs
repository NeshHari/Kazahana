//! What presents frames on one screen: Smithay's compositor for its CRTC, and how much is asked of the driver
//! (`Trust`), which becomes less when frames fail.

use super::{Card, Fails, GONE, Parts};
use crate::head::Back;
use crate::pace::Beat;
use smithay::backend::{
    allocator::{
        Fourcc, Modifier,
        format::FormatSet,
        gbm::{GbmAllocator, GbmBufferFlags},
    },
    drm::{
        DrmDeviceFd,
        compositor::{DrmCompositor, FrameFlags},
        exporter::gbm::GbmFramebufferExporter,
    },
    renderer::utils::CommitCounter,
};
use smithay::reexports::drm::{
    Device as _, VblankWaitFlags, VblankWaitTarget,
    control::{Device, Mode as DrmMode, connector, crtc},
};
use std::time::{Duration, Instant};

type Compositor = DrmCompositor<GbmAllocator<DrmDeviceFd>, GbmFramebufferExporter<DrmDeviceFd>, (), DrmDeviceFd>;

/// The CRTC of one screen and what presents frames on it.
pub struct Scanout {
    pub(super) compositor: Compositor,
    /// The index of its CRTC, which is how the vblank ioctl names it.
    pub(super) place: u32,
    /// The queued frames were given up, and `Pace` was not told yet: `hear_of_it` does that.
    pub(super) dropped: bool,
    pub(super) trust: Trust,
    /// The commit of the last drawn frame, to count the pixels redrawn since.
    pub(super) drawn: Option<CommitCounter>,
    /// Frames presented so far. After the second the driver is asked for its vblank time.
    pub(super) came: u32,
    /// The timing of its vblanks while VRR is off.
    pub(super) own: Beat,
    /// The `Pace::round` in which the timer was set that checks for a lost page flip. A timer of
    /// an earlier round is ignored.
    pub(super) watched: Option<u32>,
    pub(super) direct: Direct,
}

/// For how long the screen has shown a program's own buffers. Minato's own, each as large as the
/// screen, are of no use then.
#[derive(Default)]
pub(super) struct Direct {
    since: Option<Duration>,
    freed: bool,
}

impl Direct {
    /// This frame was a program's buffer, or not. True once, when that has gone on for a while.
    pub(super) fn frees(&mut self, direct: bool, now: Duration) -> bool {
        if !direct {
            *self = Direct::default();
            return false;
        }
        let long = now.saturating_sub(*self.since.get_or_insert(now)) >= Duration::from_secs(5);
        long && !std::mem::replace(&mut self.freed, long)
    }
}

/// How much is asked of the driver. Failures raise the level: 0 all planes, 1 only the cursor
/// plane, 2 no planes, 3 (`PLAINEST`) no planes known to Smithay and linear buffers. Levels 1
/// and 2 end after a while.
#[derive(Default, Clone, Copy)]
pub(super) struct Trust {
    pub(super) level: u32,
    pub(super) fails: u32,
    /// When level 0 is tried again. `lasts` is the wait until then; it doubles from 10 s to 600 s.
    until: Option<Instant>,
    lasts: Duration,
}

pub(super) const PLAINEST: u32 = 3;

impl Trust {
    pub(super) fn flags(&self) -> FrameFlags {
        match self.level {
            // Smithay makes a test commit before every such frame, so this is safe to ask for
            0 => FrameFlags::DEFAULT | FrameFlags::ALLOW_PRIMARY_PLANE_SCANOUT_ANY,
            1 => FrameFlags::ALLOW_CURSOR_PLANE_SCANOUT,
            _ => FrameFlags::empty(),
        }
    }
    /// Counts a failure. Returns how long to wait before the next try.
    pub(super) fn failed(&mut self, refresh: Duration) -> Duration {
        self.fails += 1;
        if self.fails.is_multiple_of(2) && self.level < PLAINEST {
            self.level += 1;
            self.lasts = (self.lasts * 2).clamp(Duration::from_secs(10), Duration::from_secs(600));
            self.until = Some(Instant::now() + self.lasts);
            println!("minato: the card is asked for less now, step {}", self.level);
        }
        if self.fails > 10 { Duration::from_millis(500) } else { refresh }
    }
    pub(super) fn worked(&mut self) {
        self.fails = 0;
        // PLAINEST stays until the screen gets a new `Scanout`
        if self.level < PLAINEST && self.until.is_some_and(|u| u < Instant::now()) {
            (self.level, self.until) = (0, None);
        }
    }
}

impl Scanout {
    pub(super) fn new(compositor: Compositor, place: u32, trust: Trust) -> Back {
        Back::Drm(Box::new(Scanout {
            compositor,
            place,
            dropped: false,
            trust,
            drawn: None,
            came: 0,
            own: Beat::Steady,
            watched: None,
            direct: Direct::default(),
        }))
    }
    pub fn dark(&mut self) {
        self.dropped = true;
        self.compositor.clear().unwrap_or_else(|e| eprintln!("minato: the screen did not go dark: {e}"));
        // `light` begins with new ones.
        self.compositor.reset_buffers();
    }
    /// Forgets the state of the screen, so that the next frame is drawn and committed whole.
    pub fn light(&mut self) {
        self.dropped = true;
        self.again();
    }
    /// The same when no frame is queued, so `Pace` has nothing to give up.
    pub fn again(&mut self) {
        // A frame that Smithay still counts as pending would hold up all later ones.
        while self.compositor.frame_submitted().is_ok_and(|f| f.is_some()) {}
        self.compositor.reset_state().unwrap_or_else(|e| eprintln!("minato: the screen did not come back: {e}"));
        self.compositor.reset_buffers();
    }
}

impl Card {
    /// What the driver says about this screen's CRTC.
    pub fn crtc_of(&self, d: &Scanout) -> Option<crtc::Info> {
        self.parts.as_ref()?.device.get_crtc(d.compositor.crtc()).ok()
    }
    pub fn set_table(&self, d: &Scanout, table: &[u16]) -> std::io::Result<()> {
        let Some(p) = self.parts.as_ref().filter(|_| self.active) else {
            // `wake` sets it again when the console is ours
            return Ok(());
        };
        let one = table.len() / 3;
        p.device.set_gamma(d.compositor.crtc(), &table[..one], &table[one..2 * one], &table[2 * one..])
    }

    /// Smithay's compositor for one CRTC. `plain`: linear buffers, which every card can show, and
    /// only the primary plane.
    pub(super) fn compositor(
        &mut self,
        output: &smithay::output::Output,
        crtc: crtc::Handle,
        mode: DrmMode,
        plug: connector::Handle,
        plain: bool,
    ) -> Result<Compositor, Fails> {
        let Parts { device, gbm } = self.parts.as_mut().ok_or(GONE)?;
        let surface = device.create_surface(crtc, mode, &[plug])?;
        let formats: FormatSet = self
            .formats
            .iter()
            .filter(|f| !plain || matches!(f.modifier, Modifier::Invalid | Modifier::Linear))
            .copied()
            .collect();
        let mut planes = surface.planes().clone();
        if plain {
            // A plane that does not work makes every commit fail, even those that do not use it.
            planes.cursor.clear();
            planes.overlay.clear();
        }
        // MINATO_DEEP=1: 10 bits per channel where the card can do it. Off by default, because a card
        // may accept it although the cable is too slow.
        let deep = std::env::var_os("MINATO_DEEP").is_some_and(|v| v == "1") && !plain;
        let colours = [Fourcc::Xrgb2101010, Fourcc::Xbgr2101010, Fourcc::Xrgb8888, Fourcc::Argb8888, Fourcc::Abgr8888];
        let colours = colours.into_iter().skip(if deep { 0 } else { 2 });
        let way = DrmCompositor::new(
            output,
            surface,
            Some(planes),
            GbmAllocator::new(gbm.clone(), GbmBufferFlags::RENDERING | GbmBufferFlags::SCANOUT),
            GbmFramebufferExporter::new(gbm.clone(), self.node),
            colours,
            formats,
            device.cursor_size(),
            Some(gbm.clone()),
        )?;
        if deep {
            println!("minato: screen {} is drawn in {}", output.name(), way.format());
        }
        Ok(way)
    }

    /// The time of the screen's last vblank.
    pub(super) fn last_beat(&self, d: &Scanout) -> Option<Duration> {
        self.parts
            .as_ref()?
            .device
            .wait_vblank(VblankWaitTarget::Relative(0), VblankWaitFlags::empty(), d.place, 0)
            .ok()?
            .time()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn buffers_nobody_shows_are_freed_once() {
        let mut d = super::Direct::default();
        let mut freed = |direct: bool, from: u64, to: u64| {
            (from..to).filter(|t| d.frees(direct, std::time::Duration::from_millis(t * 100))).collect::<Vec<_>>()
        };
        assert_eq!(freed(true, 0, 200), [50]);
        assert_eq!(freed(false, 200, 300), []);
        assert_eq!(freed(true, 300, 340), []);
        assert_eq!(freed(false, 340, 341), []);
        assert_eq!(freed(true, 341, 500), [391]);
    }
}
