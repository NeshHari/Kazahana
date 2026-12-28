//! `watari agenda`: events from the calendars on this machine. It reads the iCalendar
//! files of desktop calendars and vdirsyncer, and writes only to a file of its own.
//! It never uses the network.
mod cities;
mod ical;
mod repeat;
mod watch;
mod zone;

use crate::util::*;
use ical::{Book, New, Reader, moment};
use serde_json::{Value, json};
use std::fs;
use std::io::Read;
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use zone::{DAY, Zone};

const SAY: &str = "usage: watari agenda FROM TO (days, such as 2026-12-24)
               watari agenda add EVENT | change UID TIME one|all EVENT | remove UID TIME one|all
               watari agenda restore (the event on stdin, as remove printed it)
               watari agenda watch | cities | zones NAME...
EVENT is JSON: title, start and end (2026-12-24T19:30, or 2026-12-24 for a whole day), place, rule";

fn own_file() -> PathBuf {
    data().join("xw/agenda.ics")
}
/// Where vdirsyncer, khal and GNOME keep calendars.
fn folders() -> Vec<PathBuf> {
    vec![
        data().join("calendars"),
        data().join("khal/calendars"),
        data().join("evolution/calendar"),
        home().join(".calendars"),
    ]
}

struct Calendar {
    name: String,
    colour: String,
    files: Vec<PathBuf>,
    ours: bool,
}
/// The theme colour nearest to #rrggbb, by hue. Greys are lavender.
fn near(hex: &str) -> Option<&'static str> {
    let hex = hex.trim().trim_matches('"').strip_prefix('#')?;
    let part = |i: usize| Some(f64::from(u8::from_str_radix(hex.get(i..i + 2)?, 16).ok()?));
    let (r, g, b) = (part(0)?, part(2)?, part(4)?);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    if max - min < 24. {
        return Some("lavender");
    }
    let hue = 60.
        * if max == r {
            ((g - b) / (max - min)).rem_euclid(6.)
        } else if max == g {
            (b - r) / (max - min) + 2.
        } else {
            (r - g) / (max - min) + 4.
        };
    const HUES: [(&str, f64); 10] = [
        ("red", 350.),
        ("peach", 22.),
        ("yellow", 45.),
        ("green", 115.),
        ("teal", 170.),
        ("sky", 191.),
        ("blue", 217.),
        ("lavender", 238.),
        ("mauve", 270.),
        ("pink", 316.),
    ];
    let turn = |h: f64| (h - hue).abs().min(360. - (h - hue).abs());
    HUES.iter().min_by(|a, b| turn(a.1).total_cmp(&turn(b.1))).map(|h| h.0)
}
fn contents(path: &Path, limit: u64) -> std::io::Result<Vec<u8>> {
    let file = fs::File::options().read(true).custom_flags(libc::O_NONBLOCK).open(path)?;
    if !file.metadata()?.is_file() {
        return Err(std::io::Error::other("it is not a regular file"));
    }
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(std::io::Error::other("the file is too large"));
    }
    Ok(bytes)
}
fn said(path: &Path) -> Option<String> {
    String::from_utf8(contents(path, 65536).ok()?).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}
