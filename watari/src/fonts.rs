//! `watari fonts`: the set of fonts a theme uses, and the font of the terminal
//! and code, in every program while it runs.
//!
//! The sets are in themes/fonts/sets.toml, and themes/build writes those a theme
//! offers into its file for the island. The choice is in one state file,
//! `xw/fonts.json`: a set for each theme and its pair, by the dark one's name, and
//! `code`, a family, for all of them. Without that file each theme uses its own set.
//!
//! - the island and its lock, and utakata, read that file themselves;
//! - Ghostty's open windows read their config again, which includes the file `fonts`;
//! - GTK programs get the fonts for text and code from gsettings, at once;
//!   headings are in the CSS that accent.rs writes, so an open libadwaita
//!   program keeps its old ones until it is opened again;
//! - fontconfig answers "sans-serif" and "monospace" with them from then on.

use crate::util::{answer, config, patience, setup, state, write};
use serde_json::{Map, Value, json};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

/// The default, as in Ghostty's config and setup.sh.
const CODE: &str = "JetBrainsMono Nerd Font";

fn file() -> PathBuf {
    state().join("xw/fonts.json")
}
fn kept() -> Option<Map<String, Value>> {
    serde_json::from_str(&fs::read_to_string(file()).ok()?).ok()
}
/// The key for a theme and its pair, which share their fonts: the dark one's name.
fn place(theme: &str) -> String {
    if crate::theme::light(theme) { crate::theme::pair(theme) } else { theme.into() }
}
fn sets(data: &Value) -> &[Value] {
    data["fontSets"].as_array().map_or(&[], |a| a.as_slice())
}
/// The set a theme uses: the chosen one if the theme still offers it, or its own.
fn worn<'a>(theme: &str, data: &'a Value, kept: &Map<String, Value>) -> &'a Value {
    let want = kept.get(&place(theme));
    sets(data).iter().find(|s| want.is_some() && Some(&s["name"]) == want).unwrap_or(&data["fonts"])
}
fn faces() -> Value {
    serde_json::from_str(&fs::read_to_string(config().join("quickshell/island/themes/faces.json")).unwrap_or_default())
        .unwrap_or_default()
}

/// Every family that fontconfig knows, under all of its names.
fn installed() -> Result<Vec<String>, String> {
    // The first time after new fonts are installed fc-list reads all of them, which takes long.
    let said = answer(Command::new("fc-list").args([":", "family"]), b"", patience(20_000))
        .map_err(|e| format!("fc-list does not answer: {e}"))?;
    Ok(families(&String::from_utf8_lossy(&said)))
}
fn families(said: &str) -> Vec<String> {
    said.lines().flat_map(|l| l.split(',')).map(|f| f.trim().replace('\\', "")).collect()
}
/// The families a set asks for, each once.
fn asks(set: &Value) -> Vec<&str> {
    let mut all: Vec<&str> = vec![];
    for f in ["text", "display", "figures", "clock"].iter().filter_map(|k| set[*k].as_str()) {
        if !all.contains(&f) {
            all.push(f);
        }
    }
    all
}
fn missing<'a>(wants: &[&'a str], there: &[String]) -> Vec<&'a str> {
    // A variable font may say so in its name, as Arch's Inter does.
    wants.iter().copied().filter(|f| !there.iter().any(|t| t == f || t.strip_suffix(" Variable") == Some(f))).collect()
}
/// Says which fonts of a set are missing, and how to get them.
fn how(label: &str, gone: &[&str], faces: &Value) -> String {
    let mut text = format!("{label} needs a font that is not installed, so nothing was changed.");
    for f in gone {
        let known = faces["faces"].get(*f).or_else(|| faces["code"].as_array()?.iter().find(|c| c["family"] == *f));
        match known {
            Some(k) => {
                text += &format!(
                    "\n  {f}, free under the {}: {}",
                    k["licence"].as_str().unwrap_or("?"),
                    k["from"].as_str().unwrap_or("?")
                )
            }
            None => text += &format!("\n  {f}, from the packages"),
        }
    }
    text + &format!("\nThis installs all of them. Then choose again.\n  {}", setup("packages fonts"))
}

