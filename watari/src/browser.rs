//! The browser: whichever one the system opens links with. Super+B starts it, M-C-g b
//! goes to its window, and M-s asks it. Nothing here knows any browser by name.

use crate::util::{answer, mute, patience, setup};
use std::process::Command;

const NONE: &str = "No browser is installed yet. Any will do, for example: sudo pacman -S firefox";

/// "firefox" from "firefox.desktop\n". Its windows have that name as their app id, too.
fn name(said: &str) -> Option<String> {
    let name = said.lines().next()?.trim();
    let name = name.strip_suffix(".desktop").unwrap_or(name);
    (!name.is_empty()).then(|| name.to_string())
}

pub fn chosen() -> Option<String> {
    let said =
        answer(Command::new("xdg-mime").args(["query", "default", "x-scheme-handler/https"]), b"", patience(5000))
            .ok()?;
    name(&String::from_utf8_lossy(&said))
}

pub fn run(args: &[&str]) -> Result<(), String> {
    match args {
        ["name"] => println!("{}", chosen().ok_or(NONE)?),
        [] | [_] => {
            let it = chosen().ok_or(NONE)?;
            let mut c = Command::new("gtk-launch");
            match mute(c.arg(format!("{it}.desktop")).args(args)).status() {
                Ok(s) if s.success() => {}
                Ok(_) => {
                    return Err(format!(
                        "{it} is the browser, but it did not start. In a terminal it says why: gtk-launch {it}.desktop"
                    ));
                }
                Err(_) => {
                    return Err(format!("gtk-launch, which starts {it}, is not installed. {}", setup("packages")));
                }
            }
        }
        _ => return Err(crate::commands::misused()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::name;

    #[test]
    fn damaged_fields() {
        crate::util::broken(&["browser.desktop\nnext"], |s| {
            if let Some(v) = name(s) {
                assert!(!v.is_empty() && !v.contains('\n'));
            }
        });
    }
    #[test]
    fn a_browser_by_the_name_of_its_windows() {
        assert_eq!(name("firefox.desktop\n").as_deref(), Some("firefox"));
        assert_eq!(name("org.gnome.Epiphany.desktop\nx.desktop\n").as_deref(), Some("org.gnome.Epiphany"));
        assert_eq!(name("\n"), None);
        assert_eq!(name(""), None);
    }
}
