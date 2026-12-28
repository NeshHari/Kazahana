//! The table of commands. `watari help` is made from it, and so are the answers to
//! mistyped commands.
//!
//! A new command is one file and one line. The file, `src/moon.rs`:
//!
//! ```ignore
//! //! What the moon looks like tonight.
//! pub fn run(args: &[&str]) -> Result<(), String> {
//!     match args {
//!         [] => println!("full"),
//!         _ => return Err(crate::commands::misused()),
//!     }
//!     Ok(())
//! }
//! ```
//!
//! and its line in the table in main.rs, where `mod` includes the file:
//!
//! ```ignore
//! mod moon: "moon", "", "what the moon looks like tonight" => moon::run;
//! ```
//!
//! That is: the name, its arguments, what it is for, and the function. The list shows
//! only the first line of what it is for; `watari help moon` shows all of it.
//! An error is a sentence for the user, without "error" in front.

use crate::util::{lay, wide};

pub type Run = fn(&[&str]) -> Result<(), String>;

pub struct Command {
    pub group: &'static str,
    pub name: &'static str,
    /// What follows the name: CAPITALS stand for something, [these] can be left out.
    pub args: &'static str,
    pub about: &'static str,
    pub run: Run,
}

/// The error for arguments a command does not know. It is shown as the command's usage.
pub fn misused() -> String {
    String::new()
}

/// Brings in the files and makes the table.
macro_rules! commands {
    ($($group:literal { $($(mod $file:ident:)? $name:literal, $args:literal, $about:literal => $run:expr;)+ })+) => {
        $($($(mod $file;)?)+)+
        pub const COMMANDS: &[$crate::commands::Command] = &[$($($crate::commands::Command { group: $group, name: $name, args: $args, about: $about, run: $run }),+),+];
    };
}
pub(crate) use commands;

fn find<'a>(all: &'a [Command], name: &str) -> Option<&'a Command> {
    all.iter().find(|c| c.name == name)
}

pub fn run(all: &[Command], words: &[&str]) -> Result<(), String> {
    match words {
        [] => {
            print!("{}", help(all, wide(1), true));
            Ok(())
        }
        ["help" | "--help" | "-h"] => {
            print!("{}", help(all, wide(1), false));
            Ok(())
        }
        ["help" | "--help" | "-h", name, ..] | [name, "--help" | "-h"] => match find(all, name) {
            Some(c) => {
                println!("{}\n\n{}", usage(c), whole(c.about, wide(1)));
                Ok(())
            }
            None => Err(unknown(all, name)),
        },
        [name, args @ ..] => match find(all, name) {
            Some(c) => (c.run)(args).map_err(|e| if e.is_empty() { format!("usage: {}", usage(c)) } else { e }),
            None => Err(unknown(all, name)),
        },
    }
}

fn usage(c: &Command) -> String {
    format!("watari {} {}", c.name, c.args).trim_end().to_string()
}
fn unknown(all: &[Command], name: &str) -> String {
    let near = all.iter().map(|c| (apart(c.name, name), c.name)).min().filter(|(d, _)| *d <= 2);
    match near {
        Some((_, near)) => format!("there is no \"{name}\". Did you mean \"watari {near}\"?"),
        None => format!("there is no \"{name}\". \"watari help\" lists the commands"),
    }
}
/// The edit distance between two words.
fn apart(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut corner = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let next = (corner + usize::from(x != *y)).min(row[j] + 1).min(row[j + 1] + 1);
            corner = row[j + 1];
            row[j + 1] = next;
        }
    }
    row[b.len()]
}

/// All that is said about a command: the first line, and the rest as one paragraph where it is laid out for a terminal.
fn whole(about: &str, wide: Option<usize>) -> String {
    match (wide, about.split_once('\n')) {
        (Some(_), Some((first, rest))) => {
            format!("{}\n{}", lay(first, wide, 0), lay(&rest.replace('\n', " "), wide, 0))
        }
        _ => lay(about, wide, 0),
    }
}

