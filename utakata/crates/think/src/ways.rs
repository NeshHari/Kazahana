//! How the user wants numbers, money and dates read and written. Without settings, `default()`
//! gives what WORDS.md shows.
use crate::units::{Dim, U, letter, small, units};

/// How thousands and decimals are separated.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Digits {
    /** 12 345.67 */
    #[default]
    Space,
    /** 12,345.67 */
    Comma,
    /** 12.345,67 */
    Point,
    /** 12 345,67 */
    SpaceComma,
    /** 12'345.67 */
    Tick,
}
/// Which comes first in 03/04, and how a date is written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum First {
    #[default]
    Day,
    Month,
    Year,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Ways {
    /// The user's own currency: what mixed currencies add up in, what a single amount in another
    /// one is turned into, and what "$" means among all the dollars.
    pub money: Option<&'static str>,
    /// "£12.50" instead of "12.50 GBP".
    pub sign: bool,
    pub digits: Digits,
    /// The most decimals for anything but money.
    pub places: Option<u8>,
    pub first: First,
    /// 5:30 pm instead of 17:30.
    pub half_day: bool,
    /// Results in feet, pounds and gallons.
    pub imperial: bool,
}

/// Names that several countries use for their currency.
const SHARED: &[(&str, &[&str])] = &[
    ("dollars", &["AUD", "CAD", "NZD", "HKD", "SGD"]),
    ("dollar", &["AUD", "CAD", "NZD", "HKD", "SGD"]),
    ("bucks", &["AUD", "CAD", "NZD"]),
    ("$", &["AUD", "CAD", "NZD", "HKD", "SGD", "MXN"]),
    ("¥", &["CNY"]),
    ("kr", &["SEK", "NOK", "DKK", "ISK"]),
    ("krona", &["SEK", "ISK"]),
    ("kronor", &["SEK"]),
    ("krone", &["NOK", "DKK"]),
    ("kroner", &["NOK", "DKK"]),
    ("pesos", &["PHP"]),
    ("peso", &["PHP"]),
];
/// The signs of currencies. One without a sign is shown by its letters.
const SIGNS: &[(&str, &str)] = &[
    ("EUR", "€"),
    ("USD", "$"),
    ("GBP", "£"),
    ("JPY", "¥"),
    ("INR", "₹"),
    ("KRW", "₩"),
    ("TRY", "₺"),
    ("THB", "฿"),
    ("PHP", "₱"),
    ("ILS", "₪"),
    ("AUD", "A$"),
    ("CAD", "C$"),
    ("NZD", "NZ$"),
    ("HKD", "HK$"),
    ("SGD", "S$"),
    ("BRL", "R$"),
    ("PLN", "zł"),
    ("CZK", "Kč"),
];

