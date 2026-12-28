//! The socket of the session, watari.sock: here it listens, and here every other `watari` asks it.

use super::*;
use crate::parts;
use serde_json::Value;
use std::io::Read;
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};
use std::{fs, io, thread};

pub(super) fn listen(tell: Sender<Event>) -> io::Result<()> {
    fs::create_dir_all(own())?;
    let path = own().join("watari.sock");
    if UnixStream::connect(&path).is_ok() {
        return Err(io::Error::other("a session is running already"));
    }
    let _ = fs::remove_file(&path);
    let door = UnixListener::bind(&path)?;
    thread::spawn(move || {
        for guest in door.incoming().flatten() {
            let tell = tell.clone();
            thread::spawn(move || {
                let Some(line) = first_line(&guest, patience(5000)) else { return };
                let line = line.trim();
                if let Some(v) = line.strip_prefix("parts ").and_then(|t| serde_json::from_str::<Value>(t).ok()) {
                    let env = v["env"]
                        .as_object()
                        .into_iter()
                        .flatten()
                        .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
                        .collect();
                    let pid = parts::peer(&guest);
                    if let Some(wm) = v["desk"].as_str().and_then(Wm::parse) {
                        let _ = tell.send(Event::Parts(wm, pid, v["pid"].as_i64().unwrap_or(0) as i32, env));
                        let _ = (&guest).read(&mut [0u8; 1]);
                        let _ = tell.send(Event::PartsGone(pid));
                    }
                } else if let Ok(s) = guest.try_clone() {
                    let _ = tell.send(Event::Asked(line.to_string(), s));
                }
            });
        }
    });
    Ok(())
}

/// The first line a client sends. All of it has to come within `patience`, or a client that says
/// nothing or never ends its line would be waited for for ever. After that there is no limit.
fn first_line(mut guest: &UnixStream, patience: Duration) -> Option<String> {
    let until = Instant::now() + patience;
    let (mut line, mut part) = (vec![], [0; 4096]);
    while line.len() < 1 << 16 {
        guest.set_read_timeout(Some(until.checked_duration_since(Instant::now()).filter(|d| !d.is_zero())?)).ok()?;
        match guest.read(&mut part) {
            Ok(0) => break,
            Ok(n) => line.extend(&part[..n]),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => return None,
        }
        if let Some(end) = line.iter().position(|b| *b == b'\n') {
            line.truncate(end + 1);
            break;
        }
    }
    guest.set_read_timeout(None).ok()?;
    String::from_utf8(line).ok()
}

/// Sends a line to the running session and returns its answer.
pub fn ask(line: &str) -> Result<String, String> {
    let said = crate::util::ask(&own().join("watari.sock"), &format!("{line}\n"), patience(20_000), true).map_err(
        |e| match e.kind() {
            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut => {
                "Watari does not answer. It may still be moving to another desktop: try again in a moment"
            }
            _ => "no Watari session is running: start one with \"watari run\"",
        },
    )?;
    match said.strip_prefix("error: ") {
        Some(e) => Err(e.to_string()),
        None => Ok(said),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_guest_that_says_nothing_does_not_stay() {
        let heard = |say: &'static [&'static str], ends: bool| {
            let (mine, guest) = UnixStream::pair().unwrap();
            // So that the test ends if this fails.
            guest.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            let talks = thread::spawn(move || {
                for part in say {
                    let _ = (&mine).write_all(part.as_bytes());
                    thread::sleep(Duration::from_millis(60));
                }
                if !ends {
                    thread::sleep(Duration::from_millis(1500))
                }
            });
            let began = Instant::now();
            let line = first_line(&guest, Duration::from_millis(400));
            let took = began.elapsed();
            talks.join().unwrap();
            (line, took < Duration::from_millis(1000))
        };
        assert_eq!(
            heard(&["to ni", "ri\nmore"], false),
            (Some("to niri\n".into()), true),
            "in two parts, and it stays to hear the answer"
        );
        assert_eq!(heard(&[], true), (Some(String::new()), true), "one that only looks whether somebody is there");
        assert_eq!(heard(&[], false), (None, true));
        assert_eq!(heard(&["a"; 30], false), (None, true), "nor one that goes on for ever");
    }
}
