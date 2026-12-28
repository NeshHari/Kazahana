//! The resident process. It holds the window, so that it opens at once, and does what
//! the window needs from the desktop: the clipboard, timers, commands, the words in a
//! picture. While nothing happens all its threads sleep.
use crate::clocks::{self, Clock, Clocks};
use crate::commands::{self, Gave, Given};
use crate::settings::{self, Settings};
use crate::util::*;
use crate::{bell, ghostty, give, line, notes, picture};
use serde_json::{Value, json};
use std::io::{self, Read, Write as _};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Duration;
use std::{fs, thread};
use utakata_face::{Order, Taste, Wake, Wish};

/// While this is there, everything that is copied goes to the note in front.
struct Collecting {
    watch: Child,
    /// The process id of the notify-send that shows the notification.
    shown: Option<i32>,
    /// wl-paste first reports what is in the clipboard already. That is skipped.
    begun: bool,
    last: String,
    until: u64,
}

struct Inside {
    clocks: Clocks,
    settings: Settings,
    collecting: Option<Collecting>,
    /// The last text Utakata copied itself, which is not collected.
    ours: String,
    /// When old notes are next put into the bin.
    tidy: u64,
    /// The offset from UTC the window works with.
    offset: i32,
}

struct Desk {
    display: String,
    orders: Sender<Order>,
    wake: OnceLock<Box<dyn Wake>>,
    inside: Mutex<Inside>,
    nudge: OwnedFd,
}

/// The pipe the signal handler writes to. It may do nothing else.
static ENDING: AtomicI32 = AtomicI32::new(-1);
extern "C" fn ending(_: libc::c_int) {
    unsafe { libc::write(ENDING.load(Ordering::Relaxed), b"q".as_ptr().cast(), 1) };
}

impl Desk {
    fn order(&self, o: Order) {
        // This fails only when the window is ending, and the process with it.
        let _ = self.orders.send(o);
        if let Some(w) = self.wake.get() {
            w.wake();
        }
    }
    fn say(&self, what: impl Into<String>) {
        self.order(Order::Say(what.into()));
    }
    /// A thread that panicked with the lock leaves whole values behind, so the lock is
    /// taken all the same.
    fn inside(&self) -> MutexGuard<'_, Inside> {
        self.inside.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// Wakes the watcher, which then sets its timer anew.
    fn again(&self) {
        unsafe { libc::write(self.nudge.as_raw_fd(), b"n".as_ptr().cast(), 1) };
    }
}

/// Waits until no other Utakata runs in this login. If the window was last asked for on
/// another desktop that is still running, the one there goes first. One that a command started
/// (`asked`) leaves when another came first: None. The desktop's own waits, to be there if that one ends.
fn alone(mine: &str, asked: bool) -> io::Result<Option<fs::File>> {
    let lock = fs::File::create(runtime().join("utakata.lock"))?;
    let mut nap = 50;
    let how = if asked { libc::LOCK_EX | libc::LOCK_NB } else { libc::LOCK_EX };
    loop {
        if unsafe { libc::flock(lock.as_raw_fd(), how) } != 0 {
            let e = io::Error::last_os_error();
            if e.kind() == io::ErrorKind::WouldBlock {
                // One on another desktop ends by this question, and one that still starts does not answer yet.
                if line::ask(&json!({"do": "clocks", "display": mine})).is_ok_and(|v| v["elsewhere"] != true) {
                    return Ok(None);
                }
                thread::sleep(Duration::from_millis(50));
                continue;
            }
            if e.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Err(e);
        }
        let other = fs::read_to_string(line::wanted())
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|w| !w.is_empty() && w != mine);
        if !other.is_some_and(|w| UnixStream::connect(runtime().join(w)).is_ok()) {
            return Ok(Some(lock));
        }
        unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_UN) };
        thread::sleep(Duration::from_millis(nap));
        nap = (nap * 2).min(5000);
    }
}

