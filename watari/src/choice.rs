//! What starts each desktop, and which one is started. niri and Hyprland are each one program;
//! xmonad runs on Minato, which shows the windows. If the chosen one is missing, that is an
//! error: no other is started in its place.

use crate::util::*;
use crate::wm::*;
use std::path::Path;

impl Wm {
    /// The command that starts it, word by word.
    pub fn command(self) -> Vec<String> {
        self.command_from(self.said(), false, &config())
    }
    /// The same in a window of another desktop. niri and Hyprland notice that by themselves,
    /// Minato has to be told.
    pub fn in_a_window(self) -> Vec<String> {
        self.command_from(self.said(), true, &config())
    }
    /// WATARI_XMONAD, WATARI_NIRI and WATARI_HYPRLAND name another program, with its options.
    fn said(self) -> Option<String> {
        var(&format!("WATARI_{}", self.name().to_uppercase()))
    }
    fn command_from(self, said: Option<String>, window: bool, config: &Path) -> Vec<String> {
        let mut words: Vec<String> = said.unwrap_or_default().split_whitespace().map(String::from).collect();
        if words.is_empty() {
            let usual = match self {
                Xmonad => "minato",
                Niri => "niri",
                // Not start-hyprland, which restarts it in a safe mode: restarting is Watari's job.
                Hyprland => "Hyprland",
            };
            words.push(usual.into());
        }
        if self == Xmonad {
            let has = |option: &str| words.iter().any(|w| w == option);
            let (window, first) = (window && !has("--window"), !has("-c"));
            if window {
                words.push("--window".into());
            }
            // What Minato runs first, through a shell.
            if first {
                words.extend(["-c".into(), for_shell(&config.join("river/init").display().to_string())]);
            }
        }
        words
    }
    pub fn installed(self) -> bool {
        found(&self.command()[0])
    }
    /// The error says what is missing and how to install it.
    pub fn there(self) -> Result<(), String> {
        if self.installed() { Ok(()) } else { Err(self.missing(&self.command()[0])) }
    }
    fn missing(self, program: &str) -> String {
        let (what, step) = match self {
            Xmonad => (format!("xmonad needs {program}, which"), "minato"),
            _ => (self.name().to_string(), "packages"),
        };
        format!("{what} is not installed. {}", setup(step))
    }
}

/// The one to start: the one asked for, else the last one, else the first that is installed.
/// The first two are never replaced by another.
pub fn first(asked: Option<Wm>, last: Option<Wm>, there: &dyn Fn(Wm) -> Result<(), String>) -> Result<Wm, String> {
    if let Some(wm) = asked.or(last) {
        return there(wm).map(|()| wm);
    }
    ALL.into_iter().find(|wm| there(*wm).is_ok()).ok_or_else(|| "none of xmonad, niri and Hyprland is installed".into())
}
/// Another desktop after one that keeps crashing, and the notice about it.
pub fn instead(crashed: Wm, installed: &dyn Fn(Wm) -> bool) -> Option<(Wm, String)> {
    let other = ALL.into_iter().find(|wm| *wm != crashed && installed(*wm))?;
    Some((other, format!("{} crashed four times in a row, so {} was started instead", crashed.name(), other.name())))
}

/// `watari list`, which the login screen reads as well: a mark and the name.
pub fn list(here: Option<Wm>, installed: &dyn Fn(Wm) -> bool) -> Vec<String> {
    let line = |wm: Wm| {
        format!(
            "{} {}{}",
            if Some(wm) == here { "●" } else { "○" },
            wm.name(),
            if installed(wm) { "" } else { "  (not installed)" }
        )
    };
    ALL.into_iter().map(line).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_starts_each() {
        let of = |wm: Wm, said: &str, window| {
            wm.command_from(Some(said.into()), window, Path::new("/home/me/.config")).join(" ")
        };
        assert_eq!(of(Xmonad, "  ", false), "minato -c /home/me/.config/river/init", "nothing said");
        assert_eq!(of(Niri, "", false), "niri");
        assert_eq!(of(Hyprland, "", false), "Hyprland");
        assert_eq!(of(Xmonad, "env A=b /my/minato", false), "env A=b /my/minato -c /home/me/.config/river/init");
        assert_eq!(of(Xmonad, "minato -c other", false), "minato -c other", "what was said stays");
        assert_eq!(of(Niri, "niri --x", false), "niri --x");
        assert_eq!(Xmonad.command_from(None, false, Path::new("/home/it's me"))[2], r"'/home/it'\''s me/river/init'");
    }
    #[test]
    fn in_a_window_minato_is_told_so() {
        let of = |wm: Wm, said: &str, window| {
            wm.command_from(Some(said.into()), window, Path::new("/home/me/.config")).join(" ")
        };
        let usual = "minato --window -c /home/me/.config/river/init";
        assert_eq!(of(Xmonad, "", true), usual);
        assert_eq!(of(Xmonad, "minato --window", true), usual, "not twice");
        assert_eq!(of(Xmonad, "minato --window", false), usual, "as a check starts a whole session in a window");
        assert_eq!(of(Niri, "", true), "niri");
        assert_eq!(of(Hyprland, "", true), "Hyprland");
    }
    #[test]
    fn the_login_screen_shows_what_is_there() {
        assert_eq!(list(Some(Niri), &|_| true), ["○ xmonad", "● niri", "○ hyprland"]);
        assert_eq!(list(None, &|wm| wm != Xmonad), ["○ xmonad  (not installed)", "○ niri", "○ hyprland"]);
    }
    #[test]
    fn none_stands_in_for_another() {
        let pick = |asked, last, gone: &[Wm]| {
            first(asked, last, &|wm| if gone.contains(&wm) { Err(wm.missing("minato")) } else { Ok(()) })
        };
        assert_eq!(pick(None, None, &[]), Ok(Xmonad));
        assert_eq!(pick(Some(Niri), Some(Xmonad), &[]), Ok(Niri));
        assert_eq!(pick(None, Some(Hyprland), &[]), Ok(Hyprland));
        assert_eq!(pick(None, None, &[Xmonad]), Ok(Niri));
        let gone = &format!("xmonad needs minato, which is not installed. {}", setup("minato"));
        assert_eq!(pick(Some(Xmonad), None, &[Xmonad]).unwrap_err(), *gone);
        assert_eq!(pick(None, Some(Xmonad), &[Xmonad]).unwrap_err(), *gone);
        assert_eq!(pick(None, None, &ALL).unwrap_err(), "none of xmonad, niri and Hyprland is installed");
    }
    #[test]
    fn after_many_crashes_another_desktop_and_a_notice() {
        assert_eq!(
            instead(Xmonad, &|_| true),
            Some((Niri, "xmonad crashed four times in a row, so niri was started instead".into()))
        );
        assert_eq!(instead(Xmonad, &|wm| wm != Niri).map(|o| o.0), Some(Hyprland));
        assert_eq!(instead(Niri, &|_| true).map(|o| o.0), Some(Xmonad));
        assert_eq!(instead(Xmonad, &|wm| wm == Xmonad), None);
    }
}
