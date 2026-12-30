//! The process that stays. It holds the window, and goes on without one when a desktop ends, to
//! open it on the next. Every `rokoku` after the first sends it one word through a socket.
use crate::{
    NAME,
    run::{Now, Run, states},
    window::{self, End, Order},
};
use smithay_client_toolkit::reexports::calloop::ping::Ping;
use std::{
    env, ffi, fs,
    io::{self, BufRead, BufReader, Write},
    mem,
    os::{
        fd::{AsRawFd, FromRawFd, OwnedFd},
        unix::{
            net::{UnixListener, UnixStream},
            process::CommandExt,
        },
    },
    path::PathBuf,
    process::{Command, Stdio},
    rc::Rc,
    sync::{Arc, Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};

/// The login's private folder.
fn runtime() -> PathBuf {
    let own = || format!("/run/user/{}", unsafe { libc::getuid() });
    env::var("XDG_RUNTIME_DIR").ok().filter(|v| !v.is_empty()).unwrap_or_else(own).into()
}
fn door() -> PathBuf {
    runtime().join(format!("{NAME}.sock"))
}

/// The words of the command line, and what they order.
const WORDS: [(&str, Order); 7] = [
    ("open", Order::Open),
    ("show", Order::Show),
    ("start", Order::Start),
    ("stop", Order::Stop),
    ("toggle", Order::Toggle),
    ("restart", Order::Restart),
    ("quit", Order::Quit),
];
pub fn is_word(word: &str) -> bool {
    WORDS.iter().any(|w| w.0 == word)
}

// --- The command line's side

/// Sends a word to the process that stays, with the desktop it was said on.
fn tell(word: &str) -> io::Result<()> {
    let mut to = UnixStream::connect(door())?;
    to.set_read_timeout(Some(Duration::from_secs(5)))?;
    writeln!(to, "{word} {}", env::var("WAYLAND_DISPLAY").unwrap_or_default())?;
    let mut answer = String::new();
    BufReader::new(to).read_line(&mut answer)?;
    if answer == "ok\n" { Ok(()) } else { Err(io::Error::other("no answer")) }
}
/// Sends a word to the process that stays, and starts that one if there is none.
pub fn ask(word: &str) -> Result<(), String> {
    if tell(word).is_ok() || word == "quit" {
        return Ok(());
    }
    if env::var_os("WAYLAND_DISPLAY").is_none() {
        return Err("There is no desktop here to open a window on".into());
    }
    start().map_err(|e| format!("Rokoku could not be started: {e}"))?;
    let patience = Instant::now() + Duration::from_secs(8);
    while tell(word).is_err() {
        if Instant::now() > patience {
            return Err(format!("Rokoku does not answer. Its log is {}", log().display()));
        }
        thread::sleep(Duration::from_millis(5));
    }
    Ok(())
}
fn log() -> PathBuf {
    states().join(NAME).join(format!("{NAME}.log"))
}
fn start() -> io::Result<()> {
    fs::create_dir_all(states().join(NAME))?;
    // Emptied, and then only added to: what else is written there stays.
    fs::write(log(), "")?;
    let log = fs::File::options().append(true).open(log())?;
    let mut c = Command::new(env::current_exe()?);
    c.arg("stay").stdin(Stdio::null()).stdout(log.try_clone()?).stderr(log);
    // In its own session, so closing the terminal does not end it.
    unsafe { c.pre_exec(|| if libc::setsid() < 0 { Err(io::Error::last_os_error()) } else { Ok(()) }) };
    c.spawn().map(drop)
}

// --- The process that stays

/// What its threads share.
struct Desk {
    orders: mpsc::Sender<Order>,
    /// The desktop the window is wanted on, and what wakes the window while there is one.
    display: Mutex<String>,
    ping: Mutex<Option<Ping>>,
}
impl Desk {
    fn order(&self, o: Order) {
        let _ = self.orders.send(o);
        if let Some(p) = &*self.ping.lock().unwrap_or_else(|e| e.into_inner()) {
            p.ping();
        }
    }
    fn display(&self) -> String {
        self.display.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

pub fn stay() -> Result<(), String> {
    // Before there are threads: glibc would give each a heap of its own.
    unsafe { libc::mallopt(libc::M_ARENA_MAX, 1) };
    let plain = |e: io::Error| e.to_string();
    let lock = fs::File::create(runtime().join(format!("{NAME}.lock"))).map_err(plain)?;
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        // One stays already. After a change of desktop Watari starts again what had a window, with the words it was
        // started with, so the first one shows its window here. It holds the lock before it can hear.
        let patience = Instant::now() + Duration::from_secs(5);
        while tell("show").is_err() && Instant::now() < patience {
            thread::sleep(Duration::from_millis(5));
        }
        return Ok(());
    }
    // We hold the lock, so a socket that is there is left over.
    let _ = fs::remove_file(door());
    let listener = UnixListener::bind(door()).map_err(|e| format!("{}: {e}", door().display()))?;
    let (orders, theirs) = mpsc::channel();
    let desk = Arc::new(Desk { orders, display: Mutex::default(), ping: Mutex::default() });
    let d = desk.clone();
    thread::spawn(move || {
        for one in listener.incoming().flatten() {
            if let Err(e) = hear(&d, one) {
                eprintln!("{NAME}: {e}");
            }
        }
    });
    let d = desk.clone();
    thread::spawn(move || {
        if let Err(e) = watch(&d) {
            eprintln!("{NAME}: changes of the theme are no longer seen: {e}");
        }
    });

    let theirs = Rc::new(theirs);
    let (mut open, mut kept) = (false, None);
    let end = loop {
        while !open {
            match theirs.recv() {
                Ok(Order::Quit) | Err(_) => return Ok(()),
                Ok(Order::Changed | Order::Move) => {}
                Ok(o) => {
                    let mut run = Run::read(&Now::read());
                    if o != Order::Open || run.fresh() {
                        run.follow(o);
                    }
                    open = o != Order::Stop;
                }
            }
        }
        let end = UnixStream::connect(runtime().join(desk.display())).and_then(|s| {
            window::run(s, theirs.clone(), &mut kept, |p| {
                *desk.ping.lock().unwrap_or_else(|e| e.into_inner()) = Some(p)
            })
        });
        *desk.ping.lock().unwrap_or_else(|e| e.into_inner()) = None;
        // Without a window it needs nothing of what it used for one.
        unsafe { libc::malloc_trim(0) };
        match end {
            Ok(End::Quit) => break Ok(()),
            Ok(End::Moved) => {}
            Ok(End::Closed) => open = false,
            Err(e) => {
                eprintln!("{NAME}: {e}");
                open = false;
            }
        }
    };
    let _ = fs::remove_file(door());
    end
}

fn hear(desk: &Desk, one: UnixStream) -> io::Result<()> {
    one.set_read_timeout(Some(Duration::from_secs(2)))?;
    let mut line = String::new();
    BufReader::new(&one).read_line(&mut line)?;
    let (word, display) = line.trim_end().split_once(' ').unwrap_or((line.trim_end(), ""));
    let Some((_, order)) = WORDS.iter().find(|w| w.0 == word) else {
        return (&one).write_all(b"unknown\n");
    };
    if !display.is_empty() && *order != Order::Quit {
        let mut now = desk.display.lock().unwrap_or_else(|e| e.into_inner());
        let had = mem::replace(&mut *now, display.into());
        drop(now);
        if !had.is_empty() && had != display {
            desk.order(Order::Move);
        }
    }
    desk.order(*order);
    (&one).write_all(b"ok\n")
}

/// Tells the window when the theme, the accent, the fonts or less motion were changed.
fn watch(desk: &Desk) -> io::Result<()> {
    const SEEN: u32 = libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO | libc::IN_CREATE | libc::IN_ONLYDIR;
    let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    let fd = unsafe { OwnedFd::from_raw_fd(fd) };
    let mut part = [0u8; 4096];
    loop {
        // Again after every change: the folder "xw" is made when a theme is first chosen. One that is
        // already watched stays as it is.
        for folder in [states(), states().join("xw")] {
            let c = ffi::CString::new(folder.as_os_str().as_encoded_bytes()).map_err(io::Error::other)?;
            unsafe { libc::inotify_add_watch(fd.as_raw_fd(), c.as_ptr(), SEEN) };
        }
        let n = unsafe { libc::read(fd.as_raw_fd(), part.as_mut_ptr().cast(), part.len()) };
        if n < 0 {
            let e = io::Error::last_os_error();
            if e.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Err(e);
        }
        const HEAD: usize = size_of::<libc::inotify_event>();
        let (mut at, mut ours) = (0, false);
        while at + HEAD <= n as usize {
            let e: libc::inotify_event = unsafe { std::ptr::read_unaligned(part.as_ptr().add(at).cast()) };
            let name = String::from_utf8_lossy(&part[at + HEAD..at + HEAD + e.len as usize]);
            ours |= ["theme", "accent", "fonts.json", "island.json", "xw"].contains(&name.trim_end_matches('\0'));
            at += HEAD + e.len as usize;
        }
        if ours {
            desk.order(Order::Changed);
        }
    }
}
