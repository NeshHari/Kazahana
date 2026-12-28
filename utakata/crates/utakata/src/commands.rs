//! `::name` in a note: a program that is given text and gives text back.
//!
//! Nine are built in. Any program in `~/.config/utakata/commands` is one more, and
//! wins over a built-in one of the same name. Its output replaces the text it was
//! given. If the first line is `::add`, the rest is written at the caret; if it is
//! `::say`, the rest is only shown. No output changes nothing.
use crate::util::*;
use serde_json::{Value, json};
use std::cmp::Ordering;
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, UNIX_EPOCH};
use std::{collections::HashSet, fs, thread};

#[derive(Clone, Debug, PartialEq)]
pub enum Gave {
    Instead(String),
    Add(String),
    Say(String),
    Nothing,
}

/// What a command is given: the text, the note it is from, and the words after its name.
pub struct Given<'a> {
    pub text: &'a str,
    pub note: &'a str,
    pub title: &'a str,
    pub args: &'a [String],
}

pub struct About {
    pub name: String,
    pub about: String,
    pub own: Option<PathBuf>,
}

pub const OURS: [(&str, &str); 9] = [
    ("today", "Writes the date. today +3 is three days from now, today iso is 2026-12-31, today time adds the time"),
    ("sort", "Sorts the lines, numbers by value. Indented lines stay with the line above. sort down reverses it"),
    ("unique", "Removes repeated lines"),
    ("upper", "MAKES IT ALL CAPITALS, except links"),
    ("lower", "makes it all small letters, except links"),
    ("table", "Makes a table from lines with tabs, semicolons or commas, or lines up one that is there"),
    ("count", "Counts words, lines and characters"),
    (
        "template",
        "Writes one of your templates from ~/.config/utakata/templates, as in template meeting. Without a name it lists them",
    ),
    ("todo", "Sends every unticked box, or every selected line, to the to-dos in the island"),
];

const TEMPLATES: [(&str, &str); 2] = [
    ("meeting", "# {title}\n{weekday}, {date}, {time}\n\nWith: \n\n- \n\nTo do\n- [ ] \n"),
    (
        "week",
        "# Week of {date}\n\nMonday\n- [ ] \n\nTuesday\n- [ ] \n\nWednesday\n- [ ] \n\nThursday\n- [ ] \n\nFriday\n- [ ] \n",
    ),
];

pub fn folder() -> PathBuf {
    config().join("commands")
}

fn runs(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// The user's own commands by name: "sum-up.py" is called sum-up.
fn own() -> Vec<(String, PathBuf)> {
    let mut all: Vec<(String, PathBuf)> = fs::read_dir(folder())
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| runs(p))
        .filter_map(|p| Some((p.file_stem()?.to_str()?.to_string(), p)))
        .filter(|(n, _)| !n.is_empty() && !n.starts_with('.') && !n.contains(char::is_whitespace))
        .collect();
    all.sort();
    all.dedup_by(|a, b| a.0 == b.0);
    all
}

fn abouts() -> PathBuf {
    state().join("abouts.json")
}
fn stamp(path: &Path) -> u64 {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as u64)
}

/// Every command. This starts no program: their descriptions come from `learn`, which
/// runs only when somebody wants to read them.
pub fn all() -> Vec<About> {
    let known: Value = fs::read(abouts()).ok().and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default();
    let own = own();
    let ours = OURS.iter().filter(|(n, _)| !own.iter().any(|(o, _)| o == n)).map(|(n, a)| About {
        name: n.to_string(),
        about: a.to_string(),
        own: None,
    });
    let mut all: Vec<About> = ours.collect();
    all.extend(own.iter().map(|(name, path)| {
        let k = &known[path.to_string_lossy().as_ref()];
        let about =
            if k["at"] == json!(stamp(path)) { k["about"].as_str().unwrap_or("").to_string() } else { String::new() };
        About { name: name.clone(), about, own: Some(path.clone()) }
    }));
    all
}

