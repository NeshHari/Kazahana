//! How an answer is written, and the answer to a single line.
use crate::{
    Answer, World,
    calc::{self, Around, Got, Out, Q, Shown, Stop, Val},
    dates,
    num::{self, How, Num, int},
    tok::Names,
    units::{LENGTH, MONEY, NONE, TIME, U, cents, units},
    ways::{First, Ways},
};
use num_traits::{Signed, ToPrimitive};
use std::sync::Arc;

/// An answer in its parts.
#[derive(Clone, Debug, PartialEq)]
pub struct Solved {
    pub shown: String,
    /// Only the number, as other programs write it.
    pub plain: String,
    pub unit: String,
    /// The same in another form: "5 ft 10.9 in".
    pub note: String,
    pub good: bool,
}
impl Solved {
    fn new(shown: String, plain: String, unit: &str) -> Solved {
        Solved { shown, plain, unit: unit.into(), note: String::new(), good: true }
    }
    pub fn answer(self) -> Answer {
        Answer { shown: self.shown, plain: self.plain, good: self.good }
    }
}
pub fn wrong(why: String) -> Solved {
    Solved { shown: why, plain: String::new(), unit: String::new(), note: String::new(), good: false }
}

/// "5 ft 10.9 in", "1 h 30 min", or empty if there is only one part.
fn parts(n: &Num, u: U, ways: &Ways) -> String {
    if u.dim == LENGTH && (u.one == "foot" || u.one == "yard") {
        let inches = num::round(&(n.abs() / Num::new(254.into(), 10000.into())), 1);
        let feet = (&inches / int(12)).floor();
        let rest = inches - &feet * int(12);
        if feet == int(0) || rest == int(0) {
            return String::new();
        }
        return format!(
            "{}{} ft {} in",
            if n.is_negative() { "-" } else { "" },
            num::places(&feet, 0),
            ways.pointed(&num::short(&rest, 1))
        );
    }
    if u.dim != TIME || u.size > int(86400) || n.abs() < int(60) {
        return String::new();
    }
    let Some(mut left) = num::round(&n.abs(), 0).to_i64().filter(|n| *n < 86400 * 100_000) else {
        return String::new();
    };
    let mut out = vec![];
    for (k, w) in [(86400, "d"), (3600, "h"), (60, "min"), (1, "s")] {
        if left / k > 0 {
            out.push(format!("{} {w}", left / k));
        }
        left %= k;
    }
    if out.len() < 2 {
        return String::new();
    }
    out.truncate(3);
    format!("{}{}", if n.is_negative() { "-" } else { "" }, out.join(" "))
}

