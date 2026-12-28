//! Reads and writes iCalendar (RFC 5545): events with their time zones, repeats,
//! exceptions, and single events of a series that were moved.
use super::repeat::{Repeat, Until};
use super::zone::{DAY, Zone, civil, days};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// "20261224T193000Z" as seconds since 1970 in its own zone, whether it is a whole
/// day, and whether it is in UTC.
pub fn moment(v: &str) -> Option<(i64, bool, bool)> {
    let b = v.as_bytes();
    if !v.is_ascii() || b.len() < 8 {
        return None;
    }
    let n = |a: usize, z: usize| {
        b[a..z].iter().try_fold(0i64, |v, c| c.is_ascii_digit().then(|| v * 10 + i64::from(c - b'0')))
    };
    let (y, m, d) = (n(0, 4)?, n(4, 6)?, n(6, 8)?);
    if !(1..=12).contains(&m) || !(1..=super::zone::month_length(y, m)).contains(&d) {
        return None;
    }
    let day = days(y, m, d) * DAY;
    if b.len() == 8 {
        return Some((day, true, false));
    }
    if b[8] != b'T' || b.len() < 15 {
        return None;
    }
    let (h, min, s) = (n(9, 11)?, n(11, 13)?, n(13, 15)?);
    (h < 24 && min < 60 && s <= 60).then_some((day + h * 3600 + min * 60 + s, false, b.get(15) == Some(&b'Z')))
}
pub fn stamp(local: i64) -> String {
    let s = local.rem_euclid(DAY);
    format!("{}T{:02}{:02}{:02}", date(local), s / 3600, s / 60 % 60, s % 60)
}
pub fn date(local: i64) -> String {
    let (y, m, d) = civil(local.div_euclid(DAY));
    format!("{y:04}{m:02}{d:02}")
}
/// "P1DT2H30M", "-PT15M", "P2W": whole days, and seconds.
fn duration(v: &str) -> Option<(i64, i64)> {
    let (sign, v) = match v.strip_prefix('-') {
        Some(v) => (-1, v),
        None => (1, v.trim_start_matches('+')),
    };
    let (mut whole, mut rest, mut n) = (0, 0, None::<i64>);
    for c in v.strip_prefix('P')?.chars() {
        match (c, n) {
            ('0'..='9', _) => {
                n = Some(
                    n.unwrap_or(0)
                        .checked_mul(10)?
                        .checked_add(i64::from(c as u8 - b'0'))
                        .filter(|n| *n < 10_000_000)?,
                )
            }
            ('T', None) => {}
            ('W', Some(x)) => (whole, n) = (whole + 7 * x, None),
            ('D', Some(x)) => (whole, n) = (whole + x, None),
            ('H', Some(x)) => (rest, n) = (rest + 3600 * x, None),
            ('M', Some(x)) => (rest, n) = (rest + 60 * x, None),
            ('S', Some(x)) => (rest, n) = (rest + x, None),
            _ => return None,
        }
    }
    Some((sign * whole, sign * rest))
}

/// Joins folded lines: a line that begins with a space or a tab continues the last one.
pub fn unfold(text: &str) -> Cow<'_, str> {
    if !text.contains("\n ") && !text.contains("\n\t") {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    for line in text.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        match line.strip_prefix([' ', '\t']) {
            Some(more) => out.push_str(more),
            None => {
                if !out.is_empty() {
                    out.push('\n');
                }
                out.push_str(line);
            }
        }
    }
    Cow::Owned(out)
}
/// At most 75 bytes to a line, never split inside a character.
fn fold(line: &str, out: &mut String) {
    let mut room = 75;
    for c in line.chars() {
        if c.len_utf8() > room {
            out.push_str("\r\n ");
            room = 74;
        }
        out.push(c);
        room -= c.len_utf8();
    }
    out.push_str("\r\n");
}
fn plain(v: &str) -> String {
    if !v.contains('\\') {
        return v.to_string();
    }
    let mut out = String::with_capacity(v.len());
    let mut all = v.chars();
    while let Some(c) = all.next() {
        match c {
            '\\' => match all.next() {
                Some('n' | 'N') => out.push('\n'),
                Some(c) => out.push(c),
                None => {}
            },
            c => out.push(c),
        }
    }
    out
}
fn escaped(v: &str) -> String {
    let mut out = String::with_capacity(v.len() + 8);
    for c in v.chars() {
        match c {
            '\n' => out.push_str("\\n"),
            '\\' | ',' | ';' => out.extend(['\\', c]),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}
/// NAME;PARAM=VALUE;PARAM="a:b":VALUE
struct Line<'a> {
    name: &'a str,
    params: &'a str,
    value: &'a str,
}
fn line(text: &str) -> Option<Line<'_>> {
    let mut quoted = false;
    let colon = text.bytes().position(|c| {
        quoted ^= c == b'"';
        c == b':' && !quoted
    })?;
    let (head, value) = (&text[..colon], &text[colon + 1..]);
    let (name, params) = head.split_once(';').unwrap_or((head, ""));
    Some(Line { name, params, value })
}
impl<'a> Line<'a> {
    fn param(&self, name: &str) -> Option<&'a str> {
        let mut quoted = false;
        self.params
            .split(move |c| {
                quoted ^= c == '"';
                c == ';' && !quoted
            })
            .find_map(|p| p.split_once('=').filter(|(n, _)| n.eq_ignore_ascii_case(name)))
            .map(|(_, v)| v.trim_matches('"'))
    }
}

