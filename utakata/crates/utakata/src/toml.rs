//! Reads and changes utakata.toml: plain TOML with each value on one line.
//!
//! It is not read by a TOML library, because those give up at the first mistake, and
//! here one wrong line must not cost the others. A changed value is written in place:
//! every other byte of the file stays as it was.

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Text(String),
    Number(f64),
    Yes(bool),
}

impl Value {
    pub fn json(&self) -> serde_json::Value {
        match self {
            Value::Text(t) => t.as_str().into(),
            Value::Number(n) if n.fract() == 0. => (*n as i64).into(),
            Value::Number(n) => (*n).into(),
            Value::Yes(y) => (*y).into(),
        }
    }
    /// As it is typed after "utakata settings set".
    pub fn bare(&self) -> String {
        match self {
            Value::Text(t) => t.clone(),
            v => v.json().to_string(),
        }
    }
    /// As it stands in the file.
    pub fn written(&self) -> String {
        let Value::Text(t) = self else { return self.bare() };
        let mut s = String::from("\"");
        for c in t.chars() {
            match c {
                '"' | '\\' => {
                    s.push('\\');
                    s.push(c);
                }
                '\n' => s += "\\n",
                '\t' => s += "\\t",
                c if c.is_control() => {}
                c => s.push(c),
            }
        }
        s + "\""
    }
}

/// A value with nothing after it but a comment, and its length without that.
pub fn value(said: &str) -> Result<(Value, usize), &'static str> {
    let s = said.trim_start();
    let lead = said.len() - s.len();
    let (v, end) = match s.chars().next() {
        None => return Err("there is nothing after the ="),
        Some('\'') => {
            let end = s[1..].find('\'').ok_or("the quote is not closed")?;
            (Value::Text(s[1..1 + end].into()), end + 2)
        }
        Some('"') => {
            let (mut text, mut all) = (String::new(), s[1..].char_indices());
            let end = loop {
                match all.next().ok_or("the quote is not closed")? {
                    (i, '"') => break i + 2,
                    (_, '\\') => match all.next().ok_or("the quote is not closed")?.1 {
                        'n' => text.push('\n'),
                        't' => text.push('\t'),
                        c @ ('"' | '\\') => text.push(c),
                        _ => {
                            return Err(
                                "after a \\ only n, t, \" and \\ are allowed; between ' ' a \\ is an ordinary character",
                            );
                        }
                    },
                    (_, c) => text.push(c),
                }
            };
            (Value::Text(text), end)
        }
        _ => {
            let word = s[..s.find('#').unwrap_or(s.len())].trim_end();
            let v = match word {
                "true" => Value::Yes(true),
                "false" => Value::Yes(false),
                _ => Value::Number(
                    word.replace('_', "")
                        .parse()
                        .ok()
                        .filter(|n: &f64| n.is_finite())
                        .ok_or("this is not a number, true or false; text goes between \" \"")?,
                ),
            };
            (v, word.len())
        }
    };
    let rest = s[end..].trim();
    if rest.is_empty() || rest.starts_with('#') {
        Ok((v, lead + end))
    } else {
        Err("there is something after the value")
    }
}

/// The name of a "[part]".
pub fn part(line: &str) -> Option<Result<&str, &'static str>> {
    let name = line.trim().strip_prefix('[')?;
    Some(name.split('#').next().unwrap_or("").trim().strip_suffix(']').map(str::trim).ok_or("the ] is missing"))
}
/// The name before the "=", and the place just after it.
pub fn name(line: &str) -> Option<(&str, usize)> {
    line.find('=').map(|i| (line[..i].trim().trim_matches('"'), i + 1))
}

