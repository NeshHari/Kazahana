//! Dates and time zones: from the system's zone files, and from the zones that a
//! calendar file defines itself (VTIMEZONE).
use super::repeat::Repeat;
use std::path::PathBuf;
use std::{env, fs};

pub const DAY: i64 = 86400;

/// Days since 1970-01-01.
pub fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
}
pub fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, doy - (153 * mp + 2) / 5 + 1)
}
/// 0 is Monday.
pub fn weekday(days: i64) -> i64 {
    (days + 3).rem_euclid(7)
}
pub fn month_length(y: i64, m: i64) -> i64 {
    let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    days(ny, nm, 1) - days(y, m, 1)
}

/// The day of the year on which the clocks change, as in "the last Sunday of March".
#[derive(Clone, Debug, PartialEq)]
enum On {
    Nth(i64, i64, i64), // month, week (5 is the last), day (0 is Sunday)
    Julian(i64),        // 1 to 365, never the 29th of February
    Day(i64),           // 0 to 365
}
impl On {
    fn into_known(self) -> Option<On> {
        matches!(self, On::Nth(1..=12, 1..=5, 0..=6)).then_some(self)
    }
}
#[derive(Clone, Debug, PartialEq)]
struct Change {
    on: On,
    at: i64,
}
impl Change {
    /// The moment of the change in year `y`, in local time.
    fn local(&self, y: i64) -> i64 {
        let day = match self.on {
            On::Nth(m, week, wd) => {
                let first = days(y, m, 1);
                let day = first + (wd - (weekday(first) + 1) % 7).rem_euclid(7) + (week - 1) * 7;
                if day >= first + month_length(y, m) { day - 7 } else { day }
            }
            On::Julian(n) => days(y, 1, 1) + n - 1 + i64::from(n >= 60 && month_length(y, 2) == 29),
            On::Day(n) => days(y, 1, 1) + n,
        };
        day * DAY + self.at
    }
}
#[derive(Clone, Debug, PartialEq)]
struct Yearly {
    std: i64,
    dst: Option<(i64, Change, Change)>,
}
impl Yearly {
    /// The last line of a zone file, "CET-1CEST,M3.5.0,M10.5.0/3".
    fn parse(s: &str) -> Option<Yearly> {
        let mut p = Posix(s.as_bytes(), 0);
        p.name()?;
        let std = -p.time(24)?;
        if p.end() {
            return Some(Yearly { std, dst: None });
        }
        p.name()?;
        let dst = if p.peek() == Some(b',') { std + 3600 } else { -p.time(24)? };
        let from = p.change()?;
        let to = p.change()?;
        p.end().then_some(Yearly { std, dst: Some((dst, from, to)) })
    }
    fn changes(&self, y: i64) -> Vec<(i64, i64)> {
        let Some((dst, from, to)) = &self.dst else { return vec![] };
        let mut all = vec![(from.local(y) - self.std, *dst), (to.local(y) - dst, self.std)];
        all.sort();
        all
    }
}
struct Posix<'a>(&'a [u8], usize);
impl Posix<'_> {
    fn peek(&self) -> Option<u8> {
        self.0.get(self.1).copied()
    }
    fn end(&self) -> bool {
        self.1 >= self.0.len()
    }
    fn eat(&mut self, c: u8) -> bool {
        let is = self.peek() == Some(c);
        self.1 += usize::from(is);
        is
    }
    fn name(&mut self) -> Option<()> {
        let from = self.1;
        if self.eat(b'<') {
            while self.peek()? != b'>' {
                self.1 += 1;
            }
            self.1 += 1;
        } else {
            while self.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
                self.1 += 1;
            }
        }
        (self.1 > from).then_some(())
    }
    fn number(&mut self) -> Option<i64> {
        let from = self.1;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.1 += 1;
        }
        std::str::from_utf8(&self.0[from..self.1]).ok()?.parse().ok()
    }
    fn time(&mut self, max_hour: i64) -> Option<i64> {
        let sign = if self.eat(b'-') {
            -1
        } else {
            self.eat(b'+');
            1
        };
        let mut all = self.number().filter(|n| *n <= max_hour)? * 3600;
        if self.eat(b':') {
            all += self.number().filter(|n| *n < 60)? * 60;
            if self.eat(b':') {
                all += self.number().filter(|n| *n < 60)?;
            }
        }
        Some(sign * all)
    }
    fn change(&mut self) -> Option<Change> {
        if !self.eat(b',') {
            return None;
        }
        let on = if self.eat(b'M') {
            let m = self.number()?;
            self.eat(b'.');
            let w = self.number()?;
            self.eat(b'.');
            let d = self.number()?;
            // TZ may hold anything.
            On::Nth(m, w, d).into_known()?
        } else if self.eat(b'J') {
            On::Julian(self.number().filter(|n| (1..=365).contains(n))?)
        } else {
            On::Day(self.number().filter(|n| *n <= 365)?)
        };
        let at = if self.eat(b'/') { self.time(167)? } else { 7200 };
        Some(Change { on, at })
    }
}

