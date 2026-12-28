//! What the machine is doing: one line in, one line of JSON out, for as long as somebody
//! asks. "tick" asks for a reading, "end NAME" asks a program to close.
//!
//! Everything is read from /proc and /sys, and no program is started for it. Files are kept
//! open and read again from the start. Each part has two halves: one that reads, and one that
//! only parses the text, which the tests can try.
//! Those halves are in monitor/; in this file the first asks the machine and puts one answer together.

mod disks;
mod heat;
mod names;
mod network;
mod processor;
mod programs;

use disks::*;
use heat::*;
use names::*;
use network::*;
use processor::*;
use programs::*;
use serde_json::{Value, json};
use std::borrow::Cow;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, BufRead, Write};
use std::os::unix::fs::FileExt;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

/// Two readings are at least this far apart: over less time the difference says little.
const APART: Duration = Duration::from_millis(150);

pub fn run() -> io::Result<()> {
    let mut machine = Machine::new();
    let (mut from, mut to) = (io::stdin().lock(), io::stdout().lock());
    let mut line = Vec::new();
    loop {
        line.clear();
        if from.read_until(b'\n', &mut line)? == 0 {
            return Ok(());
        }
        let asked = String::from_utf8_lossy(&line);
        let answer = match asked.trim_end_matches(['\n', '\r']).strip_prefix("end ") {
            Some(name) => machine.programs.end(name),
            None => machine.sample(),
        };
        match writeln!(to, "{answer}").and_then(|_| to.flush()) {
            Err(e) if e.kind() == io::ErrorKind::BrokenPipe => return Ok(()),
            other => other?,
        }
    }
}

/// A file that stays open and is read from the start each time.
struct Held {
    file: Option<File>,
    bytes: Vec<u8>,
}
impl Held {
    fn new(path: &str) -> Held {
        Held { file: File::open(path).ok(), bytes: Vec::new() }
    }
    /// All of it as it is now; None where the machine has no such file.
    fn text(&mut self) -> Option<Cow<'_, str>> {
        let file = self.file.as_ref()?;
        let mut len = 0;
        loop {
            if self.bytes.len() < len + 4096 {
                self.bytes.resize(len + 16384, 0);
            }
            match file.read_at(&mut self.bytes[len..], len as u64) {
                Ok(0) => break,
                Ok(n) => len += n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => return None,
            }
        }
        Some(String::from_utf8_lossy(&self.bytes[..len]))
    }
}
/// A single number from a file in /sys.
fn number(file: &File) -> Option<i64> {
    let mut bytes = [0u8; 32];
    let n = file.read_at(&mut bytes, 0).ok()?;
    std::str::from_utf8(&bytes[..n]).ok()?.trim().parse().ok()
}
fn word(path: &Path) -> String {
    fs::read_to_string(path).map(|t| t.trim().to_owned()).unwrap_or_default()
}
/// A share or a small number, without the digits nobody can see.
fn short(n: f64) -> f64 {
    (n * 10_000.0).round() / 10_000.0
}
/// How much came in each second. A counter that started again counts as nothing.
fn rate(now: u64, before: u64, seconds: f64) -> u64 {
    (now.saturating_sub(before) as f64 / seconds.max(0.001)).round() as u64
}

struct Machine {
    stat: Held,
    memory: Held,
    load: Held,
    uptime: Held,
    net: Held,
    route: Held,
    route6: Held,
    io: Held,
    chip: Option<String>,
    heat: Vec<Sensor>,
    fans: Vec<File>,
    fan: Option<i64>,
    disks: Vec<Value>,
    times: Vec<(Option<u32>, Times)>,
    links: HashMap<String, Link>,
    drives: HashMap<String, Drive>,
    programs: Programs,
    read: Instant,
    samples: u64,
}
/// A network connection: what it is, and its counters at the last reading.
struct Link {
    kind: &'static str,
    rx: u64,
    tx: u64,
    seen: u64,
}
struct Drive {
    whole: bool,
    read: u64,
    written: u64,
}

impl Machine {
    /// Finds what this machine has, and takes the reading the first answer is
    /// compared with.
    fn new() -> Machine {
        let sys = Path::new("/sys/class");
        let mut m = Machine {
            stat: Held::new("/proc/stat"),
            memory: Held::new("/proc/meminfo"),
            load: Held::new("/proc/loadavg"),
            uptime: Held::new("/proc/uptime"),
            net: Held::new("/proc/net/dev"),
            route: Held::new("/proc/net/route"),
            route6: Held::new("/proc/net/ipv6_route"),
            io: Held::new("/proc/diskstats"),
            chip: chip(&fs::read_to_string("/proc/cpuinfo").unwrap_or_default()),
            heat: sensors(sys),
            fans: fans(sys),
            fan: None,
            disks: Vec::new(),
            times: Vec::new(),
            links: HashMap::new(),
            drives: HashMap::new(),
            programs: Programs::new(),
            read: Instant::now(),
            samples: 0,
        };
        m.cpu();
        m.network(1.0);
        m.moved(1.0);
        m.programs.read();
        m.read = Instant::now();
        m
    }