/// The time zones that a file defines itself (VTIMEZONE).
pub fn zones(text: &str) -> HashMap<String, Zone> {
    let mut out = HashMap::new();
    let (mut name, mut parts, mut now) = (None::<String>, vec![], None::<(i64, i64, i64, Option<Repeat>)>);
    let off = |v: &str| {
        let v = v.trim();
        let n = v.trim_start_matches(['+', '-']);
        let two = |a: usize| n.get(a..a + 2).and_then(|x| x.parse::<i64>().ok());
        let s = two(0)? * 3600 + two(2)? * 60 + two(4).unwrap_or(0);
        Some(if v.starts_with('-') { -s } else { s })
    };
    let mut inside = false;
    for l in unfold(text).lines().filter_map(line) {
        match (l.name, l.value.trim()) {
            ("BEGIN", "VTIMEZONE") => (inside, name, parts) = (true, None, vec![]),
            ("END", "VTIMEZONE") => {
                inside = false;
                if let (Some(n), false) = (name.take(), parts.is_empty()) {
                    out.insert(n.clone(), Zone::described(&n, &parts));
                }
            }
            ("BEGIN", "STANDARD" | "DAYLIGHT") if inside => now = Some((0, 0, 0, None)),
            ("END", "STANDARD" | "DAYLIGHT") => parts.extend(now.take()),
            ("TZID", v) if inside => name = Some(v.to_string()),
            (n, v) => {
                if let Some(p) = &mut now {
                    match n {
                        "DTSTART" => p.0 = moment(v).map_or(0, |m| m.0),
                        "TZOFFSETFROM" => p.1 = off(v).unwrap_or(0),
                        "TZOFFSETTO" => p.2 = off(v).unwrap_or(0),
                        "RRULE" => p.3 = Repeat::parse(v),
                        _ => {}
                    }
                }
            }
        }
    }
    out
}

/// A time as it is written: local time in a zone, or a whole day.
#[derive(Clone, Debug)]
pub struct When {
    pub local: i64,
    pub date: bool,
    pub zone: Rc<Zone>,
}
impl When {
    pub fn time(&self) -> i64 {
        self.zone.time(self.local)
    }
}
#[derive(Clone, Debug)]
pub struct Event {
    pub uid: String,
    pub title: String,
    pub place: String,
    pub note: String,
    pub link: String,
    pub start: When,
    /// Whole days and seconds.
    length: (i64, i64),
    pub rule: Option<(Repeat, String)>,
    more: Vec<When>,
    not: Vec<When>,
    /// RECURRENCE-ID: the time in the series that this event replaces.
    pub instead: Option<When>,
    cancelled: bool,
}
/// One occurrence of an event.
#[derive(Debug)]
pub struct Time {
    pub event: usize,
    pub start: i64,
    pub end: i64,
    /// Which one of a series it is: its start before any move.
    pub key: String,
}

/// Reads events, and caches the zones it has read.
pub struct Reader {
    pub here: Rc<Zone>,
    utc: Rc<Zone>,
    known: HashMap<String, Option<Rc<Zone>>>,
}
impl Reader {
    pub fn new(here: Zone) -> Reader {
        Reader { here: Rc::new(here), utc: Rc::new(Zone::utc()), known: HashMap::new() }
    }
    /// The system's zone of that name, also with a prefix that some programs add, as in
    /// "/example.org/20070129_1/Asia/Tokyo".
    fn zone(&mut self, name: &str) -> Option<Rc<Zone>> {
        if let Some(z) = self.known.get(name) {
            return z.clone();
        }
        let parts: Vec<&str> = name.split('/').collect();
        let z = Zone::named(name)
            .or_else(|| {
                (1..=3)
                    .rev()
                    .filter(|n| *n < parts.len())
                    .find_map(|n| Zone::named(&parts[parts.len() - n..].join("/")))
            })
            .map(Rc::new);
        self.known.insert(name.into(), z.clone());
        z
    }
    fn whens(&mut self, l: &Line, own: &mut Option<HashMap<String, Rc<Zone>>>, text: &str) -> Vec<When> {
        let mut out = vec![];
        for v in l.value.split(',') {
            let Some((local, date, utc)) = moment(v.trim().split('/').next().unwrap_or("")) else { continue };
            let zone = if utc {
                self.utc.clone()
            } else if date {
                self.here.clone()
            } else {
                match l.param("TZID") {
                    None => self.here.clone(),
                    // Shared by all events of the file: a zone with a thousand changes is 16 KB.
                    Some(name) => self.zone(name).unwrap_or_else(|| {
                        let own =
                            own.get_or_insert_with(|| zones(text).into_iter().map(|(n, z)| (n, Rc::new(z))).collect());
                        own.get(name).unwrap_or(&self.here).clone()
                    }),
                }
            };
            out.push(When { local, date, zone });
        }
        out
    }
    pub fn read(&mut self, text: &str) -> Vec<Event> {
        let text = unfold(text);
        let mut own = None;
        let mut out = vec![];
        let mut depth = 0;
        let mut e: Option<Draft> = None;
        for l in text.lines() {
            let Some(l) = line(l.strip_suffix('\r').unwrap_or(l)) else { continue };
            match (l.name, &mut e) {
                ("BEGIN", None) if l.value.trim() == "VEVENT" => (e, depth) = (Some(Draft::default()), 0),
                ("BEGIN", Some(_)) => depth += 1,
                ("END", Some(_)) if depth > 0 => depth -= 1,
                ("END", Some(_)) => out.extend(e.take().and_then(Draft::done)),
                (name, Some(d)) if depth == 0 => match name {
                    "UID" => d.uid = l.value.trim().into(),
                    "SUMMARY" => d.title = plain(l.value).trim().into(),
                    "LOCATION" => d.place = plain(l.value).trim().into(),
                    "DESCRIPTION" => d.note = plain(l.value).trim().into(),
                    "URL" => d.link = l.value.trim().into(),
                    "STATUS" => d.cancelled = l.value.trim().eq_ignore_ascii_case("CANCELLED"),
                    "DTSTART" => d.start = self.whens(&l, &mut own, &text).pop(),
                    "DTEND" => d.end = self.whens(&l, &mut own, &text).pop(),
                    "DURATION" => d.length = duration(l.value.trim()),
                    "RRULE" => d.rule = Repeat::parse(l.value).map(|r| (r, l.value.trim().to_string())),
                    "RDATE" => d.more.extend(self.whens(&l, &mut own, &text)),
                    "EXDATE" => d.not.extend(self.whens(&l, &mut own, &text)),
                    "RECURRENCE-ID" => d.instead = self.whens(&l, &mut own, &text).pop(),
                    _ => {}
                },
                _ => {}
            }
        }
        out
    }
}
#[derive(Default)]
struct Draft {
    uid: String,
    title: String,
    place: String,
    note: String,
    link: String,
    start: Option<When>,
    end: Option<When>,
    length: Option<(i64, i64)>,
    rule: Option<(Repeat, String)>,
    more: Vec<When>,
    not: Vec<When>,
    instead: Option<When>,
    cancelled: bool,
}
impl Draft {
    fn done(self) -> Option<Event> {
        let start = self.start?;
        let length = match (self.end, self.length) {
            (Some(end), _) if start.date => ((end.local - start.local).div_euclid(DAY).max(1), 0),
            (Some(end), _) => (0, (end.time() - start.time()).max(0)),
            (None, Some((d, s))) if start.date => ((d + s / DAY).max(1), 0),
            (None, Some((d, s))) => (d.max(0), s.max(0)),
            (None, None) => (i64::from(start.date), 0),
        };
        Some(Event {
            uid: self.uid,
            title: self.title,
            place: self.place,
            note: self.note,
            link: self.link,
            start,
            length,
            rule: self.rule,
            more: self.more,
            not: self.not,
            instead: self.instead,
            cancelled: self.cancelled,
        })
    }
}
impl Event {
    fn end(&self, start: &When) -> i64 {
        let day = When { local: start.local + self.length.0 * DAY, ..start.clone() };
        (if self.length.0 == 0 { start.time() } else { day.time() }) + self.length.1
    }
    pub fn key(when: &When) -> String {
        if when.date { date(when.local) } else { stamp(when.time()) + "Z" }
    }
    /// The rule, with its end as a day in our zone: the island shows it so.
    pub fn rule_here(&self, here: &Zone) -> String {
        let Some((r, text)) = &self.rule else { return String::new() };
        let until = r.until.map(|u| match u {
            Until::Local(u) => date(u),
            Until::Utc(u) => date(here.local(u)),
        });
        text.split(';')
            .map(|p| match (p.split_once('='), &until) {
                (Some(("UNTIL", _)), Some(u)) => format!("UNTIL={u}"),
                _ => p.to_string(),
            })
            .collect::<Vec<_>>()
            .join(";")
    }
}

