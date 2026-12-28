//! A stand-in for a graphics card, for a program that uses the kernel's DRM. Load it with LD_PRELOAD.
//!
//!   PLAYED_CARD=cards/NAME       which one; without it this library does nothing
//!   PLAYED_HABITS=habits         how its driver behaves
//!   PLAYED_SCREENS=1920x1080@60,1280x720     the screens on its connectors
//!   PLAYED_ORDERS=FILE  PLAYED_LOG=FILE      it reads orders from the first (see `obey`) and answers in the second
//!   PLAYED_RELEASE=535           NVIDIA's driver of this release instead of the recording's
//!   PLAYED_MORE='away-turns-off=0'           habits other than those in the file
//!   PLAYED_FAULTS='flip EBUSY 1/50; late 2 1/20'   PLAYED_SEED=1
//!
//! Two cards: PLAYED_CARD=cards/A,cards/B, and then a value for each of them, separated by |:
//!   PLAYED_SCREENS='1920x1080|1280x720' an empty value means no screens
//!   PLAYED_FAULTS='|open ENODEV; wake 3000'    the second cannot be opened, and then takes 3 s
//!   PLAYED_NUMBERS='1|0'         their N in /dev/dri/cardN; the kernel numbers cards in the order it finds them
//!   PLAYED_BOOT='1|0'            boot_vga of their PCI devices; - for one that has no such file (only
//!       those of class 0300 have it: pci-sysfs.c, pci_dev_attrs_are_visible). With a d, as in '-d|1', the card itself has boot_display
//!   PLAYED_RELEASE and PLAYED_MORE likewise
//!   PLAYED_AWAY='|1'             1 for one that is not plugged in yet; the order `on 1 arrive` brings it
//!
//! /dev/dri/card0 is then this card. Programs in C are caught where they call libc. Rust
//! programs make some system calls themselves, so a seccomp filter sends here those that come
//! from the program's own code. Calls from anywhere else, and the programs it starts, are
//! left alone. IT IS NOT THE REAL CARD: it only follows the rules written down here.

mod card;
mod drawn;
mod profile;
mod seat;

use card::{Card, Desk, desk, desks};
use libc::{c_char, c_int, c_void};
use std::ffi::{CStr, CString};
use std::sync::OnceLock;
use std::sync::atomic::Ordering::SeqCst;

/// The next function of this name after ours.
pub fn real(name: &CStr) -> *mut c_void {
    static FIND: OnceLock<usize> = OnceLock::new();
    let find = *FIND.get_or_init(|| {
        unsafe extern "C" {
            fn dlvsym(h: *mut c_void, n: *const c_char, v: *const c_char) -> *mut c_void;
        }
        // SAFETY: dlsym by its version, as plain dlsym is ours; one of these is the first on each machine.
        unsafe {
            [c"GLIBC_2.34", c"GLIBC_2.17", c"GLIBC_2.2.5"]
                .iter()
                .map(|v| dlvsym(libc::RTLD_NEXT, c"dlsym".as_ptr(), v.as_ptr()))
                .find(|p| !p.is_null())
                .expect("dlsym") as usize
        }
    });
    // SAFETY: what was found is dlsym.
    unsafe {
        std::mem::transmute::<usize, extern "C" fn(*mut c_void, *const c_char) -> *mut c_void>(find)(
            libc::RTLD_NEXT,
            name.as_ptr(),
        )
    }
}
/// The real function of this name, with this form.
#[macro_export]
macro_rules! real {
    ($name:ident($($a:ty),*) -> $r:ty) => {{
        static AT: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
        let at = *AT.get_or_init(|| $crate::real(CString::new(stringify!($name)).unwrap().as_c_str()) as usize);
        // SAFETY: a function of that name has this form.
        std::mem::transmute::<usize, unsafe extern "C" fn($($a),*) -> $r>(at)
    }};
}

unsafe fn real_mmap(at: *mut c_void, len: usize, prot: c_int, flags: c_int, fd: c_int, from: i64) -> *mut c_void {
    unsafe { libc::syscall(libc::SYS_mmap, at, len, prot, flags, fd, from) as *mut c_void }
}
pub fn inode(fd: c_int) -> u64 {
    // SAFETY: a value of its own that the call fills.
    unsafe {
        let mut s = std::mem::zeroed::<libc::stat>();
        if libc::syscall(libc::SYS_fstat, fd, &mut s) < 0 { 0 } else { s.st_ino }
    }
}

