//! Makes a smaller copy beside a file, never replacing anything. Each encoder is
//! a separate process with a private temporary output and a limit on its size.
//! Images are Watari's own work (`watari smaller-image`, run as such a process):
//! decoded with the image crate and written as WebP with libwebp, or as AVIF
//! (ravif), JPEG (mozjpeg) or PNG (oxipng, lossless), scaled to fit a size if
//! asked. Video goes through ffmpeg.
use serde_json::json;
use std::fs::{self, DirBuilder, File};
use std::io;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{self, Command, Stdio};

struct Job(PathBuf);
impl Drop for Job {
    fn drop(&mut self) {
        let _ = fs::remove_file(self.0.join("output"));
        let _ = fs::remove_dir(&self.0);
    }
}

/// Deletes hidden copies that a killed Watari left unfinished: they can be as large as a film.
/// Nobody is working on one that is a day old.
fn sweep(dir: &Path, now: u128) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = e.file_name();
        let begun = name
            .to_str()
            .and_then(|n| n.strip_prefix(".watari-")?.split_once('-'))
            .and_then(|(pid, ms)| pid.parse::<u32>().ok().and(ms.parse::<u128>().ok()));
        if begun.and_then(|ms| now.checked_sub(ms)).is_some_and(|age| age > 24 * 3600 * 1000)
            && e.file_type().is_ok_and(|t| t.is_dir())
        {
            drop(Job(e.path()));
        }
    }
}

fn publish(tmp: &Path, dir: &Path, stem: &str, ext: &str) -> io::Result<PathBuf> {
    for number in 1..=1000 {
        let suffix = if number == 1 { String::new() } else { format!(" {number}") };
        let dest = dir.join(format!("{stem} — smaller{suffix}.{ext}"));
        match fs::hard_link(tmp, &dest) {
            Ok(()) => return Ok(dest),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            // FAT, exFAT and some network folders have no hard links: copy,
            // still without ever replacing a file.
            Err(e) if matches!(e.raw_os_error(), Some(libc::EPERM | libc::EOPNOTSUPP | libc::EXDEV | libc::EMLINK)) => {
                match File::create_new(&dest) {
                    Ok(mut to) => {
                        if let Err(e) = io::copy(&mut File::open(tmp)?, &mut to) {
                            let _ = fs::remove_file(&dest);
                            return Err(e);
                        }
                        return Ok(dest);
                    }
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                    Err(e) => return Err(e),
                }
            }
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::other("Too many smaller copies already exist here. Rename or remove older ones."))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Webp,
    Avif,
    Jpeg,
    Png,
}
impl Kind {
    fn parse(s: &str) -> Option<Kind> {
        Some(match s.to_ascii_lowercase().as_str() {
            "webp" => Kind::Webp,
            "avif" => Kind::Avif,
            "jpeg" | "jpg" => Kind::Jpeg,
            "png" => Kind::Png,
            _ => return None,
        })
    }
    fn ext(self) -> &'static str {
        match self {
            Kind::Webp => "webp",
            Kind::Avif => "avif",
            Kind::Jpeg => "jpg",
            Kind::Png => "png",
        }
    }
}
/// What the copy is: its kind, and the longest side it may have (0: as it is).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct How {
    pub kind: Kind,
    pub fit: u32,
}

