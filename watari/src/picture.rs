//! What the screenshot tool has to know about its picture: where lines of text and
//! long edges are, so that the marker and the boxes snap to them, and the text in a part.

use crate::smaller::open;
use image::{DynamicImage, GrayImage, imageops};
use serde_json::json;
use std::io::{Cursor, Write};
use std::process::{Command, Stdio};

pub fn run(args: &[&str]) -> Result<(), String> {
    match args {
        ["see", file, dense, hidden @ ..] if hidden.len() < 2 => {
            let dense: f32 = dense
                .parse()
                .ok()
                .filter(|d| (0.5..=8.0).contains(d))
                .ok_or("The scale must be a number from 0.5 to 8, such as 1.5")?;
            let mut grey = open(file)?.into_luma8();
            unsee(&mut grey, &parts(hidden.first().unwrap_or(&""))?);
            let (across, down) = edges(&grey, (40.0 * dense) as usize);
            println!("{}", json!({ "lines": lines(&grey, dense), "across": across, "down": down }));
            Ok(())
        }
        ["words", file, part] => {
            let n: Vec<u32> = part
                .split(',')
                .map(str::parse)
                .collect::<Result<_, _>>()
                .map_err(|_| "The part must look like 100,80,640,200")?;
            let [x, y, w, h] = n[..] else { return Err("The part must look like 100,80,640,200".into()) };
            let said = read(&open(file)?, [x, y, w, h])?;
            if said.is_empty() {
                return Err("No text was found here".into());
            }
            copy(&said)?;
            println!("{said}");
            Ok(())
        }
        _ => Err(crate::commands::misused()),
    }
}

/// Parts as `X,Y,W,H;X,Y,W,H`, in pixels. They may reach beyond the picture.
fn parts(said: &str) -> Result<Vec<[i64; 4]>, String> {
    said.split(';')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let n: Vec<i64> = p
                .split(',')
                .map(str::parse)
                .collect::<Result<_, _>>()
                .map_err(|_| "The hidden parts must look like 10,20,300,40;50,60,70,80")?;
            n.try_into().map_err(|_| "The hidden parts must look like 10,20,300,40;50,60,70,80".to_string())
        })
        .collect()
}
/// Paints over the hidden parts before text is looked for: the marker snaps to the end of a line,
/// and would give away how long a hidden word is. Each row is filled with the pixel to the left
/// of the part.
fn unsee(p: &mut GrayImage, hidden: &[[i64; 4]]) {
    let (wide, high) = (p.width() as i64, p.height() as i64);
    // For each part, the row where it begins (1) and ends (-1), with its left and right.
    let mut turns = Vec::new();
    for [x, y, w, h] in hidden {
        let (left, right) = ((*x).clamp(0, wide) as usize, x.saturating_add(*w).clamp(0, wide) as usize);
        let (top, end) = ((*y).clamp(0, high), y.saturating_add(*h).clamp(0, high));
        if left < right && top < end {
            turns.extend([(top, 1, left, right), (end, -1, left, right)]);
        }
    }
    turns.sort_unstable();
    // Row by row, so that each pixel is visited once, however many parts overlap there. `more`
    // is how many more parts lie on a pixel than on the one before it.
    let (mut more, mut next, mut open) = (vec![0i32; wide as usize + 1], 0, 0);
    for (y, row) in p.chunks_exact_mut(wide.max(1) as usize).enumerate() {
        while let Some((_, by, left, right)) = turns.get(next).filter(|t| t.0 == y as i64) {
            more[*left] += by;
            more[*right] -= by;
            open += by;
            next += 1;
        }
        if open == 0 {
            continue;
        }
        let (mut over, mut before) = (0, 128);
        for (dot, more) in row.iter_mut().zip(&more) {
            over += more;
            if over > 0 {
                *dot = before;
            }
            before = *dot;
        }
    }
}

/// How much two neighbouring pixels have to differ for an edge: the panes of a
/// dark theme are only a little lighter than what is behind them.
const EDGE: i16 = 6;
/// The same for the strokes of letters.
const STROKE: i16 = 28;
/// How many edges are kept, the longest first. They are searched at every move of the pointer.
const MOST: usize = 400;

/// A straight edge: its position, its start and its end.
type Edge = [usize; 3];

