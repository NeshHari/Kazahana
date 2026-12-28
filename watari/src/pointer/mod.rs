//! `watari pointer`: chooses one of the desktop's pointers and applies it everywhere at once.
//! draw.rs draws them.
//!
//! A pointer theme is drawn for one style, one theme and one accent, and is named after the
//! three: `xw-pointer-drop-ukiyo-peach`. Another choice has another name, so everything that is
//! told the name knows that it has to load a new one:
//!
//! - xmonad tells Minato, niri reads pointer.kdl, and Hyprland gets a command. The pointers that
//!   they draw themselves change at once: over the desktop, the island, and every program that
//!   only names the shape it wants (cursor-shape-v1).
//! - GTK, and programs that ask the settings portal, hear of it through gsettings.
//! - Programs that start later find it by XCURSOR_THEME. The variables of a running program
//!   cannot be changed, so that one always says `xw-pointer`, a link to the current theme. niri
//!   would set the long name, so pointer.kdl sets this one for its programs. An X11 program that
//!   is already running keeps the shapes it has loaded.
//!
//! Drawing one takes a few milliseconds, so it is done when needed. The fifth pointer, "yours",
//! is the one you had before (yours.rs). It keeps its own name, the link leads to where it is
//! installed, and none of its files are changed.
//!
//! `watari pointer finish` runs afterwards as a separate process and draws what nobody has to
//! wait for: the animated waiting pointers, and the pictures that the island shows
//! (look-NAME.png). If another pointer was chosen meanwhile, it gives up, so going quickly
//! through the accents finishes only the last one.
//!
//! The state file `xw/pointer` has five lines: the name; the style; "all" once that process is
//! done; our theme that has the island's pictures (for "yours", the arrow in the current
//! colours); and the name of your own pointer, if there is one.

pub mod draw;
mod yours;

use crate::accent::Accent;
use crate::util::{alone, config, home, let_go, mute, state, var, write};
use crate::wm::{Env, Hyprland, Niri, Wm, Xmonad};
use draw::{Colours, STYLES};
use serde_json::{Value, json};
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{fs, io};
pub use yours::size;
use yours::yours;

/// The size if nobody has set one.
const SIZE: &str = "24";
/// The fifth pointer, in the form of STYLES.
const YOURS: (&str, &str) = ("yours", "Yours");
/// The value of XCURSOR_THEME: a link to the current theme.
pub const NAME: &str = "xw-pointer";
/// Raise this when the drawings change, and every pointer is drawn again.
const DRAWN: u32 = 1;

pub fn run(args: &[&str]) -> Result<(), String> {
    match args {
        [] => println!("{}", style()),
        ["list"] => {
            let (now, of) = (style(), yours().map(|y| format!(", {}", y.name)).unwrap_or_default());
            styles().iter().for_each(|(id, label)| {
                println!(
                    "{} {id:<8} {label}{}",
                    if *id == now { "*" } else { " " },
                    if *id == YOURS.0 { &of } else { "" }
                )
            });
        }
        ["finish"] => now()?.finish()?,
        [way @ ("next" | "previous")] => set(|now| after(&styles(), now, *way == "next"))?,
        [name] if known(name).is_some() => set(|_| known(name).unwrap_or(STYLES[0].0))?,
        ["yours"] => {
            return Err(format!(
                "there is no pointer of your own: none was set before Kazahana, or it is no longer installed. Choose {}",
                STYLES.map(|s| s.0).join(", ")
            ));
        }
        [name] => {
            return Err(format!(
                "there is no pointer called \"{name}\". Choose {}",
                styles().iter().map(|s| s.0).collect::<Vec<_>>().join(", ")
            ));
        }
        _ => return Err(crate::commands::misused()),
    }
    Ok(())
}

/// The four, and your own if there is one.
fn styles() -> Vec<(&'static str, &'static str)> {
    STYLES.into_iter().chain(yours().map(|_| YOURS)).collect()
}
fn drawn(name: &str) -> Option<&'static str> {
    STYLES.iter().map(|s| s.0).find(|s| *s == name)
}
fn known(name: &str) -> Option<&'static str> {
    drawn(name).or_else(|| (name == YOURS.0 && yours().is_some()).then_some(YOURS.0))
}
fn after(all: &[(&'static str, &'static str)], now: &str, next: bool) -> &'static str {
    let at = all.iter().position(|s| s.0 == now).unwrap_or(0);
    all[(at + if next { 1 } else { all.len() - 1 }) % all.len()].0
}

