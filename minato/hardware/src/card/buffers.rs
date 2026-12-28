//! The memory of the card: buffers, and the pictures (framebuffers) that a program makes of them.

use super::{Card, Refused, no};
use crate::profile::Kind;
use drm_sys::*;
use libc::{EINVAL, ENOENT, ENOMEM};
use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;

pub struct Buf {
    pub fd: i32,
    pub size: usize,
    pub(super) map: *mut u8,
    /// made by a program, not here
    pub(super) foreign: bool,
}
// SAFETY: plain shared memory that stays mapped as long as this is there.
unsafe impl Send for Buf {}
unsafe impl std::marker::Sync for Buf {}
impl Drop for Buf {
    fn drop(&mut self) {
        // SAFETY: made in `buffer` below, used nowhere else.
        unsafe {
            libc::munmap(self.map.cast(), self.size);
            libc::close(self.fd);
        }
    }
}

pub struct Fb {
    pub w: u32,
    pub h: u32,
    pub format: u32,
    pub modifier: Option<u64>,
    pub(super) pitch: u32,
    offset: u32,
    /// for NV12 and P010: the offset and pitch of the chroma plane
    colours: (u32, u32),
    pub(super) buf: Arc<Buf>,
    /// it was sent to a screen once
    pub(super) sent: std::sync::atomic::AtomicBool,
}
impl Fb {
    pub(super) fn at(&self, x: u32, y: u32) -> u32 {
        let o = self.offset as usize + (y * self.pitch + x * 4) as usize;
        if o + 4 > self.buf.size {
            return 0;
        }
        // SAFETY: inside the mapping, as just looked at.
        unsafe { self.buf.map.add(o).cast::<u32>().read_unaligned() }
    }
    /// One pixel of an NV12 or P010 buffer as red, green and blue (BT.601, the default when a program names nothing).
    pub(super) fn film(&self, x: u32, y: u32) -> [u8; 3] {
        let byte = |o: u32| {
            if o as usize >= self.buf.size {
                0.0
            } else {
                // SAFETY: inside the mapping, as just looked at.
                unsafe { *self.buf.map.add(o as usize) as f32 }
            }
        };
        let uv = self.colours.0 + y / 2 * self.colours.1 + x / 2 * 2;
        let (l, u, v) =
            ((byte(self.offset + y * self.pitch + x) - 16.0) * 1.164, byte(uv) - 128.0, byte(uv + 1) - 128.0);
        [l + 1.596 * v, l - 0.392 * u - 0.813 * v, l + 2.017 * u].map(|c| c.clamp(0.0, 255.0) as u8)
    }
    /// A checksum over 4096 of its pixels, to notice when the picture changes.
    pub(super) fn look(&self) -> u64 {
        (0..4096u32).fold(7u64, |a, n| {
            (a.rotate_left(5) ^ self.at(n.wrapping_mul(2654435761) % self.w, n * self.h / 4096) as u64)
                .wrapping_mul(0x100000001b3)
        })
    }
}

/// Bytes per pixel in the first plane of a buffer: drm_fourcc.c, __drm_format_info.
fn wide(format: u32) -> u32 {
    match &format.to_le_bytes() {
        b"C8  " | b"R8  " | b"NV12" | b"NV21" | b"NV16" | b"NV61" | b"NV24" | b"NV42" | b"YU12" | b"YV12" | b"YU16"
        | b"YV16" | b"YU24" | b"YV24" => 1,
        b"RG16" | b"BG16" | b"XR15" | b"AR15" | b"XB15" | b"AB15" | b"XR12" | b"AR12" | b"P010" | b"P012" | b"P016"
        | b"P210" | b"YUYV" | b"UYVY" | b"YVYU" | b"VYUY" | b"R16 " | b"GR88" => 2,
        b"RG24" | b"BG24" => 3,
        [_, _, b'4', b'8'] | [_, _, b'4', b'H'] => 8,
        _ => 4,
    }
}

