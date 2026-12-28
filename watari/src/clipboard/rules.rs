//! The programs whose copies are never kept: ~/.config/watari/never-kept, one program per
//! line, by the name of its window or of its .desktop file. The password managers in
//! known.rs are left out without being listed there; "keep NAME" takes one back in.
//! The file is read for every copy, so a change works at once.

use super::known::{self, Known};
use crate::util::{config, home, var, words, write};
use std::collections::HashSet;
use std::path::PathBuf;
use std::{fs, io};

const HEAD: &str = "# What is copied in these programs is never kept. One on each line, by the name\n# of its .desktop file or of its window. Password managers are left out anyway;\n# \"keep NAME\" keeps what is copied in one of them.\n";

pub fn file() -> PathBuf {
    config().join("watari/never-kept")
}

#[derive(Default)]
pub struct Rules {
    text: String,
    pub own: Vec<String>,
    keep: Vec<String>,
    own_names: Vec<HashSet<String>>,
    keep_names: Vec<HashSet<String>>,
}
#[derive(Debug, PartialEq)]
pub enum Why {
    Own,
    Manager,
}

/// Every name of a program, in lower case: that of its .desktop file, and the StartupWMClass
/// in there or the command it starts. Its window has one of these.
pub fn names(app: &str) -> HashSet<String> {
    let mut all = HashSet::from([app.to_lowercase()]);
    if app.contains('/') {
        return all;
    }
    let shared = var("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let mine = var("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".local/share"));
    let flat = [mine.join("flatpak/exports/share"), "/var/lib/flatpak/exports/share".into()];
    let text = [mine]
        .into_iter()
        .chain(shared.split(':').map(PathBuf::from))
        .chain(flat)
        .find_map(|d| fs::read_to_string(d.join(format!("applications/{app}.desktop"))).ok());
    if let Some(name) = text.as_deref().and_then(window) {
        all.insert(name);
    }
    all
}
fn window(desktop: &str) -> Option<String> {
    let value = |key: &str| {
        desktop
            .lines()
            .skip_while(|l| l.trim() != "[Desktop Entry]")
            .skip(1)
            .take_while(|l| !l.starts_with('['))
            .find_map(|l| Some(l.split_once('=').filter(|(k, _)| k.trim() == key)?.1.trim().to_string()))
            .filter(|v| !v.is_empty())
    };
    if let Some(name) = value("StartupWMClass") {
        return Some(name.to_lowercase());
    }
    let program = value("Exec")?.split_whitespace().next()?.trim_matches('"').rsplit('/').next()?.to_lowercase();
    // These start other programs, so their name says nothing.
    (!["flatpak", "env", "sh", "bash", "python", "python3", "java", "electron", "snap", "gtk-launch"]
        .contains(&program.as_str()))
    .then_some(program)
}

