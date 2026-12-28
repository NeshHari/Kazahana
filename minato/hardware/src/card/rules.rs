//! Which changes would do: the rules of the kernel's atomic API, and the habits of the driver that is played.

use super::buffers::yuv;
use super::{ASYNC, Card, EVENT, MODESET, Refused, State, no};
use crate::profile::{ATOMIC, BLOB, IMMUTABLE, Kind, OBJECT, RANGE, SIGNED};
use libc::{EINVAL, ENOENT, ENOSPC, ERANGE};
use std::collections::HashSet;

impl Card {
    /// Whether a list of changes would do, and the crtcs it touches.
    pub(super) fn weigh(&self, changes: &[(u32, u32, u64)], flags: u32) -> Result<(State, Vec<u32>, bool), Refused> {
        let (mut new, mut planes, mut crtcs, mut full) = (self.now.clone(), HashSet::new(), HashSet::new(), false);
        for (object, prop, value) in changes {
            let Some(o) = self.p.object(*object) else { return no(ENOENT, format!("there is no object {object}")) };
            let Some(p) = self.p.props.get(prop).filter(|_| self.p.of[object].contains(prop)) else {
                return no(ENOENT, format!("object {object} has no property {prop}"));
            };
            let bad = |why| no(EINVAL, format!("{} of object {object} to {value}: {why}", p.name));
            if p.flags & IMMUTABLE != 0 {
                return bad("cannot be changed");
            }
            let fits = match p.flags & !(ATOMIC | IMMUTABLE) {
                RANGE => p.range.len() < 2 || (p.range[0]..=p.range[1]).contains(value),
                SIGNED => p.range.len() < 2 || (p.range[0] as i64..=p.range[1] as i64).contains(&(*value as i64)),
                BLOB => *value == 0 || self.blobs.contains_key(&(*value as u32)),
                OBJECT => {
                    *value == 0
                        || if p.name == "FB_ID" {
                            self.fbs.contains_key(&(*value as u32))
                        } else {
                            self.p.object(*value as u32).is_some_and(|o| o.kind == Kind::Crtc)
                        }
                }
                crate::profile::ENUM => p.names.iter().any(|n| n.0 == *value),
                crate::profile::BITMASK => p.names.iter().fold(0, |a, n| a | 1u64 << (n.0 & 63)) & value == *value,
                _ => true,
            };
            if !fits {
                return bad("no such value");
            }
            let old = new.insert((*object, *prop), *value).unwrap_or(0);
            match o.kind {
                Kind::Plane => {
                    planes.insert(*object);
                    crtcs.insert(self.val(&self.now, *object, "CRTC_ID") as u32);
                    crtcs.insert(self.val(&new, *object, "CRTC_ID") as u32);
                }
                Kind::Crtc => {
                    crtcs.insert(*object);
                    let same_mode = |a: u64, b: u64| self.blobs.get(&(a as u32)) == self.blobs.get(&(b as u32));
                    full |= match p.name.as_str() {
                        "ACTIVE" => old != *value,
                        "MODE_ID" => (old == 0) != (*value == 0) || !same_mode(old, *value),
                        _ => false,
                    };
                    let steps = self.blobs.get(&(*value as u32)).map_or(0, |b| b.len() / 8);
                    if p.name == "GAMMA_LUT"
                        && *value != 0
                        && ![self.val(&new, *object, "GAMMA_LUT_SIZE") as usize, 256].contains(&steps)
                    {
                        return bad("the table has the wrong size");
                    }
                }
                Kind::Connector if p.name == "CRTC_ID" => {
                    crtcs.insert(old as u32);
                    crtcs.insert(*value as u32);
                    full |= old != *value;
                }
                Kind::Connector if p.name == "link-status" => {
                    full |= old != *value;
                    crtcs.insert(self.val(&new, *object, "CRTC_ID") as u32);
                }
                Kind::Connector => drop(crtcs.insert(self.val(&new, *object, "CRTC_ID") as u32)),
                Kind::Encoder => {}
            }
        }
        crtcs.remove(&0);
        if full && flags & MODESET == 0 {
            return no(EINVAL, "this needs a new mode, and that is not allowed here");
        }
        // Each crtc, with every plane and connector on it.
        for crtc in &crtcs {
            let (on, mode) = (self.val(&new, *crtc, "ACTIVE") != 0, self.mode(&new, *crtc));
            let plugs: Vec<_> =
                self.p.all(Kind::Connector).filter(|c| self.val(&new, c.id, "CRTC_ID") == *crtc as u64).collect();
            if self.val(&new, *crtc, "MODE_ID") != 0 && mode.is_none() {
                return no(EINVAL, format!("crtc {crtc}: that is no mode"));
            }
            if on && mode.is_none() {
                return no(EINVAL, format!("crtc {crtc}: active without a mode"));
            }
            if mode.is_some() == plugs.is_empty() {
                return no(EINVAL, format!("crtc {crtc}: a mode and no connector, or a connector and no mode"));
            }
            let bit = 1 << self.index(*crtc);
            for c in plugs {
                if !c.encoders.iter().any(|e| self.p.object(*e).is_some_and(|e| e.reach & bit != 0)) {
                    return no(EINVAL, format!("connector {} cannot be driven by crtc {crtc}", c.id));
                }
            }
            if flags & EVENT != 0 && !on && self.val(&self.now, *crtc, "ACTIVE") == 0 {
                return no(EINVAL, format!("crtc {crtc}: asks for an event but is dark"));
            }
            // a very wide picture takes the next crtc as well
            let wide = self.p.habit("wide-needs-two");
            if let (true, Some(m)) = (wide > 0 && on, mode) {
                let next = self
                    .p
                    .all(Kind::Crtc)
                    .nth(self.index(*crtc) as usize + 1)
                    .map(|c| self.val(&new, c.id, "ACTIVE") != 0);
                if m.hdisplay as i64 > wide && next != Some(false) {
                    return no(EINVAL, format!("crtc {crtc}: so wide a mode takes a second crtc, and that is in use"));
                }
            }
            let most = self.p.habit("overlays-at-once");
            let used = self
                .p
                .all(Kind::Plane)
                .filter(|p| p.sort == 0 && self.val(&new, p.id, "CRTC_ID") == *crtc as u64)
                .count() as i64;
            if most > 0 && used > most {
                return no(EINVAL, format!("crtc {crtc}: {used} overlay planes are more than it can feed"));
            }
            let scalers = self.p.habit("scalers-at-once");
            let scaled = |p: &&crate::profile::Object| {
                ["W", "H"].iter().any(|n| {
                    self.val(&new, p.id, &format!("SRC_{n}")) >> 16 != self.val(&new, p.id, &format!("CRTC_{n}"))
                })
            };
            let used = self
                .p
                .all(Kind::Plane)
                .filter(|p| p.sort != 2 && self.val(&new, p.id, "CRTC_ID") == *crtc as u64)
                .filter(scaled)
                .count() as i64;
            if scalers > 0 && used > scalers {
                return no(EINVAL, format!("crtc {crtc}: {used} scaled planes and only {scalers} scalers"));
            }
            let first =
                self.p.all(Kind::Plane).find(|p| p.sort == 1 && self.val(&new, p.id, "CRTC_ID") == *crtc as u64);
            if self.p.habit("needs-primary") > 0
                && on
                && first.is_none()
                && self.p.all(Kind::Plane).any(|p| self.val(&new, p.id, "CRTC_ID") == *crtc as u64)
            {
                return no(EINVAL, format!("crtc {crtc}: other planes without the primary one"));
            }
        }
        for plane in &planes {
            self.weigh_plane(&new, *plane)?;
        }
        if full || !planes.is_empty() {
            self.weigh_together(&new)?;
        }
        if flags & ASYNC != 0 {
            let only =
                changes.iter().all(|(o, p, v)| self.p.props[p].name == "FB_ID" || self.now.get(&(*o, *p)) == Some(v));
            if self.p.caps.get("ATOMIC_ASYNC_PAGE_FLIP") != Some(&1)
                || !only
                || changes.iter().any(|(o, ..)| self.p.object(*o).is_some_and(|o| o.kind == Kind::Plane && o.sort != 1))
            {
                return no(EINVAL, "at once goes only a new picture for the primary plane");
            }
        }
        let mut crtcs: Vec<u32> = crtcs.into_iter().collect();
        crtcs.sort();
        Ok((new, crtcs, full))
    }