/// Runs each of the user's own commands with --about, and remembers the answer until
/// the file changes.
pub fn learn() -> Vec<About> {
    let mut all = all();
    let mut known = serde_json::Map::new();
    for a in all.iter_mut() {
        let Some(path) = &a.own else { continue };
        if a.about.is_empty() {
            let said = start(path, &["--about".into()], "", &[], Duration::from_secs(2));
            a.about = said
                .ok()
                .and_then(|s| s.lines().next().map(|l| l.trim().chars().take(200).collect()))
                .unwrap_or_default();
        }
        known.insert(path.to_string_lossy().into(), json!({"at": stamp(path), "about": a.about}));
    }
    let _ = write(&abouts(), Value::Object(known).to_string().as_bytes());
    all
}

pub fn run(name: &str, given: &Given, patience: Duration) -> Result<Gave, String> {
    if let Some((_, path)) = own().into_iter().find(|(n, _)| n == name) {
        let env = [("UTAKATA_NOTE", given.note), ("UTAKATA_TITLE", given.title)];
        return start(&path, given.args, given.text, &env, patience)
            .map(|s| told(&s, given.text))
            .map_err(|e| format!("::{name} {e}"));
    }
    if fs::symlink_metadata(folder().join(name)).is_ok() {
        return Err(format!("::{name} is not executable. Run chmod +x on its file"));
    }
    ours(name, given)
}

/// What to do with the output of a user's command.
fn told(said: &str, given: &str) -> Gave {
    let (first, rest) = said.split_once('\n').unwrap_or((said, ""));
    match first.trim_end() {
        "::add" => Gave::Add(rest.strip_suffix('\n').unwrap_or(rest).into()),
        "::say" => Gave::Say(rest.trim().into()),
        _ if said.trim().is_empty() => Gave::Nothing,
        // Programs end their last line; text that had no line end gets none.
        _ if !given.ends_with('\n') => Gave::Instead(said.strip_suffix('\n').unwrap_or(said).into()),
        _ => Gave::Instead(said.into()),
    }
}

const MOST: u64 = 16 << 20;

/// Runs a program in its own process group, so that whatever it starts ends with it.
fn start(path: &Path, args: &[String], text: &str, env: &[(&str, &str)], patience: Duration) -> Result<String, String> {
    let mut c = Command::new(path);
    c.args(args).envs(env.iter().copied()).current_dir(home()).process_group(0);
    c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = c.spawn().map_err(|e| format!("could not be started: {e}"))?;
    let group = -(child.id() as i32);
    let (mut to, text) = (child.stdin.take(), text.to_string());
    // Each pipe has its own thread, or a full one would block the others.
    thread::spawn(move || to.as_mut().map(|t| t.write_all(text.as_bytes())));
    let read = |from: Option<Box<dyn Read + Send>>, most: u64| {
        thread::spawn(move || {
            let mut all = vec![];
            if let Some(f) = from {
                let _ = f.take(most).read_to_end(&mut all);
            }
            all
        })
    };
    let out = read(child.stdout.take().map(|o| Box::new(o) as _), MOST + 1);
    let err = read(child.stderr.take().map(|o| Box::new(o) as _), 1 << 16);
    let since = Instant::now();
    let mut nap = 1;
    let end = loop {
        match child.try_wait() {
            Ok(Some(s)) if out.is_finished() => break Ok(s),
            Err(e) => break Err(e.to_string()),
            _ if since.elapsed() > patience => {
                break Err(format!("took longer than {} s and was stopped", patience.as_secs()));
            }
            _ => thread::sleep(Duration::from_millis(nap)),
        }
        nap = (nap * 2).min(40);
    };
    unsafe { libc::kill(group, libc::SIGKILL) };
    let _ = child.wait();
    // Whatever left the group may hold its pipes open for as long as it likes. The rest is closed by now.
    let closed = |t: &thread::JoinHandle<Vec<u8>>| {
        (0..50).any(|_| {
            t.is_finished() || {
                thread::sleep(Duration::from_millis(4));
                false
            }
        })
    };
    if !closed(&out) {
        return end.and(Err("did not end its output".into()));
    }
    let out = out.join().unwrap_or_default();
    // A program that printed too much blocked on the pipe and was stopped for that.
    if out.len() as u64 > MOST {
        return Err("printed more than 16 MB".into());
    }
    let end = end?;
    if !end.success() {
        let err = if closed(&err) { err.join().unwrap_or_default() } else { vec![] };
        let err = String::from_utf8_lossy(&err);
        let why = err.lines().rev().find(|l| !l.trim().is_empty()).map(|l| l.trim().chars().take(200).collect());
        return Err(
            why.map_or_else(|| "did not work, and did not say why".into(), |w: String| format!("did not work: {w}"))
        );
    }
    String::from_utf8(out).map_err(|_| "did not give back text".into())
}

