//! Which version is on, whether there is a newer one and what is new in it, also when Watari looks
//! by itself once a day.

use super::*;
use serde_json::{Value, json};
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) const DAY: u64 = 86_400;

pub(super) fn seconds() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Place {
    fn version(&self, commit: &str, tagged: bool) -> Done<Version> {
        let number = says(&self.repo, &["show", &format!("{commit}:VERSION")])
            .map_err(|_| format!("the version {:.8} has no file VERSION, so it cannot be taken this way", commit))?;
        if number_of(&format!("v{number}")).is_none() {
            return Err(format!("the file VERSION of {commit:.8} holds no number"));
        }
        let (short, commit) = (&commit[..8.min(commit.len())], commit.to_string());
        Ok(Version {
            id: format!("{number}-{short}"),
            name: if tagged { number } else { format!("{number} ({short})") },
            commit,
        })
    }
    pub(super) fn head(&self) -> Done<String> {
        says(&self.repo, &["rev-parse", "HEAD"])
    }
    /// Asks the server. It writes only into git's own store, where nothing else looks.
    pub(super) fn newer(&self) -> Done<Option<New>> {
        let r = &self.repo;
        let address = says(r, &["remote", "get-url", "origin"])
            .map_err(|_| format!("{} has no \"origin\", so there is nowhere to look", r.display()))?;
        trusted(&address)?;
        let from = shown(&address);
        if says(r, &["rev-parse", "--is-shallow-repository"])? == "true" {
            return Err(format!(
                "this folder was cloned without its history, so nobody can tell what is new. Get it first: \
                    git -C {} fetch --unshallow",
                sh(r)
            ));
        }
        says(
            r,
            &[
                "fetch",
                "-q",
                "--no-tags",
                "--no-write-fetch-head",
                "--prune",
                "origin",
                "+refs/heads/main:refs/kazahana/main",
                "+refs/tags/v*:refs/kazahana/tags/v*",
            ],
        )
        .map_err(|e| format!("{from} did not answer, so nothing was changed. {e}"))?;
        let mine: u32 =
            says(r, &["rev-list", "--count", "HEAD", "--not", "--glob=refs/kazahana"])?.parse().unwrap_or(0);
        if mine > 0 {
            return Err(format!(
                "{} has {mine} commit{} of your own, and only you can say how they go together with a new \
                    version: git -C {} pull --rebase origin main, then ./setup.sh there",
                r.display(),
                if mine == 1 { "" } else { "s" },
                sh(r)
            ));
        }
        let head = self.head()?;
        let after = |to: &str| to != head && is_so(r, &["merge-base", "--is-ancestor", &head, to]);
        if self.newest() {
            let main = says(r, &["rev-parse", "refs/kazahana/main"])?;
            return if after(&main) {
                Ok(Some(New {
                    version: self.version(&main, false)?,
                    from,
                    lines: self.news(&head, &main)?,
                    signed: false,
                    refused: None,
                }))
            } else {
                Ok(None)
            };
        }
        let all = says(r, &["for-each-ref", "--format=%(refname:lstrip=3)", "refs/kazahana/tags"])?;
        let mut tags: Vec<_> = all.lines().filter_map(|t| Some((number_of(t)?, t))).collect();
        tags.sort();
        let mut refused = None;
        for (_, tag) in tags.iter().rev() {
            let commit = says(r, &["rev-parse", &format!("refs/kazahana/tags/{tag}^{{commit}}")])?;
            if !after(&commit) {
                continue;
            }
            // One with a new key can wait behind the one that brings this key, and nobody can block the way there.
            let told = match self.signed(tag, &commit, &from) {
                Ok(told) => told,
                Err(why) => {
                    refused.get_or_insert(why);
                    continue;
                }
            };
            let version = self.version(&commit, true)?;
            if format!("v{}", version.name) != *tag {
                return Err(format!(
                    "{tag} calls itself {} inside. Something went wrong where it was made, so it was not taken",
                    version.name
                ));
            }
            if !is_so(r, &["merge-base", "--is-ancestor", &commit, "refs/kazahana/main"]) {
                return Err(format!(
                    "{tag} is not part of main at {from}, and nothing there would come after it. \
                        Something went wrong where it was made, so it was not taken"
                ));
            }
            // Somebody wrote down what is new, or else the commits say it.
            let lines: Vec<String> = told
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty() && *l != version.name)
                .map(|l| l.trim_start_matches(['-', '*', ' ']).to_string())
                .collect();
            return Ok(Some(New {
                version,
                from,
                lines: if lines.is_empty() { self.news(&head, &commit)? } else { lines },
                signed: true,
                refused,
            }));
        }
        refused.map_or(Ok(None), Err)
    }
    fn news(&self, from: &str, to: &str) -> Done<Vec<String>> {
        let all = says(&self.repo, &["log", "--no-merges", "--format=%s", &format!("{from}..{to}")])?;
        let mut lines: Vec<String> = all.lines().take(12).map(String::from).collect();
        let more = all.lines().count() - lines.len();
        if more > 0 {
            lines.push(format!("and {more} smaller or older changes"));
        }
        Ok(lines)
    }
    /// What is on now. One that was installed by hand gets a name, and becomes a version of its own.
    pub(super) fn on(&self, kept: &Kept) -> Done<Version> {
        let head = self.head()?;
        if let Some(on) = &kept.on
            && on.commit == head
            && version_of(&self.exe, &self.root).is_some()
            && versions(&self.root).join(&on.id).is_dir()
        {
            return Ok(on.clone());
        }
        let tagged = says(&self.repo, &["tag", "--points-at", &head])?.lines().any(|t| number_of(t).is_some());
        self.version(&head, tagged).map(|v| self.free(v))
    }
    /// The same version can be there already, built with other changes of the user's.
    pub(super) fn free(&self, mut v: Version) -> Version {
        let (first, mut n) = (v.id.clone(), 1);
        while there(&versions(&self.root).join(&v.id)) {
            n += 1;
            v.id = format!("{first}.{n}");
        }
        v
    }

    pub(super) fn seen(&self) -> Value {
        serde_json::from_str(&fs::read_to_string(self.state.join("update-looked")).unwrap_or_default())
            .unwrap_or_default()
    }
    pub(super) fn saw(&self, new: Option<&New>) -> Done {
        let seen = json!({"when": seconds(), "new": new.map(|n| &n.version.name), "told": self.seen()["told"]});
        words(write(&self.state.join("update-looked"), &format!("{seen}\n")))
    }
    /// At most once a day, also if the last time failed.
    pub(super) fn due(&self, now: u64, power: &str) -> bool {
        // A clock that was set back must not stop it for years.
        let last = self.seen()["when"].as_u64().filter(|w| *w <= now);
        self.daily() && power != "low" && last.is_none_or(|w| now - w >= DAY)
    }
    /// Looks, and returns what to say. Each new version is said once.
    pub(super) fn by_itself(&self) -> Option<(String, String)> {
        let mut seen = self.seen();
        seen["when"] = json!(seconds());
        write(&self.state.join("update-looked"), &format!("{seen}\n")).ok()?;
        let new = self.newer().ok()?;
        self.saw(new.as_ref()).ok()?;
        let new = new?;
        if seen["told"] == json!(new.version.commit) || self.kept().next.is_some() {
            return None;
        }
        seen = self.seen();
        seen["told"] = json!(new.version.commit);
        write(&self.state.join("update-looked"), &format!("{seen}\n")).ok()?;
        Some((
            format!("Kazahana {} is there", new.version.name),
            "Nothing was installed. What is new: watari update look".into(),
        ))
    }
}

impl New {
    pub(super) fn told(&self) -> String {
        format!(
            "New is {}, from {}:\n{}{}",
            self.version.name,
            self.from,
            self.lines.iter().map(|l| format!("  - {l}")).collect::<Vec<_>>().join("\n"),
            self.refused.as_ref().map_or(String::new(), |why| format!("\nSomething newer is there too: {why}."))
        )
    }
}