    /// The limits that all screens of the card share: its bandwidth, and the pipes that feed planes.
    fn weigh_together(&self, s: &State) -> Result<(), Refused> {
        let lit: Vec<_> = self
            .p
            .all(Kind::Crtc)
            .filter(|c| self.val(s, c.id, "ACTIVE") != 0)
            .filter_map(|c| Some((c.id, self.mode(s, c.id)?.clock as i64 / 1000)))
            .collect();
        let sum: i64 = lit.iter().map(|c| c.1).sum();
        if let Some(most) = self.faults.iter().find(|f| f.what == "clock").map(|f| f.how).filter(|m| sum > *m) {
            return no(EINVAL, format!("too much for the card or its cables: {sum} MHz of {most}"));
        }
        let (pipes, each, follows) =
            (self.p.habit("pipes"), self.p.habit("pipe-most-mhz"), self.p.habit("cursor-follows"));
        // -1: as many as it can drive screens
        let pipes = if pipes < 0 { self.pipes.len() as i64 } else { pipes };
        let mut used = 0;
        for (crtc, mhz) in lit {
            let on = |sort| {
                self.p.all(Kind::Plane).filter(move |p| p.sort == sort && self.val(s, p.id, "CRTC_ID") == crtc as u64)
            };
            let planes = on(0).chain(on(1)).count() as i64;
            used += planes * if each > 0 { (mhz + each - 1) / each } else { 1 };
            let Some(cursor) = on(2).next().filter(|_| follows > 0) else { continue };
            let scale = |p: u32| {
                ["W", "H"].map(|n| {
                    self.num(s, p, &format!("CRTC_{n}")) * 1000 / (self.num(s, p, &format!("SRC_{n}")) >> 16).max(1)
                })
            };
            let own = scale(cursor.id);
            if follows == 3 {
                if own != [1000, 1000] {
                    return no(EINVAL, "the cursor is scaled");
                }
                continue;
            }
            // From the top plane down to the first that fills the screen: could the cursor be drawn like each of them?
            let mode = self.mode(s, crtc).unwrap();
            let mut under: Vec<_> = on(0).chain(on(1)).map(|p| p.id).collect();
            under.sort_by_key(|p| {
                std::cmp::Reverse(if self.p.find(*p, "zpos").is_some() { self.num(s, *p, "zpos") } else { 0 })
            });
            let (mut alike, mut covered) = (true, false);
            for p in under {
                let video = self.fbs.get(&(self.val(s, p, "FB_ID") as u32)).is_some_and(|f| yuv(f.format));
                let theirs = scale(p);
                alike &= !video && !(own[0] != theirs[0] && own[1] != theirs[1]);
                let get = |n| self.num(s, p, n);
                covered = get("CRTC_X") <= 0
                    && get("CRTC_Y") <= 0
                    && get("CRTC_X") + get("CRTC_W") >= mode.hdisplay as i64
                    && get("CRTC_Y") + get("CRTC_H") >= mode.vdisplay as i64;
                if covered || !alike {
                    break;
                }
            }
            if !(alike && covered) {
                if follows == 1 {
                    return no(EINVAL, "the cursor needs a plane like it under it, everywhere");
                }
                // the cursor takes a pipe of its own
                used += 1;
            }
        }
        if pipes > 0 && used > pipes {
            return no(EINVAL, format!("not enough pipes: {used} of {pipes}"));
        }
        Ok(())
    }