fn file() -> PathBuf {
    state().join("xw/pointer")
}
fn icons() -> PathBuf {
    var("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".local/share")).join("icons")
}
/// XCURSOR_PATH, with our folder in front. niri (26.04) does not look there by itself. Once the
/// variable is set, programs look nowhere else, so it has the usual folders too.
pub fn path(was: Option<String>) -> String {
    let ours = icons().display().to_string();
    let usual = || {
        let dirs = var("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());
        let shared = dirs.split(':').filter(|d| !d.is_empty()).map(|d| format!("{}/icons", d.trim_end_matches('/')));
        std::iter::once(home().join(".icons").display().to_string())
            .chain(shared)
            .chain(["/usr/share/pixmaps".into()])
            .collect::<Vec<_>>()
            .join(":")
    };
    let rest = was.unwrap_or_else(usual);
    if rest.split(':').any(|d| d == ours) { rest } else { format!("{ours}:{rest}") }
}

/// The pointer chosen last. If none was chosen yet: the one the island remembers, else your own, so
/// that you keep it when you try this desktop, else the first.
pub fn style() -> &'static str {
    let said = fs::read_to_string(file()).unwrap_or_default();
    said.lines()
        .nth(1)
        .and_then(known)
        .or_else(|| known(crate::util::kept()["pointer"].as_str()?))
        .or_else(|| known(YOURS.0))
        .unwrap_or(STYLES[0].0)
}
/// Where the link leads, if there is a complete pointer.
pub fn there() -> Option<String> {
    let to = fs::read_link(icons().join(NAME)).ok()?;
    // An absolute path is somebody's own pointer.
    let good = if to.is_absolute() { yours::arrow(&to).is_some() } else { draw::whole(&icons().join(&to)) };
    good.then(|| to.display().to_string())
}

/// A pointer that is drawn and ready to be applied.
pub struct Worn {
    name: String,
    style: &'static str,
    /// Where the link leads.
    to: PathBuf,
    /// Our theme that has the island's pictures.
    drawn: String,
}
/// A theme and an accent, and the colours a pointer gets from them.
struct Look {
    theme: String,
    accent: Accent,
    colours: Colours,
}
fn look(theme: &str, data: &Value, accent: &Accent) -> Result<Look, String> {
    let rgb = |hex: Option<&str>| {
        let hex = hex.filter(|h| h.len() == 7)?;
        let part = |i: usize| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok();
        Some([part(1)?, part(3)?, part(5)?])
    };
    let of = |name: &str| rgb(data["colours"][name].as_str());
    let light = data["light"].as_bool().unwrap_or(false);
    // Always dark with a pale edge: in a light theme the text is the dark colour.
    let (ink, rim) = if light { ("text", "base") } else { ("base", "text") };
    let colours = || {
        Some(Colours {
            ink: of(ink)?,
            rim: of(rim)?,
            accent: rgb(Some(&accent.colour))?,
            companion: rgb(Some(&accent.companion))?,
            light,
        })
    };
    Ok(Look {
        theme: theme.into(),
        accent: accent.clone(),
        colours: colours().ok_or(format!("the theme {theme} has no colours for a pointer. Run themes/build"))?,
    })
}
impl Look {
    fn name(&self, style: &str) -> String {
        format!("{NAME}-{style}-{}-{}", self.theme, self.accent.name)
    }
    /// What it is drawn with. If the colours of a theme change, the stamp differs and it is drawn
    /// again.
    fn stamp(&self) -> String {
        let c = &self.colours;
        format!("{DRAWN} {:?} {:?} {:?} {:?} {}\n", c.ink, c.rim, c.accent, c.companion, c.light)
    }
    /// Draws one into a temporary folder, calls `then` with it, and deletes what is left. The
    /// waiting pointers are still pictures there.
    fn aside(&self, style: &str, then: impl FnOnce(&Path) -> io::Result<()>) -> Result<(), String> {
        let new = icons().join(format!(".{}-{}", self.name(style), std::process::id()));
        let _ = fs::remove_dir_all(&new);
        let made = fs::create_dir_all(icons())
            .and_then(|()| draw::begin(style, &self.colours, &new))
            .and_then(|()| then(&new));
        let _ = fs::remove_dir_all(&new);
        made.map_err(|e| format!("the pointer: {e}"))
    }
    /// Draws it, unless it is already there and complete.
    fn draw(&self, style: &str) -> Result<String, String> {
        let name = self.name(style);
        let to = icons().join(&name);
        // One with an empty file in it, such as after a power cut, is drawn again.
        if fs::read_to_string(to.join(".made")).is_ok_and(|s| s == self.stamp()) && draw::whole(&to) {
            // `old` goes by this time, and keeps the pointer that was used last.
            let _ = fs::File::options()
                .write(true)
                .open(to.join(".made"))
                .and_then(|f| f.set_modified(std::time::SystemTime::now()));
            return Ok(name);
        }
        // Drawn beside it first, so that no program finds a half-written one.
        self.aside(style, |new| {
            write(&new.join(".made"), &self.stamp())?;
            if to.exists() {
                fs::remove_dir_all(&to)?;
            }
            fs::rename(new, &to)
        })?;
        Ok(name)
    }
    fn worn(&self, style: &'static str) -> Result<Worn, String> {
        if let Some(own) = (style == YOURS.0).then(yours).flatten() {
            return Ok(Worn { name: own.name, style, to: own.dir, drawn: self.name(STYLES[0].0) });
        }
        let name = self.draw(drawn(style).unwrap_or(STYLES[0].0))?;
        Ok(Worn { style: style_of(&name).unwrap_or(style), to: name.clone().into(), drawn: name.clone(), name })
    }
    /// Draws the rest of the current pointer, and deletes those that are no longer used.
    fn finish(&self) -> Result<(), String> {
        let _alone = alone("pointer.lock")?;
        let said = || fs::read_to_string(file()).unwrap_or_default();
        let style = style();
        let ours = drawn(style);
        let name = self.name(ours.unwrap_or(STYLES[0].0));
        let still = || said().lines().nth(1) == Some(style) && said().lines().nth(3) == Some(&name);
        let to = icons().join(&name);
        if !still() || said().lines().nth(2) == Some("all") {
            return Ok(());
        }
        if ours.is_none() {
            self.draw(STYLES[0].0)?;
        } else if !to.join(".whole").exists() {
            draw::finish(style, &self.colours, &to)
                .and_then(|()| write(&to.join(".whole"), ""))
                .map_err(|e| format!("the pointer: {e}"))?;
            // Hyprland loads every shape when it is told the name, so it has the still ones. The
            // others load a shape when it is first shown.
            if let (true, Some((Hyprland, env))) = (still(), crate::bridge::here()) {
                let _ = Hyprland.ask(&env, &format!("setcursor {name} {}", size()));
            }
        }
        for (style, _) in STYLES {
            let picture = to.join(format!("look-{style}.png"));
            if !still() {
                return Ok(());
            }
            if !picture.exists() {
                self.aside(style, |new| small(&new.join("cursors/default"), &picture))?;
            }
        }
        // If its picture cannot be read, the pointer still works.
        if let Some(arrow) = yours().and_then(|y| yours::arrow(&y.dir)) {
            let _ = small(&arrow, &to.join(format!("look-{}.png", YOURS.0)));
        }
        let _turn = crate::accent::turn()?;
        if !still() {
            return Ok(());
        }
        write(&file(), &with_all(&said())).map_err(|e| e.to_string())?;
        for old in old(fs::read_dir(icons()).into_iter().flatten().flatten().map(|d| d.path()).collect(), &name) {
            let _ = fs::remove_dir_all(old);
        }
        Ok(())
    }
}
/// Starts `watari pointer finish` in the background.
pub fn finish() {
    if let Ok(me) = std::env::current_exe() {
        let _ = let_go(mute(Command::new(me).args(["pointer", "finish"])));
    }
}

/// Saves an arrow as a PNG for the island, unscaled in the middle of a square.
fn small(arrow: &Path, to: &Path) -> io::Result<()> {
    let wrong = |what: &str| io::Error::other(format!("{what} in {}", arrow.display()));
    let file = fs::read(arrow)?;
    let (w, dots) = picture(&file, 96).ok_or_else(|| wrong("no picture"))?;
    let there = |x: usize, y: usize| dots[(y * w + x) * 4 + 3] > 0;
    let (mut left, mut top, mut right, mut low) = (w, dots.len() / 4 / w, 0, 0);
    for y in 0..dots.len() / 4 / w {
        for x in (0..w).filter(|x| there(*x, y)) {
            (left, right, top, low) = (left.min(x), right.max(x + 1), top.min(y), low.max(y + 1));
        }
    }
    if right <= left {
        return Err(wrong("only an empty picture"));
    }
    let side = (right - left).max(low - top);
    let mut out = image::RgbaImage::new(side as u32, side as u32);
    for y in top..low {
        for x in left..right {
            let p = &dots[(y * w + x) * 4..][..4];
            let whole = |c: u8| (c as u32 * 255 / (p[3] as u32).max(1)).min(255) as u8;
            let at = ((x - left + (side - (right - left)) / 2) as u32, (y - top + (side - (low - top)) / 2) as u32);
            out.put_pixel(at.0, at.1, image::Rgba([whole(p[2]), whole(p[1]), whole(p[0]), p[3]]));
        }
    }
    let new = to.with_extension("new");
    out.save_with_format(&new, image::ImageFormat::Png).map_err(io::Error::other)?;
    fs::rename(new, to)
}
/// The first picture in an Xcursor file of the size nearest to `size`: its width, and its pixels
/// of four bytes each, blue first.
fn picture(file: &[u8], size: u32) -> Option<(usize, &[u8])> {
    let p = first(file, |s| s.abs_diff(size))?;
    Some((p.w, p.dots))
}
/// A picture in an Xcursor file. Its pixels are already multiplied by how solid they are.
struct Found<'a> {
    size: u32,
    w: usize,
    h: usize,
    /// The point of it that points.
    hot: (u32, u32),
    dots: &'a [u8],
}
/// The first one of the size that is the least `wrong`.
fn first(file: &[u8], wrong: impl Fn(u32) -> u32) -> Option<Found<'_>> {
    let word = |at: usize| Some(u32::from_le_bytes(file.get(at..at.checked_add(4)?)?.try_into().ok()?));
    if file.get(..4)? != b"Xcur" {
        return None;
    }
    let (head, count) = (word(4)? as usize, word(12)? as usize);
    let of = |i: usize| Some(head + i * 12).filter(|at| word(*at) == Some(0xfffd_0002));
    let at = (0..count.min(4096)).filter_map(of).min_by_key(|at| word(at + 4).map_or(u32::MAX, &wrong))?;
    let (size, at) = (word(at + 4)?, word(at + 8)? as usize);
    let (from, w, h) = (at.checked_add(word(at)? as usize)?, word(at + 16)? as usize, word(at + 20)? as usize);
    let dots = file.get(from..from.checked_add(w.checked_mul(h)?.checked_mul(4)?)?)?;
    (w > 0 && h > 0).then_some(Found { size, w, h, hot: (word(at + 24)?, word(at + 28)?), dots })
}

