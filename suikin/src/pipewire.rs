//! A stream of PipeWire that asks for samples when the speaker needs them. The library is part of
//! every PipeWire and is loaded when the first sound is, so that whatever uses this can be built and started without it.

use crate::mixer::{MOST, Mixer, Sound};
use crate::ring::{In, Out, ring};
use std::cell::UnsafeCell;
use std::ffi::{CStr, c_char, c_int, c_void};
use std::io;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::*};
use std::time::{Duration, Instant};

type Pointer = *mut c_void;
macro_rules! library {
    ($($name:ident: fn($($arg:ty),*) $(-> $gives:ty)?;)+) => {
        /// The functions of libpipewire that are used here, as its headers have them.
        struct Library { $($name: unsafe extern "C" fn($($arg),*) $(-> $gives)?,)+ }
        impl Library {
            fn load() -> Result<Library, String> {
                let file = c"libpipewire-0.3.so.0";
                let lib = unsafe { libc::dlopen(file.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
                if lib.is_null() {
                    return Err(format!("{} cannot be loaded: PipeWire is not installed", file.to_string_lossy()));
                }
                Ok(Library { $($name: {
                    let name = concat!(stringify!($name), "\0");
                    let at = unsafe { libc::dlsym(lib, name.as_ptr().cast()) };
                    if at.is_null() { return Err(format!("this PipeWire has no {}", stringify!($name))); }
                    unsafe { std::mem::transmute::<Pointer, unsafe extern "C" fn($($arg),*) $(-> $gives)?>(at) }
                },)+ })
            }
        }
    };
}
library! {
    pw_init: fn(*mut c_int, *mut *mut *mut c_char);
    pw_properties_new_string: fn(*const c_char) -> Pointer;
    pw_thread_loop_new: fn(*const c_char, *const c_void) -> Pointer;
    pw_thread_loop_get_loop: fn(Pointer) -> Pointer;
    pw_thread_loop_start: fn(Pointer) -> c_int;
    pw_thread_loop_stop: fn(Pointer);
    pw_thread_loop_destroy: fn(Pointer);
    pw_stream_new_simple: fn(Pointer, *const c_char, Pointer, *const Events, Pointer) -> Pointer;
    pw_stream_connect: fn(Pointer, c_int, u32, c_int, *mut *const c_void, u32) -> c_int;
    pw_stream_dequeue_buffer: fn(Pointer) -> *mut Buffer;
    pw_stream_queue_buffer: fn(Pointer, *mut Buffer) -> c_int;
    pw_stream_destroy: fn(Pointer);
}
fn library() -> io::Result<&'static Library> {
    static LIBRARY: OnceLock<Result<Library, String>> = OnceLock::new();
    let all = LIBRARY.get_or_init(|| {
        let l = Library::load()?;
        unsafe { (l.pw_init)(null_mut(), null_mut()) };
        Ok(l)
    });
    all.as_ref().map_err(|e| io::Error::new(io::ErrorKind::NotFound, e.as_str()))
}

// From pipewire/stream.h and spa/buffer/buffer.h.
#[repr(C)]
struct Events {
    version: u32,
    destroy: Option<unsafe extern "C" fn(Pointer)>,
    state_changed: Option<unsafe extern "C" fn(Pointer, c_int, c_int, *const c_char)>,
    control_info: Option<unsafe extern "C" fn(Pointer, u32, *const c_void)>,
    io_changed: Option<unsafe extern "C" fn(Pointer, u32, Pointer, u32)>,
    param_changed: Option<unsafe extern "C" fn(Pointer, u32, *const u32)>,
    add_buffer: Option<unsafe extern "C" fn(Pointer, *mut Buffer)>,
    remove_buffer: Option<unsafe extern "C" fn(Pointer, *mut Buffer)>,
    process: Option<unsafe extern "C" fn(Pointer)>,
    drained: Option<unsafe extern "C" fn(Pointer)>,
    command: Option<unsafe extern "C" fn(Pointer, *const c_void)>,
    trigger_done: Option<unsafe extern "C" fn(Pointer)>,
}
#[repr(C)]
struct Buffer {
    buffer: *mut SpaBuffer,
    user_data: Pointer,
    size: u64,
    requested: u64,
    time: u64,
}
#[repr(C)]
struct SpaBuffer {
    n_metas: u32,
    n_datas: u32,
    metas: Pointer,
    datas: *mut Data,
}
#[repr(C)]
struct Data {
    kind: u32,
    flags: u32,
    fd: i64,
    offset: u32,
    size: u32,
    data: Pointer,
    chunk: *mut Chunk,
}
#[repr(C)]
struct Chunk {
    offset: u32,
    size: u32,
    stride: i32,
    flags: i32,
}

// What a format is written with (spa/param/format.h and the like).
const ID: u32 = 3;
const INT: u32 = 4;
const CHOICE: u32 = 19;
const ENUM_FORMAT: u32 = 3;
const FORMAT: u32 = 4;
const RATE: u32 = 0x10003;
/// 32-bit numbers, two channels, and whatever rate the speaker has. One property is a key, flags, and a value
/// with its size and type, filled up to 8 bytes.
fn format() -> Vec<u32> {
    let f32_ = if cfg!(target_endian = "little") { 0x11b } else { 0x11c };
    let one = |key, kind, value| [key, 0, 4, kind, value, 0];
    let mut body = vec![0x40003, ENUM_FORMAT];
    body.extend([one(1, ID, 1), one(2, ID, 1), one(0x10001, ID, f32_), one(0x10004, INT, 2)].concat());
    // Front left and front right.
    body.extend([0x10005, 0, 16, 13, 4, ID, 3, 4]);
    let mut all = vec![body.len() as u32 * 4, 15];
    all.extend(body);
    all
}
/// The rate in a format that was agreed on.
fn rate(format: &[u32]) -> Option<u32> {
    let mut rest = format.get(4..)?;
    while let [key, _, size, kind, after @ ..] = rest {
        if *key == RATE {
            // What was agreed on may still be written as a choice, whose first value is the one that holds.
            return after.get(if *kind == CHOICE { 4 } else { 0 }).copied().filter(|r| *r > 0);
        }
        rest = after.get((*size as usize).div_ceil(8) * 2..)?;
    }
    None
}

/// What the thread that plays shares with the one that asks for sounds. So nobody may ever borrow the whole of it exclusively.
struct Desk {
    stream: Pointer,
    rate: AtomicU32,
    broken: AtomicBool,
    /// All there is now is to fade.
    hush: AtomicBool,
    hand: UnsafeCell<Hand>,
}
/// What only the thread that plays touches. PipeWire gives that thread a real-time priority if it may.
struct Hand {
    mixer: Mixer,
    /// What it is to play. It neither takes memory nor gives any back, as it might have to wait for that: so a
    /// sound that is over, or came too late, goes back to where it came from.
    said: Out<Box<Sound>>,
    back: In<Box<Sound>>,
    now: u32,
    /// When it was last asked for samples, and for how long those last.
    last: Option<(Instant, Duration)>,
}
impl Desk {
    fn new(said: Out<Box<Sound>>, back: In<Box<Sound>>) -> Desk {
        let hand = Hand { mixer: Mixer::new(48_000.0), said, back, now: 48_000, last: None };
        Desk {
            stream: null_mut(),
            rate: AtomicU32::new(48_000),
            broken: AtomicBool::new(false),
            hush: AtomicBool::new(false),
            hand: UnsafeCell::new(hand),
        }
    }
    /// The next samples.
    /// # Safety
    /// Only the thread that plays may call this.
    unsafe fn fill(&self, out: &mut [[f32; 2]]) {
        let hand = unsafe { &mut *self.hand.get() };
        // Asked first: what was said before it is there by now.
        let hush = self.hush.swap(false, Acquire);
        hand.fill(self.rate.load(Relaxed), hush, out);
    }
}
impl Hand {
    fn fill(&mut self, rate: u32, hush: bool, out: &mut [[f32; 2]]) {
        if rate != self.now {
            self.now = rate;
            self.mixer.at(f64::from(rate));
        }
        let now = Instant::now();
        if self.last.is_some_and(|(at, long)| now - at > 2 * long + Duration::from_millis(5)) {
            self.mixer.stalled();
        }
        self.last = Some((now, Duration::from_secs_f64(out.len() as f64 / f64::from(rate.max(1)))));
        // Never full: there are no more than MOST of them in all.
        let mut over = |s| {
            let there = self.back.put(s).is_ok();
            debug_assert!(there);
        };
        while let Some(s) = self.said.take() {
            if s.asked.elapsed() < if s.must { WAITS } else { LATE } {
                self.mixer.add(s, &mut over);
            } else {
                over(s);
            }
        }
        if hush {
            self.mixer.hush();
        }
        self.mixer.fill(out, &mut over);
    }
}

unsafe extern "C" fn state_changed(desk: Pointer, _: c_int, new: c_int, _: *const c_char) {
    // -1 is an error, 0 is not connected: PipeWire has gone.
    if new <= 0 {
        unsafe { (*desk.cast::<Desk>()).broken.store(true, Relaxed) };
    }
}
unsafe extern "C" fn param_changed(desk: Pointer, id: u32, param: *const u32) {
    if id != FORMAT || param.is_null() {
        return;
    }
    let long = 2 + unsafe { *param } as usize / 4;
    if let Some(r) = rate(unsafe { std::slice::from_raw_parts(param, long) }) {
        unsafe { (*desk.cast::<Desk>()).rate.store(r, Relaxed) };
    }
}
unsafe extern "C" fn process(desk: Pointer) {
    let desk = unsafe { &*desk.cast::<Desk>() };
    let Ok(l) = library() else { return };
    unsafe {
        let b = (l.pw_stream_dequeue_buffer)(desk.stream);
        if b.is_null() {
            return;
        }
        let d = &*(*(*b).buffer).datas;
        if !d.data.is_null() {
            let most = d.size as usize / 8;
            let n = if (*b).requested > 0 { most.min((*b).requested as usize) } else { most };
            desk.fill(std::slice::from_raw_parts_mut(d.data.cast::<[f32; 2]>(), n));
            *d.chunk = Chunk { offset: 0, size: n as u32 * 8, stride: 8, flags: 0 };
        }
        (l.pw_stream_queue_buffer)(desk.stream, b);
    }
}
static EVENTS: Events = Events {
    version: 2,
    destroy: None,
    state_changed: Some(state_changed),
    control_info: None,
    io_changed: None,
    param_changed: Some(param_changed),
    add_buffer: None,
    remove_buffer: None,
    process: Some(process),
    drained: None,
    command: None,
    trigger_done: None,
};

/// A sound that could not start within this time is left out: when a speaker comes at last, it must not hear all at once.
pub const LATE: Duration = Duration::from_millis(150);
/// The bell may come later, but not after the next one.
const WAITS: Duration = Duration::from_secs(2);
/// It would like to be asked for 256 samples at once, 5 ms. PipeWire rounds down to a power of two, and 256/48000 would be
/// 128 at 44.1 kHz: too few for a busy machine, which then leaves gaps.
const PROPERTIES: &CStr = c"{ node.name=suikin application.name=Suikin media.name=\"Sounds of the desktop\" media.type=Audio media.category=Playback media.role=Notification node.latency=256/44100 state.restore-props=false }";

pub struct Stream {
    looped: Pointer,
    stream: Pointer,
    desk: *mut Desk,
    say: In<Box<Sound>>,
    back: Out<Box<Sound>>,
    /// How many sounds the other thread has, and those that lie in `back`.
    out: usize,
}
impl Stream {
    /// Not connected to anything yet.
    fn new() -> Stream {
        let ((say, said), (over, back)) = (ring(MOST), ring(MOST));
        Stream {
            looped: null_mut(),
            stream: null_mut(),
            desk: Box::into_raw(Box::new(Desk::new(said, over))),
            say,
            back,
            out: 0,
        }
    }
    pub fn open() -> io::Result<Stream> {
        let l = library()?;
        let mut new = Stream::new();
        // From here on, dropping it cleans up whatever there is.
        unsafe {
            new.looped = (l.pw_thread_loop_new)(c"suikin".as_ptr(), null());
            if new.looped.is_null() {
                return Err(io::Error::last_os_error());
            }
            let properties = (l.pw_properties_new_string)(PROPERTIES.as_ptr());
            new.stream = (l.pw_stream_new_simple)(
                (l.pw_thread_loop_get_loop)(new.looped),
                c"suikin".as_ptr(),
                properties,
                &EVENTS,
                new.desk.cast(),
            );
            if new.stream.is_null() {
                return Err(io::Error::last_os_error());
            }
            (*new.desk).stream = new.stream;
            let format = format();
            let mut formats = [format.as_ptr().cast::<c_void>()];
            // Out, to any speaker: connect by yourself (1), map the memory (4), and ask on the thread that plays (16).
            let r = (l.pw_stream_connect)(new.stream, 1, u32::MAX, 1 | 4 | 16, formats.as_mut_ptr(), 1);
            if r < 0 {
                return Err(io::Error::from_raw_os_error(-r));
            }
            let r = (l.pw_thread_loop_start)(new.looped);
            if r < 0 {
                return Err(io::Error::from_raw_os_error(-r));
            }
        }
        Ok(new)
    }
    /// Where MOST are waiting or heard already it is left out.
    pub fn play(&mut self, sound: Box<Sound>) {
        while self.back.take().is_some() {
            self.out -= 1;
        }
        if self.out < MOST && self.say.put(sound).is_ok() {
            self.out += 1;
        }
    }
    pub fn hush(&self) {
        self.desk().hush.store(true, Release);
    }
    /// All that was to be played is over.
    pub fn silent(&self) -> bool {
        self.back.len() == self.out
    }
    /// PipeWire has gone, or was started again.
    pub fn broken(&self) -> bool {
        self.desk().broken.load(Relaxed)
    }
    fn desk(&self) -> &Desk {
        unsafe { &*self.desk }
    }
}
impl Drop for Stream {
    fn drop(&mut self) {
        unsafe {
            if !self.looped.is_null()
                && let Ok(l) = library()
            {
                (l.pw_thread_loop_stop)(self.looped);
                if !self.stream.is_null() {
                    (l.pw_stream_destroy)(self.stream);
                }
                (l.pw_thread_loop_destroy)(self.looped);
            }
            drop(Box::from_raw(self.desk));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{score, voice::Luck};
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;

    /// The thread that plays, without PipeWire.
    struct Player(*const Desk);
    unsafe impl Send for Player {}
    impl Player {
        fn fill(&self, out: &mut [[f32; 2]]) {
            unsafe { (*self.0).fill(out) };
        }
    }
    fn bell() -> Box<Sound> {
        score::write("", score::BELL, 0.0, &score::Scale::default(), &mut Luck::none())
    }

    thread_local! {
        /// How often this thread asked for memory, and how often it gave some back.
        static MEMORY: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
    }
    struct Counts;
    unsafe impl GlobalAlloc for Counts {
        unsafe fn alloc(&self, l: Layout) -> *mut u8 {
            MEMORY.set((MEMORY.get().0 + 1, MEMORY.get().1));
            unsafe { System.alloc(l) }
        }
        unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
            MEMORY.set((MEMORY.get().0, MEMORY.get().1 + 1));
            unsafe { System.dealloc(p, l) }
        }
    }
    #[global_allocator]
    static COUNTS: Counts = Counts;

    /// Memory may be locked by a thread that waits for a processor, and the speaker does not wait for that.
    #[test]
    fn the_thread_that_plays_neither_takes_memory_nor_gives_it_back() {
        let mut stream = Stream::new();
        let (player, mut out) = (Player(stream.desk), [[0.0; 2]; 256]);
        let mut turns = |n: usize| {
            let (before, mut most) = (MEMORY.get(), 0f32);
            for _ in 0..n {
                player.fill(&mut out);
                most = out.iter().fold(most, |m, v| m.max(v[0].abs()));
            }
            assert_eq!(MEMORY.get(), before);
            most
        };
        // A minute without a speaker, while somebody goes through a list.
        let (taken, back) = MEMORY.get();
        for _ in 0..600 {
            let mut old = score::write("cream", "step1", 0.0, &score::Scale::default(), &mut Luck::none());
            old.asked -= LATE;
            stream.play(old);
        }
        let now = MEMORY.get();
        assert!((now.0 - taken) - (now.1 - back) < 200, "it piles up: {} and {}", now.0 - taken, now.1 - back);
        assert!(turns(1) == 0.0 && stream.silent(), "that is over");
        // More bells than there is room for, and all of it until it is silent.
        for _ in 0..33 {
            stream.play(bell());
        }
        assert!(turns(200) > 0.1 && !stream.silent());
        turns(800);
        assert!(stream.silent() && turns(1) == 0.0);
        stream.play(bell());
        assert!(!stream.silent() && turns(10) > 0.01, "and there is room again");
        stream.hush();
        assert!(turns(20) > 0.0 && stream.silent());
    }

    /// The compiler may count on an exclusive borrow, and Miri finds two threads that disagree about one.
    #[test]
    fn one_plays_while_the_other_asks() {
        let mut stream = Stream::new();
        let player = Player(stream.desk);
        std::thread::scope(|s| {
            s.spawn(move || (0..if cfg!(miri) { 40 } else { 4000 }).for_each(|_| player.fill(&mut [[0.0; 2]; 16])));
            for _ in 0..5 {
                stream.play(bell());
                assert!(!stream.broken());
                std::thread::yield_now();
                stream.silent();
            }
            stream.hush();
        });
    }
    #[test]
    fn a_format_is_written_as_pipewire_reads_it() {
        let mut f = format();
        assert_eq!(f[0] as usize, (f.len() - 2) * 4);
        assert!(f.len().is_multiple_of(2) && rate(&f).is_none());
        f.extend([RATE, 0, 4, INT, 44_100, 0]);
        assert_eq!(rate(&f), Some(44_100));
        f.truncate(f.len() - 6);
        f.extend([RATE, 0, 28, CHOICE, 0, 0, 4, INT, 96_000, 1, 2_147_483_647, 0]);
        assert_eq!(rate(&f), Some(96_000));
        assert_eq!((size_of::<Data>(), size_of::<Chunk>(), size_of::<Buffer>()), (40, 16, 40));
    }
}