impl Rules {
    /// A list that exists but cannot be read is an error, not an empty list.
    pub fn read() -> Result<Rules, String> {
        match fs::read_to_string(file()) {
            Ok(text) => Ok(Rules::parse(&text)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Rules::default()),
            Err(e) => Err(format!("{}: {e}", file().display())),
        }
    }
    /// Creates the file with only its explanation, so that people find it and the island can watch it.
    pub fn begin() {
        if fs::symlink_metadata(file()).is_err() {
            let _ = write(&file(), HEAD);
        }
    }
    fn parse(text: &str) -> Rules {
        let mut r = Rules { text: text.into(), ..Rules::default() };
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
            match line.split_once(char::is_whitespace) {
                Some(("keep", app)) => r.keep.push(app.trim().into()),
                _ => r.own.push(line.into()),
            }
        }
        r.own_names = r.own.iter().map(|l| names(l)).collect();
        r.keep_names = r.keep.iter().map(|l| names(l)).collect();
        r
    }
    pub fn never(&self, app: &str) -> Option<Why> {
        self.never_by(&names(app))
    }
    pub fn never_by(&self, names: &HashSet<String>) -> Option<Why> {
        let among = |all: &[HashSet<String>]| all.iter().any(|n| !n.is_disjoint(names));
        if among(&self.own_names) {
            return Some(Why::Own);
        }
        known::of(names).filter(|k| !self.let_in(k) && !among(&self.keep_names)).map(|_| Why::Manager)
    }
    /// Whether a "keep" line takes this password manager back in.
    pub fn let_in(&self, k: &Known) -> bool {
        self.keep_names.iter().any(|n| known::of(n).is_some_and(|o| o.name == k.name))
    }

    /// The text without the lines that are about this program.
    fn without(&self, names: &HashSet<String>) -> String {
        let about = |line: &str| {
            let r = Rules::parse(line);
            r.own_names.iter().chain(&r.keep_names).any(|n| {
                !n.is_disjoint(names)
                    || known::of(n).is_some_and(|k| known::of(names).is_some_and(|o| o.name == k.name))
            })
        };
        let text = if self.text.is_empty() { HEAD } else { &self.text };
        text.lines().filter(|l| !about(l)).map(|l| format!("{l}\n")).collect()
    }
    fn save(&mut self, text: String) -> Result<(), String> {
        // It may be a symlink into somebody's dotfiles.
        let path = fs::canonicalize(file()).unwrap_or_else(|_| file());
        words(write(&path, &text))?;
        *self = Rules::parse(&text);
        Ok(())
    }
    pub fn add(&mut self, app: &str) -> Result<(), String> {
        let app = named(app)?;
        let names = names(app);
        let mut text = self.without(&names);
        if known::of(&names).is_none() {
            text += &format!("{app}\n");
        }
        self.save(text)
    }
    pub fn take_away(&mut self, app: &str) -> Result<(), String> {
        let app = named(app)?;
        let names = names(app);
        let mut text = self.without(&names);
        if known::of(&names).is_some() {
            text += &format!("keep {app}\n");
        }
        self.save(text)
    }
}
fn named(app: &str) -> Result<&str, String> {
    let app = app.trim();
    if app.is_empty() || app.starts_with('#') || app.starts_with("keep ") || app.chars().any(char::is_control) {
        return Err("that is not the name of a program. \"watari clipboard\" shows which ones are left out".into());
    }
    Ok(app)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damaged_fields() {
        crate::util::broken(&["keep app.desktop\n# text"], |s| {
            let _ = (Rules::parse(s), window(s));
        });
    }
    #[test]
    fn programs_by_any_of_their_names() {
        let r = Rules::parse("# mine\n\n  org.example.Chat \nMy Bank App\nkeep com.bitwarden.desktop\n");
        assert_eq!(r.own, ["org.example.Chat", "My Bank App"]);
        assert_eq!(r.never("org.example.chat"), Some(Why::Own), "large and small letters are the same");
        assert_eq!(r.never("my bank app"), Some(Why::Own));
        assert_eq!(r.never("org.example.Chatter"), None);
        assert_eq!(r.never("org.keepassxc.KeePassXC"), Some(Why::Manager));
        assert_eq!(r.never("Bitwarden"), None, "every name of one that is taken back in");
        assert_eq!(r.never(""), None);
    }
    #[test]
    fn what_a_desktop_file_calls_its_window() {
        assert_eq!(
            window("[Desktop Entry]\nExec=/opt/x/chat-desktop %U\nStartupWMClass=Chat\n").as_deref(),
            Some("chat")
        );
        assert_eq!(
            window("[Desktop Entry]\nExec=\"/opt/x/chat-desktop\" %U\n[Desktop Action new]\nStartupWMClass=No\n")
                .as_deref(),
            Some("chat-desktop")
        );
        assert_eq!(window("[Desktop Entry]\nExec=/usr/bin/flatpak run org.x\n"), None);
        assert_eq!(window(""), None);
    }
    #[test]
    fn a_line_comes_and_goes_and_the_rest_stays() {
        let r = Rules::parse("# mine\na.b\nkeep Bitwarden\nc.d\n");
        assert_eq!(r.without(&names("A.B")), "# mine\nkeep Bitwarden\nc.d\n");
        assert_eq!(r.without(&names("com.bitwarden.desktop")), "# mine\na.b\nc.d\n", "by another name of it");
        assert!(named("two\nlines").is_err() && named(" ").is_err() && named("# x").is_err());
    }
}
