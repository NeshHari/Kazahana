//! Pictures in a note. The size is read from the file's header at once, so that no line jumps
//! later. A thread then decodes the picture and scales it to the size it is shown in.
use crate::{
    app::App,
    look::{Colour, Tone},
    paint::{Rect, Sheet},
    pen::Pen,
};
use std::{
    collections::HashMap,
    fs::File,
    io::{self, Read},
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{Receiver, Sender, channel},
    },
};
use utakata_ink::Act;

/// The greatest height a picture is shown at.
const HIGH: f32 = 340.0;
/// The limit for all decoded pictures together, in pixels.
const MOST: usize = 24 << 20;
/// Room above and under it.
const ROOM: f32 = 8.0;

struct Known {
    path: PathBuf,
    w: u32,
    h: u32,
    /** The Exif orientation. */
    turn: u8,
}
type Key = (String, i32);
pub struct Pictures {
    known: HashMap<String, Option<Known>>,
    /// Pictures by name and width, and when each was last shown. Without a sheet it is still being decoded, or cannot be read.
    ready: HashMap<Key, (Option<Arc<Sheet>>, u64)>,
    turn: u64,
    done: (Sender<Done>, Receiver<Done>),
    /// Tells the window that one is ready. Without it pictures are decoded while drawing.
    pub ping: Option<Arc<dyn Fn() + Send + Sync>>,
}
type Done = (Key, Option<Sheet>);
impl Default for Pictures {
    fn default() -> Pictures {
        Pictures { known: HashMap::new(), ready: HashMap::new(), turn: 0, done: channel(), ping: None }
    }
}

impl Pictures {
    /// The size it is shown at in this width. `None` if there is no such picture.
    fn size(&self, name: &str, width: f32) -> Option<(f32, f32)> {
        let k = self.known.get(name)?.as_ref()?;
        let (w, h) = (k.w as f32, k.h as f32);
        let by = (width / w).min(HIGH / h).min(1.0);
        Some(((w * by).round().max(1.0), (h * by).round().max(1.0)))
    }
    /// The height it takes under its line.
    pub fn height(&self, name: &str, width: f32) -> f32 {
        self.size(name, width).map_or(0.0, |s| s.1 + 2.0 * ROOM)
    }
    /// Takes the pictures that threads have finished.
    fn take(&mut self) {
        while let Ok((key, sheet)) = self.done.1.try_recv() {
            let turn = self.turn;
            self.ready.insert(key, (sheet.map(Arc::new), turn));
        }
    }
    /// The theme has changed, and transparent pictures are blended with its ground.
    pub fn forget(&mut self) {
        self.ready.clear();
    }
}

/// The files of the pictures that a text shows.
fn named(text: &str) -> impl Iterator<Item = &str> {
    text.match_indices("![").filter_map(|(i, _)| {
        let rest = text[i..].lines().next()?;
        let from = rest.find("](")? + 2;
        Some(&rest[from..from + rest[from..].find(')')?])
    })
}

impl App {
    /// Reads the sizes of the pictures in a text before it is laid out.
    pub(crate) fn learn(&mut self, text: &str) {
        for name in named(text) {
            if self.words.pictures.known.get(name).is_some_and(Option::is_some) {
                continue;
            }
            let known = self.keep.file(name).and_then(|path| {
                let (w, h, turn) = head(&path).ok()??;
                Some(Known { path, w, h, turn })
            });
            self.words.pictures.known.insert(name.into(), known);
        }
    }
    pub(crate) fn picture(&mut self, pen: &mut Pen, name: &str, r: Rect) {
        let ground = self.tones[Tone::Ground as usize];
        let all = &mut self.words.pictures;
        let Some((w, h)) = all.size(name, r.w) else { return };
        let r = Rect::new(r.x, r.y + ROOM, w, h);
        let wide = ((w * pen.scale).round() as i32).max(1);
        let key = (name.to_string(), wide);
        all.take();
        all.turn += 1;
        let turn = all.turn;
        if !all.ready.contains_key(&key)
            && let Some(Some(k)) = all.known.get(name)
        {
            let (path, held, high) = (k.path.clone(), k.turn, ((h * pen.scale).round() as i32).max(1));
            let read = move || read(&path, held, (wide, high), ground).ok();
            match all.ping.clone() {
                Some(ping) => {
                    let (to, this) = (all.done.0.clone(), key.clone());
                    std::thread::spawn(move || {
                        if to.send((this, read())).is_ok() {
                            ping();
                        }
                    });
                    all.ready.insert(key.clone(), (None, turn));
                }
                None => {
                    all.ready.insert(key.clone(), (read().map(Arc::new), turn));
                }
            }
        }
        match all.ready.get_mut(&key) {
            Some((Some(s), seen)) => {
                *seen = turn;
                pen.sheet(s, r, 8.0, 1.0);
            }
            _ => pen.fill(r, 8.0, Tone::Raised, 1.0),
        }
        // The one shown longest ago goes first.
        let big = |s: &Option<Arc<Sheet>>| s.as_ref().map_or(0, |s| s.sizes.iter().map(|s| s.2.len()).sum());
        let mut sum: usize = all.ready.values().map(|r| big(&r.0)).sum();
        while sum > MOST && all.ready.len() > 1 {
            let Some(old) =
                all.ready.iter().filter(|r| r.1.0.is_some() && *r.0 != key).min_by_key(|r| r.1.1).map(|r| r.0.clone())
            else {
                break;
            };
            if let Some((s, _)) = all.ready.remove(&old) {
                sum -= big(&s);
            }
        }
    }
    /// Saves a picture beside the notes and shows it at the caret.
    pub fn attach(&mut self, name: &str, bytes: &[u8]) {
        if self.slide.is_some() || self.grid.is_some() {
            return;
        }
        let named = match self.keep.put_file(name, bytes) {
            Ok(n) => n,
            Err(e) => return self.say(format!("The picture could not be saved: {e}")),
        };
        self.learn(&format!("![]({named})"));
        let p = self.page();
        let at = p.at(p.line_of(p.lead()));
        // It gets a line of its own.
        let before = if p.text()[at].trim().is_empty() { "" } else { "\n" };
        self.act(Act::Paste(format!("{before}![]({named})\n")));
    }
}

