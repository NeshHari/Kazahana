//! Lets a music player go quiet for the moment in which it stops, starts or jumps, so that no click is heard.
//! Music.qml says when: "down MS BUS<tab>NAME<tab>ENTRY" is answered with "low" once nothing is heard of that player,
//! and "up MS" brings it back. Without a line for some seconds it ends.
//!
//! It is somebody's volume, so the volume is never written. A stream in PipeWire has a second one beside it,
//! softVolumes, that is used in its place while it is set. No mixer shows it and WirePlumber does not keep it, and
//! whoever sets the volume or mutes the stream ends it. So the way back is to make it the same as the volume, and
//! there is nothing to remember. If this is told nothing more, the island has gone, and it brings the player back by itself.
//! `mend` does that for a stream that was left low because this was killed; the island asks for it as it starts.

use crate::util::*;
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::os::fd::AsRawFd;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use std::{fs, thread};

/// Between two steps. The silent stream of `suikin::finely` has PipeWire take each one up as soon.
const STEP: Duration = Duration::from_millis(5);
/// Without a word it stays this long: the next press then need not wait for its start.
const ALONE: Duration = Duration::from_secs(8);
/// A player that was told to go on may need this long until it sounds.
const COMES: Duration = Duration::from_millis(1500);
/// Down for longer than this, and nobody has said "up": something is wrong there.
const ENOUGH: Duration = Duration::from_secs(4);

static STOP: AtomicBool = AtomicBool::new(false);
extern "C" fn stop(_: libc::c_int) {
    STOP.store(true, Relaxed);
}

pub fn run(args: &[&str]) -> Result<(), String> {
    match args {
        [] => serve(),
        ["mend"] => mend(),
        _ => Err(crate::commands::misused()),
    }
}

/// A program's stream, as pw-dump tells of it.
#[derive(Clone, Debug, Default, PartialEq)]
struct Stream {
    running: bool,
    muted: bool,
    volumes: Vec<f64>,
    soft: Vec<f64>,
    pid: i32,
    names: Vec<String>,
}
impl Stream {
    fn read(o: &Value) -> Option<Stream> {
        let (info, props) = (&o["info"], &o["info"]["props"]);
        if props["media.class"] != "Stream/Output/Audio" {
            return None;
        }
        let set = info["params"]["Props"].as_array()?.iter().find(|p| p["channelVolumes"].is_array())?;
        let list = |k: &str| set[k].as_array().map(|a| a.iter().filter_map(Value::as_f64).collect::<Vec<_>>());
        let names =
            ["application.id", "application.name", "application.process.binary", "application.icon-name", "node.name"];
        let pid = &props["application.process.id"];
        Some(Stream {
            running: info["state"] == "running",
            muted: set["mute"] == true,
            volumes: list("channelVolumes")?,
            soft: list("softVolumes")?,
            pid: pid.as_i64().or_else(|| pid.as_str()?.parse().ok()).unwrap_or(0) as i32,
            names: names.iter().filter_map(|k| props[*k].as_str()).map(plain).collect(),
        })
    }
    /// Perhaps left low by one that was killed. It may also be an old number that is no longer in use, and then this does no harm.
    fn left(&self) -> bool {
        !self.muted
            && self.soft.iter().any(|s| *s != 1.0)
            && self.soft.iter().zip(&self.volumes).any(|(s, v)| *s < v - 1e-4)
    }
}
fn plain(name: &str) -> String {
    name.to_lowercase().trim_end_matches(".desktop").chars().filter(|c| c.is_alphanumeric()).collect()
}

