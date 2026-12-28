//! Reads what is to be heard, and has it heard.

use crate::mixer::{FADE, Mixer};
use crate::pipewire::{LATE, Stream};
use crate::{Asked, Engine, score};
use std::io::{self, BufRead, Read, Write};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant, SystemTime};
use std::{fs, thread};

/// The stream is closed after this much quiet.
const QUIET: Duration = Duration::from_secs(6);
/// Without a sound server each new try would fail at once.
const AGAIN: Duration = Duration::from_secs(2);
/// From one round of the bell to the next.
const ROUND: Duration = Duration::from_millis(2400);

fn engine() -> Engine {
    Engine::new(SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(1, |t| t.as_nanos() as u64))
}

/// The next line. One that is too long or no text is passed over.
fn line(input: &mut impl BufRead) -> io::Result<Option<String>> {
    let mut bytes = Vec::new();
    loop {
        bytes.clear();
        let n = (&mut *input).take(4097).read_until(b'\n', &mut bytes)?;
        if n == 0 {
            return Ok(None);
        }
        if n > 4096 {
            if bytes.last() != Some(&b'\n') {
                input.skip_until(b'\n')?;
            }
            continue;
        }
        if let Ok(line) = std::str::from_utf8(&bytes) {
            return Ok(Some(line.trim_end_matches(['\r', '\n']).to_string()));
        }
    }
}

/// Plays what the lines from standard input ask for (`Engine::take`), until there are no more. Tells on
/// standard output what was heard: "KIND SOUND SHARE SIDE".
///
/// A new stream for each sound would start too late, so one stays open while sounds come. After some
/// seconds of quiet it is closed, and this only waits for the next line.
pub fn serve() {
    let mut engine = engine();
    engine.warm();
    let (say, said) = mpsc::sync_channel(64);
    thread::spawn(move || {
        let mut input = io::stdin().lock();
        while let Ok(Some(line)) = line(&mut input) {
            if say.send((Instant::now(), line)).is_err() {
                return;
            }
        }
    });
    let (begun, mut stream, mut failed) = (Instant::now(), None::<Stream>, None::<Instant>);
    loop {
        let got = if stream.is_some() {
            said.recv_timeout(QUIET)
        } else {
            said.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
        let (when, line) = match got {
            Ok(got) => got,
            Err(RecvTimeoutError::Timeout) => {
                stream = None;
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => {
                if let Some(s) = &stream {
                    end(s)
                }
                return;
            }
        };
        if when.elapsed() > LATE {
            continue;
        }
        let asked = engine.take(&line, when.duration_since(begun).as_secs_f64() * 1000.0);
        if matches!(asked, Asked::Nothing) || failed.is_some_and(|f| f.elapsed() < AGAIN) {
            continue;
        }
        if stream.as_ref().is_none_or(Stream::broken) {
            // The old one is closed first.
            drop(stream.take());
            match Stream::open() {
                Ok(s) => (stream, failed) = (Some(s), None),
                Err(e) => {
                    eprintln!("suikin: {e}");
                    failed = Some(Instant::now());
                }
            }
        }
        if let (Some(stream), Asked::Sound(heard, sound)) = (&mut stream, asked) {
            stream.play(sound);
            // Whoever asked may not listen.
            let _ = writeln!(io::stdout(), "{} {} {:.3} {:.2}", heard.kind, heard.name, heard.share, heard.side);
        }
    }
}
/// Lets what still sounds come to its end. Without a speaker it never does.
fn end(stream: &Stream) {
    let since = Instant::now();
    while !stream.silent() && !stream.broken() && since.elapsed() < Duration::from_secs(8) {
        thread::sleep(Duration::from_millis(20));
    }
    // What was computed last has to reach the speaker too.
    thread::sleep(Duration::from_millis(40));
}

/// A stream without a sound. While it is there PipeWire works in the small steps of this engine, about 5 ms, so
/// that whoever turns a volume meanwhile does it smoothly.
pub struct Fine {
    _stream: Stream,
}
pub fn finely() -> io::Result<Fine> {
    Ok(Fine { _stream: Stream::open()? })
}

/// Plays one line, and returns when it is over.
pub fn once(line: &str) -> io::Result<()> {
    let Asked::Sound(_, sound) = engine().take(line, 0.0) else {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("there is no sound for \"{line}\"")));
    };
    let mut stream = Stream::open()?;
    stream.play(sound);
    end(&stream);
    Ok(())
}

