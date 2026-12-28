//! Who has the seat. The machine sees one session; a desktop sees a seatd. One desktop at a time
//! has the card and the keyboards. It is all one thread that waits for a message and does what it
//! says; nothing here waits for another program longer than STOP.
//!
//! On a crossing the old desktop is told that it is not in front any more (`hold`), as if somebody
//! had gone to another console, and stops drawing. The picture is put on the screen through its
//! open card, and then its devices are taken back. So the screen never goes off, and the next
//! desktop can have the card in the same moment, while the old one takes its time to end.
//!
//! niri and Minato would show their bare ground for one frame before a program can cover it. So they
//! are told in one message that they are in front and that they are not any more (`Doze`). They set up
//! their screens after the first word, come to the second before they draw, and then take programs in
//! but draw nothing, as behind another console. The picture stays on the card until it also lies over
//! the new desktop, and only then is that woken.

use super::peer::{self, May};
use super::speech::{self, Asked};
use crate::util::patience;
use std::collections::BTreeMap;
use std::io::{self, Read};
use std::net::Shutdown;
use std::os::fd::{AsRawFd, OwnedFd, RawFd};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

/// The most clients at once, and the most devices each may have open.
const CLIENTS: usize = 8;
const DEVICES: usize = 128;
/// How long an unknown process may stay connected: Watari starts a desktop first, and says a
/// moment later which process it is.
pub const WAIT: Duration = Duration::from_secs(2);
/// How long the old desktop has to say that it has stopped. One that hangs says nothing, and loses
/// the card anyway.
const STOP: Duration = Duration::from_millis(200);
/// The longest a desktop dozes once it has said that it does, in ms. Usually some 10.
const DOZE: u64 = 1000;

/// What gives out the devices.
pub trait Seat {
    /// To poll; when it can be read, `hear` returns each time this session came to the front (true)
    /// or left it (false).
    fn fd(&self) -> RawFd;
    fn hear(&mut self) -> io::Result<Vec<bool>>;
    fn open(&mut self, path: &str) -> io::Result<(i32, OwnedFd)>;
    fn close(&mut self, id: i32);
    /// Tells the machine that the desktop has stopped after this session left the front.
    fn rests(&mut self);
    /// Switches to another console of the machine.
    fn go(&mut self, console: i32) -> io::Result<()>;
}
/// Puts one picture on one screen, given the open card.
pub type Show<'a> = &'a dyn Fn(&OwnedFd) -> io::Result<()>;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Is {
    /// Not known yet. Nothing it says is read.
    Waiting,
    Known,
    /// It has asked for the seat, and may get it.
    Seated,
    /// It had it, and never gets it back.
    Over,
}
struct Device {
    at_seat: i32,
    file: OwnedFd,
    path: String,
}
struct Client {
    nth: u64,
    line: UnixStream,
    since: Instant,
    process: OwnedFd,
    is: Is,
    heard: Vec<u8>,
    devices: BTreeMap<i32, Device>,
    /// The number of its last device.
    last: i32,
    /// It was told that it may draw, and has not yet said that it has stopped.
    awake: bool,
}

/// The desktop that has the seat and is to draw nothing yet.
struct Doze {
    nth: u64,
    /// It has said that it has stopped. Woken before that, it would say so afterwards.
    stopped: bool,
    until: Option<Instant>,
}

pub struct Holder<S: Seat> {
    pub seat: S,
    name: String,
    /// This session's console is the one on the screen.
    pub front: bool,
    clients: Vec<Client>,
    last: u64,
    /// The one that has the seat.
    now: Option<u64>,
    dozes: Option<Doze>,
    /// Those that may connect, the newest last.
    may: Vec<May>,
    /// `hold` is running: until it is done nobody gets the seat.
    busy: bool,
}
impl<S: Seat> Holder<S> {
    pub fn new(seat: S, name: &str) -> Holder<S> {
        Holder {
            seat,
            name: name.into(),
            front: false,
            clients: vec![],
            last: 0,
            now: None,
            dozes: None,
            may: vec![],
            busy: false,
        }
    }
    pub fn lines(&self) -> Vec<(u64, RawFd)> {
        self.clients.iter().map(|c| (c.nth, c.line.as_raw_fd())).collect()
    }
    pub fn waits(&self, nth: u64) -> bool {
        self.clients.iter().any(|c| c.nth == nth && c.is == Is::Waiting)
    }
    /// Nobody is connected, and no process that may connect still runs.
    pub fn alone(&mut self) -> bool {
        self.may.retain(May::runs);
        self.clients.is_empty() && self.may.is_empty()
    }
    /// When the next unknown process has waited too long, or a desktop has dozed for too long.
    pub fn next(&self) -> Option<Instant> {
        let dozes = self.dozes.as_ref().filter(|d| d.stopped).and_then(|d| d.until);
        self.clients.iter().filter(|c| c.is == Is::Waiting).map(|c| c.since + WAIT).chain(dozes).min()
    }
    fn client(&mut self, nth: u64) -> Option<&mut Client> {
        self.clients.iter_mut().find(|c| c.nth == nth)
    }

