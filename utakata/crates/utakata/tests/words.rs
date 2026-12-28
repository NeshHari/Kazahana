//! The commands as typed, without any desktop, as over ssh.
use serde_json::Value;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

struct Place(PathBuf);
impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
static NEXT: AtomicU32 = AtomicU32::new(0);

impl Place {
    fn new() -> Place {
        let p = std::env::temp_dir().join(format!(
            "utakata-words-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(p.join("run")).unwrap();
        Place(p)
    }
    fn go(&self, args: &[&str], pipe: &str) -> (bool, String, String) {
        let mut c = Command::new(env!("CARGO_BIN_EXE_utakata"));
        c.args(args)
            .current_dir(&self.0)
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("HOME", &self.0)
            .env("XDG_RUNTIME_DIR", self.0.join("run"));
        let mut child = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let _ = child.stdin.take().unwrap().write_all(pipe.as_bytes());
        let o = child.wait_with_output().unwrap();
        (o.status.success(), String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap())
    }
    fn ok(&self, args: &[&str]) -> String {
        self.with(args, "")
    }
    fn with(&self, args: &[&str], pipe: &str) -> String {
        let (good, out, err) = self.go(args, pipe);
        assert!(good, "{args:?}: {err}");
        out
    }
    fn wrong(&self, args: &[&str]) -> String {
        let (good, out, err) = self.go(args, "");
        assert!(!good, "{args:?} worked: {out}");
        assert!(err.starts_with("utakata: ") && !err.contains("panicked"), "{err}");
        err
    }
    fn json(&self, args: &[&str]) -> Value {
        let mut all = args.to_vec();
        all.push("--json");
        serde_json::from_str(&self.ok(&all)).unwrap()
    }
}

#[test]
fn a_note_from_its_beginning_to_its_end() {
    let p = Place::new();
    assert!(p.wrong(&["get"]).contains("no notes yet"));
    p.ok(&["new", "Shopping", "list"]);
    p.with(&["new"], "Rent\n900\n");
    p.ok(&["add", "to the one in front"]);
    p.with(&["add", "--to", "shop", "-"], "milk\nbread\n");
    assert_eq!(p.ok(&["get", "shopping"]), "Shopping list\nmilk\nbread\n");
    assert_eq!(p.ok(&["get", "rent"]), "Rent\n900\nto the one in front\n");
    let all = p.json(&["list"]);
    assert_eq!(all.as_array().unwrap().len(), 2);
    let id = all.as_array().unwrap().iter().find(|n| n["title"] == "Rent").unwrap()["id"].as_str().unwrap().to_string();
    assert_eq!(p.json(&["search", "milk"])[0]["title"], "Shopping list");
    assert_eq!(p.json(&["get", &id])["text"], "Rent\n900\nto the one in front");

    p.ok(&["throw", "rent"]);
    assert!(p.wrong(&["get", "rent"]).contains("no note called"));
    assert_eq!(p.json(&["list", "--bin"])[0]["id"], id.as_str());
    p.ok(&["back", "rent"]);
    assert!(p.ok(&["get", &id]).starts_with("Rent\n900"));

    p.ok(&["slot", "rent", "4"]);
    assert_eq!(p.json(&["get", "4"])["id"], id.as_str());
    p.ok(&["lock", "4"]);
    assert!(p.wrong(&["add", "x", "--to", "4"]).contains("locked"));
    p.ok(&["unlock", "4"]);
    p.ok(&["add", "x", "--to", "4"]);
    let file = p.ok(&["path", "4"]);
    assert_eq!(fs::read_to_string(file.trim()).unwrap(), "Rent\n900\nto the one in front\nx");
}

#[test]
fn how_it_was() {
    let p = Place::new();
    p.ok(&["new", "Plan"]);
    p.ok(&["add", "one"]);
    let past = p.json(&["past", "plan"]);
    let at = past.as_array().unwrap().iter().position(|v| v["text"] == "Plan").expect("the first state is kept") + 1;
    p.ok(&["back", "plan", "--past", &at.to_string()]);
    assert_eq!(p.ok(&["get"]), "Plan\n");
    assert!(
        p.json(&["past", "plan"]).as_array().unwrap().iter().any(|v| v["text"] == "Plan\none"),
        "what was given up is kept too"
    );
    assert!(p.wrong(&["back", "plan", "--past", "99"]).contains("earlier version"));
}

#[test]
fn many_at_once_lose_nothing() {
    let p = Place::new();
    p.ok(&["new", "Log"]);
    std::thread::scope(|s| {
        for i in 0..8 {
            let p = &p;
            s.spawn(move || {
                for k in 0..5 {
                    p.ok(&["add", &format!("line {i}-{k}"), "--to", "Log"]);
                }
            });
        }
    });
    let text = p.ok(&["get", "Log"]);
    for i in 0..8 {
        for k in 0..5 {
            assert!(text.contains(&format!("line {i}-{k}")), "{i}-{k} is gone:\n{text}");
        }
    }
}

#[test]
fn out_and_in_again() {
    let p = Place::new();
    p.with(&["new"], "# A / B\n- [x] **done**\n");
    let page = p.ok(&["export", "--as", "html"]);
    assert!(page.contains("<h1>A / B</h1>") && page.contains("<strong>done</strong>"));
    let out = p.0.join("out");
    p.ok(&["export", "--all", "--out", out.to_str().unwrap()]);
    assert!(
        p.wrong(&["export", "--all", "--out", out.to_str().unwrap()]).contains("not empty"),
        "nothing is written over"
    );
    for _ in 0..2 {
        p.ok(&["export", "--all", "--as", "txt", "--out", out.to_str().unwrap()]);
    }
    let mut names: Vec<_> =
        fs::read_dir(&out).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    assert_eq!(names, ["A B 2.txt", "A B.md", "A B.txt"], "nothing is written over");
    p.ok(&["import", out.join("A B.md").to_str().unwrap()]);
    assert_eq!(p.json(&["list"]).as_array().unwrap().len(), 2);
    // Everything into one file, and out of it again somewhere else.
    let id = p.json(&["list"])[0]["id"].as_str().unwrap().to_string();
    p.ok(&["throw", &id]);
    let tar = p.0.join("all.tar");
    p.ok(&["export", "--all", "--out", tar.to_str().unwrap()]);
    let q = Place::new();
    q.ok(&["import", tar.to_str().unwrap()]);
    assert_eq!(q.ok(&["get"]), "# A / B\n- [x] **done**\n");
    assert_eq!(q.json(&["list", "--bin"]).as_array().unwrap().len(), 1);
    assert!(p.wrong(&["import", "/there/is/nothing"]).contains("/there/is/nothing"));
}

#[test]
fn commands_of_ones_own() {
    let p = Place::new();
    assert_eq!(p.with(&["run", "sort"], "b\na\n"), "a\nb\n");
    let dir = p.0.join(".config/utakata/commands");
    fs::create_dir_all(&dir).unwrap();
    let put = |name: &str, text: &str| {
        use std::os::unix::fs::PermissionsExt;
        fs::write(dir.join(name), text).unwrap();
        fs::set_permissions(dir.join(name), fs::Permissions::from_mode(0o755)).unwrap();
    };
    put("shout.sh", "#!/bin/sh\n[ \"$1\" = --about ] && { echo 'Says it louder'; exit; }\ntr a-z A-Z; echo \"$1\"\n");
    put("sort", "#!/bin/sh\necho 'no paper' >&2; exit 1\n");
    assert_eq!(p.with(&["run", "shout", "more"], "hey\n"), "HEY\nmore\n");
    assert!(p.wrong(&["run", "sort"]).contains("::sort did not work: no paper"), "ours gives way");
    let all = p.json(&["commands"]);
    let of = |n: &str| all.as_array().unwrap().iter().filter(|c| c["name"] == n).cloned().collect::<Vec<_>>();
    assert_eq!(of("shout")[0]["about"], "Says it louder");
    assert_eq!(of("sort").len(), 1);
    assert!(p.wrong(&["run", "nothing"]).contains("no command called"));
}

#[test]
fn sums() {
    let p = Place::new();
    assert_eq!(p.ok(&["sum", "2 + 3 * 4"]), "14\n");
    assert_eq!(p.with(&["sum"], "a: 5\na * 2\n").lines().last(), Some("10"));
    assert_eq!(p.json(&["sum", "0.1 + 0.2"])[0]["answer"], "0.3");
    p.wrong(&["sum", "only words"]);
}

#[test]
fn plain_words_for_what_is_wrong() {
    let p = Place::new();
    assert!(p.wrong(&[]).contains("no desktop here"));
    assert!(p.wrong(&["buy", "milk"]).contains("utakata new buy milk"));
    p.wrong(&["quit"]);
    p.wrong(&["back"]);
    p.wrong(&["--nope"]);
    assert!(p.ok(&["help"]).contains("utakata new"));
    p.ok(&["settings"]);
    let file = p.0.join(".config/utakata/utakata.toml");
    let was = fs::read_to_string(&file).unwrap();
    fs::write(&file, was.replace("size = 16", "size = \"big\"")).unwrap();
    assert!(p.wrong(&["settings"]).contains("size is a number"));
}

#[test]
fn a_note_from_this_folder_brings_its_pictures() {
    let p = Place::new();
    fs::write(p.0.join("a.png"), "png").unwrap();
    fs::write(p.0.join("trip.md"), "Trip\n![](a.png)\n").unwrap();
    p.ok(&["import", "trip.md"]);
    let text = p.ok(&["get", "trip"]);
    assert!(text.contains("![](files/a-"), "{text}");
}
