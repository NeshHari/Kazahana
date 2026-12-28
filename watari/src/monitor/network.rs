//! The network: the counters of each connection, what kind it is, and which one leads out.

use super::*;
use serde_json::{Value, json};
use std::path::Path;

pub(super) struct Counters<'a> {
    pub(super) name: &'a str,
    pub(super) rx: u64,
    pub(super) tx: u64,
    pub(super) errors: u64,
    pub(super) drops: u64,
}
/// A line of /proc/net/dev. The two header lines have no such numbers.
pub(super) fn counters(line: &str) -> Option<Counters<'_>> {
    let (name, rest) = line.rsplit_once(':')?;
    let mut n = [0u64; 12];
    let mut words = rest.split_ascii_whitespace();
    for slot in &mut n {
        *slot = words.next()?.parse().ok()?;
    }
    Some(Counters { name: name.trim(), rx: n[0], tx: n[8], errors: n[2] + n[10], drops: n[3] + n[11] })
}
pub(super) struct Row<'a> {
    pub(super) counters: Counters<'a>,
    pub(super) kind: &'static str,
    pub(super) main: bool,
    pub(super) down: u64,
    pub(super) up: u64,
}
impl Row<'_> {
    pub(super) fn json(&self) -> Value {
        let c = &self.counters;
        json!({ "name": c.name, "kind": self.kind, "rx": c.rx, "tx": c.tx, "errors": c.errors, "drops": c.drops,
            "down": self.down, "up": self.up, "main": self.main })
    }
}
/// The one in use first, then those that lead out of the house, then the rest.
pub(super) fn order(rows: &mut [Row]) {
    let place = |kind| match kind {
        "wifi" | "wired" => 0,
        "tunnel" => 1,
        "virtual" => 2,
        _ => 3,
    };
    rows.sort_by(|a, b| {
        let key = |r: &Row| (!r.main, place(r.kind), std::cmp::Reverse(r.counters.rx));
        key(a).cmp(&key(b)).then_with(|| a.counters.name.cmp(b.counters.name))
    });
}
/// What /sys says about a connection.
#[derive(Default)]
pub(super) struct Look {
    wireless: bool,
    device: bool,
    tunnel: bool,
    /// 772 is loopback, 65534 one with no hardware below it.
    number: u32,
}
pub(super) fn look(name: &str) -> Look {
    let at = Path::new("/sys/class/net").join(name);
    let has = |file: &str| at.join(file).exists();
    Look {
        wireless: has("wireless") || has("phy80211"),
        device: has("device"),
        tunnel: has("tun_flags"),
        number: word(&at.join("type")).parse().unwrap_or(0),
    }
}
pub(super) fn kind(name: &str, look: &Look) -> &'static str {
    let starts = |with: &[&str]| with.iter().any(|w| name.starts_with(w));
    // Inside a container the wired connection has no device behind it.
    let wire = name.strip_prefix("eth").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    if name == "lo" || look.number == 772 {
        "loopback"
    } else if look.wireless {
        "wifi"
    } else if starts(&["docker", "br-", "veth", "virbr"]) {
        "virtual"
    } else if starts(&["tun", "wg", "ppp"]) || look.tunnel || look.number == 65534 {
        "tunnel"
    } else if look.device || wire {
        "wired"
    } else {
        "virtual"
    }
}
/// Which connection leads out, from /proc/net/route: the lowest metric wins.
/// Flags: 1 is "up", 0x200 is "refuse".
pub(super) fn way_out(route: &str) -> Option<String> {
    let line = |l: &str| {
        let w: Vec<&str> = l.split_ascii_whitespace().take(8).collect();
        let flags = u32::from_str_radix(w.get(3)?, 16).ok()?;
        let out = w[1] == "00000000" && *w.get(7)? == "00000000" && flags & 1 != 0 && flags & 0x200 == 0;
        out.then(|| Some((w[6].parse::<u32>().ok()?, w[0].to_owned())))?
    };
    route.lines().filter_map(line).min_by_key(|r| r.0).map(|r| r.1)
}
/// The same for IPv6, for a network that has only that.
pub(super) fn way_out6(route: &str) -> Option<String> {
    let line = |l: &str| {
        let w: Vec<&str> = l.split_ascii_whitespace().collect();
        let (metric, flags) = (u32::from_str_radix(w.get(5)?, 16).ok()?, u32::from_str_radix(w.get(8)?, 16).ok()?);
        let out = w[1] == "00" && w[0].bytes().all(|b| b == b'0') && flags & 1 != 0 && flags & 0x200 == 0;
        (out && *w.get(9)? != "lo").then(|| (metric, w[9].to_owned()))
    };
    route.lines().filter_map(line).min_by_key(|r| r.0).map(|r| r.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_kinds_and_order() {
        let l = |wireless, device, tunnel, number| Look { wireless, device, tunnel, number };
        assert_eq!(kind("wlp3s0", &l(true, true, false, 1)), "wifi");
        assert_eq!(kind("enp4s0", &l(false, true, false, 1)), "wired");
        assert_eq!(kind("eth0", &l(false, false, false, 1)), "wired");
        assert_eq!(kind("tailscale0", &l(false, false, true, 65534)), "tunnel");
        assert_eq!(kind("wg-home", &l(false, false, false, 65534)), "tunnel");
        assert_eq!(kind("home", &l(false, false, false, 65534)), "tunnel");
        assert_eq!(kind("lo", &l(false, false, false, 772)), "loopback");
        for name in ["docker0", "br-12ab", "veth9", "virbr0", "bond0", "dummy0"] {
            assert_eq!(kind(name, &l(false, false, false, 1)), "virtual", "{name}");
        }
        let row = |name, kind, rx, main| Row {
            counters: Counters { name, rx, tx: 0, errors: 0, drops: 0 },
            kind,
            main,
            down: 0,
            up: 0,
        };
        let mut rows = [
            row("lo", "loopback", 900, false),
            row("docker0", "virtual", 800, false),
            row("wg0", "tunnel", 700, false),
            row("eth1", "wired", 5, false),
            row("wlan0", "wifi", 50, false),
            row("eth0", "wired", 1, true),
        ];
        order(&mut rows);
        assert_eq!(rows.map(|r| r.counters.name), ["eth0", "wlan0", "eth1", "wg0", "docker0", "lo"]);
    }

    #[test]
    fn network_counters() {
        let text = "Inter-|   Receive  |  Transmit\n face |bytes packets errs drop fifo|bytes packets\n\
            eth0: 10 1 2 3 4 5 6 7 80 9 10 11 12 13 14 15\n";
        let all: Vec<_> = text.lines().filter_map(counters).collect();
        assert_eq!(all.len(), 1);
        let c = &all[0];
        assert_eq!((c.name, c.rx, c.tx, c.errors, c.drops), ("eth0", 10, 80, 12, 14));
    }

    #[test]
    fn the_way_out_has_the_lowest_metric() {
        let head = "Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT\n";
        let wifi = "wlan0\t00000000\t0100A8C0\t0003\t0\t0\t600\t00000000\t0\t0\t0\n";
        let wire = "eth0\t00000000\t0100A8C0\t0003\t0\t0\t100\t00000000\t0\t0\t0\n";
        let near = "wg0\t0000000A\t00000000\t0001\t0\t0\t0\t000000FF\t0\t0\t0\n";
        let no = "bad0\t00000000\t00000000\t0201\t0\t0\t1\t00000000\t0\t0\t0\n";
        assert_eq!(way_out(&format!("{head}{near}{wifi}{no}{wire}")).as_deref(), Some("eth0"));
        assert_eq!(way_out(&format!("{head}{near}")), None);
        let zero = "0".repeat(32);
        let six = |metric: &str, flags: &str, name: &str| {
            format!("{zero} 00 {zero} 00 fe80{} {metric} 00000001 00000000 {flags} {name}\n", "0".repeat(28))
        };
        let text = six("00000400", "00000003", "eth0") + &six("00000258", "00000003", "wlan0");
        assert_eq!(way_out6(&(text + &six("ffffffff", "00200200", "lo"))).as_deref(), Some("wlan0"));
        assert_eq!(way_out6(&six("ffffffff", "00200200", "lo")), None);
    }
}
