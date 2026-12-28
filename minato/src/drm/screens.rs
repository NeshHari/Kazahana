//! The screens on the card: which are connected, what they are called, which modes they have, and the CRTC that
//! drives each. A scan compares all that with what is known, and mends a link that has gone bad.

use super::scanout::{PLAINEST, Scanout, Trust};
use super::{Fails, GONE, Parts};
use crate::head::{Back, Head};
use crate::pace::Beat;
use crate::{Minato, Screens};
use smithay::backend::drm::DrmDevice;
use smithay::output::Mode;
use smithay::reexports::drm::control::{
    AtomicCommitFlags, Device, Mode as DrmMode, ModeTypeFlags, atomic::AtomicModeReq, connector, crtc,
};
use smithay::utils::{Physical, Size};

fn same_size(m: &DrmMode, size: Size<i32, Physical>) -> bool {
    (m.size().0 as i32, m.size().1 as i32) == (size.w, size.h)
}

/// The mode with this size and refresh rate in mHz; 0 means the highest rate.
pub fn find_mode(modes: &[DrmMode], (size, refresh): (Size<i32, Physical>, i32)) -> Option<DrmMode> {
    let fits = modes.iter().filter(|m| same_size(m, size)).copied();
    match refresh {
        0 => fits.max_by_key(|m| Mode::from(*m).refresh),
        r => {
            fits.min_by_key(|m| (Mode::from(*m).refresh - r).abs()).filter(|m| (Mode::from(*m).refresh - r).abs() < 600)
        }
    }
}

fn first_mode(modes: &[DrmMode], asked: Option<Size<i32, Physical>>) -> Option<DrmMode> {
    asked
        .and_then(|s| find_mode(modes, (s, 0)))
        .or(modes.iter().find(|m| m.mode_type().contains(ModeTypeFlags::PREFERRED)).copied())
        .or(modes.first().copied())
}

/// What the lit screens take of the card.
pub(super) type InUse = Vec<(crtc::Handle, DrmMode)>;
pub(super) fn in_use(heads: &[Head]) -> InUse {
    let of = |h: &Head| {
        if let Back::Drm(d) = &h.back { Some((d.compositor.crtc(), d.compositor.pending_mode())) } else { None }
    };
    heads.iter().filter_map(of).collect()
}