impl Ways {
    pub fn comma(&self) -> bool {
        matches!(self.digits, Digits::Point | Digits::SpaceComma)
    }
    fn shares(&self, name: &str) -> bool {
        self.money.is_some_and(|m| SHARED.iter().any(|(n, all)| *n == name && all.contains(&m)))
    }
    /// The user's own currency, if the text begins with a shared name for it.
    pub fn own(&self, text: &str) -> Option<(usize, &'static [U])> {
        let code = self.money?;
        let (name, _) = SHARED.iter().find(|(n, all)| {
            all.contains(&code)
                && text.get(..n.len()).is_some_and(|t| t.chars().map(small).eq(n.chars()))
                && !(n.ends_with(letter) && text[n.len()..].starts_with(letter))
        })?;
        units().every(code).map(|u| (name.len(), u))
    }
    /// The sign for this currency, if signs are wanted and nobody could mistake it for another.
    pub fn sign_of(&self, code: &str) -> Option<&'static str> {
        if !self.sign {
            return None;
        }
        if self.money == Some(code) {
            for s in ["$", "¥", "kr"] {
                if self.shares(s) {
                    return Some(s);
                }
            }
        }
        match code {
            "USD" if self.shares("$") => Some("US$"),
            "JPY" if self.shares("¥") => None,
            _ => SIGNS.iter().find(|(c, _)| *c == code).map(|s| s.1),
        }
    }
    /// Separates the thousands of a plain number.
    pub fn parted(&self, text: &str) -> String {
        let (sign, rest) = match text.strip_prefix('-') {
            Some(r) => ("-", r),
            None => ("", text),
        };
        let n = rest.bytes().take_while(u8::is_ascii_digit).count();
        let (by, from) = match self.digits {
            Digits::Space | Digits::SpaceComma => ("\u{2009}", 5),
            Digits::Comma => (",", 4),
            Digits::Point => (".", 4),
            Digits::Tick => ("'", 4),
        };
        let mut out = String::from(sign);
        for (i, c) in rest[..n].chars().enumerate() {
            if n >= from && i > 0 && (n - i) % 3 == 0 {
                out.push_str(by);
            }
            out.push(c);
        }
        out + &self.pointed(&rest[n..])
    }
    /// Only the decimal sign; no thousands.
    pub fn pointed(&self, text: &str) -> String {
        if self.comma() { text.replace('.', ",") } else { text.into() }
    }
    /// An answer to be copied: written so that the user's programs, and utakata, read it again.
    pub fn copied(&self, plain: &str) -> String {
        if plain.bytes().all(|b| b.is_ascii_digit() || b"-+.e".contains(&b)) {
            self.pointed(plain)
        } else {
            plain.into()
        }
    }
    /// The units to show a result in when two units were multiplied or divided.
    pub fn usual(&self, dim: Dim) -> &'static [&'static str] {
        use crate::units::*;
        if !self.imperial {
            return usual(dim);
        }
        match dim {
            LENGTH => &["mile", "foot", "inch"],
            AREA => &["square mile", "square foot", "square inch"],
            VOLUME => &["gallon", "cup", "fluid ounce"],
            SPEED => &["mph"],
            MASS => &["pound", "ounce"],
            PRESSURE => &["psi"],
            FORCE => &["lbf"],
            HEAT => &["°F"],
            _ => usual(dim),
        }
    }
}

/// What a new note begins with: a word for its kind, or the date. "empty" is nothing.
pub fn begun(how: &str, now: u64, offset: i32, ways: &Ways) -> String {
    let today = (now / 1000) as i64 + i64::from(offset);
    let today = today.div_euclid(86400);
    match how {
        "" | "empty" => String::new(),
        "date" => crate::dates::say(today, today, ways) + "\n",
        k => format!("{k}\n"),
    }
}

