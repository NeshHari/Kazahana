//! The accent, in every program with the theme's colours, while they run.
//!
//! The island keeps the choice, and picks the colour if the choice is "wallpaper";
//! it runs `watari theme accent #rrggbb THEME` when the accent changes, with the theme the
//! colour is from. `watari theme` works it out as well, so that a new theme has the right
//! accent at once.
//!
//! - Ghostty uses it as colour 13, for its cursor and mixed into the selection, and its
//!   companion as colour 14. Programs in the terminal use those two, so open ones change
//!   by themselves: the prompt, fish, fzf, yazi, atuin, television, fastfetch and git;
//! - btop reads its theme again on SIGUSR2;
//! - television gets the colour of text on the accent from the theme, and reads it when it opens;
//! - Neovim watches the state file `xw/accent`, which is written before GTK, the slow one, is told;
//! - lazygit reads its colours again when its window gets the focus;
//! - GTK 3, and GTK 4 without libadwaita, read a theme again only when its name
//!   changes, so ours has two names that take turns;
//! - Qt's widgets read qt6ct's settings again (qt.rs);
//! - libadwaita reads no file twice, but it does notice which of GNOME's nine
//!   accents is chosen. Our gtk.css turns each of those into one of the theme's.

use crate::util::{answer, config, home, patience, state, var, write};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::thread;

/// The accents one can ask for. A theme that has fewer wears the nearest of its own for the rest
/// (`wears`, from themes/build), and may have names for them: Rosé Pine calls its pink Rose.
pub const NAMES: [&str; 12] =
    ["pink", "mauve", "red", "maroon", "peach", "yellow", "green", "teal", "sky", "sapphire", "blue", "lavender"];

/// GNOME's accents: the name, the red in libadwaita's colour for it, by which
/// gtk.css tells them apart, and which of ours it stands for.
const GNOME: [(&str, u8, &str); 9] = [
    ("blue", 0x35, "blue"),
    ("teal", 0x21, "teal"),
    ("green", 0x3a, "green"),
    ("yellow", 0xc8, "yellow"),
    ("orange", 0xed, "peach"),
    ("red", 0xe6, "red"),
    ("pink", 0xd5, "pink"),
    ("purple", 0x91, "mauve"),
    ("slate", 0x6f, "lavender"),
];

/// The GNOME accent nearest one of ours.
fn gnome(name: &str) -> &'static str {
    let near = match name {
        "maroon" => "red",
        "sky" => "teal",
        "sapphire" => "blue",
        n => n,
    };
    GNOME.iter().find(|g| g.2 == near).map_or("blue", |g| g.0)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Accent {
    pub name: String,
    pub colour: String,
    /// The accent in the terminal, where it is written as well as filled in: Dawn's are deeper there
    /// (`inTerminal`, from themes/build). And the text on it.
    pub written: String,
    pub written_ink: String,
    /// The accent as text on ground or a card, lifted to at least 4.5:1.
    pub mark: String,
    /// Text on the accent.
    pub ink: String,
    /// A neighbouring colour of the theme, readable as text: for second things beside the accent, never alone.
    pub companion: String,
}

/// Held while colours are written, because both the island and `watari theme` do that.
pub fn turn() -> Result<crate::util::Alone, String> {
    crate::util::alone("lock")
}