/// Libraries are told another driver name than the program itself: PLAYED_NAMELESS.
static NAMELESS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Which card a file is of, and whether that card is still the one it was opened on.
fn card_of(fd: c_int) -> Option<(&'static Desk, bool)> {
    if fd <= 2 || desks().is_empty() {
        return None;
    }
    let i = inode(fd);
    desks().iter().find_map(|d| {
        let files = d.files.read().unwrap();
        files.iter().position(|f| f.1 == i).map(|n| (d, n + 1 == files.len()))
    })
}
/// The program opens a card: a file, or an error number below 0.
pub fn open_card(d: &'static Desk) -> c_int {
    let woken = d.card.lock().unwrap().opened();
    match woken {
        Err(e) => return -e,
        Ok(t) => std::thread::sleep(t),
    }
    // SAFETY: a copy of our own file.
    unsafe { libc::fcntl(d.files.read().unwrap().last().unwrap().0, libc::F_DUPFD_CLOEXEC, 0) }
}
/// The version of NVIDIA's driver as the system gives it, as some programs do not ask the driver for it.
static VERSION: OnceLock<String> = OnceLock::new();
/// The two ends of a new file for a card: the program's with its inode, and the card's.
fn new_file() -> ((c_int, u64), c_int) {
    let mut ends = [0; 2];
    // SAFETY: plain calls; the files are ours, and high up, out of the program's way.
    unsafe {
        libc::socketpair(
            libc::AF_UNIX,
            libc::SOCK_SEQPACKET | libc::SOCK_NONBLOCK | libc::SOCK_CLOEXEC,
            0,
            ends.as_mut_ptr(),
        );
        ends = ends.map(|e| {
            let h = libc::fcntl(e, libc::F_DUPFD_CLOEXEC, 200);
            libc::close(e);
            h
        });
    }
    ((ends[0], inode(ends[0])), ends[1])
}
/// Which card a path means, and which of its two nodes.
fn node(path: *const c_char) -> Option<(&'static Desk, u64)> {
    if desks().is_empty() || path.is_null() {
        return None;
    }
    // SAFETY: the program gave it as a path.
    let path = unsafe { CStr::from_ptr(path) }.to_str().ok()?;
    let number = |p: &str| p.parse::<u64>().ok();
    let minor = match path.strip_prefix("/dev/dri/") {
        Some(p) => p
            .strip_prefix("card")
            .and_then(number)
            .filter(|n| *n < 64)
            .or(p.strip_prefix("renderD").and_then(number).filter(|n| *n >= 128))?,
        None => number(path.strip_prefix("/sys/dev/char/226:")?.strip_suffix("/device/drm")?)? & 63,
    };
    desks().iter().find(|d| d.number as u64 == minor & 63 && d.here.load(SeqCst)).map(|d| (d, minor))
}
unsafe fn dress(s: *mut libc::stat, minor: u64) {
    unsafe {
        ((*s).st_mode, (*s).st_rdev) = (libc::S_IFCHR | 0o660, libc::makedev(226, minor as u32));
    }
}

/// The connectors as files, for a program that reads them rather than wake the card: /sys/class/drm/cardN-CONNECTOR/status
/// (drm_sysfs.c). They lie beside the log; without a log there are none.
static PLUGS: OnceLock<CString> = OnceLock::new();
fn plugs_as_files(d: &Desk, c: &Card) {
    let Some(all) = PLUGS.get().and_then(|p| p.to_str().ok()) else { return };
    for (name, screen) in c.plug_names() {
        let folder = format!("{all}/card{}-{name}", d.number);
        if !d.here.load(SeqCst) {
            let _ = std::fs::remove_dir_all(&folder);
            continue;
        }
        let status = if screen { "connected\n" } else { "disconnected\n" };
        std::fs::create_dir_all(&folder)
            .and_then(|_| std::fs::write(format!("{folder}/status"), status))
            .unwrap_or_else(|e| panic!("{folder}: {e}"));
    }
}
/// Where a path in /sys/class/drm lies here.
unsafe fn plugs_at(path: *const c_char) -> Option<CString> {
    unsafe {
        let all = PLUGS.get().filter(|_| !path.is_null())?;
        let rest = CStr::from_ptr(path).to_bytes().strip_prefix(b"/sys/class/drm")?;
        CString::new([all.as_bytes(), rest].concat()).ok()
    }
}