/// The arrow of the current pointer, as large as the desktops show it.
pub struct Arrow {
    picture: image::RgbaImage,
    hot: (f64, f64),
}
/// For a screen with this many pixels to one of the desktop's.
pub fn arrow(scale: f64) -> Option<Arrow> {
    let said = fs::read_to_string(file()).ok()?;
    let name = said.lines().next()?;
    let dir = if style_of(name).is_some() { icons().join(name) } else { yours()?.dir };
    Arrow::of(&fs::read(yours::arrow(&dir)?).ok()?, (size().parse::<f64>().ok()? * scale).round() as u32)
}
impl Arrow {
    /// As Minato does it (minato/src/arrows.rs): rather from a larger picture than from a smaller one.
    fn of(file: &[u8], px: u32) -> Option<Arrow> {
        let from = first(file, |s| if s >= px { s - px } else { (px - s).saturating_mul(2) })?;
        let k = px as f64 / from.size.max(1) as f64;
        let fit = |v: usize| ((v as f64 * k).round() as u32).clamp(1, 1024);
        let whole = image::RgbaImage::from_raw(from.w as u32, from.h as u32, from.dots.to_vec())?;
        let picture = image::imageops::resize(&whole, fit(from.w), fit(from.h), image::imageops::Triangle);
        Some(Arrow { picture, hot: ((from.hot.0 as f64 * k).round(), (from.hot.1 as f64 * k).round()) })
    }
    /// Over a screen's pixels of four bytes, blue first, so that it points at x, y.
    pub fn paint(&self, (x, y): (f64, f64), to: &mut [u8], w: usize, h: usize, pitch: usize) {
        let (left, top) = ((x.round() - self.hot.0) as i64, (y.round() - self.hot.1) as i64);
        for (i, j, dot) in self.picture.enumerate_pixels() {
            let (x, y) = (left + i as i64, top + j as i64);
            if !(0..w as i64).contains(&x) || !(0..h as i64).contains(&y) {
                continue;
            }
            let under = &mut to[y as usize * pitch + x as usize * 4..][..3];
            for (under, over) in under.iter_mut().zip(dot.0) {
                *under = (over as u32 + *under as u32 * (255 - dot.0[3] as u32) / 255).min(255) as u8;
            }
        }
    }
}