/// A time zone: its offset from UTC in seconds, at any time.
#[derive(Clone, Debug)]
pub struct Zone {
    pub name: String,
    first: i64,
    changes: Vec<(i64, i64)>,
    after: Option<Yearly>,
}

impl Zone {
    pub fn utc() -> Zone {
        Zone { name: "UTC".into(), first: 0, changes: vec![], after: None }
    }
    pub fn folder() -> PathBuf {
        env::var_os("TZDIR").map(PathBuf::from).unwrap_or_else(|| "/usr/share/zoneinfo".into())
    }
    /// The system's zone of that name.
    pub fn named(name: &str) -> Option<Zone> {
        if name.is_empty() || name.starts_with('/') || name.split('/').any(|p| p == "..") {
            return None;
        }
        Zone::read(name, &fs::read(Zone::folder().join(name)).ok()?)
    }
    /// The zone of this machine.
    pub fn here() -> Zone {
        let name = match env::var("TZ").ok().filter(|v| !v.is_empty()) {
            Some(tz) => {
                let tz = tz.trim_start_matches(':');
                match tz.split_once("zoneinfo/") {
                    Some((_, name)) => name.to_string(),
                    None => tz.to_string(),
                }
            }
            None => fs::canonicalize("/etc/localtime")
                .ok()
                .and_then(|p| Some(p.to_str()?.split_once("zoneinfo/")?.1.to_string()))
                .unwrap_or_default(),
        };
        if let Some(z) = Zone::named(&name) {
            return z;
        }
        // TZ holds a rule, or /etc/localtime is a copy and not a link: the offsets are right,
        // but there is no name to write into a file.
        if let Some(rule) = Yearly::parse(&name) {
            return Zone { name: String::new(), first: rule.std, changes: vec![], after: Some(rule) };
        }
        fs::read("/etc/localtime").ok().and_then(|b| Zone::read("", &b)).unwrap_or_else(Zone::utc)
    }
    fn read(name: &str, b: &[u8]) -> Option<Zone> {
        let int = |at: usize, n: usize| -> Option<i64> {
            let raw = b.get(at..at + n)?;
            let start = if raw[0] & 0x80 != 0 { -1i64 } else { 0 };
            Some(raw.iter().fold(start, |v, x| v << 8 | i64::from(*x)))
        };
        let head = |at: usize| -> Option<[usize; 6]> {
            (b.get(at..at + 4)? == b"TZif").then_some(())?;
            let mut n = [0; 6];
            for (i, n) in n.iter_mut().enumerate() {
                *n = int(at + 20 + 4 * i, 4)? as usize;
            }
            Some(n)
        };
        let size = |[isut, isstd, leap, time, kind, chars]: [usize; 6], w: usize| {
            time * (w + 1) + kind * 6 + chars + leap * (w + 4) + isstd + isut
        };
        let (at, w, n) = if *b.get(4)? >= b'2' {
            let one = 44 + size(head(0)?, 4);
            (one + 44, 8, head(one)?)
        } else {
            (44, 4, head(0)?)
        };
        let (times, kinds) = (n[3], n[4]);
        let kind = |i: usize| int(at + times * (w + 1) + i * 6, 4);
        let is_dst = |i: usize| b.get(at + times * (w + 1) + i * 6 + 4).copied() == Some(1);
        let mut changes = Vec::with_capacity(times);
        for i in 0..times {
            changes.push((int(at + i * w, w)?, kind(*b.get(at + times * w + i)? as usize)?));
        }
        let after = (w == 8)
            .then(|| std::str::from_utf8(b.get(at + size(n, 8)..)?).ok()?.trim().lines().next().and_then(Yearly::parse))
            .flatten();
        let first = kind((0..kinds).find(|i| !is_dst(*i)).unwrap_or(0))?;
        Some(Zone { name: name.into(), first, changes, after })
    }
    /// A zone from a calendar file. Each part has its start in local time, the offsets before
    /// and after it, and perhaps a rule by which it repeats.
    pub fn described(name: &str, parts: &[(i64, i64, i64, Option<Repeat>)]) -> Zone {
        let last = days(2100, 1, 1);
        let mut changes = vec![];
        let mut first = (i64::MAX, 0);
        for (start, from, to, rule) in parts {
            first = first.min((*start, *from));
            let (day, time) = (start.div_euclid(DAY), start.rem_euclid(DAY));
            match rule {
                Some(r) => changes.extend(
                    r.days(day, day, last, |d| d * DAY + time - from).into_iter().map(|d| (d * DAY + time - from, *to)),
                ),
                None => changes.push((start - from, *to)),
            }
        }
        changes.sort();
        Zone { name: name.into(), first: first.1, changes, after: None }
    }
    pub fn offset(&self, utc: i64) -> i64 {
        let i = self.changes.partition_point(|c| c.0 <= utc);
        let known = if i == 0 { self.first } else { self.changes[i - 1].1 };
        if i < self.changes.len() {
            return known;
        }
        match &self.after {
            None => known,
            Some(rule) if rule.dst.is_none() => rule.std,
            Some(rule) => {
                let y = civil(utc.div_euclid(DAY)).0;
                (y - 1..=y + 1)
                    .flat_map(|y| rule.changes(y))
                    .take_while(|c| c.0 <= utc)
                    .last()
                    .map_or(rule.std, |c| c.1)
            }
        }
    }
    pub fn local(&self, utc: i64) -> i64 {
        utc + self.offset(utc)
    }
    /// Local time to UTC. In an hour that comes twice, the first one counts. In an hour that is
    /// skipped, 2:30 becomes 3:30.
    pub fn time(&self, local: i64) -> i64 {
        let (before, after) = (self.offset(local - DAY), self.offset(local + DAY));
        for o in [before, after] {
            if self.offset(local - o) == o {
                return local - o;
            }
        }
        local - before
    }
    /// When the offset changes next, and to what.
    pub fn next(&self, utc: i64) -> Option<(i64, i64)> {
        let now = self.offset(utc);
        let y = civil(utc.div_euclid(DAY)).0;
        let last = self.changes.last().map_or(i64::MIN, |c| c.0);
        let later = self.after.iter().flat_map(|r| (y - 1..=y + 1).flat_map(|y| r.changes(y))).filter(|c| c.0 > last);
        self.changes.iter().copied().chain(later).find(|c| c.0 > utc && c.1 != now)
    }
    /// The zone as a VTIMEZONE, which other programs need to read our times.
    pub fn write(&self) -> Vec<String> {
        let off = |s: i64| format!("{}{:02}{:02}", if s < 0 { '-' } else { '+' }, s.abs() / 3600, s.abs() / 60 % 60);
        let mut out = vec!["BEGIN:VTIMEZONE".to_string(), format!("TZID:{}", self.name)];
        let mut part = |kind: &str, from: i64, to: i64, start: i64, rule: Option<String>| {
            out.extend([
                format!("BEGIN:{kind}"),
                format!("DTSTART:{}", super::ical::stamp(start)),
                format!("TZOFFSETFROM:{}", off(from)),
                format!("TZOFFSETTO:{}", off(to)),
            ]);
            out.extend(rule.map(|r| format!("RRULE:{r}")));
            out.push(format!("END:{kind}"));
        };
        let yearly = self.after.as_ref().and_then(|r| Some((r.std, r.dst.as_ref()?)));
        match yearly {
            Some((std, (dst, from, to))) => {
                let rule = |c: &Change| match c.on {
                    On::Nth(m, w, d) => Some(format!(
                        "FREQ=YEARLY;BYMONTH={m};BYDAY={}{}",
                        if w == 5 { -1 } else { w },
                        ["SU", "MO", "TU", "WE", "TH", "FR", "SA"][d as usize]
                    )),
                    _ => None,
                };
                part("DAYLIGHT", std, *dst, from.local(2007), rule(from));
                part("STANDARD", *dst, std, to.local(2007), rule(to));
            }
            None => {
                let o = self.offset(i64::MAX / 4);
                part("STANDARD", o, o, 0, None);
            }
        }
        out.push("END:VTIMEZONE".into());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(y: i64, m: i64, d: i64, h: i64, min: i64) -> i64 {
        days(y, m, d) * DAY + h * 3600 + min * 60
    }
    #[test]
    fn bad_clock_changes() {
        for s in ["UTC9223372036854775807", "UTC1:60", "A0B,J0,J300", "A0B,366,2", "A0B,J1,J2junk"] {
            assert!(Yearly::parse(s).is_none(), "{s}");
        }
        crate::util::broken(&["CET-1CEST,M3.5.0,M10.5.0/3", "A0B,J1,J365", "UTC0"], |s| {
            if let Some(r) = Yearly::parse(s) {
                let _ = r.changes(2028);
            }
        });
    }
    #[test]
    fn days_there_and_back() {
        for d in (-800_000..800_000).step_by(37) {
            let (y, m, day) = civil(d);
            assert_eq!(days(y, m, day), d);
        }
        assert_eq!(days(1970, 1, 1), 0);
        assert_eq!(weekday(days(2026, 12, 22)), 1);
        assert_eq!((month_length(2024, 2), month_length(2100, 2), month_length(2026, 12)), (29, 28, 31));
    }
    #[test]
    fn berlin_in_summer_and_winter_far_ahead() {
        let z = Zone::named("Europe/Berlin").unwrap();
        for y in [1995, 2026, 2036, 2037, 2038, 2061] {
            assert_eq!(z.offset(at(y, 1, 15, 12, 0)), 3600, "{y}");
            assert_eq!(z.offset(at(y, 7, 15, 12, 0)), 7200, "{y}");
        }
        assert_eq!(z.next(at(2026, 12, 22, 0, 0)), Some((at(2027, 3, 28, 1, 0), 7200)));
        assert_eq!(z.next(at(2050, 7, 1, 0, 0)), Some((at(2050, 10, 30, 1, 0), 3600)));
    }
    #[test]
    fn the_hour_left_out_and_the_one_that_comes_twice() {
        let z = Zone::named("Europe/Berlin").unwrap();
        // 2:30 on 2026-03-29 does not exist: it becomes 3:30.
        assert_eq!(z.local(z.time(at(2026, 3, 29, 2, 30))), at(2026, 3, 29, 3, 30));
        // 2:30 on 2026-10-25 comes twice: the first is still summer time.
        assert_eq!(z.time(at(2026, 10, 25, 2, 30)), at(2026, 10, 25, 0, 30));
        assert_eq!(z.time(at(2026, 10, 25, 3, 30)), at(2026, 10, 25, 2, 30));
        let ny = Zone::named("America/New_York").unwrap();
        assert_eq!(ny.time(at(2026, 11, 1, 1, 30)), at(2026, 11, 1, 5, 30));
    }
    #[test]
    fn south_half_hours_and_none() {
        let z = Zone::named("Australia/Lord_Howe").unwrap();
        assert_eq!((z.offset(at(2040, 1, 1, 0, 0)), z.offset(at(2040, 7, 1, 0, 0))), (39600, 37800));
        let z = Zone::named("Asia/Kathmandu").unwrap();
        assert_eq!(z.offset(at(2040, 1, 1, 0, 0)), 20700);
        assert_eq!(z.next(at(2026, 1, 1, 0, 0)), None);
        assert!(
            Zone::named("../../etc/passwd").is_none()
                && Zone::named("/etc/localtime").is_none()
                && Zone::named("Moon/Base").is_none()
        );
    }
    #[test]
    fn rules_as_they_are_written() {
        let r = Yearly::parse("<-02>2<-01>,M3.5.0/-1,M10.5.0/0").unwrap();
        assert_eq!((r.std, r.dst.as_ref().unwrap().0), (-7200, -3600));
        assert_eq!(r.changes(2026)[0].0, at(2026, 3, 29, 1, 0));
        assert_eq!(Yearly::parse("<+0330>-3:30").unwrap().std, 12600);
        for odd in ["nonsense!", "CET-1CEST,M3.5.9,M10.5.0", "CET-1CEST,M13.5.0,M10.5.0", "CET-1CEST,M3.5.0", ""] {
            assert!(Yearly::parse(odd).is_none(), "{odd}");
        }
    }
    #[test]
    fn what_is_written_is_read_the_same() {
        for name in ["Europe/Berlin", "America/New_York", "Australia/Sydney", "Asia/Tokyo"] {
            let z = Zone::named(name).unwrap();
            let text = z.write().join("\r\n");
            let back =
                super::super::ical::zones(&format!("BEGIN:VCALENDAR\r\n{text}\r\nEND:VCALENDAR")).remove(name).unwrap();
            for d in days(2026, 1, 1)..days(2028, 1, 1) {
                assert_eq!(back.offset(d * DAY + 43200), z.offset(d * DAY + 43200), "{name} {:?}", civil(d));
            }
        }
    }
}