    fn weigh_plane(&self, s: &State, plane: u32) -> Result<(), Refused> {
        let o = self.p.object(plane).unwrap();
        let (crtc, fb) = (self.val(s, plane, "CRTC_ID") as u32, self.val(s, plane, "FB_ID") as u32);
        let sort = ["overlay", "primary", "cursor"][o.sort as usize % 3];
        let bad = |errno, why: String| no(errno, format!("{sort} plane {plane}: {why}"));
        if (crtc == 0) != (fb == 0) {
            return bad(EINVAL, "a picture without a crtc, or the other way round".into());
        }
        if crtc == 0 {
            return Ok(());
        }
        if o.reach & (1 << self.index(crtc)) == 0 {
            return bad(EINVAL, format!("does not reach crtc {crtc}"));
        }
        let Some(fb) = self.fbs.get(&fb) else { return bad(ENOENT, "no such picture".into()) };
        let known = o.formats.contains(&fb.format)
            && match fb.modifier {
                Some(m) => o.modifiers.is_empty() || o.modifiers.iter().any(|(n, f)| *n == m && f.contains(&fb.format)),
                None => true,
            };
        if !known {
            return bad(EINVAL, format!("does not take format {:08x} laid out as {:x?}", fb.format, fb.modifier));
        }
        let get = |n| self.num(s, plane, n);
        let (sx, sy, sw, sh) = (get("SRC_X"), get("SRC_Y"), get("SRC_W"), get("SRC_H"));
        let (cx, cy, cw, ch) = (get("CRTC_X"), get("CRTC_Y"), get("CRTC_W"), get("CRTC_H"));
        if sx + sw > (fb.w as i64) << 16 || sy + sh > (fb.h as i64) << 16 {
            return bad(
                ENOSPC,
                format!(
                    "shows more than there is: {}x{} from {},{} of {}x{}",
                    sw >> 16,
                    sh >> 16,
                    sx >> 16,
                    sy >> 16,
                    fb.w,
                    fb.h
                ),
            );
        }
        if sw == 0 || sh == 0 || cw == 0 || ch == 0 {
            return bad(EINVAL, "of no size".into());
        }
        let Some(mode) = self.mode(s, crtc).filter(|_| self.val(s, crtc, "ACTIVE") != 0) else { return Ok(()) };
        let whole = (cx, cy, cw, ch) == (0, 0, mode.hdisplay as i64, mode.vdisplay as i64);
        if o.sort == 1 && !whole && self.p.habit("primary-may-be-small") == 0 {
            return bad(EINVAL, format!("does not fill the screen: {cw}x{ch} at {cx},{cy}"));
        }
        // thousandths: 1000 is as it is, 2000 twice as large on the screen
        let (across, down) = (cw * 1000 * 65536 / sw, ch * 1000 * 65536 / sh);
        let name = |n: &str| {
            if o.sort == 2 { self.p.habit(&format!("cursor-{n}")) } else { self.p.habit(&format!("plane-{n}")) }
        };
        let seen = |at: i64, long: i64, room: u16| (at + long).min(room as i64) - at.max(0);
        if o.sort != 2
            && (seen(cx, cw, mode.hdisplay) < self.p.habit("plane-least-wide")
                || seen(cy, ch, mode.vdisplay) < self.p.habit("plane-least-high"))
        {
            return bad(EINVAL, format!("too little of it is seen: {cw}x{ch} at {cx},{cy}"));
        }
        let (least, most) = (name("least-scale"), name("most-scale"));
        for scale in [across, down] {
            if scale != 1000 && (scale < least.max(1) || scale > most || most == 0) {
                return bad(ERANGE, format!("scaled to {scale} thousandths"));
            }
        }
        let (little, much) = (self.p.habit("scaler-least"), self.p.habit("scaler-most"));
        if o.sort != 2
            && (across, down) != (1000, 1000)
            && little > 0
            && ([sw >> 16, sh >> 16, cw, ch].iter().any(|v| *v < little || *v > much))
        {
            return bad(EINVAL, format!("{}x{} to {cw}x{ch} is not for the scaler", sw >> 16, sh >> 16));
        }
        if o.sort == 2 {
            if self.p.habit("cursor-least-high") > ch || self.p.habit("cursor-least-high") > 0 && ch > cw {
                return bad(EINVAL, format!("a cursor of {cw}x{ch} on the screen"));
            }
            let (w, h) = (
                self.p.caps.get("CURSOR_WIDTH").copied().unwrap_or(64),
                self.p.caps.get("CURSOR_HEIGHT").copied().unwrap_or(64),
            );
            if fb.w as u64 > w || fb.h as u64 > h {
                return bad(EINVAL, format!("a cursor of {}x{} where {w}x{h} is the most", fb.w, fb.h));
            }
            let kind = self.p.habit("cursor-sizes");
            let sized = matches!(fb.w, 64 | 128 | 256) || kind == 2 && fb.w == 32;
            if kind > 0
                && (!sized || fb.pitch != fb.w * 4 || kind == 2 && fb.w != fb.h || fb.modifier.is_some_and(|m| m != 0))
            {
                return bad(EINVAL, format!("a cursor of {}x{}, {} bytes a line", fb.w, fb.h, fb.pitch));
            }
            if self.p.habit("cursor-whole") > 0 && (sx, sy, sw, sh) != (0, 0, (fb.w as i64) << 16, (fb.h as i64) << 16)
            {
                return bad(EINVAL, format!("only {}x{} of a cursor of {}x{}", sw >> 16, sh >> 16, fb.w, fb.h));
            }
        }
        let turned = self.p.find(plane, "rotation").map_or(1, |p| s[&(plane, p)]);
        if turned & 0b1010 != 0 && fb.modifier.is_none_or(|m| m == 0) && self.p.habit("turning-needs-tiles") > 0 {
            return bad(EINVAL, "turned by a quarter, but laid out in lines".into());
        }
        if self.val(s, plane, "IN_FENCE_FD") as i32 >= 0
            && self.p.find(plane, "IN_FENCE_FD").is_some()
            && self.p.habit("no-fence-in") > 0
        {
            return bad(libc::EPERM, "this driver takes no fence".into());
        }
        Ok(())
    }
}
