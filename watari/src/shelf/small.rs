//! The small pictures: one file each in the cache, and beside it a JSON file with
//! the size and length. A downloaded file is only ever opened in a separate
//! process, with a limit on its memory and its time.

use super::list::Type;
use crate::util::found;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::fs::{self, DirBuilder, File, Metadata, OpenOptions};
use std::io::{self, BufReader, Cursor, Read, Seek, Write};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{self, Command, Stdio};
use std::time::{Duration, Instant, SystemTime};

/// The largest size: a film is shown on the shelf at up to 744 by 354, times two for a
/// screen at scale 2.
const WIDE: u32 = 1488;
const HIGH: u32 = 720;
/// The time limit for one step of making a picture.
const LONGEST: Duration = Duration::from_secs(10);

/// What is known of a file: its own size, its length, and its picture.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Small {
    pub w: u32,
    pub h: u32,
    pub seconds: f64,
    pub picture: Option<PathBuf>,
}

pub fn folder(cache: &Path) -> PathBuf {
    cache.join("watari/shelf")
}
/// Stays the same until the file is written to, also in later versions of Watari:
/// FNV-1a over path, size, time of the last write, and WIDE.
pub fn key(path: &Path, m: &Metadata) -> String {
    let numbers = [m.len() as i64, m.mtime(), m.mtime_nsec(), i64::from(WIDE)];
    let bytes =
        path.as_os_str().as_bytes().iter().copied().chain([0]).chain(numbers.iter().flat_map(|n| n.to_le_bytes()));
    format!("{:016x}", bytes.fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)))
}
pub fn known(cache: &Path, key: &str) -> Option<Small> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(cache.join(format!("{key}.json")))
        .ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(4097).read_to_end(&mut bytes).ok()?;
    if bytes.len() > 4096 {
        return None;
    }
    let v: Value = serde_json::from_slice(&bytes).ok()?;
    let number = |n: &str| v[n].as_u64().map(|n| n as u32);
    let name = v["picture"].as_str()?;
    if !name.is_empty() && name != format!("{key}.jpg") && name != format!("{key}.png") {
        return None;
    }
    let picture = (!name.is_empty()).then(|| cache.join(name));
    // The picture may have been deleted without its JSON file.
    if picture.as_ref().is_some_and(|p| !p.symlink_metadata().is_ok_and(|m| m.is_file())) {
        return None;
    }
    Some(Small { w: number("w")?, h: number("h")?, seconds: v["seconds"].as_f64()?, picture })
}
/// Writes a file in one step, readable by the user alone.
pub fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut name = path.as_os_str().to_owned();
    name.push(format!(".new{}", process::id()));
    let new = PathBuf::from(name);
    let _ = fs::remove_file(&new);
    let mut to = OpenOptions::new().write(true).create_new(true).mode(0o600).open(&new)?;
    to.write_all(bytes).and_then(|()| fs::rename(&new, path)).inspect_err(|_| drop(fs::remove_file(&new)))
}
pub fn remember(cache: &Path, key: &str, s: &Small) -> io::Result<()> {
    DirBuilder::new().recursive(true).mode(0o700).create(cache)?;
    let name = s.picture.as_ref().and_then(|p| p.file_name()).and_then(|n| n.to_str()).unwrap_or("");
    write(
        &cache.join(format!("{key}.json")),
        json!({ "w": s.w, "h": s.h, "seconds": s.seconds, "picture": name }).to_string().as_bytes(),
    )
}
/// Deletes what belongs to no key in the list. What is newer than the list may belong
/// to a file that is not in it yet, and stays.
pub fn clean(cache: &Path, keys: &HashSet<&str>, read_at: SystemTime) {
    for e in fs::read_dir(cache).into_iter().flatten().flatten() {
        let name = e.file_name();
        let ours = name
            .to_str()
            .and_then(|n| n.split_once('.'))
            .is_some_and(|(k, rest)| keys.contains(k) && !rest.contains(".new"));
        if !ours && e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t < read_at) {
            let _ = fs::remove_file(e.path());
        }
    }
}

