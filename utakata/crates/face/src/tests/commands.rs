//! The palette, commands of one's own, timers, and the hints that show what there is.
use super::*;
use utakata_ink::Act;

#[test]
fn the_palette_does_what_it_says() {
    let mut t = tried(&["a", "b"]);
    t.press(Keysym::slash, "c").write("older").press(Keysym::Return, "").rest();
    assert_eq!(t.here(), "b");
    t.press(Keysym::slash, "c").write("make it a list").press(Keysym::Return, "").rest();
    assert_eq!((t.here(), t.app.palette.is_none()), ("list\nb", true));
}

#[test]
fn commands_of_ones_own() {
    let mut t = try_with(&["b\na\n"], Taste { commands: vec![("sort".into(), "Sort".into())], ..Taste::default() });
    t.write("::sort down\n").rest();
    assert_eq!(t.here(), "b\na");
    let run = t
        .wishes
        .try_iter()
        .find_map(|w| if let Wish::Run { name, text, args, .. } = w { Some((name, text, args)) } else { None });
    assert_eq!(run, Some(("sort".into(), "b\na".into(), vec!["down".into()])));
    let note = t.app.current.clone();
    t.app.order(Order::Came { note, given: "b\na".into(), at: vec![], text: "a\nb".into() });
    assert_eq!(t.here(), "a\nb");
    t.press(Keysym::z, "c");
    assert_eq!(t.here(), "b\na");
    t.write("\n::nothing\n");
    assert_eq!(t.said(), "There is no command called “nothing”");
}

#[test]
fn a_command_changes_only_what_it_was_given() {
    let taste = || Taste { commands: vec![("sort".into(), "Sort".into())], ..Taste::default() };
    // From the palette, with the selection. Gives back the answer to what was sent.
    let run = |t: &mut Try, text: &str| {
        t.press(Keysym::slash, "c").write("::sort").press(Keysym::Return, "").rest();
        let sent = t.wishes.try_iter().find_map(|w| match w {
            Wish::Run { note, text, at, .. } => Some((note, text, at)),
            _ => None,
        });
        let (note, given, at) = sent.unwrap();
        (given.clone(), Order::Came { note, given, at, text: text.into() })
    };
    let mut t = try_with(&["title\nc\nb\nend"], taste());
    t.app.act(Act::Put { at: 6, select: false });
    t.app.act(Act::Put { at: 9, select: true });
    let (given, came) = run(&mut t, "b\nc");
    assert_eq!(given, "c\nb");
    t.app.order(came);
    assert_eq!(t.here(), "title\nb\nc\nend");
    t.press(Keysym::z, "c");
    assert_eq!(t.here(), "title\nc\nb\nend");
    // Several selections: each has its line.
    let mut t = try_with(&["x1 x2"], taste());
    t.app.change(|p| {
        p.ink.choose(&[utakata_ink::Caret::over(0..2), utakata_ink::Caret::over(3..5)]);
        vec![]
    });
    let (given, came) = run(&mut t, "Y1\nY2");
    assert_eq!(given, "x1\nx2");
    t.app.order(came);
    assert_eq!(t.here(), "Y1 Y2");
    // What was typed while it ran is never lost.
    let mut t = try_with(&["b\na"], taste());
    let (_, came) = run(&mut t, "a\nb");
    t.press(Keysym::End, "c").write(" typed");
    t.app.order(came);
    assert_eq!(t.here(), "b\na typed");
    assert!(t.said().contains("stays as it is"), "{}", t.said());
}

#[test]
fn what_a_command_adds_leaves_the_selection_as_it_is() {
    let mut t = tried(&["one two"]);
    let note = t.app.current.clone();
    t.app.act(Act::Put { at: 0, select: false });
    t.app.act(Act::Put { at: 3, select: true });
    t.app.order(Order::Put { note: note.clone(), text: "!".into() });
    assert_eq!(t.here(), "one! two");
    t.app.order(Order::Put { note, text: "?".into() });
    assert_eq!(t.here(), "one!? two");
}

#[test]
fn what_is_added_to_a_locked_note_goes_into_a_new_one() {
    let mut t = tried(&["mine"]);
    t.press(Keysym::l, "c");
    t.app.order(Order::Append("more".into()));
    assert_eq!(t.here(), "more");
    assert_eq!(t.texts(), ["more", "mine"]);
}

