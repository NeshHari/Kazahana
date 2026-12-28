//! Work for the screenshot tool: finds the straight edges in a screenshot, for the
//! selection to snap to, and writes the PNG in the end.
//!
//! grim and the island pass pictures on as PPM, which are plain pixels: at 4K a PNG
//! takes half a second to write or read, and the user would have to wait for it.

use crate::smaller::{MOST, too_large};
use std::fs::File;
use std::io::Read;
use std::path::Path;

/// Plain pixels, three bytes each.
struct Dots {
    w: usize,
    h: usize,
    /// Where the first one is in `bytes`.
    from: usize,
    bytes: Vec<u8>,
}
impl Dots {
    /// Reads "P6", width, height and 255, each followed by one space or newline. Returns where the
    /// pixels begin, width, height, and where the pixels end.
    fn head(bytes: &[u8]) -> Option<(usize, usize, usize, usize)> {
        let (mut from, mut words) = (0, vec![]);
        while words.len() < 4 {
            let end = from + bytes.get(from..)?.iter().take(20).position(|b| b.is_ascii_whitespace())?;
            words.push(std::str::from_utf8(&bytes[from..end]).ok()?.to_string());
            from = end + 1;
        }
        let (w, h): (usize, usize) = (words[1].parse().ok()?, words[2].parse().ok()?);
        let whole = w.checked_mul(h)?.checked_mul(3)?.checked_add(from)?;
        (words[0] == "P6" && words[3] == "255" && w > 0 && h > 0).then_some((from, w, h, whole))
    }
    /// Reads the header, and then no more than it says there is.
    fn read(mut file: impl Read) -> Result<Dots, String> {
        let (mut bytes, none) = (vec![], || "it is not a PPM picture".to_string());
        let mut more =
            |bytes: &mut Vec<u8>, n: usize| file.by_ref().take(n as u64).read_to_end(bytes).map_err(|e| e.to_string());
        more(&mut bytes, 84)?;
        let (from, w, h, whole) = Dots::head(&bytes).ok_or_else(none)?;
        let rest = whole.saturating_sub(bytes.len());
        if (whole - from) as u64 > MOST || bytes.try_reserve_exact(rest).is_err() {
            return Err(too_large(w, h));
        }
        more(&mut bytes, rest)?;
        if bytes.len() < whole { Err(none()) } else { Ok(Dots { w, h, from, bytes }) }
    }
    fn open(file: &str) -> Result<Dots, String> {
        File::open(file).map_err(|e| e.to_string()).and_then(Dots::read).map_err(|e| format!("{file}: {e}"))
    }
    fn row(&self, y: usize) -> &[u8] {
        &self.bytes[self.from + y * self.w * 3..self.from + (y + 1) * self.w * 3]
    }
}

/// How much two neighbours have to differ in one colour channel to be an edge. In Mocha the
/// ground and a card are 13 apart; in a gradient the steps are far smaller.
const STEP: u8 = 9;
/// Shorter edges, in pixels, are taken for letters.
const LONG: usize = 56;
/// How many edges are kept, the longest first.
const EDGES: usize = 500;

/// An edge: the pixel it lies in front of, its start and its end.
type Line = [usize; 3];

fn apart(a: &[u8], b: &[u8]) -> bool {
    a[0].abs_diff(b[0]).max(a[1].abs_diff(b[1])).max(a[2].abs_diff(b[2])) >= STEP
}
fn longest(mut all: Vec<Line>) -> Vec<Line> {
    all.sort_by_key(|l| (std::cmp::Reverse(l[2] - l[1]), l[0], l[1]));
    all.truncate(EDGES);
    all
}
/// The vertical edges, and the horizontal ones.
fn lines(d: &Dots) -> (Vec<Line>, Vec<Line>) {
    let (mut upright, mut lying) = (vec![], vec![]);
    let mut runs = vec![0; d.w];
    for y in 0..d.h {
        let row = d.row(y);
        for (x, run) in runs.iter_mut().enumerate().skip(1) {
            if apart(&row[x * 3 - 3..x * 3], &row[x * 3..x * 3 + 3]) {
                *run += 1;
                continue;
            }
            if *run >= LONG {
                upright.push([x, y - *run, y]);
            }
            *run = 0;
        }
        if y == 0 {
            continue;
        }
        let (above, mut run) = (d.row(y - 1), 0);
        for x in 0..=d.w {
            if x < d.w && apart(&above[x * 3..x * 3 + 3], &row[x * 3..x * 3 + 3]) {
                run += 1;
                continue;
            }
            if run >= LONG {
                lying.push([y, x - run, x]);
            }
            run = 0;
        }
    }
    upright.extend(runs.iter().enumerate().filter(|(_, run)| **run >= LONG).map(|(x, run)| [x, d.h - run, d.h]));
    (longest(upright), longest(lying))
}