/// Draws the chosen pointer in these colours, without applying it yet.
pub fn ready(theme: &str, data: &Value, accent: &Accent) -> Result<Worn, String> {
    look(theme, data, accent)?.worn(style())
}

/// Writes this pointer into everything that is read later: the link, the state file (which xmonad
/// reads) and niri's settings.
pub fn wear(worn: &Worn) -> io::Result<()> {
    let name = worn.name.as_str();
    let link = icons().join(NAME);
    if fs::read_link(&link).ok().as_ref() != Some(&worn.to) {
        fs::create_dir_all(icons())?;
        let new = link.with_extension(format!("new{}", std::process::id()));
        let _ = fs::remove_file(&new);
        symlink(&worn.to, &new)?;
        fs::rename(&new, &link)?;
    }
    // The X server takes its pointer from the theme "default" and reads no variable. An existing
    // "default" stays, and so does one in ~/.icons, which ours would hide.
    let default = icons().join("default");
    if default.symlink_metadata().is_err() && home().join(".icons/default").symlink_metadata().is_err() {
        symlink(NAME, default)?;
    }
    let new = says(worn, yours().map(|y| y.name));
    let made = icons().join(&worn.drawn);
    let whole = made.join(if worn.style == YOURS.0 { "look-yours.png" } else { ".whole" }).exists();
    if !holds(&fs::read_to_string(file()).unwrap_or_default(), &new, whole) {
        write(&file(), &new)?;
    }
    let niri = config().join("niri");
    let kdl = kdl(name, &size(), &fs::read_to_string(niri.join("own.kdl")).unwrap_or_default());
    if niri.is_dir() && fs::read_to_string(niri.join("pointer.kdl")).ok().as_ref() != Some(&kdl) {
        write(&niri.join("pointer.kdl"), &kdl)?;
    }
    Ok(())
}
/// The state file, before the rest is drawn.
fn says(worn: &Worn, yours: Option<String>) -> String {
    format!("{}\n{}\n\n{}\n{}\n", worn.name, worn.style, worn.drawn, yours.unwrap_or_default())
}
fn with_all(said: &str) -> String {
    said.lines().enumerate().map(|(i, l)| format!("{}\n", if i == 2 { "all" } else { l })).collect()
}
/// Whether the state file is still right. A pointer that was drawn again under the same name lacks
/// the animated pointers and the pictures that "all" stands for.
fn holds(said: &str, new: &str, whole: bool) -> bool {
    said == new || whole && said == with_all(new)
}
/// niri's settings. niri gives its programs the name of the theme, but `old` deletes that theme
/// after two more changes, so they get the name of the link instead. Not if own.kdl names a
/// pointer: that one then counts for the programs too.
fn kdl(name: &str, size: &str, own: &str) -> String {
    let link = if own.contains("xcursor-theme") {
        String::new()
    } else {
        format!("environment {{\n    XCURSOR_THEME \"{NAME}\"\n}}\n")
    };
    format!(
        "// Written by Watari: the pointer.\ncursor {{\n    xcursor-theme \"{name}\"\n    xcursor-size {size}\n}}\n{link}"
    )
}
fn style_of(name: &str) -> Option<&'static str> {
    drawn(name.strip_prefix(NAME)?.strip_prefix('-')?.split('-').next()?)
}

