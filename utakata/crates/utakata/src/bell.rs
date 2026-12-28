//! Notifications, sent with notify-send and shown by the island. A timer's stays
//! until it is answered, and rings for up to a minute.
use crate::util::*;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

pub struct Tell<'a> {
    pub title: &'a str,
    pub body: &'a str,
    /// Each an id and its label.
    pub actions: &'a [(&'a str, &'a str)],
    /// It stays until somebody answers.
    pub stays: bool,
}

pub fn tell(t: &Tell) -> Result<Child, String> {
    let mut c = Command::new("notify-send");
    c.args(["-a", "Utakata", "-i", "utakata", "-u", if t.stays { "critical" } else { "normal" }]);
    for (name, says) in t.actions {
        c.arg("-A").arg(format!("{name}={says}"));
    }
    c.args(["--", t.title, t.body]);
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| missing("notify-send", &e))
}

/// Waits until the notification is answered. `None` when it was dismissed.
pub fn answer(child: &mut Child) -> Option<String> {
    let said = child.stdout.take().and_then(|o| BufReader::new(o).lines().map_while(Result::ok).last());
    let _ = child.wait();
    said.filter(|s| !s.trim().is_empty()).map(|s| s.trim().into())
}

/// Says that a timer has ended, and rings for a minute, louder each time, until
/// the notification is answered. Returns the answer.
pub fn ring(name: &str, loud: bool) -> Result<Option<String>, String> {
    let (title, body) = if name.is_empty() { ("Time’s up", "") } else { (name, "Time’s up") };
    let mut shown = tell(&Tell {
        title,
        body,
        actions: &[("more", "One more minute"), ("open", "Show the note"), ("stop", "Stop")],
        stays: true,
    })?;
    let waiting = thread::spawn(move || answer(&mut shown));
    if loud {
        let since = Instant::now();
        // An error means that there is no PipeWire. The notification still shows.
        let _ = suikin::ring(|| waiting.is_finished() || since.elapsed() >= Duration::from_secs(60));
    }
    Ok(waiting.join().ok().flatten())
}