/// Every occurrence of these events between `from` and `to`, `to` not included.
pub fn times(events: &[Event], from: i64, to: i64) -> Vec<Time> {
    let mut out = vec![];
    // The times of each series that another event replaces.
    let moved: HashSet<(&str, i64)> =
        events.iter().filter_map(|e| Some((e.uid.as_str(), e.instead.as_ref()?.time()))).collect();
    for (i, e) in events.iter().enumerate() {
        let mut add = |start: &When, key: &When| {
            let (s, end) = (start.time(), e.end(start));
            if s < to && (end > from || s >= from) {
                out.push(Time { event: i, start: s, end, key: Event::key(key) });
            }
        };
        if let Some(instead) = &e.instead {
            if !e.cancelled {
                add(&e.start, instead);
            }
            continue;
        }
        if e.cancelled {
            continue;
        }
        let single = e.rule.is_none() && e.more.is_empty();
        let mut starts = vec![];
        match &e.rule {
            Some((rule, _)) => {
                let (day, second) = (e.start.local.div_euclid(DAY), e.start.local.rem_euclid(DAY));
                let first = e.start.zone.local(from).div_euclid(DAY) - e.length.0 - e.length.1 / DAY - 2;
                let last = e.start.zone.local(to).div_euclid(DAY) + 2;
                starts.extend(
                    rule.days_at(day, second, first, last, |d| e.start.zone.time(d * DAY + second))
                        .into_iter()
                        .map(|d| When { local: d * DAY + second, ..e.start.clone() }),
                );
            }
            None => starts.push(e.start.clone()),
        }
        starts.extend(e.more.iter().cloned());
        if !single {
            starts.sort_by_key(When::time);
            starts.dedup_by_key(|s| s.time());
        }
        for s in starts {
            let time = s.time();
            // An EXDATE that is a whole day also removes an event at any time of that day.
            let left_out = e
                .not
                .iter()
                .any(|n| if n.date { n.local.div_euclid(DAY) == s.local.div_euclid(DAY) } else { n.time() == time });
            if !left_out && !moved.contains(&(e.uid.as_str(), time)) {
                add(&s, &s);
            }
        }
    }
    out
}

