//! The wallpaper and the shell in the terminal: each is a small file that other
//! programs read.

use crate::util::{about, alone, cache, config, found, home, now_ms, setup, write};
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;
use std::{fs, io};

fn file() -> PathBuf {
    cache().join("wallpaper/current")
}
/// Where the pictures are. ~/wallpapers may well be a link into this repository.
fn folders(home: &Path) -> [PathBuf; 2] {
    [home.join("wallpapers"), home.join("Pictures/Wallpapers")]
}

/// The path a picture has in the lists, here and in the island: the one under
/// ~/wallpapers, not what that links to. The lists compare paths, so the file
/// has to hold this one. A picture that is elsewhere keeps its path.
fn listed(path: &Path, home: &Path) -> PathBuf {
    let folders = folders(home);
    if path.as_os_str().is_empty() || folders.iter().any(|f| path.starts_with(f)) {
        return path.into();
    }
    for f in &folders {
        if let Some(rest) = fs::canonicalize(f).ok().and_then(|real| path.strip_prefix(real).ok().map(PathBuf::from)) {
            return f.join(rest);
        }
    }
    // There can be links inside the folders as well.
    let mut all = vec![];
    folders.iter().for_each(|f| look(f, 2, &mut all));
    all.sort();
    let real = fs::canonicalize(path).ok();
    all.into_iter().find(|p| real.is_some() && fs::canonicalize(p).ok() == real).unwrap_or_else(|| path.into())
}

/// The current wallpaper. Earlier versions of Watari wrote the path with links resolved.
fn now(home: &Path) -> PathBuf {
    listed(Path::new(fs::read_to_string(file()).unwrap_or_default().trim()), home)
}

/// Writes the file in one step. Its time is when the picture was asked for, see `follow`.
fn put(file: &Path, picture: &Path, wished: Option<SystemTime>) -> Result<(), String> {
    crate::util::put(file, &format!("{}\n", picture.display()), wished).map_err(|e| about(file, &e))
}
fn written(file: &Path) -> Option<SystemTime> {
    fs::metadata(file).and_then(|m| m.modified()).ok()
}

/// The pictures that take turns: the theme's own (~/wallpapers/dark, ~/wallpapers/ukiyo and so on, or the folder that
/// its `walls` names) and yours in ~/Pictures/Wallpapers. Without a folder for the theme, all of
/// ~/wallpapers. The older pictures at the top of ~/wallpapers stay there, to
/// be chosen in the picker, but are not in the turn.
fn rotation(home: &Path, theme: &str) -> Vec<PathBuf> {
    let [ours, yours] = folders(home);
    let mut all = vec![];
    look(&ours.join(crate::theme::walls(theme)), 1, &mut all);
    if all.is_empty() {
        look(&ours, 2, &mut all);
    }
    look(&yours, 2, &mut all);
    all.sort();
    all
}
/// Whether the path survives in the file: it is one line, and spaces at its ends are cut off.
fn can_be_said(p: &Path) -> bool {
    p.to_str().is_some_and(|t| t.trim() == t && !t.contains('\n'))
}

/// Corrects the path in the file before the island starts, because the island does not check it.
pub fn begun() -> Result<(), String> {
    let (file, home) = (file(), home());
    let Ok(said) = fs::read_to_string(&file) else { return Ok(()) };
    let now = now(&home);
    if now.as_os_str().is_empty() || now == Path::new(said.trim()) {
        return Ok(());
    }
    put(&file, &now, written(&file))
}