/// Compares the connected screens with the known ones, and adds, removes or updates them.
pub(super) fn scan(q: &mut Minato) {
    let Screens::Drm(c) = &mut q.screens else { return };
    let Some(Parts { device, .. }) = c.parts.as_ref().filter(|_| c.active) else { return };
    let asked = c.asked;
    let all = match device.resource_handles() {
        Ok(all) => all,
        Err(e) => {
            c.rescan.after(true, false, vec![]);
            return eprintln!("minato: the screens cannot be listed: {e}");
        }
    };
    // A connector that cannot be read does not mean that its screen is gone.
    let mut unread = Vec::new();
    let found: Vec<_> = all
        .connectors()
        .iter()
        .filter_map(|h| match device.get_connector(*h, true) {
            Ok(i) => Some(i),
            Err(_) => {
                unread.push(*h);
                None
            }
        })
        .map(|i| {
            let names =
                if i.state() == connector::State::Connected { maker(device, i.handle()) } else { Default::default() };
            (i, names)
        })
        .collect();
    let known: Vec<(u32, connector::Handle)> =
        q.heads.iter().chain(&q.spare).filter_map(|h| Some((h.id, h.plug?))).collect();
    let is_on = |p: &connector::Handle| {
        found.iter().any(|(i, _)| i.handle() == *p && i.state() == connector::State::Connected && !i.modes().is_empty())
    };

    // Removals first: another screen may be waiting for the CRTC.
    let mut refused = false;
    known.iter().filter(|(_, p)| !unread.contains(p) && !is_on(p)).for_each(|(id, _)| q.unplug(*id));
    for (i, names) in found.iter().filter(|(i, _)| is_on(&i.handle())) {
        let modes = i.modes().to_vec();
        let old = known.iter().find(|(_, p)| *p == i.handle());
        // A different monitor on the same connector is a new screen.
        let swapped = old.is_some_and(|(id, _)| {
            q.heads.iter().chain(&q.spare).find(|h| h.id == *id).is_some_and(|h| {
                let p = h.output.physical_properties();
                (&p.make, &p.model) != (&names.0, &names.1)
            })
        });
        if let (Some((id, _)), false) = (old, swapped) {
            refused |= !modes_changed(q, *id, modes, asked.0);
            continue;
        }
        if let Some((id, _)) = old {
            q.unplug(*id);
        }
        let Some(mode) = first_mode(&modes, asked.0) else { continue };
        let id = q.next_head_id();
        let size = i.size().map_or((0, 0), |(w, h)| (w as i32, h as i32));
        let mut h = Head::new(
            id,
            &format!("{}-{}", i.interface().as_str(), i.interface_id()),
            names.clone(),
            size,
            mode.into(),
            asked.1,
        );
        modes.iter().for_each(|m| h.output.add_mode((*m).into()));
        h.output.set_preferred(first_mode(&modes, None).unwrap().into());
        (h.plug, h.drm_modes) = (Some(i.handle()), modes);
        if q.fit(&mut h) {
            q.add_head(h);
        } else {
            refused = true;
        }
    }
    q.lid_settles();
    refused |= q.lid_waits();
    if let Screens::Drm(c) = &mut q.screens {
        c.rescan.after(!unread.is_empty(), refused, in_use(&q.heads));
    }
    let atomic = matches!(&q.screens, Screens::Drm(c) if c.parts.as_ref().is_some_and(|p| p.device.is_atomic()));
    let mended: Vec<connector::Handle> = match &q.screens {
        Screens::Drm(c) => c
            .parts
            .iter()
            .flat_map(|p| known.iter().filter(|(_, c)| is_on(c) && mend_link(&p.device, *c)))
            .map(|(_, c)| *c)
            .collect(),
        Screens::Headless | Screens::Window(_) => return,
    };
    for h in q.heads.iter_mut().filter(|h| h.plug.is_some_and(|p| mended.contains(&p))) {
        if let (Back::Drm(d), false) = (&mut h.back, h.dark) {
            if !atomic {
                // the legacy API cannot set link-status: the kernel does, when SetCrtc lights the screen
                d.dark();
            }
            d.light();
        }
        h.pace.wanted = true;
    }
}

/// A DisplayPort link can go bad while it is in use, through its cable or a dock. The kernel
/// then sets the connector's `link-status` to bad and leaves the screen dark until userspace
/// sets it to good with a modeset. Returns whether the link was bad.
fn mend_link(device: &DrmDevice, plug: connector::Handle) -> bool {
    const GOOD: u64 = 0;
    let bad = || {
        let props = device.get_properties(plug).ok()?;
        let (names, values) = props.as_props_and_values();
        let n =
            names.iter().position(|p| device.get_property(*p).is_ok_and(|i| i.name().to_str() == Ok("link-status")))?;
        (values[n] != GOOD).then_some(names[n])
    };
    let Some(prop) = bad() else { return false };
    if !device.is_atomic() {
        println!("minato: the link to a screen had gone bad: the screen is turned off and on again");
        return true;
    }
    let mut ask = AtomicModeReq::new();
    ask.add_raw_property(plug.into(), prop, GOOD);
    match device.atomic_commit(AtomicCommitFlags::ALLOW_MODESET, ask) {
        Ok(()) => println!("minato: the link to a screen had gone bad and is set up again"),
        Err(e) => eprintln!("minato: the link to a screen is bad and stays bad: {e}"),
    }
    true
}

