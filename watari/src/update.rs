//! `watari update`: from one version of the desktop to the next, and back again.
//!
//! A version is whole: its programs lie in a folder of their own,
//!
//!     /usr/local/lib/kazahana/0.2.0-1a2b3c4d/    as they would lie under /
//!     /usr/local/lib/kazahana/now                leads to one of them
//!     /usr/local/bin/watari                      leads into "now", and so does every other file
//!
//! and its settings are the files of the repository at that commit, to which the home folder links.
//! `watari update` builds the new one beside the old one, tries it, and turns "now" to it: one
//! rename. The files of the repository follow at the next login, before a desktop starts (`first`).
//! Until then every `watari` hands over to the version that the session began with. So a session
//! has one version from its first moment to its last.
//!
//! What was cut off halfway is finished at the next login, or was never begun: every step can be done
//! again, and each file changes places with the new one in one step, so what somebody saved there at
//! the last moment is still there to be put back. If it cannot be finished, it is undone and the old
//! version runs. If that fails too, say on a full disk, both versions of everything are kept until
//! a later login could go all the way back.
//!
//!     ~/.local/state/watari/update.json    which version is on, which one waits, which one was before
//!     ~/.cache/watari/update/tree          the source of the new one, and what was built of it
//!     .git/kazahana/ID/                    its xmonad, which belongs to one user and not to the system
//!     .git/kazahana/moving                 from which version to which, while the files change
//!     .git/kazahana/undoing                the same while they go back
//!     .git/kazahana/files/                 the new files before that, and the old ones after it
//!     .git/kazahana-yours/                 sources of xmonad that somebody changed, from versions that are gone
//!
//! In this file is what the parts in update/ share, and what the rest of Watari calls.

mod build;
mod commands;
mod disk;
mod git;
mod kept;
mod login;
mod news;
mod repository;
mod signed;
mod system;

use crate::commands::misused;
use crate::util::*;
use disk::*;
use git::*;
use kept::*;
use news::*;
use serde_json::Value;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use std::{env, fs, thread};
use system::*;

type Done<T = ()> = Result<T, String>;

/// The number of the whole desktop.
pub const NUMBER: &str = include_str!("../../VERSION").trim_ascii();

/// The keys whose versions are taken. They are the ones of this version, and not of the one that is judged.
const SIGNERS: &str = include_str!("../signers");

/// For what goes over the network, and for a git that searches the whole history.
const LONG: u64 = 3_600_000;

#[derive(Clone, Debug, Default, PartialEq)]
struct Version {
    /// The name of its folder.
    id: String,
    commit: String,
    /// What people read: "0.2.0", or "0.2.0 (1a2b3c4d)" between two versions.
    name: String,
}
/// What is on, what waits for the next login, and what was before.
#[derive(Clone, Debug, Default, PartialEq)]
struct Kept {
    on: Option<Version>,
    next: Option<Version>,
    before: Option<Version>,
    /// Why the last one could not be taken, and what to do.
    stayed: Option<(String, String)>,
    /// Why the way back from it could not be finished either.
    stuck: Option<String>,
    /// To be said once the island is there.
    tell: Option<(String, String)>,
}
struct New {
    version: Version,
    /// The address it comes from.
    from: String,
    /// What is new, one thing on each line.
    lines: Vec<String>,
    /// Finished versions are. What lies between them is not.
    signed: bool,
    /// Why something newer still was not taken.
    refused: Option<String>,
}
/// A file that differs between two versions: its mode and its blob in both, or none.
struct Change {
    path: String,
    was: Option<(String, String)>,
    will: Option<(String, String)>,
}

/// Where everything is.
struct Place {
    repo: PathBuf,
    home: PathBuf,
    config: PathBuf,
    cache: PathBuf,
    data: PathBuf,
    state: PathBuf,
    root: PathBuf,
    /// Whose versions are taken, as in watari/signers.
    signers: String,
    /// This program.
    exe: PathBuf,
    /// Runs `watari` with these words as root.
    root_runs: fn(&Place, &[&str]) -> Done,
}