/// Tells the desktop and the running programs. `restarts`: xmonad is about to restart and will
/// read the name then.
pub fn tell(worn: &Worn, here: &Option<(Wm, Env)>, restarts: bool) {
    let (name, size) = (&worn.name, size());
    match here {
        Some((Hyprland, env)) => drop(Hyprland.ask(env, &format!("setcursor {name} {size}"))),
        // niri would notice the changed file by itself, but up to half a second later.
        Some((Niri, env)) => drop(Niri.action(env, "LoadConfigFile", json!({}))),
        Some((Xmonad, env)) if !restarts => drop(Xmonad.ask(env, "command _ISLAND_POINTER")),
        _ => {}
    }
    crate::accent::settings(&[("cursor-theme", name), ("cursor-size", &size)]);
}

/// Applies the same style in these colours: for a new accent, and when a desktop starts.
pub fn follow(theme: &str, data: &Value, accent: &Accent) -> Result<(), String> {
    look(theme, data, accent)?.on(style())
}
impl Look {
    fn on(&self, style: &'static str) -> Result<(), String> {
        let worn = self.worn(style)?;
        wear(&worn).map_err(|e| format!("the pointer: {e}"))?;
        tell(&worn, &crate::bridge::here(), false);
        finish();
        Ok(())
    }
}