/// The text with this one value changed. A setting that is missing is added after the
/// last line of its part, with `about` above it; a missing part, at the end of the file.
pub fn set(text: &str, to: (&str, &str), new: &Value, about: &str) -> String {
    let end = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.split_inclusive('\n').map(String::from).collect();
    let (mut now, mut last, mut found) = (String::new(), None, None);
    for (i, l) in lines.iter().enumerate() {
        let t = l.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        if let Some(p) = part(t) {
            now = p.unwrap_or("").into();
        }
        if now == to.0 {
            last = Some(i);
            // If it is there twice, the last one counts, as when it is read.
            if part(t).is_none() && name(l).is_some_and(|n| n.0 == to.1) {
                found = Some(i);
            }
        }
    }
    if let Some(i) = found {
        let l = &lines[i];
        let at = name(l).map_or(l.len(), |n| n.1);
        let body = l.trim_end_matches(['\n', '\r']);
        let said = &body[at..];
        let lead = said.len() - said.trim_start().len();
        // A value that cannot be read is replaced up to its comment.
        let len = value(said).map_or_else(|_| said.find(" #").unwrap_or(said.len()).max(lead), |v| v.1);
        lines[i] =
            format!("{}{}{}{}", &l[..at], if lead == 0 { " " } else { &said[..lead] }, new.written(), &l[at + len..]);
        return lines.concat();
    }
    let mut more: String = about.lines().map(|l| format!("# {l}{end}")).collect();
    more += &format!("{} = {}{end}", to.1, new.written());
    match last {
        Some(i) => {
            if !lines[i].ends_with('\n') {
                lines[i] += end;
            }
            lines.insert(i + 1, more);
        }
        None => {
            if let Some(l) = lines.last_mut()
                && !l.ends_with('\n')
            {
                *l += end;
            }
            if !lines.is_empty() {
                lines.push(end.into());
            }
            lines.push(format!("[{}]{end}{more}", to.0));
        }
    }
    lines.concat()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn values() {
        fn v(s: &str) -> Result<Value, &str> {
            value(s).map(|v| v.0)
        }
        assert_eq!(v(r#" "a \"b\" # no aside" # aside"#), Ok(Value::Text("a \"b\" # no aside".into())));
        assert_eq!(v(r"'C:\new'"), Ok(Value::Text(r"C:\new".into())));
        assert_eq!(v("1_000"), Ok(Value::Number(1000.)));
        assert_eq!(v("\"é"), Err("the quote is not closed"));
        for bad in ["", "'a' b", "nan", "\"\\x\"", "red"] {
            assert!(v(bad).is_err(), "{bad}");
        }
        for t in ["", "a \"b\" \\ c", "é # no aside", "two\nlines"] {
            let w = Value::Text(t.into()).written();
            assert_eq!(v(&w), Ok(Value::Text(t.into())));
        }
    }
    #[test]
    fn everything_else_stays_as_it_was() {
        let was = "# mine\n[window]\n  size=16   # large\n\n# the last of it\nkeys = 'vim'\n\n# about kinds\n[kinds]\na = \"list\"";
        let t = |s: &str| Value::Text(s.into());
        assert_eq!(set(was, ("window", "size"), &Value::Number(18.5), "x"), was.replace("size=16 ", "size= 18.5 "));
        assert_eq!(set(was, ("window", "keys"), &t("usual"), "x"), was.replace("'vim'", "\"usual\""));
        assert_eq!(
            set(was, ("window", "font"), &t("a # b"), "What it is\nwritten in."),
            was.replace("'vim'\n", "'vim'\n# What it is\n# written in.\nfont = \"a # b\"\n")
        );
        assert_eq!(
            set(was, ("sums", "currency"), &t("GBP"), "Yours."),
            format!("{was}\n\n[sums]\n# Yours.\ncurrency = \"GBP\"\n")
        );
        assert_eq!(set("", ("a", "b"), &Value::Yes(true), ""), "[a]\nb = true\n");
        assert_eq!(set("[a]\r\nb = 1\r\nc = 2\r\n", ("a", "b"), &Value::Number(3.), ""), "[a]\r\nb = 3\r\nc = 2\r\n");
        // A wrong value, one that is there twice, and the same name in another part.
        assert_eq!(set("[a]\nb = red # why\n", ("a", "b"), &Value::Number(3.), ""), "[a]\nb = 3 # why\n");
        assert_eq!(
            set("[a]\nb = 1\nb = 2\n[c]\nb = 4", ("a", "b"), &Value::Number(3.), ""),
            "[a]\nb = 1\nb = 3\n[c]\nb = 4"
        );
        assert_eq!(set("[a]\nb =", ("a", "b"), &Value::Number(3.), ""), "[a]\nb = 3");
    }
}
