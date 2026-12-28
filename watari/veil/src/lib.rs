//! Hyprland's first picture is an empty buffer: a black screen for about a tenth of a second,
//! in the middle of a move from another desktop. Watari's picture is on the graphics card at
//! that moment, and nothing but that first picture takes it away.
//!
//! So Watari loads this library into Hyprland, and only there. What starts Hyprland, such as a
//! script around it, passes it on; what Hyprland starts does not get it. It looks at one single call to
//! the kernel, the one that shows a picture on a screen (DRM_IOCTL_MODE_ATOMIC). Until Watari's
//! picture also lies over the new desktop, the screen's buffer in that call is replaced by the
//! one that is on the screen already. Hyprland starts, sets its screens up and draws as it
//! always does; what it draws is simply seen a moment later.
//!
//! The pointer has a layer of its own. It is in Watari's picture already, and Hyprland would put a second one in
//! the middle of the screen, so that layer stays off for as long. It comes with Hyprland's first own picture,
//! as Hyprland last asked for it.
//!
//! `WATARI_VEIL` names a file. Once Watari deletes it, or after `LONGEST` ms, every call goes
//! through unchanged. If the card refuses the exchange, for example because Hyprland uses
//! another mode, the call is made again as Hyprland meant it.

use std::ffi::{c_int, c_ulong, c_void};
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::{Duration, Instant};

/// Watari frees its picture a second and a half after the desktop is there, which is later.
const LONGEST: u64 = 1200;

#[repr(C)]
#[derive(Clone, Copy)]
struct Atomic {
    flags: u32,
    count: u32,
    objects: u64,
    /// How many properties each object has here.
    counts: u64,
    properties: u64,
    values: u64,
    reserved: u64,
    user: u64,
}
#[repr(C)]
struct Properties {
    ids: u64,
    values: u64,
    count: u32,
    object: u32,
    kind: u32,
}
#[repr(C)]
struct Property {
    values: u64,
    names: u64,
    id: u32,
    flags: u32,
    name: [u8; 32],
    counts: [u32; 2],
}
const fn both<T>(n: c_ulong) -> c_ulong {
    3 << 30 | (size_of::<T>() as c_ulong) << 16 | 0x6400 | n
}
const ATOMIC: c_ulong = both::<Atomic>(0xbc);
const ONLY_A_TEST: u32 = 0x100;
const A_PLANE: u32 = 0xeeee_eeee;
const PRIMARY: u64 = 1;
const POINTER: u64 = 2;

