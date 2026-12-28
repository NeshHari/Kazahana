//! The system's side, done as root: a version is put into /usr/local/lib/kazahana, and "now" and the
//! links into it are turned to another one.

use super::*;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;

pub(super) fn versions(root: &Path) -> PathBuf {
    root.join("usr/local/lib/kazahana")
}
/// Which version this program belongs to. None for one that was built and installed by hand.
pub(super) fn version_of(exe: &Path, root: &Path) -> Option<String> {
    let all = fs::canonicalize(versions(root)).ok()?;
    let one = exe.strip_prefix(all).ok()?.components().next()?;
    Some(one.as_os_str().to_str()?.to_string())
}
fn link(to: &Path, place: &Path) -> Done {
    let new = beside_it(place);
    above(place)?;
    gone(&new)?;
    at(&new, symlink(to, &new))?;
    if fs::symlink_metadata(place).is_ok_and(|m| m.is_dir()) {
        // A folder cannot be renamed over, but the two can change places.
        swapped(&new, place)?;
        point()?;
        return gone(&new);
    }
    at(place, fs::rename(&new, place))
}
/// The places in the system that lead into a version. pacman's own files are not among them: a
/// session finds the programs of its version first.
fn places(version: &Path) -> Vec<PathBuf> {
    let island = Path::new("usr/share/watari/island");
    let mut all: Vec<PathBuf> =
        files(&version.join("usr/local")).into_iter().map(|f| Path::new("usr/local").join(f)).collect();
    if version.join(island).is_dir() {
        all.push(island.into());
    }
    all
}
fn turn(root: &Path, id: &str) -> Done {
    let all = versions(root);
    let now = all.join("now");
    if !all.join(id).join("usr/local/bin/watari").is_file() {
        return Err(format!("{} is not there any more", all.join(id).display()));
    }
    for f in places(&all.join(id)) {
        if fs::read_link(root.join(&f)).ok() != Some(now.join(&f)) {
            link(&now.join(&f), &root.join(&f))?;
            point()?;
        }
    }
    link(Path::new(id), &all.join("now"))?;
    settled()?;
    // What only the other version has leads nowhere now.
    for other in fs::read_dir(&all).into_iter().flatten().flatten().filter(|e| e.file_name() != "now") {
        for f in places(&other.path()) {
            let place = root.join(&f);
            if fs::read_link(&place).is_ok_and(|l| l == now.join(&f)) && !place.exists() {
                gone(&place)?;
            }
        }
    }
    Ok(())
}
/// Puts what was built into the system, beside `old`, which is made of what is installed if it
/// has no folder yet. `before` is the one that `old` can go back to, as long as the new one is not on.
fn place(root: &Path, made: &Path, id: &str, old: &str, before: Option<&str>) -> Done {
    let all = versions(root);
    at(&all, fs::create_dir_all(&all))?;
    let whole = |id: &str, fill: &dyn Fn(&Path) -> Done| {
        let new = all.join(format!("{id}.new"));
        gone(&new)?;
        fill(&new)?;
        settled()?;
        at(&new, fs::rename(&new, all.join(id)))?;
        point()?;
        Ok::<(), String>(())
    };
    whole(id, &|new| copied_all(&made.join("usr"), &new.join("usr")))?;
    if !all.join(old).is_dir() {
        whole(old, &|new| {
            let mut list = places(&all.join(id));
            list.extend(files(&all.join(id).join("usr/bin")).into_iter().map(|f| Path::new("usr/bin").join(f)));
            for f in list {
                // Through a link into the version before this one, too.
                if let Ok(real) = fs::canonicalize(root.join(&f)) {
                    above(&new.join(&f))?;
                    copied_all(&real, &new.join(&f))?;
                }
            }
            Ok(())
        })?;
        // First everything leads to what was there before, and only then to the new one.
        link(Path::new(old), &all.join("now"))?;
        point()?;
    }
    turn(root, id)?;
    let used: Vec<PathBuf> = fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|p| fs::read_link(p.path().join("exe")).ok())
        .collect();
    for e in fs::read_dir(&all).into_iter().flatten().flatten() {
        let name = e.file_name();
        if name != "now"
            && name != id
            && name != old
            && before.is_none_or(|b| name != b)
            && !used.iter().any(|u| u.starts_with(e.path()))
        {
            gone(&e.path())?;
        }
    }
    Ok(())
}
pub(super) fn with_sudo(p: &Place, args: &[&str]) -> Done {
    let asked = Command::new("sudo").arg("--").arg(&p.exe).args(args).status();
    // Nobody else in this terminal gets to use the password.
    let _ = mute(Command::new("sudo").arg("-k")).status();
    match asked {
        Ok(s) if s.success() => Ok(()),
        Ok(_) => Err("it could not be put into the system: see above. The desktop you have was not changed, and \
            what was built is kept"
            .into()),
        Err(e) => Err(format!("sudo is needed to put it into the system, and does not start: {e}")),
    }
}
/// What `sudo watari update …` runs. Nobody types these.
pub(super) fn as_root(args: &[&str]) -> Option<Done> {
    let plain = |id: &str| {
        !id.starts_with('.') && id != "now" && id.chars().all(|c| c.is_ascii_alphanumeric() || ".-".contains(c))
    };
    match args {
        ["place", root, made, id, old, before @ ..]
            if [id, old].into_iter().chain(before).all(|v| plain(v)) && before.len() < 2 =>
        {
            Some(place(Path::new(root), Path::new(made), id, old, before.first().copied()))
        }
        ["turn", root, id] if plain(id) => Some(turn(Path::new(root), id)),
        _ => None,
    }
}