fn quantity(q: &Q, bare: bool, one_line: bool, w: &World) -> Solved {
    let ways = &w.ways;
    let mut q = q;
    let turned;
    let whole = |q: &Q| q.n.numer().clone();
    if let Some(base) = match q.form {
        Some("hex") => Some((16, "0x")),
        Some("binary") => Some((2, "0b")),
        Some("octal") => Some((8, "0o")),
        _ => None,
    } {
        let s = whole(q).to_str_radix(base.0).to_uppercase();
        let shown = match s.strip_prefix('-') {
            Some(r) => format!("-{}{r}", base.1),
            None => format!("{}{s}", base.1),
        };
        return Solved::new(shown, s, q.form.unwrap_or(""));
    }
    if q.form == Some("fraction") && q.n.denom().bits() < 24 && !q.n.is_integer() {
        let s = q.n.to_string();
        return Solved::new(s.clone(), s, "");
    }
    if q.dim == NONE {
        if q.form == Some("%") {
            let n = &q.n * int(100);
            return Solved::new(num::seen(&n, ways) + "%", num::plain(&n, How::Sum), "%");
        }
        let p = num::plain(&q.n, How::Sum);
        return Solved::new(
            if q.share { num::seen(&(&q.n * int(100)), ways) + "%" } else { num::seen(&q.n, ways) },
            p,
            "",
        );
    }
    let mut unit = q.unit;
    let mut how = if bare || q.asked || unit.is_none() { How::Unit } else { How::Sum };
    // A single measure with nothing to work out is shown in the other system, metric or imperial,
    // or in the other currency.
    if one_line
        && bare
        && !q.asked
        && let Some(u) = unit
        && u.b.is_none()
        && let Some(a) = units().named(
            ways.money
                .filter(|m| u.a.code.is_some_and(|c| c != *m))
                .or((ways.imperial && u.a.one == "K").then_some("°F"))
                .unwrap_or(&u.a.also),
        )
    {
        match (u.a.code, a.code) {
            (Some(from), Some(to)) => match calc::rate(from, to, w) {
                Ok(r) => {
                    turned = Q { n: &q.n * r, code: Some(to), ..q.clone() };
                    q = &turned;
                    unit = Some(Shown { a, b: None });
                }
                // With a currency of their own the user waits for this, so says what is wrong;
                // otherwise it was an extra.
                Err(calc::Stop::Say(why)) if ways.money.is_some() => return wrong(why),
                Err(_) => {}
            },
            _ => unit = Some(Shown { a, b: None }),
        }
    }
    if unit.is_none() && q.dim == MONEY {
        unit = q.code.and_then(|c| units().named(c)).map(|a| Shown { a, b: None });
    }
    if unit.is_none() {
        let list = ways.usual(q.dim);
        let of = |n: &&&str| units().named(n);
        unit = list
            .iter()
            .find(|n| of(n).is_some_and(|u| q.n.abs() >= u.size))
            .or(list.last())
            .and_then(|n| units().named(n))
            .map(|a| Shown { a, b: None });
    }
    let Some(u) = unit else {
        // No unit has a name for it, so writes it in base units.
        let names = ["m", "s", "kg", "K", "byte", q.code.unwrap_or(""), "rad", "working day"];
        let up = |d: i8| match d {
            1 => String::new(),
            2 => "²".into(),
            3 => "³".into(),
            d => format!("^{d}"),
        };
        let side = |s: i8| {
            q.dim
                .iter()
                .zip(names)
                .filter(|(d, _)| *d * s > 0)
                .map(|(d, n)| format!("{n}{}", up(d * s)))
                .collect::<Vec<_>>()
                .join("·")
        };
        let (above, below) = (side(1), side(-1));
        let unit = if below.is_empty() {
            above
        } else {
            format!("{}/{below}", if above.is_empty() { "1".into() } else { above })
        };
        let p = num::plain(&q.n, How::Sum);
        return Solved::new(format!("{} {unit}", num::seen(&q.n, ways)), p, &unit);
    };
    if let Some(code) = u.a.code {
        how = How::Money(cents(code));
    }
    let n = Q { unit: Some(u), ..q.clone() }.seen();
    let p = num::plain(&n, how);
    let name = |x: U, one: bool| if one { x.one.clone() } else { x.many.clone() };
    let one = p.trim_start_matches('-') == "1";
    let said = match u.b {
        None => name(u.a, one),
        Some(b) => format!(
            "{}/{}",
            if u.a.dim == TIME && u.a.one == "minute" { "min".into() } else { name(u.a, one) },
            match &b.one[..] {
                "hour" => "h",
                "minute" => "min",
                "second" => "s",
                o => o,
            }
        ),
    };
    let note = if u.b.is_none() { parts(&q.n, u.a, ways) } else { String::new() };
    // "4:54 min/km", as runners say it.
    let pace = u.a.one == "minute"
        && u.b.is_some_and(|b| b.dim == LENGTH)
        && !n.is_integer()
        && n.is_positive()
        && n < int(1000);
    let looks = if pace {
        let s = num::round(&(&n * int(60)), 0).to_i64().unwrap_or(0);
        format!("{}:{:02}", s / 60, s % 60)
    } else if how == How::Sum || how == How::Unit && ways.places.is_some() {
        num::seen(&n, ways)
    } else {
        num::look(&p, ways)
    };
    // "£12.50", "12,50 €", "£80.00/h".
    if let Some(s) = u.a.code.and_then(|c| ways.sign_of(c)) {
        let more = said.strip_prefix(u.a.one.as_str()).unwrap_or("");
        let (minus, looks) = match looks.strip_prefix('-') {
            Some(r) => ("-", r),
            None => ("", looks.as_str()),
        };
        let shown = if ways.comma() || s.ends_with(crate::units::letter) {
            format!("{minus}{looks}\u{a0}{s}{more}")
        } else {
            format!("{minus}{s}{looks}{more}")
        };
        return Solved { note, ..Solved::new(shown, p, &said) };
    }
    let shown = if !note.is_empty() && (q.form == Some("parts") || q.dim == TIME && !q.asked && !bare) {
        note.clone()
    } else {
        format!("{}{}{said}", looks, if said == "°" || said.starts_with('/') { "" } else { " " })
    };
    Solved { note, ..Solved::new(shown, p, &said) }
}