/// The calls a file can get, for those that came in through the filter. Below 0: an error number.
unsafe fn called(nr: i64, a: [u64; 6]) -> i64 {
    unsafe {
        let raw = |r: i64| if r < 0 { -(*libc::__errno_location() as i64) } else { r };
        match nr {
            libc::SYS_ioctl => match on_ioctl(a[0] as c_int, a[1] as u32, a[2] as *mut c_void) {
                Some(r) => r as i64,
                None => raw(libc::syscall(nr, a[0], a[1], a[2])),
            },
            libc::SYS_fstat => {
                let r = raw(libc::syscall(nr, a[0], a[1]));
                if let (0, Some((d, _))) = (r, card_of(a[0] as c_int)) {
                    dress(a[1] as *mut libc::stat, d.number as u64)
                }
                r
            }
            libc::SYS_newfstatat => match node(a[1] as *const c_char) {
                Some((_, minor)) => {
                    *(a[2] as *mut libc::stat) = std::mem::zeroed();
                    dress(a[2] as *mut libc::stat, minor);
                    0
                }
                None => raw(libc::syscall(nr, a[0], a[1], a[2], a[3])),
            },
            _ => raw(libc::syscall(nr, a[0], a[1], a[2], a[3], a[4], a[5])),
        }
    }
}

unsafe fn on_ioctl(fd: c_int, request: u32, arg: *mut c_void) -> Option<c_int> {
    unsafe {
        if desks().is_empty() {
            return None;
        }
        match (request >> 8) as u8 {
            b'd' => match card_of(fd)? {
                (d, true) => Some(card::ioctl(d, request, arg)),
                // the card this file was opened on was pulled out
                _ => Some(-libc::ENODEV),
            },
            // questions about a dma-buf's fences: the processor draws everything, so all of them are done
            b'b' => {
                let ours = desks().iter().any(|d| d.card.lock().unwrap().inodes.contains_key(&inode(fd)));
                ours.then(|| {
                    if request & 0xff == 2 {
                        *arg.cast::<i32>().add(1) = libc::eventfd(1, libc::EFD_CLOEXEC)
                    }
                    0
                })
            }
            _ => None,
        }
    }
}

unsafe extern "C" fn trapped(_: c_int, _: *mut libc::siginfo_t, context: *mut c_void) {
    unsafe {
        let c = &mut *context.cast::<libc::ucontext_t>();
        let errno = *libc::__errno_location();
        #[cfg(target_arch = "aarch64")]
        {
            let r = &mut c.uc_mcontext.regs;
            r[0] = called(r[8] as i64, [r[0], r[1], r[2], r[3], r[4], r[5]]) as u64;
        }
        #[cfg(target_arch = "x86_64")]
        {
            let r = &mut c.uc_mcontext.gregs;
            let a = [libc::REG_RDI, libc::REG_RSI, libc::REG_RDX, libc::REG_R10, libc::REG_R8, libc::REG_R9]
                .map(|n| r[n as usize] as u64);
            r[libc::REG_RAX as usize] = called(r[libc::REG_RAX as usize], a);
        }
        *libc::__errno_location() = errno;
    }
}