fn pipe() -> io::Result<(OwnedFd, OwnedFd)> {
    let mut two = [0; 2];
    if unsafe { libc::pipe2(two.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(unsafe { (OwnedFd::from_raw_fd(two[0]), OwnedFd::from_raw_fd(two[1])) })
}

/// Everything the window needs from outside: settings, rates, commands, timers. It asks
/// at every `Order::Changed`.
fn taste(desk: &Desk) -> Taste {
    let (s, clocks) = {
        let i = desk.inside();
        (
            i.settings.clone(),
            i.clocks.all.iter().filter(|c| c.running).map(|c| (c.note.clone(), c.name.clone(), c.end)).collect(),
        )
    };
    let island: Value =
        fs::read(states().join("island.json")).ok().and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default();
    let rates = notes::rates_kept().1;
    let (size, font) = s.writing();
    let settings = settings::page(&s, &rates);
    Taste {
        still: island["calm"] == true,
        size: size / settings::USUAL_SIZE,
        font,
        ways: s.ways,
        start: s.start,
        settings,
        words: s.words,
        rates,
        offset: moment(now()).offset,
        ahead: Some(ahead),
        commands: commands::all().into_iter().map(|c| (c.name, c.about)).collect(),
        keys: s.keys,
        fresh: s.fresh,
        sink: s.sink,
        clocks,
        taught: Some(fs::read_to_string(state().join("hints")).unwrap_or_default().lines().map(String::from).collect()),
    }
}

pub fn run() -> Result<(), String> {
    // Before there are threads. glibc would give each a heap of its own, and with large pages every
    // one is 2 MB from its first byte on. They mostly sleep, so all of them share one.
    unsafe { libc::mallopt(libc::M_ARENA_MAX, 1) };
    let display = line::display().ok_or("There is no desktop here to show a window on")?;
    let asked = var("UTAKATA_ASKED").is_some();
    let Some(_lock) = alone(&display, asked).map_err(|e| format!("{}: {e}", runtime().display()))? else {
        return Ok(());
    };
    let plain = |e: io::Error| e.to_string();
    settings::first().map_err(|e| format!("{}: {e}", settings::file().display()))?;
    let (settings, wrong) = settings::load();
    let keep = notes::open(&settings)?;

    let (hear, nudge) = pipe().map_err(plain)?;
    ENDING.store(nudge.as_raw_fd(), Ordering::Relaxed);
    for s in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
        unsafe { libc::signal(s, ending as *const () as libc::sighandler_t) };
    }
    let (orders, theirs) = mpsc::channel();
    let (wishes, asked) = mpsc::channel();
    let inside = Inside {
        clocks: Clocks::open(clocks::file()),
        settings,
        collecting: None,
        ours: String::new(),
        tidy: 0,
        offset: moment(now()).offset,
    };
    let desk = Arc::new(Desk { display, orders, wake: OnceLock::new(), inside: Mutex::new(inside), nudge });

    said_wrong(&desk, &wrong);
    // We hold the lock, so a socket that is there is left over.
    let _ = fs::remove_file(line::door());
    let door = UnixListener::bind(line::door()).map_err(|e| format!("{}: {e}", line::door().display()))?;
    let d = desk.clone();
    thread::spawn(move || listen(&d, door));
    let d = desk.clone();
    thread::spawn(move || grant(&d, asked));
    let d = desk.clone();
    thread::spawn(move || {
        if let Err(e) = watch(&d, hear) {
            eprintln!("utakata: {e}");
            d.say(format!("Utakata no longer sees changes from outside: {e}"));
        }
    });

    let (d, t) = (desk.clone(), desk.clone());
    let end = utakata_face::run_with(
        keep,
        theirs,
        wishes,
        move |w| {
            let _ = d.wake.set(w);
        },
        Box::new(move || taste(&t)),
    );
    let _ = fs::remove_file(line::door());
    stop_collecting(&desk);
    end.map_err(plain)
}

fn said_wrong(desk: &Desk, wrong: &[String]) {
    if let Some(first) = wrong.first() {
        let more =
            if wrong.len() > 1 { format!(" (and {} more: utakata settings)", wrong.len() - 1) } else { String::new() };
        desk.say(format!("utakata.toml, {first}{more}"));
    }
}

// --- Requests from the command line

fn listen(desk: &Arc<Desk>, door: UnixListener) {
    for one in door.incoming().flatten() {
        // Each in its own thread, so that a silent one does not block the others.
        let desk = desk.clone();
        thread::spawn(move || {
            let _ = one.set_read_timeout(Some(Duration::from_secs(5)));
            let _ = one.set_write_timeout(Some(Duration::from_secs(5)));
            if let Ok(what) = line::read(&one) {
                let (answer, last) = hear(&desk, &what);
                let _ = line::write_to(&one, &answer);
                if last {
                    desk.order(Order::Quit);
                }
            }
        });
    }
}

/// The answer, and whether Utakata quits after it.
fn hear(desk: &Arc<Desk>, what: &Value) -> (Value, bool) {
    if what["display"].as_str().is_some_and(|d| d != desk.display) {
        return (json!({"elsewhere": true}), true);
    }
    let text = |name: &str| what[name].as_str().unwrap_or("").to_string();
    let order = match what["do"].as_str().unwrap_or("") {
        "toggle" => Order::Toggle,
        "show" => Order::Show,
        "hide" => Order::Hide,
        "open" => Order::Open(text("note")),
        "new" => Order::New(text("text")),
        "append" => Order::Append(text("text")),
        "settings" => Order::Settings,
        "search" => Order::Search(text("words")),
        "quit" => return (json!({"ok": true}), true),
        "clocks" => return (json!({"clocks": desk.inside().clocks.json()}), false),
        "collect" => {
            let done = if what["on"] == true {
                start_collecting(desk).map(|_| true)
            } else {
                stop_collecting(desk);
                Ok(false)
            };
            return match done {
                Ok(on) => {
                    desk.order(Order::Collecting(on));
                    (json!({"ok": true}), false)
                }
                Err(e) => (json!({"error": e}), false),
            };
        }
        "copied" => {
            copied(desk, what["text"].as_str());
            return (json!({"ok": true}), false);
        }
        other => {
            return (
                json!({"error": format!("Utakata does not know {other:?}. An older version may still be running: \"utakata quit\" stops it")}),
                false,
            );
        }
    };
    if matches!(order, Order::Open(_) | Order::New(_) | Order::Search(_)) {
        desk.order(order);
        desk.order(Order::Show);
    } else {
        desk.order(order);
    }
    (json!({"ok": true}), false)
}

// --- Requests from the window

fn grant(desk: &Arc<Desk>, wishes: Receiver<Wish>) {
    for w in wishes {
        // What may take a while runs in its own thread, so that the next one need not wait.
        let aside = |f: fn(&Arc<Desk>, Wish) -> Result<(), String>, w: Wish| {
            let desk = desk.clone();
            thread::spawn(move || {
                if let Err(e) = f(&desk, w) {
                    desk.say(e)
                }
            });
        };
        match w {
            Wish::Copy(text) => {
                desk.inside().ours.clone_from(&text);
                if let Err(e) = copy(&text) {
                    desk.say(e)
                }
            }
            Wish::Collect(true) => {
                if let Err(e) = start_collecting(desk) {
                    desk.order(Order::Collecting(false));
                    desk.say(e)
                }
            }
            Wish::Collect(false) => stop_collecting(desk),
            Wish::Clock { note, name, end, running } => {
                let kept = desk.inside().clocks.set(Clock { note, name, end, running });
                if let Err(e) = kept {
                    desk.say(format!("The timer runs, but could not be saved and will not survive a restart: {e}"))
                }
                desk.again();
            }
            Wish::Open(_) => aside(open, w),
            Wish::Words(_) => aside(words, w),
            Wish::Send { .. } => aside(send, w),
            Wish::Run { .. } => aside(command, w),
            Wish::Rates => aside(rates, w),
            // If it cannot be kept, the hint comes once more another day.
            Wish::Taught(name) => {
                let _ = fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(state().join("hints"))
                    .and_then(|mut f| writeln!(f, "{name}"));
            }
            Wish::Set { name, value } => {
                let done = settings::row_named(&name).and_then(|r| {
                    settings::save(
                        r,
                        &match value {
                            Some(v) => r.typed(&v)?,
                            None => r.first(),
                        },
                    )
                });
                // The file is watched, but the change should show at once. One that could
                // not be saved is taken back in the window.
                if let Err(e) = done {
                    desk.say(format!("The setting was not changed: {e}"))
                }
                if let (new, wrong) = settings::load()
                    && wrong.is_empty()
                {
                    desk.inside().settings = new;
                }
                desk.order(Order::Kept);
                desk.order(Order::Changed);
            }
            // What was freed stays with the process otherwise. The window's thread is already asleep.
            Wish::Hidden => unsafe {
                libc::malloc_trim(0);
            },
        }
    }
}

fn open(_: &Arc<Desk>, w: Wish) -> Result<(), String> {
    let Wish::Open(what) = w else { return Ok(()) };
    let to = link(&what).ok_or(format!("{what} was not opened. Only web pages, mail addresses and files can be"))?;
    // The program it opens may run all day, so its output is not waited for.
    let end = Command::new("xdg-open")
        .arg(&to)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| missing("xdg-open", &e))?;
    if end.success() { Ok(()) } else { Err(format!("No program here opens {to}")) }
}
/// A path as it was before a space became %20.
fn decoded(path: &str) -> Option<String> {
    let mut parts = path.split('%');
    let mut out = parts.next()?.as_bytes().to_vec();
    for p in parts {
        out.push(u8::from_str_radix(p.get(..2).filter(|h| !h.starts_with('+'))?, 16).ok()?);
        out.extend_from_slice(&p.as_bytes()[2..]);
    }
    String::from_utf8(out).ok()
}
/// A note may come from somebody else, so only links that cannot start a program are opened.
fn link(what: &str) -> Option<String> {
    let small = what.trim().to_lowercase();
    if ["https://", "http://", "mailto:"].iter().any(|s| small.starts_with(s)) {
        return Some(what.trim().into());
    }
    let path = match what.trim().strip_prefix("file://") {
        Some(p) => PathBuf::from(decoded(p)?),
        None => spread(what.trim()),
    };
    (path.is_absolute() && path.exists() && path.extension().is_none_or(|e| e != "desktop"))
        .then(|| path.to_string_lossy().into())
}
fn words(desk: &Arc<Desk>, w: Wish) -> Result<(), String> {
    let Wish::Words(png) = w else { return Ok(()) };
    desk.order(Order::Append(picture::words(&png)?));
    Ok(())
}
fn rates(_: &Arc<Desk>, _: Wish) -> Result<(), String> {
    // watari writes the rates into a file that is watched, so the window hears of them.
    notes::ask_rates()
}
fn send(desk: &Arc<Desk>, w: Wish) -> Result<(), String> {
    let Wish::Send { note, to } = w else { return Ok(()) };
    let settings = desk.inside().settings.clone();
    let keep = notes::open(&settings)?;
    let n = keep.note(&note).ok_or("The note is gone")?;
    let path = give::save(n, &to, None, &settings)?;
    desk.say(format!("Saved as {}", give::short(&path)));
    Ok(())
}
fn command(desk: &Arc<Desk>, w: Wish) -> Result<(), String> {
    let Wish::Run { name, note, text, at, args } = w else { return Ok(()) };
    let (patience, title) = {
        let s = desk.inside().settings.clone();
        (s.patience, notes::open(&s)?.note(&note).map(|n| notes::title(&n.text)).unwrap_or_default())
    };
    match commands::run(
        &name,
        &Given { text: &text, note: &note, title: &title, args: &args },
        Duration::from_secs(patience as u64),
    )? {
        Gave::Instead(new) => desk.order(Order::Came { note, given: text, at, text: new }),
        Gave::Add(text) => desk.order(Order::Put { note, text }),
        Gave::Say(text) => desk.say(text),
        Gave::Nothing => desk.say(format!("::{name} printed nothing, so nothing changed")),
    }
    Ok(())
}

