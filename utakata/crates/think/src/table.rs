//! Tables: rows of fields between "|" or tabs. The head names the columns, so that a field can be
//! worked out from others in its row, and a row at the foot adds up what is above it.
use crate::{
    Answer, Cell, World,
    calc::{self, Around, Got, Q, Shown, Stop, Val, say},
    num::int,
    say as write,
    tok::Names,
    units::units,
};
use std::{ops::Range, sync::Arc};

/// Whether this line is a row. With tabs, there has to be something on both sides of one.
pub fn is_row(line: &str, tabs: bool) -> bool {
    let t = line.trim();
    if t.len() > crate::marks::LONGEST {
        return false;
    }
    t.starts_with('|') && t.len() > 1 && t[1..].contains('|') || tabs && t.contains('\t')
}
/// The fields, without the space around them.
fn fields(line: &str) -> Vec<Range<usize>> {
    let sep = if line.trim_start().starts_with('|') { '|' } else { '\t' };
    let start = line.len() - line.trim_start().len();
    let end = line.trim_end().len();
    let (start, end) = if sep == '|' {
        (start + 1, if line[start + 1..end].ends_with('|') { end - 1 } else { end })
    } else {
        (start, end)
    };
    let mut out = vec![];
    let mut at = start;
    for f in line[start..end].split(sep) {
        let a = at + (f.len() - f.trim_start().len());
        out.push(if f.trim().is_empty() { at..at } else { a..a + f.trim().len() });
        at += f.len() + 1;
        if out.len() == 64 {
            break;
        }
    }
    out
}
/// "|---|:--:|": the line below the names.
fn is_rule(line: &str) -> bool {
    let t = line.trim();
    t.contains('-') && t.starts_with('|') && t.bytes().all(|b| matches!(b, b'|' | b'-' | b':' | b' '))
}

/// The columns: the name of each, and the sum for its empty fields.
#[derive(Debug, Default, Clone, PartialEq, Hash)]
pub struct Head {
    pub names: Vec<Arc<str>>,
    sums: Vec<Option<String>>,
    pub rows: usize,
}

pub fn head(first: &str, second: Option<&str>) -> Head {
    let cells = fields(first);
    let ruled = second.is_some_and(is_rule);
    // Without such a line below it, a row is the head if nothing in it is a number.
    if !ruled
        && cells.iter().any(|c| first[c.clone()].starts_with(|c: char| c.is_ascii_digit() || c == '=' || c == '-'))
    {
        return Head::default();
    }
    let mut h = Head { rows: if ruled { 2 } else { 1 }, ..Head::default() };
    for c in cells {
        let (name, sum) = match first[c.clone()].split_once('=') {
            Some((n, s)) if !n.trim().is_empty() && !s.trim().is_empty() => (n, Some(s.trim().to_string())),
            _ => (&first[c], None),
        };
        h.names.push(name.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase().trim_matches('*').into());
        h.sums.push(sum);
    }
    h
}

/// The values of a row, kept so that the foot can be worked out without reading it again.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Row {
    pub vals: Vec<Option<Q>>,
    foot: Vec<(usize, &'static str)>,
    pub rates: bool,
    pub clock: bool,
    /// The columns it was read with: the row may have come from another table.
    pub with: u64,
}

struct Fields<'a> {
    world: &'a World<'a>,
    head: &'a Head,
    vals: &'a [Option<Q>],
    rates: bool,
    clock: bool,
}
impl Names for Fields<'_> {
    fn known(&mut self, text: &str) -> Option<(usize, Arc<str>)> {
        self.head
            .names
            .iter()
            .filter(|n| !n.is_empty())
            .filter_map(|n| {
                let mut chars = text.char_indices();
                let mut end = 0;
                for want in n.chars() {
                    let (i, c) = chars.next()?;
                    if crate::units::small(c) != want {
                        return None;
                    }
                    end = i + c.len_utf8();
                }
                (!text[end..].starts_with(|c: char| c.is_alphanumeric())).then(|| (end, n.clone()))
            })
            .max_by_key(|n| n.0)
    }
}
impl Around for Fields<'_> {
    fn world(&self) -> &World<'_> {
        self.world
    }
    fn rates(&mut self) {
        self.rates = true;
    }
    fn clock(&mut self) {
        self.clock = true;
    }
    fn name(&mut self, name: &str) -> Got<Val> {
        let i = self.head.names.iter().position(|n| **n == *name).ok_or(Stop::Bad)?;
        self.vals
            .get(i)
            .cloned()
            .flatten()
            .map_or_else(|| say(format!("There is no {name} in this row")), |q| Ok(Val::Q(q)))
    }
    fn before(&mut self) -> Got<Val> {
        Err(Stop::Bad)
    }
    fn line(&mut self, _: usize) -> Got<Val> {
        Err(Stop::Bad)
    }
    fn lines(&mut self, _: &'static str) -> Got<Val> {
        Err(Stop::Bad)
    }
    fn note(&mut self, _: &str, _: &str) -> Got<Val> {
        Err(Stop::Bad)
    }
}
const FEET: &[(&str, &str)] = &[
    ("sum", "sum"),
    ("total", "sum"),
    ("=", "sum"),
    ("average", "average"),
    ("avg", "average"),
    ("mean", "average"),
    ("count", "count"),
    ("min", "min"),
    ("max", "max"),
];
fn foot_word(s: &str) -> Option<&'static str> {
    let s = s.trim_matches('*').trim_end_matches(':');
    FEET.iter().find(|f| f.0.eq_ignore_ascii_case(s)).map(|f| f.1)
}

