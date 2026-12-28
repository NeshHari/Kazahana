//! The commands of the command line.
use crate::commands::{self, Gave, Given, many};
use crate::settings::{self, Settings};
use crate::util::*;
use crate::{clocks, finish, give, line, notes, picture, stay};
use serde_json::{Value, json};
use std::io::{IsTerminal, Read, Write};
use std::os::fd::{AsFd, AsRawFd};
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{fs, io, thread};
use utakata_keep::{Keep, Note};

pub const HELP: &str = "Utakata: a scratchpad

  utakata                     show it, or put it away
  utakata new [TEXT]          a new note, with TEXT in it
  utakata add TEXT            put TEXT at the end of the note in front
  utakata list                every note, the newest first
  utakata search WORDS        the notes with these words, or \"last week\", \"todo\"
  utakata sum \"3 ft in cm\"    work something out

NOTE is a title or a part of one, a slot (1 to 9) or an id. Without it, the note
in front is used. TEXT can also come from a pipe: ls | utakata new

Notes
  utakata get [NOTE]          print its text
  utakata add TEXT --to NOTE  put TEXT at its end
  utakata throw NOTE          put it into the bin; utakata list --bin shows that
  utakata back NOTE           take it out of the bin
  utakata past [NOTE]         its earlier versions; past NOTE 3 prints the third
  utakata back NOTE --past 3  go back to the third; this can be undone, too
  utakata slot NOTE 1-9|none  give it a fixed place, or none
  utakata lock NOTE           lock it against changes; utakata unlock NOTE
  utakata path [NOTE]         the file it is in
  utakata export [NOTE] --as md|txt|html [--out FILE]
                              print or save it; --all --out FOLDER for all notes
                              --all --out FILE.tar adds the bin and the
                              earlier versions
  utakata import FILE...      text files, folders of them, or such a .tar

The window
  utakata show [NOTE]         open it, or open that note in it; utakata hide
  utakata find WORDS          open it and search for WORDS
  utakata stay                start it without showing it; utakata quit
  utakata keys                the main keys in it

And also
  utakata new --selected      a new note with the text selected on the screen
  utakata words FILE          the words in a picture, or in the one you copied
                              (--clipboard) or part of the screen (--screen);
                              --add puts them into the note in front
  utakata collect on|off      add everything you copy to the note in front
  utakata clocks              the timers that are running
  utakata commands            the commands you can write in a note, as ::name
  utakata run NAME [NOTE]     try such a command on a note or on piped text
  utakata settings            every setting with its value, default and choices
  utakata settings set currency GBP
                              change one; utakata settings get NAME, reset NAME
  utakata settings open       the settings page in the window
  utakata finish fish|bash|zsh   completion for your shell

--json prints JSON, for scripts. --quiet does not open the window.";

#[derive(Default)]
struct Said {
    words: Vec<String>,
    json: bool,
    quiet: bool,
    all: bool,
    bin: bool,
    follow: bool,
    add: bool,
    selected: bool,
    clipboard: bool,
    screen: bool,
    to: Option<String>,
    kind: Option<String>,
    out: Option<PathBuf>,
    past: Option<usize>,
    most: Option<usize>,
}

/// Words and options, in any order. After "--" everything is a word.
fn read(args: Vec<String>) -> Result<Said, String> {
    let mut s = Said::default();
    let mut args = args.into_iter();
    while let Some(a) = args.next() {
        let mut after = |what: &str| args.next().ok_or(format!("{a} needs {what} after it"));
        match a.as_str() {
            "--" => {
                s.words.extend(args);
                break;
            }
            "--json" => s.json = true,
            "--quiet" => s.quiet = true,
            "--all" => s.all = true,
            "--bin" => s.bin = true,
            "--follow" => s.follow = true,
            "--add" => s.add = true,
            "--selected" => s.selected = true,
            "--clipboard" => s.clipboard = true,
            "--screen" => s.screen = true,
            "--to" => s.to = Some(after("a note")?),
            "--as" => s.kind = Some(after("md, txt or html")?),
            "--out" => s.out = Some(after("a file or a folder")?.into()),
            "--past" => s.past = Some(number(&after("a number")?)?),
            "--most" => s.most = Some(number(&after("a number")?)?),
            "--help" | "-h" => s.words.insert(0, "help".into()),
            "--version" => s.words.insert(0, "version".into()),
            o if o.starts_with("--") => {
                return Err(format!("there is no option {o}. If it is part of the text, put -- before the text"));
            }
            _ => s.words.push(a),
        }
    }
    Ok(s)
}
fn number(s: &str) -> Result<usize, String> {
    s.parse().ok().filter(|n| *n > 0).ok_or(format!("{s} is not a number of 1 or more"))
}