/// The layer of the card that a whole screen's picture is on.
struct Plane {
    id: u32,
    /// Its properties: the buffer, and which parts of that are new.
    buffer: u32,
    damage: Option<u32>,
    /// And the screen it is on.
    screen: Option<u32>,
    /// Watari's picture, which was on it before Hyprland's first call.
    held: u64,
    /// Whether the picture has been kept on it since.
    kept: bool,
}
/// The layer that only the pointer is on.
struct Pointer {
    id: u32,
    /// Its properties: the buffer, the screen, and all that say what is shown where.
    buffer: u32,
    screen: u32,
    place: Vec<u32>,
    /// What Hyprland last asked for, and did not get.
    meant: Vec<(u32, u64)>,
}
impl Pointer {
    /// Notes what is asked for it, and asks for nothing to be shown instead.
    fn hide(&mut self, properties: &[u32], values: &mut [u64]) {
        for (id, value) in properties.iter().zip(values) {
            if self.place.contains(id) {
                self.meant.retain(|m| m.0 != *id);
                self.meant.push((*id, *value));
            }
            if [self.buffer, self.screen].contains(id) {
                *value = 0;
            }
        }
    }
    /// The screen it was to be on.
    fn on(&self) -> Option<u64> {
        self.meant.iter().find(|m| m.0 == self.screen).map(|m| m.1).filter(|s| *s != 0)
    }
}
enum Layer {
    Picture(Plane),
    Pointer(Pointer),
}
/// What a call asks for: the objects, how many properties each has, and those with their values.
#[derive(Clone, Default, PartialEq, Debug)]
struct Wish {
    objects: Vec<u32>,
    counts: Vec<u32>,
    properties: Vec<u32>,
    values: Vec<u64>,
}
impl Wish {
    /// With these pointers in front: what the call itself says of them comes later, and counts.
    fn with(mut self, pointers: &[&Pointer]) -> Wish {
        for p in pointers {
            self.objects.insert(0, p.id);
            self.counts.insert(0, p.meant.len() as u32);
            self.properties.splice(0..0, p.meant.iter().map(|m| m.0));
            self.values.splice(0..0, p.meant.iter().map(|m| m.1));
        }
        self
    }
    fn make(&self, fd: c_int, mut asked: Atomic) -> c_int {
        asked.count = self.objects.len() as u32;
        (asked.objects, asked.counts) = (self.objects.as_ptr() as u64, self.counts.as_ptr() as u64);
        (asked.properties, asked.values) = (self.properties.as_ptr() as u64, self.values.as_ptr() as u64);
        if call(fd, ATOMIC, &mut asked) == 0 { 0 } else { error() }
    }
}
struct Veil {
    file: PathBuf,
    longest: Duration,
    planes: Vec<Plane>,
    pointers: Vec<Pointer>,
    others: Vec<u32>,
    since: Option<Instant>,
    times: u32,
}
/// False in every program but Hyprland, and there once the picture has been let go.
static UP: AtomicBool = AtomicBool::new(false);
static VEIL: Mutex<Option<Veil>> = Mutex::new(None);

fn call<T>(fd: c_int, what: c_ulong, with: *mut T) -> c_int {
    unsafe { libc::syscall(libc::SYS_ioctl, fd, what, with) as c_int }
}
fn error() -> c_int {
    std::io::Error::last_os_error().raw_os_error().unwrap_or(0)
}

/// Takes the place of the C library's `ioctl` in the program.
///
/// # Safety
/// As the kernel's: what `with` has to be depends on `what`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ioctl(fd: c_int, what: c_ulong, with: *mut c_void) -> c_int {
    // Some programs pass the number as a signed one.
    if what as u32 == ATOMIC as u32
        && UP.load(SeqCst)
        && !with.is_null()
        && let Ok(mut veil) = VEIL.lock()
        && let Some(v) = veil.as_mut()
    {
        let (said, over) = v.show(fd, unsafe { *(with as *const Atomic) });
        if let Some(why) = over {
            UP.store(false, SeqCst);
            eprintln!(
                "watari: the picture stayed on the card for {} frames and {} ms, until {why}",
                v.times,
                v.since.map_or(0, |s| s.elapsed().as_millis())
            );
            *veil = None;
        }
        if said != 0 {
            unsafe { *libc::__errno_location() = said };
            return -1;
        }
        return 0;
    }
    call(fd, what, with)
}

