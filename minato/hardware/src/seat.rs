//! The seat (libseat) and the device events (udev) that go with a stand-in. Orders can switch
//! the console, plug in screens and put the computer to sleep.

use crate::{
    card::{Desk, desk, desks},
    node, open_card, real,
};
use libc::{c_char, c_int, c_void};
use std::ffi::{CStr, CString};
use std::sync::Mutex;
use std::sync::atomic::{AtomicI32, AtomicI64, AtomicUsize, Ordering::SeqCst};

type Told = Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>;
/// enable and disable, and what the program wants to be given with them
static SEAT: Mutex<(usize, usize, usize)> = Mutex::new((0, 0, 0));
static BELL: AtomicI32 = AtomicI32::new(-1);
static UDEV: AtomicI32 = AtomicI32::new(-1);
static WAITING: Mutex<Vec<bool>> = Mutex::new(Vec::new());
/// The cards the program has open: the seat's number for each, the card, and how many files it has had (`Desk::files`).
static TAKEN: Mutex<Vec<(c_int, u32, usize)>> = Mutex::new(Vec::new());
/// Seconds the computer is said to have slept.
static SLEPT: AtomicI64 = AtomicI64::new(0);
const SELF: *mut c_void = 0x5ea7 as *mut c_void;

fn ring(fd: &AtomicI32) {
    // SAFETY: a file of our own.
    unsafe { libc::write(fd.load(SeqCst), (&1u64 as *const u64).cast(), 8) };
}
pub fn away() {
    WAITING.lock().unwrap().push(false);
    ring(&BELL);
}
pub fn back() {
    WAITING.lock().unwrap().push(true);
    ring(&BELL);
}
pub fn news() {
    ring(&UDEV);
}
pub fn slept(seconds: i64) {
    SLEPT.fetch_add(seconds, SeqCst);
}

/// # Safety
/// As in time.h.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn clock_gettime(which: libc::clockid_t, t: *mut libc::timespec) -> c_int {
    unsafe {
        let f = real!(clock_gettime(libc::clockid_t, *mut libc::timespec) -> c_int);
        let r = f(which, t);
        if r == 0 && which == libc::CLOCK_BOOTTIME {
            (*t).tv_sec += SLEPT.load(SeqCst);
        }
        r
    }
}

#[repr(C)]
pub struct Listener(Told, Told);