fn say(text: impl std::fmt::Display) -> Result<(), String> {
    match writeln!(io::stdout().lock(), "{text}") {
        // As in "utakata list | head".
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => std::process::exit(0),
        r => r.map_err(|e| e.to_string()),
    }
}

/// One setting in two lines: its value and an example, then its default and choices.
fn setting(r: &settings::Row, s: &Settings, rates: &std::collections::HashMap<String, f64>) -> String {
    let (now, first) = (r.get(s), r.first());
    let what = match r.takes {
        settings::Takes::Number { least, most, unit, word, .. } => format!(
            "{least} to {most}{}{}",
            if unit.is_empty() { String::new() } else { format!(" {unit}s") },
            word.map_or(String::new(), |w| format!(", or {}", w.0))
        ),
        settings::Takes::Money => "none, or three letters: EUR, USD, GBP ... (all with --json)".into(),
        settings::Takes::Text([]) => "a folder".into(),
        settings::Takes::Text(some) => {
            format!("{}, or a name", some.iter().map(|c| c.0).collect::<Vec<_>>().join(", "))
        }
        _ => r.choices(&first).iter().map(|c| c.0.bare()).collect::<Vec<_>>().join(" | "),
    };
    let example = r.example(s, &now, rates);
    let line = format!("  {:<27} {:<14} {}", r.called(), now.bare(), if example == now.bare() { "" } else { &example });
    format!("{}\n      default {}; {what}", line.trim_end(), first.bare())
}

fn piped() -> Result<String, String> {
    let mut all = vec![];
    io::stdin().lock().read_to_end(&mut all).map_err(|e| e.to_string())?;
    String::from_utf8(all).map_err(|_| "What came through the pipe is not text".into())
}
/// The text from the command line, or from a pipe.
fn text(words: &[&str]) -> Result<String, String> {
    match words {
        ["-"] => piped(),
        [] if !io::stdin().is_terminal() => piped(),
        w => Ok(w.join(" ")),
    }
}

fn kept<T>(r: io::Result<T>) -> Result<T, String> {
    r.map_err(|e| format!("The notes could not be written: {e}"))
}

/// Whether this opens the window or waits for it, though the user does without Utakata (`watari without`). So its
/// keys do nothing, on every desktop, and the notes are still there for all other commands.
fn left_out(words: &[&str], quiet: bool, without: &str) -> bool {
    let window = match words {
        [] | ["toggle" | "show" | "find" | "stay" | "collect", ..] | ["settings", "open"] => true,
        ["new", ..] => !quiet,
        _ => false,
    };
    window && without.lines().any(|l| l.split('#').next().unwrap_or("").trim() == "utakata")
}

