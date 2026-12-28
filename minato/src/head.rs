//! Outputs: their layout, hotplug, and the protocols through which wlr-randr, kanshi and wlopm
//! arrange them and switch them off.

pub use self::{manager::ZwlrOutputManagerV1, power::ZwlrOutputPowerV1, power_manager::ZwlrOutputPowerManagerV1};
use crate::{
    Minato, Pace, Screens,
    river::Node,
    scene::{Scene, View},
};
use smithay::desktop::layer_map_for_output;
use smithay::output::{Mode, Output, PhysicalProperties, Scale, Subpixel};
use smithay::reexports::drm::control::{Mode as DrmMode, connector};
use smithay::utils::{Logical, Physical, Point, Rectangle, Size, Transform};
use smithay::wayland::{compositor::send_surface_state, fractional_scale::with_fractional_scale};
use std::time::Duration;
use wayland_protocols_wlr::{
    output_management::v1::server::{
        zwlr_output_configuration_head_v1::{self as set_head, ZwlrOutputConfigurationHeadV1},
        zwlr_output_configuration_v1::{self as config, ZwlrOutputConfigurationV1},
        zwlr_output_head_v1::{self as told_head, AdaptiveSyncState, ZwlrOutputHeadV1},
        zwlr_output_manager_v1 as manager,
        zwlr_output_mode_v1::{self as told_mode, ZwlrOutputModeV1},
    },
    output_power_management::v1::server::{
        zwlr_output_power_manager_v1 as power_manager, zwlr_output_power_v1 as power,
    },
};
use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource, WEnum, backend::GlobalId,
    protocol::wl_surface::WlSurface,
};

/// The backend of a screen.
pub enum Back {
    None,
    Headless(crate::headless::Picture),
    Drm(Box<crate::drm::Scanout>),
}

/// The lid of a laptop, and the screen that is switched off under it, with its place.
#[derive(Default)]
pub struct Lid {
    shut: bool,
    off: Option<(u32, Point<i32, Logical>)>,
}

/// Whether every lid in this folder says that it is open, and there is one.
fn open_by(lids: &std::path::Path) -> bool {
    let says = |lid: std::fs::DirEntry| std::fs::read_to_string(lid.path().join("state")).unwrap_or_default();
    let all: Vec<String> = std::fs::read_dir(lids).into_iter().flatten().flatten().map(says).collect();
    !all.is_empty() && all.iter().all(|s| s.trim_end().ends_with("open"))
}
/// How the screens that were unplugged last stood, by name and make. A monitor on DisplayPort is unplugged each time
/// it is switched off.
#[derive(Default)]
pub struct Were(Vec<([String; 3], Stands)>);