/// Reads a row by itself. The foot is worked out later, when all rows are known.
pub fn row(line: &str, head: &Head, w: &World) -> (Vec<Cell>, Row) {
    let at = fields(line);
    let mut cells: Vec<Cell> = at.iter().map(|a| Cell { at: a.clone(), answer: None, number: false }).collect();
    let mut out = Row { vals: vec![None; at.len()], ..Row::default() };
    if is_rule(line) {
        return (cells, out);
    }
    // First the written values, then those worked out from them, each from the left.
    for pass in 0..2 {
        // With a value of its own it is the row of somebody called Max.
        if pass == 1 && out.foot.iter().all(|f| matches!(f.1, "min" | "max")) && out.vals.iter().any(Option::is_some) {
            out.foot.clear();
        }
        for (i, a) in at.iter().enumerate() {
            let said = &line[a.clone()];
            let sum = said
                .strip_prefix('=')
                .filter(|s| !s.trim().is_empty())
                .or_else(|| head.sums.get(i).and_then(|s| s.as_deref()).filter(|_| said.is_empty()));
            if pass == 0 {
                if let Some(f) = foot_word(said) {
                    out.foot.push((i, f));
                    continue;
                }
                if said.is_empty() || sum.is_some() {
                    continue;
                }
                let mut env = Fields { world: w, head: &Head::default(), vals: &[], rates: false, clock: false };
                if let Ok(o) = calc::strict(said, false, &mut env).got
                    && let Val::Q(q) = o.val
                    && o.counted
                {
                    cells[i].number = true;
                    out.vals[i] = Some(q);
                }
                out.rates |= env.rates;
                out.clock |= env.clock;
            } else if let Some(sum) = sum {
                let empty = said.is_empty();
                let mut env = Fields { world: w, head, vals: &out.vals, rates: false, clock: false };
                let got = calc::strict(sum, false, &mut env).got;
                let (rates, clock) = (env.rates, env.clock);
                out.rates |= rates;
                out.clock |= clock;
                cells[i].number = true;
                match got {
                    Ok(o) => {
                        cells[i].answer = Some(write::result(&o, false, w).answer());
                        if let Val::Q(q) = o.val {
                            out.vals[i] = Some(q);
                        }
                    }
                    // An empty field in a row that has nothing to work with stays empty.
                    Err(Stop::Say(why)) if !empty => cells[i].answer = Some(write::wrong(why).answer()),
                    _ => {}
                }
            }
        }
    }
    (cells, out)
}
impl Row {
    pub fn has_foot(&self) -> bool {
        !self.foot.is_empty()
    }
}

/// Works out the foot in `line` from the rows above it.
pub fn foot<'a>(line: &str, row: &Row, above: impl Iterator<Item = &'a Row> + Clone, w: &World) -> Vec<Cell> {
    let at = fields(line);
    let mut cells: Vec<Cell> = at
        .iter()
        .enumerate()
        .map(|(i, a)| Cell { at: a.clone(), answer: None, number: row.vals.get(i).is_some_and(Option::is_some) })
        .collect();
    let column = |i: usize| above.clone().filter(|r| !r.has_foot()).filter_map(move |r| r.vals.get(i)?.as_ref());
    let mut todo: Vec<(usize, &str)> = vec![];
    for (i, f) in &row.foot {
        if column(*i).next().is_some() {
            todo.push((*i, f));
            continue;
        }
        // "Total" in a column without numbers is a label, for the empty fields of its row.
        todo.extend(
            (0..at.len()).filter(|k| k != i && at[*k].is_empty() && column(*k).next().is_some()).map(|k| (k, *f)),
        );
    }
    for (i, f) in todo {
        cells[i].answer = Some(fold(column(i), f, w));
        cells[i].number = true;
    }
    cells
}
fn fold<'a>(all: impl Iterator<Item = &'a Q> + Clone, f: &str, w: &World) -> Answer {
    let mut got: Option<Q> = None;
    let mut n = 0;
    // Different currencies are added up in the user's own.
    let first = all.clone().find_map(|q| q.code);
    let own = w.ways.money.filter(|_| all.clone().any(|q| q.code.is_some() && q.code != first));
    let own = own.and_then(|c| Some((c, Shown { a: units().named(c)?, b: None })));
    for q in all {
        n += 1;
        if f == "count" {
            continue;
        }
        let turned;
        let q = match own {
            Some((c, unit)) if q.code.is_some_and(|q| q != c) => match calc::rate(q.code.unwrap_or(c), c, w) {
                Ok(r) => {
                    turned = Q { n: &q.n * r, code: Some(c), unit: Some(unit), ..q.clone() };
                    &turned
                }
                Err(Stop::Say(s)) => return write::wrong(s).answer(),
                Err(_) => continue,
            },
            _ => q,
        };
        let Some(had) = got.take() else {
            got = Some(Q { share: false, form: None, asked: false, ..q.clone() });
            continue;
        };
        if had.dim != q.dim {
            return write::wrong(calc::differ(&had, q)).answer();
        }
        let mut v = q.n.clone();
        if let (Some(a), Some(b)) = (q.code, had.code)
            && a != b
        {
            match calc::rate(a, b, w) {
                Ok(r) => v *= r,
                Err(Stop::Say(s)) => return write::wrong(s).answer(),
                Err(_) => continue,
            }
        }
        let sum = match f {
            "min" => had.n.clone().min(v),
            "max" => had.n.clone().max(v),
            "sum" => &had.n + v - calc::nought(q),
            _ => &had.n + v,
        };
        let Some(sum) = crate::num::tame(sum) else {
            return write::wrong("That is too large a number".into()).answer();
        };
        got = Some(Q { n: sum, ..had });
    }
    if f == "count" {
        return write::count(n, w);
    }
    match got {
        Some(q) => write::foot(&if f == "average" { Q { n: &q.n / int(n as i64), ..q } } else { q }, w),
        None => write::count(0, w),
    }
}
