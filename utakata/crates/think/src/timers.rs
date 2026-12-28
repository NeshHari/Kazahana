//! Timers and clocks in a line: "timer 10 tea", "until 17:30", "rounds 25/5 x4".
use crate::{ClockKind, World, calc, dates, tok::begins};

const DAY: u64 = 86400;

fn number(s: &str) -> Option<(u64, &str)> {
    let n = s.bytes().take_while(u8::is_ascii_digit).count();
    if n == 0 || n > 5 {
        return None;
    }
    Some((s[..n].parse().ok()?, &s[n..]))
}
/// "10", "1 h 30 min", "90s", "2:30": the seconds, and the rest of the text. A bare number means
/// minutes.
fn length(s: &str) -> Option<(u64, &str)> {
    let (first, mut rest) = number(s)?;
    if rest.starts_with(':') {
        let (mut all, mut parts) = (first, 1);
        while let Some((n, r)) = rest.strip_prefix(':').and_then(number) {
            if n > 59 || rest.len() - r.len() != 3 || parts == 3 {
                return None;
            }
            all = all * 60 + n;
            rest = r;
            parts += 1;
        }
        return (parts > 1 && all > 0).then_some((all, rest));
    }
    let (mut all, mut n, mut found) = (0, first, false);
    loop {
        let r = rest.trim_start();
        let Some((word, size)) = [
            ("hours", 3600),
            ("hour", 3600),
            ("hrs", 3600),
            ("hr", 3600),
            ("h", 3600),
            ("minutes", 60),
            ("minute", 60),
            ("mins", 60),
            ("min", 60),
            ("m", 60),
            ("seconds", 1),
            ("second", 1),
            ("secs", 1),
            ("sec", 1),
            ("s", 1),
            ("days", DAY),
            ("day", DAY),
            ("d", DAY),
        ]
        .iter()
        .find(|(w, _)| begins(r, w)) else {
            break;
        };
        all += n * size;
        rest = &r[word.len()..];
        found = true;
        let Some((m, r)) = number(rest.trim_start()) else { break };
        let after = r.trim_start();
        if !["h", "m", "s", "d"].iter().any(|u| after.starts_with(u)) || rest.trim_start().len() == r.len() {
            break;
        }
        // "1 h 30 milk" is an hour, and milk.
        let word_end = after.find(|c: char| !c.is_alphabetic()).unwrap_or(after.len());
        if ![
            "h", "hr", "hour", "hours", "m", "min", "mins", "minute", "minutes", "s", "sec", "secs", "second",
            "seconds", "d", "day", "days",
        ]
        .contains(&&after[..word_end])
        {
            break;
        }
        n = m;
        rest = r;
    }
    if !found {
        if rest.starts_with(|c: char| c.is_alphanumeric() || c == '/' || c == '.') {
            return None;
        }
        all = first * 60;
    }
    (all > 0 && all <= 400 * DAY).then_some((all, rest))
}
/// "25/5 x4".
fn rounds(s: &str) -> Option<(ClockKind, &str)> {
    let (work, r) = number(s)?;
    let (rest, r) = number(r.strip_prefix('/')?)?;
    if work == 0 || work > 1440 || rest > 1440 || r.starts_with(['/', '.']) {
        return None;
    }
    let t = r.trim_start();
    let times = t.strip_prefix(['x', '×']).and_then(|t| number(t.trim_start())).filter(|(n, _)| (1..=99).contains(n));
    let (times, r) = times.unwrap_or((4, r));
    Some((ClockKind::Rounds { work: work * 60, rest: rest * 60, times: times as u32 }, r))
}

/// With `plainly` a timer needs its word; inside a timer note "10 tea" is enough.
pub fn read(body: &str, plainly: bool, w: &World) -> Option<(String, ClockKind)> {
    let body = body.trim();
    if body.len() > 200 {
        return None;
    }
    let after = |word: &str| begins(body, word).then(|| body[word.len()..].trim_start_matches([' ', ':']));
    let name = |s: &str, or: &str| {
        let s = s.trim().trim_start_matches(['-', '–', ':', ',']).trim();
        let s = s.strip_prefix("for ").unwrap_or(s);
        if s.is_empty() { or.to_string() } else { s.to_string() }
    };
    let until = |s: &str| -> Option<(String, ClockKind)> {
        let (n, c) = match s.strip_prefix("24:00") {
            Some(rest) if rest.is_empty() || rest.starts_with(char::is_whitespace) => (5, 0),
            _ => dates::time(s)?,
        };
        let today = calc::local(w).div_euclid(86400) * 86400 + c;
        let now = (w.now / 1000) as i64;
        // In the repeated hour either occurrence can be the next one.
        let first = calc::moment(w, today);
        let second = today - calc::ahead(w, today + 86400);
        let at = if first > now {
            first
        } else if second > now && second + calc::ahead(w, second) == today {
            second
        } else {
            calc::moment(w, today + 86400)
        };
        Some((name(&s[n..], "Until then"), ClockKind::Until { at: (at.max(0) as u64) * 1000 }))
    };
    let any = |s: &str| until(after_until(s)?).or(None);
    if let Some(s) = after("timer") {
        return any(s)
            .or_else(|| rounds(s).map(|(k, r)| (name(r, "Rounds"), k)))
            .or_else(|| length(s).map(|(n, r)| (name(r, "Timer"), ClockKind::Down { seconds: n })));
    }
    if let Some(s) = after("rounds") {
        return rounds(s).map(|(k, r)| (name(r, "Rounds"), k));
    }
    if let Some(s) = after("pomodoro") {
        return Some((name(s, "Rounds"), ClockKind::Rounds { work: 1500, rest: 300, times: 4 }));
    }
    if let Some(s) = after("stopwatch") {
        return Some((name(s, "Stopwatch"), ClockKind::Up));
    }
    if plainly {
        return None;
    }
    if let Some(s) = after_until(body) {
        return until(s);
    }
    if let Some((k, r)) = rounds(body) {
        return Some((name(r, "Rounds"), k));
    }
    if let Some((n, r)) = length(body) {
        return Some((name(r, "Timer"), ClockKind::Down { seconds: n }));
    }
    // "tea: 4 min"
    let (n, s) = body.split_once(':')?;
    let (_, k) = read_after(s.trim(), w)?;
    Some((n.trim().into(), k))
}
fn after_until(s: &str) -> Option<&str> {
    begins(s, "until").then(|| s[5..].trim_start())
}
fn read_after(s: &str, w: &World) -> Option<(String, ClockKind)> {
    if s.contains(':') && !s.starts_with(|c: char| c.is_ascii_digit()) && after_until(s).is_none() {
        None
    } else {
        read(s, false, w)
    }
}