// --- Collecting

fn start_collecting(desk: &Arc<Desk>) -> Result<(), String> {
    // If watari cannot answer this, nothing would ever be collected: say so at once.
    may_keep()?;
    let mut inside = desk.inside();
    if inside.collecting.is_some() {
        return Ok(());
    }
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let watch = Command::new("wl-paste")
        .args(["--no-newline", "--type", "text", "--watch"])
        .arg(me)
        .arg("copied")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .spawn()
        .map_err(|e| missing("wl-paste", &e))?;
    let minutes = inside.settings.collect;
    // The notification stays while it collects, also when the window is hidden.
    let title = "Collecting what you copy";
    let body = format!(
        "Each copy is added to the note in front. This ends after {} without one. What a password manager marks as secret is never collected, nor copies from programs you left out.",
        commands::many(minutes as usize, "minute")
    );
    let shown = bell::tell(&bell::Tell { title, body: &body, actions: &[("stop", "Stop")], stays: true }).ok();
    let id = shown.as_ref().map(|c| c.id() as i32);
    if let Some(mut c) = shown {
        let desk = desk.clone();
        thread::spawn(move || {
            if bell::answer(&mut c).as_deref() == Some("stop") {
                stop_collecting(&desk);
                desk.order(Order::Collecting(false));
            }
        });
    }
    inside.collecting = Some(Collecting {
        watch,
        shown: id,
        begun: false,
        last: String::new(),
        until: now() + minutes as u64 * 60_000,
    });
    drop(inside);
    desk.again();
    Ok(())
}

