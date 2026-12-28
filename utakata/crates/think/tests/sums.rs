//! Most of these cases are also in `quickshell/.config/quickshell/island/tests/sums.test.mjs`, so that
//! the same words give the same answers here and in the island. Where the two differ, the test says so.
use std::collections::HashMap;
use utakata_think::{Solved, World, solved};

fn ask(line: &str, last: Option<&str>) -> Option<Solved> {
    let rates: HashMap<String, f64> =
        [("EUR", 1.), ("USD", 1.25), ("JPY", 160.), ("GBP", 0.8)].map(|(k, v)| (k.to_string(), v)).into();
    // 22 December 2026, 12:05 in London and 13:05 here.
    let w = World {
        now: 1_797_941_100_000,
        offset: 3600,
        ahead: None,
        rates: &rates,
        other: &|_| None,
        words: &[],
        ways: Default::default(),
    };
    let last =
        last.map(|l| Solved { shown: l.into(), plain: l.into(), unit: String::new(), note: String::new(), good: true });
    solved(line, last.as_ref(), &w)
}
fn all(cases: &[(&str, &str)]) {
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|(l, want)| {
            let got = ask(l, None).map_or("nothing".into(), |s| {
                if s.good { format!("{} {}", s.plain, s.unit).trim().to_string() } else { format!("! {}", s.shown) }
            });
            (got != *want).then(|| format!("{l}: {got}, not {want}"))
        })
        .collect();
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}
fn none(lines: &[&str]) {
    let bad: Vec<_> = lines
        .iter()
        .filter(|l| ask(l, None).is_some_and(|s| s.good))
        .map(|l| format!("{l}: {:?}", ask(l, None)))
        .collect();
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}