#[test]
fn a_lid_is_open_only_where_the_kernel_says_so() {
    let d = std::env::temp_dir().join(format!("minato-lid-{}", std::process::id()));
    assert!(!open_by(&d));
    std::fs::create_dir_all(d.join("LID0")).unwrap();
    assert!(!open_by(&d));
    for (said, open) in [("state:      open\n", true), ("state:      closed\n", false), ("", false)] {
        std::fs::write(d.join("LID0/state"), said).unwrap();
        assert_eq!(open_by(&d), open, "{said}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

/// Mode, rotation, scale and place of a screen.
pub type Stands = (Option<Mode>, Transform, f64, Point<i32, Logical>);

pub struct Head {
    pub id: u32,
    pub output: Output,
    pub global: Option<GlobalId>,
    pub back: Back,
    /// False for a stand-in: the last screen stays in the layout after it was unplugged, so that
    /// no window has to move.
    pub there: bool,
    pub scene: Scene,
    pub pace: Pace,
    /// Switched off to save power (wlr-output-power-management).
    pub dark: bool,
    /// The frame on the screen shows only the lock, or nothing.
    pub safe: bool,
    /// How many checks of lock.rs in a row found it not `safe` although the session is locked.
    pub open: u8,
    /// Like `safe`, but for the frame drawn last, which may not be on the screen yet.
    pub veiled: bool,
    /// The gamma table, if a program such as gammastep has set one.
    pub gamma: Option<crate::gamma::Table>,
    /// Counts the frames that had damage.
    pub changes: u64,
    pub count: u64,
    pub plug: Option<connector::Handle>,
    pub drm_modes: Vec<DrmMode>,
    pub river: crate::river::HeadRiver,
}

impl Head {
    pub fn new(id: u32, name: &str, made: (String, String), millimetres: (i32, i32), mode: Mode, scale: f64) -> Self {
        let about =
            PhysicalProperties { size: millimetres.into(), subpixel: Subpixel::Unknown, make: made.0, model: made.1 };
        let output = Output::new(name.into(), about);
        output.change_current_state(Some(mode), Some(Transform::Normal), Some(Scale::Fractional(scale)), None);
        output.set_preferred(mode);
        Head {
            id,
            output,
            global: None,
            back: Back::None,
            there: true,
            scene: Default::default(),
            pace: Default::default(),
            dark: false,
            safe: false,
            open: 0,
            gamma: None,
            veiled: false,
            changes: 0,
            count: 0,
            plug: None,
            drm_modes: vec![],
            river: Default::default(),
        }
    }
    pub fn scale(&self) -> f64 {
        self.output.current_scale().fractional_scale()
    }
    /// Its size in pixels as the user sees it: width and height swapped if it is rotated.
    pub fn pixels(&self) -> Size<i32, Physical> {
        self.output.current_transform().transform_size(self.output.current_mode().unwrap().size)
    }
    pub fn size(&self) -> Size<i32, Logical> {
        self.pixels().to_f64().to_logical(self.scale()).to_i32_ceil()
    }
    pub fn area(&self) -> Rectangle<i32, Logical> {
        Rectangle::new(self.output.current_location(), self.size())
    }
    pub fn view(&self) -> View {
        let at = self.output.current_location();
        View { x: at.x as f64, y: at.y as f64, scale: self.scale() }
    }
    fn known(&self) -> [String; 3] {
        let p = self.output.physical_properties();
        [self.output.name(), p.make, p.model]
    }
    fn stands(&self) -> Stands {
        let o = &self.output;
        (o.current_mode(), o.current_transform(), self.scale(), o.current_location())
    }
    pub fn refresh(&self) -> Duration {
        Duration::from_secs_f64(1000.0 / self.output.current_mode().map_or(60_000, |m| m.refresh.max(1)) as f64)
    }
    /// The area that layer surfaces with an exclusive zone leave free.
    pub fn free_area(&self) -> Rectangle<i32, Logical> {
        let mut zone = layer_map_for_output(&self.output).non_exclusive_zone();
        zone.loc += self.output.current_location();
        zone
    }
    /// Whether it shows anything.
    pub fn lit(&self) -> bool {
        !self.dark && self.there
    }
}

impl Minato {
    pub fn head(&self, id: u32) -> Option<&Head> {
        self.heads.iter().find(|h| h.id == id)
    }
    pub fn head_mut(&mut self, id: u32) -> Option<&mut Head> {
        self.heads.iter_mut().find(|h| h.id == id)
    }
    pub fn head_of_output(&self, o: &Output) -> Option<usize> {
        self.heads.iter().position(|h| h.output == *o)
    }
    pub fn next_head_id(&mut self) -> u32 {
        self.last_head += 1;
        self.last_head
    }
    /// The screen that contains this point, or the nearest one.
    pub fn head_at(&self, at: Point<f64, Logical>) -> usize {
        let far = |h: &Head| {
            let a = h.area().to_f64();
            let x = (a.loc.x - at.x).max(at.x - (a.loc.x + a.size.w)).max(0.0);
            let y = (a.loc.y - at.y).max(at.y - (a.loc.y + a.size.h)).max(0.0);
            x * x + y * y
        };
        if let Some(n) = self.heads.iter().position(|h| h.area().to_f64().contains(at)) {
            return n;
        }
        (0..self.heads.len()).min_by(|a, b| far(&self.heads[*a]).total_cmp(&far(&self.heads[*b]))).unwrap_or(0)
    }
    /// The screen that has most of `a`.
    pub fn head_of(&self, a: Rectangle<i32, Logical>) -> usize {
        let on = |h: &Head| h.area().intersection(a).map_or(0, |i| i.size.w as i64 * i.size.h as i64);
        let best = (0..self.heads.len()).max_by_key(|n| (on(&self.heads[*n]), std::cmp::Reverse(*n)));
        best.filter(|n| on(&self.heads[*n]) > 0).unwrap_or_else(|| {
            self.head_at((a.loc.x as f64 + a.size.w as f64 / 2.0, a.loc.y as f64 + a.size.h as f64 / 2.0).into())
        })
    }
    pub fn head_of_layer(&self, s: &WlSurface) -> Option<usize> {
        self.heads.iter().position(|h| layer_map_for_output(&h.output).layers().any(|l| l.wl_surface() == s))
    }

    /// Adds a screen to the layout: where it was if it was unplugged, otherwise to the right of the others.
    pub fn add_head(&mut self, mut h: Head) {
        let right = self.heads.iter().filter(|h| h.there).map(|h| h.area().loc.x + h.area().size.w).max().unwrap_or(0);
        h.output.change_current_state(None, None, None, Some((right, 0).into()));
        self.as_it_was(&h);
        h.global = Some(h.output.create_global::<Minato>(&self.dh));
        println!(
            "minato: screen {} at {}x{}, {} Hz",
            h.output.name(),
            h.pixels().w,
            h.pixels().h,
            h.output.current_mode().unwrap().refresh as f64 / 1000.0
        );
        self.heads.push(h);
        // The stand-in for a missing screen is not needed any more.
        if let Some(n) = self.heads.iter().position(|h| !h.there).filter(|_| self.heads.len() > 1) {
            self.take_out(n);
        }
        self.heads_changed();
    }

    /// A screen that was here before stands as it did then, unless its place is taken or away from all others:
    /// a gap would stop the pointer.
    fn as_it_was(&mut self, h: &Head) {
        let known = h.known();
        let Some(n) = self.were.0.iter().position(|(k, _)| *k == known) else { return };
        let (_, (_, turned, scale, at)) = self.were.0.remove(n);
        let new = h.stands();
        h.output.change_current_state(None, Some(turned), Some(Scale::Fractional(scale)), Some(at));
        let others = || self.heads.iter().filter(|o| o.there).map(Head::area);
        let (own, mut near) = (h.area(), h.area());
        near.loc -= (1, 1).into();
        near.size += (2, 2).into();
        if others().any(|o| o.overlaps(own)) || others().count() > 0 && !others().any(|o| o.overlaps(near)) {
            h.output.change_current_state(None, None, None, Some(new.3));
        }
    }

    /// Removes a screen from the layout. Its layer surfaces are closed; the window manager moves
    /// the windows.
    pub fn take_out(&mut self, n: usize) -> Head {
        let mut h = self.heads.remove(n);
        let bars: Vec<_> = layer_map_for_output(&h.output).layers().cloned().collect();
        for l in bars {
            l.layer_surface().send_close();
            layer_map_for_output(&h.output).unmap_layer(&l);
        }
        let river = std::mem::take(&mut h.river);
        if let Some(o) = river.obj {
            o.removed();
        }
        if let Some(g) = h.global.take() {
            // A client may be binding the global right now, so it is removed 5 seconds later.
            self.dh.disable_global::<Minato>(g.clone());
            let _ = self.handle.insert_source(
                calloop::timer::Timer::from_duration(Duration::from_secs(5)),
                move |_, _, q: &mut Minato| {
                    q.dh.remove_global::<Minato>(g.clone());
                    calloop::timer::TimeoutAction::Drop
                },
            );
        }
        // The timers and page flips of its queued frames will not find the screen any more: if it came
        // back, it would wait for them for ever. Nor is it known then whether what it shows is safe.
        h.pace.give_up();
        h.safe = false;
        h.scene = Default::default();
        h.gamma = None;
        self.gamma_over(h.id);
        println!("minato: screen {} is gone", h.output.name());
        self.lock_loses(&h.output);
        h
    }

    /// Call after any change of the layout.
    pub fn heads_changed(&mut self) {
        // No two may overlap: the later one moves to the right of all before it.
        for n in 1..self.heads.len() {
            let a = self.heads[n].area();
            if self.heads[..n].iter().any(|h| h.area().overlaps(a)) {
                let right = self.heads[..n].iter().map(|h| h.area().loc.x + h.area().size.w).max().unwrap();
                self.heads[n].output.change_current_state(None, None, None, Some((right, a.loc.y).into()));
            }
        }
        for h in &self.heads {
            layer_map_for_output(&h.output).arrange();
        }
        self.lock_sizes();
        self.river.touch();
        self.tell_managers();
        self.drop_shots();
        self.surfaces_on_heads();
        if !self.heads.is_empty() {
            self.pointer_focus_again();
        }
        if self.lock.is_some() {
            self.keyboard_again();
        }
        self.redraw();
    }

    /// Tells every window which outputs it is on, and its preferred scale.
    pub fn surfaces_on_heads(&mut self) {
        for w in self.river.wins.iter().filter(|w| w.mapped) {
            let (s, a) = (w.top.wl_surface(), w.goal());
            let home = self.head_of(a);
            for (n, h) in self.heads.iter().enumerate() {
                if n == home || h.area().overlaps(a) {
                    h.output.enter(s);
                } else {
                    h.output.leave(s);
                }
            }
            if let Some(h) = self.heads.get(home) {
                tell_scale(s, &h.output);
            }
        }
        for h in &self.heads {
            layer_map_for_output(&h.output).layers().for_each(|l| tell_scale(l.wl_surface(), &h.output));
        }
    }

    // ---- wlr-output-management

    fn tell_managers(&mut self) {
        let mut m = std::mem::take(&mut self.managers);
        m.serial += 1;
        m.list.retain(|m| m.obj.is_alive());
        for one in &mut m.list {
            self.tell_manager(one, m.serial);
        }
        self.managers = m;
    }

    fn tell_manager(&self, m: &mut Manager, serial: u32) {
        let Some(client) = m.obj.client() else { return };
        let all: Vec<(&Head, bool)> =
            self.heads.iter().map(|h| (h, true)).chain(self.spare.iter().map(|h| (h, false))).collect();
        m.heads.retain(|(id, obj, modes)| {
            let stays = all.iter().any(|(h, _)| h.id == *id);
            if !stays {
                modes.iter().for_each(|m| m.finished());
                obj.finished();
            }
            stays
        });
        for (h, on) in all {
            let fresh = !m.heads.iter().any(|(id, ..)| *id == h.id);
            if fresh {
                let Ok(obj) = client.create_resource::<ZwlrOutputHeadV1, u32, Minato>(&self.dh, m.obj.version(), h.id)
                else {
                    return;
                };
                m.obj.head(&obj);
                let about = h.output.physical_properties();
                obj.name(h.output.name());
                obj.description(h.output.description());
                if about.size.w > 0 {
                    obj.physical_size(about.size.w, about.size.h);
                }
                if obj.version() >= 2 {
                    obj.make(about.make);
                    obj.model(about.model);
                }
                m.heads.push((h.id, obj, vec![]));
            }
            let (_, obj, modes) = m.heads.iter_mut().find(|(id, ..)| *id == h.id).unwrap();
            // the window backend drops its old mode when it is resized
            let there = h.output.modes();
            modes.retain(|m| {
                let stays = m.data::<Mode>().is_some_and(|m| there.contains(m));
                (!stays).then(|| m.finished());
                stays
            });
            for mode in there {
                if modes.iter().any(|m| m.data::<Mode>() == Some(&mode)) {
                    continue;
                }
                let Ok(o) =
                    client.create_resource::<ZwlrOutputModeV1, Mode, Minato>(&self.dh, obj.version().min(3), mode)
                else {
                    return;
                };
                obj.mode(&o);
                o.size(mode.size.w, mode.size.h);
                o.refresh(mode.refresh);
                if h.output.preferred_mode() == Some(mode) {
                    o.preferred();
                }
                modes.push(o);
            }
            obj.enabled(on as i32);
            if on {
                if let Some(o) = modes.iter().find(|m| m.data::<Mode>() == h.output.current_mode().as_ref()) {
                    obj.current_mode(o);
                }
                let at = h.output.current_location();
                obj.position(at.x, at.y);
                obj.transform(h.output.current_transform().into());
                obj.scale(h.scale());
                if obj.version() >= 4 {
                    obj.adaptive_sync(if h.pace.vrr {
                        AdaptiveSyncState::Enabled
                    } else {
                        AdaptiveSyncState::Disabled
                    });
                }
            }
        }
        m.obj.done(serial);
    }

    /// Applies a configuration, all of it or nothing: also if a screen or mode is unknown, or if no
    /// screen would stay on.
    fn rearrange(&mut self, plan: &[(u32, Option<Wish>)], only_test: bool) -> bool {
        let known = |id: &u32| self.heads.iter().chain(&self.spare).any(|h| h.id == *id);
        let stays = self.heads.iter().any(|h| !plan.iter().any(|(id, w)| *id == h.id && w.is_none()))
            || plan.iter().any(|(_, w)| w.is_some());
        if !plan.iter().all(|(id, _)| known(id)) || !stays {
            return false;
        }
        let fits = |h: &Head, w: &Wish| {
            w.mode.is_none_or(|m| match self.screens {
                Screens::Headless => true,
                // the host decides how large the window is
                Screens::Window(_) => h.output.current_mode().is_some_and(|now| now.size == m.0),
                Screens::Drm(_) => crate::drm::find_mode(&h.drm_modes, m).is_some(),
            })
        };
        let fine = plan
            .iter()
            .filter_map(|(id, w)| Some((id, w.as_ref()?)))
            .all(|(id, w)| self.heads.iter().chain(&self.spare).any(|h| h.id == *id && fits(h, w)));
        if !fine || only_test {
            return fine;
        }
        let before: Vec<_> = self.heads.iter().map(|h| (h.id, h.stands())).collect();
        // Screens are switched on before others are switched off, so that there is always one.
        let mut worked = true;
        for (id, wish) in plan {
            let Some(w) = wish else { continue };
            let off = self.spare.iter().position(|h| h.id == *id);
            let on = self.heads.iter().position(|h| h.id == *id);
            let mut h = match (off, on) {
                (Some(n), _) => self.spare.remove(n),
                (_, Some(n)) => self.heads.remove(n),
                _ => continue,
            };
            let was = (h.output.current_mode(), h.output.current_transform(), h.output.current_scale());
            let before = h.area();
            let mode = w.mode.map(|(size, refresh)| {
                let old =
                    h.output.modes().into_iter().find(|m| m.size == size && (refresh == 0 || m.refresh == refresh));
                old.unwrap_or(Mode { size, refresh: if refresh > 0 { refresh } else { 60_000 } })
            });
            h.output.change_current_state(mode, w.transform, w.scale.map(Scale::Fractional), None);
            let fine = self.fit(&mut h);
            worked &= fine;
            if !fine {
                h.output.change_current_state(was.0, Some(was.1), Some(was.2), None);
            }
            if let (Screens::Window(o), true) =
                (&mut self.screens, fine && w.scale.is_some_and(|s| s != was.2.fractional_scale()))
            {
                o.has_own_scale();
            }
            match on {
                Some(n) => {
                    h.output.change_current_state(None, None, None, w.at);
                    self.heads.insert(n, h);
                    if w.at.is_none() {
                        let placed =
                            |id: u32| plan.iter().any(|(o, w)| *o == id && w.as_ref().is_some_and(|w| w.at.is_some()));
                        self.close_ranks(n, before, placed);
                    }
                }
                None if fine => {
                    let id = h.id;
                    self.add_head(h);
                    if let Some(h) = self.head_mut(id) {
                        h.output.change_current_state(None, None, None, w.at);
                    }
                }
                None => self.spare.push(h),
            }
        }
        if !worked {
            self.as_before(&before);
            self.heads_changed();
            return false;
        }
        for (id, _) in plan.iter().filter(|(_, w)| w.is_none()) {
            if let Some(n) = self.heads.iter().position(|h| h.id == *id) {
                self.switch_off(n);
            }
        }
        for (id, vrr) in plan.iter().filter_map(|(id, w)| Some((*id, w.as_ref()?.vrr?))) {
            let n = self.heads.iter().position(|h| h.id == id);
            worked &= n.is_some_and(|n| crate::drm::set_vrr(self, n, vrr));
        }
        self.heads_changed();
        worked
    }

    /// One screen of a configuration could not be set, so the others go back too: the places of all of them were
    /// meant for the new sizes, and there would be gaps between them, which stop the pointer.
    fn as_before(&mut self, before: &[(u32, Stands)]) {
        for n in (0..self.heads.len()).rev() {
            if self.heads.len() > 1 && !before.iter().any(|(id, _)| *id == self.heads[n].id) {
                self.switch_off(n);
            }
        }
        for (id, was) in before {
            let Some(n) = self.heads.iter().position(|h| h.id == *id && h.stands() != *was) else { continue };
            let mut h = self.heads.remove(n);
            let (mode, transform, scale, at) = *was;
            h.output.change_current_state(mode, Some(transform), Some(Scale::Fractional(scale)), Some(at));
            self.fit(&mut h);
            self.heads.insert(n, h);
        }
    }

    /// Takes a screen out of the layout, until it is switched on again.
    fn switch_off(&mut self, n: usize) {
        let mut h = self.take_out(n);
        if let Back::Drm(d) = &mut h.back {
            d.dark();
        }
        h.back = Back::None;
        self.spare.push(h);
    }

    /// This screen has become smaller or larger: those beside it and below it move along. A gap between two would
    /// stop the pointer. Those that somebody has `placed` stay there.
    fn close_ranks(&mut self, n: usize, before: Rectangle<i32, Logical>, placed: impl Fn(u32) -> bool) {
        let (corner, now) = (before.loc + before.size, self.heads[n].size());
        // One Size less another would never be below nothing.
        let (wider, higher) = (now.w - before.size.w, now.h - before.size.h);
        for (_, h) in self.heads.iter().enumerate().filter(|(o, h)| *o != n && !placed(h.id)) {
            let at = h.area().loc;
            let x = at.x + if at.x >= corner.x { wider } else { 0 };
            let y = at.y + if at.y >= corner.y { higher } else { 0 };
            h.output.change_current_state(None, None, None, Some((x, y).into()));
        }
    }

    /// Sets the backend of the screen to its current mode.
    pub fn fit(&mut self, h: &mut Head) -> bool {
        let done = match self.screens {
            Screens::Headless | Screens::Window(_) => crate::headless::fit(self, h),
            Screens::Drm(_) => crate::drm::fit(self, h),
        };
        if let Err(e) = &done {
            eprintln!("minato: screen {}: {e}", h.output.name());
        }
        done.is_ok()
    }

    /// A screen was unplugged. If it was the last one, it stays in the layout as a stand-in.
    pub fn unplug(&mut self, id: u32) {
        self.spare.retain(|h| h.id != id);
        let Some(n) = self.heads.iter().position(|h| h.id == id) else { return self.tell_managers() };
        let h = &self.heads[n];
        let known = h.known();
        self.were.0.retain(|(k, _)| *k != known);
        self.were.0.push((known, h.stands()));
        self.heads[n].back = Back::None;
        self.heads[n].plug = None;
        self.heads[n].there = false;
        self.heads[n].scene.dark();
        println!("minato: screen {} was unplugged", self.heads[n].output.name());
        // A screen that was switched off is better than none.
        while !self.heads.iter().any(|h| h.there) && !self.spare.is_empty() {
            let mut h = self.spare.remove(0);
            if self.fit(&mut h) {
                self.add_head(h);
            }
        }
        if let Some(n) = self.heads.iter().position(|h| h.id == id).filter(|_| self.heads.len() > 1) {
            self.take_out(n);
        }
        self.heads_changed();
        self.lock_shown();
    }

    /// The lid was shut or opened.
    pub fn lid_moves(&mut self, shut: bool) {
        self.lid.shut = shut;
        self.lid_settles();
        if self.lid_waits() {
            crate::drm::scan_again(self);
        }
    }
    /// Back from another text console: libinput tells of a lid that is shut now, but not of one that was opened
    /// meanwhile. So the kernel is asked, where it knows (ACPI). In doubt all stays as it was.
    pub fn lid_opened_meanwhile(&mut self) {
        if self.lid.shut && open_by(std::path::Path::new("/proc/acpi/button/lid")) {
            self.lid_moves(false);
        }
    }
    /// The lid is open and its screen still off: the card has refused it.
    pub fn lid_waits(&self) -> bool {
        !self.lid.shut && self.lid.off.is_some()
    }

    /// Under a shut lid nobody sees the laptop's own screen: with another one connected it leaves the layout, and its
    /// windows go there. Alone it stays, as the machine goes to sleep then (logind). Call after screens came or went.
    pub fn lid_settles(&mut self) {
        // It may be back already: the other screen was unplugged, or a program switched it on.
        self.lid.off = self.lid.off.filter(|(id, _)| self.spare.iter().any(|h| h.id == *id));
        if !self.lid.shut {
            // Right after sleep the card may refuse it. Then each scan tries again, or the screen would stay dark.
            if let Some((id, at)) = self.lid.off
                && self.rearrange(&[(id, Some(Wish { at: Some(at), ..Default::default() }))], false)
            {
                self.lid.off = None;
            }
            return;
        }
        let Some(own) = self.heads.iter().find(|h| h.there && self.built_in(h)) else { return };
        let (id, at) = (own.id, own.area().loc);
        if self.heads.iter().any(|h| h.there && h.id != id) && self.rearrange(&[(id, None)], false) {
            self.lid.off = Some((id, at));
        }
    }

    /// A laptop's own screen. Without real screens, for the checks, it is the first one.
    pub fn built_in(&self, h: &Head) -> bool {
        let name = h.output.name();
        ["eDP", "LVDS", "DSI"].iter().any(|p| name.starts_with(p))
            || matches!(self.screens, Screens::Headless) && name == "HEADLESS-1"
    }

    /// Switches a screen off or on (wlopm). It stays in the layout.
    pub fn set_dark(&mut self, id: u32, dark: bool) {
        let Some(n) = self.heads.iter().position(|h| h.id == id) else { return };
        if self.heads[n].dark == dark {
            return;
        }
        self.heads[n].dark = dark;
        if dark {
            self.heads[n].scene.dark();
            if let Back::Drm(d) = &mut self.heads[n].back {
                d.dark();
            }
        } else {
            self.heads[n].safe = false;
            if let Back::Drm(d) = &mut self.heads[n].back {
                d.light();
            }
            self.heads[n].pace.wanted = true;
        }
        self.powers.retain(|p| p.is_alive());
        self.powers
            .iter()
            .filter(|p| p.data::<Option<u32>>() == Some(&Some(id)))
            .for_each(|p| p.mode(if dark { power::Mode::Off } else { power::Mode::On }));
        self.drop_shots();
        self.lock_shown();
        if self.lock.is_some() {
            self.keyboard_again();
        }
    }

    /// Prints the state of the screens for the tests.
    pub fn say_screens(&self) {
        for (h, on) in self.heads.iter().map(|h| (h, true)).chain(self.spare.iter().map(|h| (h, false))) {
            let (a, p) = (h.area(), h.pixels());
            println!(
                "screen {} {}x{} at {},{} scale {} on {on} dark {} there {}",
                h.output.name(),
                p.w,
                p.h,
                a.loc.x,
                a.loc.y,
                h.scale(),
                h.dark,
                !matches!(h.back, Back::None)
            );
        }
        let on = |n: &Node| {
            if let Node::Win(id) = n { self.river.win(*id).filter(|w| w.visible() && !w.look.hidden) } else { None }
        };
        for w in self.river.order.iter().filter_map(on) {
            println!("window {} is on {}", w.id, self.heads[self.head_of(w.goal())].output.name());
        }
    }
}

pub fn tell_scale(s: &WlSurface, o: &Output) {
    let scale = o.current_scale();
    smithay::desktop::utils::with_surfaces_surface_tree(s, |s, st| {
        send_surface_state(s, st, scale.integer_scale(), o.current_transform());
        with_fractional_scale(st, |f| f.set_preferred_scale(scale.fractional_scale()));
    });
}

#[derive(Default)]
pub struct Managers {
    serial: u32,
    list: Vec<Manager>,
}

struct Manager {
    obj: ZwlrOutputManagerV1,
    heads: Vec<(u32, ZwlrOutputHeadV1, Vec<ZwlrOutputModeV1>)>,
}

/// The requested changes for one screen. `None` leaves a value as it is.
#[derive(Default, Clone, Debug)]
pub struct Wish {
    /// The refresh rate is in mHz; 0 means any.
    mode: Option<(Size<i32, Physical>, i32)>,
    at: Option<Point<i32, Logical>>,
    transform: Option<Transform>,
    scale: Option<f64>,
    vrr: Option<bool>,
}

pub struct Plan {
    serial: u32,
    wishes: std::sync::Mutex<(bool, Vec<(u32, Option<Wish>)>)>,
}

impl GlobalDispatch<ZwlrOutputManagerV1, ()> for Minato {
    fn bind(
        q: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        new: New<ZwlrOutputManagerV1>,
        _: &(),
        init: &mut DataInit<'_, Self>,
    ) {
        let mut m = Manager { obj: init.init(new, ()), heads: vec![] };
        q.tell_manager(&mut m, q.managers.serial);
        q.managers.list.push(m);
    }
    crate::not_for_the_boxed!(());
}
impl Dispatch<ZwlrOutputManagerV1, ()> for Minato {
    fn request(
        q: &mut Self,
        _: &Client,
        m: &ZwlrOutputManagerV1,
        req: manager::Request,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        match req {
            manager::Request::CreateConfiguration { id, serial } => {
                init.init(id, Plan { serial, wishes: Default::default() });
            }
            manager::Request::Stop => {
                m.finished();
                q.managers.list.retain(|one| one.obj != *m);
            }
            _ => {}
        }
    }
    fn destroyed(q: &mut Self, _: wayland_server::backend::ClientId, m: &ZwlrOutputManagerV1, _: &()) {
        q.managers.list.retain(|one| one.obj != *m);
    }
}
impl Dispatch<ZwlrOutputHeadV1, u32> for Minato {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &ZwlrOutputHeadV1,
        _: told_head::Request,
        _: &u32,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
    }
}
impl Dispatch<ZwlrOutputModeV1, Mode> for Minato {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &ZwlrOutputModeV1,
        _: told_mode::Request,
        _: &Mode,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
    }
}
impl Dispatch<ZwlrOutputConfigurationV1, Plan> for Minato {
    fn request(
        q: &mut Self,
        _: &Client,
        c: &ZwlrOutputConfigurationV1,
        req: config::Request,
        plan: &Plan,
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        let mut wishes = plan.wishes.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let twice = |list: &[(u32, Option<Wish>)], head: &ZwlrOutputHeadV1| {
            list.iter().any(|(id, _)| head.data::<u32>() == Some(id))
        };
        match req {
            config::Request::EnableHead { id, head } => {
                let n = head.data::<u32>().copied().unwrap_or(0); // no screen has the id 0
                init.init(id, (c.clone(), n));
                if twice(&wishes.1, &head) {
                    c.post_error(config::Error::AlreadyConfiguredHead, "this screen is in the configuration already");
                    return;
                }
                wishes.1.push((n, Some(Wish::default())));
            }
            config::Request::DisableHead { head } => {
                if twice(&wishes.1, &head) {
                    c.post_error(config::Error::AlreadyConfiguredHead, "this screen is in the configuration already");
                    return;
                }
                wishes.1.push((head.data::<u32>().copied().unwrap_or(0), None));
            }
            config::Request::Apply | config::Request::Test => {
                if std::mem::replace(&mut wishes.0, true) {
                    c.post_error(config::Error::AlreadyUsed, "this configuration was used already");
                } else if plan.serial != q.managers.serial {
                    c.cancelled();
                } else if q.rearrange(&wishes.1, matches!(req, config::Request::Test)) {
                    c.succeeded();
                } else {
                    c.failed();
                }
            }
            _ => {}
        }
    }
}
impl Dispatch<ZwlrOutputConfigurationHeadV1, (ZwlrOutputConfigurationV1, u32)> for Minato {
    fn request(
        _: &mut Self,
        _: &Client,
        obj: &ZwlrOutputConfigurationHeadV1,
        req: set_head::Request,
        (c, id): &(ZwlrOutputConfigurationV1, u32),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        let Some(plan) = c.data::<Plan>() else { return };
        let mut wishes = plan.wishes.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(w) = wishes.1.iter_mut().find(|(i, _)| i == id).and_then(|(_, w)| w.as_mut()) else { return };
        match req {
            set_head::Request::SetMode { mode } => w.mode = mode.data::<Mode>().map(|m| (m.size, m.refresh)),
            set_head::Request::SetCustomMode { width, height, refresh } => {
                if width <= 0 || height <= 0 || width > 16384 || height > 16384 || refresh < 0 {
                    obj.post_error(
                        set_head::Error::InvalidCustomMode,
                        "the size must be from 1 to 16384 and the refresh rate not negative",
                    );
                    return;
                }
                w.mode = Some(((width, height).into(), refresh));
            }
            set_head::Request::SetPosition { x, y } => {
                w.at = Some((x.clamp(-1 << 20, 1 << 20), y.clamp(-1 << 20, 1 << 20)).into())
            }
            set_head::Request::SetTransform { transform: WEnum::Value(t) } => w.transform = Some(t.into()),
            set_head::Request::SetTransform { .. } => {
                obj.post_error(set_head::Error::InvalidTransform, "unknown transform")
            }
            set_head::Request::SetAdaptiveSync { state: WEnum::Value(s) } => {
                w.vrr = Some(s == AdaptiveSyncState::Enabled)
            }
            set_head::Request::SetScale { scale } => {
                if !(0.1..=16.0).contains(&scale) {
                    obj.post_error(set_head::Error::InvalidScale, "the scale must be from 0.1 to 16");
                    return;
                }
                // wp_fractional_scale has steps of 1/120
                w.scale = Some((scale * 120.0).round() / 120.0);
            }
            _ => {}
        }
    }
}

impl GlobalDispatch<ZwlrOutputPowerManagerV1, ()> for Minato {
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        new: New<ZwlrOutputPowerManagerV1>,
        _: &(),
        init: &mut DataInit<'_, Self>,
    ) {
        init.init(new, ());
    }
    crate::not_for_the_boxed!(());
}
impl Dispatch<ZwlrOutputPowerManagerV1, ()> for Minato {
    fn request(
        q: &mut Self,
        _: &Client,
        _: &ZwlrOutputPowerManagerV1,
        req: power_manager::Request,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        if let power_manager::Request::GetOutputPower { id, output } = req {
            let head = Output::from_resource(&output).and_then(|o| q.head_of_output(&o)).map(|n| &q.heads[n]);
            let obj = init.init(id, head.map(|h| h.id));
            match head {
                Some(h) => obj.mode(if h.dark { power::Mode::Off } else { power::Mode::On }),
                None => return obj.failed(),
            }
            q.powers.push(obj);
        }
    }
}
impl Dispatch<ZwlrOutputPowerV1, Option<u32>> for Minato {
    fn request(
        q: &mut Self,
        _: &Client,
        _: &ZwlrOutputPowerV1,
        req: power::Request,
        id: &Option<u32>,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        if let (power::Request::SetMode { mode: WEnum::Value(m) }, Some(id)) = (req, id) {
            q.set_dark(*id, m == power::Mode::Off);
        }
    }
    fn destroyed(q: &mut Self, _: wayland_server::backend::ClientId, obj: &ZwlrOutputPowerV1, _: &Option<u32>) {
        q.powers.retain(|p| p != obj);
    }
}