/// The player: its process, and what it calls itself on the bus.
#[derive(Debug, Default, PartialEq)]
struct Who {
    pid: i32,
    names: Vec<String>,
}
impl Who {
    fn ask(said: &str) -> Who {
        let bus = said.split('\t').next().unwrap_or("");
        let mut c = Command::new("busctl");
        c.args([
            "--user",
            "call",
            "org.freedesktop.DBus",
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
            "GetConnectionUnixProcessID",
            "s",
            bus,
        ]);
        let pid = answer(&mut c, b"", Duration::from_millis(150))
            .ok()
            .and_then(|o| String::from_utf8_lossy(&o).trim().strip_prefix("u ")?.parse().ok());
        Who { pid: pid.unwrap_or(0), names: Who::names(said) }
    }
    fn names(said: &str) -> Vec<String> {
        let mut parts = said.split('\t');
        // org.mpris.MediaPlayer2.firefox.instance_1_7 is firefox.
        let bus = parts.next().unwrap_or("").trim_start_matches("org.mpris.MediaPlayer2.");
        let bus = bus.split(".instance").next().unwrap_or("");
        std::iter::once(bus).chain(parts).map(plain).filter(|n| !n.is_empty()).collect()
    }
    /// Its streams: by the process, else by the name. A browser plays from a process of its own that it has started,
    /// while another player it has started is a different program.
    fn streams(&self, all: &BTreeMap<u32, Stream>, own: &dyn Fn(i32) -> bool) -> Vec<u32> {
        let with =
            |is: &dyn Fn(&Stream) -> bool| all.iter().filter(|(_, s)| is(s)).map(|(id, _)| *id).collect::<Vec<_>>();
        let by = with(&|s| s.pid > 0 && self.pid > 0 && (s.pid == self.pid || own(s.pid)));
        if by.is_empty() { with(&|s| s.names.iter().any(|n| self.names.contains(n))) } else { by }
    }
    fn started(&self, pid: i32) -> bool {
        let exe = |p: i32| fs::read_link(format!("/proc/{p}/exe")).ok();
        let above = |p: i32| {
            fs::read_to_string(format!("/proc/{p}/stat"))
                .ok()?
                .rsplit_once(')')?
                .1
                .split_whitespace()
                .nth(1)?
                .parse::<i32>()
                .ok()
        };
        let mut p = pid;
        for _ in 0..8 {
            match above(p) {
                Some(up) if up == self.pid => return exe(pid).is_some() && exe(pid) == exe(self.pid),
                Some(up) if up > 1 => p = up,
                _ => return false,
            }
        }
        false
    }
}

/// How far up it is, 0 to 1, and where to. The curve is flat at both ends: no corner is heard.
struct Ramp {
    at: f64,
    up: bool,
    long: Duration,
}
impl Ramp {
    fn go(&mut self, by: Duration) {
        let step = if self.long.is_zero() { 1.0 } else { by.as_secs_f64() / self.long.as_secs_f64() };
        self.at = (self.at + if self.up { step } else { -step }).clamp(0.0, 1.0);
    }
    fn share(&self) -> f64 {
        self.at * self.at * (3.0 - 2.0 * self.at)
    }
}

enum Said {
    Line(String),
    /// The island has gone.
    Over,
    Changed(Vec<Value>),
    /// PipeWire has gone, or is not there.
    Deaf,
}

/// pw-cli, which stays open and takes a line for each step.
struct Hand {
    cli: Child,
    to: ChildStdin,
}
impl Hand {
    fn new() -> Result<Hand, String> {
        let mut c = Command::new("pw-cli");
        c.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
        let mut cli = c.spawn().map_err(|e| format!("pw-cli, which comes with PipeWire, does not start: {e}"))?;
        let to = cli.stdin.take().expect("it was asked for");
        Ok(Hand { cli, to })
    }
    fn set(&mut self, id: u32, props: &str) {
        if writeln!(self.to, "set-param {id} Props {props}").is_err() {
            // Logging out ends every program at once, and this one may be the last of them.
            once(id, props);
        }
    }
    fn soft(&mut self, id: u32, s: &Stream, share: f64) {
        self.set(id, &soft(s, share));
    }
}
fn soft(s: &Stream, share: f64) -> String {
    format!(
        "{{ softVolumes: [ {} ] }}",
        s.volumes.iter().map(|v| (v * share).to_string()).collect::<Vec<_>>().join(", ")
    )
}
/// A player that hangs would have pw-cli wait for ever.
fn once(id: u32, props: &str) {
    let _ = ran(
        Command::new("pw-cli").args(["set-param", &id.to_string(), "Props", props]),
        b"",
        Duration::from_millis(500),
    );
}
impl Drop for Hand {
    fn drop(&mut self) {
        // It ends by itself with its input, but only after what it was told.
        let _ = writeln!(self.to, "quit");
        for _ in 0..40 {
            if !matches!(self.cli.try_wait(), Ok(None)) {
                return;
            }
            thread::sleep(STEP);
        }
        let _ = self.cli.kill();
        let _ = self.cli.wait();
    }
}

