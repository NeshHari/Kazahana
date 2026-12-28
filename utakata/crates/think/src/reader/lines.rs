//! What a line is before anything is worked out: the kind of the note, a label, a sum, a list item,
//! code or a table.
use super::{
    ABOVE, ANS, BELOW, BLANK, BOUND, BUSY, CLOCK, DIRTY, FENCE, ITEM, NOW, OTHER, QUEUED, RATES, Reader, TABLE,
    TEXTUAL, VALUED,
    book::{Mode, Sum},
    first_word, hash, lower,
};
use crate::{
    Kind, Line, Span, Style, World,
    calc::{self, Stop},
    code, marks, table, timers,
};
use std::{ops::Range, sync::Arc};

/// What is open at the beginning of a line. 0 is plain text; for code, its language, what the
/// scanner has open, and where the block ends.
pub(super) type Flow = u32;
const TO_FENCE: u32 = 1 << 24;
const TO_END: u32 = 2 << 24;
fn flow(lang: u8, open: u16, end: u32) -> Flow {
    (u32::from(lang) + 1) | (u32::from(open) << 8) | end
}

/// The word in the first line and what follows it: "hamon", "list: groceries", "code rust".
pub(super) fn kind(line: &str, w: &World) -> Option<(Kind, Range<usize>, usize)> {
    let start = line.len() - line.trim_start().len();
    let t = line.trim();
    if t.len() > 200 {
        return None;
    }
    let (word, rest) = match t.split_once(':') {
        Some((a, _)) => (a.trim_end(), start + a.len() + 1),
        None => (t, line.len()),
    };
    let at = start..start + word.len();
    if let Some((_, k)) = w.words.iter().find(|(n, _)| n.eq_ignore_ascii_case(word)) {
        return Some((k.clone(), at, rest));
    }
    let k = match lower(word).as_str() {
        "list" | "todo" | "checklist" => Kind::List,
        // Hamon, the rings from a drop on water: one number changes, and all that hangs on it.
        "hamon" | "math" | "maths" => Kind::Math,
        "sum" => Kind::Sum,
        "avg" | "average" => Kind::Average,
        "count" => Kind::Count,
        "code" => Kind::Code(String::new()),
        "paste" => Kind::Paste,
        "timer" | "timers" if t.ends_with(word) => Kind::Timer,
        l => {
            if let Some(lang) = l.strip_prefix("code ").filter(|l| code::named(l) > 0) {
                Kind::Code(lang.trim().into())
            } else if timers::starts(line, w) {
                return Some((Kind::Timer, start..start + first_word(t).len(), line.len()));
            } else {
                return None;
            }
        }
    };
    Some((k, at, rest))
}

/// "rent: 900", "rent = 900": the name, where it stands, and where the sum begins.
pub(super) fn label(line: &str, body: Range<usize>) -> Option<(Arc<str>, Range<usize>, usize)> {
    let s = &line[body.clone()];
    if !s.trim_start_matches(['*', '_']).starts_with(char::is_alphabetic) {
        return None;
    }
    let mut words = 0;
    let mut inside = false;
    for (i, c) in s.char_indices() {
        if i > 60 {
            return None;
        }
        if c.is_alphanumeric() || c == '_' {
            if !inside {
                words += 1;
                if words > 6 {
                    return None;
                }
            }
            inside = true;
            continue;
        }
        inside = false;
        match c {
            ' ' | '-' | '\'' | '.' | '&' | '’' | '*' => {}
            ':' | '=' => {
                let after = &s[i + 1..];
                let digits =
                    s[..i].ends_with(|c: char| c.is_ascii_digit()) && after.starts_with(|c: char| c.is_ascii_digit());
                if after.trim().is_empty() || after.starts_with("//") || after.starts_with(['=', ':', '>']) || digits {
                    return None;
                }
                let name = s[..i].trim().trim_matches(['*', '_']).trim();
                let from = body.start + s.find(name)?;
                let end = body.start + i + 1 + after.bytes().take_while(|b| *b == b'*').count();
                let name = lower(&name.split_whitespace().collect::<Vec<_>>().join(" "));
                return (!name.is_empty()).then(|| {
                    (name.as_str().into(), from..from + s[..i].trim().trim_matches(['*', '_']).trim().len(), end)
                });
            }
            _ => return None,
        }
    }
    None
}