/// Writes the upper left part of a picture, of this size, as a PNG.
fn make(file: &str, width: &str, height: &str, to: &Path) -> Result<(), String> {
    let number = |s: &str| s.parse::<usize>().ok().filter(|n| *n > 0).ok_or(format!("{s} is not a size in pixels"));
    let (w, h, d) = (number(width)?, number(height)?, Dots::open(file)?);
    if d.w < w || d.h < h {
        return Err(format!("{file}: it is only {}x{}", d.w, d.h));
    }
    let part: Vec<u8> = (0..h).flat_map(|y| &d.row(y)[..w * 3]).copied().collect();
    image::save_buffer_with_format(to, &part, w as u32, h as u32, image::ColorType::Rgb8, image::ImageFormat::Png)
        .map_err(|e| format!("{}: {e}", to.display()))
}

pub fn run(args: &[&str]) -> Result<(), String> {
    match args {
        ["lines", file] => {
            let (x, y) = lines(&Dots::open(file)?);
            println!("{}", serde_json::json!({ "x": x, "y": y }));
            Ok(())
        }
        ["make", file, width, height, to] => make(file, width, height, Path::new(to)),
        _ => Err(crate::commands::misused()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    fn picture(w: usize, h: usize, dot: impl Fn(usize, usize) -> [u8; 3]) -> Vec<u8> {
        let mut all = format!("P6\n{w} {h}\n255\n").into_bytes();
        for y in 0..h {
            for x in 0..w {
                all.extend(dot(x, y));
            }
        }
        all
    }
    #[test]
    fn the_sides_of_a_card_are_found_and_what_runs_softly_is_not() {
        // A card on a gradient, and a letter.
        let d = Dots::read(
            picture(300, 200, |x, y| {
                if (40..240).contains(&x) && (30..150).contains(&y) {
                    [30, 30, 46]
                } else if x == 270 && (20..40).contains(&y) {
                    [255; 3]
                } else {
                    [(x / 30) as u8, 10, (y / 20) as u8]
                }
            })
            .as_slice(),
        )
        .unwrap();
        let (x, y) = lines(&d);
        assert_eq!(x, [[40, 30, 150], [240, 30, 150]]);
        assert_eq!(y, [[30, 40, 240], [150, 40, 240]]);
    }
    #[test]
    fn an_edge_that_goes_right_through_ends_with_the_picture() {
        let d = Dots::read(picture(120, 90, |x, _| if x < 50 { [0; 3] } else { [90; 3] }).as_slice()).unwrap();
        assert_eq!(lines(&d), (vec![[50, 0, 90]], vec![]));
    }
    #[test]
    fn no_more_is_read_than_the_picture_has() {
        let mut said = picture(40, 2, |_, _| [7; 3]);
        let whole = said.len();
        said.extend([9; 500]);
        let mut from = said.as_slice();
        assert_eq!((Dots::read(&mut from).unwrap().bytes.len(), from.len()), (whole, 500));
        assert!(Dots::read(&b"P6\n60000 60000\n255\n"[..]).is_err_and(|e| e.contains("too large: 60000x60000")));
        assert!(Dots::read(&b"P6\n18446744073709551615 3\n255\n"[..]).is_err());
    }
    #[test]
    fn it_is_cut_to_its_size_and_never_grown() {
        let dir = std::env::temp_dir().join(format!("watari-shot-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let (from, to) = (dir.join("a.ppm"), dir.join("a.png"));
        fs::write(&from, picture(9, 6, |x, y| [x as u8, y as u8, 7])).unwrap();
        let name = from.to_str().unwrap();
        assert!(make(name, "10", "6", &to).is_err() && make(name, "0", "6", &to).is_err() && !to.exists());
        make(name, "7", "5", &to).unwrap();
        let cut = image::open(&to).unwrap().into_rgb8();
        assert_eq!((cut.dimensions(), cut.get_pixel(6, 4).0), ((7, 5), [6, 4, 7]));
        fs::write(&from, b"P6\n9 6\n255\nshort").unwrap();
        assert!(make(name, "2", "2", &to).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