pub fn run(args: Vec<String>) -> Result<(), String> {
    let s = read(args)?;
    let words: Vec<&str> = s.words.iter().map(String::as_str).collect();
    let done = |what: &str, v: Value| {
        if s.json {
            say(v)
        } else if what.is_empty() {
            Ok(())
        } else {
            say(what)
        }
    };
    if left_out(&words, s.quiet, &fs::read_to_string(configs().join("watari/without")).unwrap_or_default()) {
        return Err(
            "Utakata is left out. \"watari with utakata\" brings it back. The commands that need no window still work"
                .into(),
        );
    }
    // These need no notes.
    match words.as_slice() {
        [] | ["toggle"] => return line::window(json!({"do": "toggle"})).map(drop),
        ["show"] => return line::window(json!({"do": "show"})).map(drop),
        ["hide"] => {
            return if line::ask(&json!({"do": "hide"})).is_ok() {
                Ok(())
            } else {
                Err("Utakata is not running".into())
            };
        }
        ["find", w @ ..] => return line::window(json!({"do": "search", "words": w.join(" ")})).map(drop),
        ["quit"] => {
            if line::ask(&json!({"do": "quit"})).is_err() {
                return Err("Utakata is not running".into());
            }
            for _ in 0..500 {
                if !line::door().exists() {
                    return Ok(());
                }
                thread::sleep(Duration::from_millis(10));
            }
            return Err("Utakata was told to quit, but is still running".into());
        }
        ["stay"] => return stay::run(),
        ["copied"] => return copied(),
        ["collect", on @ ("on" | "off")] => return line::window(json!({"do": "collect", "on": *on == "on"})).map(drop),
        ["clocks"] => return list_clocks(s.json),
        ["commands"] => {
            let all = commands::learn();
            if s.json {
                return say(all
                    .iter()
                    .map(|a| json!({"name": a.name, "about": a.about, "own": a.own}))
                    .collect::<Value>());
            }
            let wide = all.iter().map(|a| a.name.chars().count()).max().unwrap_or(0);
            for a in &all {
                say(format!("::{:wide$}  {}{}", a.name, a.about, if a.own.is_some() { "  (yours)" } else { "" }))?;
            }
            return Ok(());
        }
        ["settings", "open"] => return line::window(json!({"do": "settings"})).map(drop),
        ["settings", what @ ("get" | "set" | "reset"), name, value @ ..] => {
            let r = settings::row_named(name)?;
            match (*what, value) {
                ("get", []) => {}
                ("set", v) if !v.is_empty() => settings::save(r, &r.typed(&v.join(" "))?)?,
                ("reset", []) => settings::save(r, &r.first())?,
                ("set", _) => return Err(format!("{name} needs a value after it: utakata settings set {name} VALUE")),
                _ => return Err(format!("Nothing goes after \"utakata settings {what} {name}\"")),
            }
            let now = settings::load().0;
            if s.json {
                return say(settings::json(r, &now, &notes::rates_kept().1));
            }
            return say(if *what == "get" {
                r.get(&now).bare()
            } else {
                format!("{} = {}", r.called(), r.get(&now).written())
            });
        }
        ["settings", what @ ("get" | "set" | "reset")] => {
            return Err(format!(
                "\"utakata settings {what}\" needs the name of a setting. \"utakata settings\" lists them"
            ));
        }
        ["settings"] => {
            kept(settings::first())?;
            let (now, wrong) = settings::load();
            let rates = notes::rates_kept().1;
            if s.json {
                let parts: Vec<Value> = settings::PARTS.iter().map(|p| json!({"part": p.0, "title": p.1})).collect();
                let all: Vec<Value> = settings::PARTS
                    .iter()
                    .flat_map(|p| settings::ROWS.iter().filter(|r| r.part == p.0))
                    .map(|r| settings::json(r, &now, &rates))
                    .collect();
                return say(json!({"file": settings::file(), "wrong": wrong, "parts": parts, "settings": all}));
            }
            say(settings::file().display())?;
            for (part, title) in settings::PARTS {
                say(format!("\n{title}"))?;
                for r in settings::ROWS.iter().filter(|r| r.part == part) {
                    say(setting(r, &now, &rates))?;
                }
            }
            return if wrong.is_empty() {
                Ok(())
            } else {
                Err(format!("these lines are wrong and ignored, the others apply:\n  {}", wrong.join("\n  ")))
            };
        }
        ["keys"] => {
            let all = utakata_face::keys::ACTIONS;
            if s.json {
                return say(all.iter().map(|a| json!({"does": a.name, "keys": a.keys})).collect::<Value>());
            }
            let wide = all.iter().map(|a| a.name.chars().count()).max().unwrap_or(0) + 2;
            for a in all.iter().filter(|a| !a.keys.is_empty()) {
                say(format!(
                    "{:<wide$}{}",
                    a.name,
                    a.keys
                        .join(", ")
                        .replace("Page_Up", "PgUp")
                        .replace("Page_Down", "PgDn")
                        .replace("Return", "Enter")
                        .replace("Escape", "Esc")
                ))?;
            }
            return Ok(());
        }
        ["finish", shell] => return say(finish::script(shell)?.trim_end()),
        ["version"] => return say(format!("utakata {}", env!("CARGO_PKG_VERSION"))),
        ["help", ..] => return say(HELP),
        _ => {}
    }

    let settings = settings::load().0;
    let mut keep = notes::open(&settings)?;
    match words.as_slice() {
        ["-"] => {
            let id = make(&mut keep, &piped()?)?;
            told(&keep, &id, &done, "New: ")
        }
        ["new", w @ ..] => new(&mut keep, &s, w, &done),
        ["add", w @ ..] => {
            let text = text(w)?;
            if text.trim().is_empty() {
                return Err("There is nothing to add".into());
            }
            add(&mut keep, &text, s.to.as_deref(), &done)
        }
        ["list"] => {
            if s.follow {
                return follow(keep, &s);
            }
            let all = if s.bin { keep.thrown() } else { keep.notes() };
            list(all.iter().take(s.most.unwrap_or(usize::MAX)), s.json)
        }
        ["search", w @ ..] if !w.is_empty() => {
            let found = utakata_face::seek(
                &keep,
                &w.join(" "),
                &utakata_face::Now {
                    now: now(),
                    offset: moment(now()).offset,
                    ahead: Some(ahead),
                    words: &settings.words,
                    ways: settings.ways,
                },
            );
            // The launcher wants only what has every word.
            let hits = if found.without.is_empty() { found.hits } else { vec![] };
            list(hits.iter().filter_map(|h| keep.note(&h.id)).take(s.most.unwrap_or(usize::MAX)), s.json)
        }
        ["get", rest @ ..] => {
            let n = notes::meant(&keep, one(rest)?)?;
            if s.json { say(notes::json(n, true)) } else { say(n.text.strip_suffix('\n').unwrap_or(&n.text)) }
        }
        ["show", what] => {
            let id = notes::find(keep.notes(), what)?.id.clone();
            line::window(json!({"do": "open", "note": id})).map(drop)
        }
        ["throw", what] => {
            let (id, was) = known(notes::find(keep.notes(), what)?);
            kept(keep.throw(&id, now()).and_then(|_| keep.settle()))?;
            done(&format!("In the bin: {was}. \"utakata back {id}\" brings it back"), json!({"id": id}))
        }
        ["back", what] => {
            let (id, was) = if let Some(n) = s.past {
                go_back(&mut keep, what, n)?
            } else {
                let one = known(notes::find(keep.thrown(), what)?);
                kept(keep.bring_back(&one.0))?;
                one
            };
            kept(keep.settle())?;
            done(&format!("Back: {was}"), json!({"id": id}))
        }
        ["past", rest @ ..] => {
            let (what, at) = match rest {
                [] => (None, None),
                [w] => (Some(*w), None),
                [w, n] => (Some(*w), Some(number(n)?)),
                _ => return Err("Use past [NOTE] [NUMBER]".into()),
            };
            let id = match what {
                Some(w) => {
                    notes::find(keep.notes(), w).or_else(|e| notes::find(keep.thrown(), w).map_err(|_| e))?.id.clone()
                }
                None => notes::meant(&keep, None)?.id.clone(),
            };
            past(&keep, &id, at, s.json)
        }
        ["slot", what, slot] => {
            let to = if *slot == "none" {
                None
            } else {
                Some(slot.parse::<u8>().ok().filter(|n| (1..=9).contains(n)).ok_or("A slot is 1 to 9, or none")?)
            };
            let (id, was) = known(notes::find(keep.notes(), what)?);
            kept(keep.slot(&id, to).and_then(|_| keep.settle()))?;
            done(
                &to.map_or(format!("In no slot: {was}"), |n| format!("In slot {n}: {was}")),
                json!({"id": id, "slot": to}),
            )
        }
        [how @ ("lock" | "unlock"), what] => {
            let (id, was) = known(notes::find(keep.notes(), what)?);
            kept(keep.lock(&id, *how == "lock").and_then(|_| keep.settle()))?;
            done(
                &format!("{}: {was}", if *how == "lock" { "Locked" } else { "Unlocked" }),
                json!({"id": id, "locked": *how == "lock"}),
            )
        }
        ["export", rest @ ..] => export(&mut keep, &s, one(rest)?, &settings),
        ["import", files @ ..] if !files.is_empty() => {
            // All of them have to be there, or a typing mistake would import only some.
            for f in files {
                fs::metadata(f).map_err(|e| format!("{f}: {e}"))?;
            }
            let (mut ids, mut left) = (vec![], vec![]);
            for f in files.iter().rev() {
                let t = keep.take_in(Path::new(f)).map_err(|e| format!("{f}: {e}"))?;
                ids.extend(t.notes);
                left.extend(t.left);
            }
            kept(keep.settle())?;
            for f in &left {
                eprintln!("utakata: {} is not text and was left out", f.display())
            }
            done(&format!("Imported {}", many(ids.len(), "note")), json!({"ids": ids, "left": left}))
        }
        ["sum", w @ ..] => sum(&keep, &text(w)?, s.json, &settings),
        ["words", rest @ ..] => {
            let picture = match (one(rest)?, s.clipboard, s.screen) {
                (Some(f), false, false) => fs::read(f).map_err(|e| format!("{f}: {e}"))?,
                (None, true, false) => picture::clipboard()?,
                (None, false, true) => match picture::screen()? {
                    Some(p) => p,
                    None => return Ok(()),
                },
                _ => return Err("Use words FILE, words --clipboard or words --screen".into()),
            };
            let text = picture::words(&picture)?;
            if s.add { add(&mut keep, &text, s.to.as_deref(), &done) } else { done(&text, json!({"text": text})) }
        }
        ["run", name, rest @ ..] => {
            // The text comes from the pipe if there is one, else from the note.
            let (mut args, mut note, mut text) = (rest.to_vec(), None, None);
            if io::stdin().is_terminal() {
                if !args.is_empty() {
                    note = Some(notes::find(keep.notes(), args.remove(0))?)
                } else {
                    note = Some(notes::meant(&keep, None)?)
                }
            } else {
                text = Some(piped()?)
            }
            let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
            let text = text.unwrap_or_else(|| note.map(|n| n.text.clone()).unwrap_or_default());
            let title = notes::title(&text);
            let given = Given { text: &text, note: note.map_or("", |n| &n.id), title: &title, args: &args };
            match commands::run(name, &given, Duration::from_secs(settings.patience as u64))? {
                Gave::Instead(t) | Gave::Add(t) | Gave::Say(t) => {
                    done(t.strip_suffix('\n').unwrap_or(&t), json!({"text": t}))
                }
                Gave::Nothing => Ok(()),
            }
        }
        ["path", rest @ ..] => {
            let id = notes::meant(&keep, one(rest)?)?.id.clone();
            let path = keep.path(&id).ok_or("This note has no file yet")?;
            done(&path.display().to_string(), json!({"id": id, "path": path}))
        }
        [first, ..] => Err(match *first {
            "collect" => "Use collect on, or collect off".into(),
            "throw" | "back" | "slot" | "lock" | "unlock" | "import" | "search" | "finish" | "run" => {
                format!("{first} needs something after it. \"utakata help\" says what")
            }
            _ => format!(
                "there is no command \"{first}\". \"utakata help\" lists them. For a new note: utakata new {}",
                words.join(" ")
            ),
        }),
        [] => Ok(()),
    }
}