fn ours(name: &str, g: &Given) -> Result<Gave, String> {
    let arg = g.args.first().map(String::as_str);
    Ok(match name {
        "today" => Gave::Add(today(g.args, now())?),
        "sort" => Gave::Instead(match arg {
            None | Some("up") => sort(g.text, false),
            Some("down") => sort(g.text, true),
            Some(_) => return Err("Use sort, or sort down".into()),
        }),
        "unique" => Gave::Instead(unique(g.text)),
        "upper" => Gave::Instead(cased(g.text, str::to_uppercase)),
        "lower" => Gave::Instead(cased(g.text, str::to_lowercase)),
        "table" => Gave::Instead(
            table(g.text).ok_or("There is no table here. Put tabs, semicolons or commas between the columns")?,
        ),
        "count" => Gave::Say(count(g.text)),
        "template" => template(arg, g.title)?,
        "todo" => Gave::Say(todo(g.text)?),
        _ => return Err(format!("There is no command called ::{name}. \"utakata commands\" lists them")),
    })
}

fn today(args: &[String], now: u64) -> Result<String, String> {
    let (mut days, mut iso, mut time) = (0i64, false, false);
    for a in args {
        match a.as_str() {
            "iso" => iso = true,
            "time" => time = true,
            "tomorrow" => days = 1,
            "yesterday" => days = -1,
            n => {
                days = n
                    .parse::<i64>()
                    .ok()
                    .filter(|n| n.abs() < 40_000)
                    .ok_or("Use today with +3, -1, tomorrow, yesterday, iso or time")?
            }
        }
    }
    // From midday, so that a day with 23 or 25 hours is still one day.
    let here = moment(now);
    let midday = now as i64 + (12 - here.hour as i64) * 3_600_000;
    let t = moment((midday + days * 86_400_000).max(0) as u64);
    let day = if iso {
        format!("{:04}-{:02}-{:02}", t.year, t.month + 1, t.day)
    } else {
        format!("{} {} {}", t.day, MONTHS[t.month % 12], t.year)
    };
    Ok(if time { format!("{day} {:02}:{:02}", here.hour, here.minute) } else { day })
}

/// Splits off what stays on top: a heading, or the word that says the kind.
fn head(text: &str) -> (&str, &str) {
    let first = text.split_inclusive('\n').next().unwrap_or("");
    let rest = &text[first.len()..];
    let kind = ["list", "hamon", "math", "sum", "avg", "average", "count", "code", "timer", "paste"]
        .contains(&first.trim().split([' ', ':']).next().unwrap_or("").to_lowercase().as_str());
    let above = first.starts_with('#') || kind || (!first.trim().is_empty() && rest.starts_with('\n'));
    if above && !rest.trim().is_empty() {
        let gap = rest.len() - rest.trim_start_matches('\n').len();
        text.split_at(first.len() + gap)
    } else {
        ("", text)
    }
}

fn inset(line: &str) -> usize {
    line.chars().take_while(|c| c.is_whitespace()).map(|c| if c == '\t' { 4 } else { 1 }).sum()
}
/// A line without its bullet or box, to sort by.
fn bare(line: &str) -> &str {
    let l = line.trim();
    let l = ["- [ ] ", "- [x] ", "- [X] ", "- ", "* ", "+ "].iter().find_map(|m| l.strip_prefix(m)).unwrap_or(l);
    l.trim()
}

