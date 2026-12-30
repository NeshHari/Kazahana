//! `watari without` and `watari with`: what somebody does not want, and how it comes back.
//!
//! parts.toml, at the top of the repository, lists what one can do without. ~/.config/watari/without
//! names what this user leaves out, one name on each line; without that file everything is there. Whoever
//! asks reads it anew, and the island and `watari parts` watch it, so an editor does as well as the command.
//! It takes nothing off the disk: `./setup.sh without NAME` does that.

use crate::commands::misused;
use crate::util::*;
use crate::wm::{ALL, Wm};
use serde_json::json;
use std::ffi::CString;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::{fs, io, thread};

const HEAD: &str = "# What you do not want, one name on each line. \"watari without\" lists the names.\n";

#[derive(Default, Debug)]
pub struct Part {
    pub name: &'static str,
    title: &'static str,
    about: &'static str,
    kind: &'static str,
    why: &'static str,
    keeps: &'static str,
    packages: Vec<&'static str>,
    steps: Vec<&'static str>,
    must: bool,
    later: bool,
}
impl PartialEq for Part {
    fn eq(&self, other: &Part) -> bool {
        self.name == other.name
    }
}

fn parts() -> &'static [Part] {
    static ALL: OnceLock<Vec<Part>> = OnceLock::new();
    ALL.get_or_init(|| parse(include_str!("../../parts.toml")))
}
/// The little of TOML that parts.toml has; `tests/check/contracts parts` holds it to that.
fn parse(text: &'static str) -> Vec<Part> {
    let mut all: Vec<Part> = vec![];
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        if line == "[[part]]" {
            all.push(Part::default());
        }
        let (Some((key, value)), Some(p)) = (line.split_once(" = "), all.last_mut()) else { continue };
        let word = value.trim_matches('"');
        let list = || {
            value.trim_matches(['[', ']']).split(", ").map(|w| w.trim_matches('"')).filter(|w| !w.is_empty()).collect()
        };
        match key {
            "name" => p.name = word,
            "title" => p.title = word,
            "about" => p.about = word,
            "kind" => p.kind = word,
            "why" => p.why = word,
            "keeps" => p.keeps = word,
            "packages" => p.packages = list(),
            "steps" => p.steps = list(),
            "must" => p.must = value == "true",
            "later" => p.later = value == "true",
            _ => {}
        }
    }
    all
}
fn named(name: &str) -> Option<&'static Part> {
    parts().iter().find(|p| p.name == name)
}
/// The error for a name that is none, with the one that was meant if it can be told.
fn unknown(name: &str) -> String {
    let meant =
        parts().iter().find(|p| p.name.strip_prefix("widget-") == Some(name) || p.title.eq_ignore_ascii_case(name));
    match meant {
        Some(p) => format!("there is no part called \"{name}\". Did you mean \"{}\"?", p.name),
        None => format!("there is no part called \"{name}\". \"watari without\" lists them"),
    }
}

// ------------------------------------------------------------------ the file ---

