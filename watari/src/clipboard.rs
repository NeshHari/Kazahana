//! `watari clipboard`: what is kept of what is copied, and how it is deleted again.
//!
//! wl-paste starts `watari remember` for every copy. Two kinds are never kept: what the
//! program marks as a secret, and what comes from a program that you left out or that
//! known.rs lists. Wayland does not say which program copied. So front.rs records which
//! window is in front, and every program that was in front around the copy counts. If
//! that is not known, the copy is not kept.
//!
//! rules.rs reads and writes the list of programs in ~/.config/watari/never-kept.
//! history.rs talks to cliphist, which keeps the history itself.

pub mod front;
mod history;
mod known;
mod rules;

use crate::commands::misused;
use crate::util::words;
use rules::{Rules, Why};
use serde_json::{Map, json};
use std::collections::BTreeSet;
use std::io::{self, Read};
use std::os::fd::AsRawFd;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Reads the whole copy, or fails if it is larger than `limit` or takes longer than `wait`.
fn offer(from: &mut (impl Read + AsRawFd), limit: usize, wait: Duration) -> io::Result<Vec<u8>> {
    let mut fd = libc::pollfd { fd: from.as_raw_fd(), events: libc::POLLIN, revents: 0 };
    let mut bytes = Vec::new();
    let mut part = [0u8; 8192];
    let began = Instant::now();
    loop {
        let left = wait.saturating_sub(began.elapsed());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let ready = unsafe { libc::poll(&mut fd, 1, left.as_millis().max(1) as i32) };
        if ready < 0 {
            let e = io::Error::last_os_error();
            if e.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Err(e);
        }
        if ready == 0 {
            continue;
        }
        let n = from.read(&mut part)?;
        if n == 0 {
            return Ok(bytes);
        }
        if bytes.len() + n > limit {
            return Err(io::ErrorKind::InvalidData.into());
        }
        bytes.extend_from_slice(&part[..n]);
    }
}

/// From here on, only the user can read the files we create.
fn alone() {
    unsafe { libc::umask(0o077) };
}

/// wl-paste says in CLIPBOARD_STATE whether this copy is a secret. Asking the clipboard
/// again might answer for the next copy. Only "data" is kept.
pub fn remember() -> Result<(), String> {
    let began = front::now();
    let forgotten = history::forgotten();
    if std::env::var("CLIPBOARD_STATE").as_deref() != Ok("data") {
        return Ok(());
    }
    alone();
    let around = front::around(began)?;
    let what = words(offer(&mut io::stdin().lock(), 64 * 1024 * 1024, Duration::from_secs(5)))?;
    // Until this is dropped, nobody else changes the rules or the history.
    let turn = history::turn()?;
    let rules = Rules::read()?;
    if around.apps.iter().any(|a| rules.never(a).is_some()) || history::forgotten() != forgotten {
        return Ok(());
    }
    history::store(&turn, &what, around.makers)
}
/// The program because of which a copy made now would not be kept, if there is one.
fn excluded() -> Result<Option<String>, String> {
    let around = front::around(front::now())?;
    let rules = Rules::read()?;
    Ok(around.apps.into_iter().find(|a| rules.never(a).is_some()))
}

/// Tells the history that the next copy is number `id` again, or a smaller version of it.
pub fn again(id: &str) {
    alone();
    history::again(id);
}