/// Sends the calls that the program's own code makes, not its libraries', to `trapped`.
unsafe fn catch_own_calls() {
    unsafe {
        let exe = std::fs::read_link("/proc/self/exe").unwrap();
        let maps = std::fs::read_to_string("/proc/self/maps").unwrap();
        let ranges = maps.lines().filter(|l| l.contains(" r-xp ") && l.ends_with(exe.to_str().unwrap())).map(|l| {
            let (from, to) = l.split(' ').next().unwrap().split_once('-').unwrap();
            (u64::from_str_radix(from, 16).unwrap(), u64::from_str_radix(to, 16).unwrap())
        });
        // a comparison sees 32 bits, so a range over such an edge becomes two
        let halves: Vec<(u32, u32, u32)> = ranges
            .flat_map(|(a, b)| {
                (a >> 32..=(b - 1) >> 32).map(move |h| {
                    (
                        h as u32,
                        if h == a >> 32 { a as u32 } else { 0 },
                        if h == (b - 1) >> 32 { (b - 1) as u32 } else { u32::MAX },
                    )
                })
            })
            .collect();
        let (load, equal, over, end) = (
            (libc::BPF_LD | libc::BPF_W | libc::BPF_ABS) as u16,
            (libc::BPF_JMP | libc::BPF_JEQ | libc::BPF_K) as u16,
            (libc::BPF_JMP | libc::BPF_JGT | libc::BPF_K) as u16,
            (libc::BPF_RET | libc::BPF_K) as u16,
        );
        let atleast = (libc::BPF_JMP | libc::BPF_JGE | libc::BPF_K) as u16;
        let f = |code, k, jt, jf| libc::sock_filter { code, jt, jf, k };
        let (allow, trap) = (f(end, 0x7fff0000, 0, 0), f(end, 0x00030000, 0, 0));
        let mut p = vec![];
        for (high, low, last) in halves {
            // the address of the call: is it in this range? if not, on to what follows these fourteen
            p.extend([
                f(load, 12, 0, 0),
                f(equal, high, 0, 12),
                f(load, 8, 0, 0),
                f(atleast, low, 0, 10),
                f(over, last, 9, 0),
                f(load, 0, 0, 0),
                f(equal, libc::SYS_fstat as u32, 6, 0),
                f(equal, libc::SYS_newfstatat as u32, 5, 0),
                f(equal, libc::SYS_ioctl as u32, 0, 5),
                // the second letter of the request: d is DRM, b a dma-buf
                f(load, 24, 0, 0),
                f((libc::BPF_ALU | libc::BPF_AND | libc::BPF_K) as u16, 0xff00, 0, 0),
                f(equal, 0x6400, 1, 0),
                f(equal, 0x6200, 0, 1),
            ]);
            p.push(trap);
        }
        p.push(allow);
        let mut a = std::mem::zeroed::<libc::sigaction>();
        a.sa_sigaction = trapped as *const () as usize;
        a.sa_flags = libc::SA_SIGINFO | libc::SA_NODEFER;
        libc::sigaction(libc::SIGSYS, &a, std::ptr::null_mut());
        libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0);
        let program = libc::sock_fprog { len: p.len() as u16, filter: p.as_mut_ptr() };
        assert_eq!(
            libc::prctl(libc::PR_SET_SECCOMP, libc::SECCOMP_MODE_FILTER, &program),
            0,
            "the stand-in cannot catch this program's calls"
        );
    }
}

#[used]
#[unsafe(link_section = ".init_array")]
static START: extern "C" fn() = start;

