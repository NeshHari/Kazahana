//! `watari doctor`: what is missing or wrong on this machine, and how to put it
//! right. Each line of LOOKS is one check. It changes nothing.

use crate::util::*;
use crate::wm::{ALL, Hyprland, Niri, Xmonad};
use crate::{bridge, commands, pointer, theme};
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Fine, perhaps with something worth knowing, or what is wrong and how to mend it.
type Found = Result<String, (String, String)>;

struct Look {
    what: &'static str,
    /// Whether the desktop needs it to work at all.
    must: bool,
    how: fn() -> Found,
}

/// Programs, what they are for, and the step of setup.sh that installs them.
const PROGRAMS: [(&str, &str, &str); 24] = [
    ("grim", "the picture held between two desktops, and screenshots", "packages"),
    ("wlr-randr", "the scale of xmonad's screens", "packages"),
    ("wl-paste", "the clipboard's history", "packages"),
    ("cliphist", "the clipboard's history", "packages"),
    ("kanshi", "plugging screens in and out", "packages"),
    ("swayidle", "locking before the machine sleeps", "packages"),
    ("wlopm", "turning the screens off when nobody is there", "packages"),
    ("notify-send", "Watari's errors after a key press", "packages"),
    ("dconf", "the theme in GTK programs", "packages"),
    ("qt6ct", "the theme in Qt programs", "packages"),
    ("ghostty", "terminals", "packages"),
    ("fish", "the shell in terminals, with a prompt in the theme's colours", "packages"),
    ("fd", "finding files", "packages"),
    ("curl", "the weather, currencies and song covers", "packages"),
    ("wf-recorder", "recording the screen", "packages"),
    ("ffmpeg", "recordings, and smaller videos", "packages"),
    ("tesseract", "the words in a screenshot", "packages"),
    ("pdftoppm", "previews of PDFs", "packages"),
    ("pactl", "the volume of each program", "packages"),
    ("nmcli", "Wi-Fi in the island", "packages"),
    ("brightnessctl", "the brightness of a laptop's screen", "packages"),
    ("gammastep", "warmer colours in the evening", "packages"),
    ("utakata", "the scratchpad", "utakata"),
    ("rokoku", "the clock that counts", "rokoku"),
];

const LOOKS: &[Look] = &[
    Look { what: "the folder for the session's files", must: true, how: runtime_dir },
    Look { what: "saving settings", must: true, how: writable },
    Look { what: "disk space", must: false, how: room },
    Look { what: "desktops", must: true, how: desktops },
    Look { what: "xmonad", must: false, how: xmonad },
    Look { what: "Quickshell", must: true, how: || has("qs", "the island: bar, launcher, notices") },
    Look { what: "Quickshell and Qt", must: false, how: shell_qt },
    Look { what: "links in your home folder", must: true, how: links },
    Look { what: "the version", must: false, how: crate::update::doctor },
    Look { what: "programs", must: false, how: programs },
    Look { what: "parts of your own", must: false, how: parts },
    Look { what: "the session bus (notices, players, themes)", must: false, how: bus },
    Look { what: "the session", must: false, how: session },
    Look { what: "moving between desktops", must: false, how: way },
    Look { what: "the island", must: false, how: island },
    Look { what: "widgets and panels of your own", must: false, how: own },
    Look { what: "the theme", must: true, how: theme_files },
    Look {
        what: "the keyboard layout",
        must: false,
        how: || crate::keyboard::said().map_err(|e| (e, crate::keyboard::SET.into())),
    },
    Look {
        what: "Hyper (Caps Lock held)",
        must: false,
        how: || crate::hyper::said().map_err(|e| (e, "Leave it so, or take that setting away and log in again".into())),
    },
    Look { what: "the pointer", must: false, how: pointer_theme },
    Look { what: "fonts", must: false, how: fonts },
    Look { what: "GTK programs", must: false, how: gtk },
    Look { what: "the browser", must: false, how: browser },
    Look { what: "sound", must: false, how: sound },
    Look { what: "portals (sharing the screen, choosing files)", must: false, how: portals },
    Look { what: "room to spare", must: false, how: || Ok(crate::yutori::said()) },
    Look { what: "who comes first at the processors", must: false, how: || Ok(crate::first::said()) },
    Look { what: "the graphics card", must: false, how: card },
];

