//! The Markdown in a line: headings, bullets, boxes, bold and so on, links.
use crate::{Span, Style};
use std::ops::Range;

/// A line longer than this is data, not a sentence: the rest of it stays plain.
pub const LONGEST: usize = 10_000;
/// The furthest apart that two marks belong together.
const REACH: usize = 1000;

#[derive(Debug, Default)]
pub struct Marks {
    pub spans: Vec<Span>,
    pub tick: Option<bool>,
    /// Where the words begin, after a bullet, a box or the marks of a heading.
    pub body: usize,
    /// Where the words end, before a comment.
    pub end: usize,
    pub heading: bool,
}

/// How many words a text has. What makes a line a list, a box, a quote or a heading is no word: ticking a box adds none.
pub fn word_count(text: &str) -> usize {
    let one = |line: &str| {
        let mut l = line.trim_start().trim_start_matches(['>', ' ']);
        let number = l.trim_start_matches(|c: char| c.is_ascii_digit());
        let after = match l.len() - number.len() {
            0 => l.strip_prefix(['-', '*', '+', '•']),
            1..=9 => number.strip_prefix(['.', ')']),
            _ => None,
        };
        if let Some(item) = after.filter(|r| r.is_empty() || r.starts_with(' ')) {
            l = item.trim_start();
            l = ["[x]", "[X]"]
                .iter()
                .find_map(|b| l.strip_prefix(b))
                .filter(|r| r.is_empty() || r.starts_with(' '))
                .unwrap_or(l);
        }
        l.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).count()
    };
    text.lines().map(one).sum()
}

/// `line` up to `n` bytes, never cutting a character in two.
pub fn upto(line: &str, n: usize) -> &str {
    if line.len() <= n {
        line
    } else {
        let mut n = n;
        while !line.is_char_boundary(n) {
            n -= 1;
        }
        &line[..n]
    }
}

/// "- ", "* ", "+ ", "• ", "1. ", "1) ": the length of the bullet or number.
fn point(s: &str) -> usize {
    let b = s.as_bytes();
    if b.len() > 1 && matches!(b[0], b'-' | b'*' | b'+') && b[1] == b' ' {
        return 2;
    }
    if s.starts_with("• ") {
        return "• ".len();
    }
    let n = b.iter().take_while(|c| c.is_ascii_digit()).count();
    if (1..=4).contains(&n) && matches!(b.get(n), Some(b'.' | b')')) && b.get(n + 1) == Some(&b' ') { n + 2 } else { 0 }
}
fn tick(s: &str) -> Option<bool> {
    let b = s.as_bytes();
    if b.len() < 3 || b[0] != b'[' || b[2] != b']' || b.len() > 3 && b[3] != b' ' {
        return None;
    }
    match b[1] {
        b' ' => Some(false),
        b'x' | b'X' => Some(true),
        _ => None,
    }
}
/// The width of the space before a line. How deep that nests it depends on the lines above.
pub fn indent(line: &str) -> usize {
    line.bytes().take_while(|c| *c == b' ' || *c == b'\t').map(|c| if c == b'\t' { 4 } else { 1 }).sum()
}

/// `inline` is false for a sum, where a star is a sign.
pub fn read(line: &str, inline: bool) -> Marks {
    let line = upto(line, LONGEST).trim_end_matches('\r');
    let mut m = Marks { end: line.len(), ..Marks::default() };
    let mut at = line.len() - line.trim_start().len();
    let rest = &line[at..];
    let hashes = rest.bytes().take_while(|c| *c == b'#').count();
    if (1..=6).contains(&hashes) && rest[hashes..].starts_with(' ') {
        m.spans.push(Span { at: at..at + hashes + 1, style: Style::Mark });
        at += hashes + 1;
        m.heading = true;
        if at < line.len() {
            m.spans.push(Span { at: at..line.len(), style: Style::Heading(hashes as u8) });
        }
    } else if rest.len() > 2 && b"-*_".iter().any(|c| rest.trim_end().bytes().all(|b| b == *c)) {
        m.spans.push(Span { at: at..line.len(), style: Style::Mark });
        m.body = line.len();
        m.heading = true;
        return m;
    } else {
        while line[at..].starts_with("> ") {
            m.spans.push(Span { at: at..at + 2, style: Style::Mark });
            at += 2;
        }
        let n = point(&line[at..]);
        m.tick = tick(&line[at + n..]);
        if m.tick.is_some() {
            let end = (at + n + 4).min(line.len());
            m.spans.push(Span { at: at..end, style: Style::Mark });
            at = end;
        } else if n > 0 {
            // A dot is drawn instead of the bullet; a number stays.
            let numbered = line.as_bytes()[at].is_ascii_digit();
            m.spans.push(if numbered {
                Span { at: at..at + n - 1, style: Style::Sign }
            } else {
                Span { at: at..at + n, style: Style::Mark }
            });
            at += n;
        }
    }
    m.body = at;
    words(line, at..line.len(), inline, 0, &mut m);
    m
}