#[test]
fn sums_in_the_order_they_are_worked_out() {
    all(&[
        ("2+2", "4"),
        ("(1+2)*3^2", "27"),
        ("10 / 4", "2.5"),
        ("-2^2", "-4"),
        ("2^3^2", "512"),
        ("2^-1", "0.5"),
        ("2**10", "1024"),
        ("12 x 4", "48"),
        ("6 × 7 ÷ 2", "21"),
        ("2(3+4)", "14"),
        ("(1+2)(3+4)", "21"),
        ("0.1+0.2", "0.3"),
        ("1/3", "0.333333333333"),
        ("3!", "6"),
        ("5²", "25"),
        ("- 5 + 8", "3"),
        ("7 plus 3 times 2", "13"),
        ("9 divided by 2", "4.5"),
        ("10 mod 4", "2"),
        ("what is 6*7?", "42"),
        ("6*7=", "42"),
        ("2 million / 4", "500000"),
        ("3k + 1", "3001"),
        ("1e3 + 1", "1001"),
        ("0xff + 1", "256"),
        ("(2+3", "5"),
    ]);
}
#[test]
fn a_comma_is_a_decimal_sign_a_thousands_or_between_two_arguments() {
    all(&[
        ("1,5*2", "3"),
        ("1,000 + 1", "1001"),
        ("1,234,567 + 0", "1234567"),
        ("1 000 000 / 4", "250000"),
        ("max(1,2,3)", "3"),
        ("min(4; 2)", "2"),
        ("round(2.345, 2)", "2.35"),
    ]);
}
#[test]
fn percent_as_people_mean_it() {
    all(&[
        ("18% of 64", "11.52"),
        ("80 + 15%", "92"),
        ("80 - 15%", "68"),
        ("80 + 10% + 10%", "96.8"),
        ("10% + 5%", "0.15"),
        ("50 * 10%", "5"),
        ("10 % 3", "1"),
        ("20% off 80", "64"),
        ("15% on 80", "92"),
        ("5 of 20", "25 %"),
        ("5 is what % of 20", "25 %"),
        ("5 as % of 20", "25 %"),
        ("1/2 of 90", "45"),
        ("0.25 in %", "25 %"),
        ("50 usd + 10%", "55.00 USD"),
    ]);
}
#[test]
fn nothing_is_parted_behind_a_nought() {
    all(&[
        ("0,125 * 8", "1"),
        ("0,125 + 1", "1.125"),
        ("0.125 + 1", "1.125"),
        ("0,500 kg in g", "500 g"),
        ("1,250 + 1", "1251"),
    ]);
}
/// As the island has it, in its sums.test.mjs.
#[test]
fn a_percentage_below_nothing_is_one_still() {
    all(&[
        ("100 + (-10%)", "90"),
        ("100 - -10%", "110"),
        ("-150% of 20", "-30"),
        ("-10% + 5%", "-0.05"),
        ("-10 % 3", "-1"),
    ]);
}
#[test]
fn what_comes_to_a_temperature_is_a_difference() {
    all(&[
        ("20 c + 10 f", "25.5555555556 °C"),
        ("20 c + 10 K", "30 °C"),
        ("50 f + 10 c", "68 °F"),
        ("sum(20 c, 10 c)", "30 °C"),
        ("avg(20 c, 10 c)", "15 °C"),
    ]);
}
/// The island does not add months and years to a day.
#[test]
fn months_and_years_go_by_the_calendar() {
    all(&[
        ("24 Dec 2026 + 1 year 6 months", "2028-06-24"),
        ("24 Dec 2026 - 1 year 6 months", "2025-06-24"),
        ("24 Dec 2026 + 1.5 years", "2028-06-24"),
        ("31 Jan 2027 + 1 month", "2027-02-28"),
        ("31 Jan 2027 + 1 month 3 days", "2027-03-03"),
        ("29 Feb 2028 + 1 year", "2029-02-28"),
        ("29 Feb 2028 + 4 years", "2032-02-29"),
    ]);
}
#[test]
fn functions_and_constants() {
    all(&[
        ("sqrt(16) + 1", "5"),
        ("√9", "3"),
        ("cbrt 27", "3"),
        ("sin 30", "0.5"),
        ("sin((pi/2) rad)", "1"),
        ("cos(180)", "-1"),
        ("atan(1)", "45 °"),
        ("ln(e)", "1"),
        ("log(1000)", "3"),
        ("log2(8)", "3"),
        ("2 pi", "6.28318530718"),
        ("abs(-3)", "3"),
        ("avg(1,2,6)", "3"),
        ("round 2.6", "3"),
        ("255 in hex", "FF hex"),
        ("5 in binary", "101 binary"),
    ]);
}
#[test]
fn units_by_their_names_and_by_their_signs() {
    all(&[
        ("5 km in miles", "3.1069 miles"),
        ("1 mile to km", "1.6093 km"),
        ("72 f", "22.222 °C"),
        ("-40 f in c", "-40 °C"),
        ("100c in f", "212 °F"),
        ("0 K in c", "-273.15 °C"),
        ("20 c + 5 c", "25 °C"),
        ("2 cups in ml", "473.18 ml"),
        ("2 c in ml", "473.18 ml"),
        ("3 days in hours", "72 hours"),
        ("12 in in cm", "30.48 cm"),
        ("7 in", "17.78 cm"),
        ("5 ft 7 in in cm", "170.18 cm"),
        ("5'7\" in cm", "170.18 cm"),
        ("1 h 30 min in min", "90 minutes"),
        ("90 m in h", "1.5 hours"),
        ("90 m in feet", "295.28 feet"),
        ("1 GiB in bytes", "1073741824 bytes"),
        ("1 gb in mb", "1000 MB"),
        ("100 mbps in MB/s", "12.5 MB/s"),
        ("32 psi in bar", "2.2063 bar"),
        ("2 kwh in mj", "7.2 MJ"),
        ("500 kcal in kj", "2092 kJ"),
        ("16 oz in g", "453.59 g"),
        ("16 oz in ml", "473.18 ml"),
        ("60 miles per hour in km/h", "96.561 km/h"),
        ("8 l/100km in mpg", "29.402 mpg"),
        ("30 mpg in l/100km", "7.8405 l/100 km"),
        ("2 m^2 in sq ft", "21.528 square feet"),
        ("180 deg in rad", "3.1416 rad"),
        ("1 km in km", "1 km"),
        ("mile in km", "1.6093 km"),
    ]);
    assert_eq!(ask("180 cm in ft", None).unwrap().note, "5 ft 10.9 in");
    assert_eq!(ask("90 min", None).unwrap().note, "1 h 30 min");
}
#[test]
fn units_worked_with() {
    all(&[
        ("5 km + 300 m", "5.3 km"),
        ("5 km + 300 m in miles", "3.2933 miles"),
        ("5 km - 2 km", "3 km"),
        ("100 km / 2 h", "50 km/h"),
        ("90 km/h * 20 min", "30 km"),
        ("20 gb / 50 mbps", "53.333 minutes"),
        ("3 m * 4 m", "12 m²"),
        ("10 km / 2 km", "5"),
        ("2 kw * 3 h", "6 kWh"),
        ("3 * 5 kg", "15 kg"),
        ("sqrt(16 m^2)", "4 m"),
    ]);
    none(&["5 km in kg", "5 km + 3", "5 km + 2 kg", "20 c * 5 c", "450 km at 6.5 l", "3 kg * 2 m"]);
}
#[test]
fn money_by_the_rates_it_is_given() {
    all(&[
        ("30 usd in eur", "24.00 EUR"),
        ("$30", "24.00 EUR"),
        ("€ 20 in dollars", "25.00 USD"),
        ("£5.50 in yen", "1100 JPY"),
        ("10 pounds in eur", "12.50 EUR"),
        ("10 pounds in kg", "4.5359 kg"),
        ("30 usd + 20 eur in usd", "55.00 USD"),
        ("1 jpy in eur", "0.00625 EUR"),
    ]);
    none(&["30 thb in eur"]);
}
#[test]
fn the_time_elsewhere() {
    all(&[
        ("15:00 in tokyo", "23:00"),
        ("3pm in new york", "09:00"),
        ("15:00 tokyo", "07:00"),
        ("9:00 new york in tokyo", "23:00"),
        ("time in tokyo", "21:05"),
        ("tokyo time", "21:05"),
        ("noon in mumbai", "16:30"),
    ]);
    assert_eq!(ask("20:00 in tokyo", None).unwrap().shown, "04:00, the next day");
    none(&["15 in tokyo", "25:00 in tokyo", "15:00 in nowhere", "13pm in tokyo"]);
}
#[test]
fn the_last_answer_goes_on() {
    for (line, want) in [("+ 5", "17"), ("* 2", "24"), ("ans / 4", "3"), ("- 2", "10"), ("-2 + 1", "-1")] {
        assert_eq!(ask(line, Some("12")).unwrap().plain, want, "{line}");
    }
}
#[test]
fn what_is_no_sum_is_none() {
    let long = "9".repeat(300);
    none(&[
        "",
        "   ",
        "firefox",
        "2+",
        "2 +* 3",
        "alert(1)+1",
        "constructor",
        "__proto__",
        "toString()",
        "process.exit()",
        "[]+1",
        "1/0",
        "7 zip",
        "5 km to",
        "()",
        ")",
        "1..2",
        "171!",
        &long,
        "sqrt(-1)",
        "hello in miles",
        "%",
        "in",
        "km",
        "1 = 2",
    ]);
    for c in "+-*/%^().,!²√°'\"$€".chars() {
        ask(&format!("{c}1{c}"), None);
    }
}
#[test]
fn figures_to_look_at() {
    // Six digits are shown here, twelve in the island. All of it can be copied.
    let s = ask("2^100", None).unwrap();
    assert_eq!((&s.shown[..], &s.plain[..]), ("1.26765 × 10³⁰", "1267650600228229401496703205376"));
    let s = ask("14 m² / 6", None).unwrap();
    assert_eq!((&s.shown[..], &s.plain[..]), ("2.33333 m²", "2.33333333333"));
    assert_eq!(ask("1234567.5 + 0", None).unwrap().shown, "1\u{2009}234\u{2009}567.5");
}