/// A connected screen can get other modes, as when a virtual machine's window is resized.
fn modes_changed(q: &mut Minato, id: u32, modes: Vec<DrmMode>, asked: Option<Size<i32, Physical>>) -> bool {
    let Some(h) = q.heads.iter_mut().chain(&mut q.spare).find(|h| h.id == id).filter(|h| h.drm_modes != modes) else {
        return true;
    };
    let now = h.output.current_mode().unwrap();
    let stays = modes.iter().any(|m| Mode::from(*m) == now);
    let Some(mode) = first_mode(&modes, asked) else { return false };
    // Publish a replacement only after the driver accepts it. On refusal,
    // keep the old list too, so a rescan with the same new list retries.
    if !stays
        && let Back::Drm(d) = &mut h.back
        && let Err(e) = change_mode(d, mode)
    {
        eprintln!("minato: screen {} cannot change mode yet: {e}", h.output.name());
        return false;
    }
    for m in h.output.modes() {
        if !modes.iter().any(|n| Mode::from(*n) == m) {
            h.output.delete_mode(m);
        }
    }
    modes.iter().for_each(|m| h.output.add_mode((*m).into()));
    h.output.set_preferred(first_mode(&modes, None).unwrap().into());
    h.drm_modes = modes;
    if !stays {
        h.output.change_current_state(Some(mode.into()), None, None, None);
        if q.heads.iter().any(|h| h.id == id) {
            q.heads_changed();
        }
    }
    true
}

fn change_mode(d: &mut Scanout, mode: DrmMode) -> Result<(), Fails> {
    if d.compositor.pending_mode() != mode {
        d.compositor.use_mode(mode)?;
        d.compositor.reset_buffers();
    }
    Ok(())
}

/// The maker and model of the screen, from its EDID.
fn maker(device: &DrmDevice, plug: connector::Handle) -> (String, String) {
    let unknown = || ("Unknown".to_string(), "Unknown".to_string());
    let read = || {
        let props = device.get_properties(plug).ok()?;
        let (names, values) = props.as_props_and_values();
        let n = names.iter().position(|p| device.get_property(*p).is_ok_and(|i| i.name().to_str() == Ok("EDID")))?;
        device.get_property_blob(values[n]).ok()
    };
    read().and_then(|e| edid_names(&e)).unwrap_or_else(unknown)
}

fn edid_names(e: &[u8]) -> Option<(String, String)> {
    if e.len() < 128 || e[..8] != [0, 255, 255, 255, 255, 255, 255, 0] {
        return None;
    }
    let id = u16::from_be_bytes([e[8], e[9]]);
    let make = [10, 5, 0].iter().map(|s| (b'@' + ((id >> s) & 31) as u8) as char).collect();
    let text = |tag: u8| {
        e[54..126].chunks_exact(18).find(|d| d[..3] == [0, 0, 0] && d[3] == tag).map(|d| {
            d[5..].iter().take_while(|b| **b != b'\n').map(|b| *b as char).collect::<String>().trim().to_string()
        })
    };
    Some((make, text(0xfc).unwrap_or_else(|| format!("0x{:04X}", u16::from_le_bytes([e[10], e[11]])))))
}

/// The first CRTC that can drive this connector and is not taken.
fn free_way(
    device: &DrmDevice,
    plug: connector::Handle,
    taken: &[crtc::Handle],
) -> Result<Option<crtc::Handle>, Fails> {
    let (all, about) = (device.resource_handles()?, device.get_connector(plug, false)?);
    let mut can = about
        .encoders()
        .iter()
        .filter_map(|e| device.get_encoder(*e).ok())
        .flat_map(|e| all.filter_crtcs(e.possible_crtcs()));
    Ok(can.find(|c| !taken.contains(c)))
}