extern "C" fn start() {
    let Ok(names) = std::env::var("PLAYED_CARD") else { return };
    // so that the programs this one starts do not get the stand-in
    // SAFETY: called while the program loads us, before it has a second thread.
    unsafe { std::env::remove_var("LD_PRELOAD") };
    unsafe { std::env::remove_var("PLAYED_CARD") };
    let get = |n: &str| std::env::var(n).unwrap_or_default();
    let read = |n: &str| std::fs::read_to_string(n).unwrap_or_else(|e| panic!("{n}: {e}"));
    let habits = get("PLAYED_HABITS");
    let habits = if habits.is_empty() { String::new() } else { read(&habits) };
    // what is said of card N of several
    let of = |n: &str, which: usize| get(n).split('|').nth(which).unwrap_or_default().trim().to_string();
    let log = std::fs::File::create(get("PLAYED_LOG")).ok();
    NAMELESS.store(!get("PLAYED_NAMELESS").is_empty(), std::sync::atomic::Ordering::Relaxed);
    let names: Vec<_> = names.split(',').collect();
    let seed = get("PLAYED_SEED").parse().unwrap_or(1);
    let all: Vec<Desk> = names
        .iter()
        .enumerate()
        .map(|(n, name)| {
            let (text, habits, log) = (read(name), habits.clone(), log.as_ref().and_then(|l| l.try_clone().ok()));
            let file_name = name.rsplit('/').next().unwrap().to_string();
            let (release, more) = (of("PLAYED_RELEASE", n).parse().ok(), of("PLAYED_MORE", n).replace(',', " "));
            let screens: Vec<_> = of("PLAYED_SCREENS", n).split(',').filter_map(profile::Screen::read).collect();
            let make = move |events| {
                let mut c = Card::new(
                    profile::Profile::read(&text, &habits, &file_name, release, &more),
                    &screens,
                    events,
                    log.as_ref().and_then(|l| l.try_clone().ok()),
                    seed + n as u64,
                );
                if n > 0 {
                    c.name = format!("on {n}: ")
                }
                c
            };
            let (file, events) = new_file();
            let mut c = make(events);
            if c.p.driver.0 == "nvidia-drm" {
                let _ = VERSION.set(format!("{}.{}\n", c.p.release, if c.p.release < 560 { "99.01" } else { "99.02" }));
            }
            of("PLAYED_FAULTS", n)
                .split(';')
                .filter(|f| !f.trim().is_empty())
                .for_each(|f| assert!(c.fault(&f.split_whitespace().collect::<Vec<_>>()), "no such fault: {f}"));
            let number = of("PLAYED_NUMBERS", n).parse().unwrap_or(n as u32);
            // a single card has no boot_vga file, like most outside of PCs
            let boot = match (of("PLAYED_BOOT", n).trim_end_matches('d'), names.len(), n) {
                ("1", ..) => Some(c"1"),
                ("0", ..) => Some(c"0"),
                ("", 2.., 0) => Some(c"1"),
                ("", 2.., _) => Some(c"0"),
                _ => None,
            };
            let text = |t: String| CString::new(t).unwrap();
            Desk {
                card: c.into(),
                woken: Default::default(),
                files: vec![file].into(),
                number,
                here: (of("PLAYED_AWAY", n) != "1").into(),
                boot,
                boot_display: of("PLAYED_BOOT", n).ends_with('d'),
                places: card::Places {
                    sys: text(format!("/sys/devices/played/drm/card{number}")),
                    node: text(format!("/dev/dri/card{number}")),
                    name: text(format!("card{number}")),
                },
                again: Box::new(make),
            }
        })
        .collect();
    let log = get("PLAYED_LOG");
    if !log.is_empty() {
        let all = format!("{log}.plugs");
        let _ = std::fs::remove_dir_all(&all);
        std::fs::create_dir_all(&all).unwrap_or_else(|e| panic!("{all}: {e}"));
        let _ = PLUGS.set(CString::new(all).unwrap());
    }
    card::set(all);
    desks().iter().for_each(|d| plugs_as_files(d, &d.card.lock().unwrap()));
    desks().iter().for_each(|d| drop(std::thread::spawn(|| card::beats(d))));
    let orders = get("PLAYED_ORDERS");
    if !orders.is_empty() {
        let path = CString::new(orders.clone()).unwrap();
        // SAFETY: a plain call.
        unsafe { libc::mkfifo(path.as_ptr(), 0o600) };
        std::thread::spawn(move || {
            loop {
                use std::io::BufRead;
                let Ok(f) = std::fs::File::open(&orders) else { return };
                std::io::BufReader::new(f).lines().map_while(Result::ok).for_each(|l| obey(&l));
            }
        });
    }
    // SAFETY: before the program itself runs.
    unsafe { catch_own_calls() };
}