/// Straight edges at least `long`, across and down.
fn edges(p: &GrayImage, long: usize) -> (Vec<Edge>, Vec<Edge>) {
    let (w, h) = (p.width() as usize, p.height() as usize);
    let d = p.as_raw();
    let across = runs(h, w, long, |y, x| d[y * w + x].abs_diff(d[(y - 1) * w + x]) as i16 >= EDGE);
    // Row by row here too: walking down the columns would miss the cache at every step.
    let mut open = vec![0usize; w];
    let mut down = Vec::new();
    for y in 0..=h {
        for x in 1..w {
            if y < h && d[y * w + x].abs_diff(d[y * w + x - 1]) as i16 >= EDGE {
                open[x] += 1;
            } else {
                if open[x] >= long {
                    down.push([x, y - open[x], y]);
                }
                open[x] = 0;
            }
        }
    }
    (longest(across), longest(down))
}
fn runs(rows: usize, along: usize, long: usize, edge: impl Fn(usize, usize) -> bool) -> Vec<Edge> {
    let mut found = Vec::new();
    for r in 1..rows {
        let mut n = 0;
        for i in 0..=along {
            if i < along && edge(r, i) {
                n += 1;
            } else {
                if n >= long {
                    found.push([r, i - n, i]);
                }
                n = 0;
            }
        }
    }
    found
}
/// The longest first, and only one of a soft edge that is two or three pixels wide.
fn longest(mut all: Vec<Edge>) -> Vec<Edge> {
    all.sort_by_key(|e| std::cmp::Reverse(e[2] - e[1]));
    let mut kept: Vec<Edge> = Vec::new();
    for e in all {
        if kept.len() == MOST {
            break;
        }
        if !kept.iter().any(|k| k[0].abs_diff(e[0]) <= 2 && k[1] < e[2] && e[1] < k[2]) {
            kept.push(e);
        }
    }
    kept
}

/// The height of the strips in which lines of text are looked for.
const STRIP: usize = 16;

