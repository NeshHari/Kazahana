//! Exchange rates: the euro reference rates that the European Central Bank
//! publishes every working day. They are fetched at most once a day, and the
//! answer is kept with its date.
use crate::util;
use serde_json::{Map, Value, json};
use std::path::PathBuf;
use std::process::Command;

const FROM: &str = "https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml";
const DAY: u64 = 24 * 3600 * 1000;

/// The file with the last answer. The island reads it, too.
fn kept() -> PathBuf {
    util::state().join("watari/rates.json")
}

/// The value of an attribute in one tag.
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let after = tag.split_once(&format!("{name}="))?.1;
    let quote = after.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
    after[1..].split(quote).next()
}

fn read(xml: &str, asked: u64) -> Option<Value> {
    let mut date = None;
    let mut rates = Map::new();
    rates.insert("EUR".into(), json!(1.0));
    for tag in xml.split('<').filter(|t| t.starts_with("Cube")) {
        if let Some(d) = attribute(tag, "time") {
            date = Some(d).filter(|d| d.len() == 10 && d.bytes().all(|b| b.is_ascii_digit() || b == b'-'));
        }
        let (Some(name), Some(rate)) = (attribute(tag, "currency"), attribute(tag, "rate")) else { continue };
        let rate = rate.parse::<f64>().ok().filter(|r| r.is_finite() && *r > 0.);
        if let (3, true, Some(rate)) = (name.len(), name.bytes().all(|b| b.is_ascii_uppercase()), rate) {
            rates.insert(name.into(), json!(rate));
        }
    }
    (rates.len() > 1).then_some(())?;
    Some(json!({"date": date?, "asked": asked, "rates": rates}))
}

/// Asked less than a day ago. A time in the future, from a clock that was wrong, does not count.
fn fresh(kept: &Value, now: u64) -> bool {
    kept["asked"].as_u64().and_then(|t| now.checked_sub(t)).is_some_and(|age| age < DAY)
}

pub fn run(args: &[&str]) -> Result<(), String> {
    if !args.is_empty() {
        return Err(crate::commands::misused());
    }
    let now = util::now_ms() as u64;
    let old = std::fs::read_to_string(kept()).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok());
    if let Some(old) = old.filter(|o| fresh(o, now)) {
        println!("{old}");
        return Ok(());
    }
    let said = Command::new("curl")
        .args([
            "-q",
            "--fail",
            "--silent",
            "--max-time",
            "10",
            "--connect-timeout",
            "4",
            "--max-filesize",
            "65536",
            FROM,
        ])
        .output()
        .map_err(|_| format!("curl is not installed. {}", util::setup("packages")))?;
    if !said.status.success() {
        return Err("Cannot reach the European Central Bank. Check your internet connection.".into());
    }
    let new = read(&String::from_utf8_lossy(&said.stdout), now)
        .ok_or("Could not read the exchange rates from the European Central Bank")?;
    // Printed first: on a full disk they are still useful, and are fetched again next time.
    println!("{new}");
    util::write(&kept(), &new.to_string())
        .unwrap_or_else(|e| eprintln!("watari: the exchange rates could not be saved: {e}"));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damaged_fields() {
        crate::util::broken(&["<Cube time='2026-12-23'><Cube currency='USD' rate='1.2'/>"], |s| {
            if let Some(v) = read(s, 1) {
                assert!(
                    v["rates"]
                        .as_object()
                        .unwrap()
                        .values()
                        .all(|r| r.as_f64().is_some_and(|n| n > 0. && n.is_finite()))
                );
            }
        });
    }
    #[test]
    fn reads_what_the_bank_gives_out() {
        let xml = "<gesmes:Envelope><Cube><Cube time='2026-12-21'><Cube currency='USD' rate='1.0707'/>\n<Cube currency=\"JPY\" rate=\"173.05\"/><Cube currency='bad' rate='2'/><Cube currency='XXX' rate='-1'/></Cube></Cube>";
        let r = read(xml, 7).unwrap();
        assert_eq!(r, json!({"date": "2026-12-21", "asked": 7, "rates": {"EUR": 1.0, "USD": 1.0707, "JPY": 173.05}}));
    }
    #[test]
    fn an_answer_without_rates_or_date_is_none() {
        assert!(read("<html>Not today</html>", 0).is_none());
        assert!(read("<Cube currency='USD' rate='1.07'/>", 0).is_none());
        assert!(read("<Cube time='2026-12-21'>", 0).is_none());
    }
    #[test]
    fn once_a_day() {
        let kept = json!({"asked": 1_000_000});
        assert!(fresh(&kept, 1_000_000 + DAY - 1));
        assert!(!fresh(&kept, 1_000_000 + DAY));
        assert!(!fresh(&kept, 999_999));
        assert!(!fresh(&json!({}), 5));
    }
}