fn stop_collecting(desk: &Desk) {
    let was = desk.inside().collecting.take();
    if let Some(mut c) = was {
        let _ = c.watch.kill();
        let _ = c.watch.wait();
        // Interrupted, notify-send takes its notification back.
        if let Some(id) = c.shown {
            unsafe { libc::kill(id, libc::SIGINT) };
        }
    }
}

/// Something was copied. `None`: it is not text, or must not be kept.
fn copied(desk: &Desk, text: Option<&str>) {
    let mut inside = desk.inside();
    let (ours, minutes) = (inside.ours.clone(), inside.settings.collect);
    let Some(c) = inside.collecting.as_mut() else { return };
    let begun = std::mem::replace(&mut c.begun, true);
    let Some(text) = text.filter(|t| begun && !t.trim().is_empty() && *t != ours && *t != c.last) else { return };
    c.last = text.into();
    c.until = now() + minutes as u64 * 60_000;
    let text = text.trim_end().to_string();
    drop(inside);
    desk.again();
    desk.order(Order::Append(text));
}

// --- Timers, and changes from outside

fn ring(desk: &Arc<Desk>, c: Clock, loud: bool) {
    let desk = desk.clone();
    desk.order(Order::Rang { note: c.note.clone(), name: c.name.clone() });
    thread::spawn(move || {
        let late = now().saturating_sub(c.end.unwrap_or(0));
        if late > clocks::LATE {
            let body = format!("It ended at {}, while the computer was off or asleep", when(c.end.unwrap_or(0), now()));
            let name = if c.name.is_empty() { "Timer" } else { &c.name };
            if let Ok(mut told) = bell::tell(&bell::Tell { title: name, body: &body, actions: &[], stays: false }) {
                let _ = told.wait();
            }
            return;
        }
        match bell::ring(&c.name, loud) {
            Ok(Some(a)) if a == "more" => {
                let kept = desk.inside().clocks.set(Clock { end: Some(now() + 60_000), running: true, ..c });
                if let Err(e) = kept {
                    desk.say(e.to_string())
                }
                desk.again();
            }
            Ok(Some(a)) if a == "open" => {
                desk.order(Order::Open(c.note));
                desk.order(Order::Show);
            }
            Ok(_) => {}
            Err(e) => desk.say(format!("{} has ended. {e}", if c.name.is_empty() { "A timer" } else { &c.name })),
        }
    });
}