/// Width, height and orientation, from the header of a PNG or a JPEG.
fn head(path: &Path) -> io::Result<Option<(u32, u32, u8)>> {
    let mut b = vec![];
    File::open(path)?.take(1 << 20).read_to_end(&mut b)?;
    Ok(head_of(&b).filter(|s| s.0 > 0 && s.1 > 0 && s.0 as u64 * s.1 as u64 <= 100_000_000))
}
fn head_of(b: &[u8]) -> Option<(u32, u32, u8)> {
    let two = |i: usize| Some(u16::from_be_bytes(b.get(i..i + 2)?.try_into().ok()?) as u32);
    let four = |i: usize| Some(u32::from_be_bytes(b.get(i..i + 4)?.try_into().ok()?));
    if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some((four(16)?, four(20)?, 1));
    }
    if !b.starts_with(&[0xff, 0xd8]) {
        return None;
    }
    let (mut i, mut turn) = (2, 1);
    loop {
        if *b.get(i)? != 0xff {
            return None;
        }
        let kind = *b.get(i + 1)?;
        if kind == 0xff {
            i += 1;
            continue;
        }
        let long = two(i + 2)? as usize;
        match kind {
            0xc0..=0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf => {
                let (h, w) = (two(i + 5)?, two(i + 7)?);
                return Some(if turn > 4 { (h, w, turn) } else { (w, h, turn) });
            }
            0xe1 => {
                if let Some(t) = b.get(i + 4..i + 2 + long).and_then(held) {
                    turn = t;
                }
            }
            _ => {}
        }
        i += 2 + long;
    }
}
/// The Exif orientation, 1 to 8.
fn held(b: &[u8]) -> Option<u8> {
    let b = b.strip_prefix(b"Exif\0\0")?;
    let small = b.starts_with(b"II");
    let two = |i: usize| {
        let v = b.get(i..i + 2)?.try_into().ok()?;
        Some(if small { u16::from_le_bytes(v) } else { u16::from_be_bytes(v) })
    };
    let at = {
        let v = b.get(4..8)?.try_into().ok()?;
        if small { u32::from_le_bytes(v) } else { u32::from_be_bytes(v) }
    } as usize;
    (0..two(at)? as usize)
        .map(|n| at.saturating_add(2 + 12 * n))
        .find(|e| two(*e) == Some(0x112))
        .and_then(|e| two(e + 8))
        .filter(|v| (1..=8).contains(v))
        .map(|v| v as u8)
}

