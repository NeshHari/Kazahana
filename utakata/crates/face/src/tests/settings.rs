//! The page of settings, and what single settings do.
use super::*;

#[test]
fn less_motion_is_none() {
    let mut t = try_with(&["a", "b"], Taste { still: true, settings: page::settings(), ..Taste::default() });
    for (sym, mods) in [
        (Keysym::Right, "a"),
        (Keysym::o, "c"),
        (Keysym::Escape, ""),
        (Keysym::backslash, "c"),
        (Keysym::slash, "c"),
        (Keysym::Escape, ""),
        (Keysym::comma, "c"),
        (Keysym::Right, ""),
        (Keysym::Down, ""),
        (Keysym::Return, ""),
        (Keysym::Escape, ""),
    ] {
        t.press(sym, mods);
        t.app.scene();
        t.app.tick(1.0 / 60.0);
        assert!(!t.app.moving(), "{sym:?} still moves");
    }
}

/// The settings asked for since the last call.
fn set(t: &Try) -> Vec<(String, Option<String>)> {
    t.wishes
        .try_iter()
        .filter_map(|w| if let Wish::Set { name, value } = w { Some((name, value)) } else { None })
        .collect()
}
fn on(t: &Try, name: &str) -> String {
    let s = t.app.taste.settings.iter().find(|s| s.name == name).unwrap();
    s.choices[s.at].value.clone()
}

#[test]
fn settings_are_walked_through_and_changed() {
    let mut t = with_settings(&["a note"]);
    let first = page::settings().remove(0);
    let (name, is) = (first.name.clone(), first.choices[first.at].value.clone());
    let next = first.choices[first.at + 1].value.clone();
    t.press(Keysym::comma, "c").press(Keysym::Right, "").rest();
    assert_eq!(set(&t), [(name.clone(), Some(next.clone()))]);
    assert_eq!(on(&t, &name), next);
    t.press(Keysym::z, "c").rest();
    assert_eq!((set(&t), on(&t, &name)), (vec![(name.clone(), Some(is.clone()))], is));
    t.press(Keysym::z, "c");
    assert_eq!(t.said(), "There is nothing to undo");
    // By its name, and then by one of its choices.
    t.write("currency").press(Keysym::Return, "").write("yen").rest().press(Keysym::Return, "").rest();
    assert_eq!((set(&t), on(&t, "sums.currency")), (vec![("sums.currency".into(), Some("JPY".into()))], "JPY".into()));
    // Nothing went into the note, and Escape goes one step at a time.
    t.press(Keysym::Escape, "").rest();
    assert!(t.app.choosing());
    t.press(Keysym::Escape, "").rest();
    assert_eq!((t.app.choosing(), t.here()), (false, "a note"));
}

#[test]
fn settings_open_by_their_word_and_take_what_is_typed() {
    let mut t = with_settings(&["a note"]);
    t.write("\n::settings\n").rest();
    assert!(t.app.choosing());
    assert_eq!(t.here(), "a note");
    let size = page::settings().into_iter().find(|s| s.name == "window.size").unwrap();
    t.write(&size.title.to_lowercase()).press(Keysym::Return, "").write("17.5").rest().press(Keysym::Return, "").rest();
    assert_eq!(set(&t), [(size.name, Some("17.5".into()))]);
    // The last choice goes no further.
    let first = page::settings().remove(0);
    t.press(Keysym::Escape, "").rest();
    for _ in 0..60 {
        t.press(Keysym::Left, "");
    }
    t.rest();
    assert_eq!(on(&t, &first.name), first.choices[0].value);
}

#[test]
fn an_older_word_from_the_file_takes_nothing_back() {
    let mut t = with_settings(&["a"]);
    let first = page::settings().remove(0);
    t.press(Keysym::comma, "c").press(Keysym::Right, "").press(Keysym::Right, "");
    let mine = on(&t, &first.name);
    // The file as it was before the second one came into it.
    let mut taste = t.app.taste.clone();
    taste.settings[0].at = first.at + 1;
    let look = t.app.look.clone();
    t.app.order(Order::Kept);
    t.app.dress(look.clone(), taste.clone());
    assert_eq!(on(&t, &first.name), mine);
    t.app.order(Order::Kept);
    // Now the file counts, whoever wrote it.
    t.app.dress(look, taste);
    assert_eq!(on(&t, &first.name), first.choices[first.at + 1].value);
}

#[test]
fn settings_by_hand() {
    let mut t = with_settings(&["a"]);
    t.press(Keysym::comma, "c").rest();
    t.app.scene();
    let all = page::settings();
    tap(&mut t, Hot::Step(0, 1));
    assert_eq!(set(&t).len(), 1);
    // The first press on a row marks it, the next opens it.
    tap(&mut t, Hot::Setting(2));
    assert!(t.app.choose.as_ref().unwrap().inner.is_none());
    tap(&mut t, Hot::Setting(2));
    tap(&mut t, Hot::Choice(1));
    assert_eq!(on(&t, &all[2].name), all[2].choices[1].value);
    t.app.press(3.0, 3.0, false, false, false);
    t.app.release();
    assert!(!t.app.choosing());
}

#[test]
fn a_new_note_begins_as_one_likes() {
    let mut t = try_with(&["a", "b"], Taste { start: "list".into(), ..Taste::default() });
    t.press(Keysym::n, "c").rest();
    assert_eq!(t.here(), "list\n");
    // Left as it began, it is gone.
    t.press(Keysym::Right, "a").rest();
    assert_eq!(t.texts(), ["a", "b"]);
    t.press(Keysym::n, "c").write("milk").rest();
    assert_eq!(t.texts().len(), 3);
    assert!(t.texts()[0].starts_with("list\n") && t.texts()[0].ends_with("milk"));
}

#[test]
fn a_description_is_shown_whole_in_a_narrow_window() {
    use crate::{
        look::Tone,
        words::{Face, Hand, Wish as Text},
    };
    let mut t = try_with(&["one"], Taste { settings: page::settings(), ..Taste::default() });
    for w in [360.0, 420.0, 560.0, 900.0] {
        t.app.resize(w, 480.0, 1.0);
        let (r, view) = t.app.choose_place();
        for s in page::settings() {
            let l = t.app.words.lay(Text {
                text: &s.about,
                hands: &[],
                base: Hand::new(Face::Text, 400, Tone::Soft),
                size: 12.0,
                line: 17.0,
                width: Some(r.w - 40.0),
                cut: false,
                hang: None,
            });
            // Under the list, and above the keys.
            assert!(9.0 + l.height <= r.h - 50.0 - view - 32.0, "{w} wide: {}", s.about);
        }
    }
}
