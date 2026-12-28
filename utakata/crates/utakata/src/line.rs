//! The socket between the command line and the resident process, in the login's
//! runtime folder. One line of JSON goes there, one comes back.
use crate::util::*;
use serde_json::{Value, json};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use std::{fs, thread};

pub fn door() -> PathBuf {
    runtime().join("utakata.sock")
}
/// Names the desktop where the window was last asked for.
pub fn wanted() -> PathBuf {
    runtime().join("utakata.wanted")
}
pub fn display() -> Option<String> {
    var("WAYLAND_DISPLAY")
}

const MOST: u64 = 64 << 20;

pub fn read(from: &UnixStream) -> io::Result<Value> {
    let mut line = String::new();
    BufReader::new(from.take(MOST)).read_line(&mut line)?;
    serde_json::from_str(&line).map_err(io::Error::other)
}
pub fn write_to(mut to: &UnixStream, v: &Value) -> io::Result<()> {
    to.write_all(format!("{v}\n").as_bytes())
}

/// Asks the resident process, if there is one.
pub fn ask(what: &Value) -> io::Result<Value> {
    let s = UnixStream::connect(door())?;
    s.set_read_timeout(Some(Duration::from_secs(5)))?;
    s.set_write_timeout(Some(Duration::from_secs(5)))?;
    write_to(&s, what)?;
    read(&s)
}

/// Asks for something only the window can do. Starts Utakata if it is not running,
/// and moves it here if it is on another desktop.
pub fn window(mut what: Value) -> Result<Value, String> {
    let here = display()
        .ok_or("There is no desktop here to open a window on. \"utakata help\" lists what works without one")?;
    what["display"] = json!(here);
    let patience = Instant::now() + Duration::from_secs(8);
    let mut started = false;
    loop {
        match ask(&what) {
            Ok(v) if v["elsewhere"] != true => return answered(v),
            _ if Instant::now() > patience => {
                return Err(format!("The window did not open. The log says why: {}", log().display()));
            }
            _ => {}
        }
        if !started {
            let _ = fs::write(wanted(), &here);
            start().map_err(|e| format!("Utakata could not be started: {e}"))?;
            started = true;
        }
        thread::sleep(Duration::from_millis(5));
    }
}
pub fn answered(v: Value) -> Result<Value, String> {
    match v["error"].as_str() {
        Some(e) => Err(e.into()),
        None => Ok(v),
    }
}

pub fn log() -> PathBuf {
    state().join("utakata.log")
}
fn start() -> io::Result<()> {
    fs::create_dir_all(state())?;
    let log = fs::File::create(log())?;
    let mut c = Command::new(std::env::current_exe()?);
    c.arg("stay")
        .env("UTAKATA_ASKED", "1")
        .current_dir(home())
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log);
    // In its own session, so closing the terminal does not end it.
    unsafe { c.pre_exec(|| if libc::setsid() < 0 { Err(io::Error::last_os_error()) } else { Ok(()) }) };
    c.spawn().map(drop)
}