type Done<'a> = dyn Fn(&str, Value) -> Result<(), String> + 'a;

fn one<'a>(rest: &[&'a str]) -> Result<Option<&'a str>, String> {
    match rest {
        [] => Ok(None),
        [w] => Ok(Some(w)),
        w => Err(format!("Name one note. Put a title of several words in quotes: \"{}\"", w.join(" "))),
    }
}
fn known(n: &Note) -> (String, String) {
    (n.id.clone(), notes::called(n))
}
/// Makes a note. It is on the disk when this returns.
fn make(keep: &mut Keep, text: &str) -> Result<String, String> {
    if text.trim().is_empty() {
        return Err("There is no text for a note".into());
    }
    let id = kept(keep.make(text, now()))?;
    kept(keep.settle())?;
    Ok(id)
}
fn told(keep: &Keep, id: &str, done: &Done, before: &str) -> Result<(), String> {
    let n = keep.note(id).ok_or("The note is gone")?;
    done(&format!("{before}{}", notes::called(n)), json!({"id": id, "title": notes::title(&n.text)}))
}

fn new(keep: &mut Keep, s: &Said, words: &[&str], done: &Done) -> Result<(), String> {
    let text = if s.selected {
        let said = ask("wl-paste", &["--primary", "--no-newline"], b"").unwrap_or_default();
        String::from_utf8_lossy(&said).into_owned()
    } else if words.is_empty() && line::display().is_some() && !s.quiet && nothing_comes() {
        // Started by a key of the desktop: no terminal, and no pipe to read from.
        String::new()
    } else {
        text(words)?
    };
    if text.trim().is_empty() {
        return line::window(json!({"do": "new", "text": ""})).map(drop);
    }
    let id = make(keep, &text)?;
    if line::display().is_some() && !s.quiet {
        line::window(json!({"do": "open", "note": id}))?;
    }
    told(keep, &id, done, "New: ")
}
/// Whether stdin has nothing to read: it is a terminal, a device or a socket, not a
/// pipe or a file.
fn nothing_comes() -> bool {
    use std::os::unix::fs::FileTypeExt;
    io::stdin().is_terminal()
        || fs::metadata("/dev/stdin").map_or(true, |m| m.file_type().is_char_device() || m.file_type().is_socket())
}