fn file() -> PathBuf {
    config().join("watari/without")
}
/// Its text; "" if there is none. A file that is there but cannot be read is an error: it must not be written over.
fn text() -> Result<String, String> {
    match fs::read(file()) {
        Ok(bytes) => Ok(String::from_utf8_lossy(&bytes).into_owned()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(about(&file(), &e)),
    }
}
/// The name on a line, without its remark.
fn name_on(line: &str) -> &str {
    line.split('#').next().unwrap_or("").trim()
}

#[derive(Default, Debug)]
struct Left {
    out: Vec<&'static Part>,
    /// What is wrong with the file, a sentence for each. The rest of it holds.
    odd: Vec<String>,
    /// It names every desktop. One has to stay, and the file does not say which, so all do.
    every: bool,
}
fn read(text: &str) -> Left {
    let mut left = Left::default();
    for name in text.lines().map(name_on).filter(|n| !n.is_empty()) {
        match named(name) {
            Some(p) if p.must => left.odd.push(format!("{} cannot go: {}", p.name, small(p.why))),
            Some(p) if !left.out.contains(&p) => left.out.push(p),
            Some(_) => {}
            None => left.odd.push(unknown(name)),
        }
    }
    if ALL.iter().all(|wm| left.out.iter().any(|p| p.name == wm.name())) {
        left.out.retain(|p| p.kind != "desktop");
        left.odd.push("it names every desktop, and one has to stay, so all three do".into());
        left.every = true;
    }
    left
}
fn small(text: &str) -> String {
    let mut c = text.chars();
    c.next().map_or(String::new(), |first| first.to_lowercase().chain(c).collect())
}

/// Whether this part is left out.
pub fn out(name: &str) -> bool {
    read(&text().unwrap_or_default()).out.iter().any(|p| p.name == name)
}
/// The error for whoever asks for a desktop that is left out.
pub fn may(wm: Wm) -> Result<Wm, String> {
    if !out(wm.name()) {
        return Ok(wm);
    }
    let how = if wm.installed() { format!("watari with {}", wm.name()) } else { setup(&format!("with {}", wm.name())) };
    Err(format!("{} is left out. To bring it back: {how}", wm.name()))
}
/// Whether `watari parts` leaves this program of its table out.
pub fn stops(program: &str) -> bool {
    match program {
        "in front" | "copied text" | "copied pictures" => out("clipboard-history"),
        "scratchpad" => out("utakata"),
        _ => false,
    }
}
/// What is wrong with the file, for the log.
pub fn odd() -> Vec<String> {
    let said = text().map_or_else(|e| vec![e], |t| read(&t).odd);
    said.into_iter().map(|o| format!("{}: {o}", file().display())).collect()
}
/// Calls this whenever the file says something else than before.
pub fn watch(tell: impl Fn() + Send + 'static) {
    let _ = fs::create_dir_all(config().join("watari"));
    let mut was = text();
    thread::spawn(move || {
        let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC) };
        let mut part = [0u8; 4096];
        loop {
            // The folder, as a file that is replaced is another one. If it is a link, the folder it leads to as well.
            for f in [Some(file()), fs::canonicalize(file()).ok()].into_iter().flatten() {
                if let Some(Ok(dir)) = f.parent().map(|d| CString::new(d.as_os_str().as_encoded_bytes())) {
                    unsafe {
                        libc::inotify_add_watch(
                            fd,
                            dir.as_ptr(),
                            libc::IN_MOVED_TO | libc::IN_MOVED_FROM | libc::IN_CLOSE_WRITE | libc::IN_DELETE,
                        )
                    };
                }
            }
            if unsafe { libc::read(fd, part.as_mut_ptr().cast(), part.len()) } <= 0
                && io::Error::last_os_error().kind() != io::ErrorKind::Interrupted
            {
                return;
            }
            let now = text();
            if now != was {
                was = now;
                tell();
            }
        }
    });
}

// -------------------------------------------------------------- the commands ---

/// Why a desktop cannot go just now: one is on it, or it is open live over the one that is.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Use {
    On,
    Live,
}
fn used() -> Vec<(Wm, Use)> {
    let here = crate::bridge::here();
    let mut all: Vec<(Wm, Use)> = here
        .iter()
        .map(|(wm, _)| *wm)
        .chain(var("WATARI_HOST").and_then(|n| Wm::parse(&n)))
        .map(|wm| (wm, Use::On))
        .collect();
    if all.is_empty() {
        // From a text console or over ssh.
        let said = crate::session::ask("status").ok().and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok());
        all.extend(said.and_then(|s| Wm::parse(s["desktop"].as_str()?)).map(|wm| (wm, Use::On)));
    }
    if let Some(desk) = here.and_then(|(wm, env)| wm.desk(&env).ok()) {
        let wins = crate::wm::all(&desk);
        all.extend(ALL.into_iter().filter(|wm| wins.iter().any(|w| w.app == wm.window())).map(|wm| (wm, Use::Live)));
    }
    all
}
/// Whether what the part needs is on this machine.
fn there(p: &Part) -> bool {
    match p.name {
        "utakata" | "rokoku" => found(p.name),
        "clipboard-history" => found("cliphist"),
        "login-screen" => found("greetd") && Path::new("/usr/share/watari/island").is_dir(),
        "hyper-keys" => found("keyd") && Path::new("/etc/keyd/default.conf").exists(),
        name => Wm::parse(name).is_none_or(Wm::installed),
    }
}

