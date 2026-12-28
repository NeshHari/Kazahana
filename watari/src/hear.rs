//! What is playing, as numbers to draw: how loud each of 32 bands is, from low to
//! high, about sixty times a second, for as long as somebody reads them.
//!
//! A line is `[level, bass, beat, band, band, …]`, each from 0 to 999. beat jumps to 999
//! at each beat and falls from there. When the sound stops, one line of zeros is
//! written, and then nothing until it starts again.
//!
//! What comes from many sound cards has the volume in it already: 5 % is 78 dB less than 100 %. So
//! how loud it is says little, and everything is measured against what was heard lately. Hiss and a
//! song that fades look the same as a volume turned down, except that hiss is noise and a fade goes on falling.
//!
//! The samples come from pw-record: what goes to the current speaker, not what a microphone
//! hears. Nothing is kept or written to disk.
//!
//! `hear share` is one for all who want to know, on $XDG_RUNTIME_DIR/watari/hear.sock: whoever
//! connects gets the lines. The first one asked for listens, any other ends at once. It ends by
//! itself soon after the last reader has gone (Hearing.qml in the island).

use crate::util::*;
use std::cell::RefCell;
use std::f32::consts::PI;
use std::fs;
use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::net::{UnixListener, UnixStream};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const BANDS: usize = 32;
const RATE: f32 = 48_000.0;
/// Samples between two lines: 1/60 s.
const HOP: usize = 800;
/// Samples analysed for each line. A power of two.
const LOOK: usize = 2048;
const LOW: f32 = 42.0;
const HIGH: f32 = 13_000.0;
/// Samples below this are silence. A song at 1 % of the volume is still above it.
const SILENCE: f32 = 1e-7;
/// The strength of nothing at all, in decibels.
const NOTHING: f32 = -160.0;
/// How even the spectrum is, from 0 to 1: more than this is noise. Hiss has 0.4 to 0.6, music hardly 0.2.
const NOISE: f32 = 0.25;
/// Lines with nothing to see before it stops writing. Meanwhile the bands sink to zero.
const PATIENCE: u32 = 90;

/// With `share`, how long it stays without a reader: the next song, or a panel that was open for a moment.
const ALONE: Duration = Duration::from_millis(1200);

pub fn run(args: &[&str]) -> Result<(), String> {
    match args {
        [] => play(&mut io::stdout().lock(), &|wait| nobody(1, wait)),
        ["share"] => share(),
        _ => Err(crate::commands::misused()),
    }
}