/// After a change of theme, one of our pictures changes with it; one of the user's
/// stays. So does a picture that was chosen after the theme was `asked` for, while
/// it was still changing, because it is the later wish. The caller holds
/// wallpaper.lock.
pub fn follow(theme: &str, asked: SystemTime) -> Result<(), String> {
    let (file, home) = (file(), home());
    if later(written(&file), asked, SystemTime::now()) {
        return Ok(());
    }
    match paired(&now(&home), theme, &home) {
        Some(next) => put(&file, &next, Some(asked)),
        None => Ok(()),
    }
}
/// Whether the picture was chosen after the theme. A time in the future comes from a clock that
/// was wrong, and does not count: it would keep the picture until then.
fn later(wished: Option<SystemTime>, asked: SystemTime, now: SystemTime) -> bool {
    wished.is_some_and(|then| then > asked && then <= now)
}
/// What a picture of ours becomes under a theme: the one of the same name, or
/// else the theme's own (Yoake for Ukiyo), or its first.
fn paired(now: &Path, theme: &str, home: &Path) -> Option<PathBuf> {
    let ours = &folders(home)[0];
    let folder = ours.join(crate::theme::walls(theme));
    let mut all = vec![];
    look(&folder, 1, &mut all);
    all.sort();
    if !(now.as_os_str().is_empty() || now.starts_with(ours)) || all.iter().any(|p| p == now) {
        return None;
    }
    let same = now.file_name().map(|n| folder.join(n)).filter(|p| candidate(p));
    let own = crate::theme::wallpaper(theme).map(|n| folder.join(n)).filter(|p| candidate(p));
    same.or(own).or_else(|| all.first().cloned())
}
fn look(dir: &Path, deep: u8, all: &mut Vec<PathBuf>) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = e.path();
        if e.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        if path.is_dir() {
            if deep > 0 {
                look(&path, deep - 1, all);
            }
        } else if candidate(&path) {
            all.push(path);
        }
    }
}
fn candidate(p: &Path) -> bool {
    is_picture(p) && can_be_said(p) && p.is_file()
}
fn is_picture(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| ["png", "jpg", "jpeg", "webp"].contains(&e.to_lowercase().as_str()))
}

pub fn run(args: &[&str]) -> Result<(), String> {
    match args {
        [] => match now(&home()) {
            p if p.as_os_str().is_empty() => {
                Err("no wallpaper has been chosen yet. \"watari wallpaper next\" chooses one".into())
            }
            p if !p.exists() => Err(format!(
                "the wallpaper {} no longer exists. \"watari wallpaper next\" chooses another",
                p.display()
            )),
            p => Ok(println!("{}", p.display())),
        },
        [what] => set(what),
        _ => Err(crate::commands::misused()),
    }
}
fn set(what: &str) -> Result<(), String> {
    let home = home();
    // Two "next" at the same time go two further, and a change of theme waits for this.
    let _wall = alone("wallpaper.lock")?;
    let next = match what {
        "next" | "previous" | "random" => pick(&rotation(&home, &crate::theme::now()), &now(&home), what, now_ms())
            .ok_or_else(|| {
                format!(
                    "there are no pictures in ~/wallpapers or ~/Pictures/Wallpapers. To get ours: {}",
                    setup("dotfiles")
                )
            })?,
        path => named(path, &home)?,
    };
    put(&file(), &next, None)
}
/// The picture at a path that the user gave, which may be relative.
fn named(path: &str, home: &Path) -> Result<PathBuf, String> {
    let e = |e: io::Error| match e.kind() {
        io::ErrorKind::NotFound => format!("there is no picture \"{path}\". Name a file, or next, previous or random"),
        _ => format!("{path}: {e}"),
    };
    let real = fs::canonicalize(path).map_err(e)?;
    let mut p = std::path::absolute(path).map_err(e)?;
    // ".." after a link does not lead back, and a link need not end in .png.
    if p.components().any(|c| c == Component::ParentDir) || !is_picture(&p) {
        p = real.clone();
    }
    if !is_picture(&p) || !real.is_file() {
        return Err(format!("{path} is not a png, jpg or webp picture"));
    }
    if !can_be_said(&p) {
        return Err(format!("{path}: rename the picture, without a line break or a space at either end"));
    }
    Ok(listed(&p, home))
}
fn pick(all: &[PathBuf], now: &Path, what: &str, chance: u128) -> Option<PathBuf> {
    let n = all.len();
    if n == 0 {
        return None;
    }
    let at = all.iter().position(|p| p == now);
    let i = match (what, at) {
        ("next", Some(i)) => (i + 1) % n,
        ("previous", Some(i)) => (i + n - 1) % n,
        // Any but the current one.
        ("random", Some(i)) if n > 1 => (i + 1 + (chance % (n as u128 - 1)) as usize) % n,
        ("random", _) => (chance % n as u128) as usize,
        _ => 0,
    };
    Some(all[i].clone())
}

