//! Whether the screens are locked, and the lock that the next desktop gets if the last one had it.

use super::*;
use std::os::fd::AsRawFd;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use std::{fs, thread};

/// The answer to a crossing asked for while the screens are locked. The lock would end with its
/// desktop, and the next one would be open.
pub(super) const LOCKED: &str = "the screens are locked";
/// Whether the screens are locked, or just being locked: scripts/lock.sh writes `locked` for the
/// first and holds `lock.lock` during both.
pub(super) fn locked() -> bool {
    let its = runtime().join("island");
    let held = |f: fs::File| unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_SH | libc::LOCK_NB) } != 0;
    fs::read_to_string(its.join("locked")).is_ok_and(|s| !s.trim().is_empty())
        || fs::File::open(its.join("lock.lock")).is_ok_and(held)
}
/// Whether the desktop was locked when it ended: lock.sh leaves this file then, before it clears `locked`.
pub(super) fn left_locked() -> bool {
    let was = locked();
    fs::remove_file(runtime().join("island/left-locked")).is_ok() || was
}
/// The desktop that crashed was locked: lock this one before anything else happens on it.
pub(super) fn lock_again(env: &Env) -> Result<(), String> {
    let mut lock = Command::new(home().join("scripts/lock.sh"))
        .envs(env)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let end = Instant::now() + patience(12_000);
    while Instant::now() < end {
        match lock.try_wait() {
            Ok(Some(said)) if said.success() => return Ok(()),
            Ok(None) => thread::sleep(Duration::from_millis(5)),
            Ok(Some(said)) => return Err(said.to_string()),
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("it took too long".into())
}