/// Why this desktop has to stay, in a few words and in a sentence.
fn holds(p: &Part, out: &[&Part], used: &[(Wm, Use)], there: &dyn Fn(&Part) -> bool) -> Option<(&'static str, String)> {
    let others: Vec<&Part> = parts().iter().filter(|o| o.kind == "desktop" && *o != p && there(o)).collect();
    let next = others.iter().find(|o| !out.contains(o));
    match used.iter().find(|(wm, _)| wm.name() == p.name) {
        Some((_, Use::On)) => {
            let way = match (next, others.first()) {
                (Some(o), _) => format!("Go to another one first: watari to {}", o.name),
                (None, Some(o)) => format!("Bring another one back first: watari with {}", o.name),
                _ => "It is the only one here".into(),
            };
            Some(("You are on it", format!("you are on {}, so it stays. {way}", p.title)))
        }
        Some((_, Use::Live)) => Some((
            "It is open live",
            format!("{} is open live over this desktop, so it stays. Close its window first", p.title),
        )),
        None if next.is_none() => Some((
            "One has to stay",
            match others.first() {
                Some(o) => format!(
                    "one desktop has to stay, and {} is the last. Bring another one back first: watari with {}",
                    p.title, o.name
                ),
                None => format!("one desktop has to stay, and {} is the only one here", p.title),
            },
        )),
        None => None,
    }
}

/// The file with these left out too, and what is new in it. All of them or none.
fn leave(
    text: &str,
    names: &[&str],
    used: &[(Wm, Use)],
    there: &dyn Fn(&Part) -> bool,
) -> Result<(String, Vec<&'static Part>), String> {
    let left = read(text);
    let mut to = if left.every { strip(text, &ALL.map(Wm::name)) } else { text.to_string() };
    let (mut out, mut new) = (left.out, vec![]);
    for name in names {
        let p = named(name).ok_or_else(|| unknown(name))?;
        if p.must {
            return Err(format!("{} cannot be left out: {}", p.title, small(p.why)));
        }
        if out.contains(&p) {
            continue;
        }
        if p.kind == "desktop"
            && let Some((_, why)) = holds(p, &out, used, there)
        {
            return Err(why);
        }
        if to.is_empty() {
            to.push_str(HEAD);
        } else if !to.ends_with('\n') {
            to.push('\n');
        }
        to.push_str(&format!("{name}\n"));
        out.push(p);
        new.push(p);
    }
    Ok((to, new))
}
/// The file without these names, and which of them were in it. A name that is no part any more can go as well.
fn bring(text: &str, names: &[&str]) -> Result<(String, Vec<String>), String> {
    let has = |name: &str| text.lines().any(|l| name_on(l) == name);
    if let Some(name) = names.iter().find(|n| named(n).is_none() && !has(n)) {
        return Err(unknown(name));
    }
    let mut back: Vec<String> = names.iter().filter(|n| has(n)).map(|n| n.to_string()).collect();
    back.dedup();
    Ok((strip(text, names), back))
}
fn strip(text: &str, names: &[&str]) -> String {
    text.lines().filter(|l| name_on(l).is_empty() || !names.contains(&name_on(l))).map(|l| format!("{l}\n")).collect()
}

