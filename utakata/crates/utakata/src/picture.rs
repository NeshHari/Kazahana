//! The words in a picture, read by tesseract. Only English is set up.
use crate::util::*;
use std::process::{Command, Stdio};

/// PNG, JPEG, WebP or TIFF.
pub fn words(picture: &[u8]) -> Result<String, String> {
    if picture.is_empty() {
        return Err("The picture is empty".into());
    }
    let said = ask("tesseract", &["stdin", "stdout", "-l", "eng", "--psm", "3"], picture)?;
    let text = tidy(&String::from_utf8_lossy(&said));
    if text.is_empty() { Err("No words were found in the picture".into()) } else { Ok(text) }
}

/// Leaves one empty line between paragraphs, none at the ends, and no page breaks.
fn tidy(text: &str) -> String {
    let mut all: Vec<&str> = vec![];
    for l in text.split(['\n', '\x0c']).map(str::trim_end) {
        if !l.trim().is_empty() || all.last().is_some_and(|l| !l.is_empty()) {
            all.push(if l.trim().is_empty() { "" } else { l });
        }
    }
    all.join("\n").trim().into()
}

/// A part of the screen, chosen with the pointer. `None` when that was cancelled.
pub fn screen() -> Result<Option<Vec<u8>>, String> {
    let part =
        Command::new("slurp").stdin(Stdio::null()).stderr(Stdio::null()).output().map_err(|e| missing("slurp", &e))?;
    if !part.status.success() {
        return Ok(None);
    }
    let part = String::from_utf8_lossy(&part.stdout).trim().to_string();
    ask("grim", &["-g", &part, "-"], b"").map(Some)
}

pub fn clipboard() -> Result<Vec<u8>, String> {
    let kinds = ask("wl-paste", &["--list-types"], b"").map_err(|_| "The clipboard is empty".to_string())?;
    let kinds = String::from_utf8_lossy(&kinds).to_string();
    let kind = ["image/png", "image/jpeg", "image/webp", "image/tiff"]
        .into_iter()
        .find(|k| kinds.lines().any(|l| l.trim() == *k))
        .ok_or("The clipboard holds no picture")?;
    ask("wl-paste", &["--type", kind], b"")
}

#[cfg(test)]
mod tests {
    #[test]
    fn tidied() {
        assert_eq!(super::tidy("\n\n One \n\n \n\nTwo\nThree\n\x0c"), "One\n\nTwo\nThree");
        assert_eq!(super::tidy(" \n\x0c"), "");
    }
}