impl Veil {
    /// Returns the error, or 0, and why this was the last call that needed it.
    fn show(&mut self, fd: c_int, asked: Atomic) -> (c_int, Option<&'static str>) {
        let make = |mut a: Atomic, values: &[u64]| {
            a.values = values.as_ptr() as u64;
            if call(fd, ATOMIC, &mut a) == 0 { 0 } else { error() }
        };
        // Safe: the kernel reads as much from there.
        let numbers = |at: u64, n: usize| {
            if n == 0 { &[][..] } else { unsafe { std::slice::from_raw_parts(at as *const u32, n) } }
        };
        let objects = numbers(asked.objects, asked.count as usize);
        let counts = numbers(asked.counts, asked.count as usize);
        let all = counts.iter().sum::<u32>() as usize;
        let properties = numbers(asked.properties, all);
        let meant: Vec<u64> = if all == 0 {
            vec![]
        } else {
            unsafe { std::slice::from_raw_parts(asked.values as *const u64, all) }.to_vec()
        };
        // Whether Hyprland's own buffers would do is for the card to say.
        if asked.flags & ONLY_A_TEST != 0 {
            return (make(asked, &meant), None);
        }
        let late = self.since.is_some_and(|s| s.elapsed() > self.longest);
        let lifted = late || !self.file.exists();
        let (mut values, mut at, mut here) = (meant.clone(), 0, vec![]);
        let mut screens: Vec<u64> = objects.iter().map(|o| *o as u64).collect();
        for (object, n) in objects.iter().zip(counts) {
            let its = at..at + *n as usize;
            at = its.end;
            let Some(nth) = self.plane(fd, *object) else {
                if let Some(p) = self.pointers.iter_mut().find(|p| p.id == *object && !lifted) {
                    p.hide(&properties[its.clone()], &mut values[its]);
                }
                continue;
            };
            let p = &self.planes[nth];
            let place = |id: u32| its.clone().find(|i| properties[*i] == id);
            screens.extend(p.screen.and_then(place).map(|i| values[i]));
            let Some(buffer) = place(p.buffer).filter(|i| values[*i] != 0 && p.held != 0) else { continue };
            if !lifted {
                values[buffer] = p.held;
            }
            // Only the parts that are new are copied to some screens, and those are the parts since
            // Hyprland's last picture, which nobody saw. 0 stands for all of it.
            if let Some(damage) = p.damage.and_then(place).filter(|_| !lifted || p.kept) {
                values[damage] = 0;
            }
            here.push(nth);
        }
        // The same with the pointers that were kept off these screens, if there are any.
        let with_pointers = |values: &[u64]| {
            let on: Vec<_> = self.pointers.iter().filter(|p| p.on().is_some_and(|s| screens.contains(&s))).collect();
            if on.is_empty() {
                return make(asked, values);
            }
            let wish = Wish {
                objects: objects.to_vec(),
                counts: counts.to_vec(),
                properties: properties.to_vec(),
                values: values.to_vec(),
            };
            match wish.with(&on).make(fd, asked) {
                said @ (0 | libc::EBUSY | libc::EINTR | libc::EAGAIN) => said,
                // Its picture may be gone by now. Then it comes back when the mouse is moved.
                _ => make(asked, values),
            }
        };
        let said = if lifted { with_pointers(&values) } else { make(asked, &values) };
        if lifted {
            if said == 0 {
                self.pointers
                    .iter_mut()
                    .filter(|p| p.on().is_some_and(|s| screens.contains(&s)))
                    .for_each(|p| p.meant.clear());
                here.iter().for_each(|p| self.planes[*p].kept = false);
            }
            let over = self.planes.iter().all(|p| !p.kept).then_some(if late {
                "it took too long"
            } else {
                "Watari's own lay over the desktop"
            });
            return (said, over);
        }
        if here.is_empty() || matches!(said, libc::EBUSY | libc::EINTR | libc::EAGAIN) {
            return (said, None);
        }
        if said != 0 {
            return (with_pointers(&meant), Some("the card refused it"));
        }
        self.since.get_or_insert_with(Instant::now);
        self.times += 1;
        here.iter().for_each(|p| self.planes[*p].kept = true);
        (0, None)
    }
    /// Which of the planes this is, if it is one with a whole screen's picture.
    fn plane(&mut self, fd: c_int, id: u32) -> Option<usize> {
        if self.others.contains(&id) {
            return None;
        }
        if let Some(nth) = self.planes.iter().position(|p| p.id == id) {
            return Some(nth);
        }
        match ask(fd, id) {
            Some(Layer::Picture(plane)) => self.planes.push(plane),
            other => {
                self.others.push(id);
                self.pointers.extend(match other {
                    Some(Layer::Pointer(p)) => Some(p),
                    _ => None,
                });
            }
        }
        self.planes.iter().position(|p| p.id == id)
    }
}
fn ask(fd: c_int, id: u32) -> Option<Layer> {
    let mut p = Properties { ids: 0, values: 0, count: 0, object: id, kind: A_PLANE };
    if call(fd, both::<Properties>(0xb9), &mut p) != 0 {
        return None;
    }
    let (mut ids, mut values) = (vec![0u32; p.count as usize], vec![0u64; p.count as usize]);
    (p.ids, p.values) = (ids.as_mut_ptr() as u64, values.as_mut_ptr() as u64);
    if call(fd, both::<Properties>(0xb9), &mut p) != 0 || p.count as usize > ids.len() {
        return None;
    }
    let (mut kind, mut buffer, mut damage, mut screen, mut place) = (None, None, None, None, vec![]);
    for (id, value) in ids.into_iter().zip(values) {
        let mut one = Property { values: 0, names: 0, id, flags: 0, name: [0; 32], counts: [0; 2] };
        if call(fd, both::<Property>(0xaa), &mut one) != 0 {
            continue;
        }
        let name = one.name.split(|b| *b == 0).next().unwrap_or_default();
        match name {
            b"type" => kind = Some(value),
            b"FB_ID" => buffer = Some((id, value)),
            b"FB_DAMAGE_CLIPS" => damage = Some(id),
            b"CRTC_ID" => screen = Some(id),
            _ => {}
        }
        // Not its fences and the like, which are good for one call only.
        if name == b"FB_ID" || [&b"CRTC_"[..], b"SRC_", b"HOTSPOT_"].iter().any(|n| name.starts_with(n)) {
            place.push(id);
        }
    }
    let (buffer, held) = buffer?;
    match kind? {
        PRIMARY => Some(Layer::Picture(Plane { id, buffer, damage, screen, held, kept: false })),
        POINTER => Some(Layer::Pointer(Pointer { id, buffer, screen: screen?, place, meant: vec![] })),
        _ => None,
    }
}

