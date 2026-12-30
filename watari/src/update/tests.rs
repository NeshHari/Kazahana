//! Every promise of `watari update`, on a made-up machine: a bare folder stands for the root of the
//! system, a repository beside it for the one on the net, and a small script for setup.sh.

use super::*;
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::io::Write;
use std::ops::Range;
use std::os::unix::fs::PermissionsExt;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::path::Path;

/// What happens at the points that a command passes, counted from one.
#[derive(Default)]
struct Mishap {
    /// The power goes.
    cut: usize,
    /// Nothing can be written there.
    full: Range<usize>,
    /// Somebody does something else there.
    then: Option<(usize, Box<dyn Fn()>)>,
}
thread_local! {
    static PASSED: Cell<usize> = const { Cell::new(0) };
    static MISHAP: RefCell<Mishap> = const { RefCell::new(Mishap { cut: 0, full: 0..0, then: None }) };
}
pub(super) fn point() -> Done {
    let n = PASSED.get() + 1;
    PASSED.set(n);
    MISHAP.with_borrow(|m| {
        if let Some((at, what)) = &m.then
            && *at == n
        {
            what();
        }
        if m.cut == n {
            resume_unwind(Box::new("the power is gone"));
        }
        if m.full.contains(&n) { Err("the disk is full".into()) } else { Ok(()) }
    })
}
/// Whether it came as far as the first of it.
fn with(m: Mishap, what: impl FnOnce()) -> bool {
    let at =
        [m.cut, m.full.start, m.then.as_ref().map_or(0, |t| t.0)].into_iter().filter(|n| *n > 0).min().unwrap_or(0);
    PASSED.set(0);
    MISHAP.set(m);
    let ended = catch_unwind(AssertUnwindSafe(what));
    MISHAP.set(Mishap::default());
    match ended {
        Err(e) if e.downcast_ref::<&str>() != Some(&"the power is gone") => resume_unwind(e),
        _ => PASSED.get() >= at,
    }
}

/// Stands for the setup: it builds small scripts, each of which says its version.
const SETUP: &str = include_str!("../../../tests/check/stand-in-setup");