fn add(keep: &mut Keep, text: &str, to: Option<&str>, done: &Done) -> Result<(), String> {
    let Some(to) = to else {
        // Somebody may be writing in the note in front, so an open window adds it itself.
        if let Ok(v) = line::ask(&json!({"do": "append", "text": text.trim_end_matches('\n')})) {
            line::answered(v)?;
            return done("Added to the note in front", json!({"ok": true}));
        }
        return match keep.notes().first().map(|n| n.id.clone()) {
            Some(id) => put(keep, &id, text, done),
            None => {
                let id = make(keep, text)?;
                told(keep, &id, done, "New: ")
            }
        };
    };
    let id = notes::find(keep.notes(), to)?.id.clone();
    put(keep, &id, text, done)
}
fn put(keep: &mut Keep, id: &str, text: &str, done: &Done) -> Result<(), String> {
    let n = keep.note(id).ok_or("The note is gone")?;
    if n.locked {
        return Err(format!("{} is locked. \"utakata unlock {id}\" unlocks it", notes::called(n)));
    }
    let all = notes::joined(&n.text, text);
    kept(keep.write(id, &all, now()).and_then(|_| keep.settle()))?;
    told(keep, id, done, "Added to: ")
}

fn list<'a>(all: impl Iterator<Item = &'a Note>, as_json: bool) -> Result<(), String> {
    if as_json {
        return say(all.map(|n| notes::json(n, false)).collect::<Value>());
    }
    let now = now();
    for n in all {
        say(notes::line(n, now))?;
    }
    Ok(())
}
/// Prints the list whenever it changes, for the island. It ends when nobody reads its
/// output any more.
fn follow(mut keep: Keep, s: &Said) -> Result<(), String> {
    let most = s.most.unwrap_or(usize::MAX);
    let mut last = String::new();
    loop {
        let all: Value = keep.notes().iter().take(most).map(|n| notes::json(n, false)).collect();
        let all = all.to_string();
        if all != last {
            say(&all)?;
            last = all;
        }
        // The second one, stdout, only reports that its reader is gone.
        let mut fds = [(keep.as_fd().as_raw_fd(), libc::POLLIN), (1, 0)].map(|(fd, events)| libc::pollfd {
            fd,
            events,
            revents: 0,
        });
        if unsafe { libc::poll(fds.as_mut_ptr(), 2, -1) } < 0 {
            let e = io::Error::last_os_error();
            if e.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Err(e.to_string());
        }
        if fds[1].revents != 0 {
            return Ok(());
        }
        // Typing is saved in many small steps; this takes them together.
        thread::sleep(Duration::from_millis(150));
        kept(keep.look())?;
    }
}