pub fn run(args: &[&str]) -> Result<(), String> {
    if !args.is_empty() {
        return Err(commands::misused());
    }
    let mut wrong = (0, 0);
    let screen = wide(1);
    for l in LOOKS {
        match (l.how)() {
            Ok(word) => {
                println!(
                    "{}",
                    lay(&format!("✓ {}{}{word}", l.what, if word.is_empty() { "" } else { ": " }), screen, 2)
                )
            }
            Err((what, mend)) => {
                if l.must {
                    wrong.0 += 1
                } else {
                    wrong.1 += 1
                }
                let line = format!("{} {}: {what}", if l.must { "✗" } else { "!" }, l.what);
                println!("{}\n    {}", lay(&line, screen, 2), to_do(&mend, screen));
            }
        }
    }
    match wrong {
        (0, 0) => println!("\nAll is well."),
        (0, n) => println!("\nThe desktop works, but {n} of these could be better: see the lines with !"),
        (n, _) => return Err(format!("the desktop needs {n} of these to be put right first: see the lines with ✗")),
    }
    Ok(())
}

/// What to do, below a line of the doctor. A command stays whole, so that it can be copied: it is what follows the first
/// ": ", or all of a text that begins with a small letter or a "/".
fn to_do(mend: &str, screen: Option<usize>) -> String {
    let Some(room) = screen.map(|s| s - 4) else { return mend.into() };
    if mend.chars().count() <= room || !mend.starts_with(char::is_uppercase) {
        return mend.into();
    }
    match mend.split_once(": ") {
        Some((why, command)) => format!("{}:\n      {command}", lay(why, Some(room - 1), 0).replace('\n', "\n    ")),
        None => lay(mend, Some(room), 0).replace('\n', "\n    "),
    }
}
fn wrong(what: impl Into<String>, mend: impl Into<String>) -> Found {
    Err((what.into(), mend.into()))
}
fn has(program: &str, what_for: &str) -> Found {
    if found(program) {
        Ok(String::new())
    } else {
        wrong(format!("{program} is not installed. It is for {what_for}"), setup("packages"))
    }
}
/// The output of a program, if it succeeds.
fn said(program: &str, args: &[&str]) -> Option<String> {
    // A program that hangs may be the very reason for asking the doctor.
    answer(Command::new(program).args(args), b"", patience(3000))
        .ok()
        .map(|s| String::from_utf8_lossy(&s).trim().to_string())
}