/// Whether this machine can make a picture of such a file.
pub fn can(what: Type, ext: &str) -> bool {
    match what {
        Type::Image => matches!(ext, "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp"),
        Type::Video => found("ffprobe") && found("ffmpeg"),
        Type::Pdf => found("pdftoppm"),
        _ => false,
    }
}

/// The picture of a file, from the cache or made now. If none can be made,
/// that is remembered too.
pub fn of(cache: &Path, file: &Path) -> Option<PathBuf> {
    let m = fs::metadata(file).ok().filter(Metadata::is_file)?;
    let key = key(file, &m);
    if let Some(s) = known(cache, &key) {
        return s.picture;
    }
    let (what, ext) = super::list::kind_of_file(file);
    if !can(what, &ext) {
        return None;
    }
    let (mut s, png) = match what {
        Type::Image => image(file),
        Type::Video => video(file),
        _ => page(file),
    };
    if let Some(picture) = png.and_then(|p| image::load_from_memory_with_format(&p, ImageFormat::Png).ok()) {
        let picture =
            if picture.width() > WIDE || picture.height() > HIGH { picture.thumbnail(WIDE, HIGH) } else { picture };
        // A PDF page has no size in pixels, so it gets its picture's.
        if what == Type::Pdf {
            (s.w, s.h) = (picture.width(), picture.height());
        }
        s.picture = keep(cache, &key, picture);
    }
    let _ = remember(cache, &key, &s);
    s.picture
}
/// Saves it as JPEG, or as PNG if any of it is transparent.
fn keep(cache: &Path, key: &str, picture: DynamicImage) -> Option<PathBuf> {
    DirBuilder::new().recursive(true).mode(0o700).create(cache).ok()?;
    let picture = picture.into_rgba8();
    let clear = picture.pixels().any(|p| p[3] < 255);
    let mut out = Cursor::new(vec![]);
    if clear {
        picture.write_to(&mut out, ImageFormat::Png).ok()?;
    } else {
        let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 88);
        DynamicImage::from(picture).into_rgb8().write_with_encoder(encoder).ok()?;
    }
    let path = cache.join(format!("{key}.{}", if clear { "png" } else { "jpg" }));
    write(&path, out.get_ref()).ok().map(|()| path)
}