fn go_back(keep: &mut Keep, what: &str, n: usize) -> Result<(String, String), String> {
    let id = notes::find(keep.notes(), what)?.id.clone();
    let all = kept(keep.past(&id))?;
    let then = all.get(n - 1).ok_or(format!("This note has only {}", many(all.len(), "earlier version")))?;
    kept(keep.go_back(&id, then, now()))?;
    keep.note(&id).map(known).ok_or("The note is gone".into())
}
fn past(keep: &Keep, id: &str, at: Option<usize>, as_json: bool) -> Result<(), String> {
    let all = kept(keep.past(id))?;
    if let Some(n) = at {
        let p = all.get(n - 1).ok_or(format!("This note has only {}", many(all.len(), "earlier version")))?;
        return if as_json {
            say(json!({"at": p.at, "text": p.text}))
        } else {
            say(p.text.strip_suffix('\n').unwrap_or(&p.text))
        };
    }
    if as_json {
        return say(all.iter().map(|p| json!({"at": p.at, "text": p.text})).collect::<Value>());
    }
    let now = now();
    for (i, p) in all.iter().enumerate() {
        let lines = p.text.lines().filter(|l| !l.trim().is_empty()).count();
        say(format!(
            "{:>3} {:>12}  {}, {}",
            i + 1,
            when(p.at, now),
            many(lines, "line"),
            many(p.text.chars().count(), "character")
        ))?;
    }
    if all.is_empty() { say("It has no earlier versions") } else { Ok(()) }
}

