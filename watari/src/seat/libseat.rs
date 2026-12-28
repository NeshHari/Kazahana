//! The machine's own seat: the card and the keyboards, as logind (or a seatd) gives them to the
//! session that is in front. libseat asks for them. All three desktops bring that library, so
//! Watari needs nothing more to be built or installed, and looks for it only when it runs.

use super::holder::Seat;
use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::io;
use std::os::fd::{FromRawFd, OwnedFd, RawFd};

type Raw = *mut c_void;
type Hears = extern "C" fn(Raw, *mut c_void);
#[repr(C)]
struct Listener {
    enable: Hears,
    disable: Hears,
}
/// Each time this session came to the front (true) or left it (false) since the last look. All of
/// them count: a desktop that was away for only a moment has lost its keyboards, and has to be told.
type Word = RefCell<Vec<bool>>;
extern "C" fn front(_: Raw, word: *mut c_void) {
    // Safe: it points to `Libseat::word`, which lives as long as the seat does.
    unsafe { (*(word as *const Word)).borrow_mut().push(true) }
}
extern "C" fn behind(_: Raw, word: *mut c_void) {
    unsafe { (*(word as *const Word)).borrow_mut().push(false) }
}

pub struct Libseat {
    seat: Raw,
    word: Box<Word>,
    _listener: Box<Listener>,
    open: unsafe extern "C" fn(Raw, *const c_char, *mut c_int) -> c_int,
    close: unsafe extern "C" fn(Raw, c_int) -> c_int,
    rest: unsafe extern "C" fn(Raw) -> c_int,
    go: unsafe extern "C" fn(Raw, c_int) -> c_int,
    look: unsafe extern "C" fn(Raw, c_int) -> c_int,
    end: unsafe extern "C" fn(Raw) -> c_int,
    fd: RawFd,
    pub name: String,
}

/// The function of that name. T has to be its type in libseat.h.
unsafe fn find<T>(library: Raw, name: &CStr) -> io::Result<T> {
    const { assert!(size_of::<T>() == size_of::<Raw>()) };
    let at = unsafe { libc::dlsym(library, name.as_ptr()) };
    if at.is_null() {
        return Err(io::Error::other(format!("libseat has no {}", name.to_string_lossy())));
    }
    Ok(unsafe { std::mem::transmute_copy::<Raw, T>(&at) })
}

impl Libseat {
    pub fn new() -> io::Result<Libseat> {
        // Safe: the names and types are those of libseat.h, unchanged since its first version.
        unsafe {
            let library = libc::dlopen(c"libseat.so.1".as_ptr(), libc::RTLD_NOW);
            if library.is_null() {
                return Err(io::Error::other("there is no libseat.so.1"));
            }
            let begin: unsafe extern "C" fn(*const Listener, *mut c_void) -> Raw = find(library, c"libseat_open_seat")?;
            let fd: unsafe extern "C" fn(Raw) -> c_int = find(library, c"libseat_get_fd")?;
            let name: unsafe extern "C" fn(Raw) -> *const c_char = find(library, c"libseat_seat_name")?;
            let mut all = Libseat {
                seat: std::ptr::null_mut(),
                word: Box::default(),
                _listener: Box::new(Listener { enable: front, disable: behind }),
                open: find(library, c"libseat_open_device")?,
                close: find(library, c"libseat_close_device")?,
                rest: find(library, c"libseat_disable_seat")?,
                go: find(library, c"libseat_switch_session")?,
                look: find(library, c"libseat_dispatch")?,
                end: find(library, c"libseat_close_seat")?,
                fd: -1,
                name: String::new(),
            };
            all.seat = begin(&*all._listener, &*all.word as *const Word as *mut c_void);
            if all.seat.is_null() {
                return Err(io::Error::last_os_error());
            }
            all.fd = fd(all.seat);
            if all.fd < 0 {
                return Err(io::Error::last_os_error());
            }
            let said = name(all.seat);
            all.name =
                if said.is_null() { "seat0".into() } else { CStr::from_ptr(said).to_string_lossy().into_owned() };
            Ok(all)
        }
    }
    fn take(&mut self, path: &CStr) -> io::Result<(i32, OwnedFd)> {
        let mut fd = -1;
        let id = unsafe { (self.open)(self.seat, path.as_ptr(), &mut fd) };
        if id < 0 || fd < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok((id, unsafe { OwnedFd::from_raw_fd(fd) }))
    }
}
impl Drop for Libseat {
    fn drop(&mut self) {
        if !self.seat.is_null() {
            unsafe { (self.end)(self.seat) };
        }
    }
}