const SEEN: u32 = libc::IN_CLOSE_WRITE
    | libc::IN_MOVED_TO
    | libc::IN_MOVED_FROM
    | libc::IN_CREATE
    | libc::IN_DELETE
    | libc::IN_ONLYDIR;

/// The folders to watch, and the files in each that matter. The notes are not among
/// them: the window watches those itself.
fn folders() -> Vec<(PathBuf, &'static [&'static str])> {
    vec![
        (config(), &["utakata.toml", "commands"]),
        (ghostty::folder(), &["config", "config.ghostty"]),
        (commands::folder(), &[]),
        (states().join("xw"), &["theme", "accent"]),
        (states().join("watari"), &["rates.json"]),
        (states(), &["island.json", "xw", "watari"]),
    ]
}

struct Folders {
    fd: OwnedFd,
    all: Vec<(i32, PathBuf, &'static [&'static str])>,
}
impl Folders {
    fn fd() -> io::Result<OwnedFd> {
        let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC | libc::IN_NONBLOCK) };
        if fd < 0 { Err(io::Error::last_os_error()) } else { Ok(unsafe { OwnedFd::from_raw_fd(fd) }) }
    }
    /// Folders that are missing are tried again whenever something changes.
    fn add(&mut self, all: Vec<(PathBuf, &'static [&'static str])>) {
        self.all = all
            .into_iter()
            .filter_map(|(path, names)| {
                let c = std::ffi::CString::new(path.as_os_str().as_encoded_bytes()).ok()?;
                // A folder that is already watched gets the same number again.
                let id = unsafe { libc::inotify_add_watch(self.fd.as_raw_fd(), c.as_ptr(), SEEN) };
                (id >= 0).then_some((id, path, names))
            })
            .collect();
    }
    /// The folders and files that changed.
    fn read(&self) -> Vec<(PathBuf, String)> {
        let (mut found, mut part) = (vec![], [0u8; 16384]);
        loop {
            let n = unsafe { libc::read(self.fd.as_raw_fd(), part.as_mut_ptr().cast(), part.len()) };
            if n <= 0 {
                return found;
            }
            let (mut at, n) = (0, n as usize);
            const HEAD: usize = size_of::<libc::inotify_event>();
            while at + HEAD <= n {
                let e: libc::inotify_event = unsafe { std::ptr::read_unaligned(part.as_ptr().add(at).cast()) };
                let end = (at + HEAD + e.len as usize).min(n);
                let name = String::from_utf8_lossy(&part[at + HEAD..end]).trim_end_matches('\0').to_string();
                at = end;
                if e.mask & libc::IN_Q_OVERFLOW != 0 {
                    // Too many events at once, and some were lost: everything may have changed.
                    found.extend(self.all.iter().map(|(_, p, _)| (p.clone(), String::new())));
                }
                if let Some((_, path, names)) = self.all.iter().find(|(id, ..)| *id == e.wd)
                    && (names.is_empty() || names.contains(&name.as_str()) || name.is_empty())
                {
                    found.push((path.clone(), name));
                }
            }
        }
    }
}