fn export(keep: &mut Keep, s: &Said, what: Option<&str>, settings: &Settings) -> Result<(), String> {
    let kind = s
        .kind
        .clone()
        .or(s
            .out
            .as_ref()
            .and_then(|p| p.extension())
            .map(|e| e.to_string_lossy().into_owned())
            .filter(|e| give::KINDS.contains(&e.as_str())))
        .unwrap_or("md".into());
    if s.all {
        if what.is_some() {
            return Err("Use --all or name one note, not both".into());
        }
        let dir = s
            .out
            .as_ref()
            .ok_or("--all needs --out FOLDER, or --out FILE.tar for the bin and the earlier versions too")?;
        let wrong = |e: io::Error| format!("{}: {e}", dir.display());
        if dir.extension().is_some_and(|e| e == "tar") {
            keep.give_all(dir).map_err(wrong)?;
        } else if kind == "md" {
            // With the pictures in them.
            keep.give_folder(dir, "md").map_err(wrong)?;
        } else {
            fs::create_dir_all(dir).map_err(wrong)?;
            for n in keep.notes() {
                give::save(n, &kind, Some(dir), settings)?;
            }
        }
        return say(if s.json {
            json!({"notes": keep.notes().len()}).to_string()
        } else {
            format!("{} in {}", many(keep.notes().len(), "note"), dir.display())
        });
    }
    let n = notes::meant(keep, what)?;
    match &s.out {
        Some(out) => {
            let path = give::save(n, &kind, Some(out), settings)?;
            say(if s.json { json!({"path": path}).to_string() } else { path.display().to_string() })
        }
        None => {
            let text = give::made(n, &kind, settings)?;
            if s.json { say(json!({"text": text})) } else { say(text.strip_suffix('\n').unwrap_or(&text)) }
        }
    }
}