/// The YUV formats of video: luma and chroma in planes of their own. amdgpu_dm_plane.c, amdgpu_dm_plane_is_video_format.
pub fn yuv(format: u32) -> bool {
    matches!(&format.to_le_bytes(), b"NV12" | b"NV21" | b"P010")
}

/// How many memory planes a buffer with this modifier has. AMD puts its compression data in a second
/// and, for the screen, a third one; Intel's compressed modifiers have one or two more. From drm_fourcc.h.
pub fn parts(modifier: u64) -> i32 {
    match (modifier >> 56, modifier & 0xff_ffff_ffff_ffff) {
        (2, m) if m >> 13 & 1 == 1 => 2 + (m >> 14 & 1) as i32,
        (1, 4..=7 | 13 | 14) => 2,
        (1, 8 | 15) => 3,
        _ => 1,
    }
}

impl Card {
    pub(super) fn buffer(&mut self, size: usize) -> Result<Arc<Buf>, Refused> {
        // SAFETY: fresh memory of its own.
        let (fd, map) = unsafe {
            let fd = libc::memfd_create(c"played card".as_ptr(), libc::MFD_CLOEXEC);
            if fd < 0 || libc::ftruncate(fd, size as i64) < 0 {
                return no(ENOMEM, "there is no memory");
            }
            let high = libc::fcntl(fd, libc::F_DUPFD_CLOEXEC, 100);
            libc::close(fd);
            (
                high,
                crate::real_mmap(
                    std::ptr::null_mut(),
                    size,
                    libc::PROT_READ | libc::PROT_WRITE,
                    libc::MAP_SHARED,
                    high,
                    0,
                ),
            )
        };
        if map == libc::MAP_FAILED {
            return no(ENOMEM, "there is no memory");
        }
        let b = Arc::new(Buf { fd, size, map: map.cast(), foreign: false });
        self.inodes.insert(crate::inode(fd), b.clone());
        Ok(b)
    }
    /// Memory of a program that pretends to have drawn on this card (shown.py): known by its name.
    pub(super) fn foreign(&mut self, fd: i32) -> Option<Arc<Buf>> {
        let name = std::fs::read_link(format!("/proc/self/fd/{fd}")).ok()?;
        if !name.to_string_lossy().starts_with("/memfd:played buffer") {
            return None;
        }
        // SAFETY: a copy of the program's file, mapped whole; `Buf` unmaps it when it is dropped.
        let (fd, size, map) = unsafe {
            let (fd, mut s) = (libc::fcntl(fd, libc::F_DUPFD_CLOEXEC, 100), std::mem::zeroed::<libc::stat>());
            libc::syscall(libc::SYS_fstat, fd, &mut s);
            let size = s.st_size as usize;
            (
                fd,
                size,
                crate::real_mmap(
                    std::ptr::null_mut(),
                    size,
                    libc::PROT_READ | libc::PROT_WRITE,
                    libc::MAP_SHARED,
                    fd,
                    0,
                ),
            )
        };
        if map == libc::MAP_FAILED {
            return None;
        }
        let b = Arc::new(Buf { fd, size, map: map.cast(), foreign: true });
        self.inodes.insert(crate::inode(fd), b.clone());
        Some(b)
    }
    /// Forgets buffers that nothing but this list still refers to.
    pub(super) fn tidy(&mut self) {
        self.inodes.retain(|_, b| Arc::strong_count(b) > 1);
    }
    pub fn by_offset(&self, offset: i64) -> Option<Arc<Buf>> {
        self.handles.get(&((offset >> 32) as u32)).cloned()
    }