/// Gives a process low priority and at most 1.5 GB, and has it killed when the
/// process that started it ends.
pub fn humble(c: &mut Command) -> &mut Command {
    let parent = process::id() as i32;
    // Only async-signal-safe calls between fork and exec.
    unsafe {
        c.pre_exec(move || {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
            if libc::getppid() != parent {
                libc::_exit(1);
            }
            libc::setpriority(libc::PRIO_PROCESS, 0, 10);
            let memory = libc::rlimit { rlim_cur: 1536 << 20, rlim_max: 1536 << 20 };
            if libc::setrlimit(libc::RLIMIT_AS, &memory) != 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        })
    }
}
/// What a program prints, if it succeeds in time.
fn said(c: &mut Command) -> Option<Vec<u8>> {
    let mut child = humble(c.stdout(Stdio::piped()).stderr(Stdio::null())).spawn().ok()?;
    let mut out = child.stdout.take()?;
    let end = Instant::now() + LONGEST;
    let mut all = vec![];
    let mut part = [0u8; 65536];
    let whole = loop {
        let mut fd = libc::pollfd { fd: out.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        let left = end.saturating_duration_since(Instant::now()).as_millis() as i32;
        if unsafe { libc::poll(&mut fd, 1, left) } == 0 || all.len() > 64 << 20 {
            break false;
        }
        match out.read(&mut part) {
            Ok(0) => break true,
            Ok(n) => all.extend_from_slice(&part[..n]),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => break false,
        }
    };
    if !whole {
        let _ = child.kill();
    }
    (child.wait().ok()?.success() && whole).then_some(all)
}

fn image(file: &Path) -> (Small, Option<Vec<u8>>) {
    let (w, h) = size_of(file).ok().flatten().unwrap_or_default();
    let png = File::open(file).ok().and_then(|f| said(thumbnail().stdin(f)));
    #[cfg(test)]
    let png = png.map(tests::from_the_png_on);
    (Small { w, h, ..Small::default() }, png)
}
/// This same Watari, even if an update has replaced the file.
#[cfg(not(test))]
fn thumbnail() -> Command {
    let mut c = Command::new("/proc/self/exe");
    c.arg("thumbnail").arg(format!("{WIDE}x{HIGH}"));
    c
}
#[cfg(test)]
use tests::thumbnail;

fn video(file: &Path) -> (Small, Option<Vec<u8>>) {
    let mut probe = Command::new("ffprobe");
    probe.args([
        "-v",
        "error",
        "-protocol_whitelist",
        "file",
        "-select_streams",
        "V:0",
        "-of",
        "json",
        "-show_entries",
    ]);
    probe.arg("stream=width,height:stream_side_data=rotation:format=duration").arg(file).stdin(Stdio::null());
    let Some(s) = said(&mut probe).and_then(|out| film(&serde_json::from_slice(&out).ok()?)) else {
        return Default::default();
    };
    // A very short film may have a single frame, at its start.
    let at = if s.seconds < 1.0 { 0.0 } else { s.seconds / 10.0 };
    let mut ff = Command::new("ffmpeg");
    ff.args([
        "-nostdin",
        "-loglevel",
        "error",
        "-threads",
        "1",
        "-filter_threads",
        "1",
        "-protocol_whitelist",
        "file",
        "-noaccurate_seek",
        "-ss",
        &at.to_string(),
        "-i",
    ])
    .arg(file);
    let fit = format!(r"scale=min({WIDE}\,iw):min({HIGH}\,ih):force_original_aspect_ratio=decrease,format=rgb24");
    ff.args(["-map", "0:V:0", "-frames:v", "1", "-vf", &fit, "-c:v", "png", "-f", "image2pipe", "-"])
        .stdin(Stdio::null());
    let png = said(&mut ff);
    (s, png)
}
/// Size, as it is shown after rotation, and length, from ffprobe's JSON.
fn film(v: &Value) -> Option<Small> {
    let stream = &v["streams"][0];
    let side = |n: &str| stream[n].as_u64().map(|n| n as u32);
    let (w, h) = (side("width")?, side("height")?);
    let turned = stream["side_data_list"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|d| d["rotation"].as_f64())
        .any(|r| r.abs() % 180.0 == 90.0);
    let seconds = v["format"]["duration"]
        .as_str()
        .and_then(|s| s.parse().ok())
        .filter(|s: &f64| s.is_finite() && *s > 0.0)
        .unwrap_or(0.0);
    let (w, h) = if turned { (h, w) } else { (w, h) };
    Some(Small { w, h, seconds, picture: None })
}

fn page(file: &Path) -> (Small, Option<Vec<u8>>) {
    let mut c = Command::new("pdftoppm");
    c.args(["-f", "1", "-l", "1", "-singlefile", "-png", "-scale-to", &WIDE.to_string()])
        .arg(file)
        .stdin(Stdio::null());
    (Small::default(), said(&mut c))
}

/// The size of a picture the right way up, from its first bytes. An error if it
/// cannot be opened, None if it is no picture.
pub fn size_of(file: &Path) -> io::Result<Option<(u32, u32)>> {
    let mut from = BufReader::new(File::open(file)?);
    let mut first = [0u8; 2];
    if from.read_exact(&mut first).is_err() {
        return Ok(None);
    }
    // The image crate would read all of a JPEG for this.
    let found = if first == [0xff, 0xd8] { jpeg_head(&mut from) } else { from.rewind().ok().and_then(|()| head(from)) };
    Ok(found.map(|(w, h, turn)| if on_its_side(turn) { (h, w) } else { (w, h) }))
}
fn on_its_side(turn: Orientation) -> bool {
    matches!(
        turn,
        Orientation::Rotate90 | Orientation::Rotate270 | Orientation::Rotate90FlipH | Orientation::Rotate270FlipH
    )
}
fn head(from: BufReader<File>) -> Option<(u32, u32, Orientation)> {
    let mut d = ImageReader::new(from).with_guessed_format().ok()?.into_decoder().ok()?;
    let (w, h) = d.dimensions();
    Some((w, h, d.orientation().unwrap_or(Orientation::NoTransforms)))
}
/// Goes through the segments of a JPEG up to the one with its size. The orientation is
/// in one before that.
fn jpeg_head(from: &mut BufReader<File>) -> Option<(u32, u32, Orientation)> {
    let mut turn = Orientation::NoTransforms;
    let byte = |from: &mut BufReader<File>| {
        let mut b = [0u8];
        from.read_exact(&mut b).ok().map(|()| b[0])
    };
    loop {
        if byte(from)? != 0xff {
            return None;
        }
        let mut mark = byte(from)?;
        while mark == 0xff {
            mark = byte(from)?;
        }
        if matches!(mark, 0x01 | 0xd0..=0xd7) {
            continue;
        }
        let long = u16::from_be_bytes([byte(from)?, byte(from)?]).checked_sub(2)? as usize;
        match mark {
            0xc0..=0xcf if !matches!(mark, 0xc4 | 0xc8 | 0xcc) => {
                let mut b = [0u8; 5];
                from.read_exact(&mut b).ok()?;
                let (h, w) = (u16::from_be_bytes([b[1], b[2]]) as u32, u16::from_be_bytes([b[3], b[4]]) as u32);
                return (w > 0 && h > 0).then_some((w, h, turn));
            }
            0xe1 => {
                let mut b = vec![0u8; long];
                from.read_exact(&mut b).ok()?;
                if let Some(t) = b.strip_prefix(b"Exif\0\0").and_then(Orientation::from_exif_chunk) {
                    turn = t;
                }
            }
            0xd9 | 0xda => return None,
            _ => from.seek_relative(long as i64).ok()?,
        }
    }
}

/// All of a picture, the right way up. One whose pixels take more than a
/// gigabyte is not read.
pub fn open(file: &Path) -> Result<DynamicImage, String> {
    let read = || -> image::ImageResult<DynamicImage> {
        let mut reader = ImageReader::open(file)?.with_guessed_format()?;
        let mut limits = image::Limits::default();
        (limits.max_image_width, limits.max_image_height, limits.max_alloc) = (Some(16384), Some(16384), Some(1 << 30));
        reader.limits(limits.clone());
        let mut d = reader.into_decoder()?;
        limits.reserve(d.total_bytes())?;
        let turn = d.orientation()?;
        let mut picture = DynamicImage::from_decoder(d)?;
        picture.apply_orientation(turn);
        Ok(picture)
    };
    read().map_err(|e| format!("The picture could not be read: {e}"))
}

#[cfg(test)]
pub mod tests {
    use super::super::tests::Temp;
    use super::*;
    use image::{Rgb, RgbImage, Rgba, RgbaImage};
    use std::os::unix::fs::PermissionsExt;

    /// `watari thumbnail` is not built for a test: this test program does it, in
    /// a process of its own as well.
    pub fn thumbnail() -> Command {
        let mut c = Command::new("/proc/self/exe");
        c.args(["--exact", "shelf::small::tests::as_watari_thumbnail", "--ignored", "--nocapture"]);
        c
    }
    #[test]
    fn a_picture_belongs_to_its_cache_entry() {
        let t = Temp::new();
        let cache = t.0.join("cache");
        let outside = t.file("other", b"outside");
        std::os::unix::fs::symlink(&outside, t.file("cache/dummy", b"").with_file_name("k.jpg")).unwrap();
        for name in ["../other", "k.jpg", "dummy"] {
            t.file("cache/k.json", json!({"w": 1, "h": 1, "seconds": 0, "picture": name}).to_string().as_bytes());
            assert!(known(&cache, "k").is_none(), "{name}");
        }
        fs::remove_file(cache.join("k.json")).unwrap();
        std::os::unix::fs::symlink(&outside, cache.join("k.json")).unwrap();
        assert!(known(&cache, "k").is_none());
    }
    #[test]
    #[ignore = "the other tests start it"]
    fn as_watari_thumbnail() {
        let well = crate::smaller::thumbnail(&format!("{WIDE}x{HIGH}")).is_ok();
        process::exit(if well { 0 } else { 1 });
    }
    /// Without what a test program says of itself before.
    pub fn from_the_png_on(all: Vec<u8>) -> Vec<u8> {
        let at = all.windows(4).position(|w| w == b"\x89PNG").unwrap_or(0);
        all[at..].to_vec()
    }

    /// Red on the left, blue on the right.
    pub fn halves(w: u32, h: u32) -> RgbImage {
        RgbImage::from_fn(w, h, |x, _| if x < w / 2 { Rgb([250, 0, 0]) } else { Rgb([0, 0, 250]) })
    }
    /// A JPEG that says its camera was held sideways.
    pub fn turned(path: &Path, w: u32, h: u32) {
        let mut jpeg = Cursor::new(vec![]);
        halves(w, h).write_to(&mut jpeg, ImageFormat::Jpeg).unwrap();
        let exif = b"\xff\xe1\x00\x22Exif\0\0MM\x00\x2a\x00\x00\x00\x08\x00\x01\x01\x12\x00\x03\x00\x00\x00\x01\x00\x06\x00\x00\x00\x00\x00\x00";
        let jpeg = jpeg.into_inner();
        fs::write(path, [&jpeg[..2], &exif[..], &jpeg[2..]].concat()).unwrap();
    }
    fn all_of(cache: &Path, file: &Path) -> Small {
        of(cache, file);
        known(cache, &key(file, &fs::metadata(file).unwrap())).expect("nothing is known of it")
    }
    fn mode(p: &Path) -> u32 {
        fs::metadata(p).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn a_large_jpeg_and_only_once() {
        let t = Temp::new();
        let (cache, file) = (t.0.join("c/watari/shelf"), t.0.join("-a photo.jpg"));
        halves(1500, 500).save(&file).unwrap();
        let s = all_of(&cache, &file);
        let small = s.picture.clone().unwrap();
        assert_eq!((s.w, s.h, small.extension().unwrap().to_str()), (1500, 500, Some("jpg")));
        assert_eq!(image::image_dimensions(&small).unwrap(), (1488, 496));
        assert_eq!((mode(&small), mode(&small.with_extension("json")), mode(&cache)), (0o600, 0o600, 0o700));
        // A second time it is the very same file.
        let before = fs::metadata(&small).unwrap();
        assert_eq!(of(&cache, &file), Some(small.clone()));
        assert_eq!(fs::metadata(&small).unwrap().ino(), before.ino());
        assert_eq!(fs::read_dir(&cache).unwrap().count(), 2);
        // Deleted by hand: made again.
        fs::remove_file(&small).unwrap();
        assert!(of(&cache, &file).unwrap().is_file());
    }
    #[test]
    fn keys_stay_and_change_with_the_file() {
        let t = Temp::new();
        let (a, b) = (t.file("a.png", b"x"), t.file("b.png", b"x"));
        let of = |p: &Path| key(p, &fs::metadata(p).unwrap());
        assert_eq!(of(&a), of(&a));
        assert_ne!(of(&a), of(&b));
        let old = of(&a);
        fs::write(&a, b"xy").unwrap();
        assert_ne!(of(&a), old);
        // Every version of Watari has to give the same key.
        File::open(&a).unwrap().set_modified(SystemTime::UNIX_EPOCH).unwrap();
        assert_eq!(key(Path::new("/a"), &fs::metadata(&a).unwrap()), "bc3c6c56130ec9de");
    }
    #[test]
    fn see_through_stays_so_and_small_stays_small() {
        let t = Temp::new();
        let file = t.0.join("a.png");
        RgbaImage::from_pixel(40, 30, Rgba([10, 200, 10, 100])).save(&file).unwrap();
        let s = all_of(&t.0.join("c"), &file);
        let small = image::open(s.picture.as_ref().unwrap()).unwrap().into_rgba8();
        assert_eq!((small.dimensions(), small.get_pixel(3, 3).0), ((40, 30), [10, 200, 10, 100]));
        assert_eq!(s.picture.unwrap().extension().unwrap(), "png");
    }
    #[test]
    fn a_turned_photo_is_the_right_way_up() {
        let t = Temp::new();
        let file = t.0.join("a.jpeg");
        turned(&file, 1200, 600);
        assert_eq!(size_of(&file).unwrap(), Some((600, 1200)));
        let s = all_of(&t.0.join("c"), &file);
        let small = image::open(s.picture.unwrap()).unwrap().into_rgb8();
        assert_eq!((s.w, s.h, small.dimensions()), (600, 1200, (360, 720)));
        // Turned a quarter to the right, what was on the left is at the top.
        assert!(small.get_pixel(180, 100)[0] > 200 && small.get_pixel(180, 600)[2] > 200);
    }
    #[test]
    fn sizes_from_the_first_bytes() {
        let t = Temp::new();
        for (name, format) in [
            ("a.png", ImageFormat::Png),
            ("a.jpg", ImageFormat::Jpeg),
            ("a.gif", ImageFormat::Gif),
            ("a.bmp", ImageFormat::Bmp),
            ("a.webp", ImageFormat::WebP),
        ] {
            let file = t.0.join(name);
            halves(70, 50).save_with_format(&file, format).unwrap();
            assert_eq!(size_of(&file).unwrap(), Some((70, 50)), "{name}");
        }
        assert_eq!(size_of(&t.file("b.png", b"no")).unwrap(), None);
        assert_eq!(size_of(&t.file("c.jpg", b"\xff\xd8\xff")).unwrap(), None);
        assert!(size_of(&t.0.join("gone.png")).is_err());
    }
    #[test]
    fn broken_ones_are_tried_once_and_again_when_they_are_whole() {
        let t = Temp::new();
        let (cache, file) = (t.0.join("c"), t.0.join("a.png"));
        // Noise does not compress, so half the file is really half the picture.
        let noise = RgbImage::from_fn(300, 200, |x, y| {
            Rgb([(x * 7919 ^ y * 104729) as u8, (x * y * 31) as u8, (x ^ y * 57) as u8])
        });
        let mut whole = Cursor::new(vec![]);
        noise.write_to(&mut whole, ImageFormat::Png).unwrap();
        let whole = whole.into_inner();
        fs::write(&file, &whole[..whole.len() / 2]).unwrap();
        assert_eq!(all_of(&cache, &file), Small { w: 300, h: 200, seconds: 0.0, picture: None });
        assert_eq!(fs::read_dir(&cache).unwrap().count(), 1, "that it cannot be is remembered");
        fs::write(&file, &whole).unwrap();
        assert!(of(&cache, &file).is_some());
        // A file whose header says it is enormous.
        let huge = t.0.join("huge.png");
        let mut bytes = whole.clone();
        bytes[16..24].copy_from_slice(&[0, 1, 0, 0, 0, 1, 0, 0]);
        fs::write(&huge, bytes).unwrap();
        assert!(of(&cache, &huge).is_none());
        // Nothing is remembered for a kind of file that is not supported.
        let count = fs::read_dir(&cache).unwrap().count();
        assert!(
            of(&cache, &t.file("a.svg", b"<svg/>")).is_none()
                && of(&cache, &t.file("a.zip", b"x")).is_none()
                && of(&cache, &t.0).is_none()
        );
        assert_eq!(fs::read_dir(&cache).unwrap().count(), count);
    }
    #[test]
    fn only_what_is_needed_is_kept() {
        let t = Temp::new();
        for n in ["a.jpg", "a.json", "b.json", "a.jpg.new7", "odd"] {
            t.file(n, b"x");
        }
        clean(&t.0, &HashSet::from(["a"]), SystemTime::UNIX_EPOCH);
        assert_eq!(fs::read_dir(&t.0).unwrap().count(), 5, "all are newer than the list");
        clean(&t.0, &HashSet::from(["a"]), SystemTime::now() + Duration::from_secs(1));
        let mut left: Vec<_> = fs::read_dir(&t.0).unwrap().map(|e| e.unwrap().file_name()).collect();
        left.sort();
        assert_eq!(left, ["a.jpg", "a.json"]);
    }
    #[test]
    fn a_film() {
        if !found("ffmpeg") || !found("ffprobe") {
            return eprintln!("skipped: no ffmpeg");
        }
        let t = Temp::new();
        // Red for the first tenth, then blue.
        let make = |name: &str, more: &[&str]| {
            let file = t.0.join(name);
            let source = "color=red:s=1280x400:r=10:d=0.5[a];color=blue:s=1280x400:r=10:d=3.5[b];[a][b]concat";
            let ok = Command::new("ffmpeg")
                .args(["-nostdin", "-loglevel", "error", "-f", "lavfi", "-i", source, "-c:v", "mpeg4"])
                .args(more)
                .arg(&file)
                .status()
                .unwrap()
                .success();
            assert!(ok);
            file
        };
        let file = make("Recording 100%d.mp4", &[]);
        let s = all_of(&t.0.join("c"), &file);
        let small = image::open(s.picture.unwrap()).unwrap().into_rgb8();
        assert_eq!((s.w, s.h, small.dimensions()), (1280, 400, (1280, 400)));
        assert!((s.seconds - 4.0).abs() < 0.2, "{}", s.seconds);
        let turned = t.0.join("turned.mp4");
        assert!(
            Command::new("ffmpeg")
                .args(["-nostdin", "-loglevel", "error", "-display_rotation", "90", "-i"])
                .arg(&file)
                .args(["-c", "copy"])
                .arg(&turned)
                .status()
                .unwrap()
                .success()
        );
        let s = all_of(&t.0.join("c"), &turned);
        assert_eq!((s.w, s.h, image::image_dimensions(s.picture.unwrap()).unwrap()), (400, 1280, (225, 720)));
        let one = make("one.mkv", &["-frames:v", "1"]);
        assert!(of(&t.0.join("c"), &one).is_some(), "a film of one picture");
        assert_eq!(all_of(&t.0.join("c"), &t.file("no.mp4", b"no film")), Small::default());
    }
    #[test]
    fn a_page() {
        if !found("pdftoppm") {
            return eprintln!("skipped: no pdftoppm");
        }
        let t = Temp::new();
        let pdf = b"%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj\n3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 300 400]>>endobj\ntrailer<</Root 1 0 R>>\n";
        let s = all_of(&t.0.join("c"), &t.file("a b.pdf", pdf));
        assert_eq!((s.w, s.h), (540, 720));
        assert_eq!(image::image_dimensions(s.picture.unwrap()).unwrap(), (540, 720));
        assert_eq!(all_of(&t.0.join("c"), &t.file("no.pdf", b"none")).picture, None);
    }
}
