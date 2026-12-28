//! Lines as people write them in a scratchpad: trips, shared bills, rent, recipes, hours, loans.
//! They were written before looking at what Utakata can do, and the answers were worked out apart
//! from it. The forms themselves are in WORDS.md; this is about the words around them, and about
//! lines that must not be guessed at.
use std::collections::HashMap;
use utakata_think::{Reader, World};

fn answers(note: &str) -> Vec<String> {
    let rates: HashMap<String, f64> =
        [("EUR", 1.), ("USD", 1.25), ("GBP", 0.8)].map(|(k, v)| (k.to_string(), v)).into();
    let other = |t: &str| (t == "Trip").then(|| "- hotel: 200 EUR\n- train ride: 80 EUR".to_string());
    // Tuesday 22 December 2026, 13:05, an hour later than in London.
    let w = World {
        now: 1_797_941_100_000,
        offset: 3600,
        ahead: None,
        rates: &rates,
        other: &other,
        words: &[],
        ways: Default::default(),
    };
    Reader::default()
        .read(note, 0..note.len(), &w)
        .lines
        .iter()
        .map(|l| l.answer.as_ref().map_or(String::new(), |a| a.shown.replace(['\u{2009}', '\u{a0}'], " ")))
        .collect()
}
fn all(lines: &[(&str, &str)]) {
    let wrong: Vec<String> = lines
        .iter()
        .filter_map(|(l, want)| {
            let got = answers(&format!("math\n{l}")).pop().unwrap();
            (got != *want).then(|| format!("{l}: {got:?}, not {want:?}"))
        })
        .collect();
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn as_people_write_them() {
    all(&[
        ("flight 420 + hotel 3 nights at 110", "750"),
        ("hotel: 4 nights x 129 €", "516.00 EUR"),
        ("drive 520 km at 110 km/h", "4 h 43 min 38 s"),
        ("how long is 520 km at 110 km/h", "4 h 43 min 38 s"),
        ("leave 7:45 + 3h 20min", "11:05"),
        ("train 14:12 to 17:48", "3 h 36 min"),
        ("2 adults at 45 and 3 kids at 20", "150"),
        ("$86.40 + 18% tip split between 4", "25.49 USD"),
        ("$120 split by 3 with 20% tip", "48.00 USD"),
        ("rent 1450 split 3 ways", "483.333"),
        ("132 EUR split between 5 people in USD", "33.00 USD"),
        ("rent €1,250 per month per year", "15 000.00 EUR/year"),
        ("$2,400 a month per day", "78.85 USD/day"),
        ("45 m² at 14.50 €/m²", "652.50 EUR"),
        ("5 servers at $0.12/hour for 30 days", "432.00 USD"),
        ("3/4 cup x 1.5", "1.125 cups"),
        ("a third of 500 g", "166.667 g"),
        ("sugar 200 g for 12, for 20 people", "333.333 g"),
        ("5 km in 24:30 pace", "4:54 min/km"),
        ("pace 5:30 /km in km/h", "10.909 km/h"),
        ("12.5 km/h in min/km", "4:48 min/km"),
        ("40 km in 58:00 in km/h", "41.379 km/h"),
        ("72 kg, 1.78 m bmi", "22.7"),
        ("9am to 5:30pm less 30 min lunch", "8 hours"),
        ("8:30-12:00, 13:00-17:15", "7 h 45 min"),
        ("9:00 - 12:00 + 13:00 - 17:00 less 15 min", "6 h 45 min"),
        ("split 120 USD 3 ways", "40.00 USD"),
        ("22h 30m at 35 €/h", "787.50 EUR"),
        ("7.5 hours at $42/hour", "315.00 USD"),
        ("200000 EUR loan at 4% over 30 years", "954.83 EUR/month"),
        ("loan 12000 EUR at 0% over 24 months", "500.00 EUR/month"),
        ("save 200 EUR a month at 5% until 10000 EUR", "46 months"),
        ("jacket 89.90 EUR 20% off", "71.92 EUR"),
        ("89.90 with 20% off", "71.92"),
        ("from 80 to 92 in %", "15%"),
        ("call at 16:30 Berlin time in San Francisco", "07:30"),
        ("time difference between Delhi and Berlin", "Berlin is 4 h 30 min behind"),
        ("born 23 December 1990", "35 years"),
        ("born 22 December 1990", "36 years"),
        ("days until end of year", "9 days"),
        ("first Monday of March", "Monday 1 March 2027"),
        ("week 53 of 2026", "Monday 28 December"),
        ("3 million requests a day per second", "34.7222/s"),
        ("$0.023/GB x 1.5 TB", "34.50 USD"),
        ("192.168.1.17/30", "2 hosts, up to 192.168.1.18"),
        ("80 km / 50 km/h", "1 h 36 min"),
        ("60 EUR/h / 2", "30.00 EUR/h"),
        ("40 EUR * 3 h / 2 h", "60.00 EUR"),
        ("3 * 1/2 cup", "1.5 cups"),
        ("2 kg apples at 3.50", "7"),
        ("2 kg apples at 3.50/kg", "7"),
        ("8 h at 25", "200"),
        ("40 h/week * 4 weeks", "160 hours"),
        ("1’234.56 * 2", "2469.12"),
        ("fuel 45 l at 1.749 EUR", "78.71 EUR"),
        ("5 big eggs + 3 small eggs", "8"),
        ("jacket 90 - 20 voucher", "70"),
        ("4 tickets x 35 EUR + 2 x 12 EUR", "164.00 EUR"),
        ("half board 3 nights x 90 EUR", "270.00 EUR"),
        ("0:00 - 24:00", "24 hours"),
        ("24:00 - 22:00", "2 hours"),
        ("24 Dec 24:00 to 25 Dec 8:00", "8 hours"),
        ("2026-11-01 - 2026-12-27", "56 days"),
    ]);
}
/// Each of these could mean several things, or lacks something. No answer is better than a guess.
#[test]
fn nothing_is_guessed() {
    all(&[
        "119 incl 19% vat",
        "1500 before 8% tax",
        "200 a month for 10 years at 5%",
        "5000 at 4% for 10 years",
        "dinner between 5 and 7 costs 40 EUR",
        "week 53 of 2027",
        "1 cup flour in g",
        "80 off 20%",
        "2560x1440 27 inch",
        "gym 30 EUR a month",
        "5 servers at $0.12/hour per month",
        "250 g flour, 3 eggs for 4, for 6",
        "born in 1988",
        "split 4 logs",
        "split the garden into 4",
        "between 9 and 5",
        "age 14 May",
        "20 % von 80",
        "10 % de 50",
        "20% remise sur 80",
        "10% more than 200",
        "10% over 200",
        "10% off of 200",
        "20% tip 60",
        "20% discount 80",
        "80 EUR + 10% discount",
        "10% 200",
        "500 ₴ + 20 ₴",
        "10 円 * 5",
        "₿5 * 2",
        "3 Tage + 4 Stunden",
        "3 eggs + 2 apples",
        "12.500 EUR * 12",
        "$1.200 * 12",
        "3 x 4 x 2 m",
        "10 x 15 cm",
        "chapter 3-4",
        "rooms 12 and 14",
        "room 12/14",
        "on 3/4 we met",
        "the 4x4 needs oil",
        "a 50/50 chance",
        "won 3 - 2",
        "score 21-19",
        "ISO 9001 - 2015",
        "in 1914-1918",
        "2 of 5 done",
        "rated 4.5/5",
        "RTX 5060 at 144 Hz",
        "flight LH 432 200 EUR + bag 40 EUR",
        "order #4711 - 2",
        "size 42 - 44",
        "10 - 12 people",
        "20-30 €",
        "5 - 10 Jan",
        "Jan 5-10",
        "2x daily",
        "M8 x 40 mm",
        "50+ people",
        "C++ 17",
        "call +49 30 1234567",
        "v2.1.3",
        "3 eggs",
        "the 27th + 2 weeks",
        "2x + 1",
        "2x - 1",
        "5 + + 3",
        "25:00 - 1:00",
    ]
    .map(|l| (l, "")));
}
#[test]
fn with_names_and_in_other_notes() {
    assert_eq!(
        answers(
            "math\nloan: 200000 EUR\nyears: 30 years\nloan at 4% over years\nus: 4\nfood: 90 EUR\nfood split 3 ways\nfood with 10% tip split 3 ways\n[[Trip]] train ride + food"
        )[3..],
        ["954.83 EUR/month", "", "", "30.00 EUR", "33.00 EUR", "170.00 EUR"]
    );
    // What is shown is what counts.
    assert_eq!(answers("math\ndinner 90 EUR between 3 people\ntaxi 10 EUR\n240 split 60/40\ntotal")[4], "40.00 EUR");
}
/// The film types these, letter for letter.
#[test]
fn the_film() {
    assert_eq!(
        answers(
            "math\n20% off 80 EUR\n6 ft 2 in to cm\n100 GB / 50 Mbit/s\ndays until 1 Jan\n3pm London in New York\nrent: $900\nrent * 12 in GBP"
        ),
        ["", "64.00 EUR", "187.96 cm", "4 h 26 min 40 s", "10 days", "10:00", "", "6912.00 GBP"]
    );
}
/// Asked for an answer, a line that is not understood shows no part of itself, and a total of nothing no 0.
#[test]
fn nothing_is_guessed_when_asked() {
    for l in [
        "3 mal 4 =",
        "20 % von 80 =",
        "5 Meilen in km =",
        "1,23,456 + 1 =",
        "50 out of 200 in % =",
        "how many minutes in a day =",
        "3 eggs and 2 apples =",
        "1 + 1 = 2 =",
        "apples 3 EUR\ntotal =",
    ] {
        assert_eq!(answers(&format!("note\n{l}")).pop().unwrap(), "", "{l}");
    }
    assert_eq!(answers("note\nroom 12 - 14 =\nlunch 12 EUR + 3 EUR =")[1..], ["-2", "15.00 EUR"]);
    let half = answers("math\nrent: 900\nhalf the rent\n20 % von rent\nrent rent\nhalf of rent");
    assert_eq!(half[2..], ["", "", "", "450"]);
}