    /// Watari has started a desktop: this process, or the one Minato's guard starts, may come.
    pub fn expect(&mut self, may: May) {
        self.may.retain(May::runs);
        // Two at most besides the new one: more never run at once.
        while self.may.len() > 2 {
            self.may.remove(0);
        }
        self.may.push(may);
        self.know();
    }
    /// A process has connected.
    pub fn come(&mut self, line: UnixStream) {
        if self.clients.len() >= CLIENTS || line.set_nonblocking(true).is_err() {
            let _ = line.shutdown(Shutdown::Both);
            return;
        }
        let Ok(process) = peer::of(&line) else { return };
        self.last += 1;
        self.clients.push(Client {
            nth: self.last,
            line,
            since: Instant::now(),
            process,
            is: Is::Waiting,
            heard: vec![],
            devices: BTreeMap::new(),
            last: 0,
            awake: false,
        });
        self.know();
    }
    /// Lets in those who wait if Watari has announced them, and refuses them after WAIT if not.
    pub fn know(&mut self) {
        let waiting: Vec<u64> = self.clients.iter().filter(|c| c.is == Is::Waiting).map(|c| c.nth).collect();
        for nth in waiting {
            let Some(one) = self.clients.iter().find(|c| c.nth == nth) else { continue };
            // One connection for each process: a second one is not the desktop's.
            let twice = self
                .clients
                .iter()
                .any(|c| c.nth != nth && c.is != Is::Waiting && peer::same(&c.process, &one.process));
            if twice || !self.may.iter().any(|m| m.is(&one.process)) {
                if twice || one.since.elapsed() >= WAIT {
                    eprintln!(
                        "watari seat: refused process {}: it is not the desktop that was started",
                        peer::number(&one.process).unwrap_or(0)
                    );
                    self.leave(nth);
                }
                continue;
            }
            if let Some(c) = self.client(nth) {
                c.is = Is::Known;
            }
            self.hear(nth);
        }
    }

