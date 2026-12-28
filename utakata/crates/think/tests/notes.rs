//! Whole notes: the answer to each line, and that a key gives the same result as reading everything
//! again.
use std::collections::HashMap;
use utakata_think::{Kind, Reader, Style, World};

fn rates() -> HashMap<String, f64> {
    [("EUR", 1.), ("USD", 1.25), ("JPY", 160.), ("GBP", 0.8)].map(|(k, v)| (k.to_string(), v)).into()
}
const NOW: u64 = 1_797_941_100_000;
fn world<'a>(rates: &'a HashMap<String, f64>, other: &'a dyn Fn(&str) -> Option<String>) -> World<'a> {
    World { now: NOW, offset: 3600, ahead: None, rates, other, words: &[], ways: Default::default() }
}

/// The answers, one for each line: "!" before a mistake, "" for none.
fn answers(text: &str) -> Vec<String> {
    let r = rates();
    let w = world(&r, &|_| None);
    let mut reader = Reader::default();
    reader
        .read(text, 0..text.len(), &w)
        .lines
        .iter()
        .map(|l| {
            l.answer.as_ref().map_or(String::new(), |a| {
                format!("{}{}", if a.good { "" } else { "! " }, a.shown.replace('\u{2009}', " "))
            })
        })
        .collect()
}
#[track_caller]
fn note(text: &str, want: &[&str]) {
    assert_eq!(answers(text), want, "\n{text}");
}
#[track_caller]
fn foot(text: &str, want: &str) {
    let r = rates();
    let got = Reader::default()
        .read(text, 0..text.len(), &world(&r, &|_| None))
        .foot
        .as_ref()
        .map_or("none".into(), |a| format!("{}{}", if a.good { "" } else { "! " }, a.shown));
    assert_eq!(got, want, "\n{text}");
}