/// plug N SIZE, unplug N; link N (its link must be trained again); away, back; sleep SECONDS [forget]; forget; gone; lost; off
/// fault WHAT HOW [xN|1/N|always], faults none; photo N FILE.ppm; stats; pipes; has N PROPERTY VALUE (of the connector)
/// fault clock MHZ always: more than that for all its screens together is refused, as when a cable or the card is too slow
/// on N ...: any of these to card N of several, counted from 0 in the order of PLAYED_CARD; arrive: plugs in a card that was not there
fn obey(line: &str) {
    let mut w: Vec<&str> = line.split_whitespace().collect();
    let mut d = &desks()[0];
    if let ["on", n, ..] = w[..] {
        let Some(other) = n.parse::<usize>().ok().and_then(|n| desks().get(n)) else {
            return d.card.lock().unwrap().say(&format!("no such card: {line}"));
        };
        d = other;
        w.drain(..2);
    }
    let mut c = d.card.lock().unwrap();
    let mut good = true;
    match w[..] {
        ["plug", n, s] => c.plug(n.parse().unwrap_or(99), profile::Screen::read(s)),
        ["unplug", n] => c.plug(n.parse().unwrap_or(99), None),
        ["link", n] => c.unlink(n.parse().unwrap_or(99)),
        ["away"] => {
            drop(c);
            seat::away();
            c = d.card.lock().unwrap()
        }
        ["back"] => {
            drop(c);
            desks().iter().for_each(|d| d.card.lock().unwrap().hand_over(true));
            seat::back();
            c = d.card.lock().unwrap()
        }
        ["sleep", s, ref more @ ..] => {
            seat::slept(s.parse().unwrap_or(0));
            if more == ["forget"] {
                c.forget()
            }
        }
        ["has", n, name, value] => good = c.has(n.parse().unwrap_or(99), name, value.parse().unwrap_or(0)),
        ["forget"] => c.forget(),
        ["off"] => c.all_off(),
        ["gone"] => {
            c.gone = true;
            d.here.store(false, SeqCst);
            c.news.push_back("remove")
        }
        ["arrive"] => {
            let (file, events) = new_file();
            // the first time it is the one that was made at the start, with its faults
            if c.gone {
                (*c, _) = ((d.again)(events), d.files.write().unwrap().push(file))
            }
            d.here.store(true, SeqCst);
            c.news.push_back("add");
        }
        ["lost"] => c.lost += 1,
        ["faults", "none"] => c.no_faults(),
        ["fault", ref f @ ..] => good = c.fault(f),
        ["photo", n, file] => match c.photo(n.parse().unwrap_or(99)) {
            Some((w, h, rgb)) => {
                let new = format!("{file}.new");
                let whole = [format!("P6 {w} {h} 255\n").into_bytes(), rgb].concat();
                good = std::fs::write(&new, whole).and_then(|_| std::fs::rename(&new, file)).is_ok();
            }
            None => good = std::fs::write(file, "dark").is_ok(),
        },
        ["stats"] => {
            let all = c.counts.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ");
            c.say(&format!("stats {all}"));
        }
        // how many frames each pipe that is lit has shown
        ["pipes"] => {
            let all = c.shown_by();
            c.say(&format!("pipes {all}"))
        }
        ["say", ref t @ ..] => c.say(&t.join(" ")),
        _ => good = false,
    }
    if !good {
        c.say(&format!("not understood: {line}"))
    }
    let news = !c.news.is_empty();
    if news {
        plugs_as_files(d, &c)
    }
    drop(c);
    d.woken.notify_all();
    if news {
        seat::news()
    }
}

// What programs and libraries in C call.