/// Central Europe, by the rules of 2026 and 2027.
fn berlin(at: i64) -> i32 {
    if (1_774_746_000..1_792_890_000).contains(&at) || (1_806_195_600..1_824_944_400).contains(&at) {
        7200
    } else {
        3600
    }
}
/// Asked in winter, a day in summer goes by summer time, here and there.
#[test]
fn a_time_elsewhere_on_a_day_of_another_season() {
    let rates = HashMap::new();
    let ask = |now: u64, line: &str| {
        let w = World {
            now: now * 1000,
            offset: berlin(now as i64),
            ahead: Some(berlin),
            rates: &rates,
            other: &|_| None,
            words: &[],
            ways: Default::default(),
        };
        solved(line, None, &w).map_or("nothing".into(), |s| s.shown)
    };
    let winter = 1_797_941_100;
    for (line, end) in [
        ("1 Jul 15:00 London", "16:00"),
        ("1 Jul 15:00 Tokyo", "08:00"),
        ("1 Feb 15:00 Tokyo", "07:00"),
        ("1 Jul 15:00 in Tokyo", "22:00"),
        ("1 Feb 15:00 in Tokyo", "23:00"),
        ("1 Jul 15:00 in London", "14:00"),
        // New York changes to summer time two weeks earlier.
        ("20 Mar 2027 12:00 in New York", "07:00"),
        ("20 Mar 2027 12:00 New York", "17:00"),
        ("15:00 Tokyo", "07:00"),
        ("15:00 in Tokyo", "23:00"),
        // The night of 28 March is an hour shorter: that counts for hours, and not for days.
        ("28 Mar 2027 00:00 to 29 Mar 2027 00:00", "23 hours"),
        ("28 Mar 2027 to 29 Mar 2027 in hours", "23 hours"),
        ("hours between 28 Mar 2027 and 29 Mar 2027", "23 hours"),
        ("28 Mar 2027 to 29 Mar 2027", "1 day"),
        ("28 Mar 2027 00:00 to 29 Mar 2027 00:00 in days", "1 day"),
        ("days between 28 Mar 2027 00:00 and 29 Mar 2027 00:00", "1 day"),
        ("27 Mar 2027 20:00 + 12 h", "09:00"),
        // Two times of day: from the one to the other, and turned round the shorter way.
        ("9:15 - 17:30", "8 h 15 min"),
        ("6:00 - 22:00", "16 hours"),
        ("22:00 - 6:00", "8 hours"),
        ("17:30 - 9:15", "8 h 15 min"),
        ("27 Mar 2027 20:00 + 1 day", "20:00"),
        ("29 Mar 2027 00:00 - 23 h", "28 March 2027, 00:00"),
    ] {
        let got = ask(winter, line);
        assert!(got.contains(end), "{line}: {got}, not {end}");
    }
    let summer = 1_782_900_000;
    for (line, end) in [("24 Dec 15:00 Tokyo", "07:00"), ("24 Dec 15:00 in Tokyo", "23:00"), ("15:00 Tokyo", "08:00")] {
        let got = ask(summer, line);
        assert!(got.contains(end), "{line}: {got}, not {end}");
    }
}