/// Whether only one screen is connected, and already lit by the CRTC that `fit` will choose.
pub(super) fn lit_as_wanted(device: &DrmDevice) -> bool {
    let look = || -> Result<bool, Fails> {
        let all = device.resource_handles()?;
        let ways: Vec<crtc::Handle> =
            all.crtcs().iter().copied().filter(|c| device.get_crtc(*c).is_ok_and(|i| i.mode().is_some())).collect();
        let plugs: Vec<connector::Handle> = all
            .connectors()
            .iter()
            .copied()
            .filter(|c| device.get_connector(*c, false).is_ok_and(|i| i.state() == connector::State::Connected))
            .collect();
        let ([way], [plug]) = (&ways[..], &plugs[..]) else { return Ok(false) };
        let now = device
            .get_connector(*plug, false)?
            .current_encoder()
            .and_then(|e| device.get_encoder(e).ok())
            .and_then(|e| e.crtc());
        Ok(now == Some(*way) && free_way(device, *plug, &[])? == Some(*way))
    };
    look().unwrap_or(false)
}

/// Sets the screen's mode, and gives it a CRTC if it has none yet.
pub fn fit(q: &mut Minato, h: &mut Head) -> Result<(), Fails> {
    let taken: Vec<crtc::Handle> = q
        .heads
        .iter()
        .filter_map(|h| if let Back::Drm(d) = &h.back { Some(d.compositor.crtc()) } else { None })
        .collect();
    let Screens::Drm(c) = &mut q.screens else { return Ok(()) };
    let now = h.output.current_mode().unwrap();
    let mode = find_mode(&h.drm_modes, (now.size, now.refresh)).ok_or("the screen has no such mode")?;
    if let Back::Drm(d) = &mut h.back {
        return change_mode(d, mode);
    }
    let plug = h.plug.ok_or("the screen is not connected")?;
    let device = &c.parts.as_ref().ok_or(GONE)?.device;
    let crtc = free_way(device, plug, &taken)?.ok_or("the graphics card cannot drive one more screen")?;
    let place = device.resource_handles()?.crtcs().iter().position(|c| *c == crtc).unwrap_or(0) as u32;
    let mut trust = Trust::default();
    let compositor = match c.compositor(&h.output, crtc, mode, plug, false) {
        Ok(d) => d,
        Err(e) => {
            println!("minato: screen {}: {e}; trying again with plain buffers", h.output.name());
            match c.compositor(&h.output, crtc, mode, plug, true) {
                Ok(d) => {
                    trust.level = PLAINEST;
                    d
                }
                // The cable may be too slow for this mode, or the card, given its other screens.
                Err(e) => {
                    let mut less: Vec<DrmMode> =
                        h.drm_modes.iter().copied().filter(|m| m.clock() < mode.clock()).collect();
                    // 4K at 50 and at 60 Hz have the same pixel clock
                    less.sort_by_key(|m| std::cmp::Reverse((m.clock(), m.vrefresh())));
                    less.dedup_by_key(|m| m.clock());
                    let (m, d) = less
                        .into_iter()
                        .find_map(|m| Some((m, c.compositor(&h.output, crtc, m, plug, false).ok()?)))
                        .ok_or(e)?;
                    println!(
                        "minato: screen {} cannot have its own mode; it gets {}x{} at {} Hz",
                        h.output.name(),
                        m.size().0,
                        m.size().1,
                        m.vrefresh()
                    );
                    h.output.change_current_state(Some(m.into()), None, None, None);
                    d
                }
            }
        }
    };
    h.pace.give_up();
    h.pace.latch.beat = Beat::Steady; // like its own: it has no variable refresh rate yet
    h.back = Scanout::new(compositor, place, trust);
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_screen_says_its_name() {
        let mut e = vec![0u8; 128];
        e[1..7].fill(255);
        // D, E and L are 4, 5 and 12
        e[8..10].copy_from_slice(&((4u16 << 10) | (5 << 5) | 12).to_be_bytes());
        e[54 + 18 + 3] = 0xfc;
        e[54 + 18 + 5..54 + 36].copy_from_slice(b"U2720Q\n      ");
        assert_eq!(super::edid_names(&e), Some(("DEL".into(), "U2720Q".into())));
        assert_eq!(super::edid_names(&e[..100]), None);
    }
}