/// Lines of text as boxes. In a row of pixels, strokes with no more than a space between
/// them are one run; runs above one another are one line. Descenders that reach into the next
/// line are too short to be runs, so they do not join the two; at the end each box grows to the
/// height of its letters.
fn lines(p: &GrayImage, dense: f32) -> Vec<[usize; 4]> {
    let (w, h) = (p.width() as usize, p.height() as usize);
    let d = p.as_raw();
    let (space, least) = ((9.0 * dense) as usize, (14.0 * dense) as usize);
    let stroke = |x: usize, y: usize| (d[y * w + x] as i16 - d[y * w + x - 1] as i16).abs() >= STROKE;
    // Boxes that still grow: left, top, right, bottom, and the number of strokes in it.
    let (mut open, mut done): (Vec<[usize; 5]>, Vec<[usize; 5]>) = (vec![], vec![]);
    for y in 0..h {
        let mut row: Vec<[usize; 3]> = Vec::new();
        for x in 1..w {
            if stroke(x, y) {
                match row.last_mut() {
                    Some(r) if x - r[1] <= space => {
                        r[1] = x;
                        r[2] += 1;
                    }
                    _ => row.push([x - 1, x, 1]),
                }
            }
        }
        row.retain(|r| r[1] - r[0] >= least);
        for [l, r, n] in row {
            let mut now = [l, y, r + 1, y + 1, n];
            open.retain(|b| {
                let touches = b[3] + 1 >= y && b[0] < now[2] && now[0] < b[2];
                if touches {
                    now = [now[0].min(b[0]), now[1].min(b[1]), now[2].max(b[2]), now[3].max(b[3]), now[4] + b[4]];
                }
                !touches
            });
            open.push(now);
        }
        open.retain(|b| {
            let ends = b[3] + 1 < y;
            if ends {
                done.push(*b);
            }
            !ends
        });
    }
    done.extend(open);
    let (low, high) = ((4.0 * dense) as usize, (64.0 * dense) as usize);
    // Text has at least two strokes in each row, and less than half of its box is stroke.
    done.retain(|b| {
        let (wide, tall) = (b[2] - b[0], b[3] - b[1]);
        tall >= low && tall <= high && wide * 2 > tall * 3 && b[4] >= 2 * tall && b[4] * 2 < wide * tall
    });
    let mut all: Vec<[usize; 4]> = done
        .iter()
        .map(|b| {
            // Grow up and down as long as there is a stroke in the row.
            let (mut top, mut end) = (b[1], b[3]);
            let grow = (b[3] - b[1]) / 2 + 1;
            while top > 0 && b[1] - top < grow && (b[0].max(1)..b[2]).any(|x| stroke(x, top - 1)) {
                top -= 1;
            }
            while end < h && end - b[3] < grow && (b[0].max(1)..b[2]).any(|x| stroke(x, end)) {
                end += 1;
            }
            [b[0], top, b[2], end]
        })
        .collect();
    all.sort_by_key(|b| b[0]);
    // Large letters have wider spaces, so join boxes that lie side by side at the same height.
    let mut one: Vec<[usize; 4]> = Vec::new();
    // Which boxes lie in each strip. They come from left to right, so a box that ends too far
    // left even for the tallest one can be dropped from its strip.
    let strips = |b: &[usize; 4]| b[1] / STRIP..b[3].div_ceil(STRIP);
    let tallest = all.iter().map(|b| b[3] - b[1]).max().unwrap_or(0);
    let mut near: Vec<Vec<usize>> = vec![vec![]; h.div_ceil(STRIP)];
    for b in all {
        let tall = b[3] - b[1];
        let mut first = None;
        for strip in &mut near[strips(&b)] {
            strip.retain(|&i| b[0] <= one[i][2] + tallest * 7 / 10);
            let fits = |o: &[usize; 4]| {
                let both = o[3].min(b[3]).saturating_sub(o[1].max(b[1]));
                both * 10 >= tall.max(o[3] - o[1]) * 6 && b[0] <= o[2] + tall * 7 / 10
            };
            first = strip.iter().copied().filter(|&i| fits(&one[i])).chain(first).min();
        }
        let (at, was) = match first {
            Some(i) => {
                let o = one[i];
                one[i] = [o[0], o[1].min(b[1]), o[2].max(b[2]), o[3].max(b[3])];
                (i, strips(&o))
            }
            None => {
                one.push(b);
                (one.len() - 1, 0..0)
            }
        };
        for s in strips(&one[at]).filter(|s| !was.contains(s)) {
            near[s].push(at);
        }
    }
    // Drop boxes that lie inside another. They are still in order from left to right.
    let whole = one.clone();
    let mut next = 0;
    near.iter_mut().for_each(Vec::clear);
    one.retain(|b| {
        while let Some(o) = whole.get(next).filter(|o| o[0] <= b[0]) {
            for s in strips(o) {
                near[s].push(next);
            }
            next += 1;
        }
        let strip = &mut near[b[1] / STRIP];
        strip.retain(|&i| whole[i][2] > b[0]);
        !strip.iter().map(|&i| &whole[i]).any(|o| o != b && o[1] <= b[1] && o[2] >= b[2] && o[3] >= b[3])
    });
    one.sort_by_key(|b| (b[1], b[0]));
    one.truncate(2000);
    one.iter().map(|b| [b[0], b[1], b[2] - b[0], b[3] - b[1]]).collect()
}