fn sum(keep: &Keep, text: &str, as_json: bool, settings: &Settings) -> Result<(), String> {
    if text.trim().is_empty() {
        return Err("Use sum \"3 ft in cm\", or send lines through a pipe".into());
    }
    let all = notes::sums(text, keep.notes(), settings);
    if as_json {
        say(all.iter().map(|(l, a)| json!({"line": l, "answer": a.as_ref().filter(|a| a.good).map(|a| &a.plain), "shown": a.as_ref().map(|a| &a.shown), "good": a.as_ref().is_some_and(|a| a.good)})).collect::<Value>())?;
    } else {
        for (_, a) in &all {
            if let Some(a) = a.as_ref().filter(|a| a.good) {
                say(&a.shown)?
            }
        }
    }
    match all.iter().find(|(_, a)| a.as_ref().is_some_and(|a| !a.good)) {
        Some((l, Some(a))) => Err(format!("{l}: {}", a.shown)),
        _ if all.iter().all(|(_, a)| a.is_none()) => Err(format!("There is no sum in \"{}\"", text.trim())),
        _ => Ok(()),
    }
}

fn list_clocks(as_json: bool) -> Result<(), String> {
    let clocks = clocks::Clocks::open(clocks::file());
    if as_json {
        return say(clocks.json());
    }
    let now = now();
    for c in clocks.all.iter().filter(|c| c.running) {
        let name = if c.name.is_empty() { "Timer" } else { &c.name };
        say(match c.end {
            Some(e) => format!("{:>12}  {name}, until {}", clocks::length(e.saturating_sub(now)), when(e, now)),
            None => format!("{:>12}  {name}", "counts up"),
        })?;
    }
    Ok(())
}

/// wl-paste runs this for everything that is copied while Utakata collects. Whether it
/// is text or a password is in CLIPBOARD_STATE; asking again might tell of a later copy.
/// Copies from programs left out of the clipboard's history are not collected either.
fn copied() -> Result<(), String> {
    let data = std::env::var("CLIPBOARD_STATE").as_deref() == Ok("data");
    let text = if data { piped().ok().filter(|_| may_keep().is_ok_and(|may| may)) } else { None };
    line::ask(&json!({"do": "copied", "text": text})).map(drop).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn said(line: &str) -> Result<Said, String> {
        read(line.split(' ').map(String::from).collect())
    }
    #[test]
    fn left_out_it_opens_no_window_and_keeps_the_notes() {
        let out = |words: &[&str], quiet| left_out(words, quiet, "# mine\nniri\n utakata # no\n");
        assert!(out(&[], false) && out(&["show"], false) && out(&["stay"], false) && out(&["new"], false));
        assert!(
            !out(&["new", "milk"], true)
                && !out(&["list"], false)
                && !out(&["export"], false)
                && !out(&["settings", "get", "currency"], false)
        );
        assert!(!left_out(&[], false, "") && !left_out(&[], false, "#utakata\nutakata-other\n"));
    }
    #[test]
    fn options_stand_anywhere() {
        let s = said("add --json two words --to Shop").unwrap();
        assert_eq!((s.words.join(" ").as_str(), s.json, s.to.as_deref()), ("add two words", true, Some("Shop")));
        assert_eq!(said("add -- --json").unwrap().words, ["add", "--json"]);
        assert_eq!(said("add - -5").unwrap().words, ["add", "-", "-5"]);
        assert!(said("add --what").is_err() && said("add x --to").is_err() && said("back x --past 0").is_err());
    }
    #[test]
    fn the_help_fits_a_terminal() {
        for l in HELP.lines() {
            assert!(l.chars().count() <= 80, "{l}");
        }
    }
}