/// Holds the lock. It is given back in so many words: a program that is being started at that very
/// moment still has the file open.
struct Alone(fs::File);
impl Drop for Alone {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

/// The checks cut the power, fill the disk or save a file at every one of these.
#[cfg(not(test))]
fn point() -> Done {
    Ok(())
}
#[cfg(test)]
use tests::point;

impl Place {
    fn here() -> Done<Place> {
        let repo = repo().ok_or(
            "the folder that Kazahana was cloned into cannot be found, because the links in \
            your home do not lead there. In that folder: ./setup.sh dotfiles",
        )?;
        let root = root();
        Ok(Place {
            repo,
            home: home(),
            config: config(),
            cache: cache().join("watari/update"),
            data: data(),
            state: state().join("watari"),
            signers: if root == Path::new("/") {
                SIGNERS.into()
            } else {
                fs::read_to_string(root.join("signers")).unwrap_or_default()
            },
            root,
            exe: words(env::current_exe())?,
            root_runs: with_sudo,
        })
    }
}

/// Another root than / is for the checks.
fn root() -> PathBuf {
    var("WATARI_ROOT").map_or_else(|| "/".into(), PathBuf::from)
}

pub fn run(args: &[&str]) -> Done {
    if let Some(done) = as_root(args) {
        return done;
    }
    if !args.is_empty() && unsafe { libc::geteuid() } == 0
        || !matches!(args, [] | ["look" | "back" | "steady" | "newest" | "json"] | ["daily", "on" | "off"])
    {
        return Err(misused());
    }
    if unsafe { libc::geteuid() } == 0 {
        return Err("run this as yourself, not as root: it asks for your password when it needs it".into());
    }
    let p = Place::here()?;
    match args {
        [] => p.update(),
        ["look"] => p.look(),
        ["back"] => p.back(),
        ["json"] => p.json().map(|v| println!("{v}")),
        ["daily", how] => {
            p.set("look", if *how == "on" { "daily" } else { "never" })?;
            println!(
                "{}",
                if *how == "on" {
                    "Watari asks once a day whether there is a new version. It tells you, and installs nothing."
                } else {
                    "Watari no longer looks for a new version by itself. To look: watari update look"
                }
            );
            Ok(())
        }
        [follow] => {
            p.set("follow", follow)?;
            println!(
                "{}",
                if *follow == "steady" {
                    "\"watari update\" goes from one finished version to the next, and takes only signed ones."
                } else {
                    "\"watari update\" follows every change, even one made today. What lies between two finished \
                        versions is not signed: whoever can write to the address that your folder came from decides \
                        what is built and run here."
                }
            );
            Ok(())
        }
        _ => Err(misused()),
    }
}

/// Runs before every command. If another version is on than this program's, it takes over here and
/// this never returns. With `run`, the version that waits is taken first.
pub fn first(asked: &[&str]) {
    let Ok(exe) = env::current_exe() else { return };
    let root = root();
    let Some(mine) = version_of(&exe, &root) else { return };
    if matches!(asked, ["update", "place" | "turn", ..]) {
        return;
    }
    let mut on = None;
    if asked.first() == Some(&"run") && crate::session::ask("status").is_err() {
        on = Place::here().ok().and_then(|p| p.settle());
    }
    let state: Value =
        serde_json::from_str(&fs::read_to_string(state().join("watari/update.json")).unwrap_or_default())
            .unwrap_or_default();
    let id = on.or_else(|| read_version(&state["on"])).map_or(mine.clone(), |v| v.id);
    let folder = versions(&root).join(&id);
    let program = folder.join("usr/local/bin/watari");
    if id != mine && program.is_file() {
        let e = Command::new(&program).args(asked).exec();
        eprintln!("watari: {}: {e}", program.display());
    }
    if asked.first() == Some(&"run") {
        // The session finds the programs of its version first, whatever is installed meanwhile.
        let path = var("PATH").unwrap_or_default();
        let others = env::split_paths(&path).filter(|p| !p.starts_with(versions(&root)));
        let own = ["usr/local/bin", "usr/bin"].map(|d| versions(&root).join(&mine).join(d));
        if let Ok(path) = env::join_paths(own.into_iter().chain(others)) {
            // Safe: nothing else runs in this process yet.
            unsafe { env::set_var("PATH", path) };
        }
    }
}

/// For as long as the session lasts: says what the last login brought, and looks once a day if
/// that is turned on.
pub fn watch() {
    thread::spawn(|| {
        thread::sleep(patience(15_000));
        // Neither a notice nor an update beside the first opening.
        crate::yutori::after_the_start();
        let say = |(title, text): (String, String)| quietly("notify-send", &["-a", "Watari", "--", &title, &text]);
        let mut first = true;
        loop {
            let Ok(p) = Place::here() else { return };
            if let Ok(Some(_alone)) = p.alone() {
                let mut kept = p.kept();
                if let Some(tell) = kept.tell.take() {
                    if say(tell) {
                        let _ = p.keep(&kept);
                    }
                } else if let Some((why, mend)) = p.unfinished(&kept).filter(|_| first) {
                    // On a full disk the login could not even write down what to say.
                    say(("Kazahana is between two versions".into(), format!("{why}. {mend}")));
                }
            }
            first = false;
            let yutori: Value =
                serde_json::from_str(&fs::read_to_string(own().join("yutori")).unwrap_or_default()).unwrap_or_default();
            if p.due(seconds(), yutori["power"].as_str().unwrap_or(""))
                && let Some(news) = p.by_itself()
            {
                say(news);
            }
            thread::sleep(Duration::from_secs(3600));
        }
    });
}

/// One line of `watari doctor`.
pub fn doctor() -> Result<String, (String, String)> {
    Place::here().map_or(Ok(String::new()), |p| p.said())
}
impl Place {
    fn said(&self) -> Result<String, (String, String)> {
        let kept = self.kept();
        if let Some(stayed) = self.unfinished(&kept).or(kept.stayed) {
            return Err(stayed);
        }
        if let Some(next) = kept.next {
            return Ok(format!("{} is ready, and is on when you log out and in again", next.name));
        }
        // Not `git diff`: that writes into git's list of the files.
        let files =
            says(&self.repo, &["status", "--porcelain", "--no-renames", "--untracked-files=no"]).unwrap_or_default();
        let (some, all): (Vec<&str>, _) =
            (files.lines().take(4).filter_map(|l| l.get(3..)).collect(), files.lines().count());
        let more = if all > 4 { format!(" and {} more", all - 4) } else { String::new() };
        Ok(if all == 0 {
            NUMBER.into()
        } else {
            format!("{NUMBER}, with changes of your own in {}{more}. They stay at an update", some.join(", "))
        })
    }
}

#[cfg(test)]
mod tests;