pub fn run(args: &[&str]) -> Result<(), String> {
    alone();
    match args {
        [] => show(),
        ["never", app] => {
            let turn = history::turn()?;
            Rules::read()?.add(app)?;
            drop(turn);
            let kept = history::from(app)?.len();
            println!("What is copied in {app} is not kept from now on.");
            if kept > 0 {
                let (copies, them) = if kept == 1 {
                    ("1 copy from it is".into(), "it")
                } else {
                    (format!("{kept} copies from it are"), "them")
                };
                println!("{copies} still kept. \"watari clipboard forget from {app}\" removes {them}.");
            }
            Ok(())
        }
        ["keep", app] => {
            // Without the lock, a "never" between our read and our write would be lost.
            let _turn = history::turn()?;
            Rules::read()?.take_away(app)?;
            println!("What is copied in {app} is kept from now on.");
            Ok(())
        }
        ["forget", "everything"] => history::forget_all(),
        ["forget", "from", app] => {
            let left = history::forget_from(app)?;
            if left > 0 {
                let copies = if left == 1 { "1 copy is".into() } else { format!("{left} copies are") };
                println!(
                    "{copies} left whose program is not known. Some of that may be from {app}. \"watari clipboard list 750\" shows what is kept, \"watari clipboard forget everything\" removes all of it."
                );
            }
            Ok(())
        }
        ["forget", ids @ ..] if !ids.is_empty() => {
            let ids: Option<Vec<u64>> = ids.iter().map(|i| i.parse().ok()).collect();
            history::forget(&ids.ok_or_else(misused)?)
        }
        ["copy", id] => copy(id),
        ["list", most] => {
            println!("{}", history::list(most.parse().map_err(|_| misused())?)?);
            Ok(())
        }
        ["about", apps @ ..] => about(apps),
        ["may"] => {
            println!("{}", excluded()?.map_or("yes".into(), |a| format!("no: {a}")));
            Ok(())
        }
        ["follow"] => {
            // In a thread: it may have to wait for the history, and following must not.
            std::thread::spawn(history::begin);
            words(front::follow())
        }
        _ => Err(misused()),
    }
}

fn show() -> Result<(), String> {
    let rules = Rules::read()?;
    println!("Never kept, besides what is marked as a secret:");
    for line in &rules.own {
        println!("  {line}");
    }
    for k in known::ALL.iter().filter(|k| !rules.let_in(k)) {
        println!("  {} (a password manager: {})", k.name, k.ids[0]);
    }
    let all = history::ids()?.len();
    println!("\n{all} {} kept, in {}", if all == 1 { "copy" } else { "copies" }, history::file()?.display());
    println!("The list is in {}", rules::file().display());
    Ok(())
}

/// For the island: which of these programs are left out, why, and which copies are kept from each.
fn about(apps: &[&str]) -> Result<(), String> {
    Rules::begin();
    let rules = Rules::read()?;
    let kept = history::by_program()?;
    let mut said = Map::new();
    for app in apps {
        let names = rules::names(app);
        let why = rules.never_by(&names);
        let copies: BTreeSet<u64> =
            kept.iter().filter(|(a, _)| !names.is_disjoint(a)).flat_map(|(_, ids)| ids).copied().collect();
        said.insert(
            app.to_string(),
            json!({
                "never": why.is_some(),
                "manager": known::of(&names).is_some(),
                "own": matches!(why, Some(Why::Own)),
                "kept": copies,
            }),
        );
    }
    let managers: Vec<_> = known::ALL.iter().map(|k| json!({"name": k.name, "app": k.ids[0], "ids": k.ids})).collect();
    println!("{}", json!({"apps": said, "own": rules.own, "managers": managers, "all": history::ids()?.len()}));
    Ok(())
}

fn copy(id: &str) -> Result<(), String> {
    let id: u64 = id.parse().map_err(|_| misused())?;
    let mut from = words(Command::new("cliphist").args(["decode", &id.to_string()]).stdout(Stdio::piped()).spawn())?;
    again(&id.to_string());
    let out = from.stdout.take().ok_or("Could not read that copy from the clipboard's history")?;
    let done = words(Command::new("wl-copy").stdin(out).stdout(Stdio::null()).stderr(Stdio::null()).status())?;
    let read = words(from.wait())?;
    if done.success() && read.success() {
        return Ok(());
    }
    history::not_again();
    Err("Could not put it on the clipboard. Check that wl-clipboard is installed.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::os::unix::net::UnixStream;

    #[test]
    fn the_whole_copy_or_nothing() {
        let read = |text: &[u8], close: bool| {
            let (mut from, mut to) = UnixStream::pair().unwrap();
            to.write_all(text).unwrap();
            if close {
                drop(to);
            }
            offer(&mut from, 4, Duration::from_millis(100))
        };
        assert_eq!(read(b"four", true).unwrap(), b"four");
        assert_eq!(read(b"fives", true).unwrap_err().kind(), io::ErrorKind::InvalidData);
        assert_eq!(read(b"part", false).unwrap_err().kind(), io::ErrorKind::TimedOut);
    }
}