pub fn run(args: &[&str]) -> Result<(), String> {
    let theme = crate::theme::now();
    let data = crate::theme::data(&theme);
    if sets(&data).is_empty() {
        return Err(format!("the theme {theme} has no fonts. Run themes/build"));
    }
    match args {
        [] | ["list"] => print!("{}", list(&theme, &data, &installed()?)),
        ["json"] => println!("{}", said(&theme, &data, &installed()?)),
        ["next"] => {
            let (there, kept) = (installed()?, kept().unwrap_or_default());
            let all: Vec<&Value> = sets(&data).iter().filter(|s| missing(&asks(s), &there).is_empty()).collect();
            let at = all.iter().position(|s| s["name"] == worn(&theme, &data, &kept)["name"]);
            let next = all
                .get(at.map_or(0, |i| (i + 1) % all.len()))
                .ok_or_else(|| format!("no set has all its fonts installed. {}", setup("packages fonts")))?;
            choose(&theme, &data, &place(&theme), next["name"].clone())?;
            println!("{}", next["label"].as_str().unwrap_or(""));
        }
        ["code"] => println!("{}", code(&kept().unwrap_or_default())),
        ["code", name] => {
            let faces = faces();
            let all = faces["code"].as_array().cloned().unwrap_or_default();
            let names: Vec<&str> = all.iter().filter_map(|c| c["name"].as_str()).collect();
            let c = all
                .iter()
                .find(|c| c["name"] == *name)
                .ok_or(format!("there is no font for code called \"{name}\". Choose {}", names.join(", ")))?;
            let gone = missing(&[c["family"].as_str().unwrap_or("")], &installed()?).join("");
            if !gone.is_empty() {
                return Err(how(c["label"].as_str().unwrap_or(name), &[&gone], &faces));
            }
            choose(&theme, &data, "code", c["family"].clone())?;
        }
        [name] => {
            let names: Vec<&str> = sets(&data).iter().filter_map(|s| s["name"].as_str()).collect();
            let set = sets(&data).iter().find(|s| s["name"] == *name).ok_or(format!(
                "the theme {theme} has no set of fonts called \"{name}\". Choose {}",
                names.join(", ")
            ))?;
            let gone = missing(&asks(set), &installed()?);
            if !gone.is_empty() {
                return Err(how(set["label"].as_str().unwrap_or(name), &gone, &faces()));
            }
            choose(&theme, &data, &place(&theme), set["name"].clone())?;
        }
        _ => return Err(crate::commands::misused()),
    }
    Ok(())
}

fn code(kept: &Map<String, Value>) -> &str {
    kept.get("code").and_then(Value::as_str).unwrap_or(CODE)
}

fn choose(theme: &str, data: &Value, what: &str, value: Value) -> Result<(), String> {
    let _turn = crate::accent::turn()?;
    let mut all = kept().unwrap_or_default();
    all.insert(what.into(), value);
    // First, because the island watches this file.
    write(&file(), &format!("{}\n", Value::Object(all))).map_err(|e| e.to_string())?;
    let accent = crate::accent::chosen(data).ok_or(format!("the theme {theme} has no accents. Run themes/build"))?;
    crate::accent::paint(theme, data, &accent)
}

fn list(theme: &str, data: &Value, there: &[String]) -> String {
    let kept = kept().unwrap_or_default();
    let now = &worn(theme, data, &kept)["name"];
    let line = |on: bool, name: &str, label: &str, gone: Vec<&str>| {
        let not = if gone.is_empty() { String::new() } else { format!(", not installed: {}", gone.join(", ")) };
        format!("{} {name:12}{label}{not}\n", if on { "*" } else { " " })
    };
    let mut text = String::new();
    for s in sets(data) {
        let (name, label) =
            (s["name"].as_str().unwrap_or(""), s["about"].as_str().or(s["label"].as_str()).unwrap_or(""));
        text += &line(s["name"] == *now, name, label, missing(&asks(s), there));
    }
    text += "\nfor the terminal and code, \"watari fonts code NAME\":\n";
    for c in faces()["code"].as_array().into_iter().flatten() {
        let f = c["family"].as_str().unwrap_or("");
        text += &line(
            f == code(&kept),
            c["name"].as_str().unwrap_or(""),
            c["label"].as_str().unwrap_or(""),
            missing(&[f], there),
        );
    }
    text
}

