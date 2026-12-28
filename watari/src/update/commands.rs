//! What `watari update`, `look`, `back` and `json` do and say.

use super::*;
use serde_json::{Value, json};
use std::fs;

/// Files in /etc that the setup wrote from ours: the step that writes them again, and where they are.
const SYSTEM: [(&str, &str, &str); 3] = [
    ("keyd/default.conf", "keys", "etc/keyd/default.conf"),
    ("watari/greetd.toml", "login", "etc/greetd/config.toml"),
    ("vmware/vmware.c", "vmware", "usr/local/lib/watari/vmware.so"),
];

impl Place {
    fn begin(&self) -> Done<(Alone, Kept)> {
        let alone = self.alone()?.ok_or("another \"watari update\" is at work already")?;
        let kept = self.kept();
        // What is kept of the files must not be cleared away now.
        if let Some((why, mend)) = self.unfinished(&kept) {
            return Err(format!("{why}.\n{mend}"));
        }
        Ok((alone, kept))
    }
    /// Finishes what a power cut left half done, if nobody has logged in since.
    fn mend(&self) {
        if self.moving() {
            self.settle();
        }
    }
    pub(super) fn look(&self) -> Done {
        let kept = self.kept();
        if let Some((why, mend)) = self.unfinished(&kept) {
            return Err(format!("{why}.\n{mend}"));
        }
        let new = self.newer()?;
        println!("You have {}.", self.on(&kept)?.name);
        match &new {
            Some(n) if kept.next.as_ref().is_some_and(|v| v.commit == n.version.commit) => {
                println!("{} is ready: it is on when you log out and in again.", n.version.name)
            }
            Some(n) => println!("{}\nTo take it: watari update", n.told()),
            None => println!("There is nothing newer."),
        }
        self.saw(new.as_ref())
    }
    pub(super) fn update(&self) -> Done {
        self.mend();
        let (_alone, mut kept) = self.begin()?;
        let new = self.newer()?;
        self.saw(new.as_ref())?;
        let on = self.on(&kept)?;
        let Some(new) = new else {
            // Somebody had asked to go back, and thinks better of it.
            if kept.next.take().is_some() {
                (self.root_runs)(self, &["update", "turn", &self.root.display().to_string(), &on.id])?;
                self.keep(&kept)?;
                println!("You stay with {}.", on.name);
            } else {
                println!("You have {}, and there is nothing newer.", on.name);
            }
            return Ok(());
        };
        if let Some(next) = kept.next.as_ref().filter(|v| v.commit == new.version.commit) {
            // A setup by hand came between: then no login would find it.
            if version_of(&self.exe, &self.root).is_none() {
                (self.root_runs)(self, &["update", "turn", &self.root.display().to_string(), &next.id])?;
            }
            println!("{} is ready: it is on when you log out and in again.", new.version.name);
            return Ok(());
        }
        println!(
            "You have {}.\n{}\n{}\n",
            on.name,
            new.told(),
            if new.signed {
                "It is signed with a key that your version knows."
            } else {
                "It is not signed: whoever can write to that address decides what is built and run here."
            }
        );
        let all = self.changes(&on.commit, &new.version.commit)?;
        self.in_the_way(&all, &new.version).map_err(|(why, mend)| format!("{why}.\n{mend}"))?;
        self.can_swap()?;
        let made = self.build(&on, &new.version)?;
        let to = self.free(new.version);
        // Nothing of an earlier one may be taken for what is kept from now on.
        for old in fs::read_dir(self.own("")?).into_iter().flatten().flatten().filter(|e| {
            Some(e.file_name().to_string_lossy().into_owned()) != kept.before.as_ref().map(|b| b.id.clone())
        }) {
            for (name, _) in self.parts().iter().filter(|(n, _)| n.starts_with("source")) {
                let source = old.path().join(name);
                if there(&source) && changed(&source) {
                    let aside = mine(
                        &self
                            .own("")?
                            .with_file_name("kazahana-yours")
                            .join(format!("{}-{name}", old.file_name().display())),
                    );
                    moved(&source, &aside)?;
                    println!(
                        "You had changed the source of xmonad that came with an older version. Yours is kept: {}",
                        aside.display()
                    );
                }
            }
            gone(&old.path())?;
        }
        self.ready_parts(&made, &to)?;
        // From here on every watari asks which version is on.
        if kept.on.as_ref() != Some(&on) {
            kept.before = None
        }
        (kept.on, kept.next) = (Some(on.clone()), None);
        self.keep(&kept)?;
        println!("\nIt is built, and it starts. To put it into the system, sudo asks for your password.");
        let (root, made) = (self.root.display().to_string(), made.display().to_string());
        let mut place = vec!["update", "place", &root, &made, &to.id, &on.id];
        place.extend(kept.before.as_ref().map(|b| b.id.as_str()));
        (self.root_runs)(self, &place)?;
        (kept.next, kept.stayed) = (Some(to.clone()), None);
        self.keep(&kept)?;
        println!("\n{} is ready. Log out and in again, and it is on. Until then nothing changes here.", to.name);
        for (_, step, _) in
            SYSTEM.iter().filter(|(f, _, is)| all.iter().any(|c| c.path == *f) && self.root.join(is).exists())
        {
            println!(
                "After that, run this once, as its part in the system is new too: {} {step}",
                sh(&self.repo.join("setup.sh"))
            );
        }
        Ok(())
    }
    pub(super) fn back(&self) -> Done {
        self.mend();
        let (_alone, mut kept) = self.begin()?;
        let on = self.on(&kept)?;
        let turn = |id: &str| (self.root_runs)(self, &["update", "turn", &self.root.display().to_string(), id]);
        let Some(before) = kept.before.clone() else {
            if let Some(next) = kept.next.take() {
                turn(&on.id)?;
                self.keep(&kept)?;
                println!("{} is not taken. You stay with {}.", next.name, on.name);
                return Ok(());
            }
            return Err("there is no version to go back to: only the one before the last update is kept".into());
        };
        if let Some(next) = kept.next.take().filter(|n| n.id != before.id) {
            turn(&on.id)?;
            self.keep(&kept)?;
            println!(
                "{} is not taken. You stay with {}. To go back further, to {}: watari update back",
                next.name, on.name, before.name
            );
            return Ok(());
        }
        if kept.on.as_ref() != Some(&on) {
            return Err(format!(
                "{} was brought to another version by hand since the last update, so there is no way back from here",
                self.repo.display()
            ));
        }
        self.in_the_way(&self.changes(&on.commit, &before.commit)?, &before)
            .map_err(|(why, mend)| format!("{why}.\n{mend}"))?;
        println!("Back to {}. For its programs, sudo asks for your password.", before.name);
        turn(&before.id)?;
        kept.next = Some(before.clone());
        self.keep(&kept)?;
        println!("{} is ready. Log out and in again, and it is on.", before.name);
        Ok(())
    }
    /// For the settings: what is known without asking anybody.
    pub(super) fn json(&self) -> Done<Value> {
        let kept = self.kept();
        let unfinished = self.unfinished(&kept);
        let ready = kept.next.clone().filter(|_| unfinished.is_none());
        let name = |v: &Option<Version>| v.as_ref().map(|v| v.name.clone());
        Ok(json!({
            "version": self.on(&kept)?.name, "follow": if self.newest() { "newest" } else { "steady" },
            "daily": self.daily(), "new": self.seen()["new"], "ready": name(&ready), "back": name(&kept.before),
            "stayed": unfinished.or(kept.stayed).map(|s| s.0)
        }))
    }
}
