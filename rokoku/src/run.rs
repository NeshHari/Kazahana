//! The time that has run: it goes on through a stop, through a change of desktop, and through the
//! end of the process, as it is kept in the state folder. It goes by the clock that nobody sets
//! and that counts while the computer sleeps; only after a restart of the machine by the time of day.
use crate::window::Order;
use serde_json::{Value, json};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    time::Duration,
};

/// The two clocks of the machine, and which start of the machine it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Now {
    pub since_boot: Duration,
    pub of_day: Duration,
    pub boot: String,
}
impl Now {
    pub fn read() -> Now {
        let get = |clock| {
            let mut t: libc::timespec = unsafe { std::mem::zeroed() };
            unsafe { libc::clock_gettime(clock, &mut t) };
            Duration::new(t.tv_sec.max(0) as u64, t.tv_nsec as u32)
        };
        Now {
            since_boot: get(libc::CLOCK_BOOTTIME),
            of_day: get(libc::CLOCK_REALTIME),
            boot: fs::read_to_string("/proc/sys/kernel/random/boot_id").unwrap_or_default().trim().into(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    /// What had run when it was last stopped.
    before: Duration,
    /// Since when it has been running, by the clock that nobody sets.
    since: Option<Duration>,
}

impl Run {
    pub fn time(&self, now: &Now) -> Duration {
        self.before + self.since.map_or(Duration::ZERO, |s| now.since_boot.saturating_sub(s))
    }
    pub fn running(&self) -> bool {
        self.since.is_some()
    }
    /// It has never run, or was put back to its beginning.
    pub fn fresh(&self) -> bool {
        *self == Run::default()
    }
    pub fn start(&mut self, now: &Now) {
        self.since.get_or_insert(now.since_boot);
    }
    pub fn stop(&mut self, now: &Now) {
        *self = Run { before: self.time(now), since: None };
    }
    pub fn toggle(&mut self, now: &Now) {
        if self.running() { self.stop(now) } else { self.start(now) }
    }
    /// From 00:00:00 again, running.
    pub fn restart(&mut self, now: &Now) {
        *self = Run { before: Duration::ZERO, since: Some(now.since_boot) };
    }

    /// Does what was ordered, and keeps it for the next process and for `rokoku time`.
    pub fn follow(&mut self, o: Order) {
        let now = Now::read();
        match o {
            Order::Open | Order::Start => self.start(&now),
            Order::Stop => self.stop(&now),
            Order::Toggle => self.toggle(&now),
            Order::Restart => self.restart(&now),
            Order::Show | Order::Changed | Order::Move | Order::Quit => return,
        }
        if let Err(e) = self.keep(&now) {
            eprintln!("{}: the time could not be kept: {e}", crate::NAME);
        }
    }

    fn json(&self, now: &Now) -> Value {
        json!({
            "before": self.before.as_millis() as u64,
            "since": self.since.map(|s| s.as_millis() as u64),
            "began": self.since.map(|_| (now.of_day.saturating_sub(self.time(now) - self.before)).as_millis() as u64),
            "boot": now.boot,
        })
    }
    fn from(v: &Value, now: &Now) -> Option<Run> {
        let of = |n: &str| v[n].as_u64().map(Duration::from_millis);
        let since = match (of("since"), of("began")) {
            (Some(s), _) if v["boot"] == now.boot.as_str() => Some(s),
            // Another start of the machine: that clock began anew, so go by the time of day.
            (Some(_), Some(began)) => {
                let ran = now.of_day.saturating_sub(began);
                if ran > now.since_boot {
                    return Some(Run { before: of("before")? + ran - now.since_boot, since: Some(Duration::ZERO) });
                }
                Some(now.since_boot - ran)
            }
            _ => None,
        };
        Some(Run { before: of("before")?, since })
    }
    /// The kept one. If there is none it is at its beginning.
    pub fn read(now: &Now) -> Run {
        let text = fs::read(file()).unwrap_or_default();
        serde_json::from_slice(&text).ok().and_then(|v| Run::from(&v, now)).unwrap_or_default()
    }
    pub fn keep(&self, now: &Now) -> io::Result<()> {
        let path = file();
        let new = path.with_extension("new");
        fs::create_dir_all(path.parent().unwrap_or(Path::new("/")))?;
        fs::write(&new, format!("{}\n", self.json(now)))?;
        fs::rename(new, path)
    }
}

/// The state folder of every program: the theme is there too.
pub fn states() -> PathBuf {
    let home = || PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".local/state");
    env::var_os("XDG_STATE_HOME").filter(|v| !v.is_empty()).map_or_else(home, PathBuf::from)
}
fn file() -> PathBuf {
    states().join(crate::NAME).join("run.json")
}

/// The six figures. After 99 hours they begin at 00 again.
pub fn figures(time: Duration) -> [u8; 6] {
    let s = time.as_secs();
    let (h, m, s) = (s / 3600 % 100, s / 60 % 60, s % 60);
    [h / 10, h % 10, m / 10, m % 10, s / 10, s % 10].map(|d| d as u8)
}
pub fn written(time: Duration) -> String {
    let [a, b, c, d, e, f] = figures(time);
    format!("{a}{b}:{c}{d}:{e}{f}")
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(boot: &str, since_boot: u64, of_day: u64) -> Now {
        Now { boot: boot.into(), since_boot: Duration::from_secs(since_boot), of_day: Duration::from_secs(of_day) }
    }
    #[test]
    fn a_stop_does_not_count_and_a_new_process_goes_on() {
        let mut r = Run::default();
        assert!(r.fresh());
        r.start(&at("a", 100, 5000));
        r.stop(&at("a", 160, 5060));
        assert_eq!(written(r.time(&at("a", 900, 5800))), "00:01:00");
        r.start(&at("a", 1000, 5900));
        let kept = r.json(&at("a", 1005, 5905));
        // The time of day was set back meanwhile, which changes nothing.
        let now = at("a", 1010, 1);
        assert_eq!(written(Run::from(&kept, &now).unwrap().time(&now)), "00:01:10");
        for now in [at("b", 30, 5940), at("b", 5000, 5940)] {
            assert_eq!(
                written(Run::from(&kept, &now).unwrap().time(&now)),
                "00:01:40",
                "after a restart of the machine"
            );
        }
        r.restart(&now);
        assert_eq!(written(r.time(&at("a", 1010 + 3 * 3600 + 25 * 60 + 45, 0))), "03:25:45");
    }
}