fn runtime_dir() -> Found {
    let dir = runtime();
    if var("XDG_RUNTIME_DIR").is_none() {
        return wrong("XDG_RUNTIME_DIR is not set", "Log in on the login screen or a text console, not with su");
    }
    if let Err(e) = probe(&dir) {
        return wrong(e, "Log out and in again");
    }
    // The sockets in there control the whole session.
    match fs::metadata(&dir) {
        Ok(m) if m.uid() != unsafe { libc::getuid() } || m.mode() & 0o077 != 0 => wrong(
            format!("other users can open {}", dir.display()),
            format!("chmod 700 {}", for_shell(&dir.display().to_string())),
        ),
        _ => Ok(String::new()),
    }
}
/// Whether files can be written there. It writes 8 KB, since even a full disk takes an empty file.
fn probe(dir: &Path) -> Result<(), String> {
    // The nearest folder that exists: the rest is made when it is needed.
    let dir = dir.ancestors().find(|d| d.is_dir()).unwrap_or(Path::new("/"));
    let file = dir.join(format!(".watari-doctor-{}", std::process::id()));
    let done = fs::write(&file, [0x20; 8192]).map_err(|e| about(dir, &e));
    let _ = fs::remove_file(&file);
    done
}
fn writable() -> Found {
    for dir in [config(), state().join("xw"), cache()] {
        if let Err(what) = probe(&dir) {
            let mend = match what {
                ref w if w.contains("full") => format!("To see what fills it: du -xh --max-depth=2 {} | sort -h | tail -n 20", for_shell(&home().display().to_string())),
                ref w if w.contains("only be read") => "Restart the machine, so that the disk is checked. To see the reason: sudo dmesg | grep -i -e error -e read-only".into(),
                _ => format!("To make it yours again: sudo chown -R \"$USER\" {}", for_shell(&dir.display().to_string())),
            };
            return wrong(format!("your changes cannot be saved. {what}"), mend);
        }
    }
    Ok(String::new())
}
fn room() -> Found {
    let at = std::ffi::CString::new(home().as_os_str().as_encoded_bytes()).unwrap_or_default();
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(at.as_ptr(), &mut s) } != 0 {
        return Ok("unknown".into());
    }
    #[allow(clippy::unnecessary_cast)]
    room_of(s.f_bavail as u64 * s.f_frsize as u64)
}
fn room_of(free: u64) -> Found {
    let mb = free / 1_000_000;
    if mb < 500 {
        wrong(
            format!("only {mb} MB are free, and soon nothing can be saved"),
            "Often it is old packages that pacman has kept. To delete them: sudo pacman -Sc",
        )
    } else {
        Ok(if mb < 1_000_000 { format!("{} GB free", mb / 1000) } else { "plenty".into() })
    }
}
fn parts() -> Found {
    let gone: Vec<String> =
        crate::parts::lost().iter().map(|(n, p)| format!("\"{n}\" starts {p}, which is not there")).collect();
    if gone.is_empty() {
        Ok(String::new())
    } else {
        wrong(gone.join("; "), "Install it, or give its full path in ~/.config/watari/parts. Then log in again")
    }
}
fn bus() -> Found {
    let said = var("DBUS_SESSION_BUS_ADDRESS").unwrap_or_default();
    // "unix:path=/run/user/1000/bus,guid=…". An address without a path cannot be checked here.
    let path = said.split([':', ',', ';']).find_map(|p| p.strip_prefix("path=")).map(PathBuf::from);
    if path.is_none() && !said.is_empty() {
        return Ok(String::new());
    }
    match UnixStream::connect(path.unwrap_or_else(|| runtime().join("bus"))) {
        Ok(_) => Ok(String::new()),
        Err(_) if systemd() => wrong(
            "it is not running, so programs cannot reach each other",
            "systemctl --user start dbus.socket   then log in again",
        ),
        Err(_) => wrong(
            "it is not running, so programs cannot reach each other",
            "Without systemd, start the session with: dbus-run-session watari run",
        ),
    }
}
fn systemd() -> bool {
    said("systemctl", &["--user", "show-environment"]).is_some()
}
fn sound() -> Found {
    if UnixStream::connect(runtime().join("pulse/native")).is_ok() {
        return Ok(String::new());
    }
    if !found("pipewire") {
        return wrong("PipeWire is not installed, so there is no sound", setup("packages"));
    }
    let mend = if systemd() {
        "systemctl --user enable --now pipewire.socket pipewire-pulse.socket wireplumber"
    } else {
        "Without systemd, let Watari start it. In ~/.config/watari/parts, a line for each: pipewire = pipewire, sound = pipewire-pulse, speakers = wireplumber"
    };
    wrong("PipeWire is installed but not running, so there is no sound", mend)
}
fn desktops() -> Found {
    // After a partial update a program may be installed and not start.
    for wm in [Niri, Hyprland].into_iter().filter(|w| w.installed()) {
        let command = wm.command();
        if let [program] = &command[..]
            && let Some(why) = broken(program)
        {
            return wrong(
                format!("{} is installed but does not start: {why}", wm.name()),
                "Update the whole system, not single packages: sudo pacman -Syu",
            );
        }
    }
    let here: Vec<&str> = ALL.iter().filter(|w| w.installed()).map(|w| w.name()).collect();
    let gone: Vec<&str> = ALL.iter().filter(|w| !w.installed()).map(|w| w.name()).collect();
    match (here.is_empty(), gone.is_empty()) {
        (true, _) => wrong("none of xmonad, niri and Hyprland is installed", setup("packages minato xmonad")),
        (_, true) => Ok(here.join(", ")),
        _ => Ok(format!("{} ({} not installed)", here.join(", "), gone.join(" and "))),
    }
}
/// The error of a program that cannot even print its version.
fn broken(program: &str) -> Option<String> {
    match answer(Command::new(program).arg("--version"), b"", patience(5000)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Some(e.to_string()),
        _ => None,
    }
}
fn xmonad() -> Found {
    both(Xmonad.installed(), found("xmonad") || home().join(".local/bin/xmonad").exists())
}
fn both(minato: bool, xmonad: bool) -> Found {
    match (minato, xmonad) {
        (true, true) => Ok(String::new()),
        (true, false) => wrong("Minato is installed but xmonad is not, so no window would appear", setup("xmonad")),
        (false, true) => wrong("xmonad is installed but Minato, which it runs on, is not", setup("minato")),
        (false, false) => Ok("not installed, so not checked".into()),
    }
}
/// Quickshell uses parts of Qt that change with every version, so it has to be rebuilt after each Qt update.
fn shell_qt() -> Found {
    match said("qs", &["--version", "--verbose"]) {
        Some(answer) => shell_qt_said(&answer),
        None if !found("qs") => Ok("not installed, so not checked".into()),
        None => wrong(
            format!("Quickshell does not start: {}", broken("qs").unwrap_or_else(|| "it does not say why".into())),
            "Update the whole system, not single packages: sudo pacman -Syu",
        ),
    }
}
/// "Qt: 6.12.1 (built against 6.12.0)", or "Qt: 6.12.1" where they are the same.
fn shell_qt_said(answer: &str) -> Found {
    let Some(qt) = answer.lines().find_map(|l| l.trim().strip_prefix("Qt: ")) else {
        return Ok("it does not say which Qt it was built for".into());
    };
    match qt.split_once(" (built against ").map(|(now, was)| (now.trim(), was.trim_end_matches(')'))) {
        Some((now, was)) if now != was => wrong(
            format!("Quickshell was built for Qt {was} and this machine has {now}, so the island may crash"),
            setup("quickshell"),
        ),
        Some((now, _)) => Ok(format!("Qt {now}")),
        None => Ok(format!("Qt {}", qt.trim())),
    }
}
fn links() -> Found {
    let all: Vec<PathBuf> = linked(crate::without::out)
        .into_iter()
        .map(|f| config().join(f))
        .chain([home().join("scripts/shell.sh"), home().join("wallpapers")])
        .collect();
    let gone: Vec<String> = missing(&all).iter().map(|p| short(p)).collect();
    if gone.is_empty() { Ok(String::new()) } else { wrong(format!("missing: {}", gone.join(", ")), setup("dotfiles")) }
}
/// One link of each folder of settings. The setup links none for a desktop that is left out.
fn linked(out: impl Fn(&str) -> bool) -> Vec<&'static str> {
    [
        ("", "quickshell/island/shell.qml"),
        ("", "ghostty/config"),
        ("niri", "niri/config.kdl"),
        ("hyprland", "hypr/hyprland.lua"),
        ("", "river/init"),
        ("xmonad", "xmonad/xmonad.hs"),
    ]
    .into_iter()
    .filter(|(desktop, _)| desktop.is_empty() || !out(desktop))
    .map(|(_, file)| file)
    .collect()
}
fn missing(all: &[PathBuf]) -> Vec<&PathBuf> {
    all.iter().filter(|p| !p.exists()).collect()
}
fn short(p: &Path) -> String {
    p.strip_prefix(home()).map_or_else(|_| p.display().to_string(), |p| format!("~/{}", p.display()))
}
fn programs() -> Found {
    let gone: Vec<_> = PROGRAMS
        .iter()
        .filter(|(p, ..)| {
            !found(p)
                && !(matches!(*p, "utakata" | "rokoku") && crate::without::out(p))
                && !(*p == "cliphist" && crate::without::out("clipboard-history"))
        })
        .collect();
    let mut steps: Vec<&str> = gone.iter().map(|g| g.2).collect();
    steps.dedup();
    let gone: Vec<String> = gone.iter().map(|(p, what, _)| format!("{p} ({what})")).collect();
    if gone.is_empty() {
        Ok(String::new())
    } else {
        wrong(format!("not installed: {}", gone.join(", ")), setup(&steps.join(" ")))
    }
}
fn way() -> Found {
    crate::seat::look().map_err(|why| (format!("\"watari seat\" could not take the graphics card and the keyboards ({why}). So each desktop takes them by itself, and the screen is dark for a moment between two of them"), "Log out everywhere, then log in once, at the machine itself".into()))
}
fn session() -> Found {
    if crate::session::ask("status").is_ok() {
        return Ok(bridge::here().map(|h| h.0.name().to_string()).unwrap_or_default());
    }
    match bridge::here() {
        Some((wm, _)) => wrong(
            format!("{} was not started by Watari, so \"watari to\" cannot leave it", wm.name()),
            "Log out, then choose Kazahana on the login screen, or run \"watari run\" on a text console",
        ),
        None => Ok("not running".into()),
    }
}
fn island() -> Found {
    if bridge::here().is_none() || !found("qs") {
        return Ok("no desktop is running, or Quickshell is not installed, so not checked".into());
    }
    if said("qs", &["ipc", "-c", "island", "call", "island", "panel"]).is_some() {
        return Ok(String::new());
    }
    let log = state().join("island.log");
    match (complaint(&fs::read_to_string(&log).unwrap_or_default()), runs("island")) {
        (Some(e), _) => wrong(format!("it cannot be loaded: {e}"), format!("The whole log is in {}", short(&log))),
        (None, true) => wrong("it runs but does not answer", "End it, and it starts again: pkill -f 'qs -c island'"),
        (None, false) => {
            wrong("it is not running", format!("Start it: ~/scripts/shell.sh &   Its log is in {}", short(&log)))
        }
    }
}
/// Why the island's files could not be loaded. Other errors in the log, such as no sound or no
/// network, do not stop it.
fn complaint(log: &str) -> Option<&str> {
    let mut lines = log.lines().map(str::trim).skip_while(|l| !l.contains("Failed to load configuration"));
    let first = lines.next()?;
    Some(
        lines.find(|l| l.contains("ERROR")).unwrap_or(first).trim_start_matches("ERROR").trim_start_matches([':', ' ']),
    )
}
/// Whether a Quickshell of this user runs with these files.
fn runs(files: &str) -> bool {
    let me = unsafe { libc::getuid() };
    let all =
        fs::read_dir("/proc").into_iter().flatten().flatten().filter(|p| p.metadata().is_ok_and(|m| m.uid() == me));
    all.filter_map(|p| fs::read(p.path().join("cmdline")).ok())
        .any(|c| c.split(|b| *b == 0).collect::<Vec<_>>().windows(2).any(|w| w == [b"-c" as &[u8], files.as_bytes()]))
}
fn own() -> Found {
    // Ask the island, which has tried to load them.
    match said("qs", &["ipc", "-c", "island", "call", "island", "own"]) {
        Some(answer) => own_said(&answer),
        None => Ok("the island does not answer, so not checked".into()),
    }
}
fn own_said(answer: &str) -> Found {
    let all: serde_json::Value = serde_json::from_str(answer).unwrap_or_default();
    let list = |key: &str| all[key].as_array().cloned().unwrap_or_default();
    let good: Vec<String> = list("good").iter().filter_map(|n| n.as_str().map(String::from)).collect();
    let bad: Vec<String> = list("wrong")
        .iter()
        .map(|w| format!("{} is left out: {}", w["name"].as_str().unwrap_or("?"), w["why"].as_str().unwrap_or("?")))
        .collect();
    match (good.is_empty(), bad.is_empty()) {
        (true, true) => Ok("none".into()),
        (_, true) => Ok(good.join(", ")),
        (none, _) => wrong(
            format!("{}{}", if none { String::new() } else { format!("{} loaded; ", good.join(", ")) }, bad.join("; ")),
            "Correct it in ~/.config/island/own, then load it again: qs ipc -c island call island again",
        ),
    }
}
fn theme_files() -> Found {
    let bad: Vec<&str> = theme::ALL.into_iter().filter(|t| crate::accent::chosen(&theme::data(t)).is_none()).collect();
    if bad.is_empty() {
        Ok(theme::now())
    } else {
        wrong(
            format!("the colours of {} cannot be read", bad.join(", ")),
            match repo() {
                Some(dir) => format!(
                    "python3 {} && {}",
                    for_shell(&dir.join("themes/build").display().to_string()),
                    setup("dotfiles")
                ),
                None => setup("dotfiles"),
            },
        )
    }
}
fn pointer_theme() -> Found {
    if pointer::there().is_some() {
        Ok(pointer::style().into())
    } else {
        wrong("its files are missing, so you see another one", format!("watari pointer {}", pointer::style()))
    }
}
fn fonts() -> Found {
    let Some(all) = said("fc-list", &[":", "family"]) else {
        return wrong("fc-list does not answer, so the fonts cannot be checked", setup("packages"));
    };
    let gone: Vec<&str> = ["Inter", "JetBrainsMono Nerd Font", "Material Symbols Rounded"]
        .into_iter()
        .filter(|f| !all.contains(f))
        .collect();
    if gone.is_empty() {
        Ok(String::new())
    } else {
        wrong(format!("not installed: {}. So letters or symbols look wrong", gone.join(", ")), setup("packages fonts"))
    }
}
fn gtk() -> Found {
    let dirs = var("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let own = var("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".local/share"));
    let all: Vec<PathBuf> = std::env::split_paths(&dirs).chain([own]).collect();
    // The light theme and the dark one.
    let there = ["adw-gtk3", "adw-gtk3-dark"]
        .iter()
        .all(|t| all.iter().any(|d| d.join("themes").join(t).join("gtk-3.0/gtk.css").is_file()));
    if there {
        Ok(String::new())
    } else {
        wrong("the theme adw-gtk3 is not installed, so GTK 3 programs keep their own colours", setup("packages"))
    }
}
fn browser() -> Found {
    crate::browser::chosen().map_or_else(
        || {
            wrong(
                "none is installed, so Super+B and links open nothing",
                "Any will do, for example: sudo pacman -S firefox",
            )
        },
        Ok,
    )
}
fn portals() -> Found {
    if !systemd() {
        return Ok("no systemd here, so not checked".into());
    }
    match said("systemctl", &["--user", "is-failed", "xdg-desktop-portal.service"]) {
        Some(_) => wrong("the portal ended with an error", "systemctl --user restart xdg-desktop-portal"),
        None => Ok(String::new()),
    }
}
fn card() -> Found {
    let all: Vec<PathBuf> = fs::read_dir("/dev/dri")
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.display().to_string().contains("/card"))
        .collect();
    if all.is_empty() {
        return wrong(
            "none found in /dev/dri, so no desktop can use a screen",
            "Check that the driver for your card is loaded. In a virtual machine, check its display settings too",
        );
    }
    let open = |p: &PathBuf| fs::OpenOptions::new().read(true).write(true).open(p).is_ok();
    if let Some(wrong) = nvidia(Path::new("/sys")) {
        return Err(wrong);
    }
    if !all.iter().any(open) {
        wrong(
            "you have no access to it, so the screen is dark for a moment between two desktops",
            "Log in at the machine itself, not over the network",
        )
    } else if crate::without::out("xmonad") {
        // Hyprland and niri use every card.
        Ok(String::new())
    } else {
        // it may be a name that stays the same after a restart, as in /dev/dri/by-path
        let chosen = var("MINATO_CARD").map(|c| fs::canonicalize(&c).map_or(c, |p| p.display().to_string()));
        other_screens(Path::new("/sys"), chosen.as_deref())
    }
}