/// Rings the bell again and again, louder each time, until `stop` says so, and then fades. If there is no
/// speaker it goes on trying.
pub fn ring(stop: impl Fn() -> bool) -> io::Result<()> {
    let (mut engine, mut stream, mut round, mut next) = (engine(), None::<Stream>, 0, Instant::now());
    while !stop() {
        if Instant::now() >= next {
            if stream.as_ref().is_none_or(Stream::broken) {
                drop(stream.take());
                match Stream::open() {
                    Ok(s) => stream = Some(s),
                    Err(e) if e.kind() == io::ErrorKind::NotFound => return Err(e),
                    Err(_) => {}
                }
            }
            if let Some(s) = &mut stream {
                s.play(engine.sound("", score::BELL, (0.35 + 0.08 * f64::from(round)).min(1.0), 0.0, 0.0));
                round += 1;
            }
            next += ROUND;
        }
        thread::sleep(Duration::from_millis(30));
    }
    if let Some(s) = &stream {
        s.hush();
        thread::sleep(Duration::from_secs_f64(FADE + 0.04));
    }
    Ok(())
}

/// Writes what would be heard into a WAV file, to listen to it or to measure it. Each line begins with its time
/// in seconds. The same lines give the same file.
pub fn write(input: impl BufRead, file: &str, rate: u32) -> io::Result<()> {
    let mut lines = Vec::new();
    for l in input.lines().map_while(Result::ok).filter(|l| !l.trim().is_empty()) {
        let wrong =
            || io::Error::new(io::ErrorKind::InvalidData, format!("\"{l}\" is not \"SECONDS SET/KIND VOLUME [SIDE]\""));
        let (at, what) = l.split_once(' ').ok_or_else(wrong)?;
        lines.push((at.parse::<f64>().map_err(|_| wrong())?, what.to_string()));
    }
    let (mut engine, mut mixer, mut out, mut left) =
        (Engine::new(1), Mixer::new(f64::from(rate)), Vec::new(), lines.into_iter().peekable());
    while left.peek().is_some() || !mixer.silent() {
        let now = (out.len() / 4) as f64 / f64::from(rate);
        while let Some((_, line)) = left.next_if(|(at, _)| *at <= now) {
            if let Asked::Sound(_, sound) = engine.take(&line, now * 1000.0) {
                mixer.add(sound, &mut drop)
            }
        }
        for v in if mixer.silent() { [0.0; 2] } else { mixer.next(&mut drop) } {
            out.extend(((f64::from(v) * 32767.0).round() as i16).to_le_bytes());
        }
    }
    let size = out.len() as u32;
    let mut wav = Vec::with_capacity(44 + out.len());
    // 16-bit numbers, two channels.
    let head: [&[u8]; 9] = [
        b"RIFF",
        &(36 + size).to_le_bytes(),
        b"WAVEfmt ",
        &[16, 0, 0, 0, 1, 0, 2, 0],
        &rate.to_le_bytes(),
        &(rate * 4).to_le_bytes(),
        &[4, 0, 16, 0],
        b"data",
        &size.to_le_bytes(),
    ];
    wav.extend(head.concat());
    wav.extend(out);
    fs::write(file, wav)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_that_is_too_long_does_not_swallow_the_next() {
        let text = format!("{}ready\nready\n", "x".repeat(8192));
        let mut input = text.as_bytes();
        assert_eq!(line(&mut input).unwrap().as_deref(), Some("ready"));
        assert!(line(&mut input).unwrap().is_none());
    }
    #[test]
    fn a_file_holds_what_was_asked_for_and_is_the_same_each_time() {
        let file = std::env::temp_dir().join(format!("suikin-{}.wav", std::process::id()));
        let made = |rate| {
            write("0.1 cream/press 0.5\n0.3 cream/up 0.5 0.2\n".as_bytes(), file.to_str().unwrap(), rate).unwrap();
            fs::read(&file).unwrap()
        };
        let one = made(44_100);
        assert!(one == made(44_100) && one.len() > 44 + 44_100 && one[44..44 + 4 * 4400].iter().all(|b| *b == 0));
        fs::remove_file(file).unwrap();
        assert!(write("soon cream/press 1".as_bytes(), "/dev/null", 48_000).is_err());
    }
}