/// # Safety
/// As in libc, here and below.
#[unsafe(no_mangle)]
unsafe extern "C" fn ioctl(fd: c_int, request: libc::c_ulong, arg: *mut c_void) -> c_int {
    unsafe {
        // Mesa asks for the driver's name to choose its own by. It must not take that of the real
        // card, whose own calls are not emulated here: for a name it does not know it draws by processor.
        let version = (request as u32 & 0xffff == 0x6400 && NAMELESS.load(std::sync::atomic::Ordering::Relaxed))
            .then(|| arg.cast::<drm_sys::drm_version>());
        let room = version.map_or(0, |v| (*v).name_len as usize);
        let done = on_ioctl(fd, request as u32, arg);
        if let (Some(v), Some(0)) = (version, done) {
            if !(*v).name.is_null() {
                std::ptr::copy_nonoverlapping(c"played".as_ptr(), (*v).name.cast(), room.min(6))
            }
            (*v).name_len = 6;
        }
        match done {
            Some(r) if r < 0 => {
                *libc::__errno_location() = -r;
                -1
            }
            Some(r) => r,
            None => libc::syscall(libc::SYS_ioctl, fd, request, arg) as c_int,
        }
    }
}
// Rust has no way to write the "..." of the real one; the three arguments come the same way.
#[allow(invalid_runtime_symbol_definitions)]
#[unsafe(no_mangle)]
unsafe extern "C" fn open(path: *const c_char, flags: c_int, mode: libc::mode_t) -> c_int {
    unsafe {
        if let Some(v) =
            VERSION.get().filter(|_| !path.is_null() && CStr::from_ptr(path) == c"/sys/module/nvidia_drm/version")
        {
            let fd = libc::memfd_create(c"played version".as_ptr(), libc::MFD_CLOEXEC);
            libc::pwrite(fd, v.as_ptr().cast(), v.len(), 0);
            return fd;
        }
        let plug = plugs_at(path);
        let path = plug.as_ref().map_or(path, |p| p.as_ptr());
        if let Some((d, _)) = node(path) {
            c_result(open_card(d) as i64)
        } else {
            libc::syscall(libc::SYS_openat, libc::AT_FDCWD, path, flags, mode) as c_int
        }
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn open64(path: *const c_char, flags: c_int, mode: libc::mode_t) -> c_int {
    unsafe { open(path, flags, mode) }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn opendir(path: *const c_char) -> *mut libc::DIR {
    unsafe {
        let plug = plugs_at(path);
        real!(opendir(*const c_char) -> *mut libc::DIR)(plug.as_ref().map_or(path, |p| p.as_ptr()))
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn mmap(at: *mut c_void, len: usize, prot: c_int, flags: c_int, fd: c_int, from: i64) -> *mut c_void {
    unsafe {
        if let Some((d, _)) = card_of(fd).filter(|_| from > 0) {
            let b = d.card.lock().unwrap().by_offset(from);
            return match b {
                Some(b) => real_mmap(at, len, prot, flags, b.fd, 0),
                None => {
                    *libc::__errno_location() = libc::EINVAL;
                    libc::MAP_FAILED
                }
            };
        }
        real_mmap(at, len, prot, flags, fd, from)
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn mmap64(
    at: *mut c_void,
    len: usize,
    prot: c_int,
    flags: c_int,
    fd: c_int,
    from: i64,
) -> *mut c_void {
    unsafe { mmap(at, len, prot, flags, fd, from) }
}
unsafe fn c_result(r: i64) -> c_int {
    unsafe {
        if r < 0 {
            *libc::__errno_location() = -r as i32;
            -1
        } else {
            r as c_int
        }
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn fstat(fd: c_int, s: *mut libc::stat) -> c_int {
    unsafe { c_result(called(libc::SYS_fstat, [fd as u64, s as u64, 0, 0, 0, 0])) }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn fstat64(fd: c_int, s: *mut libc::stat) -> c_int {
    unsafe { fstat(fd, s) }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn stat(path: *const c_char, s: *mut libc::stat) -> c_int {
    unsafe { c_result(called(libc::SYS_newfstatat, [libc::AT_FDCWD as u64, path as u64, s as u64, 0, 0, 0])) }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn stat64(path: *const c_char, s: *mut libc::stat) -> c_int {
    unsafe { stat(path, s) }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn statx(dir: c_int, path: *const c_char, flags: c_int, mask: u32, to: *mut libc::statx) -> c_int {
    unsafe {
        let r = libc::syscall(libc::SYS_statx, dir, path, flags, mask, to);
        let minor = node(path).map(|n| n.1).or_else(|| {
            (r == 0 && !path.is_null() && *path == 0).then(|| card_of(dir)).flatten().map(|d| d.0.number as u64)
        });
        let Some(minor) = minor else { return r as c_int };
        if r != 0 {
            *to = std::mem::zeroed()
        }
        ((*to).stx_mode, (*to).stx_rdev_major, (*to).stx_rdev_minor) =
            ((libc::S_IFCHR | 0o660) as u16, 226, minor as u32);
        0
    }
}
/// The signal that brings the program's own calls here stays ours: Minato would handle it, too,
/// and take it for a crash.
#[unsafe(no_mangle)]
unsafe extern "C" fn sigaction(which: c_int, new: *const libc::sigaction, old: *mut libc::sigaction) -> c_int {
    unsafe {
        let ours = which == libc::SIGSYS
            && !desks().is_empty()
            && !new.is_null()
            && (*new).sa_sigaction != trapped as *const () as usize;
        if ours {
            if !old.is_null() {
                *old = std::mem::zeroed()
            }
            return 0;
        }
        real!(sigaction(c_int, *const libc::sigaction, *mut libc::sigaction) -> c_int)(which, new, old)
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn dlsym(from: *mut c_void, name: *const c_char) -> *mut c_void {
    unsafe {
        let _ = real(c"dlsym");
        let found = find_real(from, name);
        if desk().is_some() && !found.is_null() { drawn::instead(CStr::from_ptr(name), found) } else { found }
    }
}
unsafe fn find_real(from: *mut c_void, name: *const c_char) -> *mut c_void {
    unsafe {
        let f = real!(dlsym(*mut c_void, *const c_char) -> *mut c_void);
        f(from, name)
    }
}
