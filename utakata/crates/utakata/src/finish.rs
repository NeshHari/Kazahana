//! Completion for fish, bash and zsh, all three from the lists below.
use std::fmt::Write;

/// The command, what it does, and whether the title of a note comes after it.
const WORDS: [(&str, &str, bool); 31] = [
    ("new", "a new note", false),
    ("add", "put text at the end of the note in front", false),
    ("list", "every note, the newest first", false),
    ("search", "the notes with these words", false),
    ("sum", "work something out", false),
    ("get", "the text of a note", true),
    ("throw", "put a note into the bin", true),
    ("back", "bring a note back", false),
    ("past", "earlier versions of a note", true),
    ("slot", "give a note a fixed place, 1 to 9", true),
    ("lock", "lock a note against changes", true),
    ("unlock", "let a note be changed again", true),
    ("path", "the file a note is in", true),
    ("export", "print or save a note", true),
    ("import", "make notes of files", false),
    ("show", "show the window, or a note in it", true),
    ("hide", "put the window away", false),
    ("find", "search in the window", false),
    ("words", "the words in a picture", false),
    ("collect", "add everything you copy to the note", false),
    ("clocks", "the timers that run", false),
    ("commands", "the commands for inside a note", false),
    ("run", "print what a command makes of a note", false),
    ("keys", "the main keys in the window", false),
    ("settings", "show or change the settings", false),
    ("finish", "completion for a shell", false),
    ("stay", "start it without showing it", false),
    ("quit", "stop it", false),
    ("toggle", "show it, or put it away", false),
    ("version", "print the version", false),
    ("help", "list every command", false),
];
const OPTIONS: [(&str, &str); 14] = [
    ("json", "print JSON"),
    ("quiet", "do not open the window"),
    ("to", "the note it goes to"),
    ("bin", "the notes in the bin"),
    ("most", "at most this many"),
    ("follow", "print again on every change"),
    ("past", "the number of an earlier version"),
    ("as", "md, txt or html"),
    ("out", "the file or folder to write to"),
    ("all", "every note"),
    ("selected", "the text selected on the screen"),
    ("clipboard", "the picture that was copied"),
    ("screen", "a part of the screen you choose"),
    ("add", "put it into the note"),
];
const AFTER: [(&str, &str); 2] = [("collect", "on off"), ("finish", "fish bash zsh")];
/// What can come after "settings": get, set, reset, open, or a name.
fn settings() -> String {
    ["get", "set", "reset", "open"]
        .into_iter()
        .map(String::from)
        .chain(crate::settings::ROWS.iter().map(crate::settings::Row::called))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The titles, one on each line: the list without its first two columns.
const TITLES: &str = "utakata list --most 200 2>/dev/null | cut -c17-";

pub fn script(shell: &str) -> Result<String, String> {
    let mut s = String::from("# Written by \"utakata finish\".\n");
    let titled: Vec<&str> = WORDS.iter().filter(|w| w.2).map(|w| w.0).collect();
    match shell {
        "fish" => {
            s += "complete -c utakata -f\n";
            for (w, about, _) in WORDS {
                let _ = writeln!(s, "complete -c utakata -n __fish_use_subcommand -a {w} -d '{about}'");
            }
            for (w, all) in AFTER {
                let _ = writeln!(s, "complete -c utakata -n '__fish_seen_subcommand_from {w}' -a '{all}'");
            }
            let _ = writeln!(s, "complete -c utakata -n '__fish_seen_subcommand_from settings' -a '{}'", settings());
            let _ = writeln!(
                s,
                "complete -c utakata -n '__fish_seen_subcommand_from {}' -a '({TITLES})'",
                titled.join(" ")
            );
            s += "complete -c utakata -n '__fish_seen_subcommand_from words import' -F\n";
            for (o, about) in OPTIONS {
                let more = match o {
                    "to" => format!(" -x -a '({TITLES})'"),
                    "as" => " -x -a 'md txt html'".into(),
                    "out" => " -r -F".into(),
                    "past" | "most" => " -x".into(),
                    _ => String::new(),
                };
                let _ = writeln!(s, "complete -c utakata -l {o} -d '{about}'{more}");
            }
        }
        "bash" => {
            let words: Vec<&str> = WORDS.iter().map(|w| w.0).collect();
            let options: Vec<String> = OPTIONS.iter().map(|o| format!("--{}", o.0)).collect();
            let _ = write!(
                s,
                r#"_utakata() {{
  local now=${{COMP_WORDS[COMP_CWORD]}} before=${{COMP_WORDS[COMP_CWORD-1]}} word=${{COMP_WORDS[1]}} title
  COMPREPLY=()
  case $before in
    --as) COMPREPLY=($(compgen -W "md txt html" -- "$now")); return ;;
    --out) COMPREPLY=($(compgen -f -- "$now")); return ;;
    --to) word=get ;;
  esac
  if [[ $now == -* ]]; then COMPREPLY=($(compgen -W "{options}" -- "$now")); return; fi
  if (( COMP_CWORD == 1 )); then COMPREPLY=($(compgen -W "{words}" -- "$now")); return; fi
  case $word in
    collect) COMPREPLY=($(compgen -W "on off" -- "$now")) ;;
    finish) COMPREPLY=($(compgen -W "fish bash zsh" -- "$now")) ;;
    settings) COMPREPLY=($(compgen -W "{settings}" -- "$now")) ;;
    words|import) COMPREPLY=($(compgen -f -- "$now")) ;;
    {titled}) while IFS= read -r title; do
        [[ ${{title,,}} == "${{now,,}}"* ]] && COMPREPLY+=("$(printf %q "$title")")
      done < <({TITLES}) ;;
  esac
}}
complete -F _utakata utakata
"#,
                options = options.join(" "),
                words = words.join(" "),
                titled = titled.join("|"),
                settings = settings()
            );
        }
        "zsh" => {
            s = format!("#compdef utakata\n{s}_utakata() {{\n  local -a known options titles\n  known=(\n");
            for (w, about, _) in WORDS {
                let _ = writeln!(s, "    '{w}:{about}'");
            }
            s += "  )\n  options=(\n";
            for (o, about) in OPTIONS {
                let _ = writeln!(s, "    '--{o}:{about}'");
            }
            let _ = write!(
                s,
                r#"  )
  local first=$words[2] before=$words[CURRENT-1]
  case $before in
    --as) compadd md txt html; return ;;
    --out) _files; return ;;
    --to) first=get ;;
  esac
  if [[ $PREFIX == -* ]]; then _describe option options; return; fi
  if (( CURRENT == 2 )); then _describe word known; return; fi
  case $first in
    collect) compadd on off ;;
    finish) compadd fish bash zsh ;;
    settings) compadd {settings} ;;
    words|import) _files ;;
    {titled}) titles=("${{(@f)$({TITLES})}}"); compadd -a titles ;;
  esac
}}
if [[ $zsh_eval_context[-1] == loadautofunc ]]; then _utakata "$@"; else compdef _utakata utakata; fi
"#,
                titled = titled.join("|"),
                settings = settings()
            );
        }
        _ => return Err("Use finish fish, finish bash or finish zsh".into()),
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The help and the completions have the same commands and options.
    #[test]
    fn every_word_is_in_the_help_and_the_other_way_round() {
        let help = crate::words::HELP;
        for (w, ..) in WORDS.iter().filter(|w| !["toggle", "version", "help"].contains(&w.0)) {
            assert!(help.contains(&format!("utakata {w}")), "{w}");
        }
        for l in help.lines().filter_map(|l| l.strip_prefix("  utakata ")) {
            let w = l.split(' ').find(|w| !w.is_empty()).unwrap();
            assert!(WORDS.iter().any(|k| k.0 == w) || w == "show", "{w}");
        }
        for (o, _) in OPTIONS.iter().filter(|o| !["most", "follow"].contains(&o.0)) {
            assert!(help.contains(&format!("--{o}")), "{o}");
        }
    }
    #[test]
    fn no_quote_breaks_a_script() {
        for (_, about, _) in WORDS {
            assert!(!about.contains(['\'', ':']))
        }
        for (_, about) in OPTIONS {
            assert!(!about.contains(['\'', ':']))
        }
        assert!(script("tcsh").is_err());
    }
}