fn watch(say: Sender<Said>) -> Result<Child, String> {
    let mut c = Command::new("pw-dump");
    c.args(["--monitor", "--no-colors"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = c.spawn().map_err(|e| format!("pw-dump, which comes with PipeWire, does not start: {e}"))?;
    let from = BufReader::new(child.stdout.take().expect("it was asked for"));
    thread::spawn(move || {
        for all in serde_json::Deserializer::from_reader(from).into_iter::<Vec<Value>>() {
            let Ok(all) = all else { break };
            if say.send(Said::Changed(all)).is_err() {
                return;
            }
        }
        let _ = say.send(Said::Deaf);
    });
    Ok(child)
}
fn learn(streams: &mut BTreeMap<u32, Stream>, all: &[Value]) {
    for o in all {
        let Some(id) = o["id"].as_u64() else { continue };
        match Stream::read(o) {
            Some(s) => {
                streams.insert(id as u32, s);
            }
            None if o["info"].is_null() => {
                streams.remove(&(id as u32));
            }
            None => {}
        }
    }
}

fn mend() -> Result<(), String> {
    // Not into a fade that another one is in the middle of.
    let Some(_held) = lock(libc::LOCK_EX) else { return Ok(()) };
    let mut c = Command::new("pw-dump");
    let all = answer(c.arg("--no-colors"), b"", Duration::from_secs(3)).map_err(|e| format!("pw-dump: {e}"))?;
    let mut streams = BTreeMap::new();
    learn(&mut streams, &serde_json::from_slice::<Vec<Value>>(&all).map_err(|e| e.to_string())?);
    for (id, s) in streams.iter().filter(|(_, s)| s.left()) {
        // By a pw-cli each: one that stays could still be starting when it is told.
        once(*id, &soft(s, 1.0));
    }
    Ok(())
}
fn lock(how: libc::c_int) -> Option<fs::File> {
    fs::create_dir_all(own()).ok()?;
    let file = fs::File::create(own().join("fade.lock")).ok()?;
    (unsafe { libc::flock(file.as_raw_fd(), how | libc::LOCK_NB) } == 0).then_some(file)
}

fn serve() -> Result<(), String> {
    unsafe {
        for s in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
            libc::signal(s, stop as extern "C" fn(libc::c_int) as libc::sighandler_t);
        }
    }
    let (say, said) = mpsc::channel();
    let mut dump = watch(say.clone())?;
    let mut hand = Hand::new()?;
    let _held = lock(libc::LOCK_SH);
    thread::spawn(move || {
        for line in BufReader::new(std::io::stdin()).lines().map_while(Result::ok) {
            if say.send(Said::Line(line)).is_err() {
                return;
            }
        }
        let _ = say.send(Said::Over);
    });
    Fade::new(&mut hand).run(&said);
    let _ = dump.kill();
    let _ = dump.wait();
    Ok(())
}

struct Fade<'a> {
    hand: &'a mut Hand,
    all: BTreeMap<u32, Stream>,
    /// Whom it is about, until it is over: more than one if another player was picked meanwhile.
    who: Vec<(String, Who)>,
    ramp: Ramp,
    /// What each stream was given last, and when.
    given: BTreeMap<u32, (f64, Instant)>,
    /// pw-cli loses what it is told before it has started. Until a first step has come back, no time passes.
    ready: bool,
    known: bool,
    /// "low" has not been said yet.
    owed: bool,
    /// The last word, and since when the ramp is at its end.
    word: Instant,
    end: Option<Instant>,
    fine: Option<suikin::Fine>,
}
impl Fade<'_> {
    fn new(hand: &mut Hand) -> Fade<'_> {
        let ramp = Ramp { at: 1.0, up: true, long: Duration::ZERO };
        Fade {
            hand,
            all: BTreeMap::new(),
            who: vec![],
            ramp,
            given: BTreeMap::new(),
            ready: false,
            known: false,
            owed: false,
            word: Instant::now(),
            end: None,
            fine: None,
        }
    }
    fn run(&mut self, said: &mpsc::Receiver<Said>) {
        let (mut last, mut over) = (Instant::now(), false);
        loop {
            let first = said.recv_timeout(if self.who.is_empty() { STEP * 40 } else { STEP });
            if matches!(first, Err(RecvTimeoutError::Disconnected)) {
                return;
            }
            for one in first.into_iter().chain(said.try_iter()) {
                match one {
                    Said::Line(line) => self.take(&line),
                    Said::Over => STOP.store(true, Relaxed),
                    Said::Changed(all) => {
                        self.known = true;
                        learn(&mut self.all, &all);
                    }
                    Said::Deaf => {
                        self.low();
                        return;
                    }
                }
            }
            if STOP.load(Relaxed) && !over {
                over = true;
                self.turn(true, 200);
            }
            if self.who.is_empty() {
                if over || self.word.elapsed() > ALONE {
                    return;
                }
            } else {
                // After a wait, or on a busy machine, it takes longer instead of leaping.
                self.step(last.elapsed().min(2 * STEP));
            }
            last = Instant::now();
        }
    }
    fn take(&mut self, line: &str) {
        let mut words = line.splitn(3, ' ');
        let (what, ms, who) = (
            words.next().unwrap_or(""),
            words.next().and_then(|m| m.parse().ok()).unwrap_or(0),
            words.next().unwrap_or(""),
        );
        match what {
            "down" => {
                if !self.who.iter().any(|(said, _)| said == who) {
                    self.who.push((who.into(), Who::ask(who)));
                }
                self.fine = self.fine.take().or_else(|| suikin::finely().ok());
                self.owed = true;
                self.turn(false, ms);
            }
            "up" => self.turn(true, ms),
            // Still down, for the next jump.
            "stay" => self.word = Instant::now(),
            _ => {}
        }
    }
    fn turn(&mut self, up: bool, ms: u64) {
        (self.ramp.up, self.ramp.long, self.word, self.end) =
            (up, Duration::from_millis(ms.min(1000)), Instant::now(), None);
    }
    fn low(&mut self) {
        if std::mem::take(&mut self.owed) {
            let mut out = std::io::stdout();
            let _ = writeln!(out, "low").and_then(|()| out.flush());
        }
    }
    fn step(&mut self, by: Duration) {
        // The first list is still to come. If "up" comes before it, nothing has been done yet.
        if !self.known {
            if self.ramp.up {
                self.who.clear();
            }
            return;
        }
        let mut ids: Vec<u32> =
            self.who.iter().flat_map(|(_, w)| w.streams(&self.all, &|pid| w.started(pid))).collect();
        ids.sort_unstable();
        ids.dedup();
        // Muted just now: a step of this that came after it would have ended that.
        for (id, _) in self.all.iter().filter(|(_, s)| s.muted) {
            if self.given.remove(id).is_some() {
                self.hand.set(*id, "{ mute: true }");
            }
        }
        ids.retain(|id| !self.all[id].muted);
        self.given.retain(|id, _| self.all.contains_key(id));
        let runs = ids.iter().any(|id| self.all[id].running);

        self.ready |= ids.is_empty() || ids.iter().any(|id| self.near(*id)) || self.ramp.up;
        if self.ready {
            if !self.ramp.up && self.word.elapsed() > ENOUGH {
                self.turn(true, 200);
            }
            // Without a stream that runs nobody hears it, down or up. What a player starts may still come.
            if !self.ramp.up && !runs {
                self.ramp.at = 0.0;
            }
            if !self.ramp.up || runs {
                self.ramp.go(by);
            }
            if self.ramp.up && !runs && self.word.elapsed() > COMES {
                self.ramp.at = 1.0;
            }
        }
        // The share of the volume as it is now: one that the user changes meanwhile holds.
        let share = if self.ready { self.ramp.share() } else { self.ramp.share().min(0.999) };
        for id in &ids {
            let s = &self.all[id];
            // Also again, if it was lost, or if a new volume has ended it.
            if self.given.get(id).is_none_or(|(was, at)| *was != share || !near(s, share) && at.elapsed() > 4 * STEP) {
                self.hand.soft(*id, s, share);
                self.given.insert(*id, (share, Instant::now()));
            }
        }
        if self.ramp.at != if self.ramp.up { 1.0 } else { 0.0 } {
            return;
        }
        // It has arrived when PipeWire says so too.
        let since = *self.end.get_or_insert_with(Instant::now);
        if !ids.iter().all(|id| self.near(*id)) && since.elapsed() < Duration::from_millis(150) {
            return;
        }
        self.low();
        if self.ramp.up {
            self.given.clear();
            self.who.clear();
            self.fine = None;
        }
    }
    fn near(&self, id: u32) -> bool {
        self.given.get(&id).is_some_and(|(share, _)| near(&self.all[&id], *share))
    }
}
fn near(s: &Stream, share: f64) -> bool {
    s.soft.len() == s.volumes.len() && s.soft.iter().zip(&s.volumes).all(|(soft, v)| (soft - v * share).abs() < 2e-6)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn node(id: u32, name: &str, pid: i32, soft: f64) -> Value {
        json!({ "id": id, "info": { "state": "running", "props": { "media.class": "Stream/Output/Audio", "application.name": name, "application.process.id": pid },
            "params": { "Props": [ { "volume": 1.0, "mute": false, "channelVolumes": [0.5, 0.4], "softVolumes": [soft, soft] }, { "params": [] } ] } } })
    }

    #[test]
    fn a_player_is_found_by_its_process_and_else_by_its_name() {
        let mut all = BTreeMap::new();
        learn(
            &mut all,
            &[
                node(1, "Firefox", 10, 1.0),
                node(2, "Firefox", 20, 1.0),
                node(3, "Spotify", 0, 1.0),
                json!({ "id": 4, "info": { "props": { "media.class": "Audio/Sink" } } }),
            ],
        );
        assert_eq!(all.len(), 3);
        let who = |pid, said: &str| Who { pid, names: Who::names(said) }.streams(&all, &|_| false);
        assert_eq!(who(20, "org.mpris.MediaPlayer2.firefox.instance_1_7\tFirefox\tfirefox"), [2]);
        assert_eq!(who(99, "org.mpris.MediaPlayer2.firefox.instance_1_7\tMozilla\t"), [1, 2]);
        assert_eq!(who(99, "org.mpris.MediaPlayer2.spotify\t\t"), [3]);
        assert!(who(99, "org.mpris.MediaPlayer2.mpv\tmpv\tmpv").is_empty());
        learn(&mut all, &[json!({ "id": 2, "info": null })]);
        assert_eq!(all.len(), 2);
    }

    #[test]
    fn only_a_stream_left_low_is_mended() {
        let left = |soft| Stream::read(&node(1, "a", 1, soft)).unwrap().left();
        assert!(left(0.0) && left(0.3) && !left(1.0));
    }

    #[test]
    fn a_ramp_turns_round_where_it_is() {
        let mut r = Ramp { at: 1.0, up: false, long: Duration::from_millis(100) };
        r.go(Duration::from_millis(50));
        assert!((r.share() - 0.5).abs() < 1e-9);
        r.up = true;
        r.go(Duration::from_millis(500));
        assert_eq!(r.share(), 1.0);
    }
}
