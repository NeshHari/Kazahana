//! The cover of a song, from the network. The address comes from whatever plays the song, which
//! can be any web page, and is fetched without asking. So addresses on this computer or in the home
//! network are refused: a page could otherwise make us send requests to a router, a printer or
//! another program here, which it cannot reach itself.
//!
//! The name is looked up here, once, and curl has to connect to that IP address, however it reads
//! the URL itself. Each redirect is checked in the same way.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, ToSocketAddrs};
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

const MOST_BYTES: u64 = 12_000_000;
const MOST_TIME: Duration = Duration::from_secs(15);
/// The most redirects.
const TURNS: usize = 4;

/// The host in an address and its port, if it is http or https.
fn place(address: &str) -> Option<(String, u16)> {
    // nothing that curl could read differently from this function
    if address.len() > 4096 || address.contains(|c: char| c == '\\' || c.is_control() || c.is_whitespace()) {
        return None;
    }
    let (scheme, rest) = address.split_once("://")?;
    let usual = match scheme.to_ascii_lowercase().as_str() {
        "http" => 80,
        "https" => 443,
        _ => return None,
    };
    let whole = rest.split(['/', '?', '#']).next()?;
    // no cover needs a user name and a password
    if whole.contains('@') {
        return None;
    }
    let (host, port) = match whole.strip_prefix('[') {
        Some(six) => six.split_once(']')?,
        None => whole.find(':').map_or((whole, ""), |i| whole.split_at(i)),
    };
    let port = match port {
        "" | ":" => usual,
        p => p.strip_prefix(':')?.parse().ok()?,
    };
    (!host.is_empty()).then(|| (host.trim_end_matches('.').to_ascii_lowercase(), port))
}

/// A name that belongs to the home network. It is not even looked up, because that request would already go there.
fn name_at_home(host: &str) -> bool {
    let number = host.parse::<IpAddr>().is_ok();
    !number
        && (!host.contains('.')
            || [".localhost", ".local", ".localdomain", ".lan", ".home", ".internal", ".intranet", ".home.arpa"]
                .iter()
                .any(|end| host.ends_with(end)))
}

fn outside_four(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    let inside = ip.is_private() || ip.is_loopback() || ip.is_link_local() || ip.is_broadcast() || ip.is_multicast() || ip.is_documentation()
        || a == 0 || a >= 240
        // carrier-grade NAT, also used by VPNs such as Tailscale
        || a == 100 && (64..128).contains(&b)
        || a == 192 && b == 0 && c == 0
        || a == 198 && (b == 18 || b == 19);
    !inside
}

/// Whether an address is on the internet, and not on this computer or in its network.
fn outside(ip: IpAddr) -> bool {
    let six = match ip {
        IpAddr::V4(ip) => return outside_four(ip),
        IpAddr::V6(ip) => ip,
    };
    let s = six.segments();
    let four = |high: u16, low: u16| outside_four(Ipv4Addr::from((high as u32) << 16 | low as u32));
    match s {
        // an IPv4 address inside an IPv6 one leads to the IPv4 one
        [0, 0, 0, 0, 0, 0xffff, h, l] | [0x64, 0xff9b, 0, 0, 0, 0, h, l] | [0x2002, h, l, ..] => four(h, l),
        // only global unicast (2000::/3), without the ranges for documentation and protocols
        _ => {
            s[0] & 0xe000 == 0x2000
                && !(s[0] == 0x2001 && (s[1] == 0xdb8 || s[1] < 0x200))
                && six != Ipv6Addr::LOCALHOST
        }
    }
}

/// The addresses of a host, if all of them are on the internet.
fn looked_up(host: &str, port: u16) -> Result<Vec<IpAddr>, String> {
    if name_at_home(host) {
        return Err(format!("{host} is in the local network"));
    }
    let mut all: Vec<IpAddr> =
        (host, port).to_socket_addrs().map_err(|_| format!("{host} was not found"))?.map(|a| a.ip()).collect();
    all.dedup();
    if all.is_empty() || !all.iter().all(|ip| outside(*ip)) {
        return Err(format!("{host} leads into the local network"));
    }
    Ok(all)
}