fn words(line: &str, within: Range<usize>, inline: bool, deep: u8, m: &mut Marks) {
    let b = line.as_bytes();
    let end = within.end;
    let mut at = within.start;
    let start = at;
    let mark = |m: &mut Marks, at: Range<usize>, style: Style| m.spans.push(Span { at, style });
    // Where `what` comes next, if that is not too far away.
    let find = |from: usize, what: &str| -> Option<usize> {
        let far = upto(&line[from..end], REACH);
        far.find(what).map(|i| from + i)
    };
    while at < end {
        let c = b[at];
        let before = at == start || !(b[at - 1].is_ascii_alphanumeric() || b[at - 1] >= 0x80);
        match c {
            b'/' if b.get(at + 1) == Some(&b'/') && (at == start || b[at - 1].is_ascii_whitespace()) && deep == 0 => {
                mark(m, at..end, Style::Aside);
                m.end = at;
                return;
            }
            b'\\' => {
                at += 1;
            }
            b'`' if inline => {
                if let Some(close) = find(at + 1, "`").filter(|c| *c > at + 1) {
                    mark(m, at..at + 1, Style::Mark);
                    mark(m, at + 1..close, Style::Code);
                    mark(m, close..close + 1, Style::Mark);
                    at = close + 1;
                    continue;
                }
            }
            // A picture. Without a name, its path is shown.
            b'!' if inline && b.get(at + 1) == Some(&b'[') && at + 1 < end => {
                if let Some(mid) = find(at + 2, "](")
                    && !line[at + 2..mid].contains('[')
                    && let Some(close) = find(mid + 2, ")")
                    && !line[mid + 2..close].trim().is_empty()
                {
                    let seen = if mid > at + 2 { at + 2..mid } else { mid + 2..close };
                    mark(m, at..seen.start, Style::Mark);
                    mark(m, seen.clone(), Style::Link(line[mid + 2..close].trim().into()));
                    mark(m, seen.end..close + 1, Style::Mark);
                    at = close + 1;
                    continue;
                }
            }
            b'[' if line[at..end].starts_with("[[") => {
                if let Some(close) = find(at + 2, "]]").filter(|c| *c > at + 2) {
                    let to = line[at + 2..close].trim().to_string();
                    mark(m, at..at + 2, Style::Mark);
                    mark(m, at + 2..close, Style::Link(format!("[[{to}]]")));
                    mark(m, close..close + 2, Style::Mark);
                    at = close + 2;
                    continue;
                }
            }
            b'[' if inline => {
                if let Some(mid) = find(at + 1, "](")
                    && !line[at + 1..mid].contains('[')
                    && let Some(close) = find(mid + 2, ")")
                    && mid > at + 1
                {
                    mark(m, at..at + 1, Style::Mark);
                    mark(m, at + 1..mid, Style::Link(line[mid + 2..close].trim().into()));
                    mark(m, mid..close + 1, Style::Mark);
                    at = close + 1;
                    continue;
                }
            }
            b'h' | b'w' | b'm' if before => {
                let rest = &line[at..end];
                if ["https://", "http://", "www.", "mailto:"]
                    .iter()
                    .any(|p| rest.starts_with(p) && rest.len() > p.len())
                {
                    let n = rest
                        .find(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '`'))
                        .unwrap_or(rest.len());
                    // Punctuation at the end belongs to the sentence, and so does a closing bracket
                    // that was opened before the link.
                    let mut url = rest[..n].trim_end_matches(['.', ',', ';', ':', '!', '?', '\'', '*', '_']);
                    while url.ends_with(')') && url.matches(')').count() > url.matches('(').count() {
                        url = &url[..url.len() - 1];
                    }
                    if url.len() > 5 {
                        mark(
                            m,
                            at..at + url.len(),
                            Style::Link(if url.starts_with("www.") { format!("https://{url}") } else { url.into() }),
                        );
                        at += url.len();
                        continue;
                    }
                }
            }
            b'*' | b'_' | b'~' if inline && deep < 4 => {
                let two = b.get(at + 1) == Some(&c) && at + 1 < end;
                let n = if two { 2 } else { 1 };
                let style = match (c, two) {
                    (b'*', true) => Style::Bold,
                    (b'_', true) => Style::Underlined,
                    (b'~', true) => Style::Struck,
                    (b'~', false) => {
                        at += 1;
                        continue;
                    }
                    _ => Style::Italic,
                };
                let opens = b.get(at + n).is_some_and(|x| !x.is_ascii_whitespace() && *x != c)
                    && at + n < end
                    && (c != b'_' || before);
                if opens {
                    let what = &line[at..at + n];
                    let mut from = at + n;
                    let mut close = None;
                    while let Some(i) = find(from, what) {
                        if i > at + REACH {
                            break;
                        }
                        let run = b[i..end].iter().take_while(|x| **x == c).count();
                        let word_after = b.get(i + run).is_some_and(|x| x.is_ascii_alphanumeric());
                        if !b[i - 1].is_ascii_whitespace() && (run == n || run == 3) && !(c == b'_' && word_after) {
                            close = Some(if run == 3 { i + 3 - n } else { i });
                            break;
                        }
                        from = i + run;
                        if from >= end {
                            break;
                        }
                    }
                    if let Some(i) = close {
                        mark(m, at..at + n, Style::Mark);
                        mark(m, at + n..i, style);
                        words(line, at + n..i, inline, deep + 1, m);
                        mark(m, i..i + n, Style::Mark);
                        at = i + n;
                        continue;
                    }
                }
                at += b[at..end].iter().take_while(|x| **x == c).count();
                continue;
            }
            _ => {}
        }
        at += line[at..].chars().next().map_or(1, char::len_utf8);
    }
}