impl Reader {
    /// What the text of these lines says by itself, and where code begins and ends.
    pub(super) fn look(&mut self, text: &str, r: Range<usize>, mut fence: bool, world: &World) {
        let code = matches!(self.last.kind, Kind::Code(_));
        let tabs = !matches!(self.last.kind, Kind::Sum | Kind::Average | Kind::Count);
        for p in r.clone() {
            let line = &text[self.last.lines[p].at.clone()];
            let t = line.trim();
            let mut f = self.book.flags[p] & !TEXTUAL;
            if t.is_empty() {
                f |= BLANK;
            }
            if t.starts_with("```") {
                f |= FENCE;
                fence = true;
            }
            if !code && table::is_row(line, tabs) {
                f |= TABLE;
            }
            self.book.flags[p] = f;
        }
        let n = self.book.len();
        let mut p = r.start;
        // A block that began further up may end elsewhere now.
        if fence {
            p = (0..p).rev().find(|q| self.book.flags[*q] & FENCE != 0).unwrap_or(p);
        }
        let first = p;
        let mut f = if p == 0 {
            0
        } else if p == r.start && p > 0 {
            self.after(text, p - 1)
        } else {
            self.book.flows[p]
        };
        let mut tables = vec![];
        while p < n {
            if p >= r.end && self.book.flows[p] == f {
                break;
            }
            if p < r.start && p != r.start && self.book.flows[p] == f && self.book.flags[p] & FENCE == 0 {
                f = self.after(text, p);
                p += 1;
                continue;
            }
            self.book.flows[p] = f;
            f = self.one(text, p, f, world);
            self.touched.push(p);
            if self.book.flags[p] & TABLE != 0 || p > 0 && self.book.flags[p - 1] & TABLE != 0 {
                tables.push(p);
            }
            p += 1;
        }
        if p < n && self.book.flags[p] & TABLE != 0 {
            tables.push(p);
        }
        if !code {
            self.depths(text, first..p.max(r.end));
        }
        self.tables(text, &tables, world);
    }

    /// How deep these lines are nested, and those below that depend on them: one step more than the
    /// nearest line above with a smaller indent.
    fn depths(&mut self, text: &str, r: Range<usize>) {
        let wide = |r: &Reader, q: usize| {
            (r.book.flags[q] & (BLANK | FENCE) == 0 && r.book.flows[q] == 0)
                .then(|| marks::indent(&text[r.last.lines[q].at.clone()]))
        };
        let from = (0..r.start).rev().find(|q| wide(self, *q) == Some(0)).unwrap_or(0);
        let mut above: Vec<usize> = vec![];
        for q in from..self.book.len() {
            let w = wide(self, q);
            if q >= r.end && w == Some(0) {
                break;
            }
            let depth = w.map_or(0, |w| {
                while above.last().is_some_and(|a| *a >= w) {
                    above.pop();
                }
                above.push(w);
                (above.len() - 1).min(255) as u8
            });
            if self.last.lines[q].depth != depth {
                self.last.lines[q].depth = depth;
                self.touched.push(q);
            }
        }
        self.touched.sort_unstable();
        self.touched.dedup();
    }

    /// What is open after a line that is not read again.
    fn after(&self, text: &str, p: usize) -> Flow {
        let mut nothing = vec![];
        self.step(text, p, self.book.flows[p], &mut nothing).1
    }
    /// What a line is to the code around it: whether it is text, and what is open after it.
    fn step(&self, text: &str, p: usize, f: Flow, spans: &mut Vec<Span>) -> (bool, Flow) {
        let line = &text[self.last.lines[p].at.clone()];
        let t = line.trim();
        if matches!(self.last.kind, Kind::Code(_)) {
            if p == 0 {
                return (true, flow(self.lang, 0, TO_END));
            }
            return (false, flow(self.lang, code::read(line, self.lang, (f >> 8) as u16, spans), TO_END));
        }
        if f != 0 {
            if f & TO_FENCE != 0 && t.starts_with("```") && t.trim_matches('`').is_empty() {
                spans.push(Span { at: 0..line.len(), style: Style::Mark });
                return (false, 0);
            }
            if f & TO_FENCE == 0 && t.is_empty() {
                return (true, 0);
            }
            let lang = (f & 0xff) as u8 - 1;
            return (false, flow(lang, code::read(line, lang, (f >> 8) as u16, spans), f & (3 << 24)));
        }
        if let Some(lang) = t.strip_prefix("```")
            && !lang.contains('`')
        {
            spans.push(Span { at: 0..line.len(), style: Style::Mark });
            // Without an end, a block goes to the next empty line, so that one can begin it without
            // the rest of the note turning into code.
            let end = (p + 1..self.book.len())
                .find(|q| self.book.flags[*q] & FENCE != 0)
                .is_some_and(|q| text[self.last.lines[q].at.clone()].trim().trim_matches('`').is_empty());
            return (false, flow(code::named(lang), 0, if end { TO_FENCE } else { 0 }));
        }
        (true, 0)
    }