/// A folder with .ics files in it is one calendar. At the top, each file is a calendar.
fn gather(dir: &Path, top: bool, deep: usize, out: &mut Vec<Calendar>) {
    let Ok(all) = fs::read_dir(dir) else { return };
    let (mut files, mut below) = (vec![], vec![]);
    for e in all.flatten() {
        let name = e.file_name();
        let Some(name) = name.to_str().filter(|n| !n.starts_with('.') && *n != "trash") else { continue };
        let path = e.path();
        if name.ends_with(".ics") {
            files.push(path);
        } else if deep > 0 && e.file_type().is_ok_and(|t| t.is_dir() || t.is_symlink() && path.is_dir()) {
            below.push(path);
        }
    }
    files.sort();
    below.sort();
    let stem = |p: &Path| p.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
    if top {
        out.extend(files.into_iter().map(|f| Calendar {
            name: stem(&f),
            colour: String::new(),
            files: vec![f],
            ours: false,
        }));
    } else if !files.is_empty() {
        let id = dir.file_name().and_then(|s| s.to_str()).unwrap_or("").to_string();
        // GNOME keeps the name and the colour elsewhere.
        let gnome = said(&config().join(format!("evolution/sources/{id}.source"))).unwrap_or_default();
        let field =
            |n: &str| gnome.lines().find_map(|l| l.strip_prefix(n)?.strip_prefix('=').map(|v| v.trim().to_string()));
        let name = said(&dir.join("displayname")).or(field("DisplayName")).unwrap_or(if id == "system" {
            "Personal".into()
        } else {
            id
        });
        let colour = said(&dir.join("color")).or(field("Color")).as_deref().and_then(near).unwrap_or("").to_string();
        out.push(Calendar { name, colour, files, ours: false });
    }
    for d in below {
        gather(&d, false, deep - 1, out);
    }
}
fn calendars() -> Vec<Calendar> {
    let mut out = vec![Calendar { name: "Mine".into(), colour: "sky".into(), files: vec![own_file()], ours: true }];
    for f in folders() {
        gather(&f, true, 4, &mut out);
    }
    // Calendars without a colour take the unused ones in turn.
    const TURN: [&str; 9] = ["peach", "green", "mauve", "pink", "teal", "yellow", "blue", "red", "lavender"];
    let had: Vec<String> = out.iter().map(|c| c.colour.clone()).collect();
    let mut free: Vec<&str> = TURN.iter().copied().filter(|t| !had.iter().any(|h| h == t)).collect();
    if free.is_empty() {
        free = TURN.to_vec();
    }
    for (c, colour) in out.iter_mut().filter(|c| c.colour.is_empty()).zip(free.iter().cycle()) {
        c.colour = (*colour).into();
    }
    out
}

fn day(s: &str) -> Option<i64> {
    moment(&s.replace('-', "")).filter(|m| m.1).map(|m| m.0)
}
/// The first web address in the event, such as a call to join.
fn link(e: &ical::Event) -> String {
    [&e.link, &e.place, &e.note]
        .iter()
        .find_map(|t| {
            let at = t.find("https://").or_else(|| t.find("http://"))?;
            Some(
                t[at..]
                    .split(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | ')'))
                    .next()?
                    .trim_end_matches(['.', ','])
                    .to_string(),
            )
        })
        .unwrap_or_default()
}
fn cut(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}
fn list(from: i64, to: i64) -> Value {
    let mut reader = Reader::new(Zone::here());
    let here = reader.here.clone();
    let (from, to) = (here.time(from), here.time(to));
    let mut out = vec![];
    let mut names = vec![];
    for mut c in calendars() {
        let start = out.len();
        for file in &c.files {
            let bytes = match contents(file, 64 * 1024 * 1024) {
                Ok(bytes) => bytes,
                Err(e) => {
                    eprintln!("{}: {e}", file.display());
                    continue;
                }
            };
            let text = String::from_utf8_lossy(&bytes);
            if let (false, 1, Some(name)) =
                (c.ours, c.files.len(), text.lines().take(40).find_map(|l| l.strip_prefix("X-WR-CALNAME:")))
            {
                c.name = name.trim().into();
            }
            let events = reader.read(&text);
            for t in ical::times(&events, from, to) {
                let e = &events[t.event];
                let series = e.rule.is_some() || e.instead.is_some();
                // A moved event has no rule itself: take that of its series.
                let rule = events
                    .iter()
                    .find(|m| m.uid == e.uid && m.rule.is_some())
                    .map_or(String::new(), |m| m.rule_here(&here));
                out.push(json!({
                    "id": format!("{} {}", e.uid, t.key), "uid": e.uid, "key": t.key,
                    "title": if e.title.is_empty() { "Busy".into() } else { cut(&e.title, 300) },
                    "start": t.start * 1000, "end": t.end * 1000, "allDay": e.start.date,
                    "place": cut(&e.place, 300), "note": cut(&e.note, 600), "link": link(e),
                    "colour": c.colour, "calendar": "", "mine": c.ours, "series": series, "rule": rule
                }));
            }
        }
        for e in &mut out[start..] {
            e["calendar"] = c.name.clone().into();
        }
        if !c.ours {
            names.push(json!({"name": c.name, "colour": c.colour}));
        }
    }
    out.sort_by_key(|e| (e["start"].as_i64(), e["end"].as_i64()));
    json!({"events": out, "calendars": names})
}