fn convert(path: &Path, how: How) -> io::Result<serde_json::Value> {
    let file = path.canonicalize().map_err(|e| io::Error::other(crate::util::about(path, &e)))?;
    let dir = file.parent().ok_or_else(|| io::Error::other("This is not a file"))?;
    let stem = file
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| io::Error::other("The name of this file cannot be read. Rename the file first."))?;
    let ext = file.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
    let video = matches!(ext.as_str(), "mov" | "mp4" | "m4v");
    if !video && !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp") {
        return Err(io::Error::other("Choose a PNG, JPEG, WebP, MOV or MP4"));
    }
    let meta = fs::metadata(&file)?;
    let before = meta.len();
    if !meta.is_file() || before == 0 {
        return Err(io::Error::other("This file is empty"));
    }
    if !video && before > MOST {
        return Err(io::Error::other(too_long(before)));
    }
    sweep(dir, crate::util::now_ms());
    let stage = dir.join(format!(".watari-{}-{}", process::id(), crate::util::now_ms()));
    DirBuilder::new().mode(0o700).create(&stage)?;
    let job = Job(stage);
    let out = job.0.join("output");
    let mut cmd = if video {
        let side = if how.fit == 0 { 1920 } else { how.fit };
        let filter =
            format!(r"scale=min({side}\,iw):min({side}\,ih):force_original_aspect_ratio=decrease:force_divisible_by=2");
        let mut ff = Command::new("ffmpeg");
        ff.args([
            "-nostdin",
            "-nostats",
            "-loglevel",
            "error",
            "-threads",
            "1",
            "-filter_threads",
            "1",
            "-protocol_whitelist",
            "file",
            "-f",
            "mov",
            "-i",
        ])
        .arg(&file)
        .args([
            "-map",
            "0:v:0",
            "-map",
            "0:a?",
            "-map_metadata",
            "-1",
            "-c:v",
            "libx264",
            "-threads",
            "2",
            "-preset",
            "veryfast",
            "-crf",
            "25",
            "-vf",
            &filter,
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-b:a",
            "128k",
            "-movflags",
            "+faststart",
            "-f",
            "mp4",
        ])
        .arg(&out);
        ff
    } else {
        let mut image = Command::new(crate::util::this_program());
        image
            .arg("smaller-image")
            .arg(how.kind.ext())
            .arg(how.fit.to_string())
            .stdin(File::open(&file)?)
            .stdout(File::create_new(&out)?);
        // The encoders use two threads. By default rayon starts one more for every core, and
        // from sixteen cores on those alone use up the memory limit.
        image.env("RAYON_NUM_THREADS", "2");
        image
    };
    let parent = process::id() as i32;
    // Only async-signal-safe syscalls between fork and exec.
    unsafe {
        cmd.pre_exec(move || {
            // Without the Watari that asked, nobody wants the copy.
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
            if libc::getppid() != parent {
                libc::_exit(1);
            }
            let cap = if how.fit > 0 || (!video && how.kind != Kind::Webp) {
                before.saturating_mul(8).clamp(16 << 20, 512 << 20).max(before)
            } else {
                before
            };
            let limit = libc::rlimit { rlim_cur: cap, rlim_max: cap };
            if libc::setrlimit(libc::RLIMIT_FSIZE, &limit) != 0 {
                return Err(io::Error::last_os_error());
            }
            let memory = libc::rlimit { rlim_cur: 1536 << 20, rlim_max: 1536 << 20 };
            if libc::setrlimit(libc::RLIMIT_AS, &memory) != 0 {
                return Err(io::Error::last_os_error());
            }
            libc::nice(10);
            Ok(())
        });
    }
    let done = cmd.output().map_err(|e| {
        if video && e.kind() == io::ErrorKind::NotFound {
            io::Error::other(format!("ffmpeg is not installed. {}", crate::util::setup("packages")))
        } else {
            e
        }
    })?;
    // ffmpeg makes no file at all of what it cannot read.
    let after = out.metadata().map_or(0, |m| m.len());
    // A copy that was asked to have another size or kind is kept even when it is
    // not smaller in bytes; any other only when it is.
    let asked = how.fit > 0 || (!video && how.kind != Kind::Webp);
    if after >= before && !asked {
        return Ok(json!({"before":before,"after":before}));
    }
    if !done.status.success() || after == 0 {
        let said = String::from_utf8_lossy(&done.stderr);
        eprint!("{said}");
        // Pass on the one reason that the user can do something about.
        let large = said.lines().find_map(|l| l.find(TOO_LARGE).map(|at| l[at..].to_string()));
        return Err(io::Error::other(large.unwrap_or("Could not make a smaller copy of this file".into())));
    }
    fs::set_permissions(&out, fs::Permissions::from_mode(0o600))?;
    let path = publish(&out, dir, stem, if video { "mp4" } else { how.kind.ext() })?;
    Ok(json!({"before":before, "after":after, "path":path}))
}

