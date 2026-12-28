//! Runs every example in WORDS.md. A failure shows the number of the line and what utakata says,
//! for comparison.
use std::collections::HashMap;
use utakata_think::{ClockKind, Digits, First, Reader, Style, Ways, World};

/// "typed → said"; an example without an arrow gets no answer.
fn example(l: &str) -> (&str, &str) {
    l.split_once('→').map_or((l.trim_end(), ""), |(a, b)| (a.trim_end(), b.trim()))
}
fn answer(a: Option<&utakata_think::Answer>) -> String {
    a.map_or(String::new(), |a| a.shown.replace(['\u{2009}', '\u{a0}'], " "))
}

fn style(s: &Style) -> Option<&'static str> {
    Some(match s {
        Style::Heading(_) => "heading",
        Style::Bold => "bold",
        Style::Italic => "italic",
        Style::Struck => "struck",
        Style::Underlined => "underlined",
        Style::Aside | Style::CodeAside => "aside",
        Style::Link(_) => "link",
        Style::Code => "code",
        Style::CodeWord => "word",
        Style::CodeText => "text",
        Style::CodeNumber => "number",
        Style::CodeKind => "kind",
        Style::CodeCall => "call",
        _ => return None,
    })
}
fn styles(line: &str, spans: &[utakata_think::Span], skip: &[&str]) -> String {
    spans
        .iter()
        .filter_map(|s| {
            style(&s.style).filter(|n| !skip.contains(n)).map(|n| format!("{n}: {}", line[s.at.clone()].trim()))
        })
        .collect::<Vec<_>>()
        .join(", ")
}
fn long(s: u64) -> String {
    [(3600, "h"), (60, "min"), (1, "s")]
        .iter()
        .scan(s, |left, (k, n)| {
            let v = *left / k;
            *left %= k;
            Some((v, n))
        })
        .filter(|v| v.0 > 0)
        .map(|(v, n)| format!("{v} {n}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The ways that the settings of these names give.
fn ways(set: &str) -> Ways {
    let mut w = Ways::default();
    for s in set.split(", ").filter(|s| !s.is_empty()) {
        match s.split_once(' ').unwrap_or((s, "")) {
            ("currency", m) => w.money = utakata_think::money(m),
            ("currency_sign", _) => w.sign = true,
            ("numbers", n) => {
                w.digits = match n {
                    "12,345.67" => Digits::Comma,
                    "12.345,67" => Digits::Point,
                    "12 345,67" => Digits::SpaceComma,
                    _ => Digits::Tick,
                }
            }
            ("decimals", n) => w.places = n.parse().ok(),
            ("units", _) => w.imperial = true,
            ("order", o) => w.first = if o == "month" { First::Month } else { First::Year },
            ("clock", _) => w.half_day = true,
            _ => panic!("no such setting: {s}"),
        }
    }
    w
}

#[test]
fn every_example_is_true() {
    let rates: HashMap<String, f64> =
        [("EUR", 1.), ("USD", 1.25), ("JPY", 160.), ("GBP", 0.8)].map(|(k, v)| (k.to_string(), v)).into();
    let other = |t: &str| (t == "Trip").then(|| "hotel: 200 EUR\ntrain ride: 80 EUR".to_string());
    let w = World {
        now: 1_797_941_100_000,
        offset: 3600,
        ahead: None,
        rates: &rates,
        other: &other,
        words: &[],
        ways: Default::default(),
    };
    let doc = include_str!("../WORDS.md");
    let lines: Vec<&str> = doc.lines().collect();
    let (mut wrong, mut ran) = (vec![], 0);
    let mut at = 0;
    while at < lines.len() {
        let Some(what) = lines[at].strip_prefix("```").filter(|w| !w.is_empty()) else {
            at += 1;
            continue;
        };
        // "utakata, currency GBP, clock 12": with these settings.
        let (what, set) = what.split_once(", ").unwrap_or((what, ""));
        let w = World { ways: ways(set), ..w };
        let from = at + 1;
        let to = (from..lines.len()).find(|i| lines[*i] == "```").expect("a block ends");
        let block: Vec<(&str, &str)> = lines[from..to].iter().map(|l| example(l)).collect();
        let typed: Vec<&str> = block.iter().map(|b| b.0).filter(|l| *l != "the foot").collect();
        let text = typed.join("\n");
        let mut r = Reader::default();
        r.knows(vec![("sort".into(), "Sorts the lines".into())], vec!["Trip".into()]);
        for (i, (line, want)) in block.iter().enumerate() {
            let got = match what {
                "utakata" => {
                    let got = r.read(&text, 0..text.len(), &w);
                    if *line == "the foot" {
                        answer(got.foot.as_ref())
                    } else {
                        let l = &got.lines[i];
                        l.cells.as_ref().map_or_else(
                            || answer(l.answer.as_ref()),
                            |c| {
                                c.iter()
                                    .filter(|c| c.answer.is_some())
                                    .map(|c| answer(c.answer.as_ref()))
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            },
                        )
                    }
                }
                "clocks" => {
                    let got = r.read(&text, 0..text.len(), &w);
                    got.clocks.iter().find(|c| c.at == got.lines[i].at).map_or(String::new(), |c| {
                        format!(
                            "{}: {}",
                            c.name,
                            match &c.what {
                                ClockKind::Down { seconds } => format!("{} down", long(*seconds)),
                                ClockKind::Until { at } => format!("in {}", long((at - w.now) / 1000)),
                                ClockKind::Up => "counts up".into(),
                                ClockKind::Rounds { work, rest, times } =>
                                    format!("{times} times {}, with {} between", long(*work), long(*rest)),
                            }
                        )
                    })
                }
                "marks" => styles(line, &r.read(line, 0..line.len(), &w).lines[0].spans, &[]),
                "code" => {
                    let (lang, code) = line.split_once(" | ").expect("a language");
                    let note = format!("code {lang}\n{code}");
                    styles(code, &r.read(&note, 0..note.len(), &w).lines[1].spans, &["code"])
                }
                "offers" => {
                    let all = typed[..=i].join("\n");
                    let end = all.len();
                    r.read(&all, 0..end, &w);
                    if i < 2 {
                        String::new()
                    } else {
                        r.offers(&all, end, &w).iter().take(3).map(|o| o.shown.clone()).collect::<Vec<_>>().join(", ")
                    }
                }
                _ => panic!("no such block: {what}"),
            };
            ran += 1;
            if got != *want {
                wrong.push(format!("@@{}\t{got}", from + i + 1));
            }
        }
        at = to + 1;
    }
    assert!(ran > 200, "only {ran} examples were found");
    assert!(wrong.is_empty(), "{} of {ran} are not so:\n{}", wrong.len(), wrong.join("\n"));
}