struct World(PathBuf);
impl Drop for World {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
        let _ = fs::remove_dir_all(self.0.with_extension("first"));
    }
}
impl World {
    /// A machine where 0.1.0 was installed by hand, and a repository that has 0.2.0 too.
    fn new(name: &str) -> World {
        let dir = env::temp_dir().join(format!("watari-update-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        for d in ["up", "home"] {
            fs::create_dir_all(dir.join(d)).unwrap();
        }
        let w = World(fs::canonicalize(&dir).unwrap());
        for f in [
            "niri/.config/niri/config.kdl",
            "niri/.config/niri/old.kdl",
            "niri/.config/niri/mine.kdl",
            "xmonad/.config/xmonad/xmonad.hs",
            "patches/x.patch",
            "scripts/run.sh",
        ] {
            w.up(f, &format!("{f} of 0.1.0\n"));
        }
        w.up("stow-packages", "niri\nxmonad\n");
        w.up(".gitignore", "xmonad/.config/xmonad/xmonad/\n");
        w.up("setup.sh", SETUP);
        w.up("VERSION", "0.1.0\n");
        w.run(
            "ssh-keygen -q -t ed25519 -N '' -f key; echo \"kazahana namespaces=\\\"git\\\" $(cat key.pub)\" >signers
            cd up; git init -qb main; git config gpg.format ssh; git config user.signingkey \"$PWD/../key\"; \
            git config tag.gpgSign true; chmod +x setup.sh scripts/run.sh; ln -s old.kdl \
            niri/.config/niri/which; git add -A; git commit -qm 'the first'; git tag v0.1.0 -m 0.1.0; cd ..; \
            git clone -q \"$PWD/up\" repo",
        );
        // What the setup would have installed.
        w.run(
            "x=repo/xmonad/.config/xmonad/xmonad; git init -q $x; echo '*.o' >$x/.gitignore; \
                cp repo/patches/x.patch $x/source; cp repo/patches/x.patch $x/.git/river-port
            mkdir -p data/fonts/ukiyo
            KAZAHANA_INTO=$PWD/root repo/setup.sh watari minato utakata rokoku xmonad; rm builds
            mkdir -p home/.local/bin cache/xmonad home/.config/watari; mv root/home/xmonad home/.local/bin/xmonad; \
                mv root/home/compiled cache/xmonad/xmonad-$(uname -m)-linux; rm -r root/home
            repo/setup.sh dotfiles; printf 'niri\\n# not this\\n' >home/.config/watari/without",
        );
        for f in [
            "niri/.config/niri/config.kdl",
            "niri/.config/niri/new.kdl",
            "xmonad/.config/xmonad/xmonad.hs",
            "patches/x.patch",
            "scripts/run.sh",
            "niri/not-for-the-home.toml",
        ] {
            w.up(f, &format!("{f} of 0.2.0\n"));
        }
        w.up("niri/.stow-local-ignore", "# only the settings\n\\.stow-local-ignore\nnot-for-the-home\\.toml\n");
        w.up("VERSION", "0.2.0\n");
        w.run(
            "cd up; git rm -q niri/.config/niri/old.kdl; ln -sfn new.kdl niri/.config/niri/which; git add -A; \
            git commit -qm 'the second'; git tag -a v0.2.0 -m 0.2.0 -m '- Rain on the bar' -m '- niri opens faster'",
        );
        w
    }
    fn up(&self, file: &str, text: &str) {
        let file = self.0.join("up").join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
    fn run(&self, line: &str) -> String {
        let who = ["AUTHOR", "COMMITTER"].map(|w| [(format!("GIT_{w}_NAME"), "a"), (format!("GIT_{w}_EMAIL"), "a@a")]);
        let said = Command::new("bash")
            .args(["-euc", line])
            .current_dir(&self.0)
            .envs(who.into_iter().flatten())
            .envs([("HOME", self.0.join("home"))])
            .output()
            .unwrap();
        assert!(
            said.status.success(),
            "{line}: {}{}",
            String::from_utf8_lossy(&said.stdout),
            String::from_utf8_lossy(&said.stderr)
        );
        String::from_utf8_lossy(&said.stdout).trim_end().to_string()
    }
    fn has(&self, file: &str) -> String {
        fs::read_to_string(self.0.join(file)).unwrap_or_else(|e| format!("{file}: {e}"))
    }
    /// What `watari` finds when it is started now.
    fn place(&self) -> Place {
        let of = |d: &str| self.0.join(d);
        Place {
            repo: of("repo"),
            home: of("home"),
            config: of("home/.config"),
            cache: of("cache/watari/update"),
            data: of("data"),
            state: of("state/watari"),
            root: of("root"),
            signers: self.has("signers"),
            exe: fs::canonicalize(of("root/usr/local/bin/watari")).unwrap(),
            root_runs: |_, args| as_root(&args[1..]).unwrap(),
        }
    }
    /// Logs in, as `first` does it: which version is on then.
    fn login(&self) -> String {
        let p = self.place();
        let folder = match version_of(&p.exe, &p.root) {
            None => p.root.clone(),
            Some(mine) => versions(&p.root).join(p.settle().map_or(mine, |v| v.id)),
        };
        assert!(!p.moving() && !p.own("files").unwrap().exists(), "nothing is left half done");
        self.whole(&folder);
        self.has("repo/VERSION").trim().into()
    }
    /// Everything is there, and all of one version: its programs, the files, the links, git, xmonad.
    fn whole(&self, folder: &Path) {
        let v = self.has("repo/VERSION").trim().to_string();
        let new = v == "0.2.0";
        assert_eq!(
            self.run(&format!(
                "cd {}; usr/local/bin/watari; usr/local/bin/utakata; usr/local/bin/rokoku; usr/bin/minato",
                sh(folder)
            )),
            format!("watari {v}\nutakata {v}\nrokoku {v}\nWAYLAND_DISPLAY=x {v}")
        );
        assert!(fs::read_to_string(folder.join("usr/share/watari/island/greeter.qml")).unwrap().contains(&v));
        for f in
            ["niri/.config/niri/config.kdl", "xmonad/.config/xmonad/xmonad.hs", "patches/x.patch", "scripts/run.sh"]
        {
            assert_eq!(self.has(&format!("repo/{f}")), format!("{f} of {v}\n"));
        }
        assert_eq!(
            self.run(
                "git -C repo log -1 --format=%s; git -C repo status --porcelain; git -C repo branch --show-current"
            ),
            if new { "the second\nmain" } else { "the first\nmain" }
        );
        assert_eq!(
            self.run("ls home/.config/niri; readlink repo/niri/.config/niri/which"),
            if new { "config.kdl\nmine.kdl\nnew.kdl\nnew.kdl" } else { "config.kdl\nmine.kdl\nold.kdl\nold.kdl" }
        );
        assert_eq!(self.has("home/.config/niri/config.kdl"), format!("niri/.config/niri/config.kdl of {v}\n"));
        assert!(self.run("cat cache/xmonad/xmonad-*-linux").contains(&format!("xmonad.hs of {v}")));
        assert!(self.has("home/.local/bin/xmonad").contains(&v));
        assert_eq!(self.has("repo/xmonad/.config/xmonad/xmonad/source"), format!("patches/x.patch of {v}\n"));
        // xmonad compiles itself at its start if a file is newer than what was compiled.
        assert_eq!(
            self.run("find repo/xmonad/.config/xmonad/xmonad.hs -newer \"$(echo cache/xmonad/xmonad-*-linux)\""),
            ""
        );
        assert!(self.run("[ -x repo/scripts/run.sh ]; root/usr/local/bin/watari").starts_with("watari 0."));
        assert_eq!(self.has("home/.config/watari/without"), "niri\n# not this\n");
    }
    /// All that is the user's and the system's, to see that nothing changed.
    fn everything(&self) -> String {
        self.run(
            "for d in repo home root cache/xmonad; do (cd $d; find . -path ./.git -prune -o -print | LC_ALL=C \
                sort | while read -r f; do
            if [ -L \"$f\" ]; then readlink \"$f\"; elif [ -f \"$f\" ]; then cksum \"$f\"; else echo \"$f\"; \
                fi; done); done; git -C repo rev-parse HEAD; git -C repo status --porcelain",
        )
    }
}

#[test]
fn to_the_next_version_and_back() {
    let w = World::new("whole");
    let before = w.everything();
    w.place().look().unwrap();
    assert_eq!(w.everything(), before, "looking changes nothing");
    let new = w.place().newer().unwrap().unwrap();
    let up = w.0.join("up").display().to_string();
    assert_eq!(new.told(), format!("New is 0.2.0, from {up}:\n  - Rain on the bar\n  - niri opens faster"));
    w.place().update().unwrap();
    // The session that runs keeps its files, and its programs are still there.
    assert_eq!(
        w.run("cat repo/VERSION home/.config/niri/config.kdl; git -C repo status --porcelain"),
        "0.1.0\nniri/.config/niri/config.kdl of 0.1.0"
    );
    let on = w.place().kept().on.unwrap();
    assert_eq!(
        (on.name.as_str(), w.run(&format!("root/usr/local/lib/kazahana/{}/usr/local/bin/watari", on.id))),
        ("0.1.0", "watari 0.1.0".into())
    );
    assert!(w.place().said().unwrap().contains("0.2.0 is ready"));
    assert_eq!(w.login(), "0.2.0");
    assert_eq!(w.run("ls -A home | tr '\\n' ' '"), ".config .local", "a file that stow leaves out is not missed");
    // What was installed by hand, and the new one has no more, is the setup's to remove.
    assert_eq!(
        w.run("root/usr/local/bin/watari; ls root/usr/local/share; cat cache/watari/update/builds"),
        "watari 0.2.0\nonly-0.1.0\nonly-0.2.0\n0.2.0 packages watari minato utakata rokoku fonts xmonad"
    );
    assert!(w.place().kept().tell.unwrap().1.contains("watari update back"));
    assert_eq!(
        w.place().json().unwrap(),
        json!({
            "version": "0.2.0", "follow": "steady", "daily": false, "new": "0.2.0", "ready": null,
            "back": "0.1.0", "stayed": null
        })
    );
    w.place().update().unwrap();
    assert_eq!(w.place().kept().next, None, "there is nothing newer");

    w.place().back().unwrap();
    assert_eq!(w.has("repo/VERSION"), "0.2.0\n", "not under a running session");
    assert_eq!(w.login(), "0.1.0");
    assert_eq!(
        w.run("root/usr/local/bin/watari; ls root/usr/local/share; grep -c . cache/watari/update/builds"),
        "watari 0.1.0\nonly-0.1.0\n1",
        "nothing was built for it"
    );
    assert!(w.place().back().is_err(), "only one version back");
    w.place().update().unwrap();
    assert_eq!(w.login(), "0.2.0");
}

#[test]
fn one_can_think_better_of_it() {
    let w = World::new("better");
    w.place().update().unwrap();
    w.place().back().unwrap();
    assert_eq!((w.run("root/usr/local/bin/watari"), w.login()), ("watari 0.1.0".into(), "0.1.0".into()));
    w.place().update().unwrap();
    assert_eq!(w.login(), "0.2.0");
    w.place().back().unwrap();
    w.place().update().unwrap();
    assert_eq!((w.run("root/usr/local/bin/watari"), w.login()), ("watari 0.2.0".into(), "0.2.0".into()));
    w.place().back().unwrap();
    assert_eq!(w.login(), "0.1.0");
}

/// A setup by hand made /usr/local/bin/watari a file of its own again. Then no login takes the version that waits.
#[test]
fn a_program_put_there_by_hand_does_not_hold_up_the_next_version() {
    let w = World::new("byhand");
    let by_hand = "cd root/usr/local/bin; cp --remove-destination \"$(readlink -f ../lib/kazahana/0.1.0-*/usr/local/bin/watari)\" watari";
    w.place().update().unwrap();
    w.run(by_hand);
    let p = w.place();
    assert_eq!(version_of(&p.exe, &p.root), None, "a login takes nothing now");
    w.place().update().unwrap();
    assert_eq!(w.login(), "0.2.0");
    // With nothing waiting, what was put there is what the next way back brings.
    w.run("cd root/usr/local/bin; sed 's/0.2.0/0.2.0 by hand/' watari >x; chmod +x x; mv -fT x watari");
    w.run("cd up; echo 0.3.0 >VERSION; git commit -qam 'the third'; git tag v0.3.0 -m 0.3.0");
    w.place().update().unwrap();
    let on = w.place().kept().on.unwrap().id;
    assert_eq!(w.run(&format!("root/usr/local/lib/kazahana/{on}/usr/local/bin/watari")), "watari 0.2.0 by hand");
}

/// The way back stays until the next version is on, also if putting that into the system is cut off.
#[test]
fn a_third_version_that_is_not_taken_leaves_the_way_back() {
    let ready = |w: &World| {
        w.place().update().unwrap();
        assert_eq!(w.login(), "0.2.0");
        w.run("cd up; echo 0.3.0 >VERSION; git commit -qam 'the third'; git tag v0.3.0 -m 0.3.0");
    };
    let back = |w: &World| {
        if w.place().kept().next.is_some() {
            w.place().back().unwrap();
        }
        assert_eq!(w.place().json().unwrap()["back"], "0.1.0");
        w.place().back().unwrap();
        assert_eq!((w.login(), w.run("root/usr/local/bin/watari")), ("0.1.0".into(), "watari 0.1.0".into()));
    };
    let w = World::new("third");
    ready(&w);
    w.place().update().unwrap();
    back(&w);
    at_every_point("cut-third", ready, cut, |w| w.place().update().unwrap(), back);
}

#[test]
fn a_file_that_only_may_be_run_now_changes_too() {
    let w = World::new("mode");
    w.place().update().unwrap();
    w.login();
    w.run(
        "cd up; chmod -x scripts/run.sh; chmod +x niri/.config/niri/mine.kdl; echo 0.3.0 >VERSION; \
        git commit -qam 'the third'; git tag v0.3.0 -m 0.3.0",
    );
    let modes = |w: &World| {
        w.run(
            "cd repo; git status --porcelain; for f in scripts/run.sh niri/.config/niri/mine.kdl; \
            do [ -x $f ] && echo yes || echo no; done; cat VERSION",
        )
    };
    let settled = |w: &World| {
        w.place().settle();
        modes(w)
    };
    // The same bytes, but somebody's own all the same.
    w.run(
        "chmod -x repo/scripts/run.sh; chmod +x repo/patches/x.patch; echo x >>up/patches/x.patch; \
        git -C up commit -qam x; git -C up tag -f v0.3.0 -m 0.3.0",
    );
    let e = w.place().update().unwrap_err();
    assert!(e.contains("its own patches/x.patch, and yours"), "{e}");
    w.run("git -C repo checkout -q HEAD -- .");
    w.place().update().unwrap();
    assert_eq!(settled(&w), "no\nyes\n0.3.0");
    w.place().back().unwrap();
    assert_eq!(settled(&w), "yes\nno\n0.2.0");
    // Where files have no such mode, git says so and looks at the bytes only.
    w.run("git -C repo config core.fileMode false; chmod -x repo/scripts/run.sh");
    w.place().update().unwrap();
    assert_eq!(settled(&w), "no\nno\n0.3.0");
}

/// Until the login git's list of the files is only read. Otherwise git holds it for a moment, and a power cut just then
/// leaves that lock behind: no login could take a version any more.
#[test]
fn an_update_never_holds_the_list_of_git() {
    let w = World::new("list");
    // Git would write down that these are still the same.
    w.run("touch -d '1 hour ago' repo/patches/x.patch repo/VERSION");
    let list = || fs::read(w.0.join("repo/.git/index")).unwrap();
    let before = list();
    w.place().look().unwrap();
    w.place().said().unwrap();
    w.place().update().unwrap();
    assert!(before == list(), "git wrote its list of the files");
    assert_eq!(w.login(), "0.2.0");
}

#[test]
fn a_second_login_waits_for_the_first() {
    let w = World::new("two");
    for n in [1, 4, 9, 14, 18] {
        w.place().update().unwrap();
        let (here, came) = std::sync::mpsc::channel();
        let first = w.place();
        let first = thread::spawn(move || {
            let wait = move || {
                here.send(()).unwrap();
                thread::sleep(Duration::from_millis(400));
            };
            with(Mishap { then: Some((n, Box::new(wait))), ..Mishap::default() }, || {
                assert_eq!(first.settle().unwrap().name, "0.2.0")
            });
        });
        came.recv().unwrap();
        assert_eq!(w.login(), "0.2.0", "at point {n}");
        first.join().unwrap();
        w.place().back().unwrap();
        assert_eq!(w.login(), "0.1.0");
    }
    // But nobody waits while a new version is built, which takes minutes.
    let _alone = w.place().alone().unwrap().unwrap();
    let begun = std::time::Instant::now();
    assert_eq!(w.place().settle().unwrap().name, "0.1.0");
    assert!(begun.elapsed() < Duration::from_secs(1));
}

#[test]
fn what_cannot_be_built_or_reached_changes_nothing() {
    let w = World::new("fails");
    let before = w.everything();
    let fails = |why: &str| {
        let e = w.place().update().unwrap_err();
        assert!(e.contains(why), "{e}");
        assert_eq!(w.everything(), before);
        assert_eq!(w.login(), "0.1.0");
    };
    w.run("mv up away");
    fails("did not answer");
    w.run("mv away up; cd up; touch broken; git add -A; git commit -qm broken; git tag -f v0.2.0 -m x");
    fails("could not be built");
    // It builds, but what comes out does not start.
    w.run("cd up; git rm -q broken; echo nothing >says; git add -A; git commit -qm silent; git tag -f v0.2.0 -m x");
    fails("does not work");
    w.run("cd up; git rm -q says; echo 0.3.0 >VERSION; git commit -qam x; git tag -f v0.2.0 -m x");
    fails("calls itself 0.3.0");
    w.run("cd up; echo 0.2.0 >VERSION; git commit -qam 'the second'; git tag -f v0.2.0 -m x");
    // Without the password the system keeps the old one, too.
    let mut p = w.place();
    p.root_runs = |_, _| Err("no password".into());
    assert_eq!(p.update().unwrap_err(), "no password");
    assert_eq!((w.everything(), w.login()), (before, "0.1.0".into()));
    w.place().update().unwrap();
    assert_eq!(w.login(), "0.2.0");
}

/// Does `what` again and again on a machine that `ready` prepared, and each time the mishap comes one
/// point later. `after` is what must be possible then.
fn at_every_point(
    name: &str,
    ready: impl Fn(&World),
    mishap: impl Fn(&World, usize) -> Mishap,
    what: impl Fn(&World),
    after: impl Fn(&World),
) {
    let w = World::new(name);
    ready(&w);
    let first = w.0.with_extension("first");
    let copy = |from: &Path, to: &Path| {
        let _ = fs::remove_dir_all(to);
        assert!(Command::new("cp").arg("-a").arg(from).arg(to).status().unwrap().success());
    };
    copy(&w.0, &first);
    let mut n = 1;
    while with(mishap(&w, n), || what(&w)) {
        println!("{name}: at point {n}");
        after(&w);
        copy(&first, &w.0);
        n += 1;
    }
    println!("{name}: {} points", n - 1);
    assert!(n > 10, "there were only {n} points");
}
fn cut_at(n: usize) -> Mishap {
    Mishap { cut: n, ..Mishap::default() }
}
fn cut(_: &World, n: usize) -> Mishap {
    cut_at(n)
}

#[test]
fn a_power_cut_while_it_is_built_and_installed() {
    at_every_point(
        "cut-update",
        |_| {},
        cut,
        |w| w.place().update().unwrap(),
        |w| {
            w.login();
            w.place().update().unwrap();
            assert_eq!(w.login(), "0.2.0");
        },
    );
}

#[test]
fn a_power_cut_at_the_login() {
    at_every_point(
        "cut-login",
        |w| w.place().update().unwrap(),
        cut,
        |w| drop(w.login()),
        |w| {
            assert_eq!(w.login(), "0.2.0");
            w.place().back().unwrap();
            assert_eq!(w.login(), "0.1.0");
        },
    );
}

#[test]
fn a_power_cut_on_the_way_back() {
    let ready = |w: &World| {
        w.place().update().unwrap();
        w.login();
    };
    let back = |w: &World| {
        w.place().back().unwrap();
        w.login();
    };
    at_every_point("cut-back", ready, cut, back, |w| {
        if w.login() == "0.2.0" {
            w.place().back().unwrap();
            w.login();
        }
        assert_eq!(w.has("repo/VERSION"), "0.1.0\n");
    });
}

#[test]
fn a_power_cut_and_then_a_text_console() {
    // Nobody logs in to the desktop first, and git was killed too.
    at_every_point(
        "cut-console",
        |w| w.place().update().unwrap(),
        cut,
        |w| drop(w.login()),
        |w| {
            w.run("[ ! -e repo/.git/kazahana/moving ] || touch repo/.git/index.lock repo/.git/refs/heads/main.lock");
            w.place().update().unwrap();
            assert_eq!(w.login(), "0.2.0");
        },
    );
}

/// The disk is full for so many points at any moment of the login, and so for the way back too: what
/// is the user's is still somewhere, nothing is called finished that is not, and with room again it is.
fn a_full_disk_at_the_login(name: &str, long: usize) {
    let ready = |w: &World| {
        w.place().update().unwrap();
        w.run("echo mine >repo/xmonad/.config/xmonad/xmonad/mine.o");
    };
    let mine = |w: &World| w.run("grep -rlx mine repo --include=mine.o || true").lines().count();
    at_every_point(
        name,
        ready,
        |_, n| Mishap { full: n..n.saturating_add(long), ..Mishap::default() },
        |w| drop(w.place().settle()),
        |w| {
            let p = w.place();
            assert_eq!(mine(w), 1, "the source that was changed is there");
            if !p.moving() {
                let on = p.kept().on.unwrap();
                assert_eq!(w.has("repo/VERSION").trim(), on.name);
                w.whole(&versions(&p.root).join(on.id));
            } else {
                assert!(
                    p.said().unwrap_err().0.contains("not finished") && p.look().unwrap_err().contains("not finished")
                );
                assert_eq!(p.json().unwrap()["ready"], json!(null));
            }
            let on = w.login();
            assert_eq!(w.place().kept().on.unwrap().name, on);
            assert!(!w.place().moving() && mine(w) == 1);
            w.place().update().unwrap();
            assert_eq!(w.login(), "0.2.0");
        },
    );
}
#[test]
fn a_disk_that_is_full_once() {
    a_full_disk_at_the_login("full-once", 1);
}
#[test]
fn a_disk_that_is_full_for_the_way_back_too() {
    a_full_disk_at_the_login("full-twice", 2);
}
#[test]
fn a_disk_that_is_full_for_some_steps() {
    a_full_disk_at_the_login("full-some", 6);
}
#[test]
fn a_disk_that_stays_full() {
    a_full_disk_at_the_login("full-always", usize::MAX);
}

/// Somebody saves files at any moment of the login: one that the new version changes, one that it
/// brings, one that it has no more, and one of xmonad's source. And then the power goes, or the disk is full.
fn a_late_save(name: &str, and: impl Fn(usize) -> Mishap) {
    let save = |w: &World| {
        let w = w.0.join("repo");
        let there: [(&str, bool); 4] = [
            ("niri/.config/niri/config.kdl", true),
            ("niri/.config/niri/new.kdl", false),
            ("niri/.config/niri/old.kdl", false),
            ("xmonad/.config/xmonad/xmonad/late", true),
        ];
        let files =
            there.map(|(f, in_place)| (w.join(f), in_place, w.join("../saved").join(f.rsplit('/').next().unwrap())));
        Box::new(move || {
            fs::create_dir_all(files[0].2.parent().unwrap()).unwrap();
            for (f, in_place, copy) in &files {
                // Some programs write into the file, and others put a new one in its place.
                let new = if *in_place { f.clone() } else { f.with_extension("tmp") };
                if fs::write(&new, format!("mine {}\n", copy.display())).is_ok() {
                    fs::rename(&new, f).unwrap();
                    fs::write(copy, "").unwrap();
                }
            }
        })
    };
    // What was saved, and is not in the repository any more, or only where nobody would look.
    let lost = |w: &World, but: &str| {
        w.run(&format!(
            "for f in $PWD/saved/*; do grep -rqx \"mine $PWD/repo/../saved/${{f##*/}}\" repo {but} \
            || echo ${{f##*/}}; done"
        ))
    };
    at_every_point(
        name,
        |w| w.place().update().unwrap(),
        |w, n| Mishap { then: Some((n, save(w))), ..and(n) },
        |w| drop(w.place().settle()),
        |w| {
            assert_eq!(lost(w, ""), "", "right after it");
            w.place().settle();
            let p = w.place();
            assert_eq!(p.kept().on.unwrap().name, w.has("repo/VERSION").trim());
            assert_eq!((p.moving(), lost(w, "--exclude-dir=files").as_str()), (false, ""), "after the next login");
            // Not only somewhere, but where they were saved.
            assert_eq!(
                w.run("for f in saved/*.kdl; do grep -qx 'mine .*' repo/niri/.config/niri/${f##*/} || echo $f; done"),
                ""
            );
            let _ = w.place().update();
            w.place().settle();
            assert_eq!(lost(w, "--exclude-dir=files"), "", "after another update");
        },
    );
}
#[test]
fn a_file_saved_during_the_login_stays() {
    a_late_save("late", |_| Mishap::default());
}
#[test]
fn a_file_saved_before_the_power_goes_stays() {
    a_late_save("late-cut", |n| cut_at(n + 1));
}
#[test]
fn a_file_saved_while_the_disk_is_full_stays() {
    a_late_save("late-full", |n| Mishap { full: n + 2..n + 4, ..Mishap::default() });
}

#[test]
fn a_program_that_still_writes_into_the_old_file_loses_nothing() {
    let w = World::new("open");
    w.place().update().unwrap();
    let file = w.0.join("repo/niri/.config/niri/config.kdl");
    // It has the file open since before the login, and writes when the new one is in place. Then the power goes.
    let open = fs::File::options().append(true).open(&file).unwrap();
    let p = w.place();
    p.go(&p.kept().on.unwrap(), &p.kept().next.unwrap()).unwrap();
    writeln!(&open, "mine").unwrap();
    p.settle();
    assert_eq!(
        (w.has("repo/VERSION"), w.has("repo/niri/.config/niri/config.kdl")),
        ("0.1.0\n".into(), "niri/.config/niri/config.kdl of 0.1.0\nmine\n".into())
    );
    // The same after the new version was written down.
    w.run("git -C repo checkout -q HEAD -- niri");
    w.place().update().unwrap();
    let open = fs::File::options().append(true).open(&file).unwrap();
    let p = w.place();
    let (on, next) = (p.kept().on.unwrap(), p.kept().next.unwrap());
    p.go(&on, &next).unwrap();
    writeln!(&open, "mine").unwrap();
    p.tidy(&Kept { on: Some(next), ..Kept::default() });
    assert_eq!(
        w.run("cat repo/niri/.config/niri/config.kdl{,.mine}"),
        "niri/.config/niri/config.kdl of 0.2.0\nniri/.config/niri/config.kdl of 0.1.0\nmine"
    );
}

#[test]
fn a_changed_source_of_xmonad_is_never_cleared_away() {
    let w = World::new("source");
    let source = "repo/xmonad/.config/xmonad/xmonad";
    w.place().update().unwrap();
    w.run(&format!("echo mine >{source}/Mine.hs"));
    assert_eq!(w.place().settle().unwrap().name, "0.1.0");
    let (why, mend) = w.place().said().unwrap_err();
    assert!(
        why.contains("0.2.0 brings its own xmonad/.config/xmonad/xmonad") && mend.contains("home/xmonad.mine"),
        "{why}{mend}"
    );
    w.run(mend.lines().last().unwrap());
    w.place().update().unwrap();
    assert_eq!(w.login(), "0.2.0");
    assert_eq!(w.has("home/xmonad.mine/Mine.hs"), "mine\n");
    // One that is changed only after it was kept for the way back is put aside before it goes.
    w.run("x=$(echo repo/.git/kazahana/0.1.0-*); cp -a home/xmonad.mine $x/source; echo mine too >$x/source/Mine.hs");
    w.run("cd up; echo 0.3.0 >VERSION; git commit -qam 'the third'; git tag v0.3.0 -m 0.3.0");
    w.place().update().unwrap();
    w.place().settle();
    w.run("cd up; echo 0.4.0 >VERSION; git commit -qam 'the fourth'; git tag v0.4.0 -m 0.4.0");
    w.place().update().unwrap();
    assert_eq!(w.run("cat repo/.git/kazahana-yours/0.1.0-*/Mine.hs; git -C repo status --porcelain"), "mine too");
}

#[test]
fn a_login_goes_on_without_the_file_that_says_what_is_on() {
    at_every_point(
        "no-state",
        |w| w.place().update().unwrap(),
        cut,
        |w| drop(w.place().settle()),
        |w| {
            fs::remove_file(w.0.join("state/watari/update.json")).unwrap();
            w.place().settle();
            assert!(!w.place().moving());
            assert_eq!(w.run("git -C repo status --porcelain"), "");
        },
    );
}

#[test]
fn ones_own_changes_stay() {
    let w = World::new("own");
    // Not in the way: a changed file, one that git was told of, and a module of one's own for xmonad.
    w.run(
        "cd repo; echo mine >>niri/.config/niri/mine.kdl; echo mine >added; git add added; \
        echo mine >xmonad/.config/xmonad/Mine.hs",
    );
    let own = |w: &World| {
        w.run(
            "cd repo; tail -n 1 niri/.config/niri/mine.kdl; cat added xmonad/.config/xmonad/Mine.hs; \
            git status --porcelain; cat ../home/.config/watari/without",
        )
    };
    let mine = own(&w);
    w.place().update().unwrap();
    w.place().settle();
    assert_eq!((w.has("repo/VERSION").as_str(), own(&w)), ("0.2.0\n", mine.clone()));
    assert_eq!(
        w.run(
            "cd cache/watari/update/tree; cat xmonad/.config/xmonad/Mine.hs niri/.config/niri/mine.kdl | grep -c ^mine"
        ),
        "2",
        "it is built with them"
    );
    assert!(w.place().said().unwrap().contains("added, niri/.config/niri/mine.kdl"));
    w.place().back().unwrap();
    w.place().settle();
    assert_eq!((w.has("repo/VERSION").as_str(), own(&w)), ("0.1.0\n", mine));
}

#[test]
fn a_file_in_the_way_is_named_and_stays() {
    let w = World::new("way");
    for (change, file, mend) in [
        (
            "echo mine >>repo/niri/.config/niri/config.kdl",
            "niri/.config/niri/config.kdl",
            "checkout HEAD -- niri/.config/niri/config.kdl",
        ),
        ("rm repo/scripts/run.sh", "scripts/run.sh", "checkout HEAD -- scripts/run.sh"),
        ("echo mine >repo/niri/.config/niri/new.kdl", "niri/.config/niri/new.kdl", "new.kdl.mine"),
        ("echo mine >home/.config/niri/new.kdl", "home/.config/niri/new.kdl", "new.kdl.mine"),
        ("echo mine >>repo/niri/.config/niri/old.kdl", "niri/.config/niri/old.kdl", "old.kdl.mine"),
    ] {
        w.run(change);
        let before = w.everything();
        let e = w.place().update().unwrap_err();
        let named = if file.starts_with("home") { w.0.join(file).display().to_string() } else { file.into() };
        assert!(e.contains(&format!("0.2.0 brings its own {named}, and yours")) && e.contains(mend), "{e}");
        assert_eq!(w.everything(), before, "{change}");
        // What it says to do helps.
        w.run(&format!("cd /; {}", e.lines().last().unwrap()));
    }
    assert_eq!(w.run("cat repo/niri/.config/niri/*.mine home/.config/niri/*.mine | grep -c ^mine"), "4");
    w.run("rm repo/niri/.config/niri/*.mine home/.config/niri/*.mine");
    w.place().update().unwrap();
    // Changed between the update and the login: the old version runs on, and says why.
    w.run("echo mine >>repo/niri/.config/niri/config.kdl");
    assert_eq!(w.place().settle().unwrap().name, "0.1.0");
    let kept = w.place().kept();
    assert!(kept.next.is_none() && kept.tell.unwrap().1.contains("config.kdl"));
    assert!(w.place().said().unwrap_err().1.contains("config.kdl.mine"));
    assert!(w.has("repo/niri/.config/niri/config.kdl").ends_with("mine\n"));
    w.run("git -C repo checkout -q HEAD -- niri");
    assert_eq!(w.login(), "0.1.0");
    w.place().update().unwrap();
    assert_eq!(w.login(), "0.2.0");
}

#[test]
fn a_login_that_fails_halfway_leaves_the_old_version() {
    let w = World::new("half");
    w.place().update().unwrap();
    // The last step of the login cannot do its work, after all files were turned.
    let real = w.run("echo $PWD/repo/setup.sh");
    let link = w.0.join("home/.config/niri/new.kdl");
    w.up("setup.sh", "");
    let p = w.place();
    let (on, next) = (p.kept().on.unwrap(), p.kept().next.unwrap());
    fs::set_permissions(&real, fs::Permissions::from_mode(0o644)).unwrap();
    let (why, _) = p.go(&on, &next).unwrap_err();
    assert!(why.contains(&format!("{} could not be linked", link.display())), "{why}");
    assert_eq!(w.has("repo/VERSION"), "0.2.0\n");
    assert_eq!(p.settle().unwrap().name, "0.1.0");
    fs::set_permissions(&real, fs::Permissions::from_mode(0o755)).unwrap();
    w.run("repo/setup.sh dotfiles");
    assert_eq!(w.login(), "0.1.0");
    assert!(w.place().said().unwrap_err().0.contains("could not be linked"));
    w.place().update().unwrap();
    assert_eq!(w.login(), "0.2.0");
}

#[test]
fn steady_goes_by_tags_and_newest_by_main() {
    let w = World::new("channels");
    w.run(
        "cd up; for v in 0.9.0 0.10.0; do echo $v >VERSION; git commit -qam \"to $v\"; git tag v$v -m $v; done; \
        git tag v0.11.0-beta -m x; echo 0.11.0 >VERSION; git commit -qam 'not finished'; git tag -a vendor -m x",
    );
    let new = |w: &World| w.place().newer().unwrap().map(|n| (n.version.name, n.lines));
    assert_eq!(new(&w).unwrap(), ("0.10.0".into(), vec!["to 0.10.0".into(), "to 0.9.0".into(), "the second".into()]));
    w.place().set("follow", "newest").unwrap();
    w.place().set("look", "never").unwrap();
    let main = w.run("git -C up rev-parse main");
    assert_eq!(new(&w).unwrap().0, format!("0.11.0 ({})", &main[..8]));
    w.place().update().unwrap();
    w.place().settle();
    assert_eq!((w.has("repo/VERSION").as_str(), new(&w)), ("0.11.0\n", None));
    w.place().set("follow", "steady").unwrap();
    assert_eq!(w.has("home/.config/watari/update"), "look = never\nfollow = steady\n");
    assert_eq!(new(&w), None, "steady never goes back by itself");
    // A version beside main would be a dead end: none on main comes after it.
    w.run(
        "cd up; git checkout -qb aside; echo 0.12.0 >VERSION; git commit -qam aside; git tag v0.12.0 -m 0.12.0; \
        git checkout -q main",
    );
    let e = w.place().update().unwrap_err();
    assert!(e.contains("v0.12.0 is not part of main"), "{e}");
    w.run("git -C up tag -d v0.12.0");
    // Commits of one's own, or a history that was written anew: nobody guesses.
    w.run("cd repo; git commit -q --allow-empty -m mine");
    let e = w.place().update().unwrap_err();
    assert!(e.contains("1 commit of your own") && e.contains("pull --rebase"), "{e}");
}

#[test]
fn only_numbers_are_versions_and_only_safe_addresses_are_asked() {
    assert_eq!(number_of("v0.10.2"), Some([0, 10, 2]));
    for odd in ["0.1.0", "v0.1", "v0.1.0-beta", "v0.01.0", "v1.0.0.0", "v+1.0.0", "vendor"] {
        assert_eq!(number_of(odd), None, "{odd}");
    }
    assert!(number_of(&format!("v{NUMBER}")).is_some());
    for yes in
        ["https://example.org/a.git", "git@example.org:a/b.git", "ssh://git@example.org/a", "/srv/a", "file:///srv/a"]
    {
        assert!(trusted(yes).is_ok(), "{yes}");
    }
    for no in ["http://example.org/a.git", "git://example.org/a", "ext::sh -c x", "../a:b", "ftp://a", "a"] {
        assert!(trusted(no).is_err(), "{no}");
    }
    assert_eq!(shown("https://me:secret@example.org/a@b.git"), "https://example.org/a@b.git");
    for same in ["https://example.org/a@b.git", "git@example.org:a/b.git", "/srv/a@b"] {
        assert_eq!(shown(same), same);
    }
    assert!(
        as_root(&["turn", "/", "../x"]).is_none()
            && as_root(&["place", "/", "/x", "now", "a"]).is_none()
            && as_root(&["look"]).is_none()
    );
}

#[test]
fn by_itself_it_asks_once_a_day_and_only_if_told_to() {
    let w = World::new("daily");
    let (p, now) = (w.place(), seconds());
    assert!(!p.due(now, "mains"), "off, unless somebody turns it on");
    p.set("look", "daily").unwrap();
    assert!(p.due(now, "mains") && p.due(now, "battery") && !p.due(now, "low"));
    let before = w.everything();
    assert_eq!(p.by_itself().unwrap().0, "Kazahana 0.2.0 is there");
    assert_eq!(w.everything(), before, "it only tells");
    assert!(!p.due(now + DAY - 100, "mains") && p.due(now + DAY + 100, "mains"));
    assert!(p.due(now - 9 * DAY, "mains"), "a clock that was set back");
    assert_eq!(p.by_itself(), None, "said once");
    w.run("mv up away; rm state/watari/update-looked");
    assert_eq!(p.by_itself(), None);
    assert!(!p.due(now + 100, "mains"), "without a network it does not ask again and again");
    p.set("look", "never").unwrap();
    assert!(!p.due(now + 9 * DAY, "mains"));
}

mod signed;
