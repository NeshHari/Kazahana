//! Turns what was copied from a web page or an office program (HTML) into Markdown: headings, lists, boxes,
//! links, bold and italic, code, quotations and tables. Everything else of the page is left out.

/// More than this is a whole site, not something somebody picked out.
const MOST: usize = 4 << 20;

/// `None` if there is nothing in it that plain text would lose.
pub fn from_web(html: &str) -> Option<String> {
    if html.len() > MOST {
        return None;
    }
    let mut w = Web::default();
    let mut rest = html;
    while let Some(i) = rest.find('<') {
        w.text(&rest[..i]);
        rest = &rest[i..];
        if rest.starts_with("<!--") {
            rest = rest.find("-->").map_or("", |e| &rest[e + 3..]);
            continue;
        }
        // A "<" that begins no tag is only a sign.
        if !rest[1..].starts_with(|c: char| c.is_ascii_alphabetic() || matches!(c, '/' | '!' | '?')) {
            w.text("<");
            rest = &rest[1..];
            continue;
        }
        let Some(end) = tag_end(rest) else {
            rest = "";
            break;
        };
        let (tag, after) = (&rest[1..end], &rest[end + 1..]);
        rest = after;
        let (close, tag) = tag.strip_prefix('/').map_or((false, tag), |t| (true, t));
        let n = tag.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(tag.len());
        let (name, more) = (tag[..n].to_ascii_lowercase(), &tag[n..]);
        if close {
            w.close(&name);
            continue;
        }
        if matches!(
            name.as_str(),
            "script" | "style" | "title" | "template" | "svg" | "noscript" | "select" | "textarea"
        ) {
            let mut from = 0;
            rest = loop {
                let Some(i) = rest[from..].find("</") else { break "" };
                let at = from + i + 2;
                if rest.get(at..at + name.len()).is_some_and(|t| t.eq_ignore_ascii_case(&name)) {
                    break rest[at..].find('>').map_or("", |e| &rest[at + e + 1..]);
                }
                from = at;
            };
            continue;
        }
        w.open(&name, more);
    }
    w.text(rest);
    w.end_line();
    if !w.worth {
        return None;
    }
    let s = w.out.trim_matches('\n');
    // Behind a table the caret goes to a line of its own, so that its last row is shown as one, too.
    let more = if s.lines().last().is_some_and(|l| l.starts_with('|')) { "\n" } else { "" };
    (!s.trim().is_empty()).then(|| s.to_string() + more)
}

