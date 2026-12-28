//! The fluid that follows the cursor while you type: shaders/fluid.glsl, in every terminal.
//!
//! Ghostty's config includes the file `water`; this writes it, and tells the open terminals.
//! The strength is in the shader's line `#define STRENGTH`, 0 to 1.
//!
//! Ghostty loads a shader again only when its path changes. So it gets a copy with the
//! chosen number, named by a hash of its content: another strength, or a changed shader,
//! has another path.
//!
//! The island keeps the choice, and turns the fluid off on battery or with less motion.
//! What is asked for here is passed on to it.

use crate::theme::signal;
use crate::util::{about, config, state, write};
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;

const STRENGTHS: [(&str, &str); 3] = [("quiet", "0.4"), ("clear", "0.7"), ("strong", "1.0")];
/// Begins the first line of the file, a comment to Ghostty: the strength, even while it is off.
const SAYS: &str = "# strength: ";

pub fn run(args: &[&str]) -> Result<(), String> {
    let (on, strength) = now(&fs::read_to_string(config().join("ghostty/water")).unwrap_or_default());
    match args {
        [] => println!("{}, {strength}", word(on)),
        ["strength"] => println!("{strength}"),
        [on @ ("on" | "off")] => asked(*on == "on", strength, on)?,
        ["strength", s] => asked(on, known(s)?, &format!("strength {s}"))?,
        // How the island calls this, so it need not be told.
        [on @ ("on" | "off"), s] => set(*on == "on", known(s)?)?,
        _ => return Err(crate::commands::misused()),
    }
    Ok(())
}
/// `watari water`, the older command, which has no strength.
pub fn water(args: &[&str]) -> Result<(), String> {
    match args {
        [] => Ok(println!("{}", word(now(&fs::read_to_string(config().join("ghostty/water")).unwrap_or_default()).0))),
        ["on" | "off"] => run(args),
        _ => Err(crate::commands::misused()),
    }
}

