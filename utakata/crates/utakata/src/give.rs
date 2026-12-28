//! Exporting notes: as they are, as text with the answers in it, or as a page
//! that any browser can show and print.
use crate::notes;
use crate::settings::Settings;
use crate::util::*;
use std::path::{Path, PathBuf};
use utakata_keep::Note;

pub const KINDS: [&str; 3] = ["md", "txt", "html"];

pub fn made(n: &Note, kind: &str, s: &Settings) -> Result<String, String> {
    Ok(match kind {
        "md" => n.text.clone(),
        "txt" => plain(n, s),
        "html" => page(n, s),
        "pdf" => return Err("Utakata cannot write PDF. Export the note as html and print it from a browser".into()),
        _ => return Err(format!("A note can be exported as {}", KINDS.join(", "))),
    })
}

/// Saves the note and returns where: in the downloads folder unless `to` says otherwise.
/// In a folder it never writes over a file that is there.
pub fn save(n: &Note, kind: &str, to: Option<&Path>, s: &Settings) -> Result<PathBuf, String> {
    let text = made(n, kind, s)?;
    let path = match to {
        Some(p) if !p.is_dir() => p.to_path_buf(),
        dir => {
            let dir = dir
                .map(Path::to_path_buf)
                .unwrap_or_else(|| var("XDG_DOWNLOAD_DIR").map(|d| spread(&d)).unwrap_or_else(downloads));
            let name = safe(&notes::called(n));
            (1..)
                .map(|i| dir.join(if i == 1 { format!("{name}.{kind}") } else { format!("{name} {i}.{kind}") }))
                .find(|p| !p.exists())
                .unwrap_or(dir)
        }
    };
    write(&path, text.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}
/// A title as a file name that works on every system.
fn safe(title: &str) -> String {
    let name: String =
        title.chars().map(|c| if c.is_control() || "/\\:*?\"<>|".contains(c) { ' ' } else { c }).take(60).collect();
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ").trim_matches('.').trim().to_string();
    if name.is_empty() { "note".into() } else { name }
}
/// "~/Downloads/x.md"
pub fn short(path: &Path) -> String {
    match path.strip_prefix(home()) {
        Ok(p) => format!("~/{}", p.display()),
        Err(_) => path.display().to_string(),
    }
}

fn answers(n: &Note, s: &Settings) -> (Vec<Option<String>>, Option<String>) {
    let good = |a: &Option<utakata_think::Answer>| a.as_ref().filter(|a| a.good).map(|a| a.shown.clone());
    notes::reading(&n.text, &[], s, |r| (r.lines.iter().map(|l| good(&l.answer)).collect(), good(&r.foot)))
}

fn plain(n: &Note, s: &Settings) -> String {
    let (each, foot) = answers(n, s);
    let mut all = String::new();
    for (i, l) in n.text.lines().enumerate() {
        all += l;
        if let Some(a) = each.get(i).and_then(Option::as_ref) {
            all += &format!("{} {a}", if l.trim_end().ends_with('=') { "" } else { "  =" });
        }
        all.push('\n');
    }
    if let Some(f) = foot {
        all += &format!("\n{f}\n");
    }
    all
}

fn escaped(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The marks inside a line: code, bold, italic, struck out, highlighted, links.
fn inside(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(c) = rest.chars().next() {
        let mark = [("`", "code"), ("**", "strong"), ("~~", "s"), ("==", "mark"), ("*", "em"), ("_", "em")]
            .into_iter()
            .find_map(|(m, tag)| {
                let after = rest.strip_prefix(m)?;
                // "2 * 3 * 4" and snake_case are not marks.
                if m == "_" && out.chars().last().is_some_and(char::is_alphanumeric) {
                    return None;
                }
                let end = after.find(m)?;
                let within = &after[..end];
                (!within.is_empty() && !within.starts_with(' ') && !within.ends_with(' '))
                    .then(|| (tag, within, &after[end + m.len()..]))
            });
        if let Some((tag, within, after)) = mark {
            let within = if tag == "code" { escaped(within) } else { inside(within) };
            out += &format!("<{tag}>{within}</{tag}>");
            rest = after;
        } else if let Some((shown, to, after)) = named_link(rest) {
            out += &format!("<a href=\"{}\">{}</a>", escaped(to), escaped(shown));
            rest = after;
        } else if rest.starts_with("https://") || rest.starts_with("http://") {
            let end = rest.find(|c: char| c.is_whitespace() || "<>\"".contains(c)).unwrap_or(rest.len());
            let to = rest[..end].trim_end_matches(['.', ',', ')', ';', '!', '?']);
            out += &format!("<a href=\"{0}\">{0}</a>", escaped(to));
            rest = &rest[to.len()..];
        } else {
            out += &escaped(&rest[..c.len_utf8()]);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}
/// [shown](where), for places a page may lead to.
fn named_link(s: &str) -> Option<(&str, &str, &str)> {
    let (shown, after) = s.strip_prefix('[')?.split_once("](")?;
    let (to, rest) = after.split_once(')')?;
    (!shown.contains(['[', '\n']) && ["https://", "http://", "mailto:"].iter().any(|p| to.starts_with(p)))
        .then_some((shown, to, rest))
}

const LOOK: &str = "body{font:16px/1.6 Inter,system-ui,sans-serif;max-width:42em;margin:3em auto;padding:0 1em;color:#222;background:#fff}h1,h2,h3{line-height:1.2}p{margin:.2em 0;min-height:1em}pre{background:#f4f4f4;padding:1em;overflow:auto}code{font-family:'JetBrains Mono',monospace;font-size:.9em}.answer{float:right;font-weight:600;padding-left:1em}.foot{text-align:right;font-weight:600;border-top:1px solid #ccc}table{border-collapse:collapse;margin:1em 0}td,th{border:1px solid #ccc;padding:.3em .7em;text-align:left}ul{list-style:none;padding-left:1.4em;margin:0}.done{color:#888;text-decoration:line-through}@media(prefers-color-scheme:dark){body{color:#ddd;background:#1b1b1f}pre{background:#26262c}}@media print{body{margin:0;max-width:none;color:#000;background:#fff}}";

fn page(n: &Note, s: &Settings) -> String {
    let (each, foot) = answers(n, s);
    let (mut body, mut code, mut depth, mut rows) = (String::new(), false, 0usize, 0usize);
    for (i, l) in n.text.lines().enumerate() {
        let t = l.trim();
        if t.starts_with("```") {
            code = !code;
            body += if code { "<pre><code>" } else { "</code></pre>\n" };
            continue;
        }
        if code {
            body += &(escaped(l) + "\n");
            continue;
        }
        if rows > 0 && !t.starts_with('|') {
            body += "</table>\n";
            rows = 0;
        }
        let item = ["- ", "* ", "+ "].iter().find_map(|m| t.strip_prefix(m));
        let deep = if item.is_some() {
            1 + l.chars().take_while(|c| c.is_whitespace()).map(|c| if c == '\t' { 4 } else { 1 }).sum::<usize>() / 2
        } else {
            0
        };
        while depth < deep {
            body += "<ul>";
            depth += 1
        }
        while depth > deep {
            body += "</ul>\n";
            depth -= 1
        }
        let answer = each
            .get(i)
            .and_then(Option::as_ref)
            .map(|a| format!("<span class=\"answer\">{}</span>", escaped(a)))
            .unwrap_or_default();
        let level = t.chars().take_while(|c| *c == '#').count();
        body += &if let Some(item) = item {
            match (item.strip_prefix("[ ] "), item.strip_prefix("[x] ").or(item.strip_prefix("[X] "))) {
                (Some(o), _) => format!("<li>☐ {}{answer}</li>\n", inside(o)),
                (_, Some(d)) => format!("<li class=\"done\">☑ {}{answer}</li>\n", inside(d)),
                _ => format!("<li>• {}{answer}</li>\n", inside(item)),
            }
        } else if (1..=6).contains(&level) && t[level..].starts_with(' ') {
            format!("<h{level}>{}</h{level}>\n", inside(t[level..].trim()))
        } else if t.starts_with('|') && t.len() > 1 {
            let cells: Vec<&str> = t.trim_matches('|').split('|').map(str::trim).collect();
            if cells.iter().all(|c| !c.is_empty() && c.chars().all(|c| "-: ".contains(c))) {
                continue;
            }
            rows += 1;
            let tag = if rows == 1 { "th" } else { "td" };
            let cells: String = cells.iter().map(|c| format!("<{tag}>{}</{tag}>", inside(c))).collect();
            format!("{}<tr>{cells}</tr>\n", if rows == 1 { "<table>" } else { "" })
        } else {
            format!("<p>{answer}{}</p>\n", inside(l))
        };
    }
    if code {
        body += "</code></pre>\n"
    }
    if rows > 0 {
        body += "</table>\n"
    }
    body += &"</ul>".repeat(depth);
    if let Some(f) = foot {
        body += &format!("<p class=\"foot\">{}</p>\n", escaped(&f))
    }
    format!(
        "<!doctype html>\n<html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><title>{}</title><style>{LOOK}</style></head><body>\n{body}</body></html>\n",
        escaped(&notes::called(n))
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn note(text: &str) -> Note {
        Note {
            id: "n".into(),
            text: text.into(),
            made: 0,
            changed: 0,
            slot: None,
            locked: false,
            goes: None,
            thrown: None,
        }
    }
    #[test]
    fn a_line_as_a_page_has_it() {
        assert_eq!(
            inside("a **b _c_** `<x>` 2 * 3 * 4 snake_case_x"),
            "a <strong>b <em>c</em></strong> <code>&lt;x&gt;</code> 2 * 3 * 4 snake_case_x"
        );
        assert_eq!(
            inside("see https://a.org/b?c=1&d. ok"),
            "see <a href=\"https://a.org/b?c=1&amp;d\">https://a.org/b?c=1&amp;d</a>. ok"
        );
        assert_eq!(inside("[x](javascript:1) [y](https://a.org)"), "[x](javascript:1) <a href=\"https://a.org\">y</a>");
        assert_eq!(inside("**never closed é"), "**never closed é");
    }
    #[test]
    fn a_page_is_closed_where_it_was_opened() {
        let p = page(
            &note("# T <b>\n- a\n  - [x] b\n\n| a | b |\n| - | -: |\n| 1 | 2 |\n```\n<i>\n"),
            &Settings::default(),
        );
        for tag in ["ul", "table", "pre", "code", "h1", "tr", "li"] {
            assert_eq!(
                p.matches(&format!("<{tag}>")).count() + p.matches(&format!("<{tag} ")).count(),
                p.matches(&format!("</{tag}>")).count(),
                "{tag}\n{p}"
            );
        }
        assert!(p.contains("&lt;b&gt;") && p.contains("&lt;i&gt;") && !p.contains("<i>"));
    }
    #[test]
    fn names_of_files() {
        assert_eq!(safe("a/b: \"c\"\n"), "a b c");
        assert_eq!(safe("../.."), "note");
        assert_eq!(safe("  "), "note");
    }
}