    fn sample(&mut self) -> Value {
        // Asked again at once, or for the first time: let some time go by.
        thread::sleep(APART.saturating_sub(self.read.elapsed()));
        let seconds = self.read.elapsed().as_secs_f64();
        self.read = Instant::now();
        let (cpu, cores) = self.cpu();
        let links = self.network(seconds);
        let io = self.moved(seconds);
        let memory = self.memory.text().and_then(|t| memory(&t));
        if self.samples.is_multiple_of(10) {
            self.disks = disks(&fs::read_to_string("/proc/self/mounts").unwrap_or_default());
        }
        // Reading the fans is slow on some laptops.
        if self.samples.is_multiple_of(4) {
            self.fan = fastest(self.fans.iter().filter_map(number));
        }
        let programs = if self.samples.is_multiple_of(2) {
            self.programs.read();
            self.programs.top()
        } else {
            Value::Null
        };
        self.samples += 1;
        json!({
            "at": crate::util::now_ms() as u64,
            "cpu": cpu,
            "cores": cores,
            "chip": self.chip,
            "load": self.load.text().and_then(|t| load(&t)),
            "ram": memory.as_ref().map(|m| m["used"].clone()),
            "memory": memory,
            "disks": self.disks,
            "io": io,
            "heat": self.heat.iter().find_map(|s| Some(json!({ "now": warm(number(&s.file)?)?, "name": s.name }))),
            "fan": self.fan,
            "uptime": self.uptime.text().and_then(|t| t.split_whitespace().next()?.parse::<f64>().ok()),
            "links": links,
            "programs": programs,
        })
    }

    /// The processor as a whole, and each core.
    fn cpu(&mut self) -> (Option<f64>, Vec<f64>) {
        let now = self.stat.text().map(|t| times(&t)).unwrap_or_default();
        self.programs.cores = now.len().saturating_sub(1).max(1);
        let answer = shares(&now, &self.times);
        self.times = now;
        answer
    }

    fn network(&mut self, seconds: f64) -> Vec<Value> {
        let main = self.route.text().and_then(|t| way_out(&t));
        let main = main.or_else(|| self.route6.text().and_then(|t| way_out6(&t)));
        let Some(text) = self.net.text() else { return Vec::new() };
        let turn = self.samples + 1;
        let mut rows = Vec::new();
        for c in text.lines().filter_map(counters) {
            if !self.links.contains_key(c.name) {
                let link = Link { kind: kind(c.name, &look(c.name)), rx: c.rx, tx: c.tx, seen: turn };
                self.links.insert(c.name.to_owned(), link);
            }
            let Some(link) = self.links.get_mut(c.name) else { continue };
            rows.push(Row {
                main: main.as_deref() == Some(c.name),
                kind: link.kind,
                down: rate(c.rx, link.rx, seconds),
                up: rate(c.tx, link.tx, seconds),
                counters: c,
            });
            (link.rx, link.tx, link.seen) = (rows[rows.len() - 1].counters.rx, rows[rows.len() - 1].counters.tx, turn);
        }
        order(&mut rows);
        let rows = rows.iter().map(Row::json).collect();
        self.links.retain(|_, l| l.seen == turn);
        rows
    }

    /// What was read from and written to the disks themselves.
    fn moved(&mut self, seconds: f64) -> Value {
        let Some(text) = self.io.text() else { return Value::Null };
        let (mut read, mut write, mut any) = (0, 0, false);
        for (name, r, w) in text.lines().filter_map(moved) {
            if !self.drives.contains_key(name) {
                // Partitions are not in /sys/block, only whole disks are.
                let whole = physical(name) && Path::new("/sys/block").join(name.replace('/', "!")).exists();
                self.drives.insert(name.to_owned(), Drive { whole, read: r, written: w });
            }
            let Some(drive) = self.drives.get_mut(name) else { continue };
            // Skip a network disk that was never connected.
            if drive.whole && !(name.starts_with("nbd") && r + w == 0) {
                any = true;
                read += rate(r, drive.read, seconds);
                write += rate(w, drive.written, seconds);
            }
            (drive.read, drive.written) = (r, w);
        }
        if any { json!({ "read": read, "write": write }) } else { Value::Null }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_answer_is_a_real_one() {
        let mut m = Machine::new();
        // Some work, so that there is something to see.
        let until = Instant::now() + Duration::from_millis(100);
        while Instant::now() < until {
            std::hint::spin_loop();
        }
        let a = m.sample();
        let share = |v: &Value| v.as_f64().is_some_and(|n| (0.0..=1.0).contains(&n));
        assert!(share(&a["cpu"]) && a["cpu"].as_f64() > Some(0.0), "{a}");
        assert!(a["cores"].as_array().unwrap().iter().all(share));
        assert_eq!(a["ram"], a["memory"]["used"]);
        assert!(a["programs"]["count"].as_u64() > Some(1));
        assert!(!a["programs"]["memory"].as_array().unwrap().is_empty());
        let own = &m.programs.processes[&(std::process::id() as i32)];
        assert_eq!(own.group, None);
        assert!(m.sample()["programs"].is_null());
        assert!(m.sample()["programs"].is_object());
    }
}