/// The command of setup.sh that installs it, and links its settings into the home again.
fn install(p: &Part) -> String {
    setup(&format!("with {}", p.name))
}
/// What is still to do, if the file says one thing and the machine another.
fn still(p: &Part, out: bool, there: bool) -> Option<String> {
    match (p.later, out, there) {
        (true, true, true) => Some(format!("It is there until you run {}", setup(&format!("without {}", p.name)))),
        (_, false, false) => Some(format!("Not installed. Run {}", install(p))),
        _ => None,
    }
}
fn gone(p: &Part, there: bool) -> String {
    let mut lines = vec![];
    match still(p, true, there) {
        Some(todo) => lines.push(format!("{} is to go. {todo}. That needs your password", p.title)),
        None => {
            lines.push(format!("{} is left out. To bring it back: watari with {}", p.title, p.name));
            if there && !(p.packages.is_empty() && p.steps.is_empty()) {
                lines.push(format!(
                    "It is still on the disk. To remove it from there too: {}",
                    setup(&format!("without {}", p.name))
                ));
            }
        }
    }
    if !p.keeps.is_empty() {
        lines.push(format!("{} (it stays)", p.keeps));
    }
    lines.join("\n  ")
}

pub fn without(args: &[&str]) -> Result<(), String> {
    match args {
        [] => print!("{}", list(&read(&text()?), &there)),
        ["--json"] => println!("{}", said(&read(&text()?), &used(), &there)),
        [a, ..] if a.starts_with('-') => return Err(misused()),
        names => {
            let _one = alone("without.lock")?;
            let was = text()?;
            let (now, new) = leave(&was, names, &used(), &there)?;
            if now != was {
                write(&file(), &now).map_err(|e| e.to_string())?;
            }
            for p in names.iter().filter_map(|n| named(n)).filter(|p| !new.contains(p)) {
                println!("{} is left out already", p.title);
            }
            new.iter().for_each(|p| println!("{}", gone(p, there(p))));
        }
    }
    Ok(())
}
pub fn with(args: &[&str]) -> Result<(), String> {
    if args.is_empty() || args[0].starts_with('-') {
        return Err(misused());
    }
    let _one = alone("without.lock")?;
    let was = text()?;
    let (now, back) = bring(&was, args)?;
    if now != was {
        write(&file(), &now).map_err(|e| e.to_string())?;
    }
    for name in args {
        let title = named(name).map_or(*name, |p| p.title);
        match named(name).and_then(|p| still(p, false, there(p))) {
            Some(todo) => println!("{title}: {}", small(&todo)),
            None if back.iter().any(|b| b == name) => println!("{title} is back"),
            None => println!("{title} was not left out"),
        }
    }
    Ok(())
}

