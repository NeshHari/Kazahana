//! One frame after the other on each screen: drawn when it is due, sent to the card, and reported as shown. Also
//! what happens when a frame fails or is never reported. When a frame is due is decided in pace.rs, what is in it
//! in scene.rs.

use super::scanout::{PLAINEST, Scanout};
use super::screens::scan;
use super::{Fails, card_gone, error_number, no_device};
use crate::head::{Back, Head};
use crate::pace::{Beat, Plan, Sent, Spent};
use crate::{Minato, Screens};
use calloop::{Interest, Mode as Poll, PostAction, generic::Generic};
use smithay::backend::drm::{VrrSupport, compositor::PrimaryPlaneElement};
use std::time::{Duration, Instant};

/// Recreates the screen's `Scanout`, which sets the mode again. `plain` as in `compositor`.
fn anew(q: &mut Minato, n: usize, plain: bool) {
    let Screens::Drm(c) = &mut q.screens else { return };
    let h = &mut q.heads[n];
    let (Back::Drm(d), Some(plug)) = (std::mem::replace(&mut h.back, Back::None), h.plug) else { return };
    let (crtc, mode, place) = (d.compositor.crtc(), d.compositor.pending_mode(), d.place);
    let trust = d.trust;
    drop(d);
    h.pace.give_up();
    h.pace.latch.beat = Beat::Steady; // the new one has no variable refresh rate yet
    match c.compositor(&h.output, crtc, mode, plug, plain) {
        Ok(compositor) => h.back = Scanout::new(compositor, place, trust),
        Err(e) => {
            eprintln!("minato: screen {} cannot be used: {e}", h.output.name());
            // the next scan takes it for a new screen
            let id = h.id;
            q.unplug(id);
            // and that scan comes at once: a smaller mode may still fit beside the other screens
            q.handle.insert_idle(scan);
        }
    }
}

/// Allows or forbids variable refresh rate (VRR) on screen `n`. False if the screen cannot do
/// it, or only with a modeset, which would make it dark for a moment.
pub fn set_vrr(q: &mut Minato, n: usize, on: bool) -> bool {
    let h = &mut q.heads[n];
    let (Back::Drm(d), Some(plug)) = (&h.back, h.plug) else { return !on };
    let can = matches!(d.compositor.vrr_supported(plug), Ok(VrrSupport::Supported));
    h.pace.vrr = on && can;
    h.pace.wanted = true;
    can || !on
}

/// Before each frame: turns VRR on while a fullscreen window has the screen to itself.
fn wait_or_not(h: &mut Head, d: &mut Scanout, alone: bool) {
    let want = h.pace.vrr && alone;
    if want == d.compositor.vrr_enabled() {
        return;
    }
    match d.compositor.use_vrr(want) {
        Ok(()) => h.pace.latch.beat = if want { Beat::Waits } else { d.own },
        Err(e) => {
            eprintln!("minato: screen {} gets no variable refresh rate: {e}", h.output.name());
            h.pace.vrr = false;
        }
    }
}

/// Frames that were queued when a screen went dark or was set up again are never presented:
/// tells `Pace`.
fn hear_of_it(h: &mut Head) {
    if let Back::Drm(d) = &mut h.back
        && std::mem::take(&mut d.dropped)
    {
        h.pace.give_up();
    }
}

/// The driver reports a page flip as done. Some drivers, such as those of virtual machines,
/// report it at once instead of at the vblank; a timer then stands in for the vblank.
pub(super) fn arrived(q: &mut Minato, n: usize, at: Option<Duration>) {
    let now = q.now();
    let h = &mut q.heads[n];
    hear_of_it(h);
    let (id, refresh) = (h.id, h.refresh());
    let l = &mut h.pace.latch;
    let when = at.unwrap_or(now);
    if let (Back::Drm(d), Screens::Drm(c)) = (&mut h.back, &q.screens) {
        d.came = d.came.saturating_add(1);
        // This can only be asked once the screen is lit. A driver without a vblank time has no
        // vblanks.
        if d.came == 2 && l.beat != Beat::Waits {
            l.beat = if c.last_beat(d).is_some() { Beat::Steady } else { Beat::AtOnce };
            d.own = l.beat;
        }
    }
    let due = l.seen.map(|s| s + refresh);
    match due {
        Some(due) if l.beat == Beat::AtOnce && when < due => q.at(id, due, move |q, n| shown(q, n, due, None)),
        _ => shown(q, n, when, at),
    }
}

fn shown(q: &mut Minato, n: usize, at: Duration, told: Option<Duration>) {
    let (now, refresh) = (q.now(), q.heads[n].refresh());
    let h = &mut q.heads[n];
    let Back::Drm(d) = &mut h.back else { return };
    let Some(s) = h.pace.on_way.pop_front() else {
        // a flip we had given up on, done after all
        let _ = d.compositor.frame_submitted();
        return;
    };
    // the statistics count from when we heard of it, which is after the vblank if a timer was late
    h.pace.arrived(&s, at, at.max(now), refresh);
    // this also commits the frame that was queued behind it
    let next = d.compositor.frame_submitted();
    if let Some(s) = h.pace.on_way.front_mut() {
        s.since = now;
    }
    q.frame_over(n, s.veiled, s.told, told);
    // last, because it may remove the screen
    if let Err(e) = next {
        failed(q, n, &e, "was not taken");
    }
}

