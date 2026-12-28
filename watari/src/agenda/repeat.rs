//! Repeating events: RRULE of iCalendar (RFC 5545), counted in days. The time of day
//! stays the same. Known are DAILY to YEARLY with INTERVAL, COUNT, UNTIL and WKST, and
//! BYMONTH, BYDAY, BYMONTHDAY, BYYEARDAY and BYSETPOS.
use super::ical;
use super::zone::{civil, days, month_length, weekday};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Every {
    Day,
    Week,
    Month,
    Year,
}
/// The end of a series: in the event's own local time, or in UTC.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Until {
    Local(i64),
    Utc(i64),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Repeat {
    every: Every,
    interval: i64,
    count: Option<usize>,
    pub until: Option<Until>,
    months: Vec<i64>,
    /// Which one (0 all, 2 the second, -1 the last) and the weekday (0 is Monday).
    weekdays: Vec<(i64, i64)>,
    month_days: Vec<i64>,
    year_days: Vec<i64>,
    which: Vec<i64>,
    week_start: i64,
}
const NAMES: [&str; 7] = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];

impl Repeat {
    pub fn parse(text: &str) -> Option<Repeat> {
        let mut r = Repeat {
            every: Every::Day,
            interval: 1,
            count: None,
            until: None,
            months: vec![],
            weekdays: vec![],
            month_days: vec![],
            year_days: vec![],
            which: vec![],
            week_start: 0,
        };
        let mut known = false;
        let list = |v: &str| v.split(',').map(|n| n.trim().parse::<i64>().ok()).collect::<Option<Vec<_>>>();
        for part in text.trim().split(';').filter(|p| !p.is_empty()) {
            let (name, v) = part.split_once('=')?;
            match name.trim().to_ascii_uppercase().as_str() {
                "FREQ" => {
                    known = true;
                    r.every = match v.trim().to_ascii_uppercase().as_str() {
                        "DAILY" => Every::Day,
                        "WEEKLY" => Every::Week,
                        "MONTHLY" => Every::Month,
                        "YEARLY" => Every::Year,
                        _ => return None,
                    }
                }
                "INTERVAL" => r.interval = v.trim().parse().ok().filter(|n| (1..=10_000).contains(n))?,
                "COUNT" => r.count = Some(v.trim().parse().ok()?),
                "UNTIL" => {
                    let (local, date, utc) = ical::moment(v.trim())?;
                    r.until = Some(if utc {
                        Until::Utc(local)
                    } else {
                        Until::Local(if date { local + 86399 } else { local })
                    });
                }
                "BYMONTH" => r.months = list(v)?,
                "BYMONTHDAY" => r.month_days = list(v)?,
                "BYYEARDAY" => r.year_days = list(v)?,
                "BYSETPOS" => r.which = list(v)?,
                "BYDAY" => {
                    for d in v.split(',') {
                        let d = d.trim().to_ascii_uppercase();
                        let (n, name) = d.split_at_checked(d.len().checked_sub(2)?)?;
                        let n = if n.is_empty() {
                            0
                        } else {
                            n.parse::<i64>().ok().filter(|i| *i != 0 && (-53..=53).contains(i))?
                        };
                        r.weekdays.push((n, NAMES.iter().position(|x| *x == name)? as i64));
                    }
                }
                "WKST" => r.week_start = NAMES.iter().position(|x| x.eq_ignore_ascii_case(v.trim()))? as i64,
                _ => {}
            }
        }
        // Keep the arithmetic inside one calendar period, even with repeated fields.
        for (values, low, high) in [
            (&mut r.months, 1, 12),
            (&mut r.month_days, -31, 31),
            (&mut r.year_days, -366, 366),
            (&mut r.which, -366, 366),
        ] {
            if values.iter().any(|v| *v == 0 || !(low..=high).contains(v)) {
                return None;
            }
            values.sort_unstable();
            values.dedup();
        }
        r.weekdays.sort_unstable();
        r.weekdays.dedup();
        known.then_some(r)
    }
    /// The days that BYDAY picks out of the `n` days from `from`.
    fn nth(&self, from: i64, n: i64) -> Vec<i64> {
        let mut out = vec![];
        for (nth, wd) in &self.weekdays {
            let first = from + (wd - weekday(from)).rem_euclid(7);
            let all = (from + n - first + 6).div_euclid(7);
            match nth {
                0 => out.extend((0..all).map(|i| first + 7 * i)),
                i if *i > 0 && *i <= all => out.push(first + 7 * (i - 1)),
                i if *i < 0 && -i <= all => out.push(first + 7 * (all + i)),
                _ => {}
            }
        }
        out
    }
    fn in_month(&self, y: i64, m: i64, day: i64) -> Vec<i64> {
        let (first, n) = (days(y, m, 1), month_length(y, m));
        let by_day = |d: &i64| {
            let d = if *d < 0 { n + d + 1 } else { *d };
            (1..=n).contains(&d).then_some(first + d - 1)
        };
        match (self.month_days.is_empty(), self.weekdays.is_empty()) {
            (true, true) => by_day(&day).into_iter().collect(),
            (false, true) => self.month_days.iter().filter_map(by_day).collect(),
            (true, false) => self.nth(first, n),
            (false, false) => {
                let named: Vec<i64> = self.month_days.iter().filter_map(by_day).collect();
                self.nth(first, n).into_iter().filter(|d| named.contains(d)).collect()
            }
        }
    }
    /// The days of the i-th period (day, week, month or year) after the start, and the first
    /// day of that period.
    fn turn(&self, start: i64, i: i64) -> (i64, Vec<i64>) {
        let (y, m, d) = civil(start);
        let by = i * self.interval;
        let month_fits = |day: i64| self.months.is_empty() || self.months.contains(&civil(day).1);
        let (from, mut out) = match self.every {
            Every::Day => {
                let day = start + by;
                let (yy, mm, dd) = civil(day);
                let fits = (self.weekdays.is_empty() || self.weekdays.iter().any(|w| w.1 == weekday(day)))
                    && (self.month_days.is_empty()
                        || self.month_days.iter().any(|n| *n == dd || *n == dd - month_length(yy, mm) - 1));
                (day, if fits { vec![day] } else { vec![] })
            }
            Every::Week => {
                let monday = start - (weekday(start) - self.week_start).rem_euclid(7) + 7 * by;
                let all = if self.weekdays.is_empty() {
                    vec![start + 7 * by]
                } else {
                    self.weekdays.iter().map(|w| monday + (w.1 - self.week_start).rem_euclid(7)).collect()
                };
                (monday, all)
            }
            Every::Month => {
                let at = y * 12 + m - 1 + by;
                let (yy, mm) = (at.div_euclid(12), at.rem_euclid(12) + 1);
                (days(yy, mm, 1), self.in_month(yy, mm, d))
            }
            Every::Year => {
                let yy = y + by;
                let (first, n) = (days(yy, 1, 1), days(yy + 1, 1, 1) - days(yy, 1, 1));
                let all = if !self.year_days.is_empty() {
                    self.year_days
                        .iter()
                        .map(|d| if *d < 0 { n + d } else { d - 1 })
                        .filter(|d| (0..n).contains(d))
                        .map(|d| first + d)
                        .collect()
                } else if !self.months.is_empty() {
                    self.months
                        .iter()
                        .filter(|m| (1..=12).contains(*m))
                        .flat_map(|m| self.in_month(yy, *m, d))
                        .collect()
                } else if !self.month_days.is_empty() {
                    (1..=12).flat_map(|m| self.in_month(yy, m, d)).collect()
                } else if !self.weekdays.is_empty() {
                    self.nth(first, n)
                } else {
                    self.in_month(yy, m, d)
                };
                (first, all)
            }
        };
        out.retain(|d| month_fits(*d));
        out.sort();
        out.dedup();
        if !self.which.is_empty() {
            let n = out.len() as i64;
            let mut some: Vec<i64> = self
                .which
                .iter()
                .filter_map(|w| out.get(usize::try_from(if *w < 0 { n + w } else { w - 1 }).ok()?).copied())
                .collect();
            some.sort();
            some.dedup();
            out = some;
        }
        (from, out)
    }
    /// The days it falls on between `from` and `to`, `to` not included. `time` gives the UTC
    /// time of a day's event, for a rule that ends at a UTC time. The first day always
    /// counts, whether it fits the rule or not.
    pub fn days(&self, start: i64, from: i64, to: i64, time: impl Fn(i64) -> i64) -> Vec<i64> {
        self.days_at(start, 0, from, to, time)
    }
    /// The same, for an event that begins `second` seconds into the day.
    pub fn days_at(&self, start: i64, second: i64, from: i64, to: i64, time: impl Fn(i64) -> i64) -> Vec<i64> {
        let over = |d: i64| match self.until {
            None => false,
            Some(Until::Local(u)) => d * 86400 + second > u,
            Some(Until::Utc(u)) => time(d) > u,
        };
        let mut out = vec![];
        let mut n = 1;
        if start >= from && start < to {
            out.push(start);
        }
        // Without a COUNT, skip straight to the period before `from`.
        let length = self.interval
            * match self.every {
                Every::Day => 1,
                Every::Week => 7,
                Every::Month => 31,
                Every::Year => 366,
            };
        let mut i = if self.count.is_none() && from > start { ((from - start) / length - 1).max(0) } else { 0 };
        loop {
            let (first, all) = self.turn(start, i);
            if first >= to {
                return out;
            }
            for d in all.into_iter().filter(|d| *d > start) {
                if self.count.is_some_and(|c| n >= c) || over(d) || d >= to {
                    return out;
                }
                n += 1;
                if d >= from {
                    out.push(d);
                }
            }
            i += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn on(rule: &str, start: (i64, i64, i64), to: (i64, i64, i64)) -> Vec<String> {
        let s = days(start.0, start.1, start.2);
        let all = Repeat::parse(rule).unwrap().days(s, s, days(to.0, to.1, to.2), |d| d * 86400);
        all.into_iter()
            .map(|d| {
                let (y, m, d) = civil(d);
                format!("{y}-{m}-{d}")
            })
            .collect()
    }
    #[test]
    fn only_positions_in_the_calendar() {
        for field in [
            "BYDAY=-9223372036854775808MO",
            "BYMONTHDAY=9223372036854775807",
            "BYMONTH=13",
            "BYSETPOS=0",
            "BYYEARDAY=-367",
        ] {
            assert!(Repeat::parse(&format!("FREQ=YEARLY;{field}")).is_none(), "{field}");
        }
        crate::util::broken(&["FREQ=MONTHLY;BYDAY=2TU", "FREQ=YEARLY;BYMONTHDAY=-1", "FREQ=DAILY;COUNT=8"], |s| {
            if let Some(r) = Repeat::parse(s) {
                let got = r.days(20000, 20000, 20090, |d| d * 86400);
                assert!(got.windows(2).all(|p| p[0] < p[1]) && got.iter().all(|d| (20000..20090).contains(d)), "{s:?}");
            }
        });
    }
    #[test]
    fn days_and_weeks() {
        assert_eq!(on("FREQ=DAILY;COUNT=3", (2026, 12, 30), (2027, 2, 1)), ["2026-12-30", "2026-12-31", "2027-1-1"]);
        assert_eq!(
            on("FREQ=DAILY;INTERVAL=10;UNTIL=20270119", (2026, 12, 30), (2028, 1, 1)),
            ["2026-12-30", "2027-1-9", "2027-1-19"]
        );
        assert_eq!(
            on("FREQ=WEEKLY;BYDAY=TU,TH;UNTIL=20261231T000000Z", (2026, 12, 22), (2028, 1, 1)),
            ["2026-12-22", "2026-12-24", "2026-12-29", "2026-12-31"]
        );
        assert_eq!(
            on("FREQ=WEEKLY;INTERVAL=2", (2026, 12, 22), (2027, 1, 20)),
            ["2026-12-22", "2027-1-5", "2027-1-19"]
        );
        assert_eq!(
            on("FREQ=DAILY;BYDAY=SA,SU", (2026, 12, 26), (2027, 1, 4)),
            ["2026-12-26", "2026-12-27", "2027-1-2", "2027-1-3"]
        );
        // An example from the RFC: the first day of the week decides which week is the second.
        assert_eq!(
            on("FREQ=WEEKLY;INTERVAL=2;COUNT=4;BYDAY=TU,SU;WKST=MO", (1997, 8, 5), (1998, 1, 1)),
            ["1997-8-5", "1997-8-10", "1997-8-19", "1997-8-24"]
        );
        assert_eq!(
            on("FREQ=WEEKLY;INTERVAL=2;COUNT=4;BYDAY=TU,SU;WKST=SU", (1997, 8, 5), (1998, 1, 1)),
            ["1997-8-5", "1997-8-17", "1997-8-19", "1997-8-31"]
        );
    }
    #[test]
    fn months() {
        assert_eq!(
            on("FREQ=MONTHLY;BYMONTHDAY=31;COUNT=4", (2026, 1, 31), (2030, 1, 1)),
            ["2026-1-31", "2026-3-31", "2026-5-31", "2026-7-31"]
        );
        assert_eq!(
            on("FREQ=MONTHLY;BYMONTHDAY=-1;COUNT=3", (2028, 1, 31), (2030, 1, 1)),
            ["2028-1-31", "2028-2-29", "2028-3-31"]
        );
        assert_eq!(
            on("FREQ=MONTHLY;BYDAY=2TU;COUNT=3", (2026, 12, 8), (2030, 1, 1)),
            ["2026-12-8", "2027-1-12", "2027-2-9"]
        );
        assert_eq!(
            on("FREQ=MONTHLY;BYDAY=-1FR;COUNT=3", (2026, 12, 25), (2030, 1, 1)),
            ["2026-12-25", "2027-1-29", "2027-2-26"]
        );
        assert_eq!(on("FREQ=MONTHLY;BYDAY=5MO;COUNT=2", (2026, 11, 30), (2030, 1, 1)), ["2026-11-30", "2027-3-29"]);
        assert_eq!(
            on("FREQ=MONTHLY;BYDAY=FR;BYMONTHDAY=13;COUNT=3", (2026, 2, 13), (2030, 1, 1)),
            ["2026-2-13", "2026-3-13", "2026-11-13"]
        );
        assert_eq!(
            on("FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1;COUNT=3", (2026, 1, 30), (2030, 1, 1)),
            ["2026-1-30", "2026-2-27", "2026-3-31"]
        );
        assert_eq!(on("FREQ=MONTHLY", (2026, 1, 31), (2026, 6, 1)), ["2026-1-31", "2026-3-31", "2026-5-31"]);
    }
    #[test]
    fn years() {
        assert_eq!(on("FREQ=YEARLY", (2024, 2, 29), (2033, 1, 1)), ["2024-2-29", "2028-2-29", "2032-2-29"]);
        assert_eq!(
            on("FREQ=YEARLY;BYMONTH=11;BYDAY=4TH;COUNT=3", (2025, 11, 27), (2033, 1, 1)),
            ["2025-11-27", "2026-11-26", "2027-11-25"]
        );
        assert_eq!(
            on("FREQ=YEARLY;BYDAY=20MO;COUNT=3", (1997, 5, 19), (2033, 1, 1)),
            ["1997-5-19", "1998-5-18", "1999-5-17"]
        );
        assert_eq!(on("FREQ=YEARLY;BYYEARDAY=-1;COUNT=2", (2026, 12, 31), (2033, 1, 1)), ["2026-12-31", "2027-12-31"]);
    }
    #[test]
    fn from_the_middle_is_the_same() {
        for rule in [
            "FREQ=DAILY;INTERVAL=3",
            "FREQ=WEEKLY;INTERVAL=3;BYDAY=MO,FR",
            "FREQ=MONTHLY;INTERVAL=5;BYDAY=-1WE",
            "FREQ=YEARLY;BYMONTH=2,6;BYMONTHDAY=5",
            "FREQ=MONTHLY;BYMONTHDAY=30;COUNT=90",
            "FREQ=WEEKLY;UNTIL=20200101",
        ] {
            let r = Repeat::parse(rule).unwrap();
            let (s, to) = (days(2009, 3, 4), days(2031, 1, 1));
            let all = r.days(s, s, to, |d| d * 86400);
            for from in [days(2010, 1, 1), days(2019, 12, 30), days(2030, 11, 11)] {
                let later: Vec<i64> = all.iter().copied().filter(|d| *d >= from).collect();
                assert_eq!(r.days(s, from, to, |d| d * 86400), later, "{rule}");
            }
        }
    }
    #[test]
    fn never_again_ends_and_nonsense_is_none() {
        assert_eq!(on("FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=30", (2026, 2, 1), (2400, 1, 1)), ["2026-2-1"]);
        for bad in [
            "",
            "FREQ=SECONDLY",
            "INTERVAL=2",
            "FREQ=DAILY;INTERVAL=0",
            "FREQ=WEEKLY;BYDAY=X",
            "FREQ=WEEKLY;BYDAY=é",
            "FREQ=DAILY;UNTIL=soon",
            "nonsense",
        ] {
            assert!(Repeat::parse(bad).is_none(), "{bad}");
        }
    }
}