fn event(text: &str) -> Result<New, String> {
    let v: Value = serde_json::from_str(text).map_err(|_| "The event is not valid JSON")?;
    let word = |n: &str| v[n].as_str().unwrap_or("").trim().to_string();
    let time = |n: &str| {
        let s = word(n).replace(['-', ':'], "");
        let s = if s.contains('T') && s.len() == 13 { s + "00" } else { s };
        moment(&s).filter(|m| !m.2)
    };
    let (start, date, _) = time("start").ok_or("The event has no start")?;
    let (end, date_too, _) = time("end").ok_or("The event has no end")?;
    let rule = word("rule");
    if word("title").is_empty() {
        return Err("The event has no title".into());
    }
    if date != date_too || end < start || date && end == start {
        return Err("The event ends before it begins".into());
    }
    if !rule.is_empty() && (repeat::Repeat::parse(&rule).is_none() || rule.contains(char::is_whitespace)) {
        return Err("An event cannot repeat in this way".into());
    }
    Ok(New { title: word("title"), place: word("place"), start, end, date, rule })
}
/// Reads, changes and writes our own file under a lock. The new file is complete on the
/// disk before it replaces the old one.
fn edit(what: impl FnOnce(&mut Book, &mut Reader, i64) -> Result<(), String>) -> Result<(), String> {
    let file = own_file();
    let dir = file.parent().ok_or("no folder")?.to_path_buf();
    let fail = |e: std::io::Error| format!("The calendar could not be written: {e}");
    fs::create_dir_all(&dir).map_err(fail)?;
    let lock = fs::File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(dir.join(".agenda.lock"))
        .map_err(fail)?;
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX) } != 0 {
        return Err(fail(std::io::Error::last_os_error()));
    }
    // If it is a symlink, keep it and write its target.
    let file = fs::canonicalize(&file).unwrap_or(file);
    let old = match contents(&file, 64 * 1024 * 1024) {
        Ok(t) => String::from_utf8(t).map_err(|_| "The calendar is not UTF-8")?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("The calendar could not be read: {e}")),
    };
    let mut book = Book::read(&old)?;
    what(&mut book, &mut Reader::new(Zone::here()), (now_ms() / 1000) as i64)?;
    let text = book.text();
    if text.len() > 64 * 1024 * 1024 {
        return Err("The calendar is too large (over 64 MB)".into());
    }
    put(&file, &text, None).map_err(fail)
}