/// "file 9" before "file 10", without regard to case.
fn natural(a: &str, b: &str) -> Ordering {
    let (a, b) = (a.to_lowercase(), b.to_lowercase());
    let (mut x, mut y) = (a.as_str(), b.as_str());
    loop {
        let number = |s: &str| -> Option<(f64, usize)> {
            let digits = s.bytes().take_while(u8::is_ascii_digit).count();
            if digits == 0 {
                return None;
            }
            let after = &s.as_bytes()[digits..];
            let part = if after.first() == Some(&b'.') {
                after[1..].iter().take_while(|c| c.is_ascii_digit()).count()
            } else {
                0
            };
            let end = if part > 0 { digits + 1 + part } else { digits };
            Some((s[..end].parse().ok()?, end))
        };
        if let (Some((m, i)), Some((n, j))) = (number(x), number(y)) {
            match m.total_cmp(&n) {
                Ordering::Equal => (x, y) = (&x[i..], &y[j..]),
                other => return other,
            }
            continue;
        }
        let (mut p, mut q) = (x.chars(), y.chars());
        match (p.next(), q.next()) {
            (None, None) => return a.cmp(&b),
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(c), Some(d)) if c == d => (x, y) = (p.as_str(), q.as_str()),
            (Some(c), Some(d)) => return c.cmp(&d),
        }
    }
}

fn worth(s: &str) -> Option<f64> {
    let digits: String = s.chars().take_while(|c| c.is_ascii_digit() || matches!(c, '-' | '.' | ',')).collect();
    digits.replace(',', "").parse().ok()
}

fn sort(text: &str, down: bool) -> String {
    let (top, rest) = head(text);
    // Each line with the deeper lines below it.
    let mut blocks: Vec<Vec<&str>> = vec![];
    let least = rest.lines().filter(|l| !l.trim().is_empty()).map(inset).min().unwrap_or(0);
    for l in rest.lines().filter(|l| !l.trim().is_empty()) {
        match blocks.last_mut() {
            Some(b) if inset(l) > least => b.push(l),
            _ => blocks.push(vec![l]),
        }
    }
    let (numbers, key) = (blocks.iter().all(|b| worth(bare(b[0])).is_some()), |b: &Vec<&str>| bare(b[0]).to_string());
    blocks.sort_by(|a, b| {
        let (x, y) = (key(a), key(b));
        let by = if numbers { worth(&x).unwrap_or(0.).total_cmp(&worth(&y).unwrap_or(0.)) } else { natural(&x, &y) };
        if down { by.reverse() } else { by }
    });
    let mut all = top.to_string() + &blocks.concat().join("\n");
    if text.ends_with('\n') {
        all.push('\n');
    }
    all
}

fn unique(text: &str) -> String {
    let mut seen = HashSet::new();
    let mut all: String =
        text.split_inclusive('\n').filter(|l| l.trim().is_empty() || seen.insert(l.trim().to_string())).collect();
    if !text.ends_with('\n') && all.ends_with('\n') {
        all.pop();
    }
    all
}

fn cased(text: &str, how: impl Fn(&str) -> String) -> String {
    text.split_inclusive(char::is_whitespace).map(|w| if w.contains("://") { w.to_string() } else { how(w) }).collect()
}

/// The cells of one line. "a, b" in quotes is one cell.
fn cells(line: &str, by: char) -> Vec<String> {
    let (mut all, mut one, mut quoted) = (vec![], String::new(), false);
    let mut signs = line.chars().peekable();
    while let Some(c) = signs.next() {
        match c {
            '"' if quoted && signs.peek() == Some(&'"') => {
                signs.next();
                one.push('"');
            }
            '"' if quoted || one.trim().is_empty() => quoted = !quoted,
            c if c == by && !quoted => all.push(std::mem::take(&mut one)),
            c => one.push(c),
        }
    }
    all.push(one);
    all.iter().map(|c| c.trim().to_string()).collect()
}