    /// Reads what a client has sent and answers it, or sees that it has hung up.
    pub fn hear(&mut self, nth: u64) {
        let Some(c) = self.client(nth).filter(|c| c.is != Is::Waiting) else { return };
        let mut part = [0; 4096];
        match c.line.read(&mut part) {
            Ok(0) => return self.leave(nth),
            Ok(n) => c.heard.extend_from_slice(&part[..n]),
            Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted) => return,
            Err(_) => return self.leave(nth),
        }
        // What is left over is less than one message, so `heard` never grows.
        while let Some(c) = self.client(nth) {
            match speech::next(&mut c.heard) {
                Ok(Some(asked)) => self.asked(nth, asked),
                Ok(None) => return,
                Err(e) => {
                    eprintln!("watari seat: disconnected a desktop that does not speak seatd's protocol: {e}");
                    return self.leave(nth);
                }
            }
        }
    }
    fn asked(&mut self, nth: u64, asked: Asked) {
        let has = self.now == Some(nth);
        let name = speech::seat(&self.name);
        let Some(c) = self.client(nth) else { return };
        let refused = |e: io::Error| speech::refused(e.raw_os_error().unwrap_or(libc::EIO));
        let (word, file) = match asked {
            Asked::Seat if c.is == Is::Known => {
                c.is = Is::Seated;
                if self.is_to_doze(nth) && self.chosen() == Some(nth) {
                    self.dozes = Some(Doze { nth, stopped: false, until: None });
                    // In this order: libseat passes the first word on as it opens the seat, and the
                    // last when it is asked for news. Two that it reads at once it would turn round.
                    return self.say(nth, &[speech::awake(), name, speech::asleep()].concat(), None);
                }
                self.say(nth, &name, None);
                return self.turn();
            }
            Asked::Seat => (speech::refused(libc::EBUSY), None),
            Asked::Leave => {
                self.say(nth, &speech::left(), None);
                return self.leave(nth);
            }
            // Only for the client that has the seat, or another could read the keyboard.
            Asked::Open(_) if !has => (speech::refused(libc::EPERM), None),
            Asked::Open(_) if c.devices.len() >= DEVICES => (speech::refused(libc::EMFILE), None),
            Asked::Open(path) => match self.seat.open(&path) {
                Ok((at_seat, file)) => {
                    let Some(c) = self.client(nth) else { return };
                    c.last = c.last.wrapping_add(1).max(1);
                    let (id, given) = (c.last, file.as_raw_fd());
                    c.devices.insert(id, Device { at_seat, file, path });
                    (speech::opened(id), Some(given))
                }
                Err(e) => {
                    eprintln!("watari seat: {path}: {e}");
                    (refused(e), None)
                }
            },
            Asked::Close(id) => match c.devices.remove(&id) {
                Some(d) => {
                    self.seat.close(d.at_seat);
                    (speech::closed(), None)
                }
                // After `hold` it still closes devices that have been taken back already.
                None => (speech::closed(), None),
            },
            Asked::Stopped => {
                c.awake = false;
                if let Some(doze) = self.dozes.as_mut().filter(|d| d.nth == nth) {
                    doze.stopped = true;
                    doze.until.get_or_insert_with(|| Instant::now() + patience(DOZE));
                }
                if has && !self.front {
                    self.seat.rests();
                }
                (speech::stopped(), None)
            }
            Asked::Switch(_) if !has => (speech::refused(libc::EPERM), None),
            Asked::Switch(console) => (self.seat.go(console).map_or_else(refused, |()| speech::switched()), None),
            Asked::Ping => (speech::pong(), None),
        };
        self.say(nth, &word, file);
    }
    /// A client whose socket is full hangs, and is disconnected.
    fn say(&mut self, nth: u64, word: &[u8], file: Option<RawFd>) {
        let Some(c) = self.client(nth) else { return };
        if peer::send(c.line.as_raw_fd(), word, file).is_err() {
            self.leave(nth);
        }
    }
    /// Disconnects a client and takes back its devices.
    pub fn leave(&mut self, nth: u64) {
        let Some(i) = self.clients.iter().position(|c| c.nth == nth) else { return };
        let c = self.clients.remove(i);
        let _ = c.line.shutdown(Shutdown::Both);
        self.give_back(c.devices);
        if self.now == Some(nth) {
            (self.now, self.dozes) = (None, None);
            if !self.front {
                self.seat.rests();
            }
            self.turn();
        }
    }
    fn give_back(&mut self, devices: BTreeMap<i32, Device>) {
        for d in devices.into_values() {
            // In this order: libseat looks at the file as it gives it back.
            self.seat.close(d.at_seat);
            drop(d.file);
        }
    }
    /// Whether Watari wants this. Once only: when it comes again after a crash there is no picture.
    fn is_to_doze(&mut self, nth: u64) -> bool {
        let Some(c) = self.clients.iter().find(|c| c.nth == nth) else { return false };
        self.may.iter_mut().find(|m| m.dozes && m.is(&c.process)).is_some_and(|m| std::mem::take(&mut m.dozes))
    }
    /// If nobody has the seat, the newest client that asked for it gets it.
    fn turn(&mut self) {
        if let Some(nth) = self.chosen() {
            self.say(nth, &speech::awake(), None);
        }
    }
    /// The one that has the seat from now on, if nobody had it, and is to be told.
    fn chosen(&mut self) -> Option<u64> {
        if self.now.is_some() || !self.front || self.busy {
            return None;
        }
        let c = self.clients.iter_mut().rev().find(|c| c.is == Is::Seated)?;
        c.awake = true;
        self.now = Some(c.nth);
        self.now
    }
    /// The picture lies over the desktop that dozes: from here on it draws.
    pub fn wake(&mut self) {
        if let Some(doze) = &mut self.dozes {
            doze.until = Some(Instant::now());
        }
        self.rise();
    }
    /// Wakes the desktop that dozes if it is time.
    pub fn rise(&mut self) {
        let Some(Doze { nth, .. }) =
            self.dozes.take_if(|d| d.stopped && d.until.is_some_and(|at| at <= Instant::now()))
        else {
            return;
        };
        // Behind another console it goes on sleeping, and `in_front` wakes it.
        if self.front
            && let Some(c) = self.client(nth)
        {
            c.awake = true;
            self.say(nth, &speech::awake(), None);
        }
    }
    /// The machine shows this session, or another console (Ctrl+Alt+F3).
    pub fn in_front(&mut self, front: bool) {
        if self.front == front {
            return;
        }
        self.front = front;
        match self.now {
            None if front => self.turn(),
            None => self.seat.rests(),
            // Until it has stopped, `asked` does this as soon as it has.
            Some(_) if let Some(doze) = &self.dozes => {
                if !front && doze.stopped {
                    self.seat.rests();
                }
            }
            Some(nth) => {
                if let Some(c) = self.client(nth) {
                    c.awake |= front;
                }
                self.say(nth, &if front { speech::awake() } else { speech::asleep() }, None);
            }
        }
    }

    /// Takes the seat for good from the desktop that has it, if there is one, and puts these pictures
    /// on the screens. Returns how many could be shown.
    pub fn hold(&mut self, pictures: &[(String, Show)]) -> Result<usize, String> {
        self.busy = true;
        self.dozes = None;
        if let Some(nth) = self.now {
            self.say(nth, &speech::asleep(), None);
            self.stopped(nth, Instant::now() + STOP);
        }
        // It may have crashed in that moment.
        let old = self.now.take();
        let mut mine = old
            .and_then(|nth| self.client(nth))
            .map(|c| {
                c.is = Is::Over;
                std::mem::take(&mut c.devices)
            })
            .unwrap_or_default();
        let (mut shown, mut wrong) = (0, String::new());
        // While another console is in front the card is not ours, and nobody would see it.
        for (path, show) in pictures.iter().filter(|_| self.front) {
            let done = match mine.values().find(|d| d.path == *path) {
                Some(d) => show(&d.file),
                None => self.seat.open(path).and_then(|(id, file)| {
                    let done = show(&file);
                    self.seat.close(id);
                    done
                }),
            };
            match done {
                Ok(()) => shown += 1,
                Err(e) => wrong = format!("{path}: {e}"),
            }
        }
        self.give_back(std::mem::take(&mut mine));
        self.busy = false;
        self.turn();
        if wrong.is_empty() { Ok(shown) } else { Err(wrong) }
    }
    /// Reads only this client until it has stopped: before that it gives its keyboards back, and
    /// waits for the answer to each.
    fn stopped(&mut self, nth: u64, end: Instant) {
        while let Some(c) = self.client(nth).filter(|c| c.awake) {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return eprintln!(
                    "watari seat: the old desktop did not say that it has stopped; the seat is taken from it anyway"
                );
            }
            let mut one = [libc::pollfd { fd: c.line.as_raw_fd(), events: libc::POLLIN, revents: 0 }];
            unsafe { libc::poll(one.as_mut_ptr(), 1, left.as_millis().max(1) as i32) };
            if one[0].revents != 0 {
                self.hear(nth);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::speech::tests::{say, say_open};
    use super::*;
    use std::cell::RefCell;
    use std::io::Write;
    use std::rc::Rc;

    /// Gives out /dev/null and writes down what it was asked.
    struct Null(Rc<RefCell<Vec<String>>>, i32);
    impl Seat for Null {
        fn fd(&self) -> RawFd {
            -1
        }
        fn hear(&mut self) -> io::Result<Vec<bool>> {
            Ok(vec![])
        }
        fn open(&mut self, path: &str) -> io::Result<(i32, OwnedFd)> {
            if path == "/no" {
                return Err(io::Error::from_raw_os_error(libc::EACCES));
            }
            self.1 += 1;
            self.0.borrow_mut().push(format!("open {path}"));
            Ok((self.1, std::fs::File::open("/dev/null")?.into()))
        }
        fn close(&mut self, id: i32) {
            self.0.borrow_mut().push(format!("close {id}"));
        }
        fn rests(&mut self) {
            self.0.borrow_mut().push("rests".into());
        }
        fn go(&mut self, console: i32) -> io::Result<()> {
            self.0.borrow_mut().push(format!("go {console}"));
            Ok(())
        }
    }
    type Said = Rc<RefCell<Vec<String>>>;
    fn holder() -> (Holder<Null>, Said) {
        let said = Said::default();
        (Holder::new(Null(said.clone(), 0), "seat0"), said)
    }
    /// This process itself, which is on both ends of every socket here.
    fn me() -> May {
        May::new(std::process::id() as i32, false).unwrap()
    }
    fn came(h: &mut Holder<Null>) -> UnixStream {
        let (theirs, ours) = UnixStream::pair().unwrap();
        theirs.set_nonblocking(true).unwrap();
        h.come(ours);
        theirs
    }
    /// The numbers of the messages it was sent.
    fn told(mut line: &UnixStream) -> Vec<u16> {
        let (mut all, mut part, mut words) = (vec![], [0; 4096], vec![]);
        while let Ok(n @ 1..) = line.read(&mut part) {
            all.extend_from_slice(&part[..n]);
        }
        let mut rest = &all[..];
        while let [a, b, c, d, more @ ..] = rest {
            words.push(u16::from_ne_bytes([*a, *b]) & 0x7fff);
            rest = &more[u16::from_ne_bytes([*c, *d]) as usize..];
        }
        words
    }
    fn says(h: &mut Holder<Null>, mut line: &UnixStream, what: &[u8]) {
        line.write_all(what).unwrap();
        for (nth, _) in h.lines() {
            h.hear(nth);
        }
    }
    fn over(line: &UnixStream) -> bool {
        matches!((&*line).read(&mut [0; 64]), Ok(0) | Err(_)) && (&*line).write(&[0]).is_err()
    }

    #[test]
    fn a_stranger_waits_and_is_sent_away() {
        let (mut h, said) = holder();
        h.in_front(true);
        let line = came(&mut h);
        says(&mut h, &line, &[say(1, &[]), say_open("/dev/dri/card0")].concat());
        assert_eq!(told(&line), [] as [u16; 0], "nobody has said who that is");
        assert!(h.next().is_some());
        // Another process was announced, not this one.
        let mut other = std::process::Command::new("sleep").arg("5").spawn().unwrap();
        h.expect(May::new(other.id() as i32, false).unwrap());
        h.expect(May::new(other.id() as i32, true).unwrap());
        assert!(told(&line).is_empty());
        h.clients[0].since -= WAIT;
        h.know();
        assert!(h.clients.is_empty() && over(&line) && said.borrow().is_empty());
        other.kill().unwrap();
        other.wait().unwrap();
        assert!(h.alone(), "who has ended may not come any more");
    }
    #[test]
    fn no_more_than_so_many_at_the_door() {
        let (mut h, _) = holder();
        let lines: Vec<UnixStream> = (0..CLIENTS + 3).map(|_| came(&mut h)).collect();
        assert_eq!(h.clients.len(), CLIENTS);
        assert!(over(&lines[CLIENTS]) && !over(&lines[0]));
    }
    #[test]
    fn the_one_that_was_started_has_the_seat_once() {
        let (mut h, said) = holder();
        h.in_front(true);
        let line = came(&mut h);
        says(&mut h, &line, &say(1, &[]));
        h.expect(me());
        assert_eq!(told(&line), [1, 6], "it was here first, and is let in now");
        // The same process again is no second desktop.
        let second = came(&mut h);
        assert!(over(&second) && h.clients.len() == 1);
        says(
            &mut h,
            &line,
            &[
                say_open("/a"),
                say_open("/no"),
                say(6, &3i32.to_ne_bytes()),
                say(4, &1i32.to_ne_bytes()),
                say(4, &9i32.to_ne_bytes()),
                say(7, &[]),
            ]
            .concat(),
        );
        assert_eq!(told(&line), [3, 0x7fff, 8, 4, 4, 7]);
        assert_eq!(*said.borrow(), ["open /a", "go 3", "close 1"]);
        // A message that libseat never sends disconnects it, and its devices are taken back.
        says(&mut h, &line, &say_open("/b"));
        says(&mut h, &line, &say(77, &[]));
        assert!(h.clients.is_empty() && said.borrow().ends_with(&["open /b".into(), "close 2".into()]));
    }
    #[test]
    fn devices_are_counted() {
        let (mut h, said) = holder();
        h.in_front(true);
        h.expect(me());
        let line = came(&mut h);
        says(&mut h, &line, &say(1, &[]));
        for _ in 0..DEVICES + 2 {
            says(&mut h, &line, &say_open("/a"));
        }
        assert_eq!(said.borrow().len(), DEVICES);
        assert_eq!(told(&line).iter().filter(|w| **w == 0x7fff).count(), 2);
    }
    #[test]
    fn a_crossing_in_its_order() {
        let (mut h, said) = holder();
        h.in_front(true);
        h.expect(me());
        let old = came(&mut h);
        says(&mut h, &old, &[say(1, &[]), say_open("/card"), say_open("/keys")].concat());
        assert_eq!(told(&old), [1, 6, 3, 3]);
        // It stops, gives back a keyboard, and only then says so: as libinput does it.
        let mut theirs = old.try_clone().unwrap();
        let stops = std::thread::spawn(move || {
            while told(&theirs) != [5] {
                std::thread::sleep(Duration::from_millis(1));
            }
            theirs.write_all(&say(4, &2i32.to_ne_bytes())).unwrap();
            std::thread::sleep(Duration::from_millis(10));
            theirs.write_all(&say(5, &[])).unwrap();
        });
        let log = said.clone();
        let show = move |_: &OwnedFd| {
            log.borrow_mut().push("picture".into());
            Ok(())
        };
        assert_eq!(h.hold(&[("/card".into(), &show)]), Ok(1));
        stops.join().unwrap();
        assert_eq!(
            *said.borrow(),
            ["open /card", "open /keys", "close 2", "picture", "close 1"],
            "the picture is there before the card goes back"
        );
        assert_eq!(told(&old), [4, 9]);
        // From now on it gets nothing, and closing its old devices is no error.
        says(
            &mut h,
            &old,
            &[say_open("/keys"), say(6, &2i32.to_ne_bytes()), say(4, &1i32.to_ne_bytes()), say(1, &[])].concat(),
        );
        assert_eq!(told(&old), [0x7fff, 0x7fff, 4, 0x7fff]);
        h.in_front(false);
        h.in_front(true);
        assert!(told(&old).is_empty(), "nor does another console wake it");
        // The next one, while the old one is still there. (In here both are one process.)
        h.clients[0].process = peer::open(1).unwrap();
        let new = came(&mut h);
        says(&mut h, &new, &say(1, &[]));
        assert_eq!((told(&new), h.clients.len()), (vec![1, 6], 2));
        // The old one ends, which changes nothing for the new one.
        old.shutdown(Shutdown::Both).unwrap();
        h.lines().iter().for_each(|l| h.hear(l.0));
        assert_eq!((h.clients.len(), told(&new)), (1, vec![]));
    }
    #[test]
    fn one_that_hangs_loses_the_card_all_the_same() {
        let (mut h, said) = holder();
        h.in_front(true);
        h.expect(me());
        let old = came(&mut h);
        says(&mut h, &old, &[say(1, &[]), say_open("/card")].concat());
        let began = Instant::now();
        assert_eq!(
            h.hold(&[
                ("/card".into(), &|_| Ok(())),
                ("/other".into(), &|_| Err(io::ErrorKind::PermissionDenied.into()))
            ])
            .unwrap_err(),
            "/other: permission denied"
        );
        assert!(began.elapsed() >= STOP && began.elapsed() < STOP * 5);
        assert_eq!(*said.borrow(), ["open /card", "open /other", "close 2", "close 1"]);
    }
    #[test]
    fn after_a_fall_the_picture_is_put_there_without_a_desktop() {
        let (mut h, said) = holder();
        h.in_front(true);
        assert_eq!(h.hold(&[("/card".into(), &|_| Ok(()))]), Ok(1));
        assert_eq!(*said.borrow(), ["open /card", "close 1"]);
        // Somebody is on another console: the picture would lie over that one.
        h.in_front(false);
        assert_eq!(h.hold(&[("/card".into(), &|_| Ok(()))]), Ok(0));
        assert_eq!(*said.borrow(), ["open /card", "close 1", "rests"]);
    }
    #[test]
    fn another_console_and_back() {
        let (mut h, said) = holder();
        h.expect(me());
        let line = came(&mut h);
        says(&mut h, &line, &say(1, &[]));
        assert_eq!(told(&line), [1], "it waits behind the other console");
        h.in_front(true);
        assert_eq!(told(&line), [6]);
        h.in_front(false);
        assert_eq!(told(&line), [5]);
        says(&mut h, &line, &say(5, &[]));
        assert_eq!((told(&line), said.borrow().clone()), (vec![9], vec!["rests".to_string()]));
        h.in_front(true);
        assert_eq!(told(&line), [6]);
    }
    fn sleepy() -> May {
        let mut me = me();
        me.dozes = true;
        me
    }
    /// One that dozes, has opened its card and has said that it has stopped.
    fn dozing() -> (Holder<Null>, Said, UnixStream) {
        let (mut h, said) = holder();
        h.in_front(true);
        h.expect(sleepy());
        let line = came(&mut h);
        says(&mut h, &line, &[say(1, &[]), say_open("/card")].concat());
        assert_eq!(told(&line), [6, 1, 5, 3], "it is in front, and is not, and gets its card all the same");
        assert!(h.next().is_none(), "it takes as long as it needs to set itself up");
        says(&mut h, &line, &say(5, &[]));
        assert_eq!(told(&line), [9]);
        (h, said, line)
    }
    #[test]
    fn it_dozes_until_the_picture_lies_over_it() {
        let (mut h, _, line) = dozing();
        h.rise();
        assert!(told(&line).is_empty() && h.next().is_some());
        h.wake();
        assert_eq!((told(&line), h.next()), (vec![6], None));
        h.wake();
        assert!(told(&line).is_empty(), "once");
        // From here on it is a desktop like any other, also when it comes again.
        h.in_front(false);
        assert_eq!(told(&line), [5]);
        h.leave(1);
        h.in_front(true);
        let again = came(&mut h);
        says(&mut h, &again, &say(1, &[]));
        assert_eq!(told(&again), [1, 6]);
    }
    #[test]
    fn nobody_dozes_for_ever() {
        let (mut h, _, line) = dozing();
        h.dozes.as_mut().unwrap().until = Some(Instant::now());
        h.rise();
        assert_eq!(told(&line), [6]);
    }
    #[test]
    fn woken_before_it_has_stopped_it_wakes_afterwards() {
        let (mut h, _) = holder();
        h.in_front(true);
        h.expect(sleepy());
        let line = came(&mut h);
        says(&mut h, &line, &[say(1, &[]), say_open("/card")].concat());
        h.wake();
        assert_eq!(told(&line), [6, 1, 5, 3]);
        says(&mut h, &line, &say(5, &[]));
        h.rise();
        assert_eq!(told(&line), [9, 6]);
        assert!(h.clients[0].awake, "so a crossing waits until it has stopped");
    }
    #[test]
    fn behind_another_console_it_need_not_doze() {
        let (mut h, _) = holder();
        h.expect(sleepy());
        let line = came(&mut h);
        says(&mut h, &line, &say(1, &[]));
        h.in_front(true);
        assert_eq!((told(&line), h.dozes.is_none()), (vec![1, 6], true));
    }
    #[test]
    fn another_console_before_it_has_stopped() {
        let (mut h, said) = holder();
        h.in_front(true);
        h.expect(sleepy());
        let line = came(&mut h);
        says(&mut h, &line, &say(1, &[]));
        h.in_front(false);
        says(&mut h, &line, &[say_open("/card"), say(5, &[])].concat());
        assert_eq!((told(&line), said.borrow().last().unwrap().as_str()), (vec![6, 1, 5, 3, 9], "rests"));
        h.in_front(true);
        assert!(told(&line).is_empty(), "it waits for the picture as before");
        h.wake();
        assert_eq!(told(&line), [6]);
    }
    #[test]
    fn another_console_while_it_dozes() {
        let (mut h, said, line) = dozing();
        h.in_front(false);
        assert_eq!((told(&line), said.borrow().last().unwrap().as_str()), (vec![], "rests"));
        h.wake();
        assert!(told(&line).is_empty(), "nobody draws over another console");
        h.in_front(true);
        assert_eq!(told(&line), [6]);
    }
    #[test]
    fn it_may_be_left_while_it_dozes() {
        let (mut h, said, line) = dozing();
        let mut theirs = line.try_clone().unwrap();
        let stops = std::thread::spawn(move || theirs.write_all(&say(5, &[])).unwrap());
        assert_eq!(h.hold(&[("/card".into(), &|_| Ok(()))]), Ok(1));
        stops.join().unwrap();
        h.wake();
        assert_eq!((told(&line), said.borrow().last().unwrap().as_str()), (vec![5], "close 1"));
    }
}