/// As the library is loaded. By then the program's own libraries are in memory as well.
extern "C" fn begin() {
    if !std::fs::read_to_string("/proc/self/maps").is_ok_and(|maps| draws(&maps)) {
        return;
    }
    let file = std::env::var_os("WATARI_VEIL");
    let left = std::env::var("LD_PRELOAD").map(|all| without(&all)).unwrap_or_default();
    // Safe: no other thread runs yet.
    unsafe {
        std::env::remove_var("WATARI_VEIL");
        if left.is_empty() { std::env::remove_var("LD_PRELOAD") } else { std::env::set_var("LD_PRELOAD", left) }
    }
    if let Some(file) = file.map(PathBuf::from).filter(|f| f.exists())
        && let Ok(mut veil) = VEIL.lock()
    {
        *veil = Some(Veil {
            file,
            longest: longest(std::env::var("WATARI_SLOW").ok()),
            planes: vec![],
            pointers: vec![],
            others: vec![],
            since: None,
            times: 0,
        });
        UP.store(true, SeqCst);
    }
}
/// WATARI_SLOW multiplies it, as all of Watari's times, for checks without a graphics card.
fn longest(slow: Option<String>) -> Duration {
    Duration::from_millis(LONGEST)
        .mul_f64(slow.and_then(|k| k.parse().ok()).filter(|k| (1.0..=60.0).contains(k)).unwrap_or(1.0))
}
/// Whether this program is Hyprland itself, by the library it talks to the card with. Its name
/// does not tell: the program around it can have the same.
fn draws(maps: &str) -> bool {
    maps.lines().any(|l| l.rsplit('/').next().is_some_and(|file| file.starts_with("libaquamarine.so")))
}
fn without(all: &str) -> String {
    all.split([':', ' ']).filter(|l| !l.is_empty() && !l.ends_with("/veil.so")).collect::<Vec<_>>().join(":")
}
#[used]
#[unsafe(link_section = ".init_array")]
static BEGIN: extern "C" fn() = begin;