/// Only graphics cards and input devices may be opened. Links are followed first.
fn allowed(path: &str) -> io::Result<CString> {
    let real = std::fs::canonicalize(path)?;
    let real = real.to_str().unwrap_or("");
    let nth = real.strip_prefix("/dev/dri/card").or_else(|| real.strip_prefix("/dev/input/event"));
    match nth {
        Some(n) if (1..6).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit()) => Ok(CString::new(real)?),
        _ => Err(io::Error::from_raw_os_error(libc::EACCES)),
    }
}
impl Seat for Libseat {
    fn fd(&self) -> RawFd {
        self.fd
    }
    /// An error means that the seat is lost.
    fn hear(&mut self) -> io::Result<Vec<bool>> {
        if unsafe { (self.look)(self.seat, 0) } < 0 {
            let e = io::Error::last_os_error();
            if !matches!(e.kind(), io::ErrorKind::Interrupted | io::ErrorKind::WouldBlock) {
                return Err(e);
            }
        }
        Ok(self.word.take())
    }
    fn open(&mut self, path: &str) -> io::Result<(i32, OwnedFd)> {
        self.take(&allowed(path)?)
    }
    fn close(&mut self, id: i32) {
        unsafe { (self.close)(self.seat, id) };
    }
    fn rests(&mut self) {
        unsafe { (self.rest)(self.seat) };
    }
    fn go(&mut self, console: i32) -> io::Result<()> {
        if unsafe { (self.go)(self.seat, console) } < 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// What a desktop does with its libseat, in a separate process that seat.rs starts. It prints
    /// each step.
    pub fn as_a_desktop() {
        let Ok(mut seat) = Libseat::new() else { return println!("not let in") };
        println!("in {}", seat.name);
        let until = |seat: &mut Libseat, front: bool, wait: u64| {
            let end = Instant::now() + Duration::from_millis(wait);
            while Instant::now() < end {
                match seat.hear() {
                    Ok(all) if all.contains(&front) => return true,
                    Ok(_) => std::thread::sleep(Duration::from_millis(1)),
                    Err(_) => return false,
                }
            }
            false
        };
        println!("awake {}", until(&mut seat, true, 5000));
        let (id, file) = seat.take(c"/dev/null").unwrap();
        println!("device {id}, open {}", std::fs::File::from(file).metadata().is_ok());
        println!("refused {:?}", seat.take(c"/no").map_err(|e| e.raw_os_error()).unwrap_err());
        seat.close(id);
        println!("switch {}", seat.go(4).is_ok());
        println!("asleep {}", until(&mut seat, false, 5000));
        seat.rests();
        println!("over {:?}", seat.take(c"/dev/null").map_err(|e| e.raw_os_error()).unwrap_err());
        println!("never again {}", !until(&mut seat, true, 300));
    }
    /// What niri and Minato do: they look once as they start, and go by the first word until they
    /// are about to draw.
    pub fn as_one_that_dozes() {
        let mut seat = Libseat::new().unwrap();
        println!("heard {:?}", seat.hear().unwrap());
        println!("open {}", seat.take(c"/dev/null").is_ok());
        seat.rests();
        println!("asleep");
        let began = Instant::now();
        while seat.hear().unwrap() != [true] {
            std::thread::sleep(Duration::from_millis(1));
        }
        println!("awake, before it woke by itself {}", began.elapsed() < Duration::from_millis(900));
    }
    #[test]
    fn only_cards_and_input() {
        for no in ["/dev/null", "/etc/passwd", "/dev/input/../null", "/dev/dri", "", "relative"] {
            assert!(allowed(no).is_err(), "{no}");
        }
    }
}