/// Every currency code with its name.
pub fn monies() -> impl Iterator<Item = (&'static str, &'static str)> {
    NAMES.iter().copied()
}
/// The code of a currency, from its code or its sign.
pub fn money(text: &str) -> Option<&'static str> {
    let t = text.trim();
    units().named(t).filter(|u| u.code.is_some_and(|c| t.eq_ignore_ascii_case(c)) || !t.is_ascii()).and_then(|u| u.code)
}
/// Whether there is money in a text, so that it may need the exchange rates: a sign, a word, or the letters of a
/// currency. The rarer ones are words as well ("try"): in small letters they need a number beside them.
pub fn has_money(text: &str) -> bool {
    const USUAL: [&str; 12] = ["EUR", "USD", "GBP", "CHF", "JPY", "CNY", "SEK", "PLN", "CAD", "AUD", "INR", "SGD"];
    const WORDS: [&str; 8] = ["euro", "euros", "dollar", "dollars", "franc", "francs", "yen", "sterling"];
    if text.contains(['€', '$', '£', '¥', '₹', '₩']) {
        return true;
    }
    let number = |w: &str| w.starts_with(|c: char| c.is_ascii_digit());
    let mut words = text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).peekable();
    let mut after = false;
    while let Some(w) = words.next() {
        let name = w.trim_start_matches(|c: char| c.is_ascii_digit());
        let beside = after || number(w) || words.peek().is_some_and(|n| number(n));
        let is = |n: &&str| n.eq_ignore_ascii_case(name);
        if USUAL.iter().chain(&WORDS).any(is)
            || name.len() == 3 && NAMES.iter().any(|(code, _)| *code == name || beside && is(code))
        {
            return true;
        }
        after = number(w);
    }
    false
}
const NAMES: &[(&str, &str)] = &[
    ("EUR", "Euro"),
    ("USD", "US dollar"),
    ("GBP", "British pound"),
    ("JPY", "Japanese yen"),
    ("CHF", "Swiss franc"),
    ("CNY", "Chinese yuan"),
    ("AUD", "Australian dollar"),
    ("CAD", "Canadian dollar"),
    ("NZD", "New Zealand dollar"),
    ("HKD", "Hong Kong dollar"),
    ("SGD", "Singapore dollar"),
    ("SEK", "Swedish krona"),
    ("NOK", "Norwegian krone"),
    ("DKK", "Danish krone"),
    ("CZK", "Czech koruna"),
    ("PLN", "Polish zloty"),
    ("HUF", "Hungarian forint"),
    ("RON", "Romanian leu"),
    ("ISK", "Icelandic krona"),
    ("TRY", "Turkish lira"),
    ("INR", "Indian rupee"),
    ("KRW", "South Korean won"),
    ("MXN", "Mexican peso"),
    ("BRL", "Brazilian real"),
    ("ZAR", "South African rand"),
    ("THB", "Thai baht"),
    ("IDR", "Indonesian rupiah"),
    ("MYR", "Malaysian ringgit"),
    ("PHP", "Philippine peso"),
    ("ILS", "Israeli shekel"),
    ("BGN", "Bulgarian lev"),
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_money_has_a_name() {
        let all: Vec<&str> = units().all().iter().filter_map(|u| u.code).collect();
        assert_eq!(monies().map(|m| m.0).collect::<Vec<_>>(), all);
        assert_eq!(
            [money("gbp"), money(" € "), money("£"), money("pounds"), money("km"), money("XXX")],
            [Some("GBP"), Some("EUR"), Some("GBP"), None, None, None]
        );
    }
    #[test]
    fn where_money_is() {
        for t in ["12 € in USD", "3 eur", "five dollars", "rent in usd", "5usd", "100 dkk", "DKK", "5 try in huf"] {
            assert!(has_money(t), "{t}");
        }
        for t in ["the sum of all", "3 ft in cm", "try again", "San Francisco, France, Europe", "ils sont 3 amis"] {
            assert!(!has_money(t), "{t}");
        }
    }
    /// Its own answers are read back as the same numbers.
    #[test]
    fn signs_are_read_as_they_are_shown() {
        for own in monies().map(|m| Some(m.0)).chain([None]) {
            let w = Ways { money: own, sign: true, ..Ways::default() };
            for (code, _) in monies() {
                let Some(s) = w.sign_of(code) else { continue };
                let read = w.own(s).map(|o| o.1).or_else(|| units().longest(s).map(|l| l.1)).and_then(|u| u[0].code);
                assert_eq!(read, Some(code), "{s} for an owner of {own:?}");
            }
        }
    }
    #[test]
    fn numbers() {
        let of = |digits| Ways { digits, ..Ways::default() };
        for (d, a, b) in [
            (Digits::Space, "12\u{2009}345.67", "1234.5"),
            (Digits::Comma, "12,345.67", "1,234.5"),
            (Digits::Point, "12.345,67", "1.234,5"),
            (Digits::SpaceComma, "12\u{2009}345,67", "1234,5"),
            (Digits::Tick, "12'345.67", "1'234.5"),
        ] {
            assert_eq!((of(d).parted("12345.67").as_str(), of(d).parted("1234.5").as_str()), (a, b));
        }
        assert_eq!(of(Digits::Point).copied("-1234.5"), "-1234,5");
        assert_eq!(of(Digits::Point).copied("2026-12-24 14:05"), "2026-12-24 14:05");
    }
}