/// Sets the one timer for everything that is due. It goes by the time of day, so it is
/// right after the computer slept.
fn set(timer: &OwnedFd, at: Option<u64>) {
    let mut t: libc::itimerspec = unsafe { std::mem::zeroed() };
    if let Some(at) = at {
        let at = at.max(1);
        t.it_value = libc::timespec { tv_sec: (at / 1000) as _, tv_nsec: (at % 1000 * 1_000_000) as _ };
    }
    unsafe { libc::timerfd_settime(timer.as_raw_fd(), libc::TFD_TIMER_ABSTIME, &t, std::ptr::null_mut()) };
}

fn watch(desk: &Arc<Desk>, hear: OwnedFd) -> io::Result<()> {
    let timer = unsafe { libc::timerfd_create(libc::CLOCK_REALTIME, libc::TFD_CLOEXEC | libc::TFD_NONBLOCK) };
    if timer < 0 {
        return Err(io::Error::last_os_error());
    }
    let timer = unsafe { OwnedFd::from_raw_fd(timer) };
    let mut folders = Folders { fd: Folders::fd()?, all: vec![] };
    folders.add(self::folders());
    let mut hear = fs::File::from(hear);
    loop {
        due(desk);
        let next = {
            let i = desk.inside();
            i.clocks.next().into_iter().chain(i.collecting.as_ref().map(|c| c.until)).chain([i.tidy]).min()
        };
        set(&timer, next);
        let mut fds = [timer.as_raw_fd(), folders.fd.as_raw_fd(), hear.as_raw_fd()].map(|fd| libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        });
        if unsafe { libc::poll(fds.as_mut_ptr(), 3, -1) } < 0 {
            let e = io::Error::last_os_error();
            if e.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Err(e);
        }
        if fds[0].revents != 0 {
            let mut n = 0u64;
            unsafe { libc::read(timer.as_raw_fd(), (&raw mut n).cast(), 8) };
        }
        if fds[2].revents != 0 {
            let mut all = [0u8; 64];
            let n = hear.read(&mut all).unwrap_or(0);
            if all[..n].contains(&b'q') {
                desk.order(Order::Quit);
            }
        }
        if fds[1].revents != 0 {
            // Saving a file takes a program several steps; wait for the last.
            thread::sleep(Duration::from_millis(15));
            let seen = folders.read();
            if !seen.is_empty() {
                changed(desk, &seen);
            }
            folders.add(self::folders());
        }
    }
}