fn read(path: &Path, held: u8, to: (i32, i32), ground: Colour) -> io::Result<Sheet> {
    let mut b = vec![];
    File::open(path)?.take(256 << 20).read_to_end(&mut b)?;
    let (w, h, n, px) = open(b)?;
    if w == 0 || h == 0 || px.len() < w * h * n {
        return Err(io::Error::other("half a picture"));
    }
    // Each pixel is the average of all those it stands for, so that small pictures are not jagged.
    let (tw, th) = (to.0 as usize, to.1 as usize);
    let (bw, bh) = if held > 4 { (th, tw) } else { (tw, th) };
    let mut out = vec![0u32; tw * th];
    let cut = |i: usize, all: usize, of: usize| {
        let a = i * all / of;
        a..((i + 1) * all / of).max(a + 1).min(all)
    };
    for y in 0..bh {
        let rows = cut(y, h, bh);
        for x in 0..bw {
            let cols = cut(x, w, bw);
            let mut s = [0u32; 4];
            for r in rows.clone() {
                for p in px[(r * w + cols.start) * n..(r * w + cols.end) * n].chunks_exact(n) {
                    let (c, a) = match *p {
                        [g] => ([g, g, g], 255),
                        [g, a] => ([g, g, g], a),
                        [r, g, b] => ([r, g, b], 255),
                        [r, g, b, a] => ([r, g, b], a),
                        _ => ([0; 3], 0),
                    };
                    for i in 0..3 {
                        s[i] += (c[i] as u32 * a as u32 + ground[i] as u32 * (255 - a as u32)) / 255;
                    }
                }
            }
            let many = (rows.len() * cols.len()) as u32;
            let (dx, dy) = match held {
                2 => (bw - 1 - x, y),
                3 => (bw - 1 - x, bh - 1 - y),
                4 => (x, bh - 1 - y),
                5 => (y, x),
                6 => (bh - 1 - y, x),
                7 => (bh - 1 - y, bw - 1 - x),
                8 => (y, bw - 1 - x),
                _ => (x, y),
            };
            out[dy * tw + dx] = 0xff000000 | (s[0] / many) << 16 | (s[1] / many) << 8 | (s[2] / many);
        }
    }
    Ok(Sheet::flat(to.0, to.1, out))
}
/// Width, height, bytes per pixel, and the pixels.
fn open(b: Vec<u8>) -> io::Result<(usize, usize, usize, Vec<u8>)> {
    let e = |e: &dyn std::fmt::Display| io::Error::other(e.to_string());
    if b.starts_with(b"\x89PNG") {
        let mut d = png::Decoder::new(io::Cursor::new(b));
        d.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut r = d.read_info().map_err(|x| e(&x))?;
        let mut px = vec![0; r.output_buffer_size().ok_or_else(|| e(&"too big"))?];
        let i = r.next_frame(&mut px).map_err(|x| e(&x))?;
        return Ok((i.width as usize, i.height as usize, i.color_type.samples(), px));
    }
    let mut d = zune_jpeg::JpegDecoder::new(io::Cursor::new(b));
    let px = d.decode().map_err(|x| e(&x))?;
    let (w, h) = d.dimensions().ok_or_else(|| e(&"no size"))?;
    Ok((w, h, px.len() / (w * h).max(1), px))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn made(w: u32, h: u32, px: &[u8]) -> Vec<u8> {
        let mut b = vec![];
        let mut e = png::Encoder::new(&mut b, w, h);
        e.set_color(png::ColorType::Rgba);
        e.write_header().unwrap().write_image_data(px).unwrap();
        b
    }
    #[test]
    fn files_named_in_a_text() {
        assert_eq!(
            named("a ![x](files/a.png) ![](b.jpg)\n![open](\n[no](c)").collect::<Vec<_>>(),
            ["files/a.png", "b.jpg"]
        );
    }
    #[test]
    fn how_big_and_how_held() {
        assert_eq!(head_of(&made(2, 1, &[0; 8])), Some((2, 1, 1)));
        let mut jpeg = vec![0xff, 0xd8, 0xff, 0xe1, 0, 34];
        jpeg.extend(b"Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0");
        jpeg.extend([0xff, 0xc0, 0, 17, 8, 0, 30, 0, 40, 3]);
        assert_eq!(head_of(&jpeg), Some((30, 40, 6)));
        // A file cut short is not a picture, and must not crash.
        for n in 0..jpeg.len() - 1 {
            assert_eq!(head_of(&jpeg[..n]), None);
        }
        assert_eq!(head_of(b"GIF89a"), None);
    }
    #[test]
    fn small_turned_and_seen_through() {
        let f = std::env::temp_dir().join(format!("utakata-face-{}.png", std::process::id()));
        std::fs::write(&f, made(2, 2, &[255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 9, 9, 9, 0])).unwrap();
        let s = read(&f, 1, (2, 2), [1, 2, 3]).unwrap();
        assert_eq!(s.sizes[0].2, [0xffff0000, 0xff00ff00, 0xff0000ff, 0xff010203]);
        assert_eq!(
            read(&f, 6, (2, 2), [1, 2, 3]).unwrap().sizes[0].2,
            [0xff0000ff, 0xffff0000, 0xff010203, 0xff00ff00]
        );
        assert_eq!(read(&f, 1, (1, 1), [1, 2, 3]).unwrap().sizes[0].2, [0xff404040]);
        std::fs::remove_file(&f).unwrap();
    }
}