fn set(next: impl Fn(&str) -> &'static str) -> Result<(), String> {
    {
        let _turn = crate::accent::turn()?;
        now()?.on(next(style()))?;
        // The island remembers the choice. Without an island, the state file does.
        let _ = crate::bridge::ui(&format!("pointer {}", style()));
    }
    if let Some((Hyprland, env)) = crate::bridge::here() {
        shown(&env);
    }
    Ok(())
}
/// Hyprland hides the pointer when a key is pressed, until the mouse moves. After the key that
/// changes the pointer, nobody would see the new one. So this turns the setting off for as long as
/// a key is held, which shows the pointer, and on again. Under a lock: a second run meanwhile would
/// take "off" for the user's own setting.
fn shown(env: &Env) {
    const HIDES: &str = "cursor:hide_on_key_press";
    let Ok(_alone) = alone("pointer-shown.lock") else { return };
    let hides = Hyprland.hypr(env, &format!("getoption {HIDES}")).is_ok_and(|v| v["int"] == 1 || v["bool"] == true);
    let put =
        |on: bool| Hyprland.ask(env, &format!("eval hl.config({{ cursor = {{ hide_on_key_press = {on} }} }})")).is_ok();
    if hides && put(false) {
        std::thread::sleep(crate::util::patience(600));
        put(true);
    }
}
/// The colours of the current pointer, from the name of its theme: what the island remembers may
/// be older. Without a pointer, those of the current theme.
fn now() -> Result<Look, String> {
    let said = fs::read_to_string(file()).unwrap_or_default();
    let worn = said.lines().nth(3).or_else(|| said.lines().next()).and_then(colours_of);
    let theme = worn.map_or_else(crate::theme::now, |w| w.0.into());
    let data = crate::theme::data(&theme);
    let accent = worn.and_then(|w| crate::accent::find(&data, w.1)).or_else(|| crate::accent::chosen(&data));
    look(&theme, &data, &accent.ok_or(format!("the theme {theme} has no accents. Run themes/build"))?)
}
/// The theme and the accent in a name.
fn colours_of(name: &str) -> Option<(&str, &str)> {
    let both = name.strip_prefix(NAME)?.strip_prefix('-')?.strip_prefix(style_of(name)?)?.strip_prefix('-')?;
    both.rsplit_once('-')
        .filter(|(theme, accent)| crate::theme::ALL.contains(theme) && crate::accent::NAMES.contains(accent))
}

