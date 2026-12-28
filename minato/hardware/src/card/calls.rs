//! The calls of drm.h, one after the other as the kernel numbers them, and the sync objects some of them are about.

use super::frames::commit;
use super::{Card, Desk, EVENT, MODESET, NONBLOCK, Refused, TEST, clock, desks, no};
use crate::profile::{ATOMIC, Kind};
use drm_sys::*;
use libc::{EACCES, EBUSY, EFAULT, EINVAL, ENODEV, ENOENT, EOPNOTSUPP, ETIME, c_void};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const CAPS: [(&str, u64); 15] = [
    ("DUMB_BUFFER", 1),
    ("VBLANK_HIGH_CRTC", 2),
    ("DUMB_PREFERRED_DEPTH", 3),
    ("DUMB_PREFER_SHADOW", 4),
    ("PRIME", 5),
    ("TIMESTAMP_MONOTONIC", 6),
    ("ASYNC_PAGE_FLIP", 7),
    ("CURSOR_WIDTH", 8),
    ("CURSOR_HEIGHT", 9),
    ("ADDFB2_MODIFIERS", 0x10),
    ("PAGE_FLIP_TARGET", 0x11),
    ("CRTC_IN_VBLANK_EVENT", 0x12),
    ("SYNCOBJ", 0x13),
    ("SYNCOBJ_TIMELINE", 0x14),
    ("ATOMIC_ASYNC_PAGE_FLIP", 0x15),
];

/// Copies a list to where the program has room for it, and says how long it is.
unsafe fn give<T: Copy>(to: u64, room: &mut u32, list: &[T]) {
    unsafe {
        if to != 0 && *room as usize >= list.len() {
            std::ptr::copy_nonoverlapping(list.as_ptr(), to as *mut T, list.len());
        }
        *room = list.len() as u32;
    }
}
unsafe fn take<T: Copy>(from: u64, n: usize) -> Vec<T> {
    unsafe { if from == 0 { vec![] } else { (0..n).map(|i| (from as *const T).add(i).read_unaligned()).collect() } }
}

/// The kernel answers EFAULT if a list is not in the program's memory; reading it directly here would crash the program.
unsafe fn there(from: u64, bytes: usize) -> Result<(), Refused> {
    unsafe {
        let mut copy = vec![0u8; bytes];
        let (to, of) = (
            libc::iovec { iov_base: copy.as_mut_ptr().cast(), iov_len: bytes },
            libc::iovec { iov_base: from as *mut c_void, iov_len: bytes },
        );
        if bytes > 0 && libc::process_vm_readv(libc::getpid(), &to, 1, &of, 1, 0) != bytes as isize {
            return no(EFAULT, "a list that is not in the program's memory");
        }
        Ok(())
    }
}

/// One of the calls of drm.h, on this card. 0, or an error number below it.
///
/// # Safety
/// `arg` is what the program gave the kernel for this call.
pub unsafe fn ioctl(d: &'static Desk, request: u32, arg: *mut c_void) -> i32 {
    unsafe {
        match call(d, request, arg) {
            Ok(()) => 0,
            Err((e, why)) => {
                let mut c = d.card.lock().unwrap();
                if !why.is_empty() {
                    c.count(&format!(
                        "refused {}",
                        why.split(':').next().unwrap().trim_end_matches(|c: char| c.is_ascii_digit() || c == ' ')
                    ));
                    c.say(&format!("refused with {e}: {why}"));
                }
                -e
            }
        }
    }
}

#[derive(Default)]
pub struct Sync {
    point: u64,
    waits: Vec<(u64, i32)>,
}

fn reach(s: &Mutex<Sync>, point: u64) {
    let mut s = s.lock().unwrap();
    s.point = s.point.max(point);
    let now = s.point;
    s.waits.retain(|(p, fd)| {
        if *p <= now {
            // SAFETY: ours, made when the wait began.
            unsafe { (libc::write(*fd, (&1u64 as *const u64).cast(), 8), libc::close(*fd)) };
        }
        *p > now
    });
}

