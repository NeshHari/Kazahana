//! What belongs to the user, brought from one version to another: the files of the repository, the
//! compiled xmonad, git's own idea of the version and the links in the home. login.rs says when.

use super::*;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, UNIX_EPOCH};
use std::{env, fs};

impl Place {
    pub(super) fn changes(&self, from: &str, to: &str) -> Done<Vec<Change>> {
        self.differences(&["diff-tree", "-r", "-z", "--no-renames", from, to])
    }
    pub(super) fn differences(&self, ask: &[&str]) -> Done<Vec<Change>> {
        let said = says(&self.repo, ask)?;
        let mut words = said.split('\0').filter(|w| !w.is_empty());
        let mut all = vec![];
        while let (Some(what), Some(path)) = (words.next(), words.next()) {
            let of: Vec<&str> = what.trim_start_matches(':').split(' ').collect();
            let [was, will, a, b, ..] = of[..] else { return Err("git answers in an unknown way".into()) };
            let file = |mode: &str, blob: &str| (mode != "000000").then(|| (mode.to_string(), blob.to_string()));
            all.push(Change { path: path.into(), was: file(was, a), will: file(will, b) });
        }
        Ok(all)
    }
    /// Where the setup links this file in the home, if its folder is one of those it links.
    fn at_home(&self, path: &str) -> Option<PathBuf> {
        let (folder, rest) = path.split_once('/')?;
        let all = fs::read_to_string(self.repo.join("stow-packages")).ok()?;
        let linked = all.split_whitespace().any(|p| p == folder) && !self.stays(folder, rest);
        linked.then(|| self.home.join(rest))
    }
    /// Whether the folder's own list of names says that this file is not for the home. Stow takes the lines as
    /// patterns; ours are plain names, with a \ before each dot.
    fn stays(&self, folder: &str, rest: &str) -> bool {
        let names = fs::read_to_string(self.repo.join(folder).join(".stow-local-ignore")).unwrap_or_default();
        let names: Vec<String> = names.lines().filter(|l| !l.starts_with('#')).map(|l| l.replace('\\', "")).collect();
        rest.split('/').any(|part| names.iter().any(|n| n == part))
    }
    fn ours(&self, p: &Path) -> bool {
        matches!((fs::canonicalize(p), fs::canonicalize(&self.repo)), (Ok(p), Ok(repo)) if p.starts_with(&repo))
    }
    /// Whether any file of this one's folder is linked: somebody may do without some of them.
    fn is_linked(&self, path: &str) -> bool {
        let folder = path.split('/').next().unwrap_or("");
        files(&self.repo.join(folder)).iter().take(4096).any(|f| self.ours(&self.home.join(f)))
    }
    /// Changes of the user's that a new version would overwrite: what to say, and what to do.
    pub(super) fn in_the_way(&self, all: &[Change], to: &Version) -> Result<(), (String, String)> {
        let mut blobs = Blobs::of(&self.repo).map_err(|e| (e, String::new()))?;
        let (mut mine, mut mend) = (vec![], vec![]);
        for c in all {
            let file = self.repo.join(&c.path);
            let own = !blobs
                .lies(&file, &c.was)
                .and_then(|was| Ok(was || blobs.lies(&file, &c.will)?))
                .map_err(|e| (e, String::new()))?;
            if own {
                mine.push(c.path.clone());
                let aside = format!("{}.mine", file.display());
                mend.push(match (&c.was, there(&file)) {
                    (Some(_), true) => format!(
                        "cp {} {} && git -C {} checkout HEAD -- {}",
                        sh(&file),
                        for_shell(&aside),
                        sh(&self.repo),
                        for_shell(&c.path)
                    ),
                    (Some(_), false) => format!("git -C {} checkout HEAD -- {}", sh(&self.repo), for_shell(&c.path)),
                    (None, _) => format!("mv {} {}", sh(&file), for_shell(&aside)),
                });
            } else if c.was.is_none()
                && let Some(link) = self.at_home(&c.path)
                && there(&link)
                && !self.ours(&link)
                && self.is_linked(&c.path)
            {
                mine.push(link.display().to_string());
                mend.push(format!("mv {} {}", sh(&link), for_shell(&format!("{}.mine", link.display()))));
            }
        }
        for (name, place) in self.parts().into_iter().filter(|(n, _)| n.starts_with("source")) {
            if self.own(&to.id).is_ok_and(|d| there(&d.join(name))) && there(&place) && changed(&place) {
                let aside = self::mine(&self.home.join(place.file_name().unwrap_or_default()));
                mine.push(place.strip_prefix(&self.repo).unwrap_or(&place).display().to_string());
                mend.push(format!("mv {} {}", sh(&place), sh(&aside)));
            }
        }
        if mine.is_empty() {
            return Ok(());
        }
        Err((
            format!(
                "{} brings its own {}, and yours is different. Yours stays, and nothing was updated",
                to.name,
                mine.join(", ")
            ),
            format!(
                "To go on, put yours aside, and afterwards copy back what you want of it:\n    {}",
                mend.join("\n    ")
            ),
        ))
    }
    /// Brings the files from one version to another. The new ones are all on the disk before the
    /// first changes places with the old one, which is kept under its number until everything is
    /// done: so a way back needs no room, and nothing that was saved meanwhile is lost. With `leave`,
    /// files that belong to neither version are passed over, and those that were kept come back.
    pub(super) fn turn_files(&self, all: &[Change], to: &Version, leave: bool) -> Done {
        let mut blobs = Blobs::of(&self.repo)?;
        let kept = self.own("files")?;
        at(&kept, fs::create_dir_all(&kept))?;
        // Older than anything that was built of them, so that xmonad finds itself up to date.
        let when = UNIX_EPOCH
            + Duration::from_secs(says(&self.repo, &["show", "-s", "--format=%ct", &to.commit])?.parse().unwrap_or(0));
        let just_now = |c: &Change| Err(format!("{} was changed just now. That is kept", c.path));
        let (mut to_do, mut new) = (vec![], vec![]);
        for (n, c) in all.iter().enumerate() {
            let (file, other) = (self.repo.join(&c.path), kept.join(n.to_string()));
            let own = blobs.is_own(&other, c)?;
            if own && !leave {
                return just_now(c);
            }
            if !own && blobs.lies(&file, &c.will)? {
                continue;
            }
            if !blobs.lies(&file, &c.was)? {
                if leave {
                    continue;
                }
                return just_now(c);
            }
            // A file that is not whole yet has another name.
            let half = beside_it(&other);
            if let Some((mode, blob)) = c.will.as_ref().filter(|_| !own)
                && !blobs.lies(&other, &c.will)?
            {
                let bytes = blobs.get(blob)?;
                gone(&half)?;
                if mode == "120000" {
                    at(&half, symlink(<std::ffi::OsStr as std::os::unix::ffi::OsStrExt>::from_bytes(&bytes), &half))?;
                } else {
                    at(&half, fs::write(&half, &bytes))?;
                    at(&half, fs::File::options().write(true).open(&half).and_then(|f| f.set_modified(when)))?;
                    at(
                        &half,
                        fs::set_permissions(
                            &half,
                            fs::Permissions::from_mode(if mode == "100755" { 0o755 } else { 0o644 }),
                        ),
                    )?;
                }
                new.push((half, other.clone()));
            }
            to_do.push((c, file, other, own || c.will.is_some()));
        }
        settled()?;
        for (half, other) in new {
            at(&other, fs::rename(&half, &other))?;
        }
        point()?;
        for (c, file, other, _) in to_do.iter().filter(|(.., comes)| !comes) {
            if let Some(link) = self.at_home(&c.path).filter(|l| l.is_symlink() && self.ours(l)) {
                gone(&link)?;
            }
            gone(other)?;
            moved(file, other)?;
            for dir in file.ancestors().skip(1).take_while(|d| *d != self.repo) {
                if fs::remove_dir(dir).is_err() {
                    break;
                }
            }
            point()?;
        }
        for (c, file, other, _) in to_do.iter().filter(|(.., comes)| *comes) {
            if c.was.is_some() {
                swapped(other, file)?
            } else {
                moved(other, file)?
            }
            point()?;
        }
        // What lay there is what was compared before, or else somebody was faster.
        for (c, _, other, _) in &to_do {
            if !leave && blobs.is_own(other, c)? {
                return just_now(c);
            }
        }
        Ok(())
    }
    /// Not every disk can do it, and it is better to know that before anything is built.
    pub(super) fn can_swap(&self) -> Done {
        let two = [self.own("one")?, self.own("other")?];
        for f in &two {
            words(write(f, ""))?;
        }
        let can = swapped(&two[0], &two[1]);
        two.iter().try_for_each(|f| gone(f))?;
        can.map_err(|e| {
            format!(
                "this disk cannot let two files change places in one step ({e}), and without \
            that something you save at that moment could be lost. By hand: git -C {} pull --ff-only origin \
            main, then ./setup.sh there",
                sh(&self.repo)
            )
        })
    }
    /// What was saved into a file at the moment it changed, and could not go back to its place, gets
    /// a place beside it.
    pub(super) fn rescued(&self) -> Done<Vec<String>> {
        let Some((from, to)) = self.pair() else { return Ok(vec![]) };
        let (mut blobs, kept, mut all) = (Blobs::of(&self.repo)?, self.own("files")?, vec![]);
        for (n, c) in self.changes(&from.commit, &to.commit)?.iter().enumerate() {
            let other = kept.join(n.to_string());
            if blobs.is_own(&other, c)? {
                let aside = mine(&self.repo.join(&c.path));
                moved(&other, &aside)?;
                all.push(format!("what you saved into {} at that moment is in {}", c.path, aside.display()));
            }
        }
        Ok(all)
    }
    /// What of xmonad is the user's own: its starter, the compiled settings, and the source they are compiled with.
    pub(super) fn parts(&self) -> [(&'static str, PathBuf); 5] {
        let source = self.repo.join("xmonad/.config/xmonad");
        let compiled = self
            .cache
            .ancestors()
            .nth(2)
            .unwrap_or(&self.cache)
            .join(format!("xmonad/xmonad-{}-linux", env::consts::ARCH));
        [
            ("xmonad", self.home.join(".local/bin/xmonad")),
            ("compiled", compiled),
            ("source", source.join("xmonad")),
            ("source-contrib", source.join("xmonad-contrib")),
            ("source-extras", source.join("xmonad-extras")),
        ]
    }
    /// Puts the parts that `to` brought in place, and keeps those of `from` for the way back.
    pub(super) fn turn_parts(&self, from: &Version, to: &Version) -> Done {
        let (old, new) = (self.own(&from.id)?, self.own(&to.id)?);
        for (name, place) in self.parts() {
            let (saved, new) = (old.join(name), new.join(name));
            if !there(&new) {
                continue;
            }
            let folder = new.is_dir();
            if place.exists() && !there(&saved) {
                above(&saved)?;
                if folder {
                    at(&place, fs::rename(&place, &saved))?
                } else {
                    copied(&place, &saved)?
                }
                point()?;
            }
            above(&place)?;
            if folder {
                at(&place, fs::rename(&new, &place))?
            } else {
                copied(&new, &place)?
            }
            point()?;
        }
        Ok(())
    }
    /// Tells git that the files are those of the other version now. What the user changed or
    /// added stays changed and added.
    pub(super) fn turn_git(&self, from: &str, to: &str, name: &str) -> Done {
        if self.head()? == to {
            return Ok(());
        }
        says(&self.repo, &["read-tree", "-i", "-m", from, to])?;
        point()?;
        says(&self.repo, &["update-ref", "-m", &format!("watari update: {name}"), "HEAD", to, from])?;
        point()?;
        Ok(())
    }
    /// Links what is new into the home, as the setup does it.
    pub(super) fn dotfiles(&self, all: &[Change]) -> Done {
        let log = self.state.join("update.log");
        let said = ran(
            Command::new(self.repo.join("setup.sh")).arg("dotfiles").env("HOME", &self.home).current_dir(&self.repo),
            b"",
            patience(120_000),
        );
        let said = said.map_or_else(|e| e.to_string().into_bytes(), |o| [o.stdout, o.stderr].concat());
        words(write(&log, &String::from_utf8_lossy(&said)))?;
        point()?;
        let new = all.iter().filter(|c| c.was.is_none());
        match new
            .filter_map(|c| Some((c, self.at_home(&c.path)?)))
            .find(|(c, link)| !self.ours(link) && self.is_linked(&c.path))
        {
            Some((_, link)) => Err(format!("{} could not be linked: see {}", link.display(), log.display())),
            None => Ok(()),
        }
    }
    /// A git that was killed leaves its locks, and then no other git changes anything.
    pub(super) fn unlock(&self) -> Done {
        let branch = says(&self.repo, &["rev-parse", "--symbolic-full-name", "HEAD"])?;
        for name in ["index", "HEAD", &branch] {
            let lock = says(&self.repo, &["rev-parse", "--git-path", &format!("{name}.lock")])?;
            gone(&self.repo.join(lock))?;
        }
        Ok(())
    }
}