#[cfg(test)]
mod tests {
    use super::*;
    // The kernel reads these byte by byte: drm_mode.h.
    #[test]
    fn as_large_as_the_kernel_has_them() {
        assert_eq!((ATOMIC, both::<Properties>(0xb9), both::<Property>(0xaa)), (0xc038_64bc, 0xc020_64b9, 0xc040_64aa));
    }
    #[test]
    fn a_slow_machine_has_longer() {
        assert_eq!(
            [None, Some("40"), Some("0"), Some("?")].map(|s| longest(s.map(String::from)).as_millis()),
            [1200, 48000, 1200, 1200]
        );
    }
    #[test]
    fn hyprland_is_known_by_its_library() {
        assert!(draws(
            "7f00-7f01 r-xp 00000000 fe:01 9 /usr/bin/Hyprland\n7f02-7f03 r--p 00000000 fe:01 7 /usr/lib/libaquamarine.so.0.10.0\n"
        ));
        assert!(!draws(
            "7f00-7f01 r-xp 00000000 fe:01 9 /opt/libaquamarine.so/bin/Hyprland\n7f02-7f03 rw-p 00000000 00:00 0\n"
        ));
        assert!(!std::fs::read_to_string("/proc/self/maps").is_ok_and(|maps| draws(&maps)));
    }
    #[test]
    fn what_hyprland_starts_does_not_get_it() {
        assert_eq!(without("/usr/local/lib/watari/veil.so"), "");
        assert_eq!(
            without("/usr/local/lib/watari/veil.so:/usr/local/lib/watari/vmware.so other.so"),
            "/usr/local/lib/watari/vmware.so:other.so"
        );
    }
    #[test]
    fn the_pointer_waits_and_comes_as_it_was_last_asked_for() {
        // Buffer 1, screen 2, across 3; 9 is a fence.
        let mut p = Pointer { id: 40, buffer: 1, screen: 2, place: vec![1, 2, 3], meant: vec![] };
        assert_eq!(p.on(), None);
        let mut values = [70, 50, 1280, 5];
        p.hide(&[1, 2, 3, 9], &mut values);
        assert_eq!((values, p.on()), ([0, 0, 1280, 5], Some(50)));
        p.hide(&[3], &mut [300]);
        assert_eq!(p.meant, [(1, 70), (2, 50), (3, 300)]);
        // The call has a picture (30) and moves the pointer: that is later in it, and counts.
        let call = Wish { objects: vec![30, 40], counts: vec![1, 1], properties: vec![1, 3], values: vec![71, 310] };
        let all = Wish {
            objects: vec![40, 30, 40],
            counts: vec![3, 1, 1],
            properties: vec![1, 2, 3, 1, 3],
            values: vec![70, 50, 300, 71, 310],
        };
        assert_eq!(call.with(&[&p]), all);
        // One that Hyprland itself hides stays hidden.
        p.hide(&[1, 2], &mut [0, 0]);
        assert_eq!(p.on(), None);
    }
    #[test]
    fn a_file_that_is_no_card_is_refused_as_ever() {
        use std::os::fd::AsRawFd;
        let none = std::fs::File::open("/dev/null").unwrap();
        *VEIL.lock().unwrap() = Some(Veil {
            file: "/dev/null".into(),
            longest: longest(None),
            planes: vec![],
            pointers: vec![],
            others: vec![],
            since: None,
            times: 0,
        });
        UP.store(true, SeqCst);
        let mut asked: Atomic = unsafe { std::mem::zeroed() };
        assert_eq!(
            (unsafe { ioctl(none.as_raw_fd(), ATOMIC, &mut asked as *mut Atomic as *mut c_void) }, error()),
            (-1, libc::ENOTTY)
        );
        assert!(UP.load(SeqCst));
    }
}