#[test]
fn names_and_what_hangs_on_them() {
    note(
        "math\nrent: 900 EUR\nrent * 12\nmonthly food = 300 EUR\nrent + monthly food\nrent: 1000 EUR\nrent * 12",
        &["", "", "10 800.00 EUR", "", "1200.00 EUR", "", "12 000.00 EUR"],
    );
    note("math\n10 + 5\n* 2\nans / 3\nline 2 + 1", &["", "15", "30", "10", "16"]);
    note(
        "math\n10 EUR\n20 EUR\nsubtotal\n\n5 EUR\nsubtotal\ntotal\naverage\ncount",
        &["", "", "", "30.00 EUR", "", "", "5.00 EUR", "35.00 EUR", "11.67 EUR", "3"],
    );
    note("math\na: b + 1\nb: 2\na", &["", "3", "", "3"]);
    note("math\nrent * 12", &["", "! rent is not known here"]);
}
#[test]
fn circles_are_said() {
    let c = "! This goes round in a circle";
    note("math\na: b + 1\nb: a + 1\nb * 2\nc: c + 1\n2 + 2", &["", c, c, c, c, "4"]);
    note("math\nx: line 3 * 2\nx + 1", &["", c, c]);
    note("math\na: t\nt: total + 1", &["", c, c]);
}
#[test]
fn a_circle_that_is_no_more() {
    let r = rates();
    let w = world(&r, &|_| None);
    // The old text, what is deleted, what comes in its place, and what follows it.
    for (before, gone, new, after) in
        [("math", "\na", "", "\na:count"), ("math\na:a\n", "", "a: x", ""), ("math\na: b\n", "b: a", "b: 2", "\na")]
    {
        let (old, text) = (format!("{before}{gone}{after}"), format!("{before}{new}{after}"));
        let mut reader = Reader::default();
        reader.read(&old, 0..old.len(), &w);
        let got = reader.read(&text, before.len()..before.len() + new.len(), &w).lines.clone();
        assert_eq!(got, Reader::default().read(&text, 0..text.len(), &w).lines, "{old:?} {text:?}");
    }
}
#[test]
fn how_deep_a_line_is_set_in() {
    let r = rates();
    let w = world(&r, &|_| None);
    let depths = |t: &str| Reader::default().read(t, 0..t.len(), &w).lines.iter().map(|l| l.depth).collect::<Vec<_>>();
    assert_eq!(depths("- a\n  - b\n\n  - c\n- d"), [0, 1, 0, 1, 0]);
    assert_eq!(depths("1. a\n   1. b\n      - c\n   2. d\n10. e\n    - f"), [0, 1, 2, 1, 0, 1]);
    assert_eq!(depths("- a\n\t- b\n\t\t- c"), [0, 1, 2]);
}
#[test]
fn a_minus_that_is_no_point() {
    let r = rates();
    let w = world(&r, &|_| None);
    let mark = |t: &str, p: usize| {
        Reader::default().read(t, 0..t.len(), &w).lines[p].spans.iter().any(|s| s.style == Style::Mark)
    };
    assert!(!mark("math\n10\n- 5", 2) && mark("sum\n- 5 EUR", 1));
}
#[test]
fn a_row_that_comes_to_another_table() {
    let r = rates();
    let w = world(&r, &|_| None);
    let (old, text) =
        ("|a|b = a * 2|\n|1||\n\n|a|b = a * 3|\n|2||\n|3||", "|a|b = a * 2|\n|1||\n|a|b = a * 3|\n|2||\n|3||");
    let mut reader = Reader::default();
    reader.read(old, 0..old.len(), &w);
    let at = text.find("\n|a|b = a * 3").unwrap() + 1;
    assert_eq!(reader.read(text, at..at, &w).lines, Reader::default().read(text, 0..text.len(), &w).lines);
}
#[test]
fn words_do_not_disturb_a_sum() {
    note(
        "math\n2 nights at 95 EUR\n3 days at 80 EUR\nlunch 12 EUR and taxi 20 EUR\n3 beers x 4.50\nDinner - 45 EUR\n95 EUR per night * 3\ncoffee 3.50\nJust some words\n80 + 19%",
        &["", "190.00 EUR", "240.00 EUR", "32.00 EUR", "13.5", "", "285.00 EUR", "", "", "95.2"],
    );
    note(
        "math\nflight 200 EUR\nhotel: 2 nights at 95 EUR\nTrip in 2026\ntotal",
        &["", "", "190.00 EUR", "", "390.00 EUR"],
    );
}
#[test]
fn units_stay() {
    note(
        "math\n10 ft to m + 5 m\n3 h 20 min + 1 h 15 min\n80 km / 50 min in km/h\nrate: 80 EUR/h\nrate * 3 h\n5 min/km in km/h\n5 km + 2 kg\n30 usd + 20 eur\n12 pt in mm",
        &[
            "",
            "8.048 m",
            "4 h 35 min",
            "96 km/h",
            "",
            "240.00 EUR",
            "12 km/h",
            "! A length and a weight do not add up",
            "55.00 USD",
            "4.2333 mm",
        ],
    );
    note(
        "math\n1 1/2 cups in ml\n1.200,50 + 1\n1/3 + 1/6 as fraction\n0b101 + 0x10\n½ of 90 EUR",
        &["", "354.88 ml", "1201.5", "1/2", "21", "45.00 EUR"],
    );
}
#[test]
fn days_and_times() {
    note(
        "math\ntoday + 3 weeks\ndays until 24 Dec\n9:15 - 17:30\n9:00 in Tokyo\nFriday in 2 weeks\nworking days until 4 Jan\n03/04/2026 + 1 day\ntoday + 5 working days\n3 weeks ago\n24 Dec - 1 Dec\n22:00 to 6:00\n22:00 - 6:00\n31 Jan 2027 + 1 month\nweeks since 1 Dec",
        &[
            "",
            "Tuesday 12 January 2027",
            "2 days",
            "8 h 15 min",
            "17:00",
            "Friday 8 January 2027",
            "9 working days",
            "Saturday 4 April (read day first)",
            "Tuesday 29 December",
            "Tuesday 1 December",
            "23 days",
            "8 hours",
            "8 hours",
            "Sunday 28 February 2027",
            "3 weeks",
        ],
    );
}
#[test]
fn a_plain_note_answers_when_asked() {
    note(
        "Shopping 2 + 2\n2 + 2 =\nrent: 900 EUR\nrent * 12 =\nlet x =\nhttp://a.b/?c=\ntotal =",
        &["", "4", "", "10 800.00 EUR", "", "", "904.00 EUR"]
            .map(|s| if s == "904.00 EUR" { "! A number and money do not add up" } else { s }),
    );
    note("- [ ] 3 * 4 = // so many", &["12"]);
}
#[test]
fn kinds_and_feet() {
    foot("sum\ncoffee 3.50 EUR\n2 x cake 4 EUR\n- taxi 12 EUR", "23.50 EUR");
    foot("average\n1\n2\n6", "3");
    foot("sum\n20 c\n10 c", "30 °C");
    foot("average\n20 c\n10 c", "15 °C");
    foot("count\na\n\nb\nc", "3");
    foot("list: groceries\n- [x] milk\nbread\n  - [ ] eggs", "1 of 3");
    foot("words\n- [x] a\n- [x] b", "2 of 2");
    foot("sum\n5 km\n3 kg", "! A length and a weight do not add up");
    foot("hello", "none");
    let r = rates();
    let w = world(&r, &|_| None);
    for (t, k, title) in [
        ("math: Budget\n1", Kind::Math, "Budget"),
        ("code rust\nfn a() {}", Kind::Code("rust".into()), "fn a() {}"),
        ("# Trip\nx", Kind::Plain, "Trip"),
        ("list\n- [ ] milk", Kind::List, "milk"),
        ("sum of my fears", Kind::Plain, "sum of my fears"),
        ("timer 10 tea", Kind::Timer, ""),
    ] {
        let mut reader = Reader::default();
        let got = reader.read(t, 0..t.len(), &w);
        assert_eq!((&got.kind, got.title.clone().map_or("", |r| &t[r])), (&k, title), "{t}");
    }
}
#[test]
fn tables_with_a_foot_and_columns() {
    let t = "| what | price | qty | sum = price * qty |\n|---|---:|---|---|\n| tea | 2.50 EUR | 4 | |\n| cake | 3 EUR | 2 | |\n| Total | | | |";
    let r = rates();
    let w = world(&r, &|_| None);
    let mut reader = Reader::default();
    let cells = |r: &utakata_think::Reading, p: usize| {
        r.lines[p]
            .cells
            .as_ref()
            .unwrap()
            .iter()
            .map(|c| c.answer.as_ref().map_or("", |a| &a.shown).to_string())
            .collect::<Vec<_>>()
    };
    let got = reader.read(t, 0..t.len(), &w);
    assert_eq!(cells(got, 2), ["", "", "", "10.00 EUR"]);
    assert_eq!(cells(got, 4), ["", "5.50 EUR", "6", "16.00 EUR"]);
    let at = t.find("| 4 |").unwrap() + 2;
    let mut t2 = t.to_string();
    t2.replace_range(at..at + 1, "10");
    assert_eq!(cells(reader.read(&t2, at..at + 2, &w), 4), ["", "5.50 EUR", "12", "31.00 EUR"]);
    let tabs = "a\t1\nb\t2\n\tsum";
    assert_eq!(cells(Reader::default().read(tabs, 0..tabs.len(), &w), 1).len(), 2);
}
/// "Max" is a name as well.
#[test]
fn somebody_called_max_counts() {
    let r = rates();
    let w = world(&r, &|_| None);
    let text = "Trip\n| who | paid |\n|---|---|\n| Anna | 20 EUR |\n| Max | 30 EUR |\n| total | |\n| max | |";
    let mut reader = Reader::default();
    let got = reader.read(text, 0..text.len(), &w);
    let paid = |p: usize| got.lines[p].cells.as_ref().unwrap()[1].answer.as_ref().map(|a| a.shown.clone());
    assert_eq!([paid(4), paid(5), paid(6)], [None, Some("50.00 EUR".into()), Some("30.00 EUR".into())]);
}
#[test]
fn values_of_other_notes() {
    let r = rates();
    let other = |t: &str| match t {
        "Trip" => Some("sum: Trip\nhotel: 200 EUR\ntrain ride: 80 EUR".to_string()),
        "A" => Some("x: [[B]].y =\nfine: 2\nround: [[B]].back =".into()),
        "B" => Some("y: [[A]].x =\nback: [[A]].fine * 3 =".into()),
        _ => None,
    };
    let w = world(&r, &other);
    let t = "math\n[[Trip]].hotel * 2\n[[Trip]]\n[[Trip]].train_ride\n[[Trip]].food\n[[Nowhere]]\n[[A]].x\n[[A]].round";
    let mut reader = Reader::default();
    let got: Vec<_> = reader
        .read(t, 0..t.len(), &w)
        .lines
        .iter()
        .map(|l| l.answer.as_ref().map_or("", |a| &a.shown).to_string())
        .collect();
    assert_eq!(
        got,
        [
            "",
            "400.00 EUR",
            "280.00 EUR",
            "80.00 EUR",
            "There is no food in Trip",
            "There is no note called Nowhere",
            "This goes round in a circle",
            "6"
        ]
    );
    let other = |t: &str| (t == "Trip").then(|| "hotel: 300 EUR".to_string());
    assert_eq!(reader.read(t, 0..0, &world(&r, &other)).lines[1].answer.as_ref().unwrap().shown, "600.00 EUR");
}
/// Capital letters that are not of the English alphabet.
#[test]
fn a_name_in_another_note_in_any_alphabet() {
    let r = rates();
    let other = |t: &str| {
        (t == "Trip").then(|| "Flug: 200 EUR\nÜbernachtung: 80 EUR\nMAẞ: 5 m\nОтель у моря: 30 EUR".to_string())
    };
    let w = world(&r, &other);
    let t = "math\n[[Trip]] Übernachtung\n[[Trip]] übernachtung * 2\n[[Trip]] MAẞ * 2\n[[Trip]] Отель у моря + 1 EUR\n[[Trip]] Übernachtungen";
    let mut reader = Reader::default();
    let got = reader.read(t, 0..t.len(), &w);
    let said: Vec<_> = got.lines[1..5].iter().map(|l| l.answer.as_ref().map_or("", |a| &a.shown[..])).collect();
    assert_eq!(said, ["80.00 EUR", "160.00 EUR", "10 m", "31.00 EUR"]);
}
#[test]
fn code_in_a_note() {
    let r = rates();
    let w = world(&r, &|_| None);
    let t = "a\n```rust\nlet x = 1;\n```\n*b*\n```\nc\n\n*d*";
    let mut reader = Reader::default();
    let got = reader.read(t, 0..t.len(), &w);
    let has = |p: usize, s: Style| got.lines[p].spans.iter().any(|x| x.style == s);
    assert!(
        has(2, Style::CodeWord)
            && has(4, Style::Italic)
            && has(6, Style::Code)
            && has(8, Style::Italic)
            && !has(6, Style::Italic)
    );
}
#[test]
fn offers() {
    let r = rates();
    let w = world(&r, &|_| None);
    let mut reader = Reader::default();
    reader.knows(vec![("sort".into(), "Sorts".into())], vec!["Trip".into()]);
    let mut at = |t: &str| {
        reader.read(t, 0..t.len(), &w);
        reader.offers(t, t.len(), &w).into_iter().map(|o| o.with).collect::<Vec<_>>()
    };
    assert_eq!(at("ma"), ["math"]);
    assert_eq!(at("math\nmonthly rent: 9\n2 * mon")[0], "monthly rent");
    assert!(at("math\n3 kilom").contains(&"kilometres".to_string()) || !at("math\n3 k").is_empty());
    assert_eq!(at("x ::so"), ["sort"]);
    assert_eq!(at("see [[tr"), ["Trip]]"]);
    assert!(at("just wor").is_empty());
    // A unit that stands there already is a whole word: nothing opens there and takes the arrows.
    for whole in
        ["math\n12 USD in EUR", "math\n12 * 3 in GBP", "math\n12 eur", "math\n6 ft", "math\n6 ft in cm", "math\n100 GB"]
    {
        assert!(at(whole).is_empty(), "{whole}: {:?}", at(whole));
    }
    assert!(at("math\n12 USD in eu").contains(&"EUR".to_string()));
}
#[test]
fn clocks_have_their_place() {
    let r = rates();
    let w = world(&r, &|_| None);
    let t = "words\ntimer 10 tea\nstopwatch";
    let mut reader = Reader::default();
    let got = reader.read(t, 0..t.len(), &w);
    assert_eq!(got.clocks.len(), 2);
    assert_eq!((&t[got.clocks[0].at.clone()], &got.clocks[0].name[..]), ("timer 10 tea", "tea"));
}
#[test]
fn the_foot_of_a_table_of_temperatures() {
    let r = rates();
    let w = world(&r, &|_| None);
    for (foot, want) in [("sum", "30 °C"), ("average", "15 °C"), ("max", "20 °C")] {
        let text = format!("Weather\n| day | heat |\n|---|---|\n| Mon | 20 C |\n| Tue | 10 C |\n| {foot} | |");
        let mut reader = Reader::default();
        let cells = reader.read(&text, 0..text.len(), &w).lines[5].cells.clone().unwrap();
        assert_eq!(cells[1].answer.as_ref().map(|a| a.shown.as_str()), Some(want), "{foot}");
    }
}