fn table(text: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    let made = lines.iter().all(|l| l.trim().starts_with('|'));
    let by = if made { '|' } else { ['\t', ';', ','].into_iter().find(|c| lines.iter().all(|l| l.contains(*c)))? };
    let mut rows: Vec<Vec<String>> = if made {
        let line = |l: &&str| {
            l.trim()
                .trim_start_matches('|')
                .trim_end_matches('|')
                .split('|')
                .map(|c| c.trim().to_string())
                .collect::<Vec<_>>()
        };
        lines
            .iter()
            .map(line)
            .filter(|r| !r.iter().all(|c| !c.is_empty() && c.chars().all(|c| matches!(c, '-' | ':'))))
            .collect()
    } else {
        // A | inside a cell would split it.
        lines.iter().map(|l| cells(l, by).iter().map(|c| c.replace('|', "\\|")).collect()).collect()
    };
    let wide = rows.iter().map(Vec::len).max().filter(|n| *n > 1)?;
    rows.iter_mut().for_each(|r| r.resize(wide, String::new()));
    let long = |s: &str| s.chars().count();
    let widths: Vec<usize> = (0..wide).map(|i| rows.iter().map(|r| long(&r[i])).max().unwrap_or(0).max(3)).collect();
    let right: Vec<bool> = (0..wide)
        .map(|i| {
            rows.len() > 1
                && rows[1..].iter().all(|r| r[i].is_empty() || worth(&r[i]).is_some())
                && rows[1..].iter().any(|r| !r[i].is_empty())
        })
        .collect();
    let line = |r: &Vec<String>| {
        let all: Vec<String> = r
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let gap = " ".repeat(widths[i] - long(c));
                if right[i] { gap + c } else { c.clone() + &gap }
            })
            .collect();
        format!("| {} |", all.join(" | "))
    };
    let rule: Vec<String> =
        (0..wide).map(|i| if right[i] { "-".repeat(widths[i] - 1) + ":" } else { "-".repeat(widths[i]) }).collect();
    let mut all = vec![line(&rows[0]), format!("| {} |", rule.join(" | "))];
    all.extend(rows[1..].iter().map(line));
    Some(all.join("\n") + if text.ends_with('\n') { "\n" } else { "" })
}

pub fn many(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}
fn count(text: &str) -> String {
    let words = utakata_think::word_count(text);
    let lines = text.lines().filter(|l| !l.trim().is_empty()).count();
    let mut said = format!(
        "{}, {}, {}",
        many(words, "word"),
        many(lines, "line"),
        many(text.trim_end().chars().count(), "character")
    );
    if words >= 220 {
        said += &format!("; {} to read", many((words + 110) / 220, "minute"));
    }
    said
}

fn template(name: Option<&str>, title: &str) -> Result<Gave, String> {
    let dir = config().join("templates");
    let Some(name) = name else {
        let mut names: Vec<String> = fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.path().file_stem()?.to_str().map(String::from))
            .collect();
        names.extend(TEMPLATES.iter().map(|t| t.0.to_string()));
        names.sort();
        names.dedup();
        return Ok(Gave::Say(format!("Templates: {}", names.join(", "))));
    };
    if name.contains('/') || name.starts_with('.') {
        return Err("Name a template without its folder".into());
    }
    let own = ["md", "txt"].iter().find_map(|end| fs::read_to_string(dir.join(format!("{name}.{end}"))).ok());
    let text = own
        .or_else(|| TEMPLATES.iter().find(|t| t.0 == name).map(|t| t.1.to_string()))
        .ok_or_else(|| format!("There is no template called \"{name}\""))?;
    let t = moment(now());
    // A new note has no title yet, or the command itself is its first line.
    let title = if title.is_empty() || title.starts_with("::") { "Meeting" } else { title };
    Ok(Gave::Add(
        text.replace("{date}", &format!("{} {} {}", t.day, MONTHS[t.month % 12], t.year))
            .replace("{time}", &format!("{:02}:{:02}", t.hour, t.minute))
            .replace("{weekday}", DAYS[t.weekday % 7])
            .replace("{title}", title),
    ))
}

