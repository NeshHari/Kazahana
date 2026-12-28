//! The processor and the memory: what /proc/stat, cpuinfo, loadavg and meminfo say.

use super::*;
use serde_json::{Value, json};

/// Time since the start: all of it, and the idle part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Times {
    all: u64,
    idle: u64,
}
/// The lines of /proc/stat about the processor: the whole (no number), then
/// each core that is switched on.
pub(super) fn times(stat: &str) -> Vec<(Option<u32>, Times)> {
    let line = |l: &str| {
        let mut words = l.strip_prefix("cpu")?.split(' ');
        let core = words.next()?.parse().ok();
        // Time for guests is already in the first two, so eight are enough.
        let mut n = [0u64; 8];
        let mut have = 0;
        for w in words.filter(|w| !w.is_empty()).take(8) {
            n[have] = w.parse().ok()?;
            have += 1;
        }
        (have > 4).then(|| (core, Times { all: n.iter().sum(), idle: n[3] + n[4] }))
    };
    stat.lines().map_while(line).collect()
}
/// How busy it was in between; None if no time went by or the counters started again.
fn share(now: Times, before: Times) -> Option<f64> {
    let all = now.all.checked_sub(before.all).filter(|n| *n > 0)?;
    let idle = now.idle.saturating_sub(before.idle).min(all);
    Some(short((all - idle) as f64 / all as f64))
}
pub(super) fn shares(now: &[(Option<u32>, Times)], before: &[(Option<u32>, Times)]) -> (Option<f64>, Vec<f64>) {
    let of = |(core, t): &(Option<u32>, Times)| share(*t, before.iter().find(|b| b.0 == *core)?.1);
    let whole = now.iter().find(|t| t.0.is_none()).and_then(of);
    (whole, now.iter().filter(|t| t.0.is_some()).filter_map(of).collect())
}
/// The processor's name without the clutter around it.
pub(super) fn chip(cpuinfo: &str) -> Option<String> {
    let line = cpuinfo.lines().find(|l| l.starts_with("model name"))?;
    let mut name = line.split_once(':')?.1.to_owned();
    for mark in ["(R)", "(r)", "(TM)", "(tm)"] {
        name = name.replace(mark, " ");
    }
    for end in ["@", " with Radeon", " w/ Radeon"] {
        name.truncate(name.find(end).unwrap_or(name.len()));
    }
    let kept =
        |w: &&str| !(w.eq_ignore_ascii_case("cpu") || w.eq_ignore_ascii_case("processor") || w.ends_with("-Core"));
    let name = name.split_whitespace().filter(kept).collect::<Vec<_>>().join(" ");
    (!name.is_empty()).then_some(name)
}
pub(super) fn load(loadavg: &str) -> Option<[f64; 3]> {
    let mut n = loadavg.split_whitespace().map_while(|w| w.parse().ok());
    Some([n.next()?, n.next()?, n.next()?])
}
/// Memory in bytes. What programs could have at once counts as free, and the part of that which
/// holds files for later is "cache".
pub(super) fn memory(meminfo: &str) -> Option<Value> {
    let of = |key: &str| {
        let line = meminfo.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(':'))?;
        Some(line.split_whitespace().next()?.parse::<u64>().ok()? * 1024)
    };
    let (all, free, open) = (of("MemTotal")?, of("MemFree")?, of("MemAvailable")?);
    let swap = of("SwapTotal").filter(|n| *n > 0).zip(of("SwapFree"));
    Some(json!({
        "all": all,
        "used": all.saturating_sub(open),
        "cache": open.saturating_sub(free),
        "swap": swap.map(|(all, free)| json!({ "all": all, "used": all.saturating_sub(free) })),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counters_that_begin_again() {
        assert_eq!(rate(300, 100, 0.5), 400);
        assert_eq!(rate(3, 300, 0.5), 0);
        let (old, new) = (Times { all: 900, idle: 500 }, Times { all: 10, idle: 5 });
        assert_eq!(share(new, old), None);
        assert_eq!(share(old, old), None);
        // Waiting for a disk can be counted backwards.
        assert_eq!(share(Times { all: 1000, idle: 490 }, old), Some(1.0));
    }

    #[test]
    fn processor_whole_and_by_core() {
        let a = times("cpu  10 0 10 80 0 0 0 0 5 0\ncpu0 5 0 5 40 0 0 0 0 0 0\ncpu2 5 0 5 40 0 0 0 0 0 0\nintr 9 9\n");
        let b =
            times("cpu  60 0 10 130 0 0 0 0 9 0\ncpu0 55 0 5 40 0 0 0 0 0 0\ncpu2 5 0 5 90 0 0 0 0 0 0\nintr 9 9\n");
        assert_eq!(a.iter().map(|t| t.0).collect::<Vec<_>>(), [None, Some(0), Some(2)]);
        assert_eq!(shares(&b, &a), (Some(0.5), vec![1.0, 0.0]));
        assert_eq!(shares(&b, &[]), (None, vec![]));
        assert_eq!(load("0.52 1.04 2.00 1/300 77\n"), Some([0.52, 1.04, 2.0]));
        assert_eq!(load(""), None);
    }

    #[test]
    fn chip_names() {
        let of = |n: &str| chip(&format!("processor\t: 0\nmodel name\t: {n}\nflags\t: fpu\n"));
        assert_eq!(of("AMD Ryzen 9 5900X 12-Core Processor").as_deref(), Some("AMD Ryzen 9 5900X"));
        assert_eq!(of("Intel(R) Core(TM) i7-8550U CPU @ 1.80GHz").as_deref(), Some("Intel Core i7-8550U"));
        assert_eq!(of("AMD Ryzen 7 PRO 4750U with Radeon Graphics").as_deref(), Some("AMD Ryzen 7 PRO 4750U"));
        assert_eq!(of("AMD Ryzen 7 7840U w/ Radeon  780M Graphics").as_deref(), Some("AMD Ryzen 7 7840U"));
        assert_eq!(of(" "), None);
        assert_eq!(chip("processor\t: 0\nBogoMIPS\t: 48.00\n"), None);
    }

    #[test]
    fn memory_with_and_without_swap() {
        let text = "MemTotal:  1000 kB\nMemFree:  200 kB\nMemAvailable:  700 kB\nSwapCached: 1 kB\n";
        let m = memory(&format!("{text}SwapTotal: 0 kB\nSwapFree: 0 kB\n")).unwrap();
        assert_eq!(m, json!({ "all": 1_024_000, "used": 307_200, "cache": 512_000, "swap": null }));
        let m = memory(&format!("{text}SwapTotal: 100 kB\nSwapFree: 75 kB\n")).unwrap();
        assert_eq!(m["swap"], json!({ "all": 102_400, "used": 25_600 }));
        assert_eq!(memory("MemTotal: 5 kB\n"), None);
    }
}