/// The same list as JSON: the sets, the ones in use, and for each missing font
/// where to get it.
fn said(theme: &str, data: &Value, there: &[String]) -> Value {
    let (kept, faces) = (kept().unwrap_or_default(), faces());
    let gone = |wants: &[&str]| {
        missing(wants, there).iter().map(|f| json!({ "family": f, "from": faces["faces"][*f]["from"], "licence": faces["faces"][*f]["licence"] })).collect::<Vec<_>>()
    };
    json!({
        "theme": theme, "worn": worn(theme, data, &kept)["name"], "code": code(&kept),
        "sets": sets(data).iter().map(|s| json!({ "name": s["name"], "label": s["label"], "about": s["about"], "missing": gone(&asks(s)) })).collect::<Vec<_>>(),
        "codes": faces["code"].as_array().into_iter().flatten().map(|c| json!({ "name": c["name"], "label": c["label"], "family": c["family"], "from": c["from"], "licence": c["licence"],
            "missing": !missing(&[c["family"].as_str().unwrap_or("")], there).is_empty() })).collect::<Vec<_>>(),
    })
}

/// Gives the fonts to the programs that do not read fonts.json themselves. accent.rs calls this
/// at every change of theme or accent.
pub fn wear(theme: &str, data: &Value) -> Result<(), String> {
    let kept = kept().unwrap_or_default();
    let (set, code) = (worn(theme, data, &kept), code(&kept));
    let text = set["text"].as_str().unwrap_or("Inter");
    let new = |path: PathBuf, text: &str| -> Result<bool, String> {
        if fs::read_to_string(&path).is_ok_and(|old| old == text) {
            return Ok(false);
        }
        write(&path, text).map_err(|e| e.to_string()).map(|()| true)
    };
    let ghostty = config().join("ghostty");
    // The empty line drops the fonts named earlier in Ghostty's config.
    if ghostty.is_dir() && new(ghostty.join("fonts"), &format!("font-family = \"\"\nfont-family = {code}\n"))? {
        crate::theme::signal("ghostty", libc::SIGUSR2);
    }
    new(state().join("xw/fonts.conf"), &fontconfig(text, code))?;
    let axes = variations(set);
    crate::accent::settings(&[
        ("font-name", &format!("{text} 10.5{axes}")),
        ("document-font-name", &format!("{text} 11{axes}")),
        ("monospace-font-name", &format!("{code} 11")),
    ]);
    Ok(())
}

/// A variable font's axes and weight, as Pango writes them after the size.
fn variations(set: &Value) -> String {
    let mut all: Vec<String> =
        set["text_axes"].as_object().into_iter().flatten().map(|(k, v)| format!("{k}={v}")).collect();
    all.extend(set["text_weight"].as_i64().map(|w| format!("wght={w}")));
    if all.is_empty() { String::new() } else { format!(" @{}", all.join(",")) }
}

fn fontconfig(text: &str, code: &str) -> String {
    let one = |of: &str, is: &str| {
        format!("  <alias binding=\"same\"><family>{of}</family><prefer><family>{is}</family></prefer></alias>\n")
    };
    format!(
        "<?xml version=\"1.0\"?>\n<!DOCTYPE fontconfig SYSTEM \"urn:fontconfig:fonts.dtd\">\n<!-- Written by \"watari fonts\". -->\n<fontconfig>\n{}{}{}</fontconfig>\n",
        one("sans-serif", text),
        one("system-ui", text),
        one("monospace", code)
    )
}

