//! The other way round: which number leads to an answer somebody asks for.
use super::{Grip, What, grips};
use crate::{Answer, Reader, Style, World, calc, dates, say, ways::First};
use std::ops::Range;

/// A change of one number that leads to the wanted answer.
#[derive(Clone, Debug, PartialEq)]
pub struct Way {
    /// Where the number is in the note, what stands there, and what has to.
    pub at: Range<usize>,
    pub was: String,
    pub to: String,
    pub line: usize,
    /// The name it has in the note, if it has one.
    pub name: Option<String>,
    /// The answer that comes out, and whether it is the wanted one or only the nearest.
    pub gives: String,
    pub exact: bool,
}
/// How many numbers of a long note are tried, those nearest to the answer first.
const TRIED: usize = 300;
/// How many ways are given at most.
const WAYS: usize = 6;

/// An answer as one number: an amount in its own unit, a day, or a second of the day.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Size {
    Amount(f64),
    Day(f64),
    Time(f64),
}
impl Size {
    fn of(plain: &str, today: i64) -> Option<Size> {
        if let Ok(n) = plain.parse::<f64>() {
            return n.is_finite().then_some(Size::Amount(n));
        }
        if let Some((n, t)) = dates::time(plain)
            && n == plain.len()
        {
            return Some(Size::Time(t as f64));
        }
        dates::read(plain, today, First::Day)
            .filter(|(n, d)| *n == plain.len() && d.second.is_none())
            .map(|(_, d)| Size::Day(d.n as f64))
    }
    fn n(self) -> f64 {
        match self {
            Size::Amount(n) | Size::Day(n) | Size::Time(n) => n,
        }
    }
    fn like(self, other: Size) -> bool {
        std::mem::discriminant(&self) == std::mem::discriminant(&other)
    }
}

/// The answer somebody asks for, in the form of the one that is there: "1500" for "965.00 EUR",
/// "2 h" for "45 min".
fn wanted(goal: &str, now: &Answer, w: &World) -> Option<Size> {
    let today = calc::today(w);
    let is = Size::of(&now.plain, today)?;
    let goal = goal.trim();
    let got = |text: &str| say::solved(text, None, w).filter(|s| s.good);
    if !matches!(is, Size::Amount(_)) {
        return Size::of(&got(goal)?.plain, today).filter(|g| g.like(is));
    }
    // What follows the first number of the answer: " EUR", " h 40 min", "%".
    let first = grip_text(&now.shown, w)?;
    let tail = now.shown[first.end..].trim();
    let number = goal.trim_end_matches('%').trim_end();
    let bare = got(number).filter(|s| s.unit.is_empty()).and_then(|s| s.plain.parse::<f64>().ok());
    let shown: f64 = got(&now.shown[first])?.plain.parse().ok()?;
    let near = |a: f64, b: f64| (a - b).abs() <= 6e-4 * b.abs().max(1.0);
    // "15%" can be the number 0.15 or the number 15.
    if tail == "%" {
        return Some(Size::Amount(bare? * if shown == 0.0 { 0.01 } else { is.n() / shown }));
    }
    if goal.ends_with('%') {
        return None;
    }
    // Without a unit it has the one that is there. "2 h 40 min" is not what the engine keeps.
    if let Some(n) = bare
        && near(shown, is.n())
        && !tail.contains(|c: char| c.is_ascii_digit())
    {
        return Some(Size::Amount(n));
    }
    let goal = if bare.is_some() {
        format!("{goal} {}", tail.split_whitespace().next().unwrap_or(""))
    } else {
        goal.to_string()
    };
    // The unit in which the engine keeps the answer is the one in which both forms are the same.
    let own = [tail, "min", "h", "s", "days", "weeks", "months", "years"];
    own.into_iter().filter(|u| !u.is_empty()).find_map(|u| {
        let read = |t: &str| got(&format!("{t} in {u}"))?.plain.parse::<f64>().ok();
        read(&now.shown).filter(|n| near(*n, is.n()))?;
        read(&goal).map(Size::Amount)
    })
}
fn grip_text(shown: &str, w: &World) -> Option<Range<usize>> {
    Grip::alone(shown, w).map(|g| g.at)
}