/// The longest side a copy may be asked to have.
const MAX_SIDE: u32 = 16384;
/// The longest side Watari will decode: three 8K screens side by side have 23040.
const WIDEST: u32 = 65535;
/// The most bytes of one picture, in its file and once it is decoded: four 8K screens side by
/// side, see-through. Past it, a picture is more likely an attack than a photo.
pub const MOST: u64 = 512 << 20;

const TOO_LARGE: &str = "This picture is too large";
pub fn too_large(w: impl std::fmt::Display, h: impl std::fmt::Display) -> String {
    format!("{TOO_LARGE}: {w}x{h}")
}
fn too_long(bytes: u64) -> String {
    format!("{TOO_LARGE}: more than {} MB", bytes.min(MOST) >> 20)
}

/// Opens the file of a picture. A JPEG is read whole before its size is known, so the file's length is limited too.
fn source(file: &str) -> Result<io::BufReader<File>, String> {
    let say = |e: io::Error| format!("{file}: {e}");
    let from = File::open(file).map_err(say)?;
    let long = from.metadata().map_err(say)?.len();
    if long > MOST { Err(too_long(long)) } else { Ok(io::BufReader::new(from)) }
}
/// A picture from a file, without the turn its camera noted.
pub fn open(file: &str) -> Result<image::DynamicImage, String> {
    let read = decode_raw(source(file)?, MOST);
    read.map(|(picture, _)| picture).map_err(|e| if e.starts_with(TOO_LARGE) { e } else { format!("{file}: {e}") })
}

/// Reads a picture, and how its camera says it has to be turned. A side longer
/// than `WIDEST`, or more than `max_alloc` bytes of pixels, is refused before
/// it is decoded.
fn decode_raw(
    from: impl io::BufRead + io::Seek,
    max_alloc: u64,
) -> Result<(image::DynamicImage, image::metadata::Orientation), String> {
    use image::{ImageDecoder, ImageReader};
    let mut reader = ImageReader::new(from).with_guessed_format().map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(max_alloc);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|e| e.to_string())?;
    // into_decoder() reads only the header, so the size is checked before any
    // pixels are decoded.
    let (w, h) = decoder.dimensions();
    if w.max(h) > WIDEST || decoder.total_bytes() > max_alloc {
        return Err(too_large(w, h));
    }
    let turn = decoder.orientation().map_err(|e| e.to_string())?;
    let picture = image::DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
    Ok((picture, turn))
}
fn decode(bytes: &[u8], max_alloc: u64) -> Result<image::DynamicImage, String> {
    let (mut picture, turn) = decode_raw(io::Cursor::new(bytes), max_alloc)?;
    picture.apply_orientation(turn);
    Ok(picture)
}

/// Scales a picture down until its longest side is `fit`. This is done before it is
/// turned, so that the big picture is freed before turning makes a copy.
fn fitted(picture: image::DynamicImage, fit: u32) -> image::DynamicImage {
    let (w, h) = (picture.width(), picture.height());
    if fit == 0 || w.max(h) <= fit {
        return picture;
    }
    let scale = fit as f64 / w.max(h) as f64;
    let (nw, nh) = (((w as f64 * scale).round() as u32).max(1), ((h as f64 * scale).round() as u32).max(1));
    // Several screens side by side: as floats they would not fit into the memory limit, and
    // they are scaled by less than two.
    if w as u64 * nh as u64 * 16 > MOST && w <= nw * 2 {
        return picture.thumbnail_exact(nw, nh);
    }
    // Lanczos works in floats over the whole picture, which for a 48MP photo
    // takes more memory than the photo itself: first average it down in bytes to
    // twice the size, free the big one, and use Lanczos for the rest.
    let picture = if w > nw * 2 {
        let half = picture.thumbnail_exact(nw * 2, nh * 2);
        drop(picture);
        half
    } else {
        picture
    };
    picture.resize_exact(nw, nh, image::imageops::FilterType::Lanczos3)
}