fn due(desk: &Arc<Desk>) {
    let now = now();
    let (over, loud, quiet) = {
        let mut i = desk.inside();
        if i.tidy <= now {
            i.tidy = now + 3_600_000;
            // Summer time, or a journey.
            let offset = moment(now).offset;
            if std::mem::replace(&mut i.offset, offset) != offset {
                desk.order(Order::Changed);
            }
            let s = i.settings.clone();
            thread::spawn(move || {
                // It is tried again in an hour, and the window tells of a folder that is gone.
                if let Err(e) = notes::tidy(&s, now) {
                    eprintln!("utakata: {e}")
                }
            });
        }
        let over = i.clocks.over(now);
        (over, i.settings.bell, i.collecting.as_ref().is_some_and(|c| c.until <= now))
    };
    for c in over {
        ring(desk, c, loud);
    }
    if quiet {
        stop_collecting(desk);
        desk.order(Order::Collecting(false));
        desk.say("Collecting has stopped: nothing was copied for a while");
    }
}

fn changed(desk: &Desk, seen: &[(PathBuf, String)]) {
    let own = config();
    let of = |p: &Path| seen.iter().any(|(at, _)| at == p);
    if of(&own) || of(&commands::folder()) {
        let (new, wrong) = settings::load();
        let mut i = desk.inside();
        let moved = i.settings.folder() != new.folder();
        i.settings = new;
        i.tidy = 0;
        drop(i);
        said_wrong(desk, &wrong);
        if moved {
            desk.say("Restart Utakata to use the new folder: \"utakata quit\", then \"utakata\"");
        }
    }
    desk.order(Order::Changed);
}

#[cfg(test)]
mod tests {
    use super::*;
    /// In a process of its own, since the folder is in the environment.
    #[test]
    fn a_second_one_leaves_when_the_first_answers() {
        if var("UTAKATA_TRY").is_some() {
            return assert!(alone("wayland-7", true).unwrap().is_none());
        }
        let dir = std::env::temp_dir().join(format!("utakata-alone-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let first = fs::File::create(dir.join("utakata.lock")).unwrap();
        assert_eq!(unsafe { libc::flock(first.as_raw_fd(), libc::LOCK_EX) }, 0);
        let mut second = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "stay::tests::a_second_one_leaves_when_the_first_answers"])
            .env("UTAKATA_TRY", "1")
            .env("XDG_RUNTIME_DIR", &dir)
            .spawn()
            .unwrap();
        // The first one is still starting.
        thread::sleep(Duration::from_millis(200));
        assert!(second.try_wait().unwrap().is_none());
        let door = UnixListener::bind(dir.join("utakata.sock")).unwrap();
        thread::spawn(move || {
            for one in door.incoming().flatten() {
                let _ = line::read(&one).and_then(|_| line::write_to(&one, &json!({"clocks": []})));
            }
        });
        for _ in 0..100 {
            if let Some(end) = second.try_wait().unwrap() {
                fs::remove_dir_all(&dir).unwrap();
                return assert!(end.success());
            }
            thread::sleep(Duration::from_millis(50));
        }
        let _ = second.kill();
        panic!("it waits for ever");
    }
    #[test]
    fn only_what_starts_nothing_is_opened() {
        assert_eq!(link(" https://a.org/x ").as_deref(), Some("https://a.org/x"));
        assert_eq!(link("mailto:x@example.org").as_deref(), Some("mailto:x@example.org"));
        assert_eq!(link("/tmp").as_deref(), Some("/tmp"));
        assert_eq!(link("file:///tmp").as_deref(), Some("/tmp"));
        let dir = std::env::temp_dir().join(format!("utakata link-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        for name in ["Plän 1.pdf", "x.desktop", "50%25.txt"] {
            fs::write(dir.join(name), "").unwrap();
        }
        let at = |name: &str| format!("{}/{name}", dir.display());
        let web = |name: &str| format!("file://{}", at(name).replace(' ', "%20"));
        assert_eq!(link(&web("Pl%C3%A4n%201.pdf")), Some(at("Plän 1.pdf")));
        assert_eq!(link(&at("50%25.txt")), Some(at("50%25.txt")));
        for bad in ["x.desktop", "x%2Edesktop", "x.%64esktop", "%", "%zz", "%FF"] {
            assert_eq!(link(&web(bad)), None, "{bad}");
        }
        fs::remove_dir_all(&dir).unwrap();
        for bad in ["javascript:alert(1)", "tmp", "/there/is/nothing", "--help", "steam://run/1", ""] {
            assert_eq!(link(bad), None, "{bad}");
        }
    }
}