#[test]
fn an_input_method_gets_no_nul_and_the_caret_of_the_field() {
    let mut t = tried(&["a\0b"]);
    t.press(Keysym::End, "c");
    assert_eq!(t.app.surrounding(), ("a b".into(), 3, 3));
    let note = t.app.caret_seen();
    t.press(Keysym::slash, "c").write("older").rest();
    t.app.scene();
    let field = t.app.caret_seen();
    let sheet = t.app.palette.as_ref().unwrap().open.now;
    assert!(field != note && sheet.has(field.x, field.y) && field.x > sheet.x + 30.0, "{field:?} in {sheet:?}");
}

#[test]
fn a_window_never_shown_does_not_wake() {
    let mut t = tried(&["timer 10 tea"]);
    t.press(Keysym::S, "cs").rest().wait(5.0);
    assert!(t.app.wake_at().is_some());
    let keep = Keep::open(&t.folder).unwrap();
    let look = Look::of(include_str!("../../tests/themes/dark.json"), None).unwrap();
    let taste = Taste { clocks: vec![("n".into(), "tea".into(), Some(NOW + 600_000))], fresh: 5, ..Taste::default() };
    let mut app = App::new(keep, taste, look, channel().0, NOW).unwrap();
    assert_eq!(app.wake_at(), None);
    let n = app.keep.notes().len();
    app.shown();
    assert!(app.wake_at().is_some() && app.keep.notes().len() == n);
}

#[test]
fn a_timer_runs_and_rings() {
    let mut t = tried(&["timer 10 tea"]);
    t.press(Keysym::S, "cs").rest();
    let end = t
        .wishes
        .try_iter()
        .find_map(|w| if let Wish::Clock { name, end, running: true, .. } = w { Some((name, end)) } else { None });
    assert_eq!(end, Some(("tea".into(), Some(NOW + 600_000))));
    assert_eq!(t.app.runs[0].face(NOW + 60_000).0, "9:00");
    let note = t.app.current.clone();
    t.app.order(Order::Rang { note, name: "tea".into() });
    assert!(t.app.runs.is_empty());
}

#[test]
fn the_first_time_one_can_write_at_once() {
    let mut t = tried(&[]);
    assert_eq!((t.here(), t.texts().len()), ("", 2));
    assert!(t.texts()[1].starts_with("Welcome to Utakata\nEverything"));
    t.rest().app.scene();
    assert!(t.app.hots.iter().any(|h| h.1 == Hot::Could));
    // The line that is shown is written by its key, and is what it said it would be.
    t.press(Keysym::Tab, "");
    assert_eq!(t.here(), "3 nights at 95 EUR =");
    assert_eq!(t.app.page().reading().lines[0].answer.as_ref().unwrap().shown, "285.00 EUR");
    t.press(Keysym::z, "c");
    assert_eq!(t.here(), "");
    // Another one, and by the pointer. A word goes on in the next line.
    t.press(Keysym::Down, "").rest();
    t.app.scene();
    tap(&mut t, Hot::Could);
    assert_eq!(t.here(), "list\n");
    // In a note with something in it Tab does what it always does.
    t.write("milk").press(Keysym::Tab, "");
    assert_eq!(t.here(), "list\n  milk");
}

#[test]
fn every_line_an_empty_note_shows_has_its_answer() {
    let mut t = tried(&["a", "b", "c", "d"]);
    t.press(Keysym::n, "c");
    let mut seen = std::collections::HashSet::new();
    for _ in 0..10 {
        t.press(Keysym::Tab, "");
        seen.insert(t.here().to_string());
        t.press(Keysym::z, "c").press(Keysym::Down, "");
    }
    assert_eq!(seen.len(), 10, "{seen:?}");
}

#[test]
fn hints_come_in_a_pause_and_not_for_ever() {
    let mut t = try_with(&["math"], Taste { taught: Some(vec![]), ..Taste::default() });
    let hint = |t: &Try| t.app.teach.now.as_ref().filter(|n| n.4.goal > 0.0).map(|n| n.0);
    t.press(Keysym::End, "c").write("\n2 * 21");
    t.wait(0.5);
    assert_eq!(hint(&t), None);
    t.wait(1.0);
    assert_eq!(hint(&t), Some("answer"));
    assert!(t.wishes.try_iter().any(|w| w == Wish::Taught("answer".into())));
    // Its key makes it go, for good.
    t.press(Keysym::C, "cs");
    assert_eq!(hint(&t), None);
    t.wait(60.0).write("\n3 * 4");
    t.wait(1.5);
    assert_ne!(hint(&t), Some("answer"));
    // Without a list of what was seen there are none.
    let mut t = tried(&["math\n1 + 1"]);
    t.write(" + 2").wait(2.0);
    assert_eq!(hint(&t), None);
}