    /// Reads one line. Its value is worked out later.
    fn one(&mut self, text: &str, p: usize, f: Flow, world: &World) -> Flow {
        let mut spans = vec![];
        let (words, after) = self.step(text, p, f, &mut spans);
        let at = self.last.lines[p].at.clone();
        let line = &text[at.clone()];
        let had = self.last.lines[p].tick;
        let mut flags = self.book.flags[p] & (TEXTUAL | QUEUED | DIRTY | BUSY);
        let was = self.book.flags[p];
        let mut new = Line { at, spans, ..Line::default() };
        let mut plan = None;
        let head = self.head && p == 0;
        if words && head {
            if let Some((_, word, rest)) = kind(line, world) {
                new.spans.push(Span { at: word, style: Style::Keyword });
                if !line[rest..].trim().is_empty() {
                    new.spans.push(Span {
                        at: rest + (line.len() - rest - line[rest..].trim_start().len())..line.len(),
                        style: Style::Heading(1),
                    });
                }
            }
            flags |= BOUND;
        } else if words && flags & BLANK == 0 {
            let m = marks::read(line, true);
            let list =
                self.last.kind == Kind::List && !m.heading && line[m.body..m.end].trim() != "" || m.tick.is_some();
            new.tick = if list { Some(m.tick.unwrap_or(false)) } else { None };
            if !m.heading {
                flags |= ITEM;
            }
            if m.heading {
                flags |= BOUND;
            }
            if flags & TABLE == 0 && !m.heading {
                plan = self.plan(line, &m);
            }
            new.spans = m.spans;
        }
        if flags & BLANK != 0 {
            flags |= BOUND;
        }
        let rec = &mut self.book.recs[self.book.ids[p] as usize];
        if flags & TABLE == 0 {
            rec.row = None;
        }
        // A timer is a timer, whatever else the line could be.
        if words
            && (flags & (BLANK | TABLE) == 0)
            && timers::read(clock_body(line), self.last.kind != Kind::Timer, world).is_some()
        {
            flags |= CLOCK;
            plan = None;
        }
        self.book.clocks = self.book.clocks + usize::from(flags & CLOCK != 0) - usize::from(was & CLOCK != 0);
        let id = self.book.ids[p];
        let mut old = self.book.recs[id as usize].sum.take();
        let old_name = old.as_ref().and_then(|s| s.label.as_ref()).map(|l| l.0.clone());
        let new_name = plan.as_ref().and_then(|s| s.label.as_ref()).map(|l| l.0.clone());
        let counted = (was ^ flags) & (ITEM | BOUND) != 0 || had != new.tick;
        self.last.lines[p] = new;
        if let Some(mut s) = plan {
            // The old value stays until the new one is known, so that only a difference is passed
            // on.
            if let Some(o) = old.take() {
                (s.val, s.part, s.looked, s.uses, s.lines) = (o.val, o.part, o.looked, o.uses, o.lines);
            }
            flags |= was & (VALUED | ANS | ABOVE | BELOW | NOW | RATES | OTHER);
            if was & ABOVE != 0 {
                flags |= was & BOUND;
            }
            self.book.recs[id as usize].sum = Some(Box::new(s));
            self.book.flags[p] = flags;
        } else {
            if was & BELOW != 0 {
                self.book.below -= 1;
            }
            self.book.flags[p] = flags & !(QUEUED | DIRTY);
            if let Some(mut o) = old {
                self.book.unlink(id, &mut o);
                self.book.stale(p);
                self.follow(p, true, true);
                // "line 3" and the names below have lost their value.
                self.by_number(p);
            }
        }
        if old_name != new_name {
            if let Some(n) = old_name {
                self.book.drop_label(id, &n);
                self.renamed(&n, p, false);
            }
            if let Some(n) = new_name {
                self.book.set_label(id, &n);
                self.renamed(&n, p, true);
            }
        }
        if counted {
            self.book.stale(p);
            if (was ^ flags) & BOUND != 0 {
                self.follow(p, true, true);
            }
        }
        self.wait(p);
        after
    }
    fn by_number(&mut self, p: usize) {
        let mut all = vec![];
        self.book.within(self.book.by_line.get(&(p + 1)), 0..self.book.len(), &mut all);
        for q in all {
            self.wait(q);
        }
    }