/// An event to write.
#[derive(Clone, Debug)]
pub struct New {
    pub title: String,
    pub place: String,
    pub start: i64,
    /// For whole days this is the day after the last one.
    pub end: i64,
    pub date: bool,
    pub rule: String,
}
/// Our calendar file, kept as lines so that properties we do not know survive.
pub struct Book {
    lines: Vec<String>,
}
impl Book {
    pub fn read(text: &str) -> Result<Book, String> {
        if text.trim().is_empty() {
            return Ok(Book {
                lines: ["BEGIN:VCALENDAR", "VERSION:2.0", "PRODID:-//Kazahana//Watari//EN", "END:VCALENDAR"]
                    .map(String::from)
                    .to_vec(),
            });
        }
        let lines: Vec<String> =
            unfold(text).lines().map(|l| l.trim_end_matches('\r').to_string()).filter(|l| !l.is_empty()).collect();
        let whole = lines.first().is_some_and(|l| l.eq_ignore_ascii_case("BEGIN:VCALENDAR"))
            && lines.last().is_some_and(|l| l.eq_ignore_ascii_case("END:VCALENDAR"));
        if whole {
            Ok(Book { lines })
        } else {
            Err("The calendar file (~/.local/share/xw/agenda.ics) is damaged, so it was left as it is".into())
        }
    }
    pub fn text(&self) -> String {
        let mut out = String::new();
        for l in &self.lines {
            fold(l, &mut out);
        }
        out
    }
    /// The first and last line of every event with this UID.
    fn blocks(&self, uid: &str) -> Vec<(usize, usize)> {
        let mut out = vec![];
        let mut from = None;
        for (i, l) in self.lines.iter().enumerate() {
            match l.as_str() {
                "BEGIN:VEVENT" => from = Some(i),
                "END:VEVENT" => out.extend(
                    from.take()
                        .map(|f| (f, i))
                        .filter(|(f, t)| self.top(*f, *t, "UID").is_some_and(|u| self.lines[u][4..].trim() == uid)),
                ),
                _ => {}
            }
        }
        out
    }
    /// The line of a property of the event itself, not of an alarm inside it.
    fn top(&self, from: usize, to: usize, name: &str) -> Option<usize> {
        let mut depth = 0;
        (from + 1..to).find(|i| {
            let l = &self.lines[*i];
            if l.starts_with("BEGIN:") {
                depth += 1;
            } else if l.starts_with("END:") {
                depth -= 1;
            }
            depth == 0 && l.strip_prefix(name).is_some_and(|r| r.starts_with([':', ';']))
        })
    }
    fn drop(&mut self, (from, to): (usize, usize), names: &[&str]) -> usize {
        let mut to = to;
        for n in names {
            while let Some(i) = self.top(from, to, n) {
                self.lines.remove(i);
                to -= 1;
            }
        }
        to
    }
    fn when(name: &str, local: i64, date_only: bool, zone: &Zone) -> String {
        match (date_only, zone.name.as_str()) {
            (true, _) => format!("{name};VALUE=DATE:{}", date(local)),
            (_, "") => format!("{name}:{}", stamp(local)),
            (_, "UTC" | "Etc/UTC" | "UCT" | "Zulu") => format!("{name}:{}Z", stamp(local)),
            (_, z) => format!("{name};TZID={z}:{}", stamp(local)),
        }
    }
    fn write(new: &New, zone: &Zone) -> Vec<String> {
        let mut out = vec![
            Book::when("DTSTART", new.start, new.date, zone),
            Book::when("DTEND", new.end, new.date, zone),
            format!("SUMMARY:{}", escaped(&new.title)),
        ];
        if !new.place.is_empty() {
            out.push(format!("LOCATION:{}", escaped(&new.place)));
        }
        if !new.rule.is_empty() {
            // The island gives the last day as a date; the file needs a time in UTC.
            let rule = new.rule.split(';').map(|p| match p.strip_prefix("UNTIL=").and_then(moment) {
                Some((u, true, _)) if !new.date && !zone.name.is_empty() => {
                    format!("UNTIL={}Z", stamp(zone.time(u + DAY - 1)))
                }
                Some((u, true, _)) if !new.date => format!("UNTIL={}", stamp(u + DAY - 1)),
                _ => p.to_string(),
            });
            out.push(format!("RRULE:{}", rule.collect::<Vec<_>>().join(";")));
        }
        out
    }
    fn know(&mut self, zone: &Zone, new: &New) {
        let head = format!("TZID:{}", zone.name);
        if new.date
            || matches!(zone.name.as_str(), "" | "UTC" | "Etc/UTC" | "UCT" | "Zulu")
            || self.lines.contains(&head)
        {
            return;
        }
        let at =
            self.lines.iter().skip(1).position(|l| l.starts_with("BEGIN:")).map_or(self.lines.len() - 1, |i| i + 1);
        self.lines.splice(at..at, zone.write());
    }
    pub fn add(&mut self, uid: &str, new: &New, zone: &Zone, now: i64) {
        self.know(zone, new);
        let mut all = vec![
            "BEGIN:VEVENT".to_string(),
            format!("UID:{uid}"),
            format!("DTSTAMP:{}Z", stamp(now)),
            format!("CREATED:{}Z", stamp(now)),
        ];
        all.extend(Book::write(new, zone));
        all.push("END:VEVENT".into());
        let end = self.lines.len() - 1;
        self.lines.splice(end..end, all);
    }
    const OURS: [&'static str; 7] = ["DTSTART", "DTEND", "DURATION", "SUMMARY", "LOCATION", "DTSTAMP", "LAST-MODIFIED"];
    fn put(&mut self, at: (usize, usize), new: &New, zone: &Zone, now: i64, also: &[&str]) {
        let to = self.drop(at, &Book::OURS);
        let to = self.drop((at.0, to), also);
        let seq = self
            .top(at.0, to, "SEQUENCE")
            .and_then(|i| Some((i, self.lines[i].rsplit(':').next()?.trim().parse::<i64>().ok()?)));
        let mut all = Book::write(new, zone);
        all.extend([format!("DTSTAMP:{}Z", stamp(now)), format!("LAST-MODIFIED:{}Z", stamp(now))]);
        match seq {
            Some((i, n)) => self.lines[i] = format!("SEQUENCE:{}", n + 1),
            None => all.push("SEQUENCE:1".into()),
        }
        self.lines.splice(at.0 + 1..at.0 + 1, all);
    }
    fn parts(&self, uid: &str, reader: &mut Reader) -> Vec<((usize, usize), Event)> {
        self.blocks(uid)
            .into_iter()
            .filter_map(|b| Some((b, reader.read(&self.lines[b.0..=b.1].join("\n")).pop()?)))
            .collect()
    }
    /// Changes one event of a series, or all of it. `shown` is the one that was edited:
    /// the whole series moves by as much as that one does.
    pub fn change(
        &mut self,
        uid: &str,
        shown: &str,
        all: bool,
        new: &New,
        reader: &mut Reader,
        now: i64,
    ) -> Result<(), String> {
        let here = reader.here.clone();
        let parts = self.parts(uid, reader);
        let gone = || "That event is no longer there".to_string();
        let master = parts.iter().find(|p| p.1.instead.is_none());
        if let (false, Some((b, m))) = (all, master)
            && (m.rule.is_some() || !m.more.is_empty())
        {
            let new = New { rule: String::new(), ..new.clone() };
            let one = parts.iter().find(|p| p.1.instead.as_ref().is_some_and(|i| Event::key(i) == shown));
            if let Some((b, _)) = one {
                self.put(*b, &new, &here, now, &[]);
            } else {
                let (local, day, _) = moment(shown).ok_or_else(gone)?;
                let id = Book::when(
                    "RECURRENCE-ID",
                    if day { local } else { m.start.zone.local(local) },
                    m.start.date,
                    &m.start.zone,
                );
                let mut block = self.lines[b.0..=b.1].to_vec();
                block.insert(1, id);
                let at = self.lines.len() - 1;
                let n = block.len();
                self.lines.splice(at..at, block);
                self.put((at, at + n - 1), &new, &here, now, &["RRULE", "RDATE", "EXDATE"]);
            }
            self.know(&here, &new);
            return Ok(());
        }
        // The whole series, or an event that does not repeat.
        let (b, m) = master.or(parts.first()).ok_or_else(gone)?.clone();
        let (at, day, _) = moment(shown).ok_or_else(gone)?;
        let begins = |w: &When| if w.date { w.local } else { here.local(w.time()) };
        // One that had been moved before is shown where it is now, and `shown` says where it was.
        let moved = parts
            .iter()
            .find(|p| p.1.instead.as_ref().is_some_and(|i| Event::key(i) == shown))
            .filter(|p| p.1.start.date == m.start.date);
        let was = moved.map_or(if day { at } else { here.local(at) }, |p| begins(&p.1.start));
        let by = new.start - was;
        let start = if m.rule.is_some() && !new.rule.is_empty() { begins(&m.start) + by } else { new.start };
        let new = New { start, end: start + new.end - new.start, ..new.clone() };
        let shift = |w: &When| {
            let local = begins(w) + by;
            if new.date {
                local - local.rem_euclid(DAY)
            } else if w.date {
                local + new.start.rem_euclid(DAY)
            } else {
                local
            }
        };
        // From the back, so that the line numbers in front stay valid.
        let mut order: Vec<_> = parts.iter().collect();
        order.sort_by_key(|p| std::cmp::Reverse(p.0.0));
        for (at, e) in order {
            if *at == b {
                self.put(b, &new, &here, now, &["RRULE", "EXDATE", "RDATE"]);
                let mut extra: Vec<String> = m
                    .not
                    .iter()
                    .filter(|_| !new.rule.is_empty())
                    .map(|w| Book::when("EXDATE", shift(w), new.date, &here))
                    .collect();
                extra.extend(m.more.iter().map(|w| Book::when("RDATE", shift(w), new.date, &here)));
                self.lines.splice(b.0 + 1..b.0 + 1, extra);
            } else if let Some(i) = &e.instead {
                if new.rule.is_empty() {
                    self.lines.drain(at.0..=at.1);
                } else if let Some(l) = self.top(at.0, at.1, "RECURRENCE-ID") {
                    self.lines[l] = Book::when("RECURRENCE-ID", shift(i), new.date, &here);
                }
            }
        }
        self.know(&here, &new);
        Ok(())
    }
    /// Every line of the events with this UID, for `restore`.
    pub fn told(&self, uid: &str) -> String {
        self.blocks(uid).into_iter().map(|(f, t)| self.lines[f..=t].join("\n")).collect::<Vec<_>>().join("\n")
    }
    /// Puts an event back as `told` gave it, in place of what is left of it: its note, its repeats and all.
    pub fn restore(&mut self, text: &str) -> Result<(), String> {
        let bad = || "This is no event".to_string();
        let kept = Book { lines: text.lines().filter(|l| !l.is_empty()).map(String::from).collect() };
        let last = kept.lines.len().checked_sub(1).ok_or_else(bad)?;
        let first = kept.top(0, last, "UID").ok_or_else(bad)?;
        let uid = kept.lines[first][4..].trim().to_string();
        let mut next = 0;
        for (f, t) in kept.blocks(&uid) {
            if f != next {
                return Err(bad());
            }
            next = t + 1;
        }
        if next != last + 1 {
            return Err(bad());
        }
        for (f, t) in self.blocks(&uid).into_iter().rev() {
            self.lines.drain(f..=t);
        }
        let end = self.lines.len() - 1;
        self.lines.splice(end..end, kept.lines);
        Ok(())
    }
    pub fn remove(&mut self, uid: &str, shown: &str, all: bool, reader: &mut Reader) -> Result<(), String> {
        let parts = self.parts(uid, reader);
        let gone = || "That event is no longer there".to_string();
        let master = parts.iter().find(|p| p.1.instead.is_none());
        let series = master.filter(|p| !all && (p.1.rule.is_some() || !p.1.more.is_empty()));
        let mut away: Vec<(usize, usize)> = match series {
            Some(_) => parts
                .iter()
                .filter(|p| p.1.instead.as_ref().is_some_and(|i| Event::key(i) == shown))
                .map(|p| p.0)
                .collect(),
            None => parts.iter().map(|p| p.0).collect(),
        };
        if parts.is_empty() {
            return Err(gone());
        }
        let except = match series {
            Some((b, m)) => {
                let (at, day, _) = moment(shown).ok_or_else(gone)?;
                Some((
                    b.0,
                    Book::when("EXDATE", if day { at } else { m.start.zone.local(at) }, m.start.date, &m.start.zone),
                ))
            }
            None => None,
        };
        away.sort_by_key(|b| std::cmp::Reverse(b.0));
        let mut at = except.as_ref().map(|e| e.0);
        for (f, t) in away {
            self.lines.drain(f..=t);
            at = at.map(|a| if a > t { a - (t - f + 1) } else { a });
        }
        if let (Some(at), Some((_, l))) = (at, except) {
            self.lines.insert(at + 1, l);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn damaged_fields() {
        crate::util::broken(
            &["20260228T125959Z", "P1DT2H30M", "DTSTART;VALUE=DATE:20260301", "BEGIN:VEVENT\nSUMMARY:雪\nEND:VEVENT"],
            |s| {
                let _ = (moment(s), duration(s), line(s), unfold(s), Book::read(s));
            },
        );
    }
    fn reader() -> Reader {
        Reader::new(Zone::named("Europe/Berlin").unwrap())
    }
    fn at(s: &str) -> i64 {
        moment(s).unwrap().0
    }
    fn cal(body: &str) -> String {
        format!("BEGIN:VCALENDAR\nVERSION:2.0\n{body}\nEND:VCALENDAR\n").replace('\n', "\r\n")
    }
    /// Every occurrence, in Berlin time.
    fn shown(text: &str, from: &str, to: &str) -> Vec<String> {
        let mut r = reader();
        let e = r.read(text);
        let mut all: Vec<_> = times(&e, r.here.time(at(from)), r.here.time(at(to)))
            .into_iter()
            .map(|t| {
                (
                    t.start,
                    format!(
                        "{}-{} {}",
                        stamp(r.here.local(t.start)),
                        &stamp(r.here.local(t.end))[4..13],
                        e[t.event].title
                    ),
                )
            })
            .collect();
        all.sort();
        all.into_iter().map(|t| t.1).collect()
    }
    fn new(title: &str, start: &str, end: &str, rule: &str) -> New {
        New {
            title: title.into(),
            place: String::new(),
            start: at(start),
            end: at(end),
            date: start.len() == 8,
            rule: rule.into(),
        }
    }

    #[test]
    fn folded_escaped_and_quoted() {
        let t = cal(
            "BEGIN:VEVENT\nUID:1\nSUMMARY:Lunch\\, late\\; with \\\"\n  An\n a\\nand more\nLOCATION;ALTREP=\"http://a:b;c\":Caf\\\\e\nDTSTART;X=\"a;TZID=no\";TZID=\"Europe/Berlin\":20261224T120000\nDURATION:PT1H30M\nBEGIN:VALARM\nDESCRIPTION:not this\nEND:VALARM\nEND:VEVENT",
        );
        let e = reader().read(&t).pop().unwrap();
        assert_eq!(
            (e.title.as_str(), e.place.as_str(), e.note.as_str()),
            ("Lunch, late; with \" Ana\nand more", "Caf\\e", "")
        );
        assert_eq!(shown(&t, "20261224", "20261225"), [format!("20261224T120000-1224T1330 {}", e.title)]);
    }
    #[test]
    fn letters_are_not_cut_and_come_back() {
        let mut b = Book::read("").unwrap();
        let title = "Überraschung für Zoë, 花見 と 🌸; ".repeat(9);
        let zone = Zone::named("Europe/Berlin").unwrap();
        b.add("x", &new(title.trim(), "20261224T193000", "20261224T213000", ""), &zone, 0);
        let text = b.text();
        assert!(text.split("\r\n").all(|l| l.len() <= 75), "{text}");
        assert_eq!(reader().read(&text)[0].title, title.trim());
        assert_eq!(Book::read(&text).unwrap().text(), text);
    }
    #[test]
    fn whole_days_and_no_end() {
        let t = cal(
            "BEGIN:VEVENT\nUID:1\nSUMMARY:Trip\nDTSTART;VALUE=DATE:20261224\nDTEND;VALUE=DATE:20261227\nEND:VEVENT\nBEGIN:VEVENT\nUID:2\nSUMMARY:Day\nDTSTART;VALUE=DATE:20261226\nEND:VEVENT\nBEGIN:VEVENT\nUID:3\nSUMMARY:Point\nDTSTART:20261226T080000Z\nEND:VEVENT",
        );
        assert_eq!(
            shown(&t, "20261226", "20261227"),
            ["20261224T000000-1227T0000 Trip", "20261226T000000-1227T0000 Day", "20261226T090000-1226T0900 Point"]
        );
        assert_eq!(shown(&t, "20261227", "20261228"), [""; 0]);
    }
    #[test]
    fn the_time_stays_when_the_clocks_change() {
        // A weekly meeting in New York, seen from Berlin: an hour earlier in the weeks
        // when only New York has changed its clocks.
        let t = cal(
            "BEGIN:VEVENT\nUID:1\nSUMMARY:M\nDTSTART;TZID=America/New_York:20260304T100000\nDTEND;TZID=America/New_York:20260304T110000\nRRULE:FREQ=WEEKLY;UNTIL=20260408T035959Z\nEND:VEVENT",
        );
        let got: Vec<String> = shown(&t, "20260301", "20260601").iter().map(|s| s[4..13].to_string()).collect();
        assert_eq!(got, ["0304T1600", "0311T1500", "0318T1500", "0325T1500", "0401T1600"]);
        // A meeting in Berlin stays at nine on both sides of the change.
        let t = cal(
            "BEGIN:VEVENT\nUID:1\nSUMMARY:M\nDTSTART;TZID=Europe/Berlin:20261020T090000\nDURATION:PT1H\nRRULE:FREQ=WEEKLY;COUNT=2\nEND:VEVENT",
        );
        assert_eq!(shown(&t, "20261001", "20261201"), ["20261020T090000-1020T1000 M", "20261027T090000-1027T1000 M"]);
    }
    #[test]
    fn a_night_the_clocks_change_in() {
        let t = cal(
            "BEGIN:VEVENT\nUID:1\nSUMMARY:Shift\nDTSTART;TZID=Europe/Berlin:20260328T220000\nDTEND;TZID=Europe/Berlin:20260329T060000\nEND:VEVENT\nBEGIN:VEVENT\nUID:2\nSUMMARY:Day\nDTSTART;VALUE=DATE:20260329\nEND:VEVENT",
        );
        let mut r = reader();
        let e = r.read(&t);
        let all = times(&e, r.here.time(at("20260328")), r.here.time(at("20260330")));
        assert_eq!((all[0].end - all[0].start, all[1].end - all[1].start), (7 * 3600, 23 * 3600));
    }
    #[test]
    fn left_out_moved_and_called_off() {
        let t = cal(
            "BEGIN:VEVENT\nUID:1\nSUMMARY:Class\nDTSTART;TZID=Europe/Berlin:20261201T180000\nDURATION:PT1H\nRRULE:FREQ=WEEKLY\nEXDATE;TZID=Europe/Berlin:20261208T180000\nEND:VEVENT\nBEGIN:VEVENT\nUID:1\nRECURRENCE-ID:20261215T170000Z\nSUMMARY:Class\\, late\nDTSTART;TZID=Europe/Berlin:20261216T200000\nDURATION:PT1H\nEND:VEVENT\nBEGIN:VEVENT\nUID:1\nRECURRENCE-ID;TZID=Europe/Berlin:20261222T180000\nSTATUS:CANCELLED\nDTSTART;TZID=Europe/Berlin:20261222T180000\nEND:VEVENT\nBEGIN:VEVENT\nUID:2\nSUMMARY:Class\nDTSTART:20261215T170000Z\nEND:VEVENT",
        );
        assert_eq!(
            shown(&t, "20261201", "20270101"),
            [
                "20261201T180000-1201T1900 Class",
                "20261215T180000-1215T1800 Class",
                "20261216T200000-1216T2100 Class, late",
                "20261229T180000-1229T1900 Class"
            ]
        );
    }
    #[test]
    fn more_dates_and_a_whole_day_left_out() {
        let t = cal(
            "BEGIN:VEVENT\nUID:1\nSUMMARY:A\nDTSTART:20261201T100000Z\nRDATE:20261205T100000Z,20261201T100000Z\nRDATE;VALUE=PERIOD:20261206T100000Z/PT1H\nEND:VEVENT\nBEGIN:VEVENT\nUID:2\nSUMMARY:B\nDTSTART;TZID=Europe/Berlin:20261201T200000\nRRULE:FREQ=DAILY;COUNT=3\nEXDATE;VALUE=DATE:20261202\nEND:VEVENT",
        );
        assert_eq!(
            shown(&t, "20261201", "20270101")
                .iter()
                .map(|s| format!("{}{}", &s[6..8], &s[s.len() - 1..]))
                .collect::<Vec<_>>(),
            ["01A", "01B", "03B", "05A", "06A"]
        );
    }
    #[test]
    fn a_zone_of_its_own() {
        let t = cal(
            "BEGIN:VTIMEZONE\nTZID:W. Europe Standard Time\nBEGIN:STANDARD\nDTSTART:16010101T030000\nTZOFFSETFROM:+0200\nTZOFFSETTO:+0100\nRRULE:FREQ=YEARLY;INTERVAL=1;BYDAY=-1SU;BYMONTH=10\nEND:STANDARD\nBEGIN:DAYLIGHT\nDTSTART:16010101T020000\nTZOFFSETFROM:+0100\nTZOFFSETTO:+0200\nRRULE:FREQ=YEARLY;INTERVAL=1;BYDAY=-1SU;BYMONTH=3\nEND:DAYLIGHT\nEND:VTIMEZONE\nBEGIN:VEVENT\nUID:1\nSUMMARY:S\nDTSTART;TZID=W. Europe Standard Time:20260701T090000\nEND:VEVENT\nBEGIN:VEVENT\nUID:2\nSUMMARY:W\nDTSTART;TZID=W. Europe Standard Time:20261201T090000\nEND:VEVENT\nBEGIN:VEVENT\nUID:3\nSUMMARY:P\nDTSTART;TZID=/example.org/20070129_1/Asia/Tokyo:20261201T173000\nEND:VEVENT",
        );
        assert_eq!(
            shown(&t, "20260101", "20270101"),
            ["20260701T090000-0701T0900 S", "20261201T090000-1201T0900 W", "20261201T093000-1201T0930 P"]
        );
        // Events share one zone: files from Outlook have thousands of them.
        let e = reader().read(&t);
        assert!(Rc::ptr_eq(&e[0].start.zone, &e[1].start.zone) && !Rc::ptr_eq(&e[0].start.zone, &e[2].start.zone));
    }
    #[test]
    fn durations() {
        assert_eq!(duration("P1DT2H30M"), Some((1, 9000)));
        assert_eq!(
            (duration("P2W"), duration("-PT15M"), duration("PT0S")),
            (Some((14, 0)), Some((0, -900)), Some((0, 0)))
        );
        assert_eq!((duration("1D"), duration("PXD"), duration("P99999999999999999999D")), (None, None, None));
    }
    #[test]
    fn ours_added_changed_and_taken_away() {
        let mut r = reader();
        let here = r.here.clone();
        let mut b = Book::read("").unwrap();
        b.add(
            "a",
            &New { place: "Luigi's, upstairs".into(), ..new("Dinner", "20261223T193000", "20261223T213000", "") },
            &here,
            0,
        );
        b.add("b", &new("Yoga", "20261201T180000", "20261201T190000", "FREQ=WEEKLY;UNTIL=20270105"), &here, 0);
        assert_eq!(b.text().matches("BEGIN:VTIMEZONE").count(), 1);
        assert!(b.text().contains("UNTIL=20270105T225959Z"));
        assert_eq!(r.read(&b.text())[1].rule_here(&here), "FREQ=WEEKLY;UNTIL=20270105");
        let see = |b: &Book| shown(&b.text(), "20261220", "20270201");
        assert_eq!(
            see(&b),
            [
                "20261222T180000-1222T1900 Yoga",
                "20261223T193000-1223T2130 Dinner",
                "20261229T180000-1229T1900 Yoga",
                "20270105T180000-0105T1900 Yoga"
            ]
        );
        // Move one of them twice, then all of them an hour later: the moved one stays.
        b.change(
            "b",
            "20261229T170000Z",
            false,
            &new("Yoga at home", "20261230T080000", "20261230T090000", ""),
            &mut r,
            1,
        )
        .unwrap();
        b.change(
            "b",
            "20261229T170000Z",
            false,
            &new("Yoga outside", "20261230T083000", "20261230T090000", ""),
            &mut r,
            1,
        )
        .unwrap();
        assert_eq!(see(&b)[2], "20261230T083000-1230T0900 Yoga outside");
        b.change(
            "b",
            "20261222T170000Z",
            true,
            &new("Yoga", "20261222T190000", "20261222T200000", "FREQ=WEEKLY;UNTIL=20270105"),
            &mut r,
            1,
        )
        .unwrap();
        assert_eq!(
            see(&b),
            [
                "20261222T190000-1222T2000 Yoga",
                "20261223T193000-1223T2130 Dinner",
                "20261230T083000-1230T0900 Yoga outside",
                "20270105T190000-0105T2000 Yoga"
            ]
        );
        // Remove one, then the moved one, then the rest.
        b.remove("b", "20261222T180000Z", false, &mut r).unwrap();
        b.remove("b", "20261229T180000Z", false, &mut r).unwrap();
        assert_eq!(see(&b), ["20261223T193000-1223T2130 Dinner", "20270105T190000-0105T2000 Yoga"]);
        assert!(shown(&b.text(), "20261201", "20261220").len() == 3);
        b.remove("b", "20270105T180000Z", true, &mut r).unwrap();
        b.change("a", "20261223T183000Z", true, &new("Dinner", "20261224", "20261225", ""), &mut r, 1).unwrap();
        assert_eq!(see(&b), ["20261224T000000-1225T0000 Dinner"]);
        assert!(b.remove("b", "20270105T180000Z", true, &mut r).is_err());
        b.remove("a", "20261224", true, &mut r).unwrap();
        assert!(!b.text().contains("VEVENT"));
    }
    #[test]
    fn what_was_removed_comes_back_whole() {
        let own = cal(
            "BEGIN:VEVENT\r\nUID:s\r\nDTSTART:20261201T180000Z\r\nRRULE:FREQ=WEEKLY\r\nDESCRIPTION:Bring the notes\r\nEND:VEVENT\r\n\
             BEGIN:VEVENT\r\nUID:s\r\nRECURRENCE-ID:20261208T180000Z\r\nDTSTART:20261209T180000Z\r\nEND:VEVENT\r\n",
        );
        for (shown, all) in [("20261208T180000Z", false), ("20261215T180000Z", false), ("20261215T180000Z", true)] {
            let (mut b, mut r) = (Book::read(&own).unwrap(), reader());
            let (before, was) = (b.text(), b.told("s"));
            b.remove("s", shown, all, &mut r).unwrap();
            assert_ne!(b.text(), before);
            b.restore(&was).unwrap();
            assert_eq!(b.text(), before);
        }
        let mut b = Book::read(&own).unwrap();
        for bad in ["", "UID:s", "BEGIN:VEVENT\nUID:s", "BEGIN:VEVENT\nUID:s\nEND:VEVENT\nEND:VCALENDAR"] {
            assert!(b.restore(bad).is_err(), "{bad}");
        }
    }
    #[test]
    fn what_is_not_ours_stays() {
        let t = cal(
            "X-WR-CALNAME:Mine\nBEGIN:VTODO\nUID:t\nSUMMARY:Milk\nEND:VTODO\nBEGIN:VEVENT\nUID:a\nX-KEEP;P=1:yes\nCATEGORIES:one\nSEQUENCE:4\nDTSTART:20261223T193000Z\nDURATION:PT1H\nSUMMARY:Old\nBEGIN:VALARM\nTRIGGER:-PT5M\nSUMMARY:alarm\nEND:VALARM\nEND:VEVENT",
        );
        let mut r = reader();
        let mut b = Book::read(&t).unwrap();
        b.change("a", "20261223T193000Z", true, &new("New", "20261223T203000", "20261223T213000", ""), &mut r, 1)
            .unwrap();
        let out = b.text();
        for l in [
            "X-WR-CALNAME:Mine",
            "SUMMARY:Milk",
            "X-KEEP;P=1:yes",
            "CATEGORIES:one",
            "SEQUENCE:5",
            "TRIGGER:-PT5M",
            "SUMMARY:alarm",
            "SUMMARY:New",
        ] {
            assert!(out.contains(l), "{l} in {out}");
        }
        assert!(!out.contains("DURATION") && !out.contains("SUMMARY:Old"));
        assert!(Book::read("BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\n").is_err() && Book::read("hello").is_err());
    }
    #[test]
    fn a_series_taken_apart_in_daylight_saving() {
        let mut r = reader();
        let here = r.here.clone();
        let mut b = Book::read("").unwrap();
        b.add("s", &new("Run", "20260320T070000", "20260320T080000", "FREQ=WEEKLY"), &here, 0);
        // Summer time began on the 29th: 7:00 is 5:00 UTC by then.
        b.remove("s", "20260403T050000Z", false, &mut r).unwrap();
        let got: Vec<String> = shown(&b.text(), "20260320", "20260412").iter().map(|s| s[4..13].to_string()).collect();
        assert_eq!(got, ["0320T0700", "0327T0700", "0410T0700"]);
    }
    #[test]
    fn a_series_without_its_repeat_stays_on_the_day_shown() {
        let mut r = reader();
        let here = r.here.clone();
        let mut b = Book::read("").unwrap();
        b.add("s", &new("Yoga", "20260320T180000", "20260320T190000", "FREQ=WEEKLY"), &here, 0);
        let one = new("Yoga", "20260403T180000", "20260403T190000", "");
        b.change("s", "20260403T160000Z", true, &one, &mut r, 1).unwrap();
        assert_eq!(shown(&b.text(), "20260301", "20260501"), ["20260403T180000-0403T1900 Yoga"]);
    }
    #[test]
    fn a_series_changed_from_a_moved_one_stays_in_its_place() {
        let mut r = reader();
        let here = r.here.clone();
        let see = |b: &Book| shown(&b.text(), "20260320", "20260404");
        // Moved over the beginning of summer time, on the 29th.
        let mut b = Book::read("").unwrap();
        b.add("s", &new("Run", "20260320T070000", "20260320T080000", "FREQ=WEEKLY"), &here, 0);
        let mut change =
            |b: &mut Book, key: &str, all: bool, new: New| b.change("s", key, all, &new, &mut r, 1).unwrap();
        let key = "20260327T060000Z";
        change(&mut b, key, false, new("Run", "20260330T083000", "20260330T093000", ""));
        change(&mut b, key, true, new("Jog", "20260330T083000", "20260330T093000", "FREQ=WEEKLY"));
        assert_eq!(
            see(&b),
            ["20260320T070000-0320T0800 Jog", "20260330T083000-0330T0930 Run", "20260403T070000-0403T0800 Jog"]
        );
        // An hour later than it is shown: so are the others.
        change(&mut b, key, true, new("Jog", "20260330T093000", "20260330T103000", "FREQ=WEEKLY"));
        assert_eq!(see(&b)[2], "20260403T080000-0403T0900 Jog");
        // Whole days.
        let mut b = Book::read("").unwrap();
        b.add("s", &new("Bins", "20260320", "20260321", "FREQ=WEEKLY"), &here, 0);
        change(&mut b, "20260327", false, new("Bins", "20260328", "20260329", ""));
        change(&mut b, "20260327", true, new("Paper", "20260328", "20260329", "FREQ=WEEKLY"));
        assert_eq!(
            see(&b),
            ["20260320T000000-0321T0000 Paper", "20260328T000000-0329T0000 Bins", "20260403T000000-0404T0000 Paper"]
        );
    }
    #[test]
    fn damaged_lines_do_no_harm() {
        let t = cal(
            "BEGIN:VEVENT\nUID:1\nDTSTART:nonsense\nEND:VEVENT\nBEGIN:VEVENT\nno colon here\nUID:2\nSUMMARY:ok\nDTSTART:20261224T100000Z\nDTEND:20261223T100000Z\nRRULE:FREQ=OFTEN\nEND:VEVENT\nBEGIN:VEVENT\nUID:3\nDTSTART:20261340T999999Z",
        );
        assert_eq!(shown(&t, "20261201", "20270101"), ["20261224T110000-1224T1100 ok"]);
    }
}
