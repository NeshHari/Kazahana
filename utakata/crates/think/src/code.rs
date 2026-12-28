//! Syntax colours. One small scanner reads every language from the table below; a new language is a
//! new entry. It knows words, strings, numbers and comments, but no grammar: that is enough to read
//! by, and it can never be slow.
use crate::{
    Span, Style,
    marks::{LONGEST, upto},
};

struct Lang {
    names: &'static str,
    /// What begins a comment up to the end of the line.
    line: &'static [&'static str],
    /// A comment over several lines; `true` if they can be nested.
    block: Option<(&'static str, &'static str, bool)>,
    /// Strings: how one begins, how it ends, and whether it may go over several lines. The longer
    /// ones first.
    texts: &'static [(&'static str, &'static str, bool)],
    words: &'static str,
    /// Types and fixed values.
    kinds: &'static str,
    how: How,
}
#[derive(Clone, Copy, PartialEq, Default)]
struct How {
    /// A name with a capital first letter is a type.
    large: bool,
    /// "name:" or "name =" at the beginning of a line is a key.
    keys: Option<char>,
    /// Case does not matter.
    any_case: bool,
    /// A name may hold a "-".
    dash: bool,
    /// "$name" is a variable.
    dollar: bool,
    /// 'a' is a character, and 'a alone is something else.
    letter: bool,
}
const PLAIN: How = How { large: false, keys: None, any_case: false, dash: false, dollar: false, letter: false };
const TYPES: How = How { large: true, ..PLAIN };
const QUOTES: &[(&str, &str, bool)] = &[("\"", "\"", false), ("'", "'", false)];
const JS: &str = "async await break case catch class const continue debugger default delete do else export extends finally for from function get if import in instanceof let new of return set static super switch this throw try typeof var void while with yield as enum implements interface declare namespace type abstract private protected public readonly keyof satisfies";