/// The ">" of this tag. One in quotes does not end it.
fn tag_end(s: &str) -> Option<usize> {
    let mut quote = None;
    for (i, b) in s.bytes().enumerate() {
        match (quote, b) {
            (Some(q), _) => {
                if b == q {
                    quote = None;
                }
            }
            (None, b'"' | b'\'') if s[..i].trim_end().ends_with('=') => quote = Some(b),
            (None, b'>') => return Some(i),
            _ => {}
        }
    }
    None
}
fn attribute(tag: &str, name: &str) -> Option<String> {
    let mut rest = tag;
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
        if rest.is_empty() {
            return None;
        }
        let n = rest.find(|c: char| c.is_whitespace() || c == '=').unwrap_or(rest.len());
        let (key, after) = rest.split_at(n);
        let (value, next) = match after.trim_start().strip_prefix('=').map(str::trim_start) {
            None => ("", after),
            Some(v) => match v.chars().next().filter(|c| matches!(c, '"' | '\'')) {
                Some(q) => v[1..].split_once(q).unwrap_or((&v[1..], "")),
                None => v.split_at(v.find(char::is_whitespace).unwrap_or(v.len())),
            },
        };
        if key.eq_ignore_ascii_case(name) {
            return Some(letters(value));
        }
        // A stray "=" would be found for ever.
        rest = if next.len() < rest.len() { next } else { return None };
    }
}
/// Without the entities, such as "&amp;".
fn letters(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.bytes().take(12).position(|b| b == b';');
        let known = end.and_then(|e| {
            Some((
                match &rest[1..e] {
                    "amp" => '&',
                    "lt" => '<',
                    "gt" => '>',
                    "quot" => '"',
                    "apos" => '\'',
                    "nbsp" => ' ',
                    "ndash" => '–',
                    "mdash" => '—',
                    "hellip" => '…',
                    "bull" => '•',
                    "middot" => '·',
                    "times" => '×',
                    "lsquo" => '‘',
                    "rsquo" => '’',
                    "ldquo" => '“',
                    "rdquo" => '”',
                    "laquo" => '«',
                    "raquo" => '»',
                    "euro" => '€',
                    "pound" => '£',
                    "yen" => '¥',
                    "copy" => '©',
                    "deg" => '°',
                    "shy" => '\u{ad}',
                    n => char::from_u32(match n.strip_prefix('#')? {
                        x if x.starts_with(['x', 'X']) => u32::from_str_radix(&x[1..], 16).ok()?,
                        d => d.parse().ok()?,
                    })?,
                },
                e,
            ))
        });
        match known {
            Some((c, e)) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out + rest
}

/// Bold and so on that is open: its tag, the marks, and where in the line it began.
struct Open {
    tag: String,
    mark: Mark,
    at: usize,
}
#[derive(Clone, PartialEq)]
enum Mark {
    None,
    Round(&'static str),
    Link(String),
}

#[derive(Default)]
struct Web {
    out: String,
    /// The line being written, and what stands before it.
    line: String,
    head: String,
    opens: Vec<Open>,
    /// The lists that are open: the number of the next item, and how wide its bullet is.
    lists: Vec<(Option<u64>, usize)>,
    quotes: usize,
    /// An empty line comes before the next one.
    gap: bool,
    pre: bool,
    /// The rows of a table, how many tables are open, and whether a cell is.
    rows: Vec<Vec<String>>,
    tables: usize,
    cell: bool,
    named: bool,
    /// Something was found that plain text would lose.
    worth: bool,
}
impl Web {
    fn text(&mut self, s: &str) {
        if s.is_empty() {
            return;
        }
        let s = letters(s);
        if self.pre && !self.cell {
            for (i, l) in s.split('\n').enumerate() {
                if i > 0 {
                    self.put_code();
                }
                self.line.push_str(l.trim_end_matches('\r'));
            }
            return;
        }
        for c in s.chars() {
            if !c.is_whitespace() {
                self.line.push(c);
            } else if !self.line.is_empty() && !self.line.ends_with(' ') {
                self.line.push(' ');
            }
        }
    }
    fn put_code(&mut self) {
        let l = std::mem::take(&mut self.line);
        self.out.push_str(&l);
        self.out.push('\n');
    }
    fn mark(&mut self, tag: &str, mark: Mark) {
        self.opens.push(Open { tag: tag.into(), mark, at: self.line.len() });
    }
    /// Puts the marks round what was written since. Spaces stay outside, as Markdown wants it.
    fn round(&mut self, o: &Open) {
        let at = o.at.min(self.line.len());
        let said = &self.line[at..];
        let words = said.trim();
        if words.is_empty() || o.mark == Mark::None || self.pre {
            return;
        }
        let from = at + said.len() - said.trim_start().len();
        let r = from..from + words.len();
        let new = match &o.mark {
            Mark::Round(m) if words.contains(m) || *m == "`" && words.contains('`') => return,
            Mark::Round(m) => format!("{m}{words}{m}"),
            Mark::Link(to) => {
                self.worth = true;
                let bare = |s: &str| {
                    s.trim_start_matches("https://")
                        .trim_start_matches("http://")
                        .trim_start_matches("mailto:")
                        .trim_end_matches('/')
                        .to_string()
                };
                if bare(words) == bare(to) {
                    to.clone()
                } else if words.contains(['[', ']']) {
                    return;
                } else {
                    format!("[{words}]({})", to.replace('(', "%28").replace(')', "%29").replace(' ', "%20"))
                }
            }
            Mark::None => return,
        };
        self.line.replace_range(r, &new);
    }
    fn end_line(&mut self) {
        if self.cell {
            if !self.line.is_empty() && !self.line.ends_with(' ') {
                self.line.push(' ');
            }
            return;
        }
        // What is still open goes on in the next line.
        let mut opens = std::mem::take(&mut self.opens);
        for o in opens.iter().rev() {
            self.round(o);
        }
        for o in &mut opens {
            o.at = 0;
        }
        self.opens = opens;
        let line = std::mem::take(&mut self.line);
        let words = line.trim();
        if words.is_empty() {
            return;
        }
        if std::mem::take(&mut self.gap) && !self.out.is_empty() && !self.out.ends_with("\n\n") {
            self.out.push('\n');
        }
        self.out.push_str(&"> ".repeat(self.quotes));
        let inner: usize = self.lists.iter().map(|l| l.1).sum();
        let head = std::mem::take(&mut self.head);
        self.out.extend(std::iter::repeat_n(
            ' ',
            inner.saturating_sub(if head.is_empty() || head.starts_with('#') {
                0
            } else {
                self.lists.last().map_or(0, |l| l.1)
            }),
        ));
        self.out.push_str(&head);
        self.out.push_str(words);
        self.out.push('\n');
    }
    /// A paragraph of its own. Inside a list the items stay together.
    fn part(&mut self) {
        self.end_line();
        if self.lists.is_empty() && !self.cell {
            self.gap = true;
        }
    }
    fn open(&mut self, tag: &str, more: &str) {
        let style = attribute(more, "style").unwrap_or_default().replace(' ', "").to_ascii_lowercase();
        match tag {
            "br" => {
                if self.pre {
                    self.put_code()
                } else {
                    self.end_line()
                }
            }
            "p" | "figure" | "article" | "section" | "header" | "footer" | "dl" => self.part(),
            "div" | "dt" | "dd" | "main" | "aside" | "nav" | "address" => self.end_line(),
            "hr" => {
                self.part();
                if !self.cell {
                    self.line.push_str("---");
                }
                self.part();
            }
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                self.part();
                if !self.cell && self.lists.is_empty() {
                    self.worth = true;
                    self.head = "#".repeat((tag.as_bytes()[1] - b'0') as usize) + " ";
                }
            }
            "blockquote" => {
                self.part();
                if !self.cell {
                    self.worth = true;
                    self.quotes += 1;
                }
            }
            "ul" | "ol" | "menu" => {
                if self.lists.is_empty() {
                    self.part();
                } else {
                    self.end_line();
                }
                self.lists.push((
                    if tag == "ol" {
                        Some(attribute(more, "start").and_then(|n| n.parse().ok()).unwrap_or(1))
                    } else {
                        None
                    },
                    2,
                ));
            }
            "li" => {
                self.end_line();
                if self.cell {
                    return;
                }
                self.worth = true;
                if self.lists.is_empty() {
                    self.lists.push((None, 2));
                }
                let Some(l) = self.lists.last_mut() else { return };
                self.head = match &mut l.0 {
                    Some(n) => {
                        *n += 1;
                        format!("{}. ", *n - 1)
                    }
                    None => "- ".into(),
                };
                l.1 = self.head.len();
            }
            "input"
                if attribute(more, "type").is_some_and(|t| t.eq_ignore_ascii_case("checkbox"))
                    && !self.head.is_empty()
                    && self.line.trim().is_empty() =>
            {
                self.head += if attribute(more, "checked").is_some() { "[x] " } else { "[ ] " }
            }
            "pre" => {
                self.part();
                if self.cell {
                    return;
                }
                self.worth = true;
                self.pre = true;
                if !self.out.is_empty() {
                    self.out.push('\n');
                }
                self.gap = false;
                self.out.push_str("```\n");
            }
            "table" => {
                self.tables += 1;
                if self.tables == 1 {
                    self.part();
                    self.rows.clear();
                    self.named = false;
                }
            }
            "tr" if self.tables == 1 => {
                self.close("td");
                self.rows.push(vec![]);
            }
            "td" | "th" if self.tables == 1 => {
                self.close("td");
                if self.rows.is_empty() {
                    self.rows.push(vec![]);
                }
                self.end_line();
                self.cell = true;
                self.named |= tag == "th";
                self.line.clear();
            }
            "a" => {
                let to = attribute(more, "href").map(|h| h.trim().to_string()).filter(|h| {
                    ["https://", "http://", "mailto:"]
                        .iter()
                        .any(|k| h.get(..k.len()).is_some_and(|b| b.eq_ignore_ascii_case(k)))
                });
                self.mark(tag, to.map_or(Mark::None, Mark::Link));
            }
            // Some programs put everything in a <b> that is not bold.
            "b" | "strong" => {
                let on = !style.contains("font-weight:normal") && !style.contains("font-weight:400");
                self.worth |= on;
                self.mark(tag, if on { Mark::Round("**") } else { Mark::None });
            }
            "i" | "em" => {
                self.worth = true;
                self.mark(tag, Mark::Round("*"));
            }
            "s" | "del" | "strike" => {
                self.worth = true;
                self.mark(tag, Mark::Round("~~"));
            }
            "code" | "kbd" | "samp" => {
                self.worth = true;
                self.mark(tag, Mark::Round("`"));
            }
            "span" => {
                let m =
                    if ["bold", "600", "700", "800", "900"].iter().any(|w| style.contains(&format!("font-weight:{w}")))
                    {
                        Mark::Round("**")
                    } else if style.contains("font-style:italic") {
                        Mark::Round("*")
                    } else if style.contains("line-through") {
                        Mark::Round("~~")
                    } else {
                        Mark::None
                    };
                self.mark(tag, m);
            }
            _ => {}
        }
    }
    fn close(&mut self, tag: &str) {
        match tag {
            "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "figure" | "article" | "section" | "header" | "footer"
            | "dl" => {
                self.part();
                if tag.starts_with('h') {
                    self.head.clear();
                }
            }
            "div" | "dt" | "dd" | "li" | "main" | "aside" | "nav" | "address" => {
                self.end_line();
                if tag == "li" {
                    self.head.clear();
                }
            }
            "blockquote" => {
                self.part();
                self.quotes = self.quotes.saturating_sub(1);
            }
            "ul" | "ol" | "menu" => {
                self.end_line();
                self.lists.pop();
                if self.lists.is_empty() {
                    self.gap = true;
                }
            }
            "pre" if self.pre => {
                if !self.line.is_empty() {
                    self.put_code();
                }
                self.pre = false;
                self.out.push_str("```\n");
                self.gap = true;
            }
            "td" | "th" if self.tables == 1 && self.cell => {
                let opens = std::mem::take(&mut self.opens);
                for o in opens.iter().rev() {
                    self.round(o);
                }
                self.cell = false;
                let said = std::mem::take(&mut self.line).trim().replace('|', "\\|");
                if let Some(r) = self.rows.last_mut() {
                    r.push(said);
                }
            }
            "table" => {
                if self.tables == 1 {
                    self.close("td");
                    self.table();
                }
                self.tables = self.tables.saturating_sub(1);
            }
            _ => {
                if let Some(i) = self.opens.iter().rposition(|o| o.tag == tag) {
                    let o = self.opens.remove(i);
                    self.round(&o);
                }
            }
        }
    }
    fn table(&mut self) {
        let mut rows = std::mem::take(&mut self.rows);
        rows.retain(|r| r.iter().any(|c| !c.is_empty()));
        let wide = rows.iter().map(Vec::len).max().unwrap_or(0);
        // One column or one row is there for the looks of the page.
        if wide < 2 || rows.len() < 2 {
            for c in rows.into_iter().flatten() {
                self.line = c;
                self.end_line();
            }
            self.gap = true;
            return;
        }
        self.worth = true;
        for r in &mut rows {
            r.resize(wide, String::new());
        }
        let long = |s: &str| s.chars().count();
        // Very wide cells are not lined up with spaces.
        let widths: Vec<usize> =
            (0..wide).map(|i| rows.iter().map(|r| long(&r[i])).max().unwrap_or(0).clamp(3, 40)).collect();
        let named = self.named || !rows[0].iter().any(|c| c.starts_with(|c: char| c.is_ascii_digit() || c == '-'));
        if !self.out.is_empty() && !self.out.ends_with("\n\n") {
            self.out.push('\n');
        }
        for (n, r) in rows.iter().enumerate() {
            let cells: Vec<String> =
                r.iter().zip(&widths).map(|(c, w)| format!("{c}{}", " ".repeat(w.saturating_sub(long(c))))).collect();
            self.out.push_str(&format!("| {} |\n", cells.join(" | ")));
            if n == 0 && named {
                self.out.push_str(&format!(
                    "| {} |\n",
                    widths.iter().map(|w| "-".repeat(*w)).collect::<Vec<_>>().join(" | ")
                ));
            }
        }
        self.gap = true;
    }
}

#[cfg(test)]
mod tests {
    use super::from_web;
    #[track_caller]
    fn is(html: &str, md: &str) {
        assert_eq!(from_web(html).as_deref(), Some(md), "{html}");
    }
    #[test]
    fn what_a_page_has() {
        is(
            "<h2>Bread</h2><p>Mix <b>slowly</b>, says <a href=\"https://a.b/c?x=1&amp;y=2\">Ana</a>.</p><ul><li>flour</li><li>water<ul><li>cold</li></ul></li></ul><p>Done</p>",
            "## Bread\n\nMix **slowly**, says [Ana](https://a.b/c?x=1&y=2).\n\n- flour\n- water\n  - cold\n\nDone",
        );
        is("<ol start=3><li><p>a</p></li><li>b<ol><li>c</li></ol></li></ol>", "3. a\n4. b\n   1. c");
        is(
            "<ul><li><input type=\"checkbox\" checked> tea</li><li><input type=checkbox>milk</li></ul>",
            "- [x] tea\n- [ ] milk",
        );
        is("<p>one<br><i>two </i>three</p><blockquote><p>said</p></blockquote>", "one\n*two* three\n\n> said");
        is(
            "<p>Run <code>make</code></p><pre><code>if a &lt; b {\n    c\n}\n</code></pre><p>x</p>",
            "Run `make`\n\n```\nif a < b {\n    c\n}\n```\n\nx",
        );
    }
    #[test]
    fn tables() {
        is(
            "<table><tr><th>what<th>cost</tr><tr><td>rope</td><td><p>2.50 EUR</p></td></tr></table>",
            "| what | cost     |\n| ---- | -------- |\n| rope | 2.50 EUR |\n",
        );
        is("<table><tr><td>1<td>2<tr><td>3<td>4</table>", "| 1   | 2   |\n| 3   | 4   |\n");
        assert_eq!(from_web("<table><tr><td>only one</td></tr></table>"), None);
    }
    #[test]
    fn nothing_that_plain_text_would_lose() {
        for no in [
            "",
            "words",
            "<div style=\"font-family: monospace; white-space: pre;\"><div><span style=\"color:#fff\">let</span> a = 1;</div></div>",
            "<meta charset=utf-8><b style=\"font-weight:normal;\"><p>a</p></b>",
            "<script>var a = '<b>x</b>';</script>x",
        ] {
            assert_eq!(from_web(no), None, "{no}");
        }
    }
    #[test]
    fn strange_pages() {
        is("<a href='https://a.b/'>https://a.b</a>", "https://a.b/");
        is("<a href='javascript:x()'>a</a> <b>b</b> 1 < 2 &unknown; <a href=/c>c</a>", "a **b** 1 < 2 &unknown; c");
        is("<a href='https://a.b/c_(d)'>c</a>", "[c](https://a.b/c_%28d%29)");
        is("<b>a<p>b</b>", "**a**\n\n**b**");
        for odd in [
            "<",
            "<a",
            "<a href=",
            "<li><li>",
            "</ul></table></td>",
            "<td>x",
            "<table><td><table><td>x",
            "<pre>",
            "<a =\"\" = = href=x>y",
            "<b>é",
            "&#x110000;&#;&",
            "<script>",
            "<p title='a>b'>é</p>",
        ] {
            let _ = from_web(odd);
        }
    }
}
