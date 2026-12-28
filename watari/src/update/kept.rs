//! What is written down: which version is on, which waits and which was before, the settings of
//! `watari update`, and the lock that lets only one of them work at a time.

use super::*;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use std::{fs, thread};

pub(super) fn read_version(v: &Value) -> Option<Version> {
    let of = |k: &str| v[k].as_str().map(String::from);
    Some(Version { id: of("id")?, commit: of("commit")?, name: of("name")? })
}
pub(super) fn json_version(v: &Version) -> Value {
    json!({"id": v.id, "commit": v.commit, "name": v.name})
}
fn read_pair(v: &Value) -> Option<(String, String)> {
    Some((v[0].as_str()?.into(), v[1].as_str()?.into()))
}

impl Place {
    pub(super) fn kept(&self) -> Kept {
        let v: Value = serde_json::from_str(&fs::read_to_string(self.state.join("update.json")).unwrap_or_default())
            .unwrap_or_default();
        Kept {
            on: read_version(&v["on"]),
            next: read_version(&v["next"]),
            before: read_version(&v["before"]),
            stayed: read_pair(&v["stayed"]),
            stuck: v["stuck"].as_str().map(String::from),
            tell: read_pair(&v["tell"]),
        }
    }
    pub(super) fn keep(&self, k: &Kept) -> Done {
        let v = json!({
            "on": k.on.as_ref().map(json_version), "next": k.next.as_ref().map(json_version),
            "before": k.before.as_ref().map(json_version), "stayed": k.stayed, "stuck": k.stuck, "tell": k.tell
        });
        point()?;
        words(write(&self.state.join("update.json"), &format!("{v:#}\n")))?;
        // Written is written, whatever goes wrong next.
        let _ = point();
        Ok(())
    }
    /// Only one at a time. None if somebody else is at it.
    pub(super) fn alone(&self) -> Done<Option<Alone>> {
        let lock = self.state.join("update.lock");
        above(&lock)?;
        let f = at(&lock, fs::File::create(&lock))?;
        match f.try_lock() {
            Ok(()) => Ok(Some(Alone(f))),
            Err(fs::TryLockError::WouldBlock) => Ok(None),
            Err(fs::TryLockError::Error(e)) => Err(about(&lock, &e)),
        }
    }
    /// The same for a login. If another one is changing the files it waits for that, and only a
    /// moment if it is not sure. For a version that is being built nobody waits.
    pub(super) fn alone_soon(&self) -> Done<Option<Alone>> {
        let begun = Instant::now();
        loop {
            if let Some(alone) = self.alone()? {
                return Ok(Some(alone));
            }
            let long = if self.moving() {
                180_000
            } else if self.kept().next.is_some() {
                5_000
            } else {
                0
            };
            if begun.elapsed() >= patience(long) {
                return Ok(None);
            }
            thread::sleep(Duration::from_millis(50));
        }
    }
    fn setting(&self, name: &str) -> Option<String> {
        let all = fs::read_to_string(self.config.join("watari/update")).ok()?;
        all.lines().filter_map(|l| l.split_once('=')).find(|(n, _)| n.trim() == name).map(|(_, v)| v.trim().to_string())
    }
    /// The other lines stay as they are.
    pub(super) fn set(&self, name: &str, value: &str) -> Done {
        let file = self.config.join("watari/update");
        let all = fs::read_to_string(&file).unwrap_or_default();
        let others = all.lines().filter(|l| l.split_once('=').is_none_or(|(n, _)| n.trim() != name));
        words(write(
            &file,
            &others.chain([format!("{name} = {value}").as_str()]).map(|l| format!("{l}\n")).collect::<String>(),
        ))
    }
    pub(super) fn newest(&self) -> bool {
        self.setting("follow").is_some_and(|v| v == "newest")
    }
    pub(super) fn daily(&self) -> bool {
        self.setting("look").is_some_and(|v| v == "daily")
    }
    /// A folder in .git, so that git and stow see nothing of it.
    pub(super) fn own(&self, name: &str) -> Done<PathBuf> {
        let dir = says(&self.repo, &["rev-parse", "--git-path", "kazahana"])?;
        Ok(self.repo.join(dir).join(name))
    }
}