pub fn run(args: &[&str]) -> Result<(), String> {
    let all = |s: &str| match s {
        "all" => Ok(true),
        "one" => Ok(false),
        _ => Err(SAY.to_string()),
    };
    match args {
        ["add", text] => {
            let new = event(text)?;
            let uid = said(Path::new("/proc/sys/kernel/random/uuid"))
                .unwrap_or_else(|| format!("{:x}-{:x}", now_ms(), std::process::id()));
            edit(|b, r, now| {
                b.add(&uid, &new, &r.here.clone(), now);
                Ok(())
            })?;
            println!("{uid}");
            Ok(())
        }
        ["change", uid, key, which, text] => {
            let (new, which) = (event(text)?, all(which)?);
            edit(|b, r, now| b.change(uid, key, which, &new, r, now))
        }
        ["remove", uid, key, which] => {
            let which = all(which)?;
            let mut was = String::new();
            edit(|b, r, _| {
                was = b.told(uid);
                b.remove(uid, key, which, r)
            })?;
            println!("{was}");
            Ok(())
        }
        // Not as an argument: with a picture inside it an event is longer than one may be.
        ["restore"] => {
            let was = std::io::read_to_string(std::io::stdin()).map_err(|e| e.to_string())?;
            edit(|b, _, _| b.restore(&was))
        }
        ["watch"] => watch::run(&data(), &own_file(), &folders()).map_err(|e| e.to_string()),
        ["cities"] => {
            println!("{}", cities::all((now_ms() / 1000) as i64));
            Ok(())
        }
        ["zones", names @ ..] => {
            let now = (now_ms() / 1000) as i64;
            println!(
                "{}",
                Value::Object(
                    names.iter().filter_map(|n| Some((n.to_string(), cities::clock(&Zone::named(n)?, now)))).collect()
                )
            );
            Ok(())
        }
        [from, to] => {
            let (from, to) = day(from).zip(day(to)).filter(|(f, t)| f < t && t - f <= 5 * 366 * DAY).ok_or(SAY)?;
            println!("{}", list(from, to));
            Ok(())
        }
        _ => Err(SAY.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn calendar_files_and_fields() {
        crate::util::broken(
            &["#aa11ff", "2026-02-28", r#"{"title":"day","start":"20260101","end":"20260102"}"#],
            |s| {
                let _ = (near(s), day(s), event(s));
            },
        );
        let dir = std::env::temp_dir().join(format!("watari-agenda-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let file = dir.join("one.ics");
        fs::write(&file, "abc").unwrap();
        assert_eq!(contents(&file, 3).unwrap(), b"abc");
        assert!(contents(&file, 2).is_err());
        assert!(contents(&dir, 10).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn colours_by_their_hue() {
        assert_eq!(
            (near("#ff2968"), near("#1badf8ff"), near("#63da38"), near("#888888"), near("red")),
            (Some("red"), Some("sky"), Some("green"), Some("lavender"), None)
        );
    }
    #[test]
    fn events_as_they_are_told() {
        let e = event(r#"{"title":" A ","start":"2026-12-24T19:30","end":"2026-12-24T20:30","rule":"FREQ=DAILY"}"#)
            .unwrap();
        assert_eq!((e.title.as_str(), e.end - e.start, e.date), ("A", 3600, false));
        for bad in [
            "",
            "{}",
            r#"{"title":"A","start":"2026-12-24","end":"2026-12-24"}"#,
            r#"{"title":"A","start":"2026-12-24T10:00","end":"2026-12-24T09:00"}"#,
            r#"{"title":"","start":"2026-12-24","end":"2026-12-25"}"#,
            r#"{"title":"A","start":"2026-02-30","end":"2026-12-25"}"#,
            r#"{"title":"A","start":"2026-12-24","end":"2026-12-25","rule":"FREQ=DAILY\nX:1"}"#,
        ] {
            assert!(event(bad).is_err(), "{bad}");
        }
    }
    #[test]
    fn many_thousand_are_quick() {
        let mut text = String::from("BEGIN:VCALENDAR\r\n");
        for i in 0..8000 {
            let d = ical::date((20000 + i % 900) * DAY);
            let rule = if i % 10 == 0 { "RRULE:FREQ=WEEKLY;BYDAY=MO,WE\r\n" } else { "" };
            text += &format!(
                "BEGIN:VEVENT\r\nUID:{i}\r\nDTSTART;TZID=Europe/Berlin:{d}T100000\r\nDTEND;TZID=Europe/Berlin:{d}T110000\r\nSUMMARY:Event {i}\r\nDESCRIPTION:Some words that\r\n  go on here\r\n{rule}END:VEVENT\r\n"
            );
        }
        text += "END:VCALENDAR\r\n";
        let t = std::time::Instant::now();
        let mut r = Reader::new(Zone::named("Europe/Berlin").unwrap());
        let e = r.read(&text);
        let n = ical::times(&e, 20400 * DAY, 20500 * DAY).len();
        assert!(e.len() == 8000 && n > 10_000, "{n}");
        println!("8000 events, {n} times: {:?}", t.elapsed());
    }
}
