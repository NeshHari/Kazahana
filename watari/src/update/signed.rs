//! Whether a version comes from whoever makes Kazahana. Its tag carries a signature, as `git tag -s` makes it with an SSH
//! key, and the public half of that key is in this program (watari/signers). So the version that is on judges the next
//! one: somebody who takes over the address cannot bring a key along.
//!
//! OpenSSH checks it, and not `git verify-tag`, which would also take a key of another kind from the user's own keyring.

use super::*;

const BEGIN: &str = "-----BEGIN SSH SIGNATURE-----\n";
const END: &str = "-----END SSH SIGNATURE-----";

impl Place {
    /// What this tag says is new, once its signature fits. Nothing in it counts before that.
    pub(super) fn signed(&self, tag: &str, commit: &str, from: &str) -> Done<String> {
        let full = format!("refs/kazahana/tags/{tag}");
        let all = match says(&self.repo, &["cat-file", "-t", &full])?.as_str() {
            "tag" => says(&self.repo, &["cat-file", "tag", &full])?,
            _ => String::new(),
        };
        let (text, signature) = halves(&all).ok_or_else(|| {
            format!("{tag} at {from} is not signed, so nobody can tell who made it. It was not taken")
        })?;
        if !self.fits("ssh-keygen", text, signature)? {
            return Err(format!(
                "the signature of {tag} at {from} is from a key that your version does not know, or {tag} was \
                    changed after it was signed. It was not taken"
            ));
        }
        // A good signature of something else, put under this name.
        text.strip_prefix(&format!("object {commit}\ntype commit\ntag {tag}\n"))
            .and_then(|rest| rest.split_once("\n\n"))
            .map(|(_, news)| news.to_string())
            .ok_or_else(|| format!("the signature of {tag} at {from} was made for something else. It was not taken"))
    }
    /// Whether one of the keys in this program signed exactly this.
    pub(super) fn fits(&self, keygen: &str, text: &str, signature: &str) -> Done<bool> {
        if self.signers.lines().all(|l| l.trim().is_empty() || l.starts_with('#')) {
            return Err("your Watari was built without a key in watari/signers, so it cannot tell who made a \
                version, and takes none"
                .into());
        }
        // Looking and updating may do this at the same time.
        let [keys, made] = ["signers", "signature"].map(|f| self.cache.join(format!("{f}.{}", std::process::id())));
        let said = write(&keys, &self.signers).and_then(|()| write(&made, &format!("{signature}\n"))).and_then(|()| {
            ran(
                Command::new(keygen)
                    .args(["-Y", "verify", "-n", "git", "-I", "kazahana", "-f"])
                    .arg(&keys)
                    .arg("-s")
                    .arg(&made),
                text.as_bytes(),
                patience(10_000),
            )
        });
        for f in [keys, made] {
            let _ = fs::remove_file(f);
        }
        match said {
            Ok(said) => Ok(said.status.success()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                Err("ssh-keygen checks who made a version, and it is not installed: sudo pacman -S openssh".into())
            }
            Err(e) => Err(format!("the signature could not be checked, so nothing was taken. {e}")),
        }
    }
}

/// What was signed, and the signature. Git puts it at the end, and the last one counts.
pub(super) fn halves(tag: &str) -> Option<(&str, &str)> {
    let at = tag.rfind(&format!("\n{BEGIN}"))? + 1;
    tag.ends_with(END).then(|| tag.split_at(at))
}
