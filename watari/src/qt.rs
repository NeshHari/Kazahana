//! Qt programs in the theme's colours, through qt6ct: a colour scheme with the
//! accent, and qt6ct's settings pointing to it. An open program with Qt widgets
//! rereads both some three seconds after a change; one with QML alone reads them
//! only when it opens. The user's own settings stay.

use crate::accent::Accent;
use crate::util::{config, write};
use serde_json::Value;
use std::fs;

fn scheme(data: &Value, a: &Accent) -> Option<String> {
    let role = |name: &str| data["roles"][name].as_str();
    let (ground, raised, surface, hover, line, text, soft, faint) = (
        role("ground")?,
        role("raised")?,
        role("surface")?,
        role("hover")?,
        role("line")?,
        role("text")?,
        role("soft")?,
        role("faint")?,
    );
    // As in the terminal, because links are text too.
    let colour = |name: &str| data["inTerminal"][name].as_str();
    let (link, seen) = (colour("blue")?, colour("mauve")?);
    let row = |text: &str, chosen: &str, on: &str| {
        // WindowText, Button, Light, Midlight, Dark, Mid, Text, BrightText, ButtonText, Base, Window,
        // Shadow, Highlight, HighlightedText, Link, LinkVisited, AlternateBase, NoRole, ToolTipBase,
        // ToolTipText, PlaceholderText, Accent
        [
            text,
            hover,
            line,
            hover,
            ground,
            line,
            text,
            a.ink.as_str(),
            text,
            surface,
            ground,
            "#000000",
            chosen,
            on,
            link,
            seen,
            raised,
            ground,
            raised,
            text,
            soft,
            chosen,
        ]
        .join(", ")
    };
    let used = row(text, &a.colour, &a.ink);
    Some(format!(
        "; Written by Watari.\n[ColorScheme]\nactive_colors={used}\ninactive_colors={used}\ndisabled_colors={}\n",
        row(faint, line, faint)
    ))
}

pub fn paint(data: &Value, a: &Accent) -> Result<(), String> {
    let dir = config().join("qt6ct");
    let (conf, colours) = (dir.join("qt6ct.conf"), dir.join("colors/xw.conf"));
    let e = |e: std::io::Error| format!("qt6ct: {e}");
    let Some(text) = scheme(data, a) else { return Ok(()) };
    let old = fs::read_to_string(&conf).unwrap_or_default();
    if !old.trim().is_empty() && !old.contains("colors/xw.conf") {
        eprintln!(
            "watari: {} is your own, so it was not changed. For the theme's colours, choose the colour scheme xw in qt6ct",
            conf.display()
        );
        return write(&colours, &text).map_err(e);
    }
    write(&colours, &text).map_err(e)?;
    // qt6ct watches the folder of its settings, so they are written again even if nothing in them changed.
    let own = format!(
        "[Appearance]\ncolor_scheme_path={}\ncustom_palette=true\nicon_theme=Papirus{}\nstandard_dialogs=default\nstyle=Fusion\n",
        colours.display(),
        if data["light"] == true { "-Light" } else { "-Dark" }
    );
    write(
        &conf,
        if old.is_empty() || old.starts_with("[Appearance]\ncolor_scheme_path=") && old.lines().count() == 6 {
            &own
        } else {
            &old
        },
    )
    .map_err(e)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_theme_has_all_of_qts_colours() {
        for name in crate::theme::ALL {
            let file =
                format!("{}/../quickshell/.config/quickshell/island/themes/{name}.json", env!("CARGO_MANIFEST_DIR"));
            let data: Value = serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap();
            let a = crate::accent::find(&data, "green").unwrap();
            let said = scheme(&data, &a).unwrap();
            for l in said.lines().filter(|l| l.contains("_colors=")) {
                let all: Vec<&str> = l.split_once('=').unwrap().1.split(", ").collect();
                assert_eq!(all.len(), 22, "{l}");
                assert!(all.iter().all(|c| c.len() == 7 && c.starts_with('#')), "{l}");
            }
            assert!(said.contains(&a.colour));
        }
    }
}