/// # Safety
/// As in libseat.h, here and below.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libseat_open_seat(l: *const Listener, data: *mut c_void) -> *mut c_void {
    unsafe {
        if desk().is_none() {
            return real!(libseat_open_seat(*const Listener, *mut c_void) -> *mut c_void)(l, data);
        }
        *SEAT.lock().unwrap() = ((*l).0.map_or(0, |f| f as usize), (*l).1.map_or(0, |f| f as usize), data as usize);
        BELL.store(libc::eventfd(0, libc::EFD_CLOEXEC | libc::EFD_NONBLOCK), SeqCst);
        back();
        SELF
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libseat_close_seat(s: *mut c_void) -> c_int {
    unsafe { if s == SELF { 0 } else { real!(libseat_close_seat(*mut c_void) -> c_int)(s) } }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libseat_disable_seat(s: *mut c_void) -> c_int {
    unsafe {
        if s != SELF {
            return real!(libseat_disable_seat(*mut c_void) -> c_int)(s);
        }
        desks().iter().for_each(|d| d.card.lock().unwrap().hand_over(false));
        desks()[0].card.lock().unwrap().say("the console was changed, and Minato agreed");
        0
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libseat_open_device(s: *mut c_void, path: *const c_char, fd: *mut c_int) -> c_int {
    unsafe {
        if s != SELF {
            return real!(libseat_open_device(*mut c_void, *const c_char, *mut c_int) -> c_int)(s, path, fd);
        }
        let fail = |e: c_int| {
            *libc::__errno_location() = e;
            -1
        };
        let Some((d, _)) = node(path) else { return fail(libc::ENOENT) };
        // logind gives a card out once and wants it back first ("Device already taken"); one that was
        // pulled out is free again
        let which = (d.number, d.files.read().unwrap().len());
        let mut taken = TAKEN.lock().unwrap();
        if taken.iter().any(|t| (t.1, t.2) == which) {
            d.card.lock().unwrap().say("REFUSED: it is still open");
            return fail(libc::EBUSY);
        }
        let opened = open_card(d);
        if opened < 0 {
            return fail(-opened);
        }
        *fd = opened;
        let id = taken.iter().map(|t| t.0).max().unwrap_or(0) + 1;
        taken.push((id, which.0, which.1));
        id
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libseat_close_device(s: *mut c_void, id: c_int) -> c_int {
    unsafe {
        if s != SELF {
            return real!(libseat_close_device(*mut c_void, c_int) -> c_int)(s, id);
        }
        TAKEN.lock().unwrap().retain(|t| t.0 != id);
        0
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libseat_seat_name(s: *mut c_void) -> *const c_char {
    unsafe { if s == SELF { c"seat0".as_ptr() } else { real!(libseat_seat_name(*mut c_void) -> *const c_char)(s) } }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libseat_switch_session(s: *mut c_void, n: c_int) -> c_int {
    unsafe {
        if s != SELF {
            return real!(libseat_switch_session(*mut c_void, c_int) -> c_int)(s, n);
        }
        away();
        0
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libseat_get_fd(s: *mut c_void) -> c_int {
    unsafe { if s == SELF { BELL.load(SeqCst) } else { real!(libseat_get_fd(*mut c_void) -> c_int)(s) } }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn libseat_dispatch(s: *mut c_void, wait: c_int) -> c_int {
    unsafe {
        if s != SELF {
            return real!(libseat_dispatch(*mut c_void, c_int) -> c_int)(s, wait);
        }
        let mut n = 0u64;
        libc::read(BELL.load(SeqCst), (&mut n as *mut u64).cast(), 8);
        let list = std::mem::take(&mut *WAITING.lock().unwrap());
        let (on, off, data) = *SEAT.lock().unwrap();
        for ours in &list {
            // what libseat was given, called as it calls it
            let f = if *ours { on } else { off };
            if f != 0 {
                std::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void, *mut c_void)>(f)(
                    SELF,
                    data as *mut c_void,
                )
            }
        }
        list.len() as c_int
    }
}

// udev: the stand-ins in the list of graphics cards, and their changes.

static DRM_LISTS: Mutex<Vec<usize>> = Mutex::new(Vec::new());
/// the monitor that asked for graphics cards, and why it is told of one
static MONITOR: AtomicUsize = AtomicUsize::new(0);
static ACTION: Mutex<&CStr> = Mutex::new(c"change");

/// What the program holds in the place of udev's own things: a card, the PCI device it is on, or
/// its line in a list. The number says which card.
#[derive(Clone, Copy, PartialEq)]
enum Thing {
    Device,
    Pci,
    Entry,
}
use Thing::*;
fn thing(t: Thing, n: usize) -> *mut c_void {
    (0xca4d00 + n * 4 + t as usize) as *mut c_void
}
fn what(p: *mut c_void) -> Option<(Thing, &'static Desk)> {
    let n = (p as usize).checked_sub(0xca4d00)?;
    Some(([Device, Pci, Entry].into_iter().nth(n % 4)?, desks().get(n / 4)?))
}
fn device(p: *mut c_void) -> Option<&'static Desk> {
    what(p).filter(|w| w.0 != Entry).map(|w| w.1)
}
/// The line of the first card from number `from` on that is plugged in; udev goes by name.
fn entry(from: u32) -> *mut c_void {
    let next = desks()
        .iter()
        .enumerate()
        .filter(|(_, d)| d.number >= from && d.here.load(SeqCst))
        .min_by_key(|(_, d)| d.number);
    next.map_or(std::ptr::null_mut(), |(n, _)| thing(Entry, n))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn udev_enumerate_add_match_subsystem(e: *mut c_void, s: *const c_char) -> c_int {
    unsafe {
        if desk().is_some() && CStr::from_ptr(s) == c"drm" {
            DRM_LISTS.lock().unwrap().push(e as usize)
        }
        real!(udev_enumerate_add_match_subsystem(*mut c_void, *const c_char) -> c_int)(e, s)
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn udev_enumerate_unref(e: *mut c_void) -> *mut c_void {
    unsafe {
        let r = real!(udev_enumerate_unref(*mut c_void) -> *mut c_void)(e);
        if r.is_null() {
            DRM_LISTS.lock().unwrap().retain(|l| *l != e as usize)
        }
        r
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn udev_enumerate_get_list_entry(e: *mut c_void) -> *mut c_void {
    unsafe {
        if DRM_LISTS.lock().unwrap().contains(&(e as usize)) {
            return entry(0);
        }
        real!(udev_enumerate_get_list_entry(*mut c_void) -> *mut c_void)(e)
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn udev_monitor_filter_add_match_subsystem_devtype(
    m: *mut c_void,
    s: *const c_char,
    t: *const c_char,
) -> c_int {
    unsafe {
        if desk().is_some() && CStr::from_ptr(s) == c"drm" {
            MONITOR.store(m as usize, SeqCst);
            UDEV.store(libc::eventfd(0, libc::EFD_CLOEXEC | libc::EFD_NONBLOCK), SeqCst);
        }
        real!(udev_monitor_filter_add_match_subsystem_devtype(*mut c_void, *const c_char, *const c_char) -> c_int)(
            m, s, t,
        )
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn udev_monitor_get_fd(m: *mut c_void) -> c_int {
    unsafe {
        if m as usize == MONITOR.load(SeqCst) && !m.is_null() {
            return UDEV.load(SeqCst);
        }
        real!(udev_monitor_get_fd(*mut c_void) -> c_int)(m)
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn udev_monitor_receive_device(m: *mut c_void) -> *mut c_void {
    unsafe {
        if m as usize != MONITOR.load(SeqCst) || m.is_null() {
            return real!(udev_monitor_receive_device(*mut c_void) -> *mut c_void)(m);
        }
        let mut n = 0u64;
        libc::read(UDEV.load(SeqCst), (&mut n as *mut u64).cast(), 8);
        for (n, d) in desks().iter().enumerate() {
            if let Some(what) = d.card.lock().unwrap().news.pop_front() {
                *ACTION.lock().unwrap() = match what {
                    "remove" => c"remove",
                    "add" => c"add",
                    _ => c"change",
                };
                return thing(Device, n);
            }
        }
        std::ptr::null_mut()
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn udev_device_new_from_syspath(u: *mut c_void, p: *const c_char) -> *mut c_void {
    unsafe {
        if let Some(n) = desks().iter().position(|d| d.places.sys.as_c_str() == CStr::from_ptr(p)) {
            return thing(Device, n);
        }
        real!(udev_device_new_from_syspath(*mut c_void, *const c_char) -> *mut c_void)(u, p)
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn udev_device_get_devnum(d: *mut c_void) -> libc::dev_t {
    unsafe {
        if let Some(o) = device(d) {
            libc::makedev(226, o.number)
        } else {
            real!(udev_device_get_devnum(*mut c_void) -> libc::dev_t)(d)
        }
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn udev_device_get_property_value(d: *mut c_void, n: *const c_char) -> *const c_char {
    unsafe {
        if device(d).is_some() {
            return if CStr::from_ptr(n) == c"ACTION" { udev_device_get_action(d) } else { std::ptr::null() };
        }
        real!(udev_device_get_property_value(*mut c_void, *const c_char) -> *const c_char)(d, n)
    }
}
/// The kernel's tests ask for all there is. This device has nothing to list.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn udev_device_get_properties_list_entry(d: *mut c_void) -> *mut c_void {
    unsafe {
        if device(d).is_some() {
            std::ptr::null_mut()
        } else {
            real!(udev_device_get_properties_list_entry(*mut c_void) -> *mut c_void)(d)
        }
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn udev_device_get_sysattr_list_entry(d: *mut c_void) -> *mut c_void {
    unsafe {
        if device(d).is_some() {
            std::ptr::null_mut()
        } else {
            real!(udev_device_get_sysattr_list_entry(*mut c_void) -> *mut c_void)(d)
        }
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn udev_device_get_sysattr_value(d: *mut c_void, n: *const c_char) -> *const c_char {
    unsafe {
        if let Some((Device, _)) = what(d).filter(|w| w.1.boot_display && CStr::from_ptr(n) == c"boot_display") {
            return c"1".as_ptr();
        }
        if let Some((t, o)) = what(d) {
            o.boot.filter(|_| t == Pci && CStr::from_ptr(n) == c"boot_vga").map_or(std::ptr::null(), CStr::as_ptr)
        } else {
            real!(udev_device_get_sysattr_value(*mut c_void, *const c_char) -> *const c_char)(d, n)
        }
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn udev_device_get_parent_with_subsystem_devtype(
    d: *mut c_void,
    s: *const c_char,
    t: *const c_char,
) -> *mut c_void {
    unsafe {
        if let Some((t, o)) = what(d) {
            // only a card that says something of boot_vga has a PCI device to say it
            let pci = t == Device && o.boot.is_some() && CStr::from_ptr(s) == c"pci";
            return if pci { d.byte_add(Pci as usize - Device as usize) } else { std::ptr::null_mut() };
        }
        real!(udev_device_get_parent_with_subsystem_devtype(*mut c_void, *const c_char, *const c_char) -> *mut c_void)(
            d, s, t,
        )
    }
}
/// Calls that only ask one of our things one thing: what it says.
macro_rules! asked {
    ($($name:ident = |$d:ident, $o:ident| $answer:expr;)*) => { $(
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name($d: *mut c_void) -> *const c_char { unsafe {
            if let Some((_, $o)) = what($d) { let _ = $o; let a: *const c_char = $answer; return a }
            real!($name(*mut c_void) -> *const c_char)($d)
        }}
    )* };
}
asked! {
    udev_list_entry_get_name = |d, o| o.places.sys.as_ptr();
    udev_list_entry_get_value = |d, o| std::ptr::null();
    udev_list_entry_get_next = |d, o| entry(o.number + 1).cast();
    udev_device_ref = |d, o| d.cast();
    udev_device_unref = |d, o| std::ptr::null();
    udev_device_get_parent = |d, o| std::ptr::null();
    udev_device_get_syspath = |d, o| o.places.sys.as_ptr();
    udev_device_get_devnode = |d, o| o.places.node.as_ptr();
    udev_device_get_sysname = |d, o| o.places.name.as_ptr();
    udev_device_get_subsystem = |d, o| c"drm".as_ptr();
    udev_device_get_devtype = |d, o| c"drm_minor".as_ptr();
    udev_device_get_driver = |d, o| std::ptr::null();
    udev_device_get_action = |d, o| ACTION.lock().unwrap().as_ptr();
}