const LANGS: &[Lang] = &[
    Lang {
        names: "rust rs",
        line: &["//"],
        block: Some(("/*", "*/", true)),
        texts: &[("r#\"", "\"#", true), ("\"", "\"", true)],
        how: How { letter: true, ..TYPES },
        words: "as async await break const continue crate dyn else enum extern fn for if impl in let loop match mod move mut pub ref return self static struct super trait type unsafe use where while",
        kinds: "bool char f32 f64 i8 i16 i32 i64 i128 isize str u8 u16 u32 u64 u128 usize true false",
    },
    Lang {
        names: "python py",
        line: &["#"],
        block: None,
        texts: &[("\"\"\"", "\"\"\"", true), ("'''", "'''", true), ("\"", "\"", false), ("'", "'", false)],
        how: TYPES,
        words: "and as assert async await break case class continue def del elif else except finally for from global if import in is lambda match nonlocal not or pass raise return try while with yield",
        kinds: "True False None self cls int float str bool bytes list dict set tuple",
    },
    Lang {
        names: "javascript js jsx mjs typescript ts tsx",
        line: &["//"],
        block: Some(("/*", "*/", false)),
        texts: &[("`", "`", true), ("\"", "\"", false), ("'", "'", false)],
        how: TYPES,
        words: JS,
        kinds: "true false null undefined NaN number string boolean any unknown never object",
    },
    Lang {
        names: "qml",
        line: &["//"],
        block: Some(("/*", "*/", false)),
        texts: &[("`", "`", true), ("\"", "\"", false), ("'", "'", false)],
        how: How { keys: Some(':'), ..TYPES },
        words: "property signal required alias component pragma on async await break case catch class const continue default delete do else export finally for function if import in instanceof let new of return switch this throw try typeof var void while readonly as",
        kinds: "true false null undefined int real double bool string color url list",
    },
    Lang {
        names: "sh bash zsh shell console",
        line: &["#"],
        block: None,
        texts: &[("\"", "\"", true), ("'", "'", true)],
        how: How { dash: true, dollar: true, ..PLAIN },
        words: "if then else elif fi for in do done while until case esac function return local export readonly declare set unset shift exit source alias trap eval exec break continue select",
        kinds: "true false",
    },
    Lang {
        names: "fish",
        line: &["#"],
        block: None,
        texts: &[("\"", "\"", true), ("'", "'", true)],
        how: How { dash: true, dollar: true, ..PLAIN },
        words: "and or not begin end if else for in while switch case function return set status test string break continue builtin command source abbr alias argparse",
        kinds: "true false",
    },
    Lang {
        names: "haskell hs",
        line: &["--"],
        block: Some(("{-", "-}", true)),
        texts: &[("\"", "\"", false)],
        how: How { letter: true, ..TYPES },
        words: "as case class data default deriving do else family forall foreign hiding if import in infix infixl infixr instance let mdo module newtype of pattern qualified rec then type where",
        kinds: "otherwise",
    },
    Lang {
        names: "html xml svg",
        line: &[],
        block: Some(("<!--", "-->", false)),
        texts: QUOTES,
        how: How { dash: true, ..PLAIN },
        words: "",
        kinds: "",
    },
    Lang {
        names: "css scss",
        line: &[],
        block: Some(("/*", "*/", false)),
        texts: QUOTES,
        how: How { keys: Some(':'), dash: true, dollar: true, ..PLAIN },
        words: "important media import supports keyframes from to and not only layer container",
        kinds: "auto none inherit initial unset flex grid block inline absolute relative fixed sticky",
    },
    Lang {
        names: "json jsonc",
        line: &["//"],
        block: Some(("/*", "*/", false)),
        texts: &[("\"", "\"", false)],
        how: How { keys: Some(':'), ..PLAIN },
        words: "",
        kinds: "true false null",
    },
    Lang {
        names: "toml ini conf",
        line: &["#", ";"],
        block: None,
        texts: &[("\"\"\"", "\"\"\"", true), ("'''", "'''", true), ("\"", "\"", false), ("'", "'", false)],
        how: How { keys: Some('='), dash: true, ..PLAIN },
        words: "",
        kinds: "true false",
    },
    Lang {
        names: "yaml yml",
        line: &["#"],
        block: None,
        texts: QUOTES,
        how: How { keys: Some(':'), dash: true, ..PLAIN },
        words: "",
        kinds: "true false null yes no",
    },
    Lang {
        names: "sql",
        line: &["--"],
        block: Some(("/*", "*/", false)),
        texts: &[("'", "'", true), ("\"", "\"", false)],
        how: How { any_case: true, ..PLAIN },
        words: "add all alter and as asc begin between by case check commit constraint create cross default delete desc distinct drop else end exists foreign from full group having if in index inner insert into is join key left like limit not null offset on or order outer over partition primary references returning right rollback select set table then transaction union unique update using values view when where with",
        kinds: "bigint blob boolean char date decimal double float int integer json numeric real serial smallint text time timestamp uuid varchar true false",
    },
    Lang {
        names: "go golang",
        line: &["//"],
        block: Some(("/*", "*/", false)),
        texts: &[("`", "`", true), ("\"", "\"", false), ("'", "'", false)],
        how: PLAIN,
        words: "break case chan const continue default defer else fallthrough for func go goto if import interface map package range return select struct switch type var",
        kinds: "any bool byte complex64 complex128 error float32 float64 int int8 int16 int32 int64 rune string uint uint8 uint16 uint32 uint64 uintptr true false nil iota",
    },
    Lang {
        names: "c h cpp c++ cc hpp",
        line: &["//"],
        block: Some(("/*", "*/", false)),
        texts: QUOTES,
        how: TYPES,
        words: "alignas auto break case catch class const constexpr continue default define delete do else enum explicit extern final for friend goto if ifdef ifndef endif include inline mutable namespace new noexcept operator override pragma private protected public register return sizeof static static_cast struct switch template this throw try typedef typename union using virtual volatile while",
        kinds: "bool char double float int long short signed unsigned void size_t ssize_t uint8_t uint16_t uint32_t uint64_t int8_t int16_t int32_t int64_t true false nullptr NULL",
    },
    Lang { names: "diff patch", line: &[], block: None, texts: &[], how: PLAIN, words: "", kinds: "" },
];