/// `watari without`: every part, in its group, and which are left out.
fn list(left: &Left, there: &dyn Fn(&Part) -> bool) -> String {
    let wide = parts().iter().map(|p| p.name.len()).max().unwrap_or(0);
    let mut text = String::new();
    for (kind, title) in [("desktop", "Desktops"), ("widget", "Widgets"), ("program", "Programs")] {
        text += &format!("{}{title}\n", if text.is_empty() { "" } else { "\n" });
        for p in parts().iter().filter(|p| p.kind == kind) {
            let out = left.out.contains(&p);
            let note = if p.must {
                format!("stays: {}", small(p.why))
            } else {
                match still(p, out, there(p)) {
                    Some(_) if out => "still installed".into(),
                    Some(_) => "not installed".into(),
                    None => String::new(),
                }
            };
            text += &format!("  {} {:wide$}  {}\n", if out { "-" } else { "●" }, p.name, p.about);
            if !note.is_empty() {
                text += &format!("    {:wide$}  ({note})\n", "");
            }
        }
    }
    text +=
        "\n\"-\" is left out. \"watari without NAME\" leaves a part out, and\n\"watari with NAME\" brings it back.\n";
    if text.contains("(not installed)") {
        text += &format!("To install one: {}\n", setup("with NAME"));
    }
    if text.contains("(still installed)") {
        text += &format!("To take one off the disk: {}\n", setup("without NAME"));
    }
    left.odd.iter().for_each(|o| text += &format!("{}: {o}\n", file().display()));
    text
}
/// `watari without --json`, for the island's settings.
fn said(left: &Left, used: &[(Wm, Use)], there: &dyn Fn(&Part) -> bool) -> String {
    let all = parts().iter().map(|p| {
        let out = left.out.contains(&p);
        let stays = if p.must { p.why } else if p.kind == "desktop" && !out { holds(p, &left.out, used, there).map_or("", |h| h.0) } else { "" };
        json!({"name": p.name, "title": p.title, "about": p.about, "kind": p.kind, "out": out, "stays": stays, "keeps": p.keeps, "still": still(p, out, there(p)).unwrap_or_default()})
    });
    json!({"parts": all.collect::<Vec<_>>(), "odd": left.odd}).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wm::{Hyprland, Niri, Xmonad};

    fn outs(text: &str) -> Vec<&'static str> {
        read(text).out.iter().map(|p| p.name).collect()
    }
    fn news(r: Result<(String, Vec<&'static Part>), String>) -> (String, Vec<&'static str>) {
        r.map(|(t, n)| (t, n.iter().map(|p| p.name).collect())).unwrap()
    }
    const YES: &dyn Fn(&Part) -> bool = &|_| true;

    #[test]
    fn the_list_is_read_whole() {
        assert_eq!(
            parts().iter().filter(|p| p.kind == "desktop").map(|p| p.name).collect::<Vec<_>>(),
            ALL.map(Wm::name)
        );
        assert!(
            parts().iter().all(|p| !p.name.is_empty()
                && !p.title.is_empty()
                && !p.about.is_empty()
                && p.must != p.why.is_empty())
        );
        assert_eq!(named("xmonad").unwrap().steps, ["minato", "xmonad"]);
        assert_eq!(named("login-screen").unwrap().packages, ["greetd", "cage"]);
        assert!(named("watari").unwrap().must && named("hyper-keys").unwrap().later);
        assert!(named("widget-today").unwrap().steps.is_empty());
    }
    #[test]
    fn without_a_file_everything_is_there() {
        let left = read("");
        assert!(left.out.is_empty() && left.odd.is_empty());
        let (to, new) = news(leave("", &["widget-weather"], &[], YES));
        assert_eq!((to, new), (format!("{HEAD}widget-weather\n"), vec!["widget-weather"]));
    }
    #[test]
    fn remarks_and_blank_lines_are_no_names_and_stay() {
        let text = "# mine\n\n  niri   # too wide\n#hyprland\r\nutakata\r\nniri\n";
        assert_eq!(outs(text), ["niri", "utakata"]);
        assert_eq!(
            bring(text, &["niri"]).unwrap(),
            ("# mine\n\n#hyprland\nutakata\n".into(), vec!["niri".to_string()])
        );
        assert_eq!(
            news(leave("# mine\nniri", &["utakata", "niri"], &[], YES)),
            ("# mine\nniri\nutakata\n".into(), vec!["utakata"])
        );
    }
    #[test]
    fn unknown_names_are_said_and_otherwise_ignored() {
        let left = read("tides\nniri\nweather\n");
        assert_eq!(left.out.len(), 1);
        assert_eq!(
            left.odd,
            [
                "there is no part called \"tides\". \"watari without\" lists them",
                "there is no part called \"weather\". Did you mean \"widget-weather\"?"
            ]
        );
        assert!(leave("", &["niri", "tides"], &[], YES).unwrap_err().contains("\"tides\""), "all of them or none");
        assert_eq!(bring("tides\nniri\n", &["tides"]).unwrap().0, "niri\n", "one that was a part once can go");
        assert!(bring("niri\n", &["tides"]).is_err());
    }
    #[test]
    fn what_must_stay_stays() {
        assert!(leave("", &["watari"], &[], YES).unwrap_err().starts_with("Watari cannot be left out: every"));
        let left = read("island\nutakata\n");
        assert_eq!((left.out.len(), left.odd.len()), (1, 1));
    }
    #[test]
    fn the_last_desktop_stays() {
        assert_eq!(news(leave("niri\n", &["hyprland"], &[], YES)).1, ["hyprland"]);
        let why =
            |text: &str, names: &[&str], there: &dyn Fn(&Part) -> bool| leave(text, names, &[], there).unwrap_err();
        assert_eq!(
            why("niri\nhyprland\n", &["xmonad"], YES),
            "one desktop has to stay, and xmonad is the last. Bring another one back first: watari with niri"
        );
        assert!(why("", &["niri", "xmonad", "hyprland"], YES).contains("Hyprland is the last"));
        // One that is not installed is none that stays.
        assert_eq!(
            why("", &["xmonad"], &|p| p.name == "xmonad"),
            "one desktop has to stay, and xmonad is the only one here"
        );
        // A file from an editor that names all of them.
        let left = read("xmonad\nniri\nutakata\nhyprland\n");
        assert_eq!((left.out.iter().map(|p| p.name).collect::<Vec<_>>(), left.odd.len()), (vec!["utakata"], 1));
        assert_eq!(news(leave("xmonad\nniri\nutakata\nhyprland\n", &["niri"], &[], YES)).0, "utakata\nniri\n");
    }
    #[test]
    fn the_desktop_one_is_on_stays() {
        let why = |text: &str, used: &[(Wm, Use)], there: &dyn Fn(&Part) -> bool| {
            leave(text, &["niri"], used, there).unwrap_err()
        };
        assert_eq!(
            why("", &[(Niri, Use::On)], YES),
            "you are on niri, so it stays. Go to another one first: watari to xmonad"
        );
        assert_eq!(
            why("xmonad\n", &[(Niri, Use::On)], YES),
            "you are on niri, so it stays. Go to another one first: watari to hyprland"
        );
        assert_eq!(
            why("xmonad\n", &[(Niri, Use::On)], &|p| p.name != "hyprland"),
            "you are on niri, so it stays. Bring another one back first: watari with xmonad"
        );
        assert!(why("", &[(Xmonad, Use::On), (Niri, Use::Live)], YES).contains("open live"));
        assert_eq!(news(leave("", &["niri"], &[(Hyprland, Use::On)], YES)).1, ["niri"]);
    }
    #[test]
    fn it_says_what_is_still_to_do() {
        let p = |n| named(n).unwrap();
        assert!(gone(p("login-screen"), true).contains("setup.sh without login-screen"));
        assert!(gone(p("utakata"), true).contains("Your notes: ~/.local/share/utakata (it stays)"));
        assert!(!gone(p("widget-music"), true).contains("setup.sh"));
        assert_eq!(still(p("niri"), true, false), None, "gone from the disk as well");
        assert!(still(p("niri"), false, false).unwrap().contains("setup.sh with niri"));
        assert_eq!(still(p("utakata"), true, true), None);
    }
    #[test]
    fn the_page_hears_what_can_go() {
        let said: serde_json::Value =
            serde_json::from_str(&said(&read("hyprland\n"), &[(Xmonad, Use::On)], YES)).unwrap();
        let of = |n: &str| said["parts"].as_array().unwrap().iter().find(|p| p["name"] == n).unwrap().clone();
        assert_eq!(
            (of("xmonad")["stays"].as_str(), of("niri")["stays"].as_str(), of("hyprland")["out"].as_bool()),
            (Some("You are on it"), Some(""), Some(true))
        );
        assert_eq!(of("island")["stays"], "Everything is shown in it");
    }
}