fn share() -> Result<(), String> {
    let (path, lock) = (own().join("hear.sock"), own().join("hear.lock"));
    fs::create_dir_all(own()).map_err(|e| about(&own(), &e))?;
    let held = fs::File::create(&lock).map_err(|e| about(&lock, &e))?;
    if unsafe { libc::flock(held.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Ok(());
    }
    let _ = fs::remove_file(&path);
    let door = UnixListener::bind(&path).map_err(|e| about(&path, &e))?;
    door.set_nonblocking(true).map_err(|e| about(&path, &e))?;
    let readers = RefCell::new(Readers { door, all: vec![], line: vec![], since: Instant::now() });
    let done = play(&mut Shared(&readers), &|wait| {
        let until = Instant::now() + Duration::from_millis(wait as u64);
        loop {
            if readers.borrow_mut().gone() {
                return true;
            }
            if Instant::now() >= until {
                return false;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    });
    // Before the lock goes, so that it is never the next one's.
    let _ = fs::remove_file(&path);
    done
}

/// Everybody who is connected. One that does not keep up, or has gone, is left out.
struct Readers {
    door: UnixListener,
    all: Vec<UnixStream>,
    line: Vec<u8>,
    /// Since when nobody has been there.
    since: Instant,
}
impl Readers {
    fn come(&mut self) {
        while let Ok((one, _)) = self.door.accept() {
            if one.set_nonblocking(true).is_ok() {
                self.all.push(one);
            }
        }
    }
    fn say(&mut self) {
        self.come();
        if self.line.is_empty() {
            return;
        }
        let line = std::mem::take(&mut self.line);
        self.all.retain_mut(|one| one.write(&line).is_ok_and(|n| n == line.len()));
        if !self.all.is_empty() {
            self.since = Instant::now();
        }
    }
    fn gone(&mut self) -> bool {
        self.come();
        self.all.retain(|one| !nobody(one.as_raw_fd(), 0));
        if !self.all.is_empty() {
            self.since = Instant::now();
        }
        self.since.elapsed() > ALONE
    }
}
struct Shared<'a>(&'a RefCell<Readers>);
impl Write for Shared<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.borrow_mut().line.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    /// A line is sent whole.
    fn flush(&mut self) -> io::Result<()> {
        let mut readers = self.0.borrow_mut();
        readers.say();
        if readers.since.elapsed() > ALONE { Err(io::ErrorKind::BrokenPipe.into()) } else { Ok(()) }
    }
}

/// `gone`: whether nobody reads any more, waiting up to so many ms for that.
fn play(to: &mut impl Write, gone: &dyn Fn(i32) -> bool) -> Result<(), String> {
    let (mut silent, mut pause) = (false, 1);
    loop {
        let began = Instant::now();
        let mut play = Command::new("pw-record");
        play.args(["-P", "{ stream.capture.sink = true, node.name = watari-hear, media.name = \"what is playing\" }"])
            .args(["--raw", "--format", "f32", "--rate", "48000", "--channels", "2", "--latency", "10ms", "-"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        // It must end with this process, even if that is killed.
        unsafe {
            play.pre_exec(|| {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
                Ok(())
            });
        }
        let mut child =
            play.spawn().map_err(|e| format!("pw-record, which comes with PipeWire, does not start: {e}"))?;
        let heard = listen(child.stdout.take().expect("it was asked for"), to, &mut silent, &|| gone(0));
        let _ = child.kill();
        let _ = child.wait();
        match heard {
            Err(e) if e.kind() == io::ErrorKind::BrokenPipe => return Ok(()),
            Err(e) => return Err(e.to_string()),
            // Perhaps the sound server was restarted. If there is none, wait longer before each new try.
            Ok(()) => {
                pause = if began.elapsed() > Duration::from_secs(10) { 1 } else { (pause * 2).min(60) };
                if gone(pause * 1000) {
                    return Ok(());
                }
            }
        }
    }
}

/// Whether the reader has closed the pipe, waiting up to `wait` ms for it. In silence nothing is
/// written, so no write would fail to show it.
fn nobody(fd: i32, wait: i32) -> bool {
    let mut out = libc::pollfd { fd, events: 0, revents: 0 };
    unsafe { libc::poll(&mut out, 1, wait) > 0 }
}

/// `silent`: the last line written was the one of zeros.
fn listen(mut from: impl Read, to: &mut impl Write, silent: &mut bool, gone: &dyn Fn() -> bool) -> io::Result<()> {
    let mut ear = Ear::new();
    let mut bytes = [0u8; HOP * 8];
    // For so many lines there was nothing to see, and no sound at all.
    let (mut quiet, mut mute, mut turn) = (PATIENCE, PATIENCE, 0u32);
    while from.read_exact(&mut bytes).is_ok() {
        let mut sound = [0f32; HOP];
        for (s, b) in sound.iter_mut().zip(bytes.chunks_exact(8)) {
            let of = |i: usize| f32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
            *s = (of(0) + of(4)) * 0.5;
        }
        mute = if sound.iter().all(|s| s.abs() < SILENCE) { (mute + 1).min(PATIENCE + 1) } else { 0 };
        if mute == PATIENCE {
            ear = Ear::new();
        }
        let mut line = if mute < PATIENCE { ear.hear(&sound) } else { Line::default() };
        quiet = if mute > 0 || line.faint() { (quiet + 1).min(PATIENCE + 1) } else { 0 };
        if quiet > PATIENCE {
            turn = turn.wrapping_add(1);
            if turn.is_multiple_of(60) && gone() {
                return Err(io::ErrorKind::BrokenPipe.into());
            }
            continue;
        }
        *silent = quiet == PATIENCE;
        if *silent {
            line = Line::default();
        }
        writeln!(to, "{line}")?;
        to.flush()?;
    }
    // pw-record has ended, so the sound is over.
    if !std::mem::replace(silent, true) {
        writeln!(to, "{}", Line::default())?;
    }
    to.flush()
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Line {
    level: f32,
    bass: f32,
    beat: f32,
    bands: [f32; BANDS],
}
impl Line {
    /// Nothing that could be seen: hiss, or what is left of a song.
    fn faint(&self) -> bool {
        self.beat < 0.03 && self.bands.iter().all(|b| *b < 0.03)
    }
}
impl std::fmt::Display for Line {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let of = |x: f32| (x.clamp(0.0, 1.0) * 999.0).round() as u32;
        write!(f, "[{},{},{}", of(self.level), of(self.bass), of(self.beat))?;
        for b in self.bands {
            write!(f, ",{}", of(b))?;
        }
        write!(f, "]")
    }
}

struct Ear {
    past: [f32; LOOK],
    window: [f32; LOOK],
    turns: [(f32, f32); LOOK / 2],
    /// The recent maximum, in decibels, so that a quiet song moves as much as a loud one.
    top: f32,
    /// The maximum of this stretch and of the one before, and the lines of this one so far.
    stretch: (f32, f32, u32),
    /// It is music and does not fall from one stretch to the next.
    steady: bool,
    /// No music yet, so nothing is known of how loud it is.
    fresh: bool,
    /// How even the spectrum has been lately.
    noise: f32,
    line: Line,
    /// The recent average of the bass, and how many lines ago the last beat was.
    usual: f32,
    since: u32,
}

impl Ear {
    fn new() -> Self {
        Ear {
            past: [0.0; LOOK],
            window: std::array::from_fn(|i| 0.5 - 0.5 * (2.0 * PI * i as f32 / LOOK as f32).cos()),
            turns: std::array::from_fn(|i| {
                let a = -2.0 * PI * i as f32 / LOOK as f32;
                (a.cos(), a.sin())
            }),
            top: -12.0,
            stretch: (NOTHING, NOTHING, 0),
            steady: false,
            fresh: true,
            noise: 1.0,
            line: Line::default(),
            usual: 0.0,
            since: 99,
        }
    }

    fn hear(&mut self, sound: &[f32; HOP]) -> Line {
        self.past.copy_within(HOP.., 0);
        self.past[LOOK - HOP..].copy_from_slice(sound);
        let mut wave: [(f32, f32); LOOK] = std::array::from_fn(|i| (self.past[i] * self.window[i], 0.0));
        transform(&mut wave, &self.turns);
        let strength: [f32; LOOK / 2] = std::array::from_fn(|i| (wave[i].0.hypot(wave[i].1)) * 4.0 / LOOK as f32);
        let loud: [f32; BANDS] = std::array::from_fn(|b| band(&strength, b));

        let most = loud.iter().copied().fold(NOTHING, f32::max);
        self.weigh(most, evenness(&strength));
        let mut bands = [0f32; BANDS];
        for (b, l) in bands.iter_mut().zip(loud) {
            *b = ((l - self.top + 36.0) / 38.0).clamp(0.0, 1.0).powf(1.7);
        }
        // A band rises fast and sinks slowly.
        for (had, now) in self.line.bands.iter_mut().zip(bands) {
            *had += (now - *had) * if now > *had { 0.55 } else { 0.13 };
        }
        let bass = bands[..6].iter().sum::<f32>() / 6.0;
        self.line.bass += (bass - self.line.bass) * if bass > self.line.bass { 0.6 } else { 0.12 };
        let level = bands.iter().sum::<f32>() / BANDS as f32;
        self.line.level += (level - self.line.level) * if level > self.line.level { 0.3 } else { 0.06 };

        // A beat is when the bass is well above its average, but not right after another beat.
        self.since += 1;
        self.line.beat *= 0.86;
        if bass > 0.3 && bass > self.usual * 1.35 + 0.05 && self.since > 12 {
            self.line.beat = 1.0;
            self.since = 0;
        }
        self.usual += (bass - self.usual) * if bass > self.usual { 0.25 } else { 0.08 };
        self.line.clone()
    }

    /// Moves `top`: it rises within a few lines and falls about 2 dB a second. If music goes on evenly
    /// far below it, the volume was turned down, and it is there at once.
    fn weigh(&mut self, most: f32, even: f32) {
        self.noise = if self.fresh { even } else { self.noise + (even - self.noise) * 0.02 };
        if self.fresh && self.noise < NOISE {
            (self.top, self.fresh) = (most, false);
        }
        let (now, before, lines) = &mut self.stretch;
        *now = now.max(most);
        *lines += 1;
        if *lines == 60 {
            self.steady = *now > *before - 2.0 && self.noise < NOISE;
            if self.steady && *now < self.top - 14.0 {
                self.top = *now;
            }
            self.stretch = (NOTHING, *now, 0);
        }
        if most > self.top {
            self.top += (most - self.top) * 0.2;
        } else if self.steady {
            self.top -= 0.03;
        }
    }
}

/// How even the spectrum is between 200 and 6000 Hz: 1 if all of it is equally strong, near 0 for tones.
fn evenness(strength: &[f32; LOOK / 2]) -> f32 {
    let part = &strength[9..256];
    let (mut sum, mut logs) = (1e-24, 0.0);
    for s in part {
        let power = s * s + 1e-24;
        sum += power;
        logs += power.ln();
    }
    (logs / part.len() as f32).exp() / (sum / part.len() as f32)
}

/// Where a band begins, in hertz.
fn edge(b: usize) -> f32 {
    LOW * (HIGH / LOW).powf(b as f32 / BANDS as f32)
}

/// How loud a band is, in decibels. Music is quieter at high frequencies, by about 4 dB
/// an octave, which is added back here.
fn band(strength: &[f32; LOOK / 2], b: usize) -> f32 {
    let at = |hz: f32| hz * LOOK as f32 / RATE;
    let (from, to) = (at(edge(b)), at(edge(b + 1)));
    // The lowest bands are narrower than the FFT's resolution, so interpolate between two bins.
    let most = if to - from < 1.5 {
        let mid = (from + to) / 2.0;
        let i = mid as usize;
        let part = mid - i as f32;
        strength[i] * (1.0 - part) + strength[i + 1] * part
    } else {
        strength[from.round() as usize..(to.round() as usize).min(LOOK / 2)].iter().copied().fold(0.0, f32::max)
    };
    20.0 * most.max(1e-10).log10() + 4.0 * (edge(b) / LOW).log2()
}

/// The fast Fourier transform, in place, radix 2.
fn transform(wave: &mut [(f32, f32); LOOK], turns: &[(f32, f32); LOOK / 2]) {
    let bits = LOOK.trailing_zeros();
    for i in 0..LOOK {
        let j = i.reverse_bits() >> (usize::BITS - bits);
        if i < j {
            wave.swap(i, j);
        }
    }
    let mut size = 2;
    while size <= LOOK {
        let (half, step) = (size / 2, LOOK / size);
        for start in (0..LOOK).step_by(size) {
            for k in 0..half {
                let (c, s) = turns[k * step];
                let (a, b) = (wave[start + k], wave[start + k + half]);
                let t = (b.0 * c - b.1 * s, b.0 * s + b.1 * c);
                wave[start + k] = (a.0 + t.0, a.1 + t.1);
                wave[start + k + half] = (a.0 - t.0, a.1 - t.1);
            }
        }
        size *= 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f32, loud: f32, seconds: f32) -> Vec<f32> {
        (0..(seconds * RATE) as usize).map(|i| (2.0 * PI * hz * i as f32 / RATE).sin() * loud).collect()
    }
    fn hear(sound: &[f32]) -> Vec<Line> {
        let mut ear = Ear::new();
        sound.chunks_exact(HOP).map(|c| ear.hear(c.try_into().unwrap())).collect()
    }
    fn lines(sound: &[f32]) -> Vec<String> {
        let bytes: Vec<u8> = sound.iter().flat_map(|s| [s.to_le_bytes(), s.to_le_bytes()].concat()).collect();
        let mut out = vec![];
        listen(&bytes[..], &mut out, &mut false, &|| false).unwrap();
        String::from_utf8(out).unwrap().lines().map(String::from).collect()
    }

    #[test]
    fn a_tone_is_loudest_in_its_own_band() {
        for hz in [60.0, 220.0, 1000.0, 6000.0] {
            let last = hear(&tone(hz, 0.3, 0.6)).pop().unwrap();
            let most = (0..BANDS).max_by(|a, b| last.bands[*a].total_cmp(&last.bands[*b])).unwrap();
            let own = (0..BANDS).find(|b| hz < edge(b + 1)).unwrap();
            assert!(most.abs_diff(own) <= 1, "{hz} Hz is in band {own}, and {most} was loudest");
            assert!(last.bands[most] > 0.8, "{hz} Hz: {}", last.bands[most]);
        }
    }

    #[test]
    fn a_quiet_song_moves_as_much_as_a_loud_one() {
        let most = |loud| hear(&tone(440.0, loud, 8.0)).pop().unwrap().bands.into_iter().fold(0.0, f32::max);
        assert!((most(0.5) - most(0.02)).abs() < 0.15, "{} and {}", most(0.5), most(0.02));
    }

    /// A song: a kick twice a second, a chord that changes, and a cymbal of noise between.
    fn song(loud: f32, seconds: f32) -> Vec<f32> {
        let mut hiss = noise(1.0, seconds).into_iter();
        (0..(seconds * RATE) as usize)
            .map(|i| {
                let t = i as f32 / RATE;
                let (kick, note, root) =
                    (t * 2.0 % 1.0 / 2.0, t * 4.0 % 1.0 / 4.0, [220.0, 262.0, 196.0, 247.0][(t / 2.0) as usize % 4]);
                let chord: f32 = [1.0, 1.26, 1.5, 3.0].iter().map(|x| (2.0 * PI * root * x * t).sin()).sum();
                let cymbal = hiss.next().unwrap() * (-((kick + 0.25) % 0.5) * 30.0).exp() * 0.1;
                loud * ((2.0 * PI * 55.0 * kick).sin() * (-kick * 14.0).exp() * 0.6
                    + chord * 0.1 * (0.4 + (-note * 6.0).exp())
                    + cymbal)
            })
            .collect()
    }
    /// White noise of this strength on average.
    fn noise(loud: f32, seconds: f32) -> Vec<f32> {
        let mut x = 7u32;
        (0..(seconds * RATE) as usize)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                (x as f32 / u32::MAX as f32 * 2.0 - 1.0) * loud * 1.732
            })
            .collect()
    }
    fn times(sound: &[f32], by: f32) -> Vec<f32> {
        sound.iter().map(|s| s * by).collect()
    }
    /// How lively these lines are: the level on average, and the beats.
    fn lively(lines: &[Line]) -> (f32, usize) {
        (
            lines.iter().map(|l| l.level).sum::<f32>() / lines.len() as f32,
            lines.iter().filter(|l| l.beat == 1.0).count(),
        )
    }

    #[test]
    fn the_volume_does_not_show() {
        let song = song(0.6, 12.0);
        // 60, 20 and 5 % on the slider, as PipeWire counts it, and those as plain factors.
        let of = |by: f32| lively(&hear(&times(&song, by))[60..]);
        let (level, beats) = of(0.6f32.powi(3));
        assert!(level > 0.15 && beats >= 20, "{level} {beats}");
        for by in [0.6, 0.2, 0.05, 0.2f32.powi(3), 0.05f32.powi(3)] {
            let (l, b) = of(by);
            assert!(
                (l / level - 1.0).abs() < 0.1 && b.abs_diff(beats) <= 1,
                "times {by}: {l} and {b} beats, not {level} and {beats}"
            );
        }
        // Even its first second is.
        let first = |by: f32| lively(&hear(&times(&song, by))[..60]).0;
        assert!(
            first(0.05f32.powi(3)) > first(0.6f32.powi(3)) * 0.5,
            "{} and {}",
            first(0.05f32.powi(3)),
            first(0.6f32.powi(3))
        );
    }

    #[test]
    fn turned_down_while_it_plays_it_is_soon_as_lively() {
        let mut sound = song(0.2, 14.0);
        for s in &mut sound[(RATE * 5.0) as usize..] {
            *s *= 6e-4;
        }
        let all = hear(&sound);
        let (before, after) = (lively(&all[120..300]).0, lively(&all[480..]).0);
        assert!(after > before * 0.85, "{before}, and three seconds later {after}");
    }

    #[test]
    fn a_song_that_fades_sinks_and_does_not_come_back() {
        for (seconds, curve) in [(10.0, 1), (10.0, 3), (5.0, 2)] {
            let whole = song(0.5, 5.0 + seconds);
            let from = 5.0 * RATE;
            let faded: Vec<f32> = whole
                .iter()
                .enumerate()
                .map(|(i, s)| s * (1.0 - ((i as f32 - from) / (seconds * RATE)).max(0.0)).powi(curve))
                .collect();
            let all = hear(&faded);
            let level: Vec<f32> = all[240..].chunks(60).map(|c| lively(c).0).collect();
            assert!(level.windows(2).all(|w| w[1] < w[0] + 0.05), "it swells: {level:?}");
            assert!(*level.last().unwrap() < level[0] * 0.4, "{level:?}");
        }
        // The last chord dies away for long.
        let mut end = song(0.5, 4.0);
        end.extend(tone(220.0, 0.2, 10.0).iter().enumerate().map(|(i, s)| s * (-(i as f32) / RATE * 0.8).exp()));
        let all = hear(&end);
        let most = |l: &Line| l.bands.iter().copied().fold(0.0, f32::max);
        assert!(
            most(&all[839]) < 0.15 && all[420..].windows(60).all(|w| most(&w[59]) < most(&w[0]) + 0.05),
            "{}",
            most(&all[839])
        );
    }

    #[test]
    fn hiss_makes_no_waves() {
        for loud in [1e-3, 1e-4, 1e-6] {
            let shown = lines(&noise(loud, 20.0));
            assert_eq!(shown, [Line::default().to_string()], "alone, {loud}");
            // After a song, at whatever volume.
            for by in [0.2, 1e-4] {
                let mut sound = times(&song(0.6, 4.0), by);
                sound.extend(noise(loud * by, 20.0));
                let all = hear(&sound);
                assert!(all[330..].iter().all(|l| l.level < 0.02), "after a song times {by}, {loud}");
            }
        }
    }

    #[test]
    fn a_loud_start_is_there_at_once() {
        let mut sound = times(&song(0.6, 6.0), 1e-4);
        sound.extend(song(0.6, 1.0));
        let mut alone = vec![0.0; RATE as usize];
        alone.extend(song(0.6, 1.0));
        for (sound, at) in [(sound, 360), (alone, 60)] {
            let all = hear(&sound);
            let soon = &all[at..at + 6];
            assert!(soon.iter().any(|l| l.beat == 1.0) && soon[5].bass > 0.5, "{:?}", soon[5]);
        }
    }

    #[test]
    fn it_does_not_pump() {
        // Four seconds loud and four at half of it: the picture may differ, but stays in its bounds.
        let sound: Vec<f32> = song(0.5, 24.0)
            .iter()
            .enumerate()
            .map(|(i, s)| if (i / (4 * RATE as usize)).is_multiple_of(2) { *s } else { s * 0.5 })
            .collect();
        let level: Vec<f32> = hear(&sound)[120..].chunks_exact(60).map(|c| lively(c).0).collect();
        let (low, high) = level.iter().fold((1f32, 0f32), |(l, h), x| (l.min(*x), h.max(*x)));
        assert!(low > high * 0.55, "{level:?}");
    }

    #[test]
    fn every_kick_is_a_beat_and_only_once() {
        // Two a second, each a deep tone that dies away.
        let mut sound = vec![];
        for _ in 0..8 {
            sound.extend(tone(55.0, 0.7, 0.5).iter().enumerate().map(|(i, s)| s * (-(i as f32) / RATE * 14.0).exp()));
        }
        let beats = hear(&sound).iter().filter(|l| l.beat == 1.0).count();
        assert_eq!(beats, 8);
    }

    #[test]
    fn a_reader_that_goes_in_silence_is_missed() {
        let quiet = vec![0u8; RATE as usize * 8 * 3];
        let e = listen(&quiet[..], &mut vec![], &mut false, &|| true).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::BrokenPipe);
        // Without a sound server it starts again and again, and writes nothing more.
        let (mut out, mut silent) = (vec![], false);
        for _ in 0..3 {
            listen(&[][..], &mut out, &mut silent, &|| false).unwrap();
        }
        assert_eq!(out.iter().filter(|b| **b == b'\n').count(), 1);
    }
    #[test]
    fn all_who_connect_get_whole_lines_and_the_last_to_go_ends_it() {
        let path = std::env::temp_dir().join(format!("watari-hear-{}", std::process::id()));
        let _ = fs::remove_file(&path);
        let door = UnixListener::bind(&path).unwrap();
        door.set_nonblocking(true).unwrap();
        let readers = RefCell::new(Readers { door, all: vec![], line: vec![], since: Instant::now() });
        let (one, two) = (UnixStream::connect(&path).unwrap(), UnixStream::connect(&path).unwrap());
        let mut to = Shared(&readers);
        writeln!(to, "[{},{}]", 1, 2).unwrap();
        to.flush().unwrap();
        // Not only dropped: a program that another test starts just now has a copy of it for a moment.
        two.shutdown(std::net::Shutdown::Both).unwrap();
        writeln!(to, "[3]").unwrap();
        to.flush().unwrap();
        assert_eq!(readers.borrow().all.len(), 1, "one that has gone is left out");
        let mut said = [0u8; 10];
        (&one).read_exact(&mut said).unwrap();
        assert_eq!(&said, b"[1,2]\n[3]\n");
        assert!(!readers.borrow_mut().gone());
        drop(one);
        assert!(!readers.borrow_mut().gone(), "it waits a moment for the next");
        std::thread::sleep(ALONE + Duration::from_millis(50));
        assert!(readers.borrow_mut().gone());
        let _ = fs::remove_file(&path);
    }
    #[test]
    fn silence_is_said_once_and_then_nothing() {
        let quiet = vec![0.0; RATE as usize * 4];
        assert_eq!(lines(&quiet), [Line::default().to_string()], "only that it has ended");
        let mut sound = tone(200.0, 0.4, 1.0);
        sound.extend(&quiet);
        let all = lines(&sound);
        assert_eq!(all.len(), 60 + PATIENCE as usize, "and not once more when the sound server goes");
        assert_eq!(all[60 + PATIENCE as usize - 1], Line::default().to_string());
        assert!(all[..60].iter().all(|l| *l != Line::default().to_string()));
    }
}