pub const SHELLS: [&str; 4] = ["fish", "nu", "zsh", "bash"];
/// Ghostty includes this file, so that the login shell stays what it is and a
/// broken shell locks nobody out.
pub fn shell(args: &[&str]) -> Result<(), String> {
    let file = config().join("ghostty/shell");
    let [name] = args else {
        if !args.is_empty() {
            return Err(crate::commands::misused());
        }
        let now = fs::read_to_string(&file).unwrap_or_default();
        println!("{}", shell_in(&now).unwrap_or("fish"));
        return Ok(());
    };
    if !SHELLS.contains(name) {
        return Err(format!("there is no shell called \"{name}\" here. Choose fish, nu, zsh or bash"));
    }
    if !found(name) {
        return Err(format!("{name} is not installed"));
    }
    write(&file, &shell_lines(name, &keeper().map_err(|e| e.to_string())?)).map_err(|e| e.to_string())
}
/// Starts the shell inside `watari keep`, or alone if that does not work. Watari installs its own
/// copy, because Ghostty's config names it and has to work with any version of the scripts, or
/// without them.
const KEEP: &str = include_str!("../../scripts/scripts/keep.sh");
fn keeper() -> io::Result<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    let path = crate::util::var("XDG_DATA_HOME")
        .map_or_else(|| home().join(".local/share"), PathBuf::from)
        .join("watari/keep.sh");
    if fs::read_to_string(&path).ok().as_deref() != Some(KEEP) {
        write(&path, KEEP)?;
    }
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755))?;
    Ok(path)
}
/// The lines for Ghostty: the shell with keep.sh before it, which keeps it running through a
/// crossing, and the shell's name, which Ghostty then cannot see by itself. Ghostty splits the
/// command at spaces, so if the path has one the shell runs without keep.sh.
fn shell_lines(name: &str, keep: &Path) -> String {
    let keep = keep.display().to_string();
    let before = if keep.contains(char::is_whitespace) { String::new() } else { format!("direct:{keep} ") };
    format!("command = {before}{name}\nshell-integration = {}\n", if name == "nu" { "nushell" } else { name })
}
fn shell_in(text: &str) -> Option<&str> {
    text.lines().find_map(|l| l.strip_prefix("command = "))?.trim().rsplit(' ').next()
}
/// The new text for a file that an earlier Watari wrote. None if it is up to date or was written
/// by hand.
fn renewed(now: &str, keep: &Path) -> Option<String> {
    let name = shell_in(now).filter(|name| SHELLS.contains(name))?;
    let ours = now == format!("command = {name}\n") || now.starts_with("command = direct:") && now.contains("watari");
    Some(shell_lines(name, keep)).filter(|new| ours && new != now)
}
pub fn renew_shell() {
    let file = config().join("ghostty/shell");
    let now = fs::read_to_string(&file).unwrap_or_default();
    if !now.is_empty()
        && let Ok(keep) = keeper()
        && let Some(new) = renewed(&now, &keep)
    {
        let _ = write(&file, &new);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn theme_changes_only_choose_readable_names_and_regular_files() {
        let (home, real) = linked("candidates");
        let folder = real.join("odd");
        fs::create_dir_all(folder.join("same.png")).unwrap();
        write(&folder.join("a\nb.png"), "").unwrap();
        std::os::unix::fs::symlink("missing", folder.join("broken.png")).unwrap();
        write(&folder.join("good.png"), "").unwrap();
        let old = home.join("wallpapers/dark/same.png");
        assert_eq!(paired(&old, "odd", &home), Some(home.join("wallpapers/odd/good.png")));
        assert!(!rotation(&home, "odd").iter().any(|p| p.ends_with("broken.png")));
        fs::remove_dir_all(home.parent().unwrap()).unwrap();
    }
    #[test]
    fn the_shell_is_read_back() {
        assert_eq!(
            (
                shell_in(&shell_lines("nu", Path::new("/home/me/.local/share/watari/keep.sh"))),
                shell_in("command = zsh\n"),
                shell_in("")
            ),
            (Some("nu"), Some("zsh"), None)
        );
    }
    #[test]
    fn a_shell_chosen_before_is_kept_from_now_on() {
        let keep = Path::new("/home/me/.local/share/watari/keep.sh");
        let new = shell_lines("bash", keep);
        assert_eq!(new, "command = direct:/home/me/.local/share/watari/keep.sh bash\nshell-integration = bash\n");
        for old in ["command = bash\n", "command = direct:watari keep bash\nshell-integration = bash\n"] {
            assert_eq!(renewed(old, keep).as_ref(), Some(&new));
        }
        for stays in
            [&new, "", "command = tmux\n", "command = bash\nshell-integration = none\n", "command = direct:mine bash\n"]
        {
            assert_eq!(renewed(stays, keep), None, "{stays}");
        }
        // Ghostty would take what follows the space for an argument.
        assert!(shell_lines("nu", Path::new("/home/a b/keep.sh")).starts_with("command = nu\n"));
    }
    #[test]
    fn goes_round() {
        let all: Vec<PathBuf> = ["a", "b", "c"].iter().map(PathBuf::from).collect();
        let p = |now: &str, what, n| pick(&all, Path::new(now), what, n).unwrap().display().to_string();
        assert_eq!(
            (p("c", "next", 0), p("a", "previous", 0), p("gone", "next", 0)),
            ("a".into(), "c".into(), "a".into())
        );
        for n in 0..20 {
            assert_ne!(p("b", "random", n), "b");
        }
        assert_eq!(pick(&[], Path::new("a"), "next", 0), None);
        assert_eq!(pick(&all[..1], Path::new("a"), "random", 5), Some("a".into()));
    }

    /// A home whose ~/wallpapers is a link, as setup makes it, and the folder it leads to.
    fn linked(name: &str) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("watari-wall-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let real = dir.join("repo/wallpapers");
        for p in [
            "dark/garyu",
            "dark/nagisa",
            "ukiyo/susuki",
            "ukiyo/yoake",
            "ukiyo-light/susuki",
            "ukiyo-light/yoake",
            "rose-pine/garyu",
            "rose-pine/nagisa",
            "gruvbox/susuki",
            "gruvbox/yoake",
            "gruvbox-light/susuki",
            "gruvbox-light/yoake",
        ] {
            write(&real.join(p).with_extension("png"), "").unwrap();
        }
        write(&dir.join("home/Pictures/Wallpapers/lake.png"), "").unwrap();
        write(&dir.join("elsewhere/hill.png"), "").unwrap();
        std::os::unix::fs::symlink(&real, dir.join("home/wallpapers")).unwrap();
        (fs::canonicalize(&dir).unwrap().join("home"), fs::canonicalize(&real).unwrap())
    }
    #[test]
    fn a_picture_has_the_path_the_lists_have() {
        let (home, real) = linked("path");
        let garyu = home.join("wallpapers/dark/garyu.png");
        let say = |p: PathBuf| named(p.to_str().unwrap(), &home).unwrap();
        assert_eq!(say(garyu.clone()), garyu);
        assert_eq!(say(real.join("dark/garyu.png")), garyu);
        assert_eq!(say(home.join("wallpapers/dark/../dark/garyu.png")), garyu);
        assert_eq!(say(home.join("Pictures/Wallpapers/lake.png")), home.join("Pictures/Wallpapers/lake.png"));
        let hill = home.join("../elsewhere/hill.png");
        assert_eq!(say(hill.clone()), fs::canonicalize(&hill).unwrap());
        // A link to one of them, with another name.
        std::os::unix::fs::symlink(real.join("dark/nagisa.png"), home.join("background")).unwrap();
        assert_eq!(say(home.join("background")), home.join("wallpapers/dark/nagisa.png"));
        assert!(named(home.join("gone.png").to_str().unwrap(), &home).is_err());
        assert!(named(home.to_str().unwrap(), &home).is_err());
        // Whether it still exists or not.
        assert_eq!(listed(&real.join("dark/gone.png"), &home), home.join("wallpapers/dark/gone.png"));
        assert_eq!(listed(Path::new(""), &home), Path::new(""));
        fs::remove_dir_all(home.parent().unwrap()).unwrap();
    }
    #[test]
    fn a_picture_inside_a_linked_folder_is_known_too() {
        let (home, real) = linked("inside");
        fs::remove_file(home.join("wallpapers")).unwrap();
        fs::create_dir(home.join("wallpapers")).unwrap();
        std::os::unix::fs::symlink(real.join("ukiyo"), home.join("wallpapers/ukiyo")).unwrap();
        assert_eq!(listed(&real.join("ukiyo/susuki.png"), &home), home.join("wallpapers/ukiyo/susuki.png"));
        fs::remove_dir_all(home.parent().unwrap()).unwrap();
    }
    #[test]
    fn from_a_file_of_before_it_goes_on_and_keeps_its_picture() {
        let (home, real) = linked("before");
        let ours = |p: &str| home.join("wallpapers").join(p).with_extension("png");
        let now = listed(&real.join("dark/garyu.png"), &home);
        assert_eq!(pick(&rotation(&home, "dark"), &now, "next", 0), Some(ours("dark/nagisa")));
        let susuki = listed(&real.join("ukiyo/susuki.png"), &home);
        assert_eq!(paired(&susuki, "ukiyo-light", &home), Some(ours("ukiyo-light/susuki")));
        assert_eq!(paired(&susuki, "ukiyo", &home), None);
        assert_eq!(paired(&home.join("Pictures/Wallpapers/lake.png"), "ukiyo", &home), None);
        assert!(paired(Path::new(""), "ukiyo", &home).is_some());
        // Two themes with the same scenes: each has its own pictures of them.
        let garyu = ours("dark/garyu");
        assert_eq!(paired(&garyu, "rose-pine", &home), Some(ours("rose-pine/garyu")));
        assert_eq!(paired(&susuki, "gruvbox", &home), Some(ours("gruvbox/susuki")));
        assert_eq!(paired(&ours("ukiyo/yoake"), "gruvbox-light", &home), Some(ours("gruvbox-light/yoake")));
        assert_eq!(paired(&ours("dark/nagisa"), "gruvbox", &home), Some(ours("gruvbox/susuki")));
        assert_eq!(paired(&home.join("Pictures/Wallpapers/lake.png"), "gruvbox", &home), None);
        let here = ours("rose-pine/garyu");
        assert_eq!(pick(&rotation(&home, "rose-pine"), &here, "next", 0), Some(ours("rose-pine/nagisa")));
        fs::remove_dir_all(home.parent().unwrap()).unwrap();
    }
    #[test]
    fn a_theme_can_share_the_pictures_of_another() {
        let (home, _) = linked("shared");
        let ours = |p: &str| home.join("wallpapers").join(p).with_extension("png");
        let guest = crate::theme::GUEST;
        // Nothing changes between the two, and "next" goes round the folder they share.
        assert_eq!(paired(&ours("ukiyo/yoake"), guest, &home), None);
        assert_eq!(paired(&ours("dark/nagisa"), guest, &home), Some(ours("ukiyo/susuki")));
        assert_eq!(paired(&ours("ukiyo-light/yoake"), guest, &home), Some(ours("ukiyo/yoake")));
        assert_eq!(pick(&rotation(&home, guest), &ours("ukiyo/susuki"), "next", 0), Some(ours("ukiyo/yoake")));
        assert_eq!(rotation(&home, guest), rotation(&home, "ukiyo"));
        fs::remove_dir_all(home.parent().unwrap()).unwrap();
    }
    #[test]
    fn a_clock_that_was_wrong_does_not_hold_the_picture() {
        let at = |s| SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(s);
        assert!(later(Some(at(12)), at(10), at(13)), "chosen while the theme was on its way");
        assert!(!later(Some(at(9)), at(10), at(13)) && !later(None, at(10), at(13)));
        assert!(!later(Some(at(9000)), at(10), at(13)), "from when the clock was ahead");
    }
    #[test]
    fn a_name_that_would_not_be_read_as_it_is() {
        let (home, _) = linked("name");
        for (name, fine) in
            ["two\nlines.png", " a.png ", "- it's \"one\".png", "Ü b.png"].iter().zip([false, false, true, true])
        {
            let file = home.join("Pictures").join(name);
            write(&file, "").unwrap();
            assert_eq!(named(file.to_str().unwrap(), &home).is_ok(), fine, "{name}");
        }
        // It is left out of the rotation, too: the wall would be empty, and "next" would start over each time.
        write(&home.join("Pictures/Wallpapers/two\nlines.png"), "").unwrap();
        assert_eq!(
            rotation(&home, "dark"),
            ["Pictures/Wallpapers/lake.png", "wallpapers/dark/garyu.png", "wallpapers/dark/nagisa.png"]
                .map(|p| home.join(p))
        );
        fs::remove_dir_all(home.parent().unwrap()).unwrap();
    }
    #[test]
    fn the_file_says_when_it_was_wished_for() {
        let (home, _) = linked("when");
        let (file, then) = (home.join("current"), SystemTime::now() - std::time::Duration::from_secs(5));
        put(&file, Path::new("a"), Some(then)).unwrap();
        assert_eq!(written(&file), Some(then));
        put(&file, Path::new("b"), None).unwrap();
        assert!(written(&file).unwrap() > then);
        assert_eq!(fs::read_to_string(&file).unwrap(), "b\n");
        fs::remove_dir_all(home.parent().unwrap()).unwrap();
    }
}