    pub(super) fn add_fb(&mut self, f: &drm_mode_fb_cmd2) -> Result<u32, Refused> {
        self.trip("fb")?;
        // drm_framebuffer.c, drm_internal_framebuffer_create and framebuffer_check
        let (given, last) = (f.flags & 2 != 0, f.handles.iter().rposition(|h| *h != 0).map_or(0, |n| n + 1));
        if f.flags & !3 != 0 || f.width == 0 || f.height == 0 {
            return no(EINVAL, "a picture with flags or a size that there are not");
        }
        if f.handles[0] == 0 {
            return no(EINVAL, "a picture without a buffer");
        }
        if !given && f.modifier.iter().any(|m| *m != 0) {
            return no(EINVAL, "a layout, and no word that there is one");
        }
        if given && (last..4).any(|n| f.pitches[n] != 0 || f.offsets[n] != 0 || f.modifier[n] != 0) {
            return no(EINVAL, "numbers for parts that are not there");
        }
        if given && self.p.caps.get("ADDFB2_MODIFIERS") != Some(&1) {
            return no(EINVAL, "a picture with a layout, which this driver does not take");
        }
        let modifier = given.then_some(f.modifier[0]);
        if modifier.is_some_and(|m| m != 0) {
            self.trip("layout")?
        }
        let planes = self.p.all(Kind::Plane).filter(|p| p.formats.contains(&f.pixel_format)).any(|p| {
            modifier.is_none_or(|m| {
                p.modifiers.is_empty() || p.modifiers.iter().any(|(n, x)| *n == m && x.contains(&f.pixel_format))
            })
        });
        if !planes {
            return no(EINVAL, format!("no plane takes format {:08x} laid out as {modifier:x?}", f.pixel_format));
        }
        let Some(buf) = self.handles.get(&f.handles[0]).cloned() else {
            return no(ENOENT, format!("no buffer {}", f.handles[0]));
        };
        let used = f.handles.iter().filter(|h| **h != 0).count() as i32;
        if modifier.is_some_and(|m| parts(m) + yuv(f.pixel_format) as i32 != used) {
            return no(EINVAL, format!("a picture of {used} parts laid out as {modifier:x?}"));
        }
        if f.offsets[0] as u64 + f.pitches[0] as u64 * f.height as u64 > buf.size as u64
            || f.pitches[0] < f.width * wide(f.pixel_format)
        {
            return no(EINVAL, "the buffer is too small for this picture");
        }
        let id = self.new_id();
        self.fbs.insert(
            id,
            Arc::new(Fb {
                w: f.width,
                h: f.height,
                format: f.pixel_format,
                modifier,
                pitch: f.pitches[0],
                offset: f.offsets[0],
                colours: (f.offsets[1], f.pitches[1]),
                buf,
                sent: false.into(),
            }),
        );
        Ok(id)
    }

    pub(super) fn remove_fb(&mut self, id: u32, off: bool) -> Result<(), Refused> {
        match self.fbs.remove(&id) {
            None => return no(ENOENT, "no such picture"),
            Some(f) if !f.sent.load(SeqCst) => self.count("PICTURES MADE AND THROWN AWAY UNSEEN"),
            _ => {}
        }
        let on: Vec<(u32, u32, u32)> = self
            .p
            .all(Kind::Plane)
            .filter(|p| self.val(&self.now, p.id, "FB_ID") == id as u64)
            .map(|p| (p.id, p.sort, self.val(&self.now, p.id, "CRTC_ID") as u32))
            .collect();
        if off && !on.is_empty() {
            // Removing a framebuffer disables the planes that show it, and turns the screen off with its primary plane.
            self.count("PICTURE TAKEN AWAY WHILE ON THE SCREEN");
            for (plane, sort, crtc) in on {
                for n in ["FB_ID", "CRTC_ID"] {
                    let p = self.p.find(plane, n).unwrap();
                    self.now.insert((plane, p), 0);
                }
                if let (1, Some(p)) = (sort, self.p.find(crtc, "ACTIVE")) {
                    self.now.insert((crtc, p), 0);
                }
                let state = self.now.clone();
                let pipe = self.pipes.get_mut(&crtc).unwrap();
                pipe.shown = state;
                pipe.fbs.retain(|f| f.0 != plane);
                pipe.looks.retain(|f| f.0 != plane);
            }
        }
        Ok(())
    }
}
