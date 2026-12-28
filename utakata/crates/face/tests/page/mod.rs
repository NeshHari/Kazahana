//! The settings page for tests and pictures, from a saved output of `utakata settings --json`.
use super::{Choice, Setting};

pub fn settings() -> Vec<Setting> {
    let all: serde_json::Value = serde_json::from_str(include_str!("settings.json")).unwrap();
    let text = |v: &serde_json::Value| v.as_str().unwrap().to_string();
    all.as_array()
        .unwrap()
        .iter()
        .map(|s| {
            let choices: Vec<Choice> = s["choices"]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| Choice { value: text(&c[0]), shows: text(&c[1]), example: text(&c[2]) })
                .collect();
            let place = |v: &serde_json::Value| choices.iter().position(|c| v == &c.value);
            Setting {
                name: text(&s["name"]),
                part: text(&s["part"]),
                title: text(&s["title"]),
                about: text(&s["about"]),
                free: s["free"] == true,
                at: place(&s["value"]).unwrap(),
                first: place(&s["first"]),
                choices,
            }
        })
        .collect()
}