/// Minato tries the boot card first, then the others by name, until one has a screen.
fn other_screens(sys: &Path, chosen: Option<&str>) -> Found {
    let drm = sys.join("class/drm");
    let mut screens = vec![];
    for e in fs::read_dir(&drm).into_iter().flatten().flatten() {
        let name = e.file_name();
        let Some((card, plug)) = name.to_str().and_then(|s| s.split_once('-')) else { continue };
        if !card.strip_prefix("card").is_some_and(|n| n.parse::<u32>().is_ok()) {
            continue;
        }
        if fs::read_to_string(e.path().join("status")).is_ok_and(|s| s.trim() == "connected") {
            let boot = fs::read_to_string(drm.join(card).join("device/boot_vga")).is_ok_and(|s| s.trim() == "1");
            screens.push((!boot, format!("/dev/dri/{card}"), plug.to_string()));
        }
    }
    screens.sort();
    let Some((_, first, _)) = screens.first() else { return Ok(String::new()) };
    let here = chosen.unwrap_or(first);
    let mut there = screens.iter().filter(|(_, card, _)| card != here).peekable();
    let Some((_, other, _)) = there.peek().copied() else { return Ok(String::new()) };
    let dark = there.map(|(_, card, plug)| format!("{plug} on {card}")).collect::<Vec<_>>().join(", ");
    wrong(
        format!("Minato drives one card. With {here} these screens stay dark: {dark}"),
        format!("To try another card from a text console: MINATO_CARD={other} watari run xmonad"),
    )
}