/// The unticked boxes of a text, or its lines if it has no boxes.
fn open_ones(text: &str) -> Result<Vec<String>, String> {
    let boxes: Vec<String> = text
        .lines()
        .map(str::trim)
        .filter_map(|l| ["- [ ] ", "* [ ] ", "[ ] "].iter().find_map(|m| l.strip_prefix(m)))
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();
    if !boxes.is_empty() {
        return Ok(boxes);
    }
    let lines: Vec<String> = text
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.trim().starts_with(['#', '[']) && !l.trim().starts_with("- ["))
        .map(|l| bare(l).to_string())
        .collect();
    match lines.len() {
        0 => Err("There is nothing left to do in this".into()),
        1..=12 => Ok(lines),
        n => Err(format!("There is no unticked box in this. Select the lines to send; all {n} would be too many")),
    }
}
fn todo(text: &str) -> Result<String, String> {
    let all = open_ones(text)?;
    for (i, one) in all.iter().enumerate() {
        ask("qs", &["ipc", "-c", "island", "call", "utakata", "todo", one], b"")
            .map_err(|e| format!("{} of {} were sent, then the island did not answer. {e}", i, all.len()))?;
    }
    Ok(format!("{} sent to the to-dos", many(all.len(), "line")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn given<'a>(text: &'a str, args: &'a [String]) -> Given<'a> {
        Given { text, note: "n", title: "T", args }
    }

    #[test]
    fn what_leaves_its_group_holds_nobody_up() {
        use std::os::unix::fs::PermissionsExt;
        let file = std::env::temp_dir().join(format!("utakata-leaves-{}", std::process::id()));
        let run = |text: &str| {
            fs::write(&file, format!("#!/bin/sh\n{text}\n")).unwrap();
            fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
            let since = Instant::now();
            let said = start(&file, &[], "", &[], Duration::from_millis(300)).unwrap_err();
            assert!(since.elapsed() < Duration::from_secs(3), "{text}");
            said
        };
        assert!(run("setsid sleep 5 & sleep 5").contains("took longer"));
        assert!(run("setsid sleep 5 >/dev/null & echo why >&2; exit 1").contains("did not work"));
        fs::remove_file(&file).unwrap();
    }
    #[test]
    fn in_order() {
        assert_eq!(sort("pear\nApple\nbanana", false), "Apple\nbanana\npear");
        assert_eq!(sort("file 10\nfile 9\nfile 9.5\n", false), "file 9\nfile 9.5\nfile 10\n");
        assert_eq!(sort("12 b\n3 a\n1,200 c", true), "1,200 c\n12 b\n3 a");
        assert_eq!(
            sort("# Shop\n\n- [ ] milk\n  - oat\n- [x] bread\n", false),
            "# Shop\n\n- [x] bread\n- [ ] milk\n  - oat\n"
        );
        assert_eq!(sort("list\nb\na", false), "list\na\nb");
        assert_eq!(sort("", false), "");
        assert_eq!(sort("one", false), "one");
    }
    #[test]
    fn nothing_is_lost_in_putting_it_in_order() {
        let mut seed = 7u64;
        for _ in 0..3000 {
            let mut next = |n: u64| {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                (seed >> 33) % n
            };
            let text: String = (0..next(12))
                .map(|_| {
                    "  ".repeat(next(3) as usize)
                        + ["- [ ] ", "", "# ", "9", "é"][next(5) as usize]
                        + &next(30).to_string()
                        + ["\n", "\n\n"][next(2) as usize]
                })
                .collect();
            let signs = |t: &str| {
                let mut l: Vec<String> = t.lines().filter(|l| !l.trim().is_empty()).map(String::from).collect();
                l.sort();
                l
            };
            assert_eq!(signs(&sort(&text, next(2) == 0)), signs(&text), "{text:?}");
        }
    }
    #[test]
    fn once_each() {
        assert_eq!(unique("a\nb\n\na \n\nc"), "a\nb\n\n\nc");
        assert_eq!(unique("a\na"), "a");
    }
    #[test]
    fn links_stay_as_they_are() {
        assert_eq!(cased("See https://a.org/Bc now\n", str::to_uppercase), "SEE https://a.org/Bc NOW\n");
        assert_eq!(cased("STRASSE ÄÖ", str::to_lowercase), "strasse äö");
    }
    #[test]
    fn tables() {
        let t = table("What\tCost\nTea\t3.50\nA long one\t12").unwrap();
        assert_eq!(t, "| What       | Cost |\n| ---------- | ---: |\n| Tea        | 3.50 |\n| A long one |   12 |");
        assert_eq!(table(&t).unwrap(), t, "one that is there stays");
        assert_eq!(
            table("a,b\n\"x, y\",\"say \"\"hi\"\"\"\n").unwrap(),
            "| a    | b        |\n| ---- | -------- |\n| x, y | say \"hi\" |\n"
        );
        assert!(table("only words").is_none() && table("").is_none());
    }
    #[test]
    fn how_many() {
        assert_eq!(count("one two - three\n\nfour\n"), "4 words, 2 lines, 21 characters");
        for (text, words) in [
            ("- [x] milk", 1),
            ("- [ ] milk", 1),
            ("> 12. two words", 2),
            ("## Trip", 1),
            ("12.50 EUR", 2),
            ("- 3 eggs", 2),
        ] {
            assert_eq!(utakata_think::word_count(text), words, "{text}");
        }
        assert!(count(&"word ".repeat(440)).ends_with("; 2 minutes to read"));
    }
    #[test]
    fn dates() {
        let noon = 1_798_000_000_000;
        let words = |a: &[&str]| today(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>(), noon);
        let t = moment(noon);
        assert_eq!(words(&["iso"]).unwrap(), format!("{:04}-{:02}-{:02}", t.year, t.month + 1, t.day));
        assert_eq!(words(&["+31", "iso"]).unwrap().len(), 10);
        assert_ne!(words(&["+1"]), words(&[]));
        assert!(words(&["soon"]).is_err());
    }
    #[test]
    fn what_is_open() {
        assert_eq!(open_ones("# A\n- [ ] one\n- [x] two\nwords\n  - [ ] three").unwrap(), ["one", "three"]);
        assert_eq!(open_ones("- one\ntwo").unwrap(), ["one", "two"]);
        assert!(open_ones("- [x] done").is_err());
        assert!(open_ones(&"line\n".repeat(13)).is_err());
    }
    #[test]
    fn what_an_own_one_says() {
        assert_eq!(told("::add\nhello\n", ""), Gave::Add("hello".into()));
        assert_eq!(told("::say\n 3 of them \n", ""), Gave::Say("3 of them".into()));
        assert_eq!(told("\n", "x"), Gave::Nothing);
        assert_eq!(told("X\n", "x"), Gave::Instead("X".into()));
        assert_eq!(told("X\n", "x\n"), Gave::Instead("X\n".into()));
    }
    #[test]
    fn a_program_is_run_and_stopped() {
        let sh = Path::new("/bin/sh");
        let go = |script: &str, text: &str, ms: u64| {
            start(sh, &["-c".into(), script.into()], text, &[("UTAKATA_NOTE", "id")], Duration::from_millis(ms))
        };
        assert_eq!(go("tr a-z A-Z; echo $UTAKATA_NOTE", "abc ", 5000).unwrap(), "ABC id\n");
        assert_eq!(go("echo oh >&2; exit 2", "", 5000).unwrap_err(), "did not work: oh");
        assert_eq!(go("exit 2", "", 5000).unwrap_err(), "did not work, and did not say why");
        assert!(go("sleep 30", "", 200).unwrap_err().contains("was stopped"));
        // A program it left in the background keeps the pipe open; we do not wait for that.
        assert!(go("sleep 30 & echo x", "", 200).unwrap_err().contains("was stopped"));
        // Much text, never read.
        assert_eq!(go("echo ok", &"x".repeat(1 << 20), 5000).unwrap(), "ok\n");
        assert_eq!(go("printf '\\377'", "", 5000).unwrap_err(), "did not give back text");
        assert!(go("head -c 20000000 /dev/zero", "", 3000).unwrap_err().contains("16 MB"));
    }
    #[test]
    fn a_name_nobody_has() {
        assert!(ours("nope", &given("", &[])).unwrap_err().contains("::nope"));
        assert_eq!(ours("count", &given("a", &[])).unwrap(), Gave::Say("1 word, 1 line, 1 character".into()));
    }
}