/// The number of the language with that name. 0 if it is not known: still code, but without
/// colours.
pub fn named(name: &str) -> u8 {
    let name = name.trim().to_lowercase();
    LANGS.iter().position(|l| l.names.split(' ').any(|n| n == name)).map_or(0, |i| i as u8 + 1)
}
pub fn names() -> impl Iterator<Item = &'static str> {
    LANGS.iter().filter_map(|l| l.names.split(' ').next())
}

/// What is open at the end of a line: nothing, a comment (and how deep it is nested), a string, or
/// a tag.
pub type Open = u16;
const ASIDE: u16 = 1;
const TAG: u16 = 2;
const TEXT: u16 = 3;

fn holds(list: &str, word: &str, any_case: bool) -> bool {
    !word.is_empty() && list.split(' ').any(|w| w == word || any_case && w.eq_ignore_ascii_case(word))
}

/// Colours one line, and returns what is open after it.
pub fn read(line: &str, lang: u8, open: Open, out: &mut Vec<Span>) -> Open {
    let line = upto(line, LONGEST).trim_end_matches('\r');
    if !line.is_empty() {
        out.push(Span { at: 0..line.len(), style: Style::Code });
    }
    let Some(l) = (lang as usize).checked_sub(1).and_then(|i| LANGS.get(i)) else { return 0 };
    let mut put = |a: usize, b: usize, style: Style| {
        if b > a {
            out.push(Span { at: a..b, style })
        }
    };
    if l.names.starts_with("diff") {
        let style = match line.as_bytes().first() {
            Some(b'+') => Style::CodeText,
            Some(b'-') => Style::CodeWord,
            Some(b'@') => Style::CodeKind,
            Some(b' ') | None => return 0,
            _ => Style::CodeAside,
        };
        put(0, line.len(), style);
        return 0;
    }
    let tags = l.names.starts_with("html");
    let b = line.as_bytes();
    let (mut at, mut open) = (0, open);
    let mut front = true;
    let mut fresh = false;
    while at < b.len() || open & 3 == ASIDE || open & 3 == TEXT {
        // Something that began on an earlier line.
        if open & 3 == ASIDE
            && let Some((from, to, nest)) = l.block
        {
            let (start, mut deep) = (at, open >> 2);
            while at < b.len() && deep > 0 {
                if line[at..].starts_with(to) {
                    deep -= 1;
                    at += to.len();
                } else if nest && line[at..].starts_with(from) {
                    deep = (deep + 1).min(1000);
                    at += from.len();
                } else {
                    at += width(line, at);
                }
            }
            put(start, at, Style::CodeAside);
            open = if deep > 0 { ASIDE | deep << 2 } else { 0 };
            if deep > 0 {
                return open;
            }
            continue;
        }
        if open & 3 == TEXT
            && let Some((from, to, more)) = l.texts.get((open >> 2) as usize)
        {
            let start = if fresh { at - from.len() } else { at };
            let raw = from.starts_with('r') || *to == "'" && l.how.dollar;
            let mut closed = false;
            while at < b.len() {
                if b[at] == b'\\' && !raw {
                    at += 1;
                    if at < b.len() {
                        at += width(line, at);
                    }
                } else if line[at..].starts_with(to) {
                    at += to.len();
                    closed = true;
                    break;
                } else {
                    at += width(line, at);
                }
            }
            let key = closed && l.how.keys.is_some_and(|k| line[at..].trim_start().starts_with(k));
            put(start, at, if key { Style::CodeKind } else { Style::CodeText });
            fresh = false;
            if !closed && *more {
                return open;
            }
            open = if tags { TAG } else { 0 };
            continue;
        }
        if at >= b.len() {
            break;
        }
        let rest = &line[at..];
        let c = b[at];
        if c.is_ascii_whitespace() {
            at += 1;
            continue;
        }
        let first = std::mem::replace(&mut front, false);
        if let Some((from, _, _)) = l.block
            && rest.starts_with(from)
        {
            put(at, at + from.len(), Style::CodeAside);
            at += from.len();
            open = ASIDE | 1 << 2;
            continue;
        }
        // In a shell a "#" within a word is part of it.
        if l.line.iter().any(|c| rest.starts_with(c)) && !(l.how.dash && at > 0 && !b[at - 1].is_ascii_whitespace()) {
            put(at, b.len(), Style::CodeAside);
            break;
        }
        if tags && open != TAG {
            if c == b'<' {
                let n = 1 + usize::from(b.get(at + 1) == Some(&b'/'));
                let e = at + n + word(&line[at + n..], true);
                put(at, e, Style::CodeWord);
                at = e;
                open = TAG;
            } else {
                at += rest.find('<').unwrap_or(rest.len());
            }
            continue;
        }
        if tags && c == b'>' {
            put(at, at + 1, Style::CodeWord);
            at += 1;
            open = 0;
            continue;
        }
        if l.how.letter && c == b'\'' {
            let n = if b.get(at + 1) == Some(&b'\\') {
                rest[2..].find('\'').filter(|n| *n > 0 && *n < 12).map(|n| n + 3)
            } else {
                rest[1..]
                    .chars()
                    .next()
                    .map(|c| 1 + c.len_utf8())
                    .filter(|n| b.get(at + n) == Some(&b'\''))
                    .map(|n| n + 1)
            };
            if let Some(n) = n {
                put(at, at + n, Style::CodeText);
                at += n;
            } else {
                let n = 1 + word(&rest[1..], false);
                put(at, at + n, Style::CodeKind);
                at += n;
            }
            continue;
        }
        if let Some(i) = l.texts.iter().position(|(from, _, _)| rest.starts_with(from)) {
            open = TEXT | (i as u16) << 2;
            at += l.texts[i].0.len();
            fresh = true;
            if at == b.len() {
                put(at - l.texts[i].0.len(), at, Style::CodeText);
                if !l.texts[i].2 {
                    open = 0;
                }
                return open;
            }
            continue;
        }
        if l.how.dollar && c == b'$' {
            let n = 1 + if b.get(at + 1) == Some(&b'{') {
                rest[1..].find('}').map_or(0, |n| n + 1)
            } else {
                word(&rest[1..], false).max(usize::from(
                    b.get(at + 1).is_some_and(u8::is_ascii_punctuation)
                        && b.get(at + 1) != Some(&b'(')
                        && b.get(at + 1) != Some(&b'"'),
                ))
            };
            put(at, at + n, Style::CodeKind);
            at += n;
            continue;
        }
        if c.is_ascii_digit() {
            let mut n = 1;
            while let Some(x) = b.get(at + n) {
                if x.is_ascii_alphanumeric()
                    || *x == b'_'
                    || *x == b'.' && b.get(at + n + 1).is_some_and(u8::is_ascii_digit)
                    || *x == b'%' && l.how.dash
                {
                    n += 1;
                } else {
                    break;
                }
            }
            put(at, at + n, Style::CodeNumber);
            at += n;
            continue;
        }
        let mut n = word(rest, l.how.dash);
        // x' is a name in Haskell.
        if l.names.starts_with("haskell") {
            n += b[at + n..].iter().take_while(|c| n > 0 && **c == b'\'').count();
        }
        if n == 0 {
            at += width(line, at);
            continue;
        }
        let w = &rest[..n];
        if w == "-" {
            front = true;
            at += n;
            continue;
        }
        let after = rest[n..].trim_start();
        let key = l.how.keys.is_some_and(|k| after.starts_with(k) && !after[1..].starts_with([k, '=']))
            && (first || l.names.starts_with("css") || l.names.starts_with("qml"));
        if tags || key && !holds(l.words, w, false) {
            put(at, at + n, Style::CodeKind);
        } else if holds(l.words, w, l.how.any_case) {
            put(at, at + n, Style::CodeWord);
        } else if holds(l.kinds, w, l.how.any_case) {
            put(at, at + n, Style::CodeKind);
        } else if rest[n..].starts_with('(')
            || rest[n..].starts_with("!(")
            || l.how.dollar && first && !l.names.starts_with("css")
        {
            put(at, at + n, Style::CodeCall);
        } else if l.how.large && w.starts_with(|c: char| c.is_ascii_uppercase()) {
            put(at, at + n, Style::CodeKind);
        }
        at += n;
    }
    open
}
fn width(line: &str, at: usize) -> usize {
    line[at..].chars().next().map_or(1, char::len_utf8)
}
fn word(s: &str, dash: bool) -> usize {
    if !s.starts_with(|c: char| c.is_alphabetic() || c == '_' || c == '-' && dash) {
        return 0;
    }
    s.find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '-' && dash)).unwrap_or(s.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn seen(lang: &str, text: &str) -> String {
        let mut open = 0;
        text.lines()
            .map(|l| {
                let mut s = vec![];
                open = read(l, named(lang), open, &mut s);
                s.iter()
                    .skip(1)
                    .map(|s| format!("{}<{}>", format!("{:?}", s.style).trim_start_matches("Code"), &l[s.at.clone()]))
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect::<Vec<_>>()
            .join(" | ")
    }
    #[test]
    fn each_language_once() {
        assert_eq!(
            seen("rust", "let x: &'a str = \"a\\\"b\"; // no\nfoo('x', 0xff)"),
            "Word<let> Kind<'a> Kind<str> Text<\"a\\\"b\"> Aside<// no> | Call<foo> Text<'x'> Number<0xff>"
        );
        assert_eq!(seen("rs", "/* a /* b */\nc */ Vec"), "Aside</*> Aside< a /* b */> | Aside<c */> Kind<Vec>");
        assert_eq!(
            seen("python", "def f(x): # y\n\"\"\"a\nb\"\"\" 1"),
            "Word<def> Call<f> Aside<# y> | Text<\"\"\"a> | Text<b\"\"\"> Number<1>"
        );
        assert_eq!(seen("ts", "const a = `x\ny` + b(1.5)"), "Word<const> Text<`x> | Text<y`> Call<b> Number<1.5>");
        assert_eq!(
            seen("sh", "echo \"$a\" $HOME ${x} a#b # c"),
            "Call<echo> Text<\"$a\"> Kind<$HOME> Kind<${x}> Aside<# c>"
        );
        assert_eq!(seen("fish", "set -x A 'b'"), "Word<set> Text<'b'>");
        assert_eq!(
            seen("haskell", "main = do -- x\n  x' <- Just 'c' {- a\nb -}"),
            "Word<do> Aside<-- x> | Kind<Just> Text<'c'> Aside<{-> Aside< a> | Aside<b -}>"
        );
        assert_eq!(
            seen("qml", "Item { width: 3; onClicked: foo() }"),
            "Kind<Item> Kind<width> Number<3> Kind<onClicked> Call<foo>"
        );
        assert_eq!(
            seen("html", "<a href=\"x\">hi 3</a> <!-- b\n-->"),
            "Word<<a> Kind<href> Text<\"x\"> Word<>> Word<</a> Word<>> Aside<<!--> Aside< b> | Aside<-->>"
        );
        assert_eq!(seen("css", ".a { color: red; margin: 0 2px; }"), "Kind<color> Kind<margin> Number<0> Number<2px>");
        assert_eq!(seen("json", "{\"a\": \"b\", \"c\": true}"), "Kind<\"a\"> Text<\"b\"> Kind<\"c\"> Kind<true>");
        assert_eq!(seen("toml", "a-b = 1 # x"), "Kind<a-b> Number<1> Aside<# x>");
        assert_eq!(seen("yaml", "- a: yes"), "Kind<a> Kind<yes>");
        assert_eq!(seen("sql", "SELECT a FROM b WHERE c = 'd'"), "Word<SELECT> Word<FROM> Word<WHERE> Text<'d'>");
        assert_eq!(seen("go", "func main() { x := nil }"), "Word<func> Call<main> Kind<nil>");
        assert_eq!(seen("c", "#include <a.h>\nint x = 'a';"), "Word<include> | Kind<int> Text<'a'>");
        assert_eq!(seen("diff", "+a\n-b\n c\n@@ 1 @@"), "Text<+a> | Word<-b> |  | Kind<@@ 1 @@>");
        assert_eq!(seen("nobody", "let x"), "");
    }
}