/// A link as it is shown: without "https://" and "www.", and shortened if it is long.
pub fn short(link: &str) -> String {
    if let Some(title) = link.strip_prefix("[[") {
        return title.trim_end_matches("]]").into();
    }
    let s = ["https://", "http://", "mailto:"].iter().find_map(|p| link.strip_prefix(p)).unwrap_or(link);
    let s = s.strip_prefix("www.").unwrap_or(s).trim_end_matches('/');
    if s.chars().count() <= 32 {
        return s.into();
    }
    let clean = s.split(['?', '#']).next().unwrap_or(s).trim_end_matches('/');
    let (host, path) = clean.split_once('/').unwrap_or((clean, ""));
    let cut = |s: &str, n: usize| {
        if s.chars().count() > n { s.chars().take(n - 1).chain(['…']).collect() } else { s.to_string() }
    };
    let last = path.rsplit('/').next().unwrap_or("");
    match (path.contains('/'), last.is_empty()) {
        (_, true) => cut(host, 40),
        (true, _) => format!("{}/…/{}", cut(host, 40), cut(last, 24)),
        _ => format!("{}/{}", cut(host, 40), cut(last, 24)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn seen(line: &str) -> String {
        read(line, true)
            .spans
            .iter()
            .map(|s| format!("{:?}<{}>", s.style, &line[s.at.clone()]))
            .collect::<Vec<_>>()
            .join(" ")
    }
    #[test]
    fn marks() {
        assert_eq!(seen("## A *b*"), "Mark<## > Heading(2)<A *b*> Mark<*> Italic<b> Mark<*>");
        assert_eq!(seen("**a _b_** c"), "Mark<**> Bold<a _b_> Mark<_> Italic<b> Mark<_> Mark<**>");
        assert_eq!(seen("***x***"), "");
        assert_eq!(seen("snake_case_name 2 * 3 * 4 ~5"), "");
        assert_eq!(
            seen("~~no~~ __yes__ `a*b*`"),
            "Mark<~~> Struck<no> Mark<~~> Mark<__> Underlined<yes> Mark<__> Mark<`> Code<a*b*> Mark<`>"
        );
        assert_eq!(seen("a // b *c*"), "Aside<// b *c*>");
    }
    #[test]
    fn links() {
        assert_eq!(
            seen("see https://a.b/c_d_e (www.x.org)."),
            "Link(\"https://a.b/c_d_e\")<https://a.b/c_d_e> Link(\"https://www.x.org\")<www.x.org>"
        );
        assert_eq!(
            seen("[a](http://b) [[Trip]]"),
            "Mark<[> Link(\"http://b\")<a> Mark<](http://b)> Mark<[[> Link(\"[[Trip]]\")<Trip> Mark<]]>"
        );
        assert_eq!(seen("a ![cat](c.png)"), "Mark<![> Link(\"c.png\")<cat> Mark<](c.png)>");
        assert_eq!(seen("![](c.png)"), "Mark<![](> Link(\"c.png\")<c.png> Mark<)>");
        assert_eq!(short("https://www.example.com/"), "example.com");
        assert_eq!(
            short("https://example.com/a/very/long/way/to/the/page.html?with=things"),
            "example.com/…/page.html"
        );
        assert_eq!(short("[[Trip]]"), "Trip");
    }
    #[test]
    fn lists() {
        let m = read("  - [x] milk", true);
        assert_eq!((m.tick, m.body), (Some(true), 8));
        assert_eq!(seen("  - [x] milk"), "Mark<- [x] >");
        assert_eq!(seen("- milk"), "Mark<- >");
        assert_eq!(seen("• milk"), "Mark<• >");
        assert_eq!(seen("2. milk"), "Sign<2.>");
        assert_eq!(read("[ ] a", true).tick, Some(false));
        assert_eq!(read("- [y] a", true).tick, None);
        assert_eq!(read("12. a", true).body, 4);
        assert_eq!(read("- [ ]", true).body, 5);
    }
}
