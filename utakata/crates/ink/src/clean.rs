//! Turns pasted text into plain text: without the special spaces and invisible characters that web
//! pages and office programs put in.

pub(crate) fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut all = s.chars().peekable();
    while let Some(c) = all.next() {
        match c {
            '\r' => {
                if all.peek() != Some(&'\n') {
                    out.push('\n');
                }
            }
            '\u{2028}' | '\u{2029}' | '\u{85}' | '\u{b}' | '\u{c}' => out.push('\n'),
            '\t' | '\n' => out.push(c),
            // Wide, narrow and non-breaking spaces.
            '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{202f}' | '\u{205f}' | '\u{3000}' => out.push(' '),
            // Invisible: soft hyphens, byte order marks, zero-width breaks. The two joiners stay,
            // since emoji and Persian need them, and so do the marks of direction.
            '\u{ad}' | '\u{200b}' | '\u{2060}' | '\u{feff}' | '\u{fffc}' => {}
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// Turns a list from any program into Markdown. `None` if a line of it is not a list item.
pub(crate) fn list(s: &str) -> Option<Vec<(usize, String, String)>> {
    let mut items = vec![];
    for line in s.lines().filter(|l| !l.trim().is_empty()) {
        let body = line.trim_start();
        let wide = crate::list::width(&line[..line.len() - body.len()]);
        let mut rest = body;
        let mut point = String::new();
        const POINTS: &[(&str, &str)] = &[
            ("•", "- "),
            ("◦", "- "),
            ("▪", "- "),
            ("▫", "- "),
            ("‣", "- "),
            ("⁃", "- "),
            ("●", "- "),
            ("○", "- "),
            ("■", "- "),
            ("·", "- "),
            ("–", "- "),
            ("—", "- "),
            ("☐", "- [ ] "),
            ("□", "- [ ] "),
            ("☑", "- [x] "),
            ("☒", "- [x] "),
            ("✓", "- [x] "),
            ("✔", "- [x] "),
            ("✅", "- [x] "),
        ];
        if let Some((sign, ours)) = POINTS.iter().find(|p| body.starts_with(p.0)) {
            let after = body[sign.len()..].trim_start_matches('\u{fe0f}');
            if after.starts_with([' ', '\t']) {
                (point, rest) = (ours.to_string(), after.trim_start());
            }
        } else if let Some(i) = crate::list::item(body, 0) {
            (point, rest) = (body[..i.head].to_string(), body[i.head..].trim_start());
            if !point.ends_with(' ') {
                point.push(' ');
            }
        } else if let Some((sign, after)) = body.split_once('\t') {
            // Office programs put a tab after the number.
            if let Some(i) = crate::list::item(&format!("{sign} x"), 0)
                && i.head == sign.len() + 1
            {
                (point, rest) = (format!("{sign} "), after);
            }
        }
        if point.is_empty() {
            return None;
        }
        items.push((wide, point, rest.trim_end().to_string()));
    }
    // Some begin a spoken line with a single dash.
    if items.is_empty() || (items.len() == 1 && s.trim_start().starts_with(['–', '—'])) {
        return None;
    }
    // Nested by steps, each to where the words above it begin.
    let mut above: Vec<(usize, usize)> = vec![];
    for (wide, point, _) in &mut items {
        while above.last().is_some_and(|a| a.0 >= *wide) {
            above.pop();
        }
        let ours = above.last().map_or(0, |a| a.1);
        above.push((*wide, ours + point.find(' ').map_or(2, |i| point[..i].chars().count() + 1)));
        *wide = ours;
    }
    Some(items)
}

/// A single link and nothing else.
pub(crate) fn link(s: &str) -> Option<String> {
    let s = s.trim();
    let known = ["https://", "http://", "mailto:", "file://", "ftp://"]
        .iter()
        .any(|k| s.get(..k.len()).is_some_and(|b| b.eq_ignore_ascii_case(k)) && s.len() > k.len());
    let www = s.starts_with("www.") && s[4..].contains('.');
    if !(known || www) || s.contains(|c: char| c.is_whitespace() || c == '<' || c == '>') {
        return None;
    }
    let s = if www { format!("https://{s}") } else { s.to_string() };
    Some(if s.contains(['(', ')']) { format!("<{s}>") } else { s })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cleaned() {
        assert_eq!(plain("a\u{a0}b\u{200b}c\r\nd\re\u{feff}\u{7}\u{2003}👩‍👧 می‌خواهم"), "a bc\nd\ne 👩‍👧 می‌خواهم");
        assert_eq!(link(" https://a.b/c_(d) ").as_deref(), Some("<https://a.b/c_(d)>"));
        assert_eq!(link("www.a.b").as_deref(), Some("https://www.a.b"));
        assert_eq!((link("https://a b"), link("word"), link("https://")), (None, None, None));
    }
    #[test]
    fn lists_of_others() {
        let l = list("• a\n\t◦ b\n\t◦ c\n☑ d\n1.\te\n").unwrap();
        let flat: Vec<_> = l.iter().map(|(w, p, t)| format!("{}{p}{t}", " ".repeat(*w))).collect();
        assert_eq!(flat, ["- a", "  - b", "  - c", "- [x] d", "1. e"]);
        assert_eq!(list("- a\nplain"), None);
        assert_eq!(list("– said she"), None);
        assert_eq!(list("– a\n– b").unwrap().len(), 2);
    }
}
