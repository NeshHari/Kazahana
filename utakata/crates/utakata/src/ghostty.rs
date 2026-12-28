//! The font and its size from Ghostty's settings.
use crate::util::{configs, spread};
use std::fs;
use std::path::PathBuf;

pub fn folder() -> PathBuf {
    configs().join("ghostty")
}

#[derive(Default, Debug, PartialEq)]
pub struct Font {
    pub family: Option<String>,
    /** In points. */
    pub size: Option<f32>,
}

/// A later line wins, and an included file is read after the file that includes it.
fn read(files: &mut Vec<PathBuf>, font: &mut Font, text: &str, from: &std::path::Path) {
    for l in text.lines() {
        let Some((name, v)) = l.split_once('=').filter(|_| !l.trim_start().starts_with('#')) else { continue };
        let v = v.trim().trim_matches('"');
        match name.trim() {
            // The first family is the font; later ones are fallbacks.
            "font-family" => {
                if v.is_empty() {
                    font.family = None
                } else if font.family.is_none() {
                    font.family = Some(v.into())
                }
            }
            "font-size" => font.size = v.parse().ok().filter(|n: &f32| (4. ..=100.).contains(n)).or(font.size),
            "config-file" if !v.is_empty() => {
                let p = spread(v.trim_start_matches('?').trim_matches('"'));
                files.push(if p.is_absolute() { p } else { from.join(p) });
            }
            _ => {}
        }
    }
}

pub fn font() -> Font {
    let mut font = Font::default();
    let mut files = vec![folder().join("config"), folder().join("config.ghostty")];
    let mut at = 0;
    // A limit, because a file may include itself.
    while at < files.len() && at < 16 {
        let f = files[at].clone();
        if let Ok(t) = fs::read_to_string(&f) {
            read(&mut files, &mut font, &t, f.parent().unwrap_or(&f));
        }
        at += 1;
    }
    font
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_it_says() {
        let (mut files, mut f) = (vec![], Font::default());
        read(
            &mut files,
            &mut f,
            "# font-family = No\nfont-family = \"Iosevka\"\nfont-family = Other\nfont-size=12.5\nconfig-file = ?more\nfont-size = big",
            std::path::Path::new("/c"),
        );
        assert_eq!(f, Font { family: Some("Iosevka".into()), size: Some(12.5) });
        assert_eq!(files, [PathBuf::from("/c/more")]);
    }
}
