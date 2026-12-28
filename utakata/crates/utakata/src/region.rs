//! What the region this system is set to says about money, numbers and dates. These are the defaults, and are
//! written into the first settings file. Without them "1.200 €" would be 1.20 for a German, and 03/04 the
//! 3rd of April for an American.
use crate::util::var;
use std::fs;

const EURO: &str = "AT BE BG CY DE EE ES FI FR GR HR IE IT LT LU LV MT NL PT SI SK AD MC SM VA ME XK";
const OTHERS: &[(&str, &str)] = &[
    ("US", "USD"),
    ("PR", "USD"),
    ("EC", "USD"),
    ("GB", "GBP"),
    ("IM", "GBP"),
    ("JE", "GBP"),
    ("GG", "GBP"),
    ("JP", "JPY"),
    ("CH", "CHF"),
    ("LI", "CHF"),
    ("CN", "CNY"),
    ("AU", "AUD"),
    ("CA", "CAD"),
    ("NZ", "NZD"),
    ("HK", "HKD"),
    ("SG", "SGD"),
    ("SE", "SEK"),
    ("NO", "NOK"),
    ("DK", "DKK"),
    ("GL", "DKK"),
    ("FO", "DKK"),
    ("CZ", "CZK"),
    ("PL", "PLN"),
    ("HU", "HUF"),
    ("RO", "RON"),
    ("IS", "ISK"),
    ("TR", "TRY"),
    ("IN", "INR"),
    ("KR", "KRW"),
    ("MX", "MXN"),
    ("BR", "BRL"),
    ("ZA", "ZAR"),
    ("TH", "THB"),
    ("ID", "IDR"),
    ("MY", "MYR"),
    ("PH", "PHP"),
    ("IL", "ILS"),
];

/// Where a comma stands before the fraction, and between the thousands a point or a space.
const POINT: &str = "AT BE BR CY DE DK ES GR HR ID IS IT NL PT RO SI TR";
const SPACE: &str = "BG CZ EE FI FR HU LT LV NO PL SE SK UA";
/// 03/04 is the 4th of March there, and in the second line the year is written first.
const MONTH: &str = "US PR PH";
const YEAR: &str = "CN JP KR TW";

fn among(all: &str, land: &str) -> bool {
    all.split(' ').any(|l| l == land)
}
/// "de_CH.UTF-8" is CH, Switzerland. "C" is nowhere.
fn land(locale: &str) -> Option<&str> {
    Some(locale.split(['.', '@']).next()?.split_once('_')?.1).filter(|l| l.len() == 2)
}
fn money_of(land: &str) -> Option<&'static str> {
    if among(EURO, land) {
        return Some("EUR");
    }
    OTHERS.iter().find(|o| o.0 == land).map(|o| o.1)
}
fn numbers_of(land: &str) -> Option<&'static str> {
    if among(POINT, land) {
        return Some("12.345,67");
    }
    among(SPACE, land).then_some("12 345,67")
}
fn order_of(land: &str) -> Option<&'static str> {
    if among(MONTH, land) {
        return Some("month");
    }
    among(YEAR, land).then_some("year")
}

/// The system's locale for `what`, such as LC_MONETARY.
fn locale(what: &str) -> Option<String> {
    let order = ["LC_ALL", what, "LANG"];
    if let Some(l) = order.iter().find_map(|n| var(n)) {
        return Some(l);
    }
    // A program that a service started does not have the login's locale.
    let file = fs::read_to_string("/etc/locale.conf").ok()?;
    let said = |n: &str| {
        file.lines()
            .filter_map(|l| l.trim().split_once('='))
            .find(|(k, _)| *k == n)
            .map(|(_, v)| v.trim_matches(['"', '\'']).to_string())
            .filter(|v| !v.is_empty())
    };
    order.iter().find_map(|n| said(n))
}
/// As the settings `currency`, `numbers` and `order` have them. None: nothing is known, or it is the usual one.
pub fn money() -> Option<&'static str> {
    money_of(land(&locale("LC_MONETARY")?)?)
}
pub fn numbers() -> Option<&'static str> {
    numbers_of(land(&locale("LC_NUMERIC")?)?)
}
pub fn order() -> Option<&'static str> {
    order_of(land(&locale("LC_TIME")?)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn where_one_is() {
        for (l, is) in [
            ("en_GB.UTF-8", Some("GBP")),
            ("de_DE@euro", Some("EUR")),
            ("de_CH", Some("CHF")),
            ("C.UTF-8", None),
            ("POSIX", None),
            ("en", None),
            ("xx_QQ", None),
            ("", None),
        ] {
            assert_eq!(land(l).and_then(money_of), is, "{l}");
        }
        for (_, m) in OTHERS {
            assert_eq!(utakata_think::money(m), Some(*m));
        }
    }
    #[test]
    fn how_it_writes() {
        for (l, numbers, order) in [
            ("de_DE.UTF-8", Some("12.345,67"), None),
            ("pt_BR.UTF-8", Some("12.345,67"), None),
            ("fr_FR.UTF-8", Some("12 345,67"), None),
            ("en_US.UTF-8", None, Some("month")),
            ("ja_JP.UTF-8", None, Some("year")),
            ("en_GB.UTF-8", None, None),
            ("C.UTF-8", None, None),
        ] {
            assert_eq!((land(l).and_then(numbers_of), land(l).and_then(order_of)), (numbers, order), "{l}");
        }
        // Each of them is a choice of its setting.
        for (name, all) in [("numbers", vec!["12.345,67", "12 345,67"]), ("order", vec!["month", "year"])] {
            let r = crate::settings::ROWS.iter().find(|r| r.name == name).expect("the setting");
            for v in all {
                assert!(r.typed(v).is_ok(), "{name} {v}");
            }
        }
    }
}