/// Gives up a frame whose page flip is not reported within a second, and draws a whole new one.
/// Not sooner, because a slow card may still be drawing it.
fn watch(q: &mut Minato, n: usize) {
    const LONG: Duration = Duration::from_secs(1);
    let now = q.now();
    let h = &mut q.heads[n];
    let Back::Drm(d) = &mut h.back else { return };
    let Some(since) = h.pace.on_way.front().map(|s| s.since).filter(|_| d.watched != Some(h.pace.round)) else {
        return;
    };
    d.watched = Some(h.pace.round);
    let id = h.id;
    q.at(id, since.max(now) + LONG, |q, n| {
        let (now, active) = (q.now(), q.awake());
        let h = &mut q.heads[n];
        let Back::Drm(d) = &mut h.back else { return };
        d.watched = None;
        if active && h.pace.on_way.front().is_some_and(|s| now.saturating_sub(s.since) >= LONG) {
            eprintln!("minato: screen {} never reported that a frame was shown", h.output.name());
            d.light();
            hear_of_it(h);
            h.pace.wanted = true;
        } else {
            watch(q, n);
        }
    });
}

/// A frame could not be drawn or committed: draws it again, whole, and may raise the `Trust` level.
fn failed(q: &mut Minato, n: usize, e: &(dyn std::error::Error + 'static), what: &str) {
    eprintln!("minato: this frame {what}: {e}");
    if no_device(e) {
        // when idle, since the caller still holds a screen
        q.handle.insert_idle(card_gone);
        return;
    }
    let rash = matches!(&q.screens, Screens::Drm(c) if c.rash);
    let h = &mut q.heads[n];
    let refresh = h.refresh();
    let Back::Drm(d) = &mut h.back else { return };
    let id = h.id;
    let number = error_number(e);
    // EBUSY passes by itself, and permissions come back with the console.
    let passing = matches!(number, Some(libc::EBUSY | libc::EACCES | libc::EPERM)) && d.trust.fails < 20;
    let trusted = d.trust.level < PLAINEST;
    let wait = if passing {
        d.trust.fails += 1;
        refresh * d.trust.fails.min(10)
    } else {
        d.trust.failed(refresh)
    };
    let plain = trusted && d.trust.level == PLAINEST;
    // NVIDIA's driver never drops a flip that got lost: it returns EBUSY until a blocking commit
    // comes, and Minato's only blocking commits are modesets.
    let stuck = rash && number == Some(libc::EBUSY) && d.trust.fails % 10 == 5;
    // otherwise the failed frame would count as shown in the damage tracking
    d.light();
    hear_of_it(h);
    if plain || stuck {
        anew(q, n, plain);
    }
    if number == Some(libc::ENOMEM) {
        // Frees the buffers of every screen that are not on display.
        for h in &mut q.heads {
            if let Back::Drm(d) = &mut h.back {
                d.compositor.reset_buffers();
            }
        }
    }
    if q.heads.get(n).is_some_and(|h| h.id == id) {
        q.try_again(n, wait);
    }
}

pub fn draw_if_due(q: &mut Minato) {
    if !q.awake() || q.gpu.is_none() {
        return;
    }
    for n in 0..q.heads.len() {
        let now = q.now();
        let Some(h) = q.heads.get_mut(n).filter(|h| h.pace.wanted && matches!(h.back, Back::Drm(_))) else { continue };
        hear_of_it(h);
        let refresh = h.refresh();
        let l = &mut h.pace.latch;
        // After a pause the vblank time counted on from the last frame is no longer exact: ask.
        if l.beat == Beat::Steady
            && h.pace.on_way.is_empty()
            && l.seen.is_none_or(|s| now > s + refresh * 4)
            && let (Back::Drm(d), Screens::Drm(c)) = (&h.back, &q.screens)
        {
            l.seen = c.last_beat(d).filter(|t| *t <= now && now < *t + refresh * 2).or(l.seen);
        }
        if let Some(plan) = q.due(n) {
            draw(q, n, plan);
        }
    }
}

fn draw(q: &mut Minato, n: usize, plan: Plan) {
    let Plan { begin, aim, sure } = plan;
    let begun = q.now();
    let (refresh, id) = (q.heads[n].refresh(), q.heads[n].id);
    let most = match &q.screens {
        Screens::Drm(c) => c.parts.as_ref().map(|p| (p.device.cursor_size(), c.rash, c.finish, c.node)),
        _ => None,
    };
    let Some((most, rash, finish, node)) = most else { return };
    let Some(mut gpu) = q.gpu.take() else { return };
    let Back::Drm(mut d) = std::mem::replace(&mut q.heads[n].back, Back::None) else { return q.gpu = Some(gpu) };
    q.heads[n].pace.wanted = false;
    let alone = q.river.wins.iter().any(|w| w.full_on == Some(id) && w.visible() && w.motion.arrived());
    wait_or_not(&mut q.heads[n], &mut d, alone);
    // Animations are drawn as they should be at the vblank that shows the frame.
    let was = q.moving;
    q.advance(n, aim, refresh);
    let busy = was || q.moving;
    let began = Instant::now();
    let items = q.compose(n, &mut gpu.renderer, &gpu.shaders);
    node.into_iter().for_each(|node| crate::planes::are_of(&mut gpu.renderer, &items, node));
    let mut pictures = std::mem::take(&mut q.pointer_pictures);
    let shown = pictures.sort(&mut gpu.renderer, &items, most);
    let (mut done, mut frees) = (None, false);
    let fault = q.faults.drawing();
    let result = match fault {
        Err(e) => Err(e),
        Ok(()) => match d.compositor.render_frame(&mut gpu.renderer, &shown, [0.0, 0.0, 0.0, 1.0], d.trust.flags()) {
            Err(e) => Err(e.into()),
            Ok(f) => {
                let pace = &mut q.heads[n].pace;
                pace.shows(&f.states);
                pace.shows_too(items.iter().flat_map(|i| i.surfaces()));
                if !f.is_empty {
                    frees = d.direct.frees(matches!(f.primary_element, PrimaryPlaneElement::Element(_)), begun);
                    let p = &mut pace.planes;
                    p.overlays += f.overlay_elements.len() as u32;
                    p.pointer += f.cursor_element.is_some() as u32;
                    match &f.primary_element {
                        PrimaryPlaneElement::Element(_) => p.direct += 1,
                        PrimaryPlaneElement::Swapchain(s) => {
                            if d.drawn != Some(s.damage.current_commit()) {
                                let whole = d.compositor.current_mode().size();
                                pace.drawn +=
                                    s.damage.damage_since(d.drawn).map_or(whole.0 as u64 * whole.1 as u64, |l| {
                                        l.iter().map(|r| r.size.w as u64 * r.size.h as u64).sum()
                                    });
                                d.drawn = Some(s.damage.current_commit());
                                done = s.sync.export();
                            }
                            if finish || gpu.soft || rash && f.needs_sync() {
                                // No implicit sync, and the fence cannot be passed on, so
                                // Minato waits. All other drivers wait by themselves. A recorder
                                // that reads the screen from the card knows of no fence at all.
                                // Mesa's drawing with the processor goes on in other threads, and
                                // without this the screen showed half of it.
                                let _ = s.sync.wait();
                            }
                        }
                    }
                }
                Ok(f.is_empty)
            }
        },
    };
    drop(shown);
    if frees {
        d.compositor.reset_buffers();
    }
    q.pointer_pictures = pictures;
    let lost = std::mem::take(&mut q.faults.gpu) || gpu.lost();
    let result = match result {
        _ if lost => Err(("the graphics were lost".into(), "")),
        Ok(false) => q
            .faults
            .sending()
            .map_err(Fails::from)
            .and_then(|()| Ok(d.compositor.queue_frame(())?))
            .map(|()| false)
            .map_err(|e| (e, "was not taken")),
        Ok(true) => Ok(true),
        Err(e) => Err((e, "failed")),
    };
    let h = &mut q.heads[n];
    let (veiled, answers) = (h.veiled, h.pace.answers.take());
    if result.is_ok() {
        d.trust.worked();
    }
    h.back = Back::Drm(d);
    if !lost {
        q.answer_shots(n, &mut gpu.renderer, &items);
    }
    q.gpu = Some(gpu);
    match result {
        Ok(true) => {
            let told = q.ask_when_seen(n);
            q.nothing_new(n, aim, veiled, told, answers);
        }
        Ok(false) => {
            let told = q.ask_when_seen(n);
            let now = q.now();
            let h = &mut q.heads[n];
            let drawing = began.elapsed();
            h.pace.worked(drawing);
            let spent = Spent { kept: begun.saturating_sub(begin), taking_in: h.scene.taking_in, drawing, card: None };
            h.pace.latch.took(busy, now.saturating_sub(begin), refresh);
            h.changes += 1;
            h.pace.on_way.push_back(Sent { aim, sure, busy, answers, veiled, told, since: now, begun, spent });
            watch(q, n);
            let sent = now;
            // The card may still be drawing, which counts towards the cost of the frame.
            if let Some(fence) = done {
                // With explicit sync a client reuses its buffer once it is released, so the
                // buffers are held until the card has read them. NVIDIA's driver has no other sync.
                let read = if q.sync.used || rash { items } else { vec![] };
                let _ = q.handle.insert_source(Generic::new(fence, Interest::READ, Poll::Level), move |_, _, q| {
                    let _ = &read;
                    let now = q.now();
                    if let Some(h) = q.head_mut(id) {
                        h.pace.latch.took_in_all(busy, now.saturating_sub(begin), refresh);
                        h.pace.card_took(begun, now.saturating_sub(sent));
                    }
                    Ok(PostAction::Remove)
                });
            }
        }
        Err(_) if lost => {
            eprintln!("minato: this frame failed: the graphics were lost");
            q.try_again(n, refresh);
            q.renew_gpu();
        }
        Err((e, what)) => failed(q, n, &*e, what),
    }
}