/// AVIF at full size wants about 1.8 GB and half a minute for a 48MP photo,
/// so it is made at most this big on its longest side.
const AVIF_SIDE: u32 = 4096;

/// The longest side the WebP format allows.
const WEBP_SIDE: u32 = 16383;

/// All of stdin, at most `most` bytes. A file that is too large is refused before it is read.
fn stdin_bytes(most: u64) -> Result<Vec<u8>, String> {
    use std::io::Read;
    use std::os::fd::AsFd;
    let from = File::from(io::stdin().as_fd().try_clone_to_owned().map_err(|e| e.to_string())?);
    let mut bytes = Vec::new();
    if from.metadata().is_ok_and(|m| m.is_file() && m.len() > most) {
        return Err(too_long(most));
    }
    from.take(most + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    if bytes.len() as u64 > most {
        return Err(too_long(most));
    }
    Ok(bytes)
}

/// Reads an image on stdin and writes the copy on stdout, turned the right way
/// up and without any metadata. Run by convert() as a separate process, under
/// its limits.
pub fn image(kind: &str, fit: &str) -> Result<(), String> {
    use std::io::Write;
    let kind = Kind::parse(kind).ok_or("The kind must be webp, avif, jpeg or png")?;
    let fit: u32 = fit.parse().map_err(|_| "The size must be a number of pixels")?;
    let bytes = stdin_bytes(MOST)?;
    let (picture, turn) = decode_raw(io::Cursor::new(&bytes), 1 << 30)?;
    drop(bytes);
    let most = match kind {
        Kind::Avif => AVIF_SIDE,
        Kind::Webp => WEBP_SIDE,
        _ => WIDEST,
    };
    let fit = if fit == 0 { most } else { fit.min(most) };
    let mut picture = fitted(picture, fit);
    picture.apply_orientation(turn);
    let out = encode(picture, kind)?;
    io::stdout().lock().write_all(&out).map_err(|e| e.to_string())
}

fn encode(picture: image::DynamicImage, kind: Kind) -> Result<Vec<u8>, String> {
    let alpha = picture.color().has_alpha();
    let (w, h) = (picture.width(), picture.height());
    match kind {
        Kind::Webp => {
            if alpha {
                webp_of(picture.into_rgba8().into_raw(), w, h, true)
            } else {
                webp_of(picture.into_rgb8().into_raw(), w, h, false)
            }
        }
        Kind::Avif => {
            use rgb::FromSlice;
            let encoder = ravif::Encoder::new()
                .with_quality(72.0)
                .with_alpha_quality(80.0)
                .with_speed(6)
                .with_num_threads(Some(2));
            let made = if alpha {
                let px = picture.into_rgba8();
                encoder.encode_rgba(ravif::Img::new(px.as_raw().as_rgba(), w as usize, h as usize))
            } else {
                let px = picture.into_rgb8();
                encoder.encode_rgb(ravif::Img::new(px.as_raw().as_rgb(), w as usize, h as usize))
            };
            made.map(|m| m.avif_file).map_err(|e| e.to_string())
        }
        Kind::Jpeg => {
            // JPEG has no transparency: transparent parts are put on white.
            let px = if alpha {
                let mut white = image::RgbImage::from_pixel(w, h, image::Rgb([255, 255, 255]));
                for (to, from) in white.pixels_mut().zip(picture.into_rgba8().pixels()) {
                    let a = from[3] as u32;
                    for c in 0..3 {
                        to[c] = ((from[c] as u32 * a + 255 * (255 - a)) / 255) as u8;
                    }
                }
                white
            } else {
                picture.into_rgb8()
            };
            let jpeg = || -> io::Result<Vec<u8>> {
                let mut c = mozjpeg::Compress::new(mozjpeg::ColorSpace::JCS_RGB);
                c.set_size(w as usize, h as usize);
                c.set_quality(82.0);
                c.set_progressive_mode();
                c.set_optimize_scans(true);
                let mut c = c.start_compress(Vec::new())?;
                c.write_scanlines(px.as_raw())?;
                c.finish()
            };
            jpeg().map_err(|e| e.to_string())
        }
        Kind::Png => {
            let (color, data) = if alpha {
                (oxipng::ColorType::RGBA, picture.into_rgba8().into_raw())
            } else {
                (oxipng::ColorType::RGB { transparent_color: None }, picture.into_rgb8().into_raw())
            };
            let raw = oxipng::RawImage::new(w, h, color, oxipng::BitDepth::Eight, data).map_err(|e| e.to_string())?;
            let mut options = oxipng::Options::from_preset(2);
            options.strip = oxipng::StripChunks::All;
            raw.create_optimized_png(&options).map_err(|e| e.to_string())
        }
    }
}

/// Calls libwebp step by step, so that Watari's pixels are freed as soon as
/// libwebp has its copy: a 48MP photo is then in memory once, not twice.
fn webp_of(pixels: Vec<u8>, w: u32, h: u32, alpha: bool) -> Result<Vec<u8>, String> {
    use libwebp_sys as w_;
    unsafe {
        let mut config = std::mem::zeroed::<w_::WebPConfig>();
        if w_::WebPConfigInitInternal(
            &mut config,
            w_::WebPPreset::WEBP_PRESET_PHOTO,
            84.0,
            w_::WEBP_ENCODER_ABI_VERSION as i32,
        ) == 0
        {
            return Err("Watari needs to be rebuilt for this libwebp: run ./setup.sh watari.".into());
        }
        config.method = 4;
        let mut picture = std::mem::zeroed::<w_::WebPPicture>();
        if w_::WebPPictureInitInternal(&mut picture, w_::WEBP_ENCODER_ABI_VERSION as i32) == 0 {
            return Err("Watari needs to be rebuilt for this libwebp: run ./setup.sh watari.".into());
        }
        picture.width = w as i32;
        picture.height = h as i32;
        picture.use_argb = 0;
        let stride = (w * if alpha { 4 } else { 3 }) as i32;
        let imported = if alpha {
            w_::WebPPictureImportRGBA(&mut picture, pixels.as_ptr(), stride)
        } else {
            w_::WebPPictureImportRGB(&mut picture, pixels.as_ptr(), stride)
        };
        drop(pixels);
        if imported == 0 {
            w_::WebPPictureFree(&mut picture);
            return Err("libwebp could not read the picture".into());
        }
        let mut writer = std::mem::zeroed::<w_::WebPMemoryWriter>();
        w_::WebPMemoryWriterInit(&mut writer);
        picture.writer = Some(w_::WebPMemoryWrite);
        picture.custom_ptr = &mut writer as *mut _ as *mut std::ffi::c_void;
        let ok = w_::WebPEncode(&config, &mut picture);
        w_::WebPPictureFree(&mut picture);
        let out = if ok != 0 {
            Ok(std::slice::from_raw_parts(writer.mem, writer.size).to_vec())
        } else {
            Err(format!("libwebp could not write it ({:?})", picture.error_code))
        };
        w_::WebPMemoryWriterClear(&mut writer);
        out
    }
}

/// The clipboard's preview: reads an image on stdin and writes it as PNG on
/// stdout, scaled down to `size` ("900x360"), with no metadata and nothing on
/// disk. It limits itself to 768 MiB, enough for a 48MP photo.
pub fn thumbnail(size: &str) -> Result<(), String> {
    let (w, h) = size
        .split_once('x')
        .and_then(|(w, h)| Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?)))
        .filter(|&(w, h)| (1..=4096).contains(&w) && (1..=4096).contains(&h))
        .ok_or("The size must look like 900x360")?;
    unsafe {
        let memory = libc::rlimit { rlim_cur: 768 << 20, rlim_max: 768 << 20 };
        libc::setrlimit(libc::RLIMIT_AS, &memory);
    }
    let bytes = stdin_bytes(256 << 20)?;
    let picture = decode(&bytes, MOST)?;
    drop(bytes);
    let small = if picture.width() > w || picture.height() > h { picture.thumbnail(w, h) } else { picture };
    let mut out = Vec::new();
    small.into_rgba8().write_to(&mut io::Cursor::new(&mut out), image::ImageFormat::Png).map_err(|e| e.to_string())?;
    use std::io::Write;
    io::stdout().lock().write_all(&out).map_err(|e| e.to_string())
}

