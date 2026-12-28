//! The drawing side. Mesa's software driver draws into linear buffers. The program is told that
//! they have the modifiers of the real card, so that it chooses and passes on modifiers, and counts
//! memory planes, as it would there.

use crate::card::{DRAWS_ON, desk, desks, parts, yuv};
use crate::{inode, real};
use libc::{c_char, c_int, c_void};
use std::collections::HashMap;
use std::ffi::{CStr, CString};
use std::sync::Mutex;

static BOS: Mutex<Option<HashMap<usize, u64>>> = Mutex::new(None);
static REAL: Mutex<Option<HashMap<String, usize>>> = Mutex::new(None);
static MADE: Mutex<Option<HashMap<u64, u64>>> = Mutex::new(None);

/// # Safety
/// As in gbm.h. The card whose file this is, is the one that is drawn on from now on.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gbm_create_device(fd: c_int) -> *mut c_void {
    unsafe {
        if let Some(n) = crate::card_of(fd).and_then(|(d, _)| desks().iter().position(|o| std::ptr::eq(o, d))) {
            DRAWS_ON.store(n, std::sync::atomic::Ordering::SeqCst)
        }
        real!(gbm_create_device(c_int) -> *mut c_void)(fd)
    }
}
fn layout(bo: *mut c_void) -> Option<u64> {
    BOS.lock().unwrap().as_ref()?.get(&(bo as usize)).copied()
}
unsafe fn create(g: *mut c_void, w: u32, h: u32, f: u32, mods: *const u64, n: u32, flags: u32) -> *mut c_void {
    unsafe {
        let make =
            real!(gbm_bo_create_with_modifiers2(*mut c_void, u32, u32, u32, *const u64, u32, u32) -> *mut c_void);
        let Some(d) = desk().filter(|_| !mods.is_null() && n > 0) else { return make(g, w, h, f, mods, n, flags) };
        let wanted = std::slice::from_raw_parts(mods, n as usize);
        let can = d.card.lock().unwrap().p.drawn(f);
        // the first of the card's own modifiers that the program accepts; linear only if none of them fits
        let Some(m) = can
            .iter()
            .filter(|m| **m != 0)
            .chain([&0])
            .find(|m| wanted.contains(m) || **m == 0 && wanted.contains(&0xff_ffff_ffff_ffff))
            .copied()
        else {
            *libc::__errno_location() = libc::EINVAL;
            return std::ptr::null_mut();
        };
        let bo = make(g, w, h, f, &0u64, 1, flags);
        if !bo.is_null() {
            BOS.lock().unwrap().get_or_insert_default().insert(bo as usize, m);
            let fd = real!(gbm_bo_get_fd(*mut c_void) -> c_int)(bo);
            MADE.lock().unwrap().get_or_insert_default().insert(inode(fd), m);
            libc::close(fd);
        }
        bo
    }
}