/// CSS for the headings in GTK programs. It goes after what themes/build wrote for the theme's own set.
pub fn headings(theme: &str, data: &Value, version: i32) -> String {
    let Some(kept) = kept() else { return String::new() };
    let set = worn(theme, data, &kept);
    if set["name"] == data["fonts"]["name"] { String::new() } else { css(set, version) }
}
fn css(set: &Value, version: i32) -> String {
    let axes: Vec<String> =
        set["axes"].as_object().into_iter().flatten().map(|(k, v)| format!("\"{k}\" {v}")).collect();
    let axes = if version < 4 {
        String::new()
    } else if axes.is_empty() {
        "  font-variation-settings: normal;\n".into()
    } else {
        format!("  font-variation-settings: {};\n", axes.join(", "))
    };
    format!(
        ".large-title, .title-1, .title-2, .title-3, .title-4, headerbar .title, windowtitle .title, preferencesgroup .heading {{\n  font-family: \"{}\";\n  font-weight: {};\n{axes}}}\n",
        set["display"].as_str().unwrap_or("Inter Display"),
        set["weight"].as_i64().unwrap_or(500)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn island(name: &str) -> Value {
        let file = format!("{}/../quickshell/.config/quickshell/island/themes/{name}.json", env!("CARGO_MANIFEST_DIR"));
        serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap()
    }

    #[test]
    fn every_set_is_whole_and_says_where_its_fonts_are_had() {
        let faces = island("faces");
        for theme in crate::theme::ALL {
            let data = island(theme);
            assert_eq!(sets(&data)[0], data["fonts"], "{theme}: its own set is the first");
            // A theme and its pair are asked for the same names.
            let names = |d: &Value| sets(d).iter().map(|s| s["name"].clone()).collect::<Vec<_>>();
            assert_eq!(names(&data), names(&island(&crate::theme::pair(theme))), "{theme}");
            for s in &sets(&data)[1..] {
                assert_eq!(
                    ["text", "display", "figures", "clock"].iter().filter(|k| s[**k].is_string()).count(),
                    4,
                    "{s}"
                );
                for f in asks(s) {
                    let text = how("It", &[f], &faces);
                    assert!(f.starts_with("Inter") || text.contains("https://") && text.contains("OFL"), "{text}");
                }
            }
        }
        for c in faces["code"].as_array().unwrap() {
            assert!(how("It", &[c["family"].as_str().unwrap()], &faces).contains("https://"));
        }
        assert!(faces["code"].as_array().unwrap().iter().any(|c| c["family"] == CODE));
    }
    #[test]
    fn a_theme_wears_what_was_chosen_for_it_or_its_pair() {
        let data = island("light");
        let kept = |s: &str| serde_json::from_str::<Map<String, Value>>(s).unwrap();
        let last = sets(&data).last().unwrap()["name"].as_str().unwrap();
        assert_eq!(worn("light", &data, &kept(&format!("{{\"dark\": \"{last}\"}}")))["name"], *last);
        // A set of another theme, one that does not exist, and none.
        for other in [&format!("{{\"ukiyo\": \"{last}\"}}"), "{\"dark\": \"gone\"}", "{}"] {
            assert_eq!(worn("light", &data, &kept(other)), &data["fonts"]);
        }
        assert_eq!(code(&kept("{}")), CODE);
    }
    #[test]
    fn a_font_is_there_under_any_of_its_names() {
        let there = families("Sprat,Sprat Medium\nInter Variable\nIosevka\\-X\n");
        assert_eq!(missing(&["Sprat", "Inter", "Iosevka-X", "Nunito"], &there), ["Nunito"]);
    }
    #[test]
    fn axes_reach_gtk() {
        let set = json!({ "text": "A", "text_axes": { "ROND": 100 }, "text_weight": 430, "display": "B", "axes": { "wdth": 112 }, "weight": 640 });
        assert_eq!(variations(&set), " @ROND=100,wght=430");
        assert_eq!(variations(&json!({ "text": "A" })), "");
        assert!(css(&set, 4).contains("\"wdth\" 112") && css(&set, 4).contains("640"));
        // GTK 3 does not know font axes.
        assert!(!css(&set, 3).contains("variation"));
        // A font without axes resets those of the theme's own.
        assert!(css(&json!({ "display": "B" }), 4).contains("normal"));
    }
}