/// The text in a part, read by tesseract. Letters on a screen are small for it, so
/// they are enlarged, and made dark on light, with a margin.
fn read(picture: &DynamicImage, [x, y, w, h]: [u32; 4]) -> Result<String, String> {
    if w == 0
        || h == 0
        || x.checked_add(w).is_none_or(|r| r > picture.width())
        || y.checked_add(h).is_none_or(|b| b > picture.height())
    {
        return Err("That part is not in the picture".into());
    }
    let mut grey = picture.crop_imm(x, y, w, h).into_luma8();
    let mean = grey.as_raw().iter().map(|v| *v as u64).sum::<u64>() / (w as u64 * h as u64);
    if mean < 128 {
        imageops::invert(&mut grey);
    }
    let times = (3000 / w.max(h)).clamp(1, 3);
    let grey = imageops::resize(&grey, w * times, h * times, imageops::FilterType::CatmullRom);
    let ground = *grey.as_raw().iter().max().unwrap_or(&255);
    let margin = 20;
    let mut page = GrayImage::from_pixel(grey.width() + 2 * margin, grey.height() + 2 * margin, image::Luma([ground]));
    imageops::overlay(&mut page, &grey, margin.into(), margin.into());
    let mut png = Cursor::new(vec![]);
    page.write_to(&mut png, image::ImageFormat::Png).map_err(|e| e.to_string())?;

    let gone = |e: std::io::Error| format!("The text could not be read: tesseract: {e}");
    let listed = Command::new("tesseract").arg("--list-langs").output().map_err(gone)?;
    let known = languages(&String::from_utf8_lossy(&listed.stdout));
    let mut reader = Command::new("tesseract")
        .args(["-", "-", "-l", &known, "--dpi", "300"])
        .env("OMP_THREAD_LIMIT", "2")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(gone)?;
    let sent = reader.stdin.take().map(|mut to| to.write_all(png.get_ref()));
    let out = reader.wait_with_output().map_err(gone)?;
    if !out.status.success() || !matches!(sent, Some(Ok(()))) {
        return Err("The text could not be read".into());
    }
    Ok(tidy(&String::from_utf8_lossy(&out.stdout)))
}
/// Every installed language. The first line of the list is a heading.
fn languages(said: &str) -> String {
    let all: Vec<&str> =
        said.lines().skip(1).map(str::trim).filter(|l| !l.is_empty() && *l != "osd" && *l != "equ").collect();
    if all.is_empty() { "eng".into() } else { all.join("+") }
}
/// Removes the form feed and empty lines at the end, and leaves at most one empty line in a row.
fn tidy(said: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    for l in said.lines().map(|l| l.trim_end_matches(['\u{c}', ' '])) {
        if !(l.is_empty() && out.last().is_none_or(|o| o.is_empty())) {
            out.push(l);
        }
    }
    out.join("\n").trim_end().to_string()
}
fn copy(said: &str) -> Result<(), String> {
    let failed = |e: std::io::Error| format!("The text could not be copied: wl-copy: {e}");
    let mut c = Command::new("wl-copy")
        .args(["--type", "text/plain;charset=utf-8"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(failed)?;
    let sent = c.stdin.take().map(|mut to| to.write_all(said.as_bytes()));
    if c.wait().map_err(failed)?.success() && matches!(sent, Some(Ok(()))) {
        Ok(())
    } else {
        Err("The text could not be copied".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Stands in for letters: strokes two pixels wide, one every five.
    fn text(p: &mut GrayImage, x: u32, y: u32, letters: u32, high: u32) {
        for i in 0..letters {
            if i % 6 == 5 {
                continue;
            }
            for yy in y..y + high {
                for xx in 0..2 {
                    p.put_pixel(x + i * 5 + xx, yy, image::Luma([20]));
                }
            }
        }
    }
    #[test]
    fn hidden_parts_are_read_whole() {
        assert!(parts("1,bad,2,3,4").is_err());
        let mut p = GrayImage::from_pixel(3, 3, image::Luma([0]));
        unsee(&mut p, &[[0, 1, 3, i64::MAX], [1, 0, i64::MAX, 1]]);
        assert_eq!(p.get_pixel(2, 2)[0], 128);
        crate::util::broken(&["0,0,1,1", "-1,2,3,4;5,6,7,8"], |s| {
            if let Ok(v) = parts(s) {
                unsee(&mut p, &v);
            }
            let _ = (tidy(s), languages(s));
        });
    }
    #[test]
    fn many_hidden_parts_take_no_longer_and_hide_the_same() {
        let mut n = 7u64;
        let mut any = |below: i64| {
            n = n.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (n >> 33) as i64 % below
        };
        for many in [1, 2, 30] {
            let ground = GrayImage::from_fn(90, 60, |x, y| image::Luma([(x * 7 + y * 13) as u8]));
            let hidden: Vec<[i64; 4]> =
                (0..many).map(|_| [any(110) - 15, any(80) - 15, any(40) - 3, any(30) - 3]).collect();
            // The same, the simple and slow way.
            let mut meant = ground.clone();
            for y in 0..60 {
                for x in 0..90 {
                    if hidden
                        .iter()
                        .any(|[l, t, w, h]| (*l..l + w).contains(&(x as i64)) && (*t..t + h).contains(&(y as i64)))
                    {
                        let v = if x == 0 { 128 } else { meant.get_pixel(x - 1, y)[0] };
                        meant.put_pixel(x, y, image::Luma([v]));
                    }
                }
            }
            let mut p = ground.clone();
            unsee(&mut p, &hidden);
            assert!(p == meant, "{hidden:?}");
        }
        let mut large = GrayImage::from_pixel(3840, 2160, image::Luma([9]));
        let since = std::time::Instant::now();
        unsee(&mut large, &(0..1000).map(|i| [i, i, 3000, 1500]).collect::<Vec<_>>());
        assert!(since.elapsed().as_secs() < 5, "{:?}", since.elapsed());
    }
    #[test]
    fn a_picture_full_of_words_is_soon_looked_through() {
        let mut p = GrayImage::from_pixel(3840, 2160, image::Luma([240]));
        for y in (0..2160).filter(|y| y % 5 < 3) {
            for x in (0..3840).filter(|x| [0, 1, 5, 6].contains(&(x % 16))) {
                p.put_pixel(x, y, image::Luma([20]));
            }
        }
        let since = std::time::Instant::now();
        assert_eq!(lines(&p, 0.5).len(), 2000);
        assert!(since.elapsed().as_secs() < 5, "{:?}", since.elapsed());
    }
    #[test]
    fn lines_of_text_are_found_and_nothing_else() {
        let mut p = GrayImage::from_pixel(600, 300, image::Luma([240]));
        text(&mut p, 50, 40, 60, 10);
        text(&mut p, 50, 56, 30, 10);
        // A descender from the first line down to the second does not join them.
        for y in 50..56 {
            p.put_pixel(60, y, image::Luma([20]));
        }
        text(&mut p, 450, 40, 20, 10);
        // A box is no text.
        for x in 100..400 {
            for y in 150..250 {
                p.put_pixel(x, y, image::Luma([90]));
            }
        }
        let found = lines(&p, 1.0);
        assert_eq!(found.len(), 3, "{found:?}");
        assert!(found[0][0].abs_diff(49) <= 1 && found[0][1] == 40 && found[0][2].abs_diff(293) <= 5, "{found:?}");
        assert!(found[2][1] >= 50 && found[2][1] <= 56, "{found:?}");
    }
    #[test]
    fn nothing_is_known_of_what_is_hidden() {
        // Two words of different lengths and heights, each in its own box.
        let seen = |letters, high| {
            let mut p = GrayImage::from_pixel(600, 200, image::Luma([240]));
            text(&mut p, 50, 40, 20, 10);
            text(&mut p, 150, 40, letters, high);
            for x in 0..letters * 5 {
                p.put_pixel(150 + x, 60 + high, image::Luma([90]));
            }
            let open = (lines(&p, 1.0), edges(&p, 40));
            unsee(&mut p, &parts("-20,30,40,9;148,30,160,50;300,34,20,50").unwrap());
            (open, (lines(&p, 1.0), edges(&p, 40)))
        };
        let (one, two) = (seen(12, 10), seen(25, 14));
        assert_ne!(one.0, two.0);
        assert_eq!(one.1, two.1);
        assert_eq!(one.1.0.len(), 1, "what is not hidden is still seen: {:?}", one.1);
        assert!(parts("1,2,3").is_err() && parts("").unwrap().is_empty());
    }
    #[test]
    fn edges_are_found_where_they_are() {
        let mut p = GrayImage::from_pixel(300, 200, image::Luma([30]));
        for x in 100..220 {
            for y in 60..130 {
                p.put_pixel(x, y, image::Luma([40]));
            }
        }
        let (across, down) = edges(&p, 40);
        assert_eq!(across.len(), 2);
        assert!(across.contains(&[60, 100, 220]) && across.contains(&[130, 100, 220]), "{across:?}");
        assert!(down.contains(&[100, 60, 130]) && down.contains(&[220, 60, 130]) && down.len() == 2, "{down:?}");
        // A soft edge is listed once.
        for x in 100..220 {
            p.put_pixel(x, 59, image::Luma([37]));
        }
        assert_eq!(edges(&p, 40).0.len(), 2);
    }
    #[test]
    fn what_tesseract_says_is_tidied() {
        assert_eq!(tidy("\n\nOne  \n\n\n\nTwo\n\u{c}"), "One\n\nTwo");
        assert_eq!(tidy(" \n\u{c}"), "");
        assert_eq!(languages("List of available languages (3):\neng\nosd\ndeu\n"), "eng+deu");
        assert_eq!(languages(""), "eng");
    }
    #[test]
    fn a_part_outside_is_refused() {
        let p = DynamicImage::new_luma8(10, 10);
        assert!(
            read(&p, [5, 5, 6, 2]).is_err()
                && read(&p, [u32::MAX, 0, 1, 2]).is_err()
                && read(&p, [0, 0, 0, 2]).is_err()
        );
        assert!(run(&["words", "x.png", "1,2,3"]).is_err() && run(&["see", "x.png", "none"]).is_err());
    }
}