fn light_of(hex: &str) -> f64 {
    let part = |i: usize| {
        let v = u8::from_str_radix(hex.get(i..i + 2).unwrap_or("0"), 16).unwrap_or(0) as f64 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * part(1) + 0.7152 * part(3) + 0.0722 * part(5)
}
/// The contrast of WCAG 2, as themes/build measures it.
fn contrast(a: &str, b: &str) -> f64 {
    let (a, b) = (light_of(a) + 0.05, light_of(b) + 0.05);
    a.max(b) / a.min(b)
}
/// The colour for text on `on`: the theme's ground, or, if the contrast is too low, the best of
/// ground, surface and a dark ink. The island does the same (Theme.qml, overAccent).
fn ink(theme: &serde_json::Value, on: &str) -> String {
    let role = |r: &str| theme["roles"][r].as_str().unwrap_or("#000000").to_string();
    let ground = role("ground");
    if contrast(&ground, on) >= 4.5 {
        return ground;
    }
    let better = |a: String, b: String| if contrast(&b, on) > contrast(&a, on) { b } else { a };
    better(better(ground, role("surface")), "#11111b".into())
}

/// The accent as text on ground and surface, lifted towards ink until it reads at 4.5:1.
fn readable(theme: &serde_json::Value, colour: &str) -> String {
    let to = if theme["light"].as_bool().unwrap_or(false) { "#000000" } else { "#ffffff" };
    let papers = [
        theme["roles"]["ground"].as_str().unwrap_or("#000000"),
        theme["roles"]["surface"].as_str().unwrap_or("#000000"),
    ];
    let mut now = colour.to_string();
    for step in 1..=25 {
        if papers.iter().all(|p| contrast(&now, p) >= 4.5) {
            break;
        }
        now = mix(colour, to, step as f64 / 25.0);
    }
    now
}

/// Where `what` is in one of the theme's lists, whether it is written with capitals or not.
fn at(theme: &serde_json::Value, list: &str, what: &str) -> Option<usize> {
    theme[list].as_array()?.iter().position(|a| a.as_str().is_some_and(|a| a.eq_ignore_ascii_case(what)))
}

/// One of our names for what the user calls an accent: its name here, or the one the theme has for it.
pub fn called(theme: &serde_json::Value, what: &str) -> Option<String> {
    let small = what.to_lowercase();
    if NAMES.contains(&small.as_str()) {
        return Some(small);
    }
    theme["accentNames"][at(theme, "accentLabels", what)?].as_str().map(String::from)
}

/// What the theme calls its accents, in small letters.
pub fn labels(theme: &serde_json::Value) -> Vec<String> {
    theme["accentLabels"].as_array().into_iter().flatten().filter_map(|l| Some(l.as_str()?.to_lowercase())).collect()
}

/// One of the theme's accents, by its name or its colour.
pub fn find(theme: &serde_json::Value, what: &str) -> Option<Accent> {
    let i = match theme["wears"][what].as_str() {
        Some(own) => at(theme, "accentNames", own)?,
        None => at(theme, "accents", what)?,
    };
    let colour = theme["accents"][i].as_str()?.to_string();
    let name = theme["accentNames"][i].as_str()?.to_string();
    let companion = theme["companionMarks"][i].as_str().unwrap_or(&colour).to_string();
    let written = theme["inTerminal"][&name].as_str().unwrap_or(&colour).to_string();
    let written_ink = ink(theme, &written);
    Some(Accent {
        name,
        written,
        written_ink,
        mark: readable(theme, &colour),
        ink: ink(theme, &colour),
        colour,
        companion,
    })
}

/// The accent in `theme` that a colour of the theme `from` stands for: the one of the same name, or, for
/// the accent `from` has of its own, `usual`.
pub fn meant(
    theme: &serde_json::Value,
    from: &serde_json::Value,
    colour: &str,
    usual: impl Fn() -> Option<Accent>,
) -> Option<Accent> {
    let was = find(from, colour)?;
    if from["accent"].as_str() == Some(was.colour.as_str()) { usual() } else { find(theme, &was.name) }
}

/// The chosen accent, in this theme. The island keeps the choice. For "wallpaper"
/// it is the last accent, until the island works out another.
pub fn chosen(theme: &serde_json::Value) -> Option<Accent> {
    let kept = crate::util::kept();
    let last = last().map(|(_, name)| name);
    let own = theme["accent"].as_str()?;
    match kept["accent"].as_str() {
        Some("wallpaper") => find(theme, last.as_deref().unwrap_or(own)),
        Some(name) if NAMES.contains(&name) => find(theme, name),
        _ => find(theme, own),
    }
}

fn file() -> PathBuf {
    state().join("xw/accent")
}
/// The third line, if some program did not get it: then it is told once more.
const AGAIN: &str = "again";
/// The theme and the accent that were written last.
fn last() -> Option<(String, String)> {
    let said = fs::read_to_string(file()).ok()?;
    let theme = said.lines().nth(1)?.to_string();
    Some((theme, said.split(' ').next()?.to_string()))
}
/// The theme that the programs have now.
pub fn painted() -> Option<String> {
    last().map(|(theme, _)| theme)
}
/// Whether the programs have this one already.
pub fn is(theme: &str, a: &Accent) -> bool {
    last() == Some((theme.into(), a.name.clone()))
        && !fs::read_to_string(file()).is_ok_and(|s| s.lines().nth(2) == Some(AGAIN))
}

/// Ghostty's part of the file that `watari theme` writes for it.
pub fn ghostty(theme: &serde_json::Value, a: &Accent) -> String {
    let ground = theme["roles"]["terminal"].as_str().unwrap_or("#000000");
    format!(
        "palette = 13={}\npalette = 14={}\npalette = 17={}\ncursor-color = {}\ncursor-text = {}\nselection-background = {}\n",
        a.written,
        a.companion,
        a.written_ink,
        a.colour,
        a.ink,
        mix(ground, &a.colour, SELECTED)
    )
}
/// How much of the accent is in the selection's colour, as in themes/build.
const SELECTED: f64 = 0.28;
fn mix(a: &str, b: &str, part: f64) -> String {
    let of = |hex: &str, i: usize| u8::from_str_radix(hex.get(i..i + 2).unwrap_or("0"), 16).unwrap_or(0) as f64;
    let c = [1, 3, 5].map(|i| (of(a, i) + (of(b, i) - of(a, i)) * part).round() as u8);
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// Gives the accent to all the other programs, in parallel. The state file is
/// written first: Neovim watches it, and GTK is slow.
pub fn paint(theme: &str, data: &serde_json::Value, a: &Accent) -> Result<(), String> {
    // First, so that all who watch it change together with the terminals.
    let said = format!("{} {} {} {}\n{theme}\n", a.name, a.written, a.written_ink, a.companion);
    write(&file(), &said).map_err(|e| e.to_string())?;
    let all = thread::scope(|s| {
        s.spawn(|| {
            crate::fonts::wear(theme, data).unwrap_or_else(|e| eprintln!("watari: the fonts stay as they are: {e}"))
        });
        let own = s.spawn(|| btop(theme, a).and(television(theme, a)).and(lazygit_file(a)));
        let qt = s.spawn(|| crate::qt::paint(data, a));
        let gtk = gtk(theme, data, a);
        let gone = |_| Err("some programs could not update their colours. \"watari doctor\" says why".to_string());
        own.join().unwrap_or_else(gone).and(qt.join().unwrap_or_else(gone)).and(gtk)
    });
    if all.is_err() {
        let _ = write(&file(), &format!("{said}{AGAIN}\n"));
    }
    all
}

/// The theme's file, and then the parts that take the accent. If a part has two
/// lines, btop takes the last.
fn btop(theme: &str, a: &Accent) -> Result<(), String> {
    let e = |e: std::io::Error| e.to_string();
    let btop = config().join("btop");
    let Ok(own) = fs::read_to_string(btop.join(format!("xw/{theme}.theme"))) else { return Ok(()) };
    let lead = ["hi_fg", "cpu_start", "used_start", "download_start", "download_end", "process_start"]
        .map(|k| (k, &a.written));
    let second = ["cpu_end", "used_end", "upload_start", "upload_end", "process_end"].map(|k| (k, &a.companion));
    let parts: String = lead.iter().chain(&second).map(|(k, c)| format!("theme[{k}]=\"{c}\"\n")).collect();
    write(&btop.join("themes/xw.theme"), &(own + &parts)).map_err(e)?;
    let conf = btop.join("btop.conf");
    if let Ok(old) = fs::read_to_string(&conf) {
        let new: String = old
            .lines()
            .map(|l| if l.starts_with("color_theme") { "color_theme = \"xw\"\n".into() } else { format!("{l}\n") })
            .collect();
        if new != old {
            write(&conf, &new).map_err(e)?;
        }
    }
    crate::theme::signal("btop", libc::SIGUSR2);
    Ok(())
}

/// The theme's file, with the text colour that fits on the chosen accent.
fn television(theme: &str, a: &Accent) -> Result<(), String> {
    let tv = config().join("television");
    let Ok(own) = fs::read_to_string(tv.join(format!("xw/{theme}.toml"))) else { return Ok(()) };
    write(&tv.join("themes/xw.toml"), &inked(&own, a)).map_err(|e| e.to_string())
}
fn inked(own: &str, a: &Accent) -> String {
    own.lines()
        .map(|l| {
            if l.starts_with("channel_mode_fg ") {
                format!("channel_mode_fg = \"{}\"\n", a.written_ink)
            } else {
                format!("{l}\n")
            }
        })
        .collect()
}

fn lazygit_file(a: &Accent) -> Result<(), String> {
    let lazygit = config().join("lazygit");
    if !lazygit.is_dir() {
        return Ok(());
    }
    let (c, second) = (&a.written, &a.companion);
    let text = format!(
        "# Written by Watari: the accent.\ngui:\n  theme:\n    activeBorderColor: [\"{c}\", bold]\n    searchingActiveBorderColor: [\"{second}\", bold]\n    optionsTextColor: [\"{second}\"]\n"
    );
    write(&lazygit.join("xw.yml"), &text).map_err(|e| e.to_string())
}

/// LG_CONFIG_FILE: the user's settings and the accent. lazygit does not start if a
/// file named there is missing, so the second is made empty if need be.
pub fn lazygit(config: &Path) -> Option<String> {
    let [own, accent] = ["config.yml", "xw.yml"].map(|f| config.join("lazygit").join(f));
    if !own.is_file() || (!accent.is_file() && write(&accent, "").is_err()) {
        return None;
    }
    Some(format!("{},{}", own.display(), accent.display()))
}

/// Stands in the first line of every file that themes/build writes.
const OURS: &str = "Written by themes/build";

/// Sets what GTK programs and the portal listen to, all of it as one change: a `gsettings` for each, one after
/// the other, was what the curtain of a new theme waited for longest. dconf is where gsettings keeps them. A key
/// that the administrator has locked is left out (-f).
pub fn settings(all: &[(&str, &str)]) {
    told("dconf", &["load", "-f", "/org/gnome/desktop/interface/"], &keyfile(all));
}
/// The settings as dconf reads them: all are text, but for the pointer's size.
fn keyfile(all: &[(&str, &str)]) -> String {
    let text = |value: &str| format!("'{}'", value.replace('\\', "\\\\").replace('\'', "\\'"));
    let lines = all.iter().map(|(key, value)| match *key {
        "cursor-size" => format!("{key}={value}\n"),
        _ => format!("{key}={}\n", text(value)),
    });
    "[/]\n".to_string() + &lines.collect::<String>()
}
/// The value of a GTK setting, or with `usual` its default. None if the setting does not exist; an
/// error if there was no answer in time.
pub fn asked(key: &str, usual: bool) -> std::io::Result<Option<String>> {
    let mut c = Command::new("gsettings");
    c.args(["get", "org.gnome.desktop.interface", key]);
    if usual {
        c.env("GSETTINGS_BACKEND", "memory");
    }
    match answer(&mut c, b"", patience(2500)) {
        Ok(said) => Ok(Some(String::from_utf8_lossy(&said).trim().into())),
        Err(e) if e.kind() == std::io::ErrorKind::TimedOut => Err(e),
        Err(_) => Ok(None),
    }
}
/// What the program answered. A new theme asks and sets several things: once the session's bus has not answered
/// in time, no other waits for it.
fn told(program: &str, args: &[&str], input: &str) -> Option<String> {
    static DEAF: AtomicBool = AtomicBool::new(false);
    if DEAF.load(Relaxed) {
        return None;
    }
    let said = answer(Command::new(program).args(args), input.as_bytes(), patience(2500));
    if said.as_ref().is_err_and(|e| e.kind() == std::io::ErrorKind::TimedOut) && !DEAF.swap(true, Relaxed) {
        eprintln!(
            "watari: the session's D-Bus does not answer, so GTK programs keep their colours. \"watari doctor\" says more"
        );
    }
    said.ok().map(|s| String::from_utf8_lossy(&s).into_owned())
}

fn gtk(theme: &str, data: &serde_json::Value, a: &Accent) -> Result<(), String> {
    let css = |version| {
        fs::read_to_string(config().join(format!("xw-gtk/{theme}-{version}.css")))
            .map(|css| css + &crate::fonts::headings(theme, data, version))
    };
    let (Ok(four), Ok(three)) = (css(4), css(3)) else { return Ok(()) };
    let light = crate::theme::light(theme);

    // For libadwaita, and for any GTK 4 program when it opens.
    let to = config().join("gtk-4.0/gtk.css");
    let pair = crate::theme::data(&crate::theme::pair(theme));
    let (day, night) = if light { (data, &pair) } else { (&pair, data) };
    put(&to, &format!("{four}{}", adwaita(day, night, &a.name)))?;

    // This file would override the theme in GTK 3, which reads it only once. Earlier
    // versions of Watari wrote it.
    let old = config().join("gtk-3.0/gtk.css");
    if fs::read_to_string(&old).is_ok_and(|s| s.lines().next().unwrap_or("").contains(OURS)) {
        let _ = fs::remove_file(old);
    }

    let base = if light { "adw-gtk3" } else { "adw-gtk3-dark" };
    let share = var("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".local/share"));
    let dirs = var("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let found = std::iter::once(share.clone())
        .chain(std::env::split_paths(&dirs))
        .map(|d| d.join("themes").join(base))
        .find(|d| d.join("gtk-3.0/gtk.css").is_file());
    let mut gtk_theme = String::new();
    match found {
        None => eprintln!(
            "watari: the GTK theme {base} is not installed, so GTK 3 keeps its colours. Run {}",
            crate::util::setup("packages")
        ),
        Some(from) => {
            let was = told("gsettings", &["get", "org.gnome.desktop.interface", "gtk-theme"], "").unwrap_or_default();
            let name = format!("xw-{}{}", if was.contains("xw-1") { 2 } else { 1 }, if light { "" } else { "-dark" });
            let accent = format!(
                "@define-color accent_bg_color {0};\n@define-color accent_fg_color {1};\n@define-color accent_color {2};\n",
                a.colour, a.ink, a.mark
            );
            let own =
                format!(":root {{ --xw-accent: {}; --xw-accent-text: {}; --xw-ink: {}; }}\n", a.colour, a.mark, a.ink);
            for (version, own) in [("gtk-3.0", ""), ("gtk-4.0", own.as_str())] {
                let import = format!(
                    "/* {OURS} and Watari. */\n@import url(\"file://{}\");\n",
                    from.join(version).join("gtk.css").display()
                );
                write(
                    &share.join("themes").join(&name).join(version).join("gtk.css"),
                    &format!("{import}{three}{accent}{own}"),
                )
                .map_err(|e| e.to_string())?;
            }
            gtk_theme = name;
        }
    }
    let mut all =
        vec![("color-scheme", if light { "prefer-light" } else { "prefer-dark" }), ("accent-color", gnome(&a.name))];
    all.extend((!gtk_theme.is_empty()).then_some(("gtk-theme", gtk_theme.as_str())));
    settings(&all);
    Ok(())
}

/// Writes our file, but never over one that the user wrote.
fn put(to: &PathBuf, css: &str) -> Result<(), String> {
    match fs::read_to_string(to) {
        Ok(old) if old == css => Ok(()),
        Ok(old) if !old.lines().next().unwrap_or("").contains(OURS) => {
            eprintln!("watari: {} is your own file, so it is not changed", to.display());
            Ok(())
        }
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("{}: {e}", to.display())),
        _ => write(to, css).map_err(|e| e.to_string()),
    }
}

/// CSS that turns GNOME's accent, which libadwaita gets, into the theme's. The
/// accent `now` is exact in a program that opens now, even if GNOME has none like
/// it. A program without libadwaita gets the colour from our GTK theme.
fn adwaita(day: &serde_json::Value, night: &serde_json::Value, now: &str) -> String {
    let rule = |theme: &serde_json::Value, space: &str| {
        let ours: Vec<(u8, Accent)> = GNOME
            .iter()
            .filter_map(|(name, red, one)| Some((*red, find(theme, if *name == gnome(now) { now } else { one })?)))
            .collect();
        let Some(now) = find(theme, now) else { return String::new() };
        let part = |hex: &str, channel: usize| {
            hex.get(1 + 2 * channel..3 + 2 * channel).and_then(|h| i32::from_str_radix(h, 16).ok()).unwrap_or(0)
        };
        // Starts from `now`, and adds the difference to another accent if the red is that
        // one's. GTK 4.24 gets it wrong when a sum with a channel in it is multiplied, so
        // each term is a plain number times 0 or 1.
        let colour = |of: &dyn Fn(&Accent) -> &str| {
            let channels = [0, 1, 2].map(|c| {
                let from = part(of(&now), c);
                let sum: String = ours
                    .iter()
                    .map(|(red, a)| (red, part(of(a), c) - from))
                    .filter(|(_, step)| *step != 0)
                    .map(|(red, step)| format!(" + clamp(0, 2 - max(r - {red}, {red} - r), 1) * {step}"))
                    .collect();
                format!("calc({from}{sum})")
            });
            format!("rgb(from var(--xw-told) {})", channels.join(" "))
        };
        let (fill, mark, ink) = (
            format!("var(--xw-accent, {})", colour(&|a| &a.colour)),
            format!("var(--xw-accent-text, {})", colour(&|a| &a.mark)),
            format!("var(--xw-ink, {})", colour(&|a| &a.ink)),
        );
        format!(
            "{space}:root > * {{\n{space}  --accent-bg-color: {fill};\n{space}  --accent-color: {mark};\n{space}  --accent-fg-color: {ink};\n{space}}}\n"
        )
    };
    format!(
        ":root {{ --xw-told: var(--accent-bg-color); }}\n{}@media (prefers-color-scheme: dark) {{\n{}}}\n",
        rule(day, ""),
        rule(night, "  ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn theme(name: &str) -> serde_json::Value {
        let file = format!("{}/../quickshell/.config/quickshell/island/themes/{name}.json", env!("CARGO_MANIFEST_DIR"));
        serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap()
    }

    #[test]
    fn dconf_reads_what_the_settings_say() {
        let all = [("font-name", "Nunito 10.5 @wght=500"), ("cursor-size", "32"), ("gtk-theme", r"Ann's \ own")];
        assert_eq!(
            keyfile(&all),
            "[/]\nfont-name='Nunito 10.5 @wght=500'\ncursor-size=32\ngtk-theme='Ann\\'s \\\\ own'\n"
        );
    }

    #[test]
    fn every_theme_has_every_accent_and_readable_writing_on_it() {
        for name in crate::theme::ALL {
            let t = theme(name);
            let own = t["accentNames"].as_array().unwrap();
            assert_eq!((own.len(), labels(&t).len()), (t["accents"].as_array().unwrap().len(), own.len()));
            for (n, l) in own.iter().zip(labels(&t)) {
                assert_eq!(find(&t, n.as_str().unwrap()).unwrap().name, n.as_str().unwrap(), "{name}");
                assert_eq!(called(&t, &l).as_deref(), n.as_str(), "{name} {l}");
            }
            for n in NAMES {
                let a = find(&t, n).unwrap();
                assert_eq!(find(&t, &a.colour.to_uppercase()).unwrap().colour, a.colour);
                assert!(contrast(&a.written, &a.written_ink) >= 4.5, "{name} {n} in the terminal");
                assert!(contrast(&a.colour, &a.ink) >= 4.5, "{name} {n}: {:.2}", contrast(&a.colour, &a.ink));
                for role in ["ground", "surface"] {
                    let paper = t["roles"][role].as_str().unwrap();
                    assert!(
                        contrast(&a.mark, paper) >= 4.5,
                        "{name} {n} mark on {role}: {:.2}",
                        contrast(&a.mark, paper)
                    );
                }
            }
            assert!(find(&t, t["accent"].as_str().unwrap()).is_some());
            assert!(find(&t, "#123456").is_none());
        }
    }
    #[test]
    fn a_theme_with_few_accents_wears_the_nearest_of_its_own() {
        let t = theme("rose-pine");
        let name = |n: &str| find(&t, n).unwrap().name;
        assert_eq!(["maroon", "sapphire", "lavender", "green"].map(name), ["red", "blue", "blue", "teal"]);
        for dark in crate::theme::ALL.iter().filter(|n| !crate::theme::light(n)) {
            let day = theme(&crate::theme::pair(dark));
            assert_eq!(theme(dark)["wears"], day["wears"], "{dark}: one accent by day and by night");
        }
        assert_eq!(called(&t, "Gold").as_deref(), Some("yellow"));
        assert_eq!(called(&t, "sapphire").as_deref(), Some("sapphire"), "it is kept for the next theme that has it");
        assert_eq!((called(&t, "aqua"), called(&theme("dark"), "gold")), (None, None));
    }
    // The island asked for Catppuccin's blue while Watari was changing to Gruvbox.
    #[test]
    fn a_colour_of_the_theme_before_means_its_name() {
        let (old, new) = (theme("dark"), theme("gruvbox-light"));
        assert!(find(&new, "#89b4fa").is_none(), "without its theme it is a mistake");
        let usual = || find(&new, "peach");
        let to = |colour: &str| meant(&new, &old, colour, usual);
        assert_eq!(to("#89b4fa"), find(&new, "blue"));
        assert_eq!(to("#cba6f7"), usual(), "the theme's own stays the theme's own");
        assert_eq!(to("#123456"), None, "no colour of the old theme either");
        for a in crate::theme::ALL {
            for b in crate::theme::ALL {
                let (from, to) = (theme(a), theme(b));
                for colour in from["accents"].as_array().unwrap() {
                    let own = || find(&to, to["accent"].as_str().unwrap());
                    assert!(meant(&to, &from, colour.as_str().unwrap(), own).is_some(), "{a} to {b}: {colour}");
                }
            }
        }
    }
    #[test]
    fn television_can_be_read_in_every_theme() {
        for name in crate::theme::ALL {
            let t = theme(name);
            let file = format!("{}/../television/.config/television/xw/{name}.toml", env!("CARGO_MANIFEST_DIR"));
            let own = fs::read_to_string(file).unwrap();
            for n in NAMES {
                let a = find(&t, n).unwrap();
                let worn = inked(&own, &a);
                assert_eq!(worn.lines().count(), own.lines().count());
                assert!(worn.contains(&format!("\nchannel_mode_fg = \"{}\"\n", a.written_ink)), "{name} {n}");
            }
            let of = |key: &str| {
                own.lines()
                    .find_map(|l| l.strip_prefix(&format!("{key} = \"")))
                    .unwrap()
                    .trim_end_matches('"')
                    .to_string()
            };
            let ground = t["roles"]["terminal"].as_str().unwrap();
            for key in ["text_fg", "dimmed_text_fg", "input_text_fg", "result_name_fg", "result_line_number_fg"] {
                assert!(contrast(&of(key), ground) >= 4.5, "{name} {key}");
            }
            assert!(contrast(&of("selection_fg"), &of("selection_bg")) >= 4.5, "{name}");
            assert!(contrast(&of("border_fg"), ground) >= 3.0, "{name}: words in the frames");
        }
    }
    #[test]
    fn a_theme_that_was_edited_by_hand_is_no_crash() {
        let mut t = theme("dark");
        for odd in ["#fff", "red", "", "#ü1"] {
            t["accents"][0] = odd.into();
            t["roles"]["ground"] = odd.into();
            let a = find(&t, "pink").unwrap();
            adwaita(&t, &t, &a.name);
            ghostty(&t, &a);
        }
    }
    #[test]
    fn lazygit_is_told_of_two_files_that_are_there() {
        let dir = std::env::temp_dir().join(format!("watari-lazygit-{}", std::process::id()));
        assert_eq!(lazygit(&dir), None);
        write(&dir.join("lazygit/config.yml"), "gui: {}\n").unwrap();
        let files = lazygit(&dir).unwrap();
        assert_eq!(files.split(',').filter(|f| Path::new(f).is_file()).count(), 2);
        fs::remove_dir_all(&dir).unwrap();
    }
}