/// `one_line`: a single measure is turned into the other system, "5 km" into miles.
pub fn result(out: &Out, one_line: bool, w: &World) -> Solved {
    match &out.val {
        Val::Q(q) => quantity(q, out.bare, one_line, w),
        Val::Text(shown, plain) => Solved::new(shown.clone(), plain.clone(), ""),
        Val::Day(d) => {
            let mut shown = dates::say(d.n, calc::today(w), &w.ways);
            let mut plain = dates::iso(d.n);
            if let Some(s) = d.second {
                let s = s / 60 * 60;
                shown += &format!(", {}", dates::clock(s, w.ways.half_day));
                plain += &format!(" {}", dates::clock(s, false));
            }
            if d.unsure {
                shown += if w.ways.first == First::Day { " (read day first)" } else { " (read month first)" };
            }
            Solved::new(shown, plain, "")
        }
        Val::Clock(c) => {
            let (p, seen) = (dates::clock(*c, false), dates::clock(*c, w.ways.half_day));
            let on = match c.div_euclid(86400) {
                0 => String::new(),
                1 => ", the next day".into(),
                -1 => ", the day before".into(),
                n => format!(", {} days {}", n.abs(), if n > 0 { "later" } else { "before" }),
            };
            Solved { note: on.trim_start_matches(", ").into(), ..Solved::new(seen + &on, p, "") }
        }
    }
}

/// A line outside of any note.
struct Alone<'a> {
    world: &'a World<'a>,
    last: Option<Val>,
}
impl Names for Alone<'_> {
    fn known(&mut self, _: &str) -> Option<(usize, Arc<str>)> {
        None
    }
    fn inside(&mut self, title: &str, text: &str) -> Option<(usize, String)> {
        crate::reader::name_in(title, text, self.world)
    }
}
impl Around for Alone<'_> {
    fn world(&self) -> &World<'_> {
        self.world
    }
    fn rates(&mut self) {}
    fn clock(&mut self) {}
    fn name(&mut self, _: &str) -> Got<Val> {
        Err(Stop::Bad)
    }
    fn before(&mut self) -> Got<Val> {
        self.last.clone().ok_or(Stop::Bad)
    }
    fn line(&mut self, _: usize) -> Got<Val> {
        Err(Stop::Bad)
    }
    fn lines(&mut self, _: &'static str) -> Got<Val> {
        Err(Stop::Bad)
    }
    fn note(&mut self, title: &str, name: &str) -> Got<Val> {
        crate::reader::value_in(title, name, self.world)
    }
}

/// The answer to a single line, in its parts. "ans" and a line that begins with a sign go on from
/// `last`. `None` if the line is not a sum.
pub fn solved(text: &str, last: Option<&Solved>, world: &World) -> Option<Solved> {
    let text = text.trim().trim_end_matches(['?', '=']).trim();
    if text.is_empty() || text.len() > 200 {
        return None;
    }
    let last = last.and_then(|l| {
        // `plain` is written for programs, so it is read with the default ways.
        let plain = World { ways: Ways::default(), ..*world };
        let mut env = Alone { world: &plain, last: None };
        calc::strict(&format!("{} {}", l.plain, l.unit), false, &mut env).got.ok().map(|o| o.val)
    });
    let on = last.is_some() && calc::goes_on(text);
    match calc::strict(text, on, &mut Alone { world, last }).got {
        Ok(out) => Some(result(&out, true, world)),
        Err(Stop::Say(why)) => Some(wrong(why)),
        Err(_) => None,
    }
}

/// The answer to a single line, for the command line and the launcher.
pub fn solve(text: &str, world: &World) -> Option<Answer> {
    solved(text, None, world).map(Solved::answer)
}

/// The total of many lines, for the foot of the note.
pub fn foot(q: &Q, w: &World) -> Answer {
    quantity(q, false, false, w).answer()
}
pub fn count(n: usize, w: &World) -> Answer {
    let s = n.to_string();
    Answer { shown: w.ways.parted(&s), plain: s, good: true }
}