fn word(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}
fn known(s: &str) -> Result<&'static str, String> {
    STRENGTHS
        .into_iter()
        .map(|(k, _)| k)
        .find(|k| *k == s)
        .ok_or_else(|| format!("there is no strength called \"{s}\". Choose quiet, clear or strong"))
}
/// Whether it is on, and how strong, from the file. A file from an older Watari has no strength in it.
fn now(text: &str) -> (bool, &'static str) {
    let strength =
        text.lines().find_map(|l| l.strip_prefix(SAYS)).and_then(|s| known(s.trim()).ok()).unwrap_or("clear");
    (text.lines().any(|l| l.starts_with("custom-shader")), strength)
}
/// For the user: changes it at once and tells the island, which remembers it. Without a desktop
/// there is no island to tell.
fn asked(on: bool, strength: &'static str, words: &str) -> Result<(), String> {
    set(on, strength)?;
    let _ = crate::bridge::ui(&format!("typing {words}"));
    Ok(())
}
fn set(on: bool, strength: &'static str) -> Result<(), String> {
    let dir = config().join("ghostty");
    if dir.is_dir() && put(&dir, &state().join("xw/typing"), on, strength)? {
        signal("ghostty", libc::SIGUSR2);
    }
    Ok(())
}
/// Writes both files. Returns whether Ghostty has something new to read.
fn put(ghostty: &Path, copies: &Path, on: bool, strength: &str) -> Result<bool, String> {
    let said = |p: &Path, e: std::io::Error| about(p, &e);
    let mut text = format!("{SAYS}{strength}\n");
    let mut used = None;
    if on {
        let from = ghostty.join("shaders/fluid.glsl");
        let shader = with(&fs::read_to_string(&from).map_err(|e| said(&from, e))?, strength)
            .ok_or_else(|| format!("{}: no line \"#define STRENGTH\"", from.display()))?;
        let mut sum = DefaultHasher::new();
        shader.hash(&mut sum);
        let copy = copies.join(format!("{strength}-{:016x}.glsl", sum.finish()));
        if !copy.exists() {
            write(&copy, &shader).map_err(|e| e.to_string())?;
        }
        text += &format!("custom-shader = {}\n", copy.display());
        used = Some(copy);
    }
    let file = ghostty.join("water");
    let old = fs::read_to_string(&file).unwrap_or_default();
    if old == text {
        return Ok(false);
    }
    write(&file, &text).map_err(|e| e.to_string())?;
    // Delete old copies of the shader, but keep the newest five: a terminal may still be reading one.
    if let Some(used) = used {
        let mut old: Vec<_> =
            fs::read_dir(copies).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| *p != used).collect();
        old.sort_by_key(|p| fs::metadata(p).and_then(|m| m.modified()).ok());
        for p in old.iter().rev().skip(5) {
            let _ = fs::remove_file(p);
        }
    }
    // If only the strength changes while it is off, the terminals need not read it.
    let shader = |t: &str| t.lines().find(|l| l.starts_with("custom-shader")).map(String::from);
    Ok(shader(&old) != shader(&text))
}
/// The shader with this strength in its `#define STRENGTH` line.
fn with(shader: &str, strength: &str) -> Option<String> {
    let (_, number) = STRENGTHS.into_iter().find(|(k, _)| *k == strength)?;
    let line = shader.lines().find(|l| l.starts_with("#define STRENGTH "))?;
    Some(shader.replacen(line, &format!("#define STRENGTH {number}"), 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHADER: &str = "// x\n#define STRENGTH 0.7  // how much\nvoid main() {}\n";

    #[test]
    fn each_word_has_its_number() {
        assert_eq!(with(SHADER, "quiet").unwrap(), "// x\n#define STRENGTH 0.4\nvoid main() {}\n");
        assert!(with("void main() {}", "clear").is_none() && with(SHADER, "loud").is_none());
    }
    #[test]
    fn what_was_written_is_understood_and_so_is_what_an_older_watari_wrote() {
        assert_eq!(now(""), (false, "clear"));
        assert_eq!(now("custom-shader = shaders/drop.glsl\n"), (true, "clear"));
        assert_eq!(now("# strength: strong\n"), (false, "strong"));
        assert_eq!(now("# strength: quiet\ncustom-shader = /x/quiet-1.glsl\n"), (true, "quiet"));
        assert!(known("loud").unwrap_err().contains("quiet, clear or strong"));
    }
    #[test]
    fn another_strength_and_another_shader_are_another_path() {
        let dir = std::env::temp_dir().join(format!("watari-typing-{}", std::process::id()));
        let (ghostty, copies) = (dir.join("ghostty"), dir.join("copies"));
        write(&ghostty.join("shaders/fluid.glsl"), SHADER).unwrap();
        let path = || {
            fs::read_to_string(ghostty.join("water"))
                .unwrap()
                .lines()
                .find_map(|l| l.strip_prefix("custom-shader = ").map(String::from))
        };
        assert!(
            !put(&ghostty, &copies, false, "clear").unwrap() && !put(&ghostty, &copies, false, "quiet").unwrap(),
            "off as before"
        );
        assert_eq!(now(&fs::read_to_string(ghostty.join("water")).unwrap()), (false, "quiet"));
        assert!(put(&ghostty, &copies, true, "clear").unwrap());
        assert!(!put(&ghostty, &copies, true, "clear").unwrap(), "nothing new, and nobody is told");
        let clear = path().unwrap();
        assert!(put(&ghostty, &copies, true, "strong").unwrap());
        assert!(path().unwrap() != clear && fs::read_to_string(path().unwrap()).unwrap().contains("STRENGTH 1.0"));
        assert!(put(&ghostty, &copies, false, "strong").unwrap() && path().is_none());
        for i in 0..12 {
            write(&ghostty.join("shaders/fluid.glsl"), &format!("{SHADER}// {i}\n")).unwrap();
            assert!(put(&ghostty, &copies, true, "clear").unwrap() && path().unwrap() != clear);
        }
        assert!(Path::new(&path().unwrap()).exists() && fs::read_dir(&copies).unwrap().count() <= 6);
        // A shader without that line is an error, and the old copy stays.
        let before = path();
        write(&ghostty.join("shaders/fluid.glsl"), "void main() {}").unwrap();
        assert!(put(&ghostty, &copies, true, "quiet").unwrap_err().contains("STRENGTH") && path() == before);
        fs::remove_dir_all(dir).unwrap();
    }
}