    /// Whether a line has something to work out, and how.
    fn plan(&self, line: &str, m: &marks::Marks) -> Option<Sum> {
        if m.end - m.body.min(m.end) > calc::LONGEST {
            return None;
        }
        let full = matches!(self.last.kind, Kind::Math | Kind::Sum | Kind::Average);
        let said = line[m.body.min(m.end)..m.end].trim_end();
        let mut end = m.body + said.len();
        // The "=" at the end of a web address belongs to it.
        let asks = said.ends_with('=') && said.len() > 1 && !said.rsplit(' ').next().is_some_and(|w| w.contains("://"));
        if asks {
            end -= 1;
        }
        let mode = if asks {
            Mode::Ask
        } else if full {
            Mode::Full
        } else {
            Mode::Quiet
        };
        let named = label(line, m.body..end);
        // In a note without a kind, a name needs a number after it, or every "Note: …" would count.
        if mode == Mode::Quiet && !named.as_ref().is_some_and(|l| line[l.2..end].bytes().any(|b| b.is_ascii_digit())) {
            return None;
        }
        let (label, from) = match named {
            Some((n, at, from)) => (Some((n, at)), from),
            None => (None, m.body),
        };
        Some(Sum {
            mode,
            body: from..end,
            label,
            val: Err(Stop::Bad),
            part: None,
            looked: vec![],
            uses: vec![],
            lines: vec![],
        })
    }

    /// Reads the tables again that these lines are in or next to.
    pub(super) fn tables(&mut self, text: &str, at: &[usize], world: &World) {
        let is = |r: &Reader, q: usize| r.book.flags[q] & TABLE != 0 && r.book.flows[q] == 0 && !(q == 0 && r.head);
        let mut done = 0;
        for &p in at {
            for p in [p.saturating_sub(1), p] {
                if p < done || !is(self, p) {
                    continue;
                }
                let from = (done..p).rev().take_while(|q| is(self, *q)).last().unwrap_or(p);
                let to = (p..self.book.len()).take_while(|q| is(self, *q)).last().unwrap_or(p) + 1;
                done = to;
                let bar = text[self.last.lines[from].at.clone()].trim_start().starts_with('|');
                // One line with a tab in it is not a table yet.
                if to - from < 2 && !bar {
                    self.last.lines[from].cells = None;
                    continue;
                }
                let line = |r: &Reader, q: usize| r.last.lines[q].at.clone();
                let head = table::head(&text[line(self, from)], (from + 1 < to).then(|| &text[line(self, from + 1)]));
                let mut foots = vec![];
                // Rows that have not changed need no reading, unless the names of their columns
                // have.
                let with = hash(&head);
                for q in from..to {
                    let id = self.book.ids[q] as usize;
                    if q - from < head.rows {
                        let (cells, _) = table::row(&text[line(self, q)], &table::Head::default(), world);
                        self.last.lines[q].cells =
                            Some(cells.into_iter().map(|c| crate::Cell { answer: None, number: false, ..c }).collect());
                        self.book.recs[id].row = Some(Box::default());
                        continue;
                    }
                    let had = self.book.recs[id].row.as_ref().is_some_and(|r| r.with == with)
                        && self.last.lines[q].cells.is_some();
                    if !had
                        || self.touched.binary_search(&q).is_ok()
                        || at.contains(&q) && self.last.lines[q].cells.is_none()
                    {
                        let (cells, mut row) = table::row(&text[line(self, q)], &head, world);
                        row.with = with;
                        let mut f = self.book.flags[q] & !(RATES | NOW);
                        if row.rates {
                            f |= RATES;
                        }
                        if row.clock {
                            f |= NOW;
                        }
                        self.book.flags[q] = f;
                        self.last.lines[q].cells = Some(cells.into());
                        self.book.recs[id].row = Some(Box::new(row));
                    }
                    if self.book.recs[id].row.as_ref().is_some_and(|r| r.has_foot()) {
                        foots.push(q);
                    }
                    self.last.lines[q].answer = None;
                }
                for q in foots.into_iter().take(32) {
                    let rows =
                        (from + head.rows..q).filter_map(|k| self.book.recs[self.book.ids[k] as usize].row.as_deref());
                    if let Some(row) = self.book.recs[self.book.ids[q] as usize].row.as_deref() {
                        let cells = table::foot(&text[line(self, q)], row, rows, world);
                        self.last.lines[q].cells = Some(cells.into());
                        self.touched.push(q);
                    }
                }
            }
        }
        for &p in at {
            if p < self.book.len() && !is(self, p) && self.last.lines[p].cells.is_some() {
                self.last.lines[p].cells = None;
            }
        }
    }
}
/// A timer can be a list item.
pub(super) fn clock_body(line: &str) -> &str {
    let t = line.trim_start();
    let t = t.strip_prefix("- ").unwrap_or(t);
    let t = t.strip_prefix("[ ] ").unwrap_or(t);
    t.split(" //").next().unwrap_or(t)
}
