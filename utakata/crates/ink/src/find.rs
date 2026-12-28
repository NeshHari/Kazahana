//! Find and replace.
use crate::walk::whole;
use regex::{Regex, RegexBuilder};
use std::ops::Range;

/// What to look for. By default plain text, ignoring case.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Find {
    pub what: String,
    /// Case matters.
    pub exact: bool,
    /// Whole words only.
    pub words: bool,
    /// `what` is a regular expression: `\d+`, `^- `, `(a|b)`.
    pub pattern: bool,
    /// Only within these ranges; everywhere if there are none.
    pub within: Vec<Range<usize>>,
}

impl Find {
    pub fn plain(what: &str) -> Find {
        Find { what: what.into(), ..Find::default() }
    }

    /// Compile once and use it often: compiling a pattern is slow.
    pub fn ready(&self) -> Result<Finder, String> {
        let what = if self.pattern { self.what.clone() } else { regex::escape(&self.what) };
        let what = if self.words { format!(r"\b{{start-half}}(?:{what})\b{{end-half}}") } else { what };
        let re = RegexBuilder::new(&what)
            .case_insensitive(!self.exact)
            .multi_line(true)
            .size_limit(4 << 20)
            .build()
            .map_err(|e| match e {
                regex::Error::CompiledTooBig(_) => "This pattern is too large".to_string(),
                _ => format!("This pattern has a mistake: {}", last_line(&e.to_string())),
            })?;
        Ok(Finder { re, empty: self.what.is_empty(), within: self.within.clone() })
    }
}
fn last_line(s: &str) -> String {
    s.lines().last().unwrap_or("").trim_start_matches("error: ").to_string()
}

pub struct Finder {
    re: Regex,
    empty: bool,
    within: Vec<Range<usize>>,
}
impl Finder {
    pub fn all<'a>(&'a self, t: &'a str) -> impl Iterator<Item = Range<usize>> + 'a {
        self.from(t, 0)
    }
    /// Matches that begin at `at` or later. Never half a character, and never empty.
    pub fn from<'a>(&'a self, t: &'a str, at: usize) -> impl Iterator<Item = Range<usize>> + 'a {
        let mut at = if self.empty { None } else { Some(at) };
        std::iter::from_fn(move || {
            loop {
                let m = self.re.find_at(t, at.filter(|p| *p <= t.len())?)?.range();
                let good = !m.is_empty()
                    && whole(t, m.start)
                    && whole(t, m.end)
                    && (self.within.is_empty() || self.within.iter().any(|w| w.start <= m.start && m.end <= w.end));
                at = Some(if good { m.end } else { m.start + t[m.start..].chars().next().map_or(1, char::len_utf8) });
                if good {
                    return Some(m);
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn all(f: Find, t: &str) -> Vec<String> {
        f.ready().unwrap().all(t).map(|r| t[r].to_string()).collect()
    }
    #[test]
    fn ways_to_find() {
        let t = "Café cafés CAFÉ e\u{301}e a.b c++ C++x";
        assert_eq!(all(Find::plain("café"), t), ["Café", "café", "CAFÉ"]);
        assert_eq!(all(Find { exact: true, ..Find::plain("café") }, t), ["café"]);
        assert_eq!(all(Find { words: true, ..Find::plain("café") }, t), ["Café", "CAFÉ"]);
        assert_eq!(all(Find { words: true, ..Find::plain("c++") }, t), ["c++"]);
        assert_eq!(all(Find::plain("."), t), ["."]);
        // An e followed by a combining accent is another letter.
        assert_eq!(all(Find { exact: true, ..Find::plain("e") }, "e\u{301}e"), ["e"]);
        assert_eq!(all(Find { pattern: true, ..Find::plain(r"\b\w\.\w") }, t), ["a.b"]);
        assert_eq!(all(Find { pattern: true, ..Find::plain("x*") }, "axxb"), ["xx"]);
        assert!(all(Find::plain(""), t).is_empty());
        assert_eq!(all(Find { within: vec![2..3, 3..9], ..Find::plain("a") }, "a aa aa aa"), ["a"; 5]);
        assert!(Find { pattern: true, ..Find::plain("(") }.ready().is_err());
    }
}
