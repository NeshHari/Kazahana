//! Passes a file on: to the clipboard, or on a sheet to the editor.

use super::{list, percent, small};
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage, imageops};
use serde_json::{Value, json};
use std::fs;
use std::io::{Cursor, Write};
use std::path::{self, Path};
use std::process::{Command, Stdio};

/// Copies the picture itself, as PNG. A GIF, or what is no picture, is copied
/// as a file.
pub fn copy(file: &Path) -> Result<(), String> {
    let (what, ext) = list::kind_of_file(file);
    if what != list::Type::Image || ext == "gif" || !small::can(what, &ext) {
        return copy_file(file);
    }
    let png = png_of(file)?;
    clipboard("image/png", &png)
}
fn png_of(file: &Path) -> Result<Vec<u8>, String> {
    let bytes = fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    if bytes.starts_with(b"\x89PNG") {
        return Ok(bytes);
    }
    drop(bytes);
    let mut png = Cursor::new(vec![]);
    small::open(file)?.write_to(&mut png, ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(png.into_inner())
}
/// Copies the file, to paste into a file manager or a message.
pub fn copy_file(file: &Path) -> Result<(), String> {
    clipboard("text/uri-list", address(file)?.as_bytes())
}
fn address(file: &Path) -> Result<String, String> {
    let say = |e| format!("{}: {e}", file.display());
    fs::metadata(file).map_err(say)?;
    Ok(format!("file://{}\r\n", percent(&path::absolute(file).map_err(say)?)))
}
fn clipboard(kind: &str, what: &[u8]) -> Result<(), String> {
    let failed = |e: std::io::Error| format!("It could not be copied: wl-copy: {e}");
    let mut c = Command::new("wl-copy")
        .args(["--type", kind])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(failed)?;
    let sent = c.stdin.take().map(|mut to| to.write_all(what));
    if c.wait().map_err(failed)?.success() && matches!(sent, Some(Ok(()))) {
        Ok(())
    } else {
        Err("It could not be copied".into())
    }
}

const GROUND: Rgba<u8> = Rgba([0x11, 0x11, 0x1b, 0xff]);

/// Writes a PNG of exactly that size with the picture in its middle, pixel for
/// pixel, or smaller if it does not fit. Returns where the picture lies in it.
pub fn sheet(file: &Path, size: &str, out: &Path) -> Result<Value, String> {
    let side = |s: &str| s.parse::<u32>().ok().filter(|n| (1..=16384).contains(n));
    let (wide, high) = size
        .split_once('x')
        .and_then(|(w, h)| Some((side(w)?, side(h)?)))
        .ok_or("The size must look like 1920x1080")?;
    let picture = small::open(file)?;
    let picture = if picture.width() > wide || picture.height() > high {
        picture.resize(wide, high, imageops::FilterType::Lanczos3)
    } else {
        picture
    };
    let (w, h) = (picture.width(), picture.height());
    let (x, y) = ((wide - w) / 2, (high - h) / 2);
    let mut sheet = RgbaImage::from_pixel(wide, high, GROUND);
    imageops::overlay(&mut sheet, &picture.into_rgba8(), x.into(), y.into());
    let mut png = Cursor::new(vec![]);
    DynamicImage::from(sheet).into_rgb8().write_to(&mut png, ImageFormat::Png).map_err(|e| e.to_string())?;
    small::write(out, png.get_ref()).map_err(|e| format!("{}: {e}", out.display()))?;
    Ok(json!({ "x": x, "y": y, "w": w, "h": h }))
}

#[cfg(test)]
mod tests {
    use super::super::small::tests::{halves, turned};
    use super::super::tests::Temp;
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn a_sheet_for_every_size() {
        let t = Temp::new();
        let (file, out) = (t.0.join("a.png"), t.0.join("sheet.png"));
        let on = |w: u32, h: u32, size: &str| {
            halves(w, h).save(&file).unwrap();
            let v = sheet(&file, size, &out).unwrap();
            let n = |k: &str| v[k].as_u64().unwrap() as u32;
            let made = image::open(&out).unwrap().into_rgba8();
            assert_eq!(format!("{}x{}", made.width(), made.height()), size);
            // Its corner is red, and beside it is the ground.
            assert!(made.get_pixel(n("x"), n("y"))[0] > 200, "{size}");
            if n("x") > 0 {
                assert_eq!(*made.get_pixel(n("x") - 1, n("y")), GROUND);
                assert_eq!(*made.get_pixel(n("x") + n("w"), n("y")), GROUND);
            }
            (n("x"), n("y"), n("w"), n("h"))
        };
        assert_eq!(on(40, 20, "100x100"), (30, 40, 40, 20));
        assert_eq!(on(41, 21, "100x50"), (29, 14, 41, 21));
        assert_eq!(on(100, 50, "100x50"), (0, 0, 100, 50));
        assert_eq!(on(400, 100, "101x99"), (0, 37, 101, 25));
        assert_eq!(on(100, 400, "101x99"), (38, 0, 25, 99));
        assert_eq!(on(3000, 3, "100x100"), (0, 49, 100, 1));
        assert_eq!(fs::metadata(&out).unwrap().permissions().mode() & 0o777, 0o600);
        for odd in ["100", "0x5", "axb", "-1x5", "99999x1"] {
            assert!(sheet(&file, odd, &out).is_err(), "{odd}");
        }
        assert!(sheet(&t.file("no.png", b"no"), "10x10", &out).is_err());
    }
    #[test]
    fn see_through_lies_on_the_ground() {
        let t = Temp::new();
        let (file, out) = (t.0.join("a.png"), t.0.join("s.png"));
        RgbaImage::from_pixel(4, 4, Rgba([255, 255, 255, 0])).save(&file).unwrap();
        sheet(&file, "8x8", &out).unwrap();
        assert_eq!(*image::open(&out).unwrap().into_rgba8().get_pixel(4, 4), GROUND);
    }
    #[test]
    fn copies_as_png_the_right_way_up() {
        let t = Temp::new();
        let file = t.0.join("a.jpg");
        turned(&file, 60, 20);
        let png = image::load_from_memory_with_format(&png_of(&file).unwrap(), ImageFormat::Png).unwrap();
        assert_eq!((png.width(), png.height()), (20, 60));
        let file = t.0.join("a b.png");
        halves(4, 4).save(&file).unwrap();
        assert_eq!(png_of(&file).unwrap(), fs::read(&file).unwrap());
        let address = address(&file).unwrap();
        assert!(address.starts_with("file:///") && address.ends_with("/a%20b.png\r\n"));
        assert!(super::address(&t.0.join("gone")).is_err());
    }
}