/// Asks once. None: the picture is in the file. Otherwise the address of a redirect.
fn ask(address: &str, at: IpAddr, file: &Path, left: Duration) -> Result<Option<String>, String> {
    let to = if at.is_ipv6() { format!("::[{at}]:") } else { format!("::{at}:") };
    let said = Command::new("curl")
        .args([
            "-q",
            "--silent",
            "--globoff",
            "--proto",
            "=http,https",
            "--connect-timeout",
            "5",
            "--max-time",
            &left.as_secs().max(1).to_string(),
        ])
        .args([
            "--max-filesize",
            &MOST_BYTES.to_string(),
            "--connect-to",
            &to,
            "--write-out",
            "%{http_code} %{redirect_url}",
            "--output",
        ])
        .arg(file)
        .args(["--url", address])
        .output()
        .map_err(|_| "Could not start curl")?;
    if !said.status.success() {
        return Err(format!("curl gave up on {address} ({})", said.status.code().unwrap_or(-1)));
    }
    let words = String::from_utf8_lossy(&said.stdout);
    match words.trim().split_once(' ').unwrap_or((words.trim(), "")) {
        ("200", _) => Ok(None),
        ("301" | "302" | "303" | "307" | "308", next) if !next.is_empty() => Ok(Some(next.into())),
        (code, _) => Err(format!("{address} answers {code}")),
    }
}

fn fetch(address: &str, file: &Path) -> Result<(), String> {
    let end = Instant::now() + MOST_TIME;
    let mut address = address.to_string();
    for _ in 0..=TURNS {
        let (host, port) = place(&address).ok_or("The address must be http or https")?;
        let mut last = Err(String::new());
        // The second address is for hosts with IPv6 where only IPv4 gets through.
        for at in looked_up(&host, port)?.into_iter().take(2) {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err("The cover took too long to load".into());
            }
            last = ask(&address, at, file, left);
            if last.is_ok() {
                break;
            }
        }
        match last? {
            Some(next) => address = next,
            None if std::fs::metadata(file).is_ok_and(|m| (1..=MOST_BYTES).contains(&m.len())) => return Ok(()),
            None => return Err("The cover is empty or too large".into()),
        }
    }
    Err("The address redirects too often".into())
}

pub fn run(args: &[&str]) -> Result<(), String> {
    let [address, file] = args else { return Err(crate::commands::misused()) };
    let file = Path::new(file);
    fetch(address, file).inspect_err(|_| _ = std::fs::remove_file(file))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damaged_fields() {
        crate::util::broken(&["https://example.test:443/a?b"], |s| {
            let _ = place(s);
        });
    }
    #[test]
    fn only_the_internet_is_outside() {
        for ip in [
            "127.0.0.1",
            "127.9.9.9",
            "10.0.0.1",
            "172.16.0.1",
            "172.31.255.1",
            "192.168.1.1",
            "169.254.169.254",
            "0.0.0.0",
            "100.100.100.100",
            "224.0.0.251",
            "255.255.255.255",
            "198.18.0.1",
            "::1",
            "::",
            "fe80::1",
            "fc00::1",
            "fd12::1",
            "ff02::fb",
            "::ffff:192.168.1.1",
            "::ffff:127.0.0.1",
            "64:ff9b::a00:1",
            "2002:c0a8:101::1",
            "::127.0.0.1",
            "2001:db8::1",
        ] {
            assert!(!outside(ip.parse().unwrap()), "{ip}");
        }
        for ip in [
            "93.184.216.34",
            "172.32.0.1",
            "100.128.0.1",
            "1.1.1.1",
            "2606:4700::1111",
            "2a00:1450:4001::1",
            "::ffff:1.1.1.1",
        ] {
            assert!(outside(ip.parse().unwrap()), "{ip}");
        }
    }
    #[test]
    fn a_host_is_read_from_its_address() {
        let of = |a: &str| place(a);
        assert_eq!(of("https://i.ytimg.com/vi/x/hq.jpg"), Some(("i.ytimg.com".into(), 443)));
        assert_eq!(of("HTTP://Example.org.:8080?x"), Some(("example.org".into(), 8080)));
        assert_eq!(of("http://[::1]:80/a"), Some(("::1".into(), 80)));
        for a in [
            "ftp://example.org/a",
            "file:///etc/passwd",
            "example.org/a",
            "http://",
            "http://example.org@127.0.0.1/",
            "http://example.org\\@127.0.0.1/",
            "http://a b/",
            "http://example.org:x/",
        ] {
            assert_eq!(of(a), None, "{a}");
        }
    }
    #[test]
    fn nothing_at_home_is_asked_for_whatever_it_is_called() {
        for host in ["localhost", "router", "nas.local", "a.localhost", "printer.lan", "x.home.arpa"] {
            assert!(name_at_home(host), "{host}");
        }
        assert!(!name_at_home("example.org") && !name_at_home("1.1.1.1") && !name_at_home("::1"));
        // the many ways to write 127.0.0.1
        for host in ["127.0.0.1", "127.1", "2130706433", "0x7f.0.0.1", "0177.0.0.1", "::1", "localhost"] {
            assert!(looked_up(host, 80).is_err(), "{host}");
        }
    }
}