/// A copy of the note in which one number is replaced again and again.
struct Trial<'a> {
    text: String,
    reader: Reader,
    at: Range<usize>,
    line: usize,
    w: &'a World<'a>,
    today: i64,
}
impl Trial<'_> {
    fn put(&mut self, s: &str) {
        self.text.replace_range(self.at.clone(), s);
        self.at.end = self.at.start + s.len();
        self.reader.read(&self.text, self.at.clone(), self.w);
    }
    fn answer(&self) -> Option<&Answer> {
        self.reader.last().lines.get(self.line)?.answer.as_ref().filter(|a| a.good)
    }
    fn with(&mut self, s: &str) -> Option<Size> {
        self.put(s);
        Size::of(&self.answer()?.plain, self.today)
    }
}

impl Grip {
    fn value(&self) -> (f64, u32) {
        match &self.what {
            What::Number { n, places, .. } => (*n as f64 / 10f64.powi(*places as i32), *places),
            What::Day { n, .. } => (*n as f64, 0),
            What::Time(s) => (*s as f64, 0),
        }
    }
    fn valued(&self, x: f64, places: u32) -> Option<String> {
        let n = (x * 10f64.powi(places as i32)).round();
        let fits = match &self.what {
            What::Number { .. } => n.abs() < 1e15 && (self.below || n >= 0.0),
            What::Day { .. } => (-25_567.0..47_847.0).contains(&n),
            What::Time(_) => (0.0..86_400.0).contains(&n),
        };
        fits.then(|| self.with(n as i128, places))
    }
    /// The value for which the answer is `goal`: first along a straight line, which most sums are, and if that leads nowhere between two values with the goal between them.
    fn aim(&self, t: &mut Trial, goal: Size, near: f64) -> Option<f64> {
        let (x0, _) = self.value();
        let fine = if matches!(self.what, What::Number { .. }) { 9 } else { 0 };
        let mut f = |x: f64| {
            let s = self.valued(x, fine)?;
            t.with(&s).filter(|y| y.like(goal)).map(|y| y.n() - goal.n())
        };
        let (mut a, mut ya) = (x0, f(x0)?);
        let far = match self.what {
            What::Number { .. } if x0 == 0.0 => 100.0,
            What::Number { .. } => x0 * 0.5,
            What::Day { .. } => 28.0,
            What::Time(_) => 3600.0,
        };
        let (mut b, mut yb) =
            [x0 + far, x0 - far].into_iter().find_map(|x| f(x).filter(|y| *y != ya).map(|y| (x, y)))?;
        // Where it is a straight line and that leads out of what the number can be, nothing else will do.
        let mid = f((a + b) / 2.0);
        let straight = mid.is_some_and(|y| (y - (ya + yb) / 2.0).abs() <= near.max(1e-9) * 2.0);
        for _ in 0..24 {
            if yb.abs() <= near {
                return Some(b);
            }
            if ya == yb {
                break;
            }
            let c = b - yb * (b - a) / (yb - ya);
            let Some(yc) = f(c) else {
                if straight {
                    return None;
                }
                break;
            };
            (a, ya, b, yb) = (b, yb, c, yc);
        }
        let (mut low, mut high): (Option<f64>, Option<f64>) = (None, None);
        for k in -24..=24 {
            let x = match self.what {
                What::Number { .. } => (if x0 == 0.0 { 1.0 } else { x0 }) * 1.7f64.powi(k),
                What::Day { .. } => x0 + k as f64 * 90.0,
                What::Time(_) => (k + 24) as f64 * 1799.0,
            };
            match f(x) {
                Some(y) if y.abs() <= near => return Some(x),
                Some(y) if y < 0.0 => low = Some(x),
                Some(_) => high = Some(x),
                None => {
                    (low, high) = (None, None);
                }
            }
            if low.is_some() && high.is_some() {
                break;
            }
        }
        let (mut low, mut high) = (low?, high?);
        for _ in 0..70 {
            let m = (low + high) / 2.0;
            let y = f(m)?;
            if y.abs() <= near {
                return Some(m);
            }
            if y < 0.0 {
                low = m;
            } else {
                high = m;
            }
        }
        Some((low + high) / 2.0)
    }
}