/// An NVIDIA card without NVIDIA's own driver, or without its mode setting: with both, its device
/// has a "drm" folder. setup.sh checks the same way, and says which package is for which card.
fn nvidia(sys: &Path) -> Option<(String, String)> {
    let read = |p: &Path| fs::read_to_string(p).unwrap_or_default();
    let cards = fs::read_dir(sys.join("bus/pci/devices")).into_iter().flatten().flatten().map(|e| e.path());
    let mut cards =
        cards.filter(|c| read(&c.join("class")).starts_with("0x03") && read(&c.join("vendor")).trim() == "0x10de");
    let loaded = sys.join("module/nvidia_drm").is_dir();
    let bare = cards.find(|c| !loaded || !c.join("drm").is_dir())?;
    let by = fs::read_link(bare.join("driver")).ok().and_then(|d| Some(d.file_name()?.to_string_lossy().into_owned()));
    let what = match by.as_deref() {
        Some("nvidia") => "NVIDIA's driver runs without mode setting, so no desktop starts on this card".into(),
        Some(other) => format!("the NVIDIA card runs with {other}, not with NVIDIA's own driver"),
        None => "there is no driver for the NVIDIA card".into(),
    };
    Some((what, "https://wiki.archlinux.org/title/NVIDIA says which package your card needs, and how to turn on mode setting. Then restart the machine".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_settings_of_a_desktop_that_is_left_out_are_not_missed() {
        assert_eq!(linked(|_| false).len(), 6);
        let left = linked(|part| part == "xmonad");
        assert!(!left.contains(&"xmonad/xmonad.hs") && left.contains(&"niri/config.kdl") && left.len() == 5);
    }
    #[test]
    fn what_to_do_fits_and_a_command_stays_whole() {
        let (short, long) = ("Log in again", "Log out, then choose Kazahana on the login screen, or start it");
        assert_eq!(to_do(long, None), long);
        assert_eq!(to_do(short, Some(40)), short);
        assert!(to_do(long, Some(40)).lines().all(|l| l.len() <= 40) && to_do(long, Some(40)).lines().count() == 2);
        let command = "/a folder/setup.sh packages fonts dotfiles utakata";
        assert_eq!(to_do(command, Some(40)), command);
        assert_eq!(to_do(&format!("So it goes: {command}"), Some(40)), format!("So it goes:\n      {command}"));
    }
    #[test]
    fn minato_drives_the_screens_of_one_card() {
        let sys = std::env::temp_dir().join(format!("watari-screens-{}", std::process::id()));
        let _ = fs::remove_dir_all(&sys);
        let drm = sys.join("class/drm");
        let plug = |name: &str, state: &str| {
            fs::create_dir_all(drm.join(name)).unwrap();
            fs::write(drm.join(name).join("status"), state).unwrap();
        };
        assert!(other_screens(&sys, None).is_ok());
        plug("card1-eDP-1", "connected\n");
        plug("card1-DP-1", "connected\n");
        plug("card10-HDMI-A-1", "disconnected\n");
        assert!(other_screens(&sys, None).is_ok());
        plug("card10-HDMI-A-1", "connected\n");
        let first = other_screens(&sys, None).unwrap_err();
        assert!(first.0.ends_with("HDMI-A-1 on /dev/dri/card10"));
        assert!(first.1.ends_with("MINATO_CARD=/dev/dri/card10 watari run xmonad"));
        fs::create_dir_all(drm.join("card10/device")).unwrap();
        fs::write(drm.join("card10/device/boot_vga"), "1\n").unwrap();
        let (what, mend) = other_screens(&sys, None).unwrap_err();
        assert!(what.ends_with("DP-1 on /dev/dri/card1, eDP-1 on /dev/dri/card1"));
        assert!(mend.ends_with("MINATO_CARD=/dev/dri/card1 watari run xmonad"));
        assert_eq!(other_screens(&sys, Some("/dev/dri/card1")).unwrap_err(), first);
        plug("card10-HDMI-A-1", "disconnected\n");
        assert!(other_screens(&sys, None).is_ok());
        assert!(other_screens(&sys, Some("/dev/dri/card10")).is_err());
        fs::remove_dir_all(&sys).unwrap();
    }
    #[test]
    fn a_card_of_nvidia_wants_its_driver() {
        let sys = std::env::temp_dir().join(format!("watari-sys-{}", std::process::id()));
        let _ = fs::remove_dir_all(&sys);
        let card = |at: &str, class: &str, vendor: &str| {
            let d = sys.join("bus/pci/devices").join(at);
            fs::create_dir_all(&d).unwrap();
            fs::write(d.join("class"), format!("{class}\n")).unwrap();
            fs::write(d.join("vendor"), format!("{vendor}\n")).unwrap();
            d
        };
        assert_eq!(nvidia(&sys), None);
        card("0000:00:02.0", "0x030000", "0x8086");
        card("0000:01:00.1", "0x040300", "0x10de"); // the sound on a card
        assert_eq!(nvidia(&sys), None);
        let one = card("0000:01:00.0", "0x030200", "0x10de");
        assert!(nvidia(&sys).unwrap().0.contains("no driver"));
        std::os::unix::fs::symlink("../../../bus/pci/drivers/nouveau", one.join("driver")).unwrap();
        fs::create_dir_all(one.join("drm/card1")).unwrap();
        assert!(nvidia(&sys).unwrap().0.contains("nouveau"));
        fs::remove_file(one.join("driver")).unwrap();
        std::os::unix::fs::symlink("../../../bus/pci/drivers/nvidia", one.join("driver")).unwrap();
        fs::create_dir_all(sys.join("module/nvidia_drm")).unwrap();
        assert_eq!(nvidia(&sys), None);
        fs::remove_dir_all(one.join("drm")).unwrap();
        assert!(nvidia(&sys).unwrap().0.contains("mode setting"));
        fs::remove_dir_all(&sys).unwrap();
    }
    #[test]
    fn what_is_wrong_comes_with_a_way_to_mend_it() {
        let (what, mend) = has("a-program-nobody-has", "nothing").unwrap_err();
        assert!(what.contains("a-program-nobody-has") && mend.contains("setup.sh"));
        assert!(has("sh", "everything").is_ok());
    }
    #[test]
    fn it_looks_without_a_desktop_too() {
        // Every look has an answer in words, whatever there is on this machine.
        for l in LOOKS {
            if let Err((what, mend)) = (l.how)() {
                assert!(!what.is_empty() && !mend.is_empty(), "{}", l.what);
            }
        }
    }
    #[test]
    fn xmonad_needs_minato_and_the_other_way() {
        assert!(both(true, true).is_ok() && both(false, false).is_ok());
        assert!(both(true, false).unwrap_err().1.ends_with(&setup("xmonad")));
        assert!(both(false, true).unwrap_err().1.ends_with(&setup("minato")));
    }
    #[test]
    fn of_ones_own_it_says_which_and_why_not() {
        assert_eq!(own_said(r#"{"good":[],"wrong":[]}"#).unwrap(), "none");
        assert_eq!(own_said(r#"{"good":["dice","tides"],"wrong":[]}"#).unwrap(), "dice, tides");
        assert_eq!(
            own_said(r#"{"good":["tides"],"wrong":[{"name":"storm","why":"no"}]}"#).unwrap_err().0,
            "tides loaded; storm is left out: no"
        );
    }
    #[test]
    fn a_shell_for_another_qt_is_found() {
        let of = |qt: &str| shell_qt_said(&format!("===== Version Information =====\nQuickshell: 0.3.2\n{qt}\n"));
        let (what, mend) = of("Qt: 6.12.1 (built against 6.12.0)").unwrap_err();
        assert!(what.contains("for Qt 6.12.0") && what.contains("has 6.12.1") && mend.ends_with(&setup("quickshell")));
        assert_eq!(of("Qt: 6.12.1 (built against 6.12.1)").unwrap(), "Qt 6.12.1");
        assert_eq!(of("Qt: 6.12.1").unwrap(), "Qt 6.12.1");
        assert!(of("").is_ok());
    }
    #[test]
    fn little_room_is_said_before_there_is_none() {
        assert!(room_of(499_000_000).unwrap_err().0.contains("499 MB"));
        assert_eq!(room_of(12_400_000_000).unwrap(), "12 GB free");
    }
    #[test]
    fn a_place_nobody_may_write_to_is_named() {
        if unsafe { libc::getuid() } != 0 {
            assert!(probe(Path::new("/proc/nothing/here")).unwrap_err().contains("/proc"));
        }
        let dir = std::env::temp_dir();
        assert_eq!(probe(&dir.join("not/there/yet")), Ok(()));
        assert!(!dir.join(format!(".watari-doctor-{}", std::process::id())).exists());
    }
    #[test]
    fn a_program_that_is_there_and_does_not_start() {
        assert_eq!(broken("true"), None);
        assert_eq!(broken("false").as_deref(), Some("exit status: 1"));
        assert_eq!(broken("a-program-nobody-has"), None, "that is said elsewhere");
    }
    #[test]
    fn of_the_islands_errors_only_those_that_stop_it() {
        assert_eq!(
            complaint(
                "  INFO: Launching\n ERROR quickshell.service.pipewire.loop: Failed to connect\n  INFO: Configuration Loaded\n"
            ),
            None
        );
        assert_eq!(
            complaint(
                "ERROR quickshell.network: none\n ERROR: Failed to load configuration\n ERROR:   caused by @Bar.qml[3:1]: Expected token\n"
            ),
            Some("caused by @Bar.qml[3:1]: Expected token")
        );
        assert_eq!(complaint("ERROR: Failed to load configuration"), Some("Failed to load configuration"));
    }
    #[test]
    fn only_what_is_gone_is_named() {
        let all = [PathBuf::from("/"), PathBuf::from("/nowhere/at/all")];
        assert_eq!(missing(&all), [&all[1]]);
        assert_eq!(short(&home().join("x/y")), "~/x/y");
    }
}