impl Card {
    fn listed(&self, object: u32) -> (Vec<u32>, Vec<u64>) {
        let ids: Vec<u32> = self.p.of[&object]
            .iter()
            .copied()
            .filter(|p| self.client[3] || self.p.props[p].flags & ATOMIC == 0)
            .collect();
        let values = ids.iter().map(|p| self.now[&(object, *p)]).collect();
        (ids, values)
    }
    fn plane_seen(&self, sort: u32) -> bool {
        // Virtual cards hide their cursor plane from programs that do not say where the pointer's hotspot is.
        (self.client[2] || sort == 0)
            && !(sort == 2 && self.p.habit("hides-cursor") > 0 && self.client[3] && !self.client[6])
    }
}

unsafe fn call(d: &'static Desk, request: u32, arg: *mut c_void) -> Result<(), Refused> {
    unsafe {
        let mut c = d.card.lock().unwrap();
        if c.gone {
            c.count("asked after it was gone");
            return Err((ENODEV, String::new()));
        }
        macro_rules! a {
            ($t:ty) => {
                &mut *arg.cast::<$t>()
            };
        }
        macro_rules! find {
            ($map:ident, $id:expr) => {
                match c.$map.get(&$id) {
                    Some(x) => x.clone(),
                    None => {
                        return no(ENOENT, format!("{:#x}: there is no {} {}", request & 0xff, stringify!($map), $id))
                    }
                }
            };
        }
        let text = |s: &[u8], to: *mut core::ffi::c_char, room: &mut __kernel_size_t| {
            if !to.is_null() {
                std::ptr::copy_nonoverlapping(s.as_ptr().cast(), to, s.len().min(*room as usize))
            }
            *room = s.len() as _;
        };
        match request & 0xff {
            0x00 => {
                let v = a!(drm_version);
                [v.version_major, v.version_minor, v.version_patchlevel] = c.p.driver.2;
                text(c.p.driver.0.as_bytes(), v.name, &mut v.name_len);
                text(b"0", v.date, &mut v.date_len);
                text(c.p.driver.1.as_bytes(), v.desc, &mut v.desc_len);
            }
            0x02 => a!(drm_auth).magic = 1,
            // who has it open: this program, with every right
            0x05 => a!(drm_client).auth = 1,
            0x07 | 0x11 => {}
            0x1e => c.master = true,
            0x1f => c.master = false,
            0x09 => {
                c.handles.remove(&a!(drm_gem_close).handle);
                c.tidy();
            }
            0x0c => {
                let g = a!(drm_get_cap);
                let name = CAPS.iter().find(|k| k.1 == g.capability).map(|k| k.0);
                g.value = match name {
                    Some("SYNCOBJ" | "SYNCOBJ_TIMELINE") if c.p.habit("no-sync-objects") > 0 => 0,
                    Some(n) => c.p.caps.get(n).copied().unwrap_or(0),
                    None => return no(EINVAL, ""),
                };
            }
            0x0d => {
                let s = a!(drm_set_client_cap);
                if s.capability == 3 && !c.p.atomic {
                    return no(EOPNOTSUPP, "");
                }
                if !(1..=6).contains(&s.capability)
                    || s.capability >= 5 && !c.client[3]
                    || s.capability == 6 && c.p.habit("hides-cursor") == 0
                {
                    return no(EINVAL, "");
                }
                c.client[s.capability as usize] = s.value != 0;
                if s.capability == 3 && s.value != 0 {
                    (c.client[2], c.client[4]) = (true, true)
                }
            }
            0x2d => {
                let p = a!(drm_prime_handle);
                let b = find!(handles, p.handle);
                p.fd = libc::fcntl(b.fd, libc::F_DUPFD_CLOEXEC, 0);
            }
            0x2e => {
                let p = a!(drm_prime_handle);
                let own = c.inodes.get(&crate::inode(p.fd)).cloned();
                // Another card's buffer can be imported, too (drm_prime.c, drm_gem_prime_import_dev). One lock at a time.
                drop(c);
                let theirs = || {
                    desks()
                        .iter()
                        .filter(|o| !std::ptr::eq(*o, d))
                        .find_map(|o| o.card.lock().unwrap().inodes.get(&crate::inode(p.fd)).cloned())
                };
                let (b, from_other) = match own {
                    Some(b) => (Some(b), false),
                    None => {
                        let b = theirs();
                        let found = b.is_some();
                        (b, found)
                    }
                };
                c = d.card.lock().unwrap();
                let Some(b) = b.or_else(|| c.foreign(p.fd)) else {
                    return no(EINVAL, "a buffer of none of these cards");
                };
                if from_other {
                    c.count("buffers taken from the other card")
                }
                let known = c.handles.iter().find(|h| Arc::ptr_eq(h.1, &b)).map(|h| *h.0);
                p.handle = known.unwrap_or_else(|| c.new_id());
                c.handles.insert(p.handle, b);
            }
            0x3a => {
                // drm_vblank.c, drm_wait_vblank_ioctl: 0x1 counts from now, and "0 from now" is answered
                // at once with the last vblank; bits 1 to 5 say which pipe
                let w = a!(drm_wait_vblank);
                let (kind, wanted) = (w.request.type_, w.request.sequence);
                if c.p.habit("shows-at-once") > 0 || c.p.habit("no-beats") > 0 {
                    return no(EOPNOTSUPP, "this card tells no beats");
                }
                let which = (kind >> 1 & 0x1f).max((kind >> 29 & 1) as _) as usize;
                let Some(crtc) = c.p.all(Kind::Crtc).nth(which).map(|o| o.id) else {
                    return no(EINVAL, "no such pipe");
                };
                let Some((_, each)) = c.pipes[&crtc].beat else { return no(EINVAL, "this pipe is dark") };
                let last = c.next_beat(crtc, clock()).saturating_sub(each);
                let count = |at: Duration| (at.as_nanos() / each.as_nanos()) as u32;
                let ahead = if kind & 1 != 0 { wanted } else { wanted.wrapping_sub(count(last)) };
                // a vblank long past needs no waiting either
                let at = if ahead > 1 << 23 { last } else { last + each * ahead };
                drop(c);
                std::thread::sleep(at.saturating_sub(clock()));
                (w.reply.sequence, w.reply.tval_sec, w.reply.tval_usec) =
                    (count(at), at.as_secs() as _, at.subsec_micros() as _);
            }
            0xa0 => {
                let r = a!(drm_mode_card_res);
                let ids = |k, c: &Card| {
                    c.p.all(k)
                        .filter(|o| o.kind != Kind::Connector || o.sort != 18 || c.client[5])
                        .map(|o| o.id)
                        .collect::<Vec<_>>()
                };
                give(r.crtc_id_ptr, &mut r.count_crtcs, &ids(Kind::Crtc, &c));
                give(r.connector_id_ptr, &mut r.count_connectors, &ids(Kind::Connector, &c));
                give(r.encoder_id_ptr, &mut r.count_encoders, &ids(Kind::Encoder, &c));
                give(r.fb_id_ptr, &mut r.count_fbs, &c.fbs.keys().copied().collect::<Vec<_>>());
                (r.min_width, r.max_width, r.min_height, r.max_height) = (0, 16384, 0, 16384);
            }
            0xa1 => {
                let r = a!(drm_mode_crtc);
                let Some(o) = c.p.object(r.crtc_id).filter(|o| o.kind == Kind::Crtc) else { return no(ENOENT, "") };
                let first =
                    c.p.all(Kind::Plane).find(|p| p.sort == 1 && c.val(&c.now, p.id, "CRTC_ID") == r.crtc_id as u64);
                r.fb_id = first.map_or(0, |p| c.val(&c.now, p.id, "FB_ID") as u32);
                (r.gamma_size, r.x, r.y) = (o.sort, 0, 0);
                let mode = c.mode(&c.now, r.crtc_id).filter(|_| c.val(&c.now, r.crtc_id, "ACTIVE") != 0);
                r.mode_valid = mode.is_some() as u32;
                r.mode = mode.unwrap_or_default();
            }
            0xa2 => {
                let r = *a!(drm_mode_crtc);
                let get = |c: &Card, o, n| (o, c.p.find(o, n).unwrap());
                let mut list = vec![];
                let mut set = |c: &Card, o, n, v| {
                    let (o, p) = get(c, o, n);
                    list.push((o, p, v));
                };
                let Some(first) =
                    c.p.all(Kind::Plane)
                        .find(|p| p.sort == 1 && p.reach & (1 << c.index(r.crtc_id)) != 0)
                        .map(|p| p.id)
                else {
                    return no(ENOENT, "");
                };
                let (on, plugs) = (r.mode_valid != 0, take::<u32>(r.set_connectors_ptr, r.count_connectors as usize));
                c.p.all(Kind::Connector).for_each(|p| {
                    if c.val(&c.now, p.id, "CRTC_ID") == r.crtc_id as u64 && !plugs.contains(&p.id) {
                        set(&c, p.id, "CRTC_ID", 0)
                    }
                });
                plugs.iter().for_each(|p| set(&c, *p, "CRTC_ID", r.crtc_id as u64));
                // the kernel, drm_atomic.c, update_output_state: this call always trains the link again
                plugs
                    .iter()
                    .filter(|p| c.p.find(**p, "link-status").is_some())
                    .for_each(|p| set(&c, *p, "link-status", 0));
                let mode = if on {
                    c.blob(
                        std::slice::from_raw_parts(
                            (&r.mode as *const drm_mode_modeinfo).cast::<u8>(),
                            size_of::<drm_mode_modeinfo>(),
                        )
                        .to_vec(),
                    )
                } else {
                    0
                };
                set(&c, r.crtc_id, "MODE_ID", mode as u64);
                set(&c, r.crtc_id, "ACTIVE", on as u64);
                let fb = if r.fb_id == u32::MAX { c.val(&c.now, first, "FB_ID") } else { r.fb_id as u64 };
                let (w, h) = (r.mode.hdisplay as u64, r.mode.vdisplay as u64);
                let where_ = if on { [fb, r.crtc_id as u64, 0, 0, w << 16, h << 16, 0, 0, w, h] } else { [0; 10] };
                ["FB_ID", "CRTC_ID", "SRC_X", "SRC_Y", "SRC_W", "SRC_H", "CRTC_X", "CRTC_Y", "CRTC_W", "CRTC_H"]
                    .iter()
                    .zip(where_)
                    .for_each(|(n, v)| set(&c, first, n, v));
                drop(c);
                return commit(d, &list, MODESET, 0, &[]);
            }
            0xa3 | 0xbb => {
                // the cursor without atomic commits
                let r = *a!(drm_mode_cursor);
                if !c.master {
                    return no(EACCES, "another program has the screens");
                }
                c.trip("cursor")?;
                if r.flags & 1 != 0 && r.handle != 0 {
                    let (w, h) = (
                        c.p.caps.get("CURSOR_WIDTH").copied().unwrap_or(64),
                        c.p.caps.get("CURSOR_HEIGHT").copied().unwrap_or(64),
                    );
                    find!(handles, r.handle);
                    if r.width as u64 > w || r.height as u64 > h {
                        return no(EINVAL, format!("a cursor of {}x{} where {w}x{h} is the most", r.width, r.height));
                    }
                }
                c.count("cursor calls");
            }
            0xa4 | 0xa5 => {
                let r = *a!(drm_mode_crtc_lut);
                let set = request & 0xff == 0xa5;
                let Some(size) = c.p.object(r.crtc_id).filter(|o| o.kind == Kind::Crtc).map(|o| o.sort) else {
                    return no(ENOENT, "");
                };
                if size != r.gamma_size {
                    return no(EINVAL, format!("a table of {} steps where {size} are taken", r.gamma_size));
                }
                if set {
                    if !c.master {
                        return no(EACCES, "another program has the screens");
                    }
                    c.trip("gamma")?;
                    let one = |p| take::<u16>(p, size as usize);
                    let t: Vec<[u16; 3]> = one(r.red)
                        .into_iter()
                        .zip(one(r.green))
                        .zip(one(r.blue))
                        .map(|((r, g), b)| [r, g, b])
                        .collect();
                    if let Some(p) = c.p.find(r.crtc_id, "GAMMA_LUT") {
                        let b = c
                            .blob(t.iter().flat_map(|e| [e[0], e[1], e[2], 0]).flat_map(u16::to_ne_bytes).collect())
                            as u64;
                        c.now.insert((r.crtc_id, p), b);
                        c.pipes.get_mut(&r.crtc_id).unwrap().shown.insert((r.crtc_id, p), b);
                    }
                    c.pipes.get_mut(&r.crtc_id).unwrap().table = Some(t);
                    c.count("tables set");
                } else {
                    let t = c.pipes[&r.crtc_id]
                        .table
                        .clone()
                        .unwrap_or_else(|| (0..size).map(|n| [(n * 65535 / (size - 1).max(1)) as u16; 3]).collect());
                    [r.red, r.green, r.blue]
                        .iter()
                        .enumerate()
                        .for_each(|(n, to)| give(*to, &mut { size }, &t.iter().map(|e| e[n]).collect::<Vec<_>>()));
                }
            }
            0xa6 => {
                let r = a!(drm_mode_get_encoder);
                let Some(o) = c.p.object(r.encoder_id).filter(|o| o.kind == Kind::Encoder) else {
                    return no(ENOENT, "");
                };
                (r.encoder_type, r.possible_crtcs, r.possible_clones) = (o.sort, o.reach, 0);
                r.crtc_id =
                    c.p.all(Kind::Connector)
                        .filter(|p| p.encoders.first() == Some(&o.id))
                        .map(|p| c.val(&c.now, p.id, "CRTC_ID") as u32)
                        .max()
                        .unwrap_or(0);
            }
            0xa7 => {
                c.trip("connector")?;
                let r = a!(drm_mode_get_connector);
                let Some(o) = c.p.object(r.connector_id).filter(|o| o.kind == Kind::Connector) else {
                    return no(ENOENT, "");
                };
                let screen = c.screens.get(&o.id).copied().flatten();
                let modes = screen.map(|s| s.modes()).unwrap_or_default();
                give(r.modes_ptr, &mut r.count_modes, &modes);
                give(r.encoders_ptr, &mut r.count_encoders, &o.encoders);
                let (ids, values) = c.listed(o.id);
                give(r.prop_values_ptr, &mut { r.count_props }, &values);
                give(r.props_ptr, &mut r.count_props, &ids);
                r.encoder_id = if c.val(&c.now, o.id, "CRTC_ID") != 0 { o.encoders[0] } else { 0 };
                r.connector_type = o.sort;
                r.connector_type_id =
                    c.p.all(Kind::Connector).filter(|p| p.sort == o.sort).position(|p| p.id == o.id).unwrap() as u32
                        + 1;
                r.connection = if screen.is_some() { 1 } else { 2 };
                (r.mm_width, r.mm_height) = screen.map_or((0, 0), |_| (600, 340));
                r.subpixel = 1;
            }
            0xaa => {
                let r = a!(drm_mode_get_property);
                let Some(p) = c.p.props.get(&r.prop_id) else { return no(ENOENT, "") };
                r.flags = p.flags;
                r.name = [0; 32];
                p.name.bytes().take(31).zip(&mut r.name).for_each(|(b, n)| *n = b as _);
                let values = if p.names.is_empty() { p.range.clone() } else { p.names.iter().map(|n| n.0).collect() };
                let names: Vec<_> = p
                    .names
                    .iter()
                    .map(|(v, n)| {
                        let mut e = drm_mode_property_enum { value: *v, name: [0; 32] };
                        n.bytes().take(31).zip(&mut e.name).for_each(|(b, n)| *n = b as _);
                        e
                    })
                    .collect();
                give(r.values_ptr, &mut r.count_values, &values);
                give(r.enum_blob_ptr, &mut r.count_enum_blobs, &names);
            }
            0xab | 0xba => {
                let (object, prop, value) = if request & 0xff == 0xab {
                    let r = *a!(drm_mode_connector_set_property);
                    (r.connector_id, r.prop_id, r.value)
                } else {
                    let r = *a!(drm_mode_obj_set_property);
                    (r.obj_id, r.prop_id, r.value)
                };
                if c.fbs.contains_key(&object) {
                    return no(EINVAL, "a picture has no properties");
                }
                // DPMS is a crtc going dark and light
                if c.p.props.get(&prop).is_some_and(|p| p.name == "DPMS") {
                    let crtc = c.val(&c.now, object, "CRTC_ID") as u32;
                    c.now.insert((object, prop), value);
                    let Some(active) = c.p.find(crtc, "ACTIVE") else { return Ok(()) };
                    drop(c);
                    return commit(d, &[(crtc, active, (value == 0) as u64)], MODESET, 0, &[]);
                }
                drop(c);
                return commit(d, &[(object, prop, value)], MODESET, 0, &[]);
            }
            0xac => {
                let r = a!(drm_mode_get_blob);
                let b = find!(blobs, r.blob_id);
                give(r.data, &mut r.length, &b);
            }
            0xad | 0xce => {
                let id = *arg.cast::<u32>();
                let f = find!(fbs, id);
                if request & 0xff == 0xad {
                    let r = a!(drm_mode_fb_cmd);
                    (r.width, r.height, r.pitch, r.bpp, r.depth, r.handle) = (f.w, f.h, f.pitch, 32, 24, 0)
                } else {
                    let r = a!(drm_mode_fb_cmd2);
                    (r.width, r.height, r.pixel_format, r.pitches[0], r.modifier[0], r.flags) =
                        (f.w, f.h, f.format, f.pitch, f.modifier.unwrap_or(0), 2)
                }
            }
            0xae => {
                let r = a!(drm_mode_fb_cmd);
                // drm_fourcc.c, drm_mode_legacy_fb_format
                let format = match (r.bpp, r.depth) {
                    (8, 8) => b"C8  ",
                    (16, 15) => b"XR15",
                    (16, 16) => b"RG16",
                    (24, 24) => b"RG24",
                    (32, 24) => b"XR24",
                    (32, 30) => b"XR30",
                    (32, 32) => b"AR24",
                    _ => return no(EINVAL, "no such depth"),
                };
                let format = u32::from_le_bytes(*format);
                r.fb_id = c.add_fb(&drm_mode_fb_cmd2 {
                    width: r.width,
                    height: r.height,
                    pixel_format: format,
                    handles: [r.handle, 0, 0, 0],
                    pitches: [r.pitch, 0, 0, 0],
                    ..Default::default()
                })?;
            }
            0xb8 => {
                let r = a!(drm_mode_fb_cmd2);
                r.fb_id = c.add_fb(r)?
            }
            0xaf => {
                let id = *arg.cast::<u32>();
                c.remove_fb(id, true)?;
                c.tidy()
            }
            0xd0 => {
                let id = *arg.cast::<u32>();
                c.remove_fb(id, false)?;
                c.tidy()
            }
            0xb0 => {
                let r = *a!(drm_mode_crtc_page_flip);
                let lit = c.p.object(r.crtc_id).is_some_and(|o| o.kind == Kind::Crtc)
                    && c.val(&c.now, r.crtc_id, "ACTIVE") != 0;
                // drm_plane.c, drm_mode_page_flip_ioctl: nothing to flip from is EBUSY, another format is EINVAL
                let shown =
                    c.p.all(Kind::Plane)
                        .find(|p| p.sort == 1 && c.val(&c.now, p.id, "CRTC_ID") == r.crtc_id as u64)
                        .map(|p| c.val(&c.now, p.id, "FB_ID") as u32);
                if shown.is_none_or(|f| f == 0) && c.p.object(r.crtc_id).is_some() {
                    return no(EBUSY, "a flip where there is no picture");
                }
                if let (Some(a), Some(b)) = (shown.and_then(|f| c.fbs.get(&f)), c.fbs.get(&r.fb_id))
                    && a.format != b.format
                {
                    return no(EINVAL, "a flip to another format");
                }
                let Some(first) =
                    c.p.all(Kind::Plane)
                        .find(|p| lit && p.sort == 1 && c.val(&c.now, p.id, "CRTC_ID") == r.crtc_id as u64)
                        .map(|p| p.id)
                else {
                    return no(EINVAL, "a flip on a dark crtc");
                };
                let p = c.p.find(first, "FB_ID").unwrap();
                drop(c);
                return commit(d, &[(first, p, r.fb_id as u64)], NONBLOCK | (r.flags & 3), r.user_data, &[]);
            }
            0xb1 => c.count("dirty calls"),
            0xb2 => {
                c.trip("dumb")?;
                let r = a!(drm_mode_create_dumb);
                // the pitch is a multiple of 256 bytes, as cards want it
                r.pitch = (r.width * r.bpp.div_ceil(8)).next_multiple_of(256);
                // but a cursor's lines may have no gap
                if r.width <= 256 && r.width.is_power_of_two() {
                    r.pitch = r.width * 4
                }
                r.size = (r.pitch as u64 * r.height as u64).next_multiple_of(4096);
                if r.size == 0 {
                    return no(EINVAL, "a buffer of no size");
                }
                let b = c.buffer(r.size as usize)?;
                r.handle = c.new_id();
                c.handles.insert(r.handle, b);
                c.count("buffers");
            }
            0xb3 => {
                let r = a!(drm_mode_map_dumb);
                find!(handles, r.handle);
                r.offset = (r.handle as u64) << 32
            }
            0xb4 => {
                let h = *arg.cast::<u32>();
                find!(handles, h);
                c.handles.remove(&h);
                c.tidy()
            }
            0xb5 => {
                let r = a!(drm_mode_get_plane_res);
                let ids: Vec<u32> = c.p.all(Kind::Plane).filter(|p| c.plane_seen(p.sort)).map(|p| p.id).collect();
                give(r.plane_id_ptr, &mut r.count_planes, &ids)
            }
            0xb6 => {
                let r = a!(drm_mode_get_plane);
                let Some(o) = c.p.object(r.plane_id).filter(|o| o.kind == Kind::Plane) else { return no(ENOENT, "") };
                (r.crtc_id, r.fb_id, r.possible_crtcs, r.gamma_size) =
                    (c.val(&c.now, o.id, "CRTC_ID") as u32, c.val(&c.now, o.id, "FB_ID") as u32, o.reach, 0);
                give(r.format_type_ptr, &mut r.count_format_types, &o.formats);
            }
            0xb9 => {
                let r = a!(drm_mode_obj_get_properties);
                if c.fbs.contains_key(&r.obj_id) {
                    return no(EINVAL, "a picture has no properties");
                }
                if !c.p.of.contains_key(&r.obj_id) {
                    return no(ENOENT, "");
                }
                let (ids, values) = c.listed(r.obj_id);
                give(r.prop_values_ptr, &mut { r.count_props }, &values);
                give(r.props_ptr, &mut r.count_props, &ids);
            }
            0xbc => {
                let r = *a!(drm_mode_atomic);
                if !c.client[3]
                    || r.reserved != 0
                    || r.flags & !(TEST | NONBLOCK | MODESET | 3) != 0
                    || r.flags & TEST != 0 && r.flags & EVENT != 0
                {
                    return no(EINVAL, "a commit with flags that do not go together");
                }
                there(r.objs_ptr, r.count_objs as usize * 4)?;
                there(r.count_props_ptr, r.count_objs as usize * 4)?;
                let (objects, counts) = (
                    take::<u32>(r.objs_ptr, r.count_objs as usize),
                    take::<u32>(r.count_props_ptr, r.count_objs as usize),
                );
                let all = counts.iter().sum::<u32>() as usize;
                there(r.props_ptr, all * 4)?;
                there(r.prop_values_ptr, all * 8)?;
                let (props, values) = (take::<u32>(r.props_ptr, all), take::<u64>(r.prop_values_ptr, all));
                let mut list: Vec<(u32, u32, u64)> = objects
                    .iter()
                    .zip(&counts)
                    .flat_map(|(o, n)| std::iter::repeat_n(*o, *n as usize))
                    .zip(props)
                    .zip(values)
                    .map(|((o, p), v)| (o, p, v))
                    .collect();
                // where the program wants a fence that says when the frame is shown
                let outs: Vec<(u32, u64)> = list
                    .iter()
                    .filter(|(_, p, v)| *v != 0 && c.p.props.get(p).is_some_and(|p| p.name == "OUT_FENCE_PTR"))
                    .map(|(o, _, v)| (*o, *v))
                    .collect();
                list.retain(|(_, p, _)| c.p.props.get(p).is_none_or(|p| p.name != "OUT_FENCE_PTR"));
                drop(c);
                return commit(d, &list, r.flags, r.user_data, if r.flags & TEST != 0 { &[] } else { &outs });
            }
            0xbd => {
                c.trip("blob")?;
                let r = a!(drm_mode_create_blob);
                if r.length == 0 || r.length > 1 << 30 {
                    return no(EINVAL, "a blob of no size");
                }
                there(r.data, r.length as usize)?;
                r.blob_id = c.blob(take::<u8>(r.data, r.length as usize))
            }
            0xbe => {
                let id = *arg.cast::<u32>();
                find!(blobs, id);
                if !c.now.values().any(|v| *v == id as u64) {
                    c.blobs.remove(&id);
                }
            }
            0xbf => {
                let r = a!(drm_syncobj_create);
                r.handle = c.new_id();
                let s = Sync { point: (r.flags & 1) as u64, waits: vec![] };
                c.syncs.insert(r.handle, Arc::new(Mutex::new(s)));
            }
            0xc0 => {
                let h = a!(drm_syncobj_destroy).handle;
                find!(syncs, h);
                c.syncs.remove(&h);
            }
            0xc1 => {
                let r = a!(drm_syncobj_handle);
                let s = find!(syncs, r.handle);
                if r.flags & 1 != 0 {
                    // as a file that is ready once the point is reached
                    let (fd, mut s) = (libc::eventfd(0, libc::EFD_CLOEXEC), s.lock().unwrap());
                    let point = r.point.max(1);
                    if s.point >= point {
                        libc::write(fd, (&1u64 as *const u64).cast(), 8);
                    } else {
                        s.waits.push((point, libc::fcntl(fd, libc::F_DUPFD_CLOEXEC, 100)))
                    }
                    r.fd = fd;
                } else {
                    r.fd = libc::memfd_create(c"played syncobj".as_ptr(), libc::MFD_CLOEXEC);
                    c.tokens.insert(crate::inode(r.fd), s);
                }
            }
            0xc2 => {
                let r = a!(drm_syncobj_handle);
                if r.flags & 1 != 0 {
                    let s = find!(syncs, r.handle);
                    reach(&s, r.point.max(1));
                    return Ok(());
                }
                let Some(s) = c.tokens.get(&crate::inode(r.fd)).cloned() else { return no(EINVAL, "not a syncobj") };
                r.handle = c.new_id();
                c.syncs.insert(r.handle, s);
            }
            0xc3 | 0xca => {
                let line = request & 0xff == 0xca;
                let (handles, points, until, n, flags) = if line {
                    let r = *a!(drm_syncobj_timeline_wait);
                    (r.handles, r.points, r.timeout_nsec, r.count_handles, r.flags)
                } else {
                    let r = *a!(drm_syncobj_wait);
                    (r.handles, 0, r.timeout_nsec, r.count_handles, r.flags)
                };
                let points = if line { take::<u64>(points, n as usize) } else { vec![1; n as usize] };
                let mut list = vec![];
                for (h, p) in take::<u32>(handles, n as usize).into_iter().zip(points) {
                    list.push((find!(syncs, h), p))
                }
                drop(c);
                loop {
                    let done: Vec<bool> = list.iter().map(|(s, p)| s.lock().unwrap().point >= *p).collect();
                    if if flags & 1 != 0 { done.iter().all(|d| *d) } else { done.contains(&true) } {
                        return Ok(());
                    }
                    if clock().as_nanos() as i64 >= until {
                        return Err((ETIME, String::new()));
                    }
                    std::thread::sleep(Duration::from_micros(200));
                }
            }
            0xc4 | 0xc5 => {
                let r = *a!(drm_syncobj_array);
                for h in take::<u32>(r.handles, r.count_handles as usize) {
                    let s = find!(syncs, h);
                    if request & 0xff == 0xc5 { reach(&s, 1) } else { s.lock().unwrap().point = 0 }
                }
            }
            0xcb | 0xcd => {
                let r = *a!(drm_syncobj_timeline_array);
                for (n, h) in take::<u32>(r.handles, r.count_handles as usize).into_iter().enumerate() {
                    let (s, at) = (find!(syncs, h), (r.points as *mut u64).add(n));
                    if request & 0xff == 0xcd {
                        reach(&s, at.read_unaligned())
                    } else {
                        at.write_unaligned(s.lock().unwrap().point)
                    }
                }
            }
            0xcc => {
                let r = *a!(drm_syncobj_transfer);
                let (from, to) = (find!(syncs, r.src_handle), find!(syncs, r.dst_handle));
                if from.lock().unwrap().point >= r.src_point.max(1) {
                    reach(&to, r.dst_point.max(1))
                } else {
                    return no(EINVAL, "a point that is not there yet cannot be moved here");
                }
            }
            0xcf => {
                let r = *a!(drm_syncobj_eventfd);
                let s = find!(syncs, r.handle);
                let mut s = s.lock().unwrap();
                if s.point >= r.point.max(1) {
                    libc::write(r.fd, (&1u64 as *const u64).cast(), 8);
                } else {
                    s.waits.push((r.point.max(1), libc::fcntl(r.fd, libc::F_DUPFD_CLOEXEC, 100)))
                }
            }
            n => {
                c.say(&format!("a call this card does not know: {n:#x}"));
                return no(EINVAL, format!("unknown call {n:#x}"));
            }
        }
        Ok(())
    }
}