/// The numbers that lead to `goal` as the answer of this line when one of them is changed, the
/// likeliest first. `only`: no other than the one that begins there. An error says what is wrong
/// in words.
pub fn seek(text: &str, line: usize, goal: &str, only: Option<usize>, w: &World) -> Result<Vec<Way>, String> {
    search(text, line, goal, only, None, w)
}
/// The number that begins at `only`, for an answer that is dragged so many steps from the one in
/// `text`. It gets no more decimals than such a step needs, so that it stays a tidy number.
pub fn pull(text: &str, line: usize, steps: i64, only: usize, w: &World) -> Option<Way> {
    let mut reader = Reader::default();
    let now = reader.read(text, 0..text.len(), w).lines.get(line)?.answer.clone().filter(|a| a.good)?;
    let of = |n: i64| {
        let goal = further(&now, n, w)?;
        let size = wanted(&goal, &now, w)?.n();
        Some((goal, size))
    };
    let ((goal, to), (_, from)) = (of(steps)?, of(steps - steps.signum())?);
    search(text, line, &goal, Some(only), Some((to - from).abs() * 0.6), w).ok()?.pop()
}
/// How a way ranks, the lowest first.
type Rank = (bool, bool, bool, bool, u32, u64);
/// `loose`: how far from the goal is near enough.
fn search(
    text: &str,
    line: usize,
    goal: &str,
    only: Option<usize>,
    loose: Option<f64>,
    w: &World,
) -> Result<Vec<Way>, String> {
    let mut reader = Reader::default();
    let read = reader.read(text, 0..text.len(), w);
    let now = read
        .lines
        .get(line)
        .and_then(|l| l.answer.clone())
        .filter(|a| a.good)
        .ok_or("There is no answer in this line")?;
    let today = calc::today(w);
    let is = Size::of(&now.plain, today).ok_or("This answer cannot be set")?;
    let goal = wanted(goal, &now, w).ok_or_else(|| format!("“{}” is no answer to this line", goal.trim()))?;
    // Money is worked out to the cent, and everything else to a few decimals.
    let cents = now.plain.split_once('.').is_some_and(|p| p.1.len() == 2);
    let near = match goal {
        Size::Amount(_) if cents => 0.0051,
        Size::Amount(n) => (n.abs() * 1e-4).clamp(1e-9, 6e-5),
        Size::Time(_) => 30.0,
        Size::Day(_) => 0.0,
    };
    if (goal.n() - is.n()).abs() <= near {
        return Ok(vec![]);
    }
    // Only a number in the same line or in one that has a name can matter, or else one that a sum of lines counts.
    let mut all: Vec<(usize, usize, Grip, Option<String>, usize, bool)> = vec![];
    for (i, l) in read.lines.iter().enumerate().filter(|(_, l)| l.cells.is_none()) {
        let Some(raw) = text.get(l.at.clone()) else { continue };
        let grips = grips(raw, &l.spans, w);
        let n = grips.len();
        let name = raw
            .split_once([':', '='])
            .filter(|(a, b)| {
                a.contains(char::is_alphabetic)
                    && !b.trim().is_empty()
                    && !(a.ends_with(|c: char| c.is_ascii_digit()) && b.starts_with(|c: char| c.is_ascii_digit()))
            })
            .map(|(a, _)| a.trim_matches([' ', '\t', '-', '*', '+', '_']).to_string());
        // "rent: 900 EUR" names the 900, but "yearly: rent * 12" does not name the 12.
        let from = raw.find([':', '=']).unwrap_or(0);
        let sum = l.spans.iter().any(|s| {
            s.at.start > from
                && (s.style == Style::Name
                    || s.style == Style::Sign && !matches!(&raw[s.at.clone()], "%" | "=" | "-" | "−"))
        });
        let own = n == 1 && name.is_some() && !sum;
        all.extend(grips.into_iter().map(|g| (i, l.at.start, g, name.clone(), n, own)));
    }
    all.retain(|c| only.is_none_or(|at| c.1 + c.2.at.start == at));
    all.sort_by_key(|c| (c.3.is_none() && c.0 != line, c.0.abs_diff(line)));
    all.truncate(TRIED);
    let mut t = Trial { text: text.into(), reader, at: 0..0, line, w, today };
    let mut ways: Vec<(Rank, Way)> = vec![];
    for (i, start, g, name, n, own) in all {
        t.at = start + g.at.start..start + g.at.end;
        let x = g.aim(&mut t, goal, near);
        let (x0, places) = g.value();
        let mut best: Option<(bool, u32, String, String)> = None;
        // An amount that becomes a million times as large is no answer to anything.
        if let Some(x) =
            x.filter(|x| x.is_finite() && (!matches!(g.what, What::Number { .. }) || x0 == 0.0 || (x / x0).abs() < 1e6))
        {
            // As few decimals as will do. A price keeps its cents.
            let from = if g.money { places.min(2) } else { 0 };
            let most = match g.what {
                What::Number { .. } => {
                    if g.money {
                        2
                    } else {
                        6
                    }
                }
                _ => 0,
            };
            for p in from..=most.max(from) {
                let Some(s) = g.valued(x, p) else { break };
                let Some(y) = t.with(&s) else { continue };
                let exact = y.like(goal) && (y.n() - goal.n()).abs() <= loose.unwrap_or(near).max(near);
                if exact || p == most.max(from) {
                    best = t.answer().map(|a| (exact, p, s.clone(), a.shown.clone()));
                }
                if exact {
                    break;
                }
            }
        }
        t.put(&g.text);
        let Some((exact, p, to, gives)) = best.filter(|b| loose.is_some() || b.2 != g.text) else { continue };
        let change = match g.what {
            What::Number { .. } if x0 != 0.0 => (x.unwrap_or(x0) / x0).abs().max(1e-9).ln().abs(),
            _ => 0.0,
        };
        let rough = if g.money { 0 } else { p.saturating_sub(places.max(2)) };
        let at = start + g.at.start..start + g.at.end;
        // First what has a name of its own, then what is right and simple, and then the numbers somebody would think of.
        let likely = g.money || n == 1 && name.is_some();
        ways.push((
            (!own, !exact || rough > 0, !likely, !exact, rough, (change * 1e6) as u64),
            Way { at, was: g.text, to, line: i, name, gives, exact },
        ));
    }
    ways.sort_by_key(|w| w.0);
    // What comes only near, or takes a number such as 16.66667, is worth a word if nothing else is there.
    let Some(best) = ways.iter().map(|w| (w.0.1, w.0.2)).min() else { return Ok(vec![]) };
    Ok(ways
        .into_iter()
        .filter(|w| !w.0.0 || w.0.1 == best.0 && (!best.0 || w.0.2 == best.1))
        .map(|w| w.1)
        .take(WAYS)
        .collect())
}
/// The answer that is so many steps away from this one, to ask `seek` for.
pub fn further(answer: &Answer, steps: i64, w: &World) -> Option<String> {
    let g = Grip::alone(&answer.shown, w)?;
    let rest = &answer.shown[g.at.end..];
    // "2 h 40 min" goes by five minutes.
    if rest.contains(|c: char| c.is_ascii_digit()) && matches!(g.what, What::Number { .. }) {
        let all: f64 = say::solved(&format!("{} in min", answer.shown), None, w)?.plain.parse().ok()?;
        return Some(format!("{} min", ((all / 5.0).round() as i64 + steps).max(0) * 5));
    }
    // Cents only matter in small amounts.
    let (x, places) = g.value();
    let g = if places > 0 && x.abs() >= 100.0 && g.money {
        Grip::alone(&format!("{}{rest}", g.valued(x, 0)?), w)?
    } else {
        g
    };
    let to = g.moved(g.room(steps));
    Some(if matches!(g.what, What::Number { .. }) { format!("{to}{rest}") } else { to })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Reader, Ways};
    use std::collections::HashMap;
    /// Every way to the goal as "name was → to", for the line that ends in "|".
    fn ways(note: &str, goal: &str) -> Vec<String> {
        let rates = [("USD".to_string(), 1.25), ("GBP".to_string(), 0.8)].into();
        let w = World {
            now: 1_797_941_100_000,
            offset: 3600,
            ahead: None,
            rates: &rates,
            other: &|_| None,
            words: &[],
            ways: Ways::default(),
        };
        let text = format!("math\n{}", note.replace('|', ""));
        let line = 1 + note[..note.find('|').unwrap()].matches('\n').count();
        match seek(&text, line, goal, None, &w) {
            Ok(all) => all
                .into_iter()
                .map(|v| {
                    assert_eq!(&text[v.at.clone()], v.was);
                    // What it promises is what the note says then.
                    let mut then = text.clone();
                    then.replace_range(v.at.clone(), &v.to);
                    assert_eq!(
                        Reader::default().read(&then, 0..then.len(), &w).lines[line].answer.as_ref().unwrap().shown,
                        v.gives
                    );
                    format!(
                        "{}{} → {}{}",
                        v.name.map_or(String::new(), |n| n + " "),
                        v.was,
                        v.to,
                        if v.exact { "" } else { " ~" }
                    )
                })
                .collect(),
            Err(e) => vec![e],
        }
    }
    #[test]
    fn the_number_behind_an_answer() {
        for (note, goal, is) in [
            ("rent: 900 EUR\nrent * 12|", "15000 EUR", vec!["rent 900 → 1250"]),
            ("rent: 900 EUR\npower: 65 EUR\nrent + power|", "1500", vec!["rent 900 → 1435", "power 65 → 600"]),
            ("rent: 900 EUR\nfood: 300 EUR\nrent in USD|", "1500", vec!["rent 900 → 1200"]),
            ("3 nights at 95 EUR|", "300", vec!["95 → 100"]),
            ("days until 24 Jan|", "40", vec!["24 Jan → 31 Jan"]),
            ("80 EUR + 19%|", "100", vec!["80 → 84.03", "19 → 25"]),
            ("20% off 80 EUR|", "60 EUR", vec!["80 → 75", "20 → 25"]),
            ("9:30 + 3 h|", "13:00", vec!["9:30 → 10:00", "3 → 3.5"]),
            ("90 min * 2|", "240", vec!["90 → 120"]),
            ("1 h 20 min * 2|", "4", vec!["2 → 3", "20 → 60"]),
            ("90 min * 2|", "4 h", vec!["90 → 120"]),
            ("side: 3 m\nside * side|", "25", vec!["side 3 → 5"]),
            ("1000 / 8|", "250", vec!["8 → 4", "1000 → 2000"]),
            ("30 / 120 as %|", "50", vec!["30 → 60", "120 → 60"]),
            ("900 EUR * 2|\nend of the month + 1 day", "2000", vec!["900 → 1000"]),
            ("12 EUR\n30 EUR\n8 EUR\ntotal|", "60", vec!["8 → 18", "30 → 40", "12 → 22"]),
        ] {
            let mut got = ways(note, goal);
            let mut is: Vec<String> = is.into_iter().map(String::from).collect();
            assert_eq!(got.first().map(|g| is.contains(g)), Some(true), "{note} = {goal}: {got:?}");
            got.sort();
            is.sort();
            assert_eq!(got, is, "{note} = {goal}");
        }
    }
    #[test]
    fn a_number_with_a_name_comes_before_one_in_the_formula() {
        for (note, goal, is) in [
            // 12.08 comes out even and the rent does not, but it is the rent that is meant.
            ("rent: 1250 EUR\nrent * 12|", "15100", vec!["rent 1250 → 1258.33 ~", "12 → 12.08"]),
            // That the sum has a name gives none to its 12.
            ("rent: 1250 EUR\nyearly: rent * 12|", "15100", vec!["rent 1250 → 1258.33 ~", "yearly 12 → 12.08"]),
            (
                "rent: 1250 EUR\nyearly: rent * 12\nyearly / 2|",
                "7550",
                vec!["rent 1250 → 1258.33 ~", "yearly 12 → 12.08"],
            ),
            ("share: 20%\nshare of 80 EUR|", "20", vec!["share 20 → 25", "80 → 100"]),
            ("rent: 900 EUR =\nrent * 12|", "10872", vec!["rent 900 → 906", "12 → 12.08"]),
        ] {
            let got = ways(note, goal);
            assert_eq!(got[0], is[0], "{note} = {goal}: {got:?}");
            assert!(got.contains(&is[is.len() - 1].to_string()), "{note} = {goal}: {got:?}");
        }
        // In somebody else's currency the line of the rent has an answer too, or says that there are no rates.
        for rates in [HashMap::new(), [("USD".to_string(), 1.25)].into()] {
            let w = World {
                now: 1_797_941_100_000,
                offset: 3600,
                ahead: None,
                rates: &rates,
                other: &|_| None,
                words: &[],
                ways: Ways { money: Some("USD"), ..Ways::default() },
            };
            let text = "math\nrent: 1250 EUR\nrent * 12";
            assert!(Reader::default().read(text, 0..text.len(), &w).lines[1].answer.is_some());
            let got = seek(text, 2, "15100 EUR", None, &w).unwrap();
            assert_eq!(got[0].name.as_deref(), Some("rent"), "{got:?}");
        }
    }
    #[test]
    fn answers_no_number_leads_to() {
        assert_eq!(ways("rent: 900 EUR\nrent * 12|", "-5"), Vec::<String>::new());
        assert_eq!(ways("4 * 4|", "16"), Vec::<String>::new());
        assert_eq!(ways("rent: 900 EUR\nrent * 12|", "blue"), ["“blue” is no answer to this line"]);
        assert_eq!(ways("rent: 900 EUR\nrent * 12|", "3 km"), ["“3 km” is no answer to this line"]);
        assert_eq!(ways("Dear all|", "3"), ["There is no answer in this line"]);
        assert_eq!(ways("255 in hex|", "3"), ["This answer cannot be set"]);
        // Only near, as there is no half cent.
        assert_eq!(ways("0.10 EUR * 30|", "3.10"), ["30 → 31"]);
        // The rent, and not 12.22222 months.
        assert_eq!(ways("rent: 900 EUR\nrent * 12|", "11000"), ["rent 900 → 916.67 ~"]);
    }
    #[test]
    fn an_answer_that_is_dragged_leaves_tidy_numbers() {
        let rates = [("JPY".to_string(), 160.0)].into();
        let w = World {
            now: 1_797_941_100_000,
            offset: 3600,
            ahead: None,
            rates: &rates,
            other: &|_| None,
            words: &[],
            ways: Ways::default(),
        };
        for (note, line, only, n, is) in [
            ("math\nrent: 900 EUR\nrent * 12", 2, 11, 1, "908"),
            ("math\nrent: 900 EUR\nrent * 12", 2, 11, 12, "1000"),
            ("math\nrent: 900 EUR\nrent * 12", 2, 11, -500, "0"),
            ("math\n80 EUR + 19%", 1, 5, 20, "81.7"),
            ("math\n1 EUR in JPY", 1, 5, 1, "1.1"),
            ("math\ndays until 24 Jan", 1, 16, 3, "27 Jan"),
            ("math\n9:30 + 3 h", 1, 5, 2, "10:00"),
            ("math\n1 h 20 min * 2", 1, 9, 2, "25"),
        ] {
            assert_eq!(pull(note, line, n, only, &w).map(|v| v.to).as_deref(), Some(is), "{note} by {n}");
        }
    }
    #[test]
    fn steps_of_an_answer() {
        let rates = HashMap::new();
        let w = World {
            now: 1_797_941_100_000,
            offset: 3600,
            ahead: None,
            rates: &rates,
            other: &|_| None,
            words: &[],
            ways: Ways::default(),
        };
        for (shown, n, is) in [
            ("10\u{2009}800.00 EUR", 1, "10\u{2009}900 EUR"),
            ("313.33 EUR", -1, "312 EUR"),
            ("33 days", 2, "35 days"),
            ("2 h 40 min", 1, "165 min"),
            ("12:30", 1, "12:45"),
            ("25%", -1, "24%"),
            ("4.50 EUR", 1, "4.60 EUR"),
        ] {
            assert_eq!(
                further(&Answer { shown: shown.into(), plain: String::new(), good: true }, n, &w).as_deref(),
                Some(is),
                "{shown}"
            );
        }
    }
}