/// Whether the first line makes this a timer note: the word alone, or a whole timer.
pub fn starts(line: &str, w: &World) -> bool {
    let t = line.trim();
    ["timer", "timers"].iter().any(|k| t.eq_ignore_ascii_case(k))
        || (begins(t, "until")
            || begins(t, "timer")
            || begins(t, "rounds")
            || begins(t, "stopwatch")
            || begins(t, "pomodoro"))
            && read(t, false, w).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    #[test]
    fn as_people_write_them() {
        let rates = HashMap::new();
        // 22 December 2026, 13:05 where it is one hour later than in London.
        let w = World {
            now: 1797941100000,
            offset: 3600,
            ahead: None,
            rates: &rates,
            other: &|_| None,
            words: &[],
            ways: Default::default(),
        };
        let down = |s: &str| match read(s, true, &w) {
            Some((n, ClockKind::Down { seconds })) => format!("{seconds} {n}"),
            o => format!("{o:?}"),
        };
        for (s, is) in [
            ("timer 10 tea", "600 tea"),
            ("timer 1 h 30 min for bread", "5400 bread"),
            ("timer 90s", "90 Timer"),
            ("timer 2:30 eggs", "150 eggs"),
            ("Timer: 5 m", "300 Timer"),
            ("timer 1 h 30 milk", "3600 30 milk"),
            ("timer 1h30m", "5400 Timer"),
            ("timer tea", "None"),
            ("timer 0", "None"),
        ] {
            assert_eq!(down(s), is, "{s}");
        }
        assert_eq!(
            read("rounds 25/5 x4", true, &w),
            Some(("Rounds".into(), ClockKind::Rounds { work: 1500, rest: 300, times: 4 }))
        );
        assert_eq!(read("until 17:30 call", false, &w), Some(("call".into(), ClockKind::Until { at: 1797957000000 })));
        assert_eq!(
            read("until 9:00", false, &w),
            Some(("Until then".into(), ClockKind::Until { at: 1797957000000 + (15 * 3600 + 1800) * 1000 }))
        );
        assert_eq!(read("until 17:30 call", true, &w), None);
        assert_eq!(read("tea: 4 min", false, &w), Some(("tea".into(), ClockKind::Down { seconds: 240 })));
        assert_eq!(read("stopwatch run", true, &w), Some(("run".into(), ClockKind::Up)));
        // The night the clocks go back, 24 October 2026 at 22:00: 9:00 is twelve hours away, not eleven.
        let night = World {
            now: 1792872000000,
            offset: 7200,
            ahead: Some(|at| if at < 1792890000 { 7200 } else { 3600 }),
            ..w
        };
        assert_eq!(
            read("until 9:00", false, &night),
            Some(("Until then".into(), ClockKind::Until { at: 1792872000000 + 12 * 3600 * 1000 }))
        );
        // 2:30 comes twice: the first one.
        assert_eq!(
            read("until 2:30", false, &night),
            Some(("Until then".into(), ClockKind::Until { at: 1792872000000 + 4 * 3600 * 1000 + 1800 * 1000 }))
        );
        // The first 02:30 has passed. The second is still ahead, even after the turn.
        for (now, offset) in [(1792889100000, 7200), (1792890600000, 3600)] {
            let again = World { now, offset, ..night };
            assert_eq!(
                read("until 2:30", false, &again),
                Some(("Until then".into(), ClockKind::Until { at: 1792891800000 }))
            );
        }
        assert_eq!(read("until 24:00", false, &night), read("until 0:00", false, &night));
        assert_eq!(read("until 24:01", false, &night), None);
        assert_eq!(read("timer 24:00", true, &night), Some(("Timer".into(), ClockKind::Down { seconds: 1440 })));
        assert_eq!(read("timer 0:00", true, &night), None);
        assert!(starts("timer", &w) && starts("until 17:30", &w) && !starts("until then", &w));
    }
}