/// The themes to delete: all of ours except the current one and the one before it, which a program
/// may still be reading. Also those of an older Watari and half-written ones. Themes that Watari
/// did not make stay, whatever they are called.
fn old(all: Vec<PathBuf>, now: &str) -> Vec<PathBuf> {
    let named = |p: &Path, start: &str| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(start));
    let made = |p: &Path| fs::metadata(p.join(".made")).and_then(|m| m.modified()).ok();
    let half = format!(".{NAME}-");
    let (left, mut mine): (Vec<_>, Vec<_>) = all
        .into_iter()
        .filter(|p| {
            !p.is_symlink() && (named(p, &half) || named(p, &half[1..]) && yours::by_us(p) && !p.ends_with(now))
        })
        .partition(|p| named(p, &half));
    mine.sort_by_key(|p| std::cmp::Reverse(made(p)));
    left.into_iter().chain(mine.into_iter().skip(1)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_goes_round_all_and_previous_goes_back() {
        for all in [STYLES.to_vec(), STYLES.into_iter().chain([YOURS]).collect()] {
            for (i, (id, _)) in all.iter().enumerate() {
                assert_eq!(after(&all, id, true), all[(i + 1) % all.len()].0);
                assert_eq!(after(&all, after(&all, id, true), false), *id);
            }
        }
        assert_eq!(after(&STYLES, "yours", true), "drop", "one that is gone counts as the first");
        assert_eq!(STYLES[0].0, "arrow", "the usual one is the first");
    }
    #[test]
    fn the_way_there_is_said_once() {
        let first = path(None);
        assert!(first.starts_with(&icons().display().to_string()) && first.contains("/share/icons:"), "{first}");
        assert_eq!(path(Some(first.clone())), first);
        assert!(path(Some("/mine".into())).ends_with("/icons:/mine"));
    }
    #[test]
    fn a_name_says_its_style() {
        assert_eq!(style_of("xw-pointer-drop-ukiyo-light-peach"), Some("drop"));
        assert_eq!(colours_of("xw-pointer-drop-ukiyo-light-peach"), Some(("ukiyo-light", "peach")));
        assert_eq!((colours_of("xw-pointer-drop-gone-peach"), colours_of("xw-pointer-dark")), (None, None));
        for not in ["xw-pointer", "xw-pointer-dark", "drop", "xw-pointer-own"] {
            assert_eq!(style_of(not), None, "{not}");
        }
    }
    #[test]
    fn one_drawn_again_is_finished_again() {
        let worn = |name: &str, style| Worn {
            name: name.into(),
            style,
            to: name.into(),
            drawn: "xw-pointer-drop-dark-red".into(),
        };
        let new = says(&worn("xw-pointer-drop-dark-red", "drop"), None);
        let all = with_all(&new);
        assert_eq!(all, "xw-pointer-drop-dark-red\ndrop\nall\nxw-pointer-drop-dark-red\n\n");
        assert!(holds(&all, &new, true) && holds(&new, &new, false));
        assert!(!holds(&all, &new, false), "it is not all there any more");
        assert!(!holds("xw-pointer-drop-dark-red\ndrop\nall\n", &new, true), "one of an older watari");
        let mine = says(&worn("Bibata", YOURS.0), Some("Bibata".into()));
        assert_eq!(
            with_all(&mine).lines().collect::<Vec<_>>(),
            ["Bibata", "yours", "all", "xw-pointer-drop-dark-red", "Bibata"]
        );
        assert!(!holds(&all, &mine, true) && !holds("", &new, true));
    }
    #[test]
    fn niri_tells_its_programs_the_name_that_stays() {
        let ours = kdl("xw-pointer-drop-dark-red", "32", "");
        assert!(
            ours.contains("xcursor-theme \"xw-pointer-drop-dark-red\"")
                && ours.contains("XCURSOR_THEME \"xw-pointer\"")
                && ours.contains("xcursor-size 32"),
            "{ours}"
        );
        let own = kdl("xw-pointer-drop-dark-red", "24", "cursor {\n    xcursor-theme \"Mine\"\n}\n");
        assert!(!own.contains("XCURSOR_THEME"), "{own}");
    }
    #[test]
    fn every_theme_and_accent_has_its_colours() {
        let mut stamps = std::collections::HashSet::new();
        for theme in crate::theme::ALL {
            let file =
                format!("{}/../quickshell/.config/quickshell/island/themes/{theme}.json", env!("CARGO_MANIFEST_DIR"));
            let data: Value = serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap();
            for accent in data["accentNames"].as_array().unwrap().iter().filter_map(Value::as_str) {
                let look = look(theme, &data, &crate::accent::find(&data, accent).unwrap()).unwrap();
                let sum = |c: [u8; 3]| c.iter().map(|v| *v as u32).sum::<u32>();
                assert!(sum(look.colours.ink) + 200 < sum(look.colours.rim), "{theme}: dark with a pale edge");
                assert!(stamps.insert(look.stamp()), "{theme} {accent}");
                assert_eq!(look.name("glass"), format!("xw-pointer-glass-{theme}-{accent}"));
            }
        }
    }
    #[test]
    fn half_a_file_is_no_picture_and_no_crash() {
        let words: [u32; 20] = [
            u32::from_le_bytes(*b"Xcur"),
            16,
            0x10000,
            1,
            0xfffd_0002,
            24,
            28,
            36,
            0xfffd_0002,
            24,
            1,
            2,
            2,
            0,
            0,
            0,
            1,
            2,
            3,
            4,
        ];
        let whole: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        assert_eq!(picture(&whole, 96).map(|(w, dots)| (w, dots.len())), Some((2, 16)));
        for n in 0..whole.len() {
            assert!(picture(&whole[..n], 96).is_none(), "{n}");
        }
    }
    #[test]
    fn the_arrow_points_where_the_pointer_was() {
        // One picture of 2 by 2, size 24, that points with its upper right pixel: solid, half solid, nothing, solid.
        let head = [u32::from_le_bytes(*b"Xcur"), 16, 0x10000, 1, 0xfffd_0002, 24, 28];
        let picture = [36, 0xfffd_0002, 24, 1, 2, 2, 1, 0, 0];
        let dots = [0xff0a_141e, 0x8020_2020, 0, 0xffff_ffff];
        let file: Vec<u8> = head.iter().chain(&picture).chain(&dots).flat_map(|w: &u32| w.to_le_bytes()).collect();
        let arrow = Arrow::of(&file, 24).unwrap();
        let shown = |x: f64, y: f64| {
            let mut to = vec![100; 5 * 16];
            arrow.paint((x, y), &mut to, 3, 5, 16);
            to.chunks(16).flat_map(|l| l.chunks(4).take(3).map(|d| d[0]).collect::<Vec<_>>()).collect::<Vec<u8>>()
        };
        // Blue of 0x1e, then 0x20 over half of what was there; the second line leaves the first pixel alone.
        assert_eq!(shown(1.2, 1.0), [100, 100, 100, 30, 81, 100, 100, 255, 100, 100, 100, 100, 100, 100, 100]);
        // Partly beside the screen.
        assert_eq!(shown(0.0, 4.0)[12..], [81, 100, 100]);
        assert_eq!(shown(9.0, 9.0), [100; 15]);
        // Twice as many pixels for a screen at twice the scale, and the point moves along.
        let large = Arrow::of(&file, 48).unwrap();
        assert_eq!((large.picture.dimensions(), large.hot), ((4, 4), (2.0, 0.0)));
    }
    #[test]
    fn only_our_own_old_ones_go() {
        let dir = std::env::temp_dir().join(format!("watari-pointer-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let put = |name: &str, words: &str, age: u64| {
            write(&dir.join(name).join("index.theme"), &format!("[Icon Theme]\nComment={words}\n")).unwrap();
            write(&dir.join(name).join(".made"), "").unwrap();
            let then = std::time::SystemTime::now() - std::time::Duration::from_secs(age);
            fs::File::options().write(true).open(dir.join(name).join(".made")).unwrap().set_modified(then).unwrap();
        };
        put("xw-pointer-own", "Mine", 1);
        put("xw-pointer-dark", "Written by Watari, from catppuccin-mocha-dark-cursors", 500);
        put("xw-pointer-arrow-dark-pink", "Drawn by Watari in the theme's colours", 20);
        put("xw-pointer-arrow-dark-red", "Drawn by Watari in the theme's colours", 10);
        // The current one was drawn long ago, and stays all the same.
        put("xw-pointer-drop-dark-mauve", "Drawn by Watari in the theme's colours", 900);
        fs::create_dir_all(dir.join(".xw-pointer-glass-dark-red-7")).unwrap();
        let all = || fs::read_dir(&dir).unwrap().flatten().map(|d| d.path()).collect::<Vec<_>>();
        for p in old(all(), "xw-pointer-drop-dark-mauve") {
            fs::remove_dir_all(p).unwrap();
        }
        let mut left: Vec<String> = all().iter().map(|p| p.file_name().unwrap().to_str().unwrap().into()).collect();
        left.sort();
        assert_eq!(left, ["xw-pointer-arrow-dark-red", "xw-pointer-drop-dark-mauve", "xw-pointer-own"]);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn the_island_gets_a_picture_of_each() {
        let dir = std::env::temp_dir().join(format!("watari-look-{}", std::process::id()));
        for (style, _) in STYLES {
            let made = dir.join(style);
            draw::begin(
                style,
                &Colours {
                    ink: [20; 3],
                    rim: [230; 3],
                    accent: [200, 100, 50],
                    companion: [50, 100, 200],
                    light: false,
                },
                &made,
            )
            .unwrap();
            small(&made.join("cursors/default"), &dir.join("look.png")).unwrap();
            let look = image::open(dir.join("look.png")).unwrap().into_rgba8();
            assert!(look.width() == look.height() && look.width() > 50, "{style}: {:?}", look.dimensions());
            assert!(look.pixels().any(|p| p.0[3] == 255) && look.pixels().any(|p| p.0[3] == 0));
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
