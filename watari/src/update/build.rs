//! Building a version beside the one that is on, and trying whether it starts.

use super::*;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

impl Place {
    /// The changes of the user's go into the source too, so that what is built is what they have.
    fn tree(&self, to: &Version) -> Done<PathBuf> {
        let tree = self.cache.join("tree");
        let objects = self.repo.join(says(&self.repo, &["rev-parse", "--git-path", "objects"])?);
        let take = || {
            at(&tree, fs::create_dir_all(&tree))?;
            says(&tree, &["init", "-q"])?;
            // It borrows what git has in the repository, and copies nothing.
            words(write(
                &tree.join(".git/objects/info/alternates"),
                &format!("{}\n", at(&objects, fs::canonicalize(&objects))?.display()),
            ))?;
            for lock in ["index.lock", "HEAD.lock"] {
                gone(&tree.join(".git").join(lock))?;
            }
            says(&tree, &["checkout", "-q", "--force", "--detach", &to.commit])?;
            says(&tree, &["clean", "-fdq"]).map(drop)
        };
        // One that is broken after a power cut is made anew.
        take().or_else(|_| {
            gone(&tree)?;
            take()
        })?;
        point()?;
        let changed = says(&self.repo, &["status", "--porcelain", "-z", "--no-renames", "--untracked-files=all"])?;
        for one in changed.split('\0').filter(|l| l.len() > 3) {
            let (how, path) = (&one[..2], &one[3..]);
            if how == "??" && !path.starts_with("xmonad/") {
                continue;
            }
            if self.repo.join(path).is_file() {
                copied(&self.repo.join(path), &tree.join(path))?
            } else {
                gone(&tree.join(path))?
            }
        }
        let stamp = |dir: &Path| fs::read(dir.join(".git/river-port")).ok();
        for (name, mine) in self.parts().into_iter().filter(|(n, _)| n.starts_with("source")) {
            let to = tree.join(mine.strip_prefix(&self.repo).unwrap());
            if !mine.is_dir() {
                continue;
            }
            // Newer files only, so that what was built there last time still counts.
            if stamp(&mine) != stamp(&to) {
                gone(&to)?;
            }
            at(&to, fs::create_dir_all(&to))?;
            words(answer(
                Command::new("cp").args(["-a", "-u", "--reflink=auto"]).arg(mine.join(".")).arg(&to),
                b"",
                patience(LONG),
            ))
            .map_err(|e| format!("{name}: {e}"))?;
        }
        Ok(tree)
    }
    pub(super) fn build(&self, from: &Version, to: &Version) -> Done<PathBuf> {
        let tree = self.tree(to)?;
        let setup = tree.join("setup.sh");
        if !fs::read_to_string(&setup).is_ok_and(|s| s.contains("KAZAHANA_INTO")) {
            return Err(format!(
                "{} cannot be built beside the one you have. By hand: git -C {} merge --ff-only {}, then \
                    ./setup.sh there",
                to.name,
                sh(&self.repo),
                to.commit
            ));
        }
        let made = self.cache.join("made");
        gone(&made)?;
        at(&made, fs::create_dir_all(&made))?;
        // Only what is installed here.
        let mut steps = vec!["packages", "watari"];
        for (step, is) in [
            ("minato", self.root.join("usr/bin/minato")),
            ("utakata", self.root.join("usr/local/bin/utakata")),
            ("rokoku", self.root.join("usr/local/bin/rokoku")),
            ("fonts", self.data.join("fonts/ukiyo")),
        ] {
            if is.exists() {
                steps.push(step)
            }
        }
        if self.home.join(".local/bin/xmonad").exists() && self.wants_xmonad(&from.commit, &to.commit)? {
            steps.push("xmonad");
        }
        println!("Building it beside the one you have. That takes some minutes, and you can go on working.\n");
        // The desktop comes first while it is in use.
        let done = Command::new("nice")
            .arg(&setup)
            .args(&steps)
            .env("KAZAHANA_INTO", &made)
            .current_dir(&tree)
            .stdin(Stdio::null())
            .status();
        if !done.is_ok_and(|s| s.success()) {
            return Err(format!(
                "{} could not be built: see above. The desktop you have was not changed. \
                    Once that is mended, go on with: watari update",
                to.name
            ));
        }
        point()?;
        self.tried(&made, &steps)?;
        point()?;
        Ok(made)
    }
    /// It takes the longest to build, and most versions change nothing in it.
    fn wants_xmonad(&self, from: &str, to: &str) -> Done<bool> {
        let pins = |c: &str| {
            says(&self.repo, &["show", &format!("{c}:setup.sh")]).map(|s| {
                s.lines()
                    .filter(|l| ["xmonad_", "contrib_", "extras_"].iter().any(|p| l.starts_with(p)))
                    .map(String::from)
                    .collect::<Vec<_>>()
            })
        };
        Ok(self.changes(from, to)?.iter().any(|c| c.path.starts_with("xmonad/") || c.path.starts_with("patches/"))
            || pins(from)? != pins(to)?)
    }
    /// Whether what was built starts at all.
    fn tried(&self, made: &Path, steps: &[&str]) -> Done {
        let number = at(&self.cache, fs::read_to_string(self.cache.join("tree/VERSION")))?;
        let wrong = |what: &str, said: String| {
            Err(format!(
                "the new {what} was built but does not work, so nothing was changed: {}",
                said.trim().lines().last().unwrap_or("it says nothing")
            ))
        };
        let room = made.join("tried");
        at(&room, fs::create_dir_all(&room))?;
        at(&room, fs::set_permissions(&room, fs::Permissions::from_mode(0o700)))?;
        let run = |file: &Path, args: &str| {
            let said = ran(
                Command::new("sh")
                    .args(["-c", &format!("exec 2>&1; timeout 5 \"$0\" {args}")])
                    .arg(file)
                    .env("XDG_RUNTIME_DIR", &room),
                b"",
                patience(10_000),
            );
            said.map_or_else(
                |e| (false, e.to_string()),
                |o| (o.status.success(), String::from_utf8_lossy(&o.stdout).into_owned()),
            )
        };
        let (_, said) = run(&made.join("usr/local/bin/watari"), "version");
        if said.trim() != format!("watari {}", number.trim()) {
            return wrong("Watari", said);
        }
        // Minato without a screen, as nobody may take the screen of this session: it says where it can be reached.
        for (step, name, file, args) in [
            ("minato", "Minato", "usr/bin/minato", "--headless -c true"),
            ("utakata", "Utakata", "usr/local/bin/utakata", "version"),
            ("rokoku", "Rokoku", "usr/local/bin/rokoku", "version"),
            ("xmonad", "xmonad", "home/compiled", "--check"),
        ] {
            if steps.contains(&step) {
                let (fine, said) = run(&made.join(file), args);
                if !(if step == "minato" { said.contains("WAYLAND_DISPLAY=") } else { fine }) {
                    return wrong(name, said);
                }
            }
        }
        gone(&room)
    }
    /// Its xmonad waits where the repository is, for the next login.
    pub(super) fn ready_parts(&self, made: &Path, to: &Version) -> Done {
        let own = self.own(&to.id)?;
        gone(&own)?;
        let source = self.cache.join("tree/xmonad/.config/xmonad");
        for (name, place) in self.parts() {
            let from = match name {
                "source" => source.join("xmonad"),
                "source-contrib" => source.join("xmonad-contrib"),
                "source-extras" => source.join("xmonad-extras"),
                _ => made.join("home").join(name),
            };
            if !made.join("home/compiled").is_file() || !from.exists() {
                continue;
            }
            if !from.is_dir() {
                copied(&from, &own.join(name))?;
            } else if fs::read(from.join(".git/river-port")).ok() != fs::read(place.join(".git/river-port")).ok() {
                at(&own, fs::create_dir_all(&own))?;
                words(answer(
                    Command::new("cp").args(["-a", "--reflink=auto"]).arg(&from).arg(own.join(name)),
                    b"",
                    patience(LONG),
                ))?;
            }
            point()?;
        }
        Ok(())
    }
}
