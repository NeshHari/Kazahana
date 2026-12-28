//! Reads what was pressed: from the keys so far to one command, or that more has to come. What a
//! command does is not here.

#[derive(Clone, Debug, PartialEq)]
pub(super) enum What {
    Go(String, String),
    Object(char, char),
    Lines,
    Other(String, char),
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Command {
    pub(super) reg: Option<char>,
    pub(super) count: Option<usize>,
    pub(super) op: Option<char>,
    pub(super) what: What,
}
pub(super) enum Read {
    More,
    No,
    Yes(Command),
}

/// Parses what was pressed so far.
pub(super) fn read(p: &str, visual: bool) -> Read {
    let mut c = Command { reg: None, count: None, op: None, what: What::Lines };
    let mut all = p.chars().peekable();
    macro_rules! more {
        () => {
            match all.next() {
                Some(c) => c,
                None => return Read::More,
            }
        };
    }
    let times = |all: &mut std::iter::Peekable<std::str::Chars>, c: &mut Command| {
        let mut n = None;
        while let Some(d) = all.peek().and_then(|d| d.to_digit(10)).filter(|d| *d > 0 || n.is_some()) {
            n = Some((n.unwrap_or(0) * 10 + d as usize).min(99_999));
            all.next();
        }
        if let Some(n) = n {
            c.count = Some((c.count.unwrap_or(1) * n).min(99_999));
        }
    };
    loop {
        times(&mut all, &mut c);
        if all.peek() != Some(&'"') {
            break;
        }
        all.next();
        c.reg = Some(more!());
    }
    let mut k = more!();
    if !visual {
        let mut own = k;
        if k == 'g'
            && let Some(n @ ('u' | 'U' | '~')) = all.peek().copied()
        {
            all.next();
            (k, own) = ('g', n);
            c.op = Some(n);
        } else if matches!(k, 'd' | 'c' | 'y' | '>' | '<') {
            c.op = Some(k);
        }
        if c.op.is_some() {
            times(&mut all, &mut c);
            let mut n = more!();
            if n == own {
                return Read::Yes(c);
            }
            if n == 'g' && k == 'g' {
                match all.peek() {
                    Some(m) if *m == own => return Read::Yes(c),
                    None => return Read::More,
                    _ => {}
                }
            }
            std::mem::swap(&mut k, &mut n);
        }
    }
    let objects = visual || c.op.is_some();
    c.what = match k {
        'i' | 'a' if objects => match more!() {
            o @ ('w' | 'W' | 'p' | '"' | '\'' | '`' | '(' | ')' | 'b' | '[' | ']' | '{' | '}' | 'B' | '<' | '>') => {
                What::Object(k, o)
            }
            _ => return Read::No,
        },
        'f' | 'F' | 't' | 'T' => What::Go(k.into(), more!().into()),
        '/' | '?' => {
            let mut s = String::new();
            loop {
                match more!() {
                    '\r' => break,
                    c => s.push(c),
                }
            }
            What::Go(k.into(), s)
        }
        'g' => match more!() {
            n @ ('g' | 'e' | 'E' | '_' | 'j' | 'k') => What::Go(format!("g{n}"), String::new()),
            n @ ('v' | '-' | '+' | 'u' | 'U' | '~') if c.op.is_none() => What::Other(format!("g{n}"), ' '),
            _ => return Read::No,
        },
        'h' | 'j' | 'k' | 'l' | 'w' | 'b' | 'e' | 'W' | 'B' | 'E' | '0' | '^' | '$' | 'G' | '{' | '}' | '%' | ';'
        | ',' | 'n' | 'N' | '*' | '#' | '+' | '-' | '_' | '|' | '\r' | ' ' | '\u{8}' => {
            What::Go(k.into(), String::new())
        }
        _ if c.op.is_some() => return Read::No,
        'r' => What::Other(k.into(), more!()),
        'z' => match more!() {
            n @ ('z' | 't' | 'b') => What::Other(format!("z{n}"), ' '),
            _ => return Read::No,
        },
        'x' | 'X' | 'D' | 'C' | 's' | 'S' | 'Y' | 'J' | 'p' | 'P' | '~' | 'v' | 'V' | '\u{1}' | '\u{18}' | '\u{4}'
        | '\u{15}' | '\u{6}' | '\u{2}' => What::Other(k.into(), ' '),
        'i' | 'a' | 'I' | 'A' | 'o' | 'O' | 'u' | '\u{12}' | '.' if !visual => What::Other(k.into(), ' '),
        'd' | 'c' | 'y' | '>' | '<' | 'u' | 'U' | 'o' | 'R' if visual => What::Other(k.into(), ' '),
        _ => return Read::No,
    };
    Read::Yes(c)
}
