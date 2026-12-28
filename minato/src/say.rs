//! The log, written by its own thread. It is a file on a disk that may be full or slow, or a pipe
//! nobody empties. Rust's own `println!` ends the program when a line cannot be written, and blocks
//! as long as writing takes: neither may happen to a compositor. Here a line that cannot be written
//! is lost, and so are new ones while too many wait.

use std::fmt::Arguments;
use std::io::Write;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::time::Duration;

enum Word {
    Out(String),
    Err(String),
    /// Answers once everything before it is written.
    End(SyncSender<()>),
}

static TO: OnceLock<SyncSender<Word>> = OnceLock::new();
static LOST: AtomicUsize = AtomicUsize::new(0);

macro_rules! println {
    ($($what:tt)*) => { $crate::say::line(false, format_args!($($what)*)) };
}
macro_rules! eprintln {
    ($($what:tt)*) => { $crate::say::line(true, format_args!($($what)*)) };
}

pub fn line(err: bool, what: Arguments<'_>) {
    let what = format!("{what}\n");
    let word = if err { Word::Err(what) } else { Word::Out(what) };
    match TO.get() {
        Some(to) => {
            if to.try_send(word).is_err() {
                LOST.fetch_add(1, Relaxed);
            }
        }
        None => write(word),
    }
}

fn write(word: Word) {
    // If this fails there is nowhere left to report it.
    let _ = match word {
        Word::Out(s) => std::io::stdout().write_all(s.as_bytes()),
        Word::Err(s) => std::io::stderr().write_all(s.as_bytes()),
        Word::End(done) => {
            let _ = done.try_send(());
            Ok(())
        }
    };
}

/// From here on nothing waits for the log.
pub fn beside() {
    let (to, words) = sync_channel(4096);
    // Signals are for the main thread: this one starts with all of them blocked.
    // SAFETY: plain calls with valid pointers.
    let before = unsafe {
        let (mut all, mut before) = (std::mem::zeroed::<libc::sigset_t>(), std::mem::zeroed::<libc::sigset_t>());
        libc::sigfillset(&mut all);
        libc::pthread_sigmask(libc::SIG_SETMASK, &all, &mut before);
        before
    };
    let made = std::thread::Builder::new().name("log".into()).stack_size(128 << 10).spawn(move || {
        for word in words {
            write(word);
            match LOST.swap(0, Relaxed) {
                0 => {}
                n => write(Word::Err(format!("minato: {n} lines were lost here, the log is too slow\n"))),
            }
        }
    });
    // SAFETY: as above.
    unsafe { libc::pthread_sigmask(libc::SIG_SETMASK, &before, std::ptr::null_mut()) };
    if made.is_ok() {
        let _ = TO.set(to);
    }
}

/// At the end of `main`, however it ends: gives the lines that still wait half a second.
pub struct Rest;
impl Drop for Rest {
    fn drop(&mut self) {
        let (done, wait) = sync_channel(1);
        if TO.get().is_some_and(|to| to.try_send(Word::End(done)).is_ok()) {
            let _ = wait.recv_timeout(Duration::from_millis(500));
        }
    }
}