/// The groups that nobody types. `watari` alone leaves them out, `watari help` has them all.
const INSIDE: [&str; 2] = ["What the island asks for", "Called by the desktops themselves"];

fn help(all: &[Command], screen: Option<usize>, short: bool) -> String {
    let wide = 30;
    let mut text = String::from("watari: move between Wayland desktops, and what goes with it\n");
    let mut group = "";
    for c in all.iter().filter(|c| !short || !INSIDE.contains(&c.group)) {
        if c.group != group {
            group = c.group;
            text += &format!("\n{group}\n");
        }
        let left = usage(c);
        let about = lay(c.about.lines().next().unwrap_or(""), screen.map(|s| s.saturating_sub(wide + 2).max(20)), 0)
            .replace('\n', &format!("\n  {:wide$}", ""));
        if left.len() < wide {
            text += &format!("  {left:wide$}{about}\n")
        } else {
            text += &format!("  {left}\n  {:wide$}{about}\n", "")
        }
    }
    text += "\n\"watari help COMMAND\" says more about one. DESKTOP is xmonad, niri or hyprland.\n";
    if short {
        text += "\"watari help\" also lists what the island calls, such as clipboard and record.\n";
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::COMMANDS;

    #[test]
    fn every_command_is_there_once_and_says_what_it_is_for() {
        for (i, c) in COMMANDS.iter().enumerate() {
            assert!(!c.name.is_empty() && !c.name.contains(' '), "{}", c.name);
            assert!(COMMANDS[..i].iter().all(|o| o.name != c.name), "{} is there twice", c.name);
            assert!(!c.about.trim().is_empty(), "{} does not say what it is for", c.name);
            assert!(c.about.lines().all(|l| l.len() <= 100), "{} has a long line", c.name);
            assert!(!c.about.lines().next().unwrap().ends_with('.'), "{}: the first line is no sentence", c.name);
        }
    }
    #[test]
    fn groups_are_not_torn() {
        let mut seen: Vec<&str> = vec![];
        for c in COMMANDS {
            if seen.last() != Some(&c.group) {
                assert!(!seen.contains(&c.group), "{} is in two places", c.group);
                seen.push(c.group);
            }
        }
    }
    #[test]
    fn help_names_every_command() {
        let text = help(COMMANDS, None, false);
        for c in COMMANDS {
            assert!(text.contains(&format!("  watari {}", c.name)), "{}", c.name);
        }
        let short = help(COMMANDS, None, true);
        assert!(short.contains("  watari theme") && !short.contains("  watari bridge"));
        assert!(INSIDE.iter().all(|g| COMMANDS.iter().any(|c| c.group == *g)), "a group has another name now");
    }
    #[test]
    fn help_fits_a_terminal() {
        for line in help(COMMANDS, Some(80), false).lines().filter(|l| !l.starts_with("  watari ")) {
            assert!(line.chars().count() <= 80, "{line}");
        }
        for c in COMMANDS {
            assert!(whole(c.about, Some(80)).lines().all(|l| l.chars().count() <= 80), "{}", c.name);
        }
    }
    #[test]
    fn mistakes_are_answered_with_what_was_meant() {
        fn picky(_: &[&str]) -> Result<(), String> {
            Err(misused())
        }
        let all = [Command { group: "g", name: "theme", args: "[NAME]", about: "x", run: picky }];
        assert_eq!(run(&all, &["theme", "x", "y"]).unwrap_err(), "usage: watari theme [NAME]");
        assert_eq!(run(&all, &["teme"]).unwrap_err(), "there is no \"teme\". Did you mean \"watari theme\"?");
        assert!(run(&all, &["pineapple"]).unwrap_err().contains("watari help"));
        assert!(run(&all, &["help", "theme"]).is_ok() && run(&all, &["theme", "--help"]).is_ok());
    }
    #[test]
    fn letters_apart() {
        assert_eq!((apart("list", "list"), apart("list", "lst"), apart("to", "ot"), apart("", "abc")), (0, 1, 2, 3));
    }
}
