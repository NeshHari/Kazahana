//! Logs why Minato ends: a signal, an order, the window manager, an error or a crash. Only when it
//! is killed outright can it not say so itself; then the guard does (guard.rs).

use std::cell::UnsafeCell;
use std::fmt::Write;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// The signals that mean a bug in Minato itself.
const FAULTS: [(i32, &str); 6] = [
    (libc::SIGSEGV, "SIGSEGV"),
    (libc::SIGBUS, "SIGBUS"),
    (libc::SIGILL, "SIGILL"),
    (libc::SIGFPE, "SIGFPE"),
    (libc::SIGABRT, "SIGABRT"),
    (libc::SIGSYS, "SIGSYS"),
];

/// The handlers that were there before.
struct Before(UnsafeCell<[Option<libc::sigaction>; FAULTS.len()]>);
// SAFETY: written once at the start, before there is another thread, and only read after.
unsafe impl Sync for Before {}
static BEFORE: Before = Before(UnsafeCell::new([const { None }; FAULTS.len()]));
static SAID: AtomicBool = AtomicBool::new(false);

/// A line on the stack: a signal handler must not allocate.
struct Line([u8; 200], usize);
impl Write for Line {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        let n = s.len().min(self.0.len() - self.1);
        self.0[self.1..self.1 + n].copy_from_slice(&s.as_bytes()[..n]);
        self.1 += n;
        Ok(())
    }
}

extern "C" fn fault(signal: i32, info: *mut libc::siginfo_t, _: *mut libc::c_void) {
    let which = FAULTS.iter().position(|(s, _)| *s == signal);
    // SAFETY: only calls that are allowed in a signal handler, but for the last one: see there.
    unsafe {
        let sent = (*info).si_code <= 0;
        if !SAID.swap(true, Relaxed) {
            let mut l = Line([0; 200], 0);
            let name = which.map_or("a signal", |n| FAULTS[n].1);
            let _ = if sent {
                writeln!(l, "\nminato: ends: {name}, sent by process {}", (*info).si_pid())
            } else {
                writeln!(l, "\nminato: ends: {name} at {:p}", (*info).si_addr())
            };
            // the log's own thread still has to write what was said before
            libc::usleep(50_000);
            libc::write(2, l.0.as_ptr().cast(), l.1);
            // A backtrace may allocate, and wait for ever on a lock that the crash left held.
            // The line above is out by then, and the alarm ends the waiting.
            let mut alarm: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut alarm);
            libc::sigaddset(&mut alarm, libc::SIGALRM);
            libc::sigprocmask(libc::SIG_UNBLOCK, &alarm, std::ptr::null_mut());
            libc::alarm(3);
            let _ = std::io::Write::write_all(
                &mut std::io::stderr(),
                format!("{}\n", std::backtrace::Backtrace::force_capture()).as_bytes(),
            );
            libc::alarm(0);
        }
        // Then the handler from before is put back. Returning repeats a fault, which Rust's
        // own handler counts on; a signal that was sent is raised again, with the default action.
        let old = which.and_then(|n| (*BEFORE.0.get())[n]).filter(|_| !sent).unwrap_or(std::mem::zeroed());
        libc::sigaction(signal, &old, std::ptr::null_mut());
        if sent {
            libc::raise(signal);
        }
    }
}

/// Every crash is logged from here on.
pub fn say_faults() {
    // Rust's own signal stack for this thread is too small for a backtrace. This one is never freed.
    let room = Box::leak(vec![0u8; 1 << 20].into_boxed_slice());
    let stack = libc::stack_t { ss_sp: room.as_mut_ptr().cast(), ss_flags: 0, ss_size: room.len() };
    // SAFETY: the memory is never given back.
    unsafe { libc::sigaltstack(&stack, std::ptr::null_mut()) };
    for (n, (signal, _)) in FAULTS.iter().enumerate() {
        // SAFETY: plain calls with valid pointers, and this is the only thread so far.
        unsafe {
            let mut new: libc::sigaction = std::mem::zeroed();
            new.sa_sigaction = fault as extern "C" fn(i32, *mut libc::siginfo_t, *mut libc::c_void) as usize;
            new.sa_flags = libc::SA_SIGINFO | libc::SA_ONSTACK;
            let mut old: libc::sigaction = std::mem::zeroed();
            if libc::sigaction(*signal, &new, &mut old) == 0 {
                (*BEFORE.0.get())[n] = Some(old);
            }
        }
    }
}

impl crate::Minato {
    /// Ends Minato. The first reason given is the one that is logged.
    pub fn end(&mut self, why: &str) {
        self.why.get_or_insert_with(|| why.into());
        self.stop.stop();
    }
}
