//! What is asked of git: one answer, one file of another version, and whether a tag or an address can
//! be trusted.

use super::*;
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::{fs, io};

fn git(dir: &Path, args: &[&str]) -> Command {
    let mut c = Command::new("git");
    // As in setup.sh: git never asks for a login, and gives up on a server that sends nothing for a minute.
    c.arg("-C").arg(dir).args(args).envs([
        // What only reads must not hold a lock either: killed at that moment, git would leave it behind.
        ("GIT_OPTIONAL_LOCKS", "0"),
        ("GIT_TERMINAL_PROMPT", "0"),
        ("GIT_ASKPASS", "false"),
        ("GIT_HTTP_LOW_SPEED_LIMIT", "1000"),
        ("GIT_HTTP_LOW_SPEED_TIME", "60"),
    ]);
    for v in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] {
        c.env_remove(v);
    }
    c
}
pub(super) fn says(dir: &Path, args: &[&str]) -> Done<String> {
    let said = answer(&mut git(dir, args), b"", patience(LONG)).map_err(|e| format!("git {}: {e}", args[0]))?;
    String::from_utf8(said)
        .map(|s| s.trim_end().to_string())
        .map_err(|_| "a file in the repository has a name that is not text".into())
}
pub(super) fn is_so(dir: &Path, args: &[&str]) -> bool {
    says(dir, args).is_ok()
}
/// Reads one blob after another from one git.
pub(super) struct Blobs {
    git: Child,
    ask: ChildStdin,
    said: BufReader<ChildStdout>,
    /// Whether this disk knows which files may be run: git tried it when it was cloned.
    modes: bool,
}
impl Blobs {
    pub(super) fn of(repo: &Path) -> Done<Blobs> {
        let mut git = words(
            git(repo, &["cat-file", "--batch"])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn(),
        )?;
        let (ask, said) = (git.stdin.take().unwrap(), BufReader::new(git.stdout.take().unwrap()));
        let modes = says(repo, &["config", "--type=bool", "--default=true", "core.fileMode"])? == "true";
        Ok(Blobs { git, ask, said, modes })
    }
    pub(super) fn get(&mut self, blob: &str) -> Done<Vec<u8>> {
        let mut read = || {
            writeln!(self.ask, "{blob}")?;
            let mut head = String::new();
            self.said.read_line(&mut head)?;
            let size = head
                .trim()
                .strip_prefix(&format!("{blob} blob "))
                .and_then(|n| n.parse::<usize>().ok())
                .ok_or(ErrorKind::NotFound)?;
            // A newline follows.
            let mut all = vec![0; size + 1];
            self.said.read_exact(&mut all)?;
            all.pop();
            Ok(all)
        };
        read().map_err(|e: io::Error| format!("git could not read a file of the other version: {e}"))
    }
    /// Whether this is what lies there. Nothing, if there should be nothing.
    pub(super) fn lies(&mut self, path: &Path, what: &Option<(String, String)>) -> Done<bool> {
        let here = fs::symlink_metadata(path).ok();
        Ok(match (what, here) {
            (None, None) => true,
            (Some((mode, blob)), Some(m)) if mode == "120000" => {
                m.is_symlink()
                    && fs::read_link(path)
                        .is_ok_and(|l| self.get(blob).is_ok_and(|b| b == l.as_os_str().as_encoded_bytes()))
            }
            (Some((mode, blob)), Some(m)) if m.is_file() => {
                (!self.modes || (mode == "100755") == (m.mode() & 0o100 != 0))
                    && at(path, fs::read(path))? == self.get(blob)?
            }
            _ => false,
        })
    }
    /// Whether something lies there that is of neither version.
    pub(super) fn is_own(&mut self, path: &Path, c: &Change) -> Done<bool> {
        Ok(there(path) && !self.lies(path, &c.was)? && !self.lies(path, &c.will)?)
    }
}
impl Drop for Blobs {
    fn drop(&mut self) {
        let _ = self.git.kill();
        let _ = self.git.wait();
    }
}

/// Whether somebody changed or added something in a source since the setup made it: its stamp is the
/// last thing that is written. What git ignores is only built there.
pub(super) fn changed(source: &Path) -> bool {
    let when = |p: &Path| fs::symlink_metadata(p).and_then(|m| m.modified());
    let Ok(made) = when(&source.join(".git/river-port")) else { return true };
    says(source, &["--git-dir=.git", "--work-tree=.", "ls-files", "-z", "--cached", "--others", "--exclude-standard"])
        .map_or(true, |all| {
            all.split('\0').filter(|f| !f.is_empty()).any(|f| when(&source.join(f)).is_ok_and(|w| w > made))
        })
}

pub(super) fn number_of(tag: &str) -> Option<[u32; 3]> {
    let n: Option<Vec<u32>> =
        tag.strip_prefix('v')?.split('.').map(|p| p.parse().ok().filter(|n: &u32| n.to_string() == p)).collect();
    n?.try_into().ok()
}
/// Nobody on the way may change what comes from there.
pub(super) fn trusted(address: &str) -> Done {
    let safe = ["https://", "ssh://", "file://", "/"].iter().any(|s| address.starts_with(s))
        || !address.contains("::")
            && !address.contains("://")
            && address.split_once(':').is_some_and(|(who, _)| !who.contains('/'));
    if safe {
        Ok(())
    } else {
        Err(format!(
            "updates come over https or ssh, or from a folder on this disk. This one has another address: {}",
            shown(address)
        ))
    }
}
/// Without the name and the password that may stand in it.
pub(super) fn shown(address: &str) -> String {
    match address.split_once("://") {
        Some((how, rest)) if how.starts_with("http") => {
            let host = rest.split('/').next().unwrap_or("");
            format!("{how}://{}", &rest[host.rfind('@').map_or(0, |at| at + 1)..])
        }
        _ => address.into(),
    }
}