/// Makes a smaller copy of a clipboard image and prints both sizes. It replaces
/// the clipboard only when the panel answers "copy" on stdin.
pub fn clipboard(id: &str) -> Result<(), String> {
    use std::io::Write;
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
        return Err("This is not a number from the clipboard's history".into());
    }
    unsafe {
        let limit = libc::rlimit { rlim_cur: 1536 << 20, rlim_max: 1536 << 20 };
        if libc::setrlimit(libc::RLIMIT_AS, &limit) != 0 {
            return Err("Could not set the memory limit for shrinking".into());
        }
        libc::nice(10);
    }
    let source = Command::new("cliphist").args(["decode", id]).output().map_err(|e| e.to_string())?;
    if !source.status.success() {
        return Err("Could not read the image from the clipboard. Copy it again.".into());
    }
    let before = source.stdout.len();
    let picture = decode(&source.stdout, 768 << 20)?;
    drop(source);
    let small = encode(picture, Kind::Webp)?;
    println!("{}", json!({"before":before,"after":small.len()}));
    io::stdout().flush().map_err(|e| e.to_string())?;
    if small.len() >= before {
        return Ok(());
    }
    let mut line = String::new();
    io::stdin().read_line(&mut line).map_err(|e| e.to_string())?;
    if line.trim() != "copy" {
        return Ok(());
    }
    crate::clipboard::again(id);
    let mut copy = Command::new("wl-copy")
        .args(["--type", "image/webp"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let sent = copy.stdin.take().ok_or("Could not send the smaller image to the clipboard")?.write_all(&small);
    if !copy.wait().map_err(|e| e.to_string())?.success() || sent.is_err() {
        return Err("Could not copy the image. Check that wl-clipboard is installed.".into());
    }
    Ok(())
}

/// Watari smaller FILE [--as webp|avif|jpeg|png] [--fit PIXELS]
pub fn run(args: &[&str]) -> Result<(), String> {
    let mut how = How { kind: Kind::Webp, fit: 0 };
    let mut paths = Vec::new();
    let mut batch = false;
    let mut rest = args.iter();
    while let Some(&a) = rest.next() {
        match a {
            "--as" => {
                how.kind = rest.next().and_then(|k| Kind::parse(k)).ok_or("After --as comes webp, avif, jpeg or png")?
            }
            "--fit" => {
                how.fit = rest
                    .next()
                    .and_then(|n| n.parse().ok())
                    .filter(|&n: &u32| (16..=MAX_SIDE).contains(&n))
                    .ok_or("After --fit comes the longest side in pixels, from 16 to 16384")?
            }
            "--batch" => batch = true,
            // All that follows are file names, even if they begin with "-".
            "--" => paths.extend(rest.by_ref()),
            _ if paths.is_empty() || batch => paths.push(a),
            _ => return Err("One file at a time, or: watari smaller --batch FILES".into()),
        }
    }
    if paths.len() > 1 && !batch {
        return Err("One file at a time, or: watari smaller --batch FILES".into());
    }
    if paths.is_empty() || paths.len() > 32 {
        return Err(if paths.is_empty() { crate::commands::misused() } else { "At most 32 files at once".into() });
    }
    if batch {
        // One codec at a time. A broken item must not lose the other results.
        let mut rows = Vec::with_capacity(paths.len());
        for path in paths {
            let mut result = convert(Path::new(path), how).unwrap_or_else(|e| json!({"error":e.to_string()}));
            result["source"] = json!(path);
            rows.push(result);
        }
        println!("{}", json!({"items":rows}));
    } else {
        let result = convert(Path::new(paths[0]), how).map_err(|e| e.to_string())?;
        println!("{result}");
    }
    Ok(())
}

/// Cuts a screenshot to this size, from the top left corner. One that has the
/// size already is not written again.
pub fn trim(file: &str, width: &str, height: &str) -> Result<(), String> {
    let say = |e: &dyn std::fmt::Display| format!("{file}: {e}");
    let number = |s: &str| s.parse::<u32>().ok().filter(|n| *n > 0).ok_or(format!("{s} is not a size in pixels"));
    let (width, height) = (number(width)?, number(height)?);
    drop(source(file)?);
    if image::image_dimensions(file).map_err(|e| say(&e))? == (width, height) {
        return Ok(());
    }
    let picture = open(file)?;
    if picture.width() < width || picture.height() < height {
        return Err(say(&format!("it is only {}x{}", picture.width(), picture.height())));
    }
    // Written to a new file first, because there is no other copy of the screenshot.
    let real = fs::canonicalize(file).map_err(|e| say(&e))?;
    let new = real.with_extension(format!("new{}", process::id()));
    let put = || {
        fs::metadata(&real)
            .and_then(|m| fs::set_permissions(&new, m.permissions()))
            .and_then(|()| fs::rename(&new, &real))
    };
    let done = picture
        .crop_imm(0, 0, width, height)
        .save_with_format(&new, image::ImageFormat::Png)
        .map_err(|e| say(&e))
        .and_then(|()| put().map_err(|e| say(&e)));
    done.inspect_err(|_| drop(fs::remove_file(&new)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn copies_do_not_replace_existing_files() {
        let d = std::env::temp_dir().join(format!("watari-copy-test-{}", process::id()));
        fs::create_dir(&d).unwrap();
        let tmp = d.join("input");
        fs::write(&tmp, "new").unwrap();
        let existing = d.join("photo — smaller.webp");
        fs::write(&existing, "old").unwrap();
        let next = publish(&tmp, &d, "photo", "webp").unwrap();
        assert_eq!(fs::read(next).unwrap(), b"new");
        assert_eq!(fs::read(existing).unwrap(), b"old");
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn a_broken_film_is_said_in_words_and_leaves_nothing() {
        let d = std::env::temp_dir().join(format!("watari-film-test-{}", process::id()));
        fs::create_dir(&d).unwrap();
        let film = d.join("broken.mov");
        fs::write(&film, "no film").unwrap();
        // With ffmpeg here, and without.
        let said = convert(&film, How { kind: Kind::Webp, fit: 0 }).unwrap_err().to_string();
        assert!(
            said == "Could not make a smaller copy of this file" || said.starts_with("ffmpeg is not installed"),
            "{said}"
        );
        assert_eq!(fs::read_dir(&d).unwrap().count(), 1);
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn what_a_copy_that_was_ended_left_behind_goes_the_next_day() {
        let d = std::env::temp_dir().join(format!("watari-sweep-test-{}", process::id()));
        let day = 24 * 3600 * 1000;
        let now = 10 * day;
        for name in [".watari-7-5", &format!(".watari-7-{}", now - day), ".watari-notes", ".watari-7-x", "watari-7-5"] {
            fs::create_dir_all(d.join(name)).unwrap();
            fs::write(d.join(name).join("output"), "half").unwrap();
        }
        // A folder with other files in it stays, and so do they.
        fs::create_dir(d.join(".watari-8-5")).unwrap();
        fs::write(d.join(".watari-8-5/mine"), "mine").unwrap();
        sweep(&d, now);
        assert!(!d.join(".watari-7-5").exists() && d.join(".watari-8-5/mine").exists());
        assert_eq!(fs::read_dir(&d).unwrap().count(), 5, "one that is still being made, and other names, stay");
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn decodes_what_the_clipboard_holds() {
        for format in [
            image::ImageFormat::Png,
            image::ImageFormat::Jpeg,
            image::ImageFormat::Gif,
            image::ImageFormat::Bmp,
            image::ImageFormat::WebP,
        ] {
            let mut bytes = Vec::new();
            image::DynamicImage::new_rgb8(40, 20).write_to(&mut io::Cursor::new(&mut bytes), format).unwrap();
            let picture = decode(&bytes, 1 << 20).unwrap();
            assert_eq!((picture.width(), picture.height()), (40, 20), "{format:?}");
        }
    }
    #[test]
    fn every_kind_reads_back_as_the_same_picture() {
        let mut picture = image::RgbImage::new(64, 32);
        for (x, y, p) in picture.enumerate_pixels_mut() {
            *p = image::Rgb([(x * 4) as u8, (y * 8) as u8, 128]);
        }
        let picture = image::DynamicImage::ImageRgb8(picture);
        for kind in [Kind::Webp, Kind::Avif, Kind::Jpeg, Kind::Png] {
            let bytes = encode(picture.clone(), kind).unwrap();
            let back = if kind == Kind::Avif { None } else { Some(decode(&bytes, 1 << 20).unwrap()) };
            if let Some(back) = back {
                assert_eq!((back.width(), back.height()), (64, 32), "{kind:?}");
                let diff: u64 = back
                    .to_rgb8()
                    .as_raw()
                    .iter()
                    .zip(picture.to_rgb8().as_raw())
                    .map(|(a, b)| (*a as i64 - *b as i64).unsigned_abs())
                    .sum();
                let mean = diff as f64 / (64.0 * 32.0 * 3.0);
                assert!(if kind == Kind::Png { mean == 0.0 } else { mean < 6.0 }, "{kind:?} is {mean} off");
            } else {
                assert!(bytes.len() > 32 && &bytes[4..12] == b"ftypavif", "an AVIF file");
            }
        }
    }
    #[test]
    fn fits_the_longest_side_and_never_grows() {
        let p = image::DynamicImage::new_rgb8(400, 100);
        let f = fitted(p.clone(), 200);
        assert_eq!((f.width(), f.height()), (200, 50));
        let same = fitted(p, 1000);
        assert_eq!((same.width(), same.height()), (400, 100));
    }
    #[test]
    fn options_are_read() {
        assert!(run(&["a.png", "--as", "tiff"]).is_err());
        assert!(run(&["a.png", "--fit", "3"]).is_err());
        assert!(
            run(&["a.png", "b.png"]).unwrap_err().contains("--batch")
                && run(&["--", "a.png", "b.png"]).unwrap_err().contains("--batch")
        );
        assert!(run(&["--", "--fit"]).unwrap_err().starts_with("--fit: "), "a file of that name, which is not there");
    }
    #[test]
    fn refuses_more_pixels_than_it_may_hold() {
        let mut bytes = Vec::new();
        image::DynamicImage::new_rgb8(2000, 2000)
            .write_to(&mut io::Cursor::new(&mut bytes), image::ImageFormat::Png)
            .unwrap();
        assert!(decode(&bytes, 1 << 20).is_err());
    }
    #[test]
    fn a_screenshot_is_trimmed_to_its_size_and_never_grown() {
        let file = std::env::temp_dir().join(format!("watari-trim-{}.png", process::id()));
        let name = file.to_str().unwrap();
        image::RgbaImage::from_fn(9, 6, |x, y| image::Rgba([x as u8, y as u8, 7, 255])).save(&file).unwrap();
        // A hard link to the same file: writing into the file in place would change it too.
        let as_it_was = file.with_extension("before.png");
        let _ = fs::remove_file(&as_it_was);
        fs::hard_link(&file, &as_it_was).unwrap();
        assert!(trim(name, "10", "6").is_err());
        assert!(trim(name, "0", "6").is_err());
        trim(name, "7", "5").unwrap();
        assert_eq!(
            image::image_dimensions(&as_it_was).unwrap(),
            (9, 6),
            "it was written over, and half of it would be left on a full disk"
        );
        fs::remove_file(&as_it_was).unwrap();
        let cut = image::open(&file).unwrap().into_rgba8();
        assert_eq!((cut.dimensions(), cut.get_pixel(6, 4).0), ((7, 5), [6, 4, 7, 255]));
        fs::remove_file(&file).unwrap();
    }
}
