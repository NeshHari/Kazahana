//! The change from one version to the next at a login, before a desktop starts, and the way back if it
//! cannot be finished. Each can be cut off at any point and done again.

use super::*;
use serde_json::{Value, json};
use std::fs;

impl Place {
    /// The way from one version to the other, for everything that is the user's. It can be cut off
    /// at any point and done again.
    pub(super) fn go(&self, from: &Version, to: &Version) -> Result<(), (String, String)> {
        let plain = |e: String| (e, "Try again: watari update".to_string());
        let marker = self.own("moving").map_err(plain)?;
        if there(&marker) {
            self.unlock().map_err(plain)?;
        }
        let head = self.head().map_err(plain)?;
        if head != from.commit && head != to.commit {
            return Err((
                format!("{} was brought to another version by hand", self.repo.display()),
                "Build that one: ./setup.sh there".into(),
            ));
        }
        let all = self.changes(&from.commit, &to.commit).map_err(plain)?;
        self.in_the_way(&all, to)?;
        let pair = json!([json_version(from), json_version(to)]);
        words(write(&marker, &pair.to_string())).and_then(|()| point()).map_err(plain)?;
        let steps = || {
            self.turn_files(&all, to, false)?;
            self.turn_parts(from, to)?;
            self.turn_git(&from.commit, &to.commit, &to.name)?;
            self.dotfiles(&all)
        };
        steps().map_err(plain)
    }
    /// Back to where `go` began, after it failed. It can be cut off and done again like `go`.
    /// Returns what became of files that were saved meanwhile.
    fn undo(&self, from: &Version, to: &Version) -> Done<Vec<String>> {
        let (moving, undoing) = (self.own("moving")?, self.own("undoing")?);
        if there(&moving) {
            // From here on nothing goes forward any more.
            at(&undoing, fs::rename(&moving, &undoing))?;
            point()?;
        } else {
            self.unlock()?;
        }
        let all = self.changes(&to.commit, &from.commit)?;
        // The parts first, as they need the least room.
        let parts = self.turn_parts(to, from);
        self.turn_files(&all, from, true)?;
        parts?;
        if self.head()? == to.commit {
            self.turn_git(&to.commit, &from.commit, &from.name)?;
        } else if self
            .differences(&["diff-index", "--cached", "-r", "-z", "--no-renames", &from.commit])?
            .iter()
            .any(|i| all.iter().any(|c| c.path == i.path && c.was == i.will))
        {
            // Git's list of the files was turned already, and what it calls the newest version was not.
            says(&self.repo, &["read-tree", "-i", "-m", &to.commit, &from.commit])?;
            point()?;
        }
        self.dotfiles(&all)?;
        let mine = self.rescued()?;
        settled()?;
        Ok(mine)
    }
    /// The two versions between which the files are.
    pub(super) fn pair(&self) -> Option<(Version, Version)> {
        let text = ["moving", "undoing"].iter().find_map(|m| fs::read_to_string(self.own(m).ok()?).ok())?;
        let v: Value = serde_json::from_str(&text).ok()?;
        Some((read_version(&v[0])?, read_version(&v[1])?))
    }
    /// Whether the files are on their way from one version to the other, or back.
    pub(super) fn moving(&self) -> bool {
        self.own("").is_ok_and(|own| ["moving", "undoing"].iter().any(|m| there(&own.join(m))))
    }
    /// What to say, and what to do, while that is so and nobody works on it.
    pub(super) fn unfinished(&self, kept: &Kept) -> Option<(String, String)> {
        self.moving().then(|| {
            let what = match (&kept.next, &kept.stayed) {
                (Some(_), Some((stayed, _))) => format!("{stayed}. The way back is not finished either"),
                _ => "the last change of the version is not finished".into(),
            };
            let why = kept.stuck.as_ref().map_or(String::new(), |e| format!(": {e}"));
            (
                format!("{what}{why}. Both versions of every file are kept"),
                "Once that is mended, or the disk has room again, log out and in, or: watari update".into(),
            )
        })
    }
    /// Before a desktop starts: takes the version that waits. Returns the one that is on then.
    pub(super) fn settle(&self) -> Option<Version> {
        let alone = self.alone_soon();
        // Only now, as another login may just have changed it.
        let mut kept = self.kept();
        let _alone = match alone {
            Ok(Some(alone)) => alone,
            Ok(None) => return kept.on,
            Err(e) => {
                eprintln!("watari: {e}");
                return kept.on;
            }
        };
        // Somebody may have lost the file that says it, but not in the middle.
        let two = if kept.on.is_none() { self.pair() } else { kept.on.clone().zip(kept.next.clone()) };
        let Some((on, next)) = two else {
            self.tidy(&kept);
            return kept.on;
        };
        kept.on = Some(on.clone());
        if !self.own("undoing").is_ok_and(|m| there(&m)) {
            let back = kept.before.as_ref().is_some_and(|b| b.id == next.id);
            let how = if back {
                "is back, as you asked."
            } else {
                "is on. If something is wrong with it, this brings back the one before: watari update back"
            };
            let done = Kept {
                on: Some(next.clone()),
                before: (!back).then(|| on.clone()),
                tell: Some((format!("Kazahana {}", next.name), format!("{} {how}", next.name))),
                ..Kept::default()
            };
            // One that cannot be written down is not taken: other programs would go by the old one.
            match self.go(&on, &next).and_then(|()| {
                settled().and_then(|()| self.keep(&done)).map_err(|e| (e, "Try again: watari update".into()))
            }) {
                Ok(()) => {
                    self.tidy(&done);
                    return done.on;
                }
                Err((why, mend)) => kept.stayed = Some((format!("{} could not be taken: {why}", next.name), mend)),
            }
            if self.moving()
                && let Err(e) = self.keep(&kept)
            {
                eprintln!("watari: {e}");
            }
        }
        let title = format!("Still Kazahana {}", on.name);
        let undone = if self.moving() { self.undo(&on, &next) } else { Ok(vec![]) };
        let (why, _) = kept
            .stayed
            .get_or_insert_with(|| (format!("{} could not be taken", next.name), "Try again: watari update".into()));
        match undone {
            Ok(mine) => *why = [vec![why.clone()], mine].concat().join(", and "),
            Err(e) => {
                eprintln!("watari: {e}");
                kept.stuck = Some(e);
                kept.tell = self.unfinished(&kept).map(|(why, mend)| (title, format!("{why}. {mend}")));
                if let Err(e) = self.keep(&kept) {
                    eprintln!("watari: {e}");
                }
                return Some(on);
            }
        }
        kept.tell = Some((title, format!("{why}. More: watari doctor")));
        (kept.next, kept.stuck) = (None, None);
        // If this cannot be written the next login finds everything undone, and only writes it.
        match self.keep(&kept) {
            Ok(()) => self.tidy(&kept),
            Err(e) => eprintln!("watari: {e}"),
        }
        kept.on
    }
    /// Nothing is on its way any more, and what is on needs no copy of its xmonad.
    pub(super) fn tidy(&self, kept: &Kept) {
        let Some(on) = kept.on.as_ref().filter(|_| self.moving()) else { return };
        let all = || {
            for said in self.rescued()? {
                eprintln!("watari: {said}");
            }
            gone(&self.own("files")?)?;
            gone(&self.own(&on.id)?)?;
            point()?;
            gone(&self.own("moving")?)?;
            gone(&self.own("undoing")?)
        };
        if let Err(e) = all() {
            eprintln!("watari: {e}");
        }
    }
}