/// # Safety
/// As in gbm.h, here and below.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gbm_bo_create_with_modifiers2(
    g: *mut c_void,
    w: u32,
    h: u32,
    f: u32,
    m: *const u64,
    n: u32,
    flags: u32,
) -> *mut c_void {
    unsafe { create(g, w, h, f, m, n, flags) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gbm_bo_create_with_modifiers(
    g: *mut c_void,
    w: u32,
    h: u32,
    f: u32,
    m: *const u64,
    n: u32,
) -> *mut c_void {
    unsafe {
        // 1: to be shown
        create(g, w, h, f, m, n, 1)
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gbm_bo_destroy(bo: *mut c_void) {
    unsafe {
        if let Some(b) = BOS.lock().unwrap().as_mut() {
            b.remove(&(bo as usize));
        }
        real!(gbm_bo_destroy(*mut c_void) -> ())(bo)
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gbm_bo_get_modifier(bo: *mut c_void) -> u64 {
    unsafe { layout(bo).unwrap_or_else(|| real!(gbm_bo_get_modifier(*mut c_void) -> u64)(bo)) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gbm_bo_get_plane_count(bo: *mut c_void) -> c_int {
    unsafe { layout(bo).map(parts).unwrap_or_else(|| real!(gbm_bo_get_plane_count(*mut c_void) -> c_int)(bo)) }
}
/// What is asked about one memory plane of a buffer: all are in the same memory here.
macro_rules! of_part {
    ($($name:ident -> $r:ty;)*) => { $(
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name(bo: *mut c_void, part: c_int) -> $r { unsafe {
            real!($name(*mut c_void, c_int) -> $r)(bo, if layout(bo).is_some() { 0 } else { part })
        }}
    )* };
}
of_part! {
    gbm_bo_get_handle_for_plane -> u64;
    gbm_bo_get_fd_for_plane -> c_int;
    gbm_bo_get_stride_for_plane -> u32;
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gbm_bo_get_offset(bo: *mut c_void, part: c_int) -> u32 {
    unsafe {
        if layout(bo).is_some() {
            return part as u32 * 4096;
        }
        real!(gbm_bo_get_offset(*mut c_void, c_int) -> u32)(bo, part)
    }
}

/// Our function in place of the one that EGL or OpenGL returned, for the few that matter.
pub fn instead(name: &CStr, found: *mut c_void) -> *mut c_void {
    let Ok(n) = name.to_str() else { return found };
    let ours = match n {
        "eglGetProcAddress" => proc as *mut c_void,
        "eglQueryDmaBufModifiersEXT" => layouts as *mut c_void,
        "eglCreateImageKHR" => image_khr as *mut c_void,
        "eglCreateImage" => image as *mut c_void,
        "eglCreateContext" => context as *mut c_void,
        "eglMakeCurrent" => current as *mut c_void,
        "eglGetError" => error as *mut c_void,
        "glGetGraphicsResetStatus" | "glGetGraphicsResetStatusEXT" | "glGetGraphicsResetStatusKHR" => {
            reset as *mut c_void
        }
        _ => return found,
    };
    REAL.lock()
        .unwrap()
        .get_or_insert_default()
        .entry(
            n.trim_end_matches("KHR").trim_end_matches("EXT").to_string()
                + if n == "eglCreateImageKHR" { "KHR" } else { "" },
        )
        .or_insert(found as usize);
    ours
}
fn egl(name: &str) -> usize {
    REAL.lock().unwrap().as_ref().and_then(|r| r.get(name).copied()).expect("a function that was asked for before")
}
unsafe extern "C" fn proc(name: *const c_char) -> *mut c_void {
    unsafe {
        let found =
            std::mem::transmute::<usize, extern "C" fn(*const c_char) -> *mut c_void>(egl("eglGetProcAddress"))(name);
        if found.is_null() { found } else { instead(CStr::from_ptr(name), found) }
    }
}
/// Contexts, and how often the driver had been reset when each was made. A reset loses the contexts
/// that existed; one made afterwards works, as with a real card.
static CONTEXTS: Mutex<Option<HashMap<usize, u32>>> = Mutex::new(None);
thread_local! {
    static CURRENT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static REFUSED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
fn resets() -> u32 {
    desk().map_or(0, |d| d.card.lock().unwrap().lost)
}
fn lost(context: usize) -> bool {
    context != 0 && CONTEXTS.lock().unwrap().as_ref().and_then(|c| c.get(&context).copied()).unwrap_or(0) < resets()
}
unsafe extern "C" fn context(
    d: *mut c_void,
    config: *mut c_void,
    share: *mut c_void,
    list: *const c_int,
) -> *mut c_void {
    unsafe {
        let made = std::mem::transmute::<
            usize,
            extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *const c_int) -> *mut c_void,
        >(egl("eglCreateContext"))(d, config, share, list);
        let n = resets();
        if !made.is_null() {
            CONTEXTS.lock().unwrap().get_or_insert_default().insert(made as usize, n);
        }
        made
    }
}
unsafe extern "C" fn reset() -> u32 {
    unsafe {
        // GL_GUILTY_CONTEXT_RESET
        if lost(CURRENT.get()) {
            0x8253
        } else {
            std::mem::transmute::<usize, extern "C" fn() -> u32>(egl("glGetGraphicsResetStatus"))()
        }
    }
}
unsafe extern "C" fn current(d: *mut c_void, a: *mut c_void, b: *mut c_void, c: *mut c_void) -> u32 {
    unsafe {
        if lost(c as usize) {
            REFUSED.set(true);
            return 0;
        }
        let ok = std::mem::transmute::<usize, extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *mut c_void) -> u32>(
            egl("eglMakeCurrent"),
        )(d, a, b, c);
        if ok != 0 {
            CURRENT.set(c as usize)
        }
        ok
    }
}
unsafe extern "C" fn error() -> c_int {
    unsafe {
        // EGL_CONTEXT_LOST
        if REFUSED.take() {
            return 0x300e;
        }
        std::mem::transmute::<usize, extern "C" fn() -> c_int>(egl("eglGetError"))()
    }
}
unsafe extern "C" fn layouts(
    d: *mut c_void,
    format: c_int,
    room: c_int,
    mods: *mut u64,
    outside: *mut u32,
    n: *mut c_int,
) -> u32 {
    unsafe {
        let own = desk().map(|d| d.card.lock().unwrap().p.drawn(format as u32)).unwrap_or_default();
        if own.is_empty() {
            type F = extern "C" fn(*mut c_void, c_int, c_int, *mut u64, *mut u32, *mut c_int) -> u32;
            return std::mem::transmute::<usize, F>(egl("eglQueryDmaBufModifiers"))(d, format, room, mods, outside, n);
        }
        if room > 0 && !mods.is_null() {
            for (i, m) in own.iter().take(room as usize).enumerate() {
                *mods.add(i) = *m;
                // a YUV buffer can only be sampled as an external texture: Mesa, dri2_query_dma_buf_modifiers
                if !outside.is_null() {
                    *outside.add(i) = yuv(format as u32) as u32
                }
            }
            *n = own.len().min(room as usize) as c_int;
        } else {
            *n = own.len() as c_int;
        }
        1
    }
}

/// The same buffer as linear, which is how it really lies in memory.
fn plainly(list: Vec<i64>) -> Vec<i64> {
    // 0x3272: the first plane's file; 0x3443, 0x3444: its modifier, low and high half
    let find = |k: i64| list.chunks(2).find(|c| c[0] == k).map(|c| c[1]);
    let (Some(fd), Some(low), Some(high)) = (find(0x3272), find(0x3443), find(0x3444)) else { return list };
    let given = (high as u32 as u64) << 32 | low as u32 as u64;
    let made = MADE.lock().unwrap().as_ref().and_then(|m| m.get(&inode(fd as c_int)).copied());
    let Some(made) = made else { return list };
    if made != given
        && let Some(d) = desk()
    {
        d.card.lock().unwrap().count("A BUFFER TAKEN FOR ANOTHER LAYOUT THAN IT HAS")
    }
    list.chunks(2)
        .filter(|c| {
            c.len() == 2
                && !(0x3275..=0x327a).contains(&c[0])
                && !(0x3440..=0x3442).contains(&c[0])
                && !(0x3445..=0x344a).contains(&c[0])
        })
        .flat_map(|c| [c[0], if (0x3443..=0x3444).contains(&c[0]) { 0 } else { c[1] }])
        .collect()
}
unsafe fn list<T: Copy + Into<i64>>(a: *const T) -> Vec<i64> {
    unsafe {
        if a.is_null() {
            return vec![];
        }
        let mut v = vec![];
        while v.len() < 200 {
            let k: i64 = (*a.add(v.len())).into();
            // EGL_NONE
            if k == 0x3038 {
                break;
            }
            v.extend([k, (*a.add(v.len() + 1)).into()]);
        }
        v
    }
}
unsafe extern "C" fn image_khr(
    d: *mut c_void,
    c: *mut c_void,
    kind: u32,
    b: *mut c_void,
    a: *const i32,
) -> *mut c_void {
    unsafe {
        let mut l: Vec<i32> =
            if kind == 0x3270 { plainly(list(a)) } else { list(a) }.into_iter().map(|v| v as i32).collect();
        l.push(0x3038);
        std::mem::transmute::<usize, extern "C" fn(*mut c_void, *mut c_void, u32, *mut c_void, *const i32) -> *mut c_void>(
            egl("eglCreateImageKHR"),
        )(d, c, kind, b, l.as_ptr())
    }
}
unsafe extern "C" fn image(d: *mut c_void, c: *mut c_void, kind: u32, b: *mut c_void, a: *const i64) -> *mut c_void {
    unsafe {
        let mut l = if kind == 0x3270 { plainly(list(a)) } else { list(a) };
        l.push(0x3038);
        std::mem::transmute::<usize, extern "C" fn(*mut c_void, *mut c_void, u32, *mut c_void, *const i64) -> *mut c_void>(
            egl("eglCreateImage"),
        )(d, c, kind, b, l.as_ptr())
    }
}
