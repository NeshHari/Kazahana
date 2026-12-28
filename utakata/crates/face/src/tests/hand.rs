//! The pointer: buttons, boxes, links, selections and items that are carried.
use super::*;

#[test]
fn undone_and_done_again_by_hand() {
    let mut t = tried(&["one"]);
    come(&mut t);
    // Nothing to undo: it cannot be clicked.
    assert!(!t.app.hots.iter().any(|h| h.1 == Hot::Do(Do::Undo)));
    t.write("s").rest();
    t.app.scene();
    tap(&mut t, Hot::Do(Do::Undo));
    assert_eq!(t.here(), "one");
    tap(&mut t, Hot::Do(Do::Redo));
    assert_eq!(t.here(), "ones");
    // Pressed, but released elsewhere: nothing happens.
    let (x, y) = middle(&t, &Hot::Do(Do::Undo));
    t.app.point(x, y);
    t.app.press(x, y, false, false, false);
    t.app.point(300.0, 200.0);
    t.app.release();
    assert_eq!(t.here(), "ones");
}

#[test]
fn boxes_and_links_by_hand() {
    let mut t =
        try_with(&["list\nmilk\nbread\nsee https://example.org/ there"], Taste { sink: false, ..Taste::default() });
    let end = t.here().len();
    t.press(Keysym::Home, "c").rest();
    come(&mut t);
    tap(&mut t, Hot::Box(1));
    let ticked = t.here().to_string();
    assert_ne!(ticked.len(), 0);
    assert!(ticked.contains("milk") && ticked != "list\nmilk\nbread\nsee https://example.org/ there", "{ticked}");
    assert!(!picked(&t).contains("milk"));
    // The second click of a double click does not undo it, a later one does.
    let (x, y) = middle(&t, &Hot::Box(1));
    click(&mut t, x, y);
    let once = t.here().to_string();
    click(&mut t, x, y);
    assert_eq!(t.here(), once);
    assert_ne!(once, ticked);
    assert!(t.here().len() >= end);
    // The undone tick is drawn undone as well.
    t.wait(1.0);
    tap(&mut t, Hot::Do(Do::Undo));
    let box_ = &t.app.pages[&t.app.current].ticks;
    assert!(!box_.is_empty() && box_.iter().all(|b| b.1.value == if t.here() == ticked { 1.0 } else { 0.0 }));
    let to = t.app.hots.iter().find_map(|h| if let Hot::Link(l) = &h.1 { Some(l.clone()) } else { None }).unwrap();
    t.wishes.try_iter().count();
    t.wait(1.0);
    tap(&mut t, Hot::Link(to));
    assert!(t.wishes.try_iter().any(|w| matches!(w, Wish::Open(_))));
}

#[test]
fn a_selection_goes_on_past_the_edge() {
    let long = (0..80).map(|i| format!("line {i}\n")).collect::<String>();
    let mut t = tried(&[&long]);
    t.press(Keysym::Home, "c").rest();
    t.app.scene();
    let (x, y) = spot(&mut t, 0);
    t.app.point(x, y);
    t.app.press(x, y, false, false, false);
    t.app.point(x, 479.0);
    assert!(t.app.moving());
    for _ in 0..90 {
        t.app.scene();
        t.app.tick(1.0 / 60.0);
    }
    t.app.release();
    t.rest();
    let far = picked(&t).lines().count();
    assert!(far > 25, "{far} lines");
    // The scroll bar follows, and can be dragged.
    come(&mut t);
    let bar = t.app.hots.iter().find(|h| h.1 == Hot::Bar).unwrap().0;
    let x = bar.x + bar.w / 2.0;
    click(&mut t, x, bar.y + bar.h - 6.0);
    let p = &t.app.pages[&t.app.current];
    assert!((p.top.value - p.end()).abs() < 1.0);
    assert_eq!(picked(&t).lines().count(), far);
}

#[test]
fn the_right_button_has_what_belongs_there() {
    let mut t = tried(&["one two"]);
    t.app.scene();
    let (x, y) = spot(&mut t, 5);
    click(&mut t, x, y);
    click(&mut t, x, y);
    assert_eq!(picked(&t), "two");
    // A press on the selection keeps it.
    t.app.menu_at(x, y);
    t.rest();
    t.app.scene();
    assert_eq!(picked(&t), "two");
    tap(&mut t, Hot::Item(2));
    assert_eq!(t.here(), "one ");
    assert!(t.wishes.try_iter().any(|w| matches!(w, Wish::Copy(..))));
    // A click beside it only closes it.
    t.app.menu_at(x, y);
    t.rest();
    t.app.scene();
    click(&mut t, 20.0, 300.0);
    assert!(t.app.menu.is_none());
    // And by keys: down to the first that can be done, which is undoing.
    t.press(Keysym::F10, "s").press(Keysym::Down, "").press(Keysym::Return, "").rest();
    assert_eq!(t.here(), "one two");
    t.press(Keysym::Menu, "").press(Keysym::Escape, "").rest();
    assert!(t.app.menu.is_none());
}

#[test]
fn thrown_away_and_brought_back_by_hand() {
    let mut t = tried(&["a", "b", "c"]);
    t.press(Keysym::w, "c").rest();
    t.app.scene();
    assert_eq!(t.texts(), ["b", "c"]);
    tap(&mut t, Hot::Do(Do::BringBack));
    assert_eq!(t.texts().len(), 3);
    // The same among all of them, with the buttons at the bottom.
    t.press(Keysym::o, "c").rest();
    t.app.point(400.0, 470.0);
    t.app.scene();
    tap(&mut t, Hot::Key(Keysym::w, "c"));
    assert_eq!(t.texts().len(), 2);
    tap(&mut t, Hot::Do(Do::BringBack));
    assert_eq!(t.texts().len(), 3);
    tap(&mut t, Hot::Key(Keysym::Return, ""));
    assert!(t.app.grid.is_none());
}

#[test]
fn a_line_over_the_note_takes_the_pointer() {
    let mut t = tried(&["milk and milk"]);
    t.press(Keysym::f, "c").write("milk").rest();
    t.app.scene();
    let r = t.app.hots.iter().rev().find(|h| matches!(h.1, Hot::Finder(_))).unwrap().0;
    let (x, y) = (r.x + 24.0, r.y + 20.0);
    click(&mut t, x, y);
    click(&mut t, x, y);
    assert_eq!(t.app.field().unwrap().picked(), "milk");
    tap(&mut t, Hot::Do(Do::Next));
    assert!(t.app.find.is_some());
    // A click in the note goes there.
    let (x, y) = spot(&mut t, 6);
    click(&mut t, x, y + 0.0);
    assert!(t.app.field().is_none());
}

#[test]
fn an_item_is_carried_by_its_bullet() {
    let mut t = tried(&["Trip\n- tent\n  - pegs\n- food\n- maps"]);
    t.rest();
    t.app.scene();
    let (x, y) = middle(&t, &Hot::Grip(1));
    let (_, low) = middle(&t, &Hot::Grip(4));
    t.app.press(x, y, false, false, false);
    t.app.point(x, y + 10.0);
    t.app.point(x, low + 11.0);
    t.rest();
    assert!(t.app.lift.is_some());
    t.app.release();
    assert_eq!(t.here(), "Trip\n- food\n- maps\n- tent\n  - pegs");
    t.press(Keysym::z, "c");
    assert_eq!(t.here(), "Trip\n- tent\n  - pegs\n- food\n- maps");
    // Sideways it goes under the one above. Escape lets go, and nothing happened.
    t.rest();
    t.app.scene();
    let (x, y) = middle(&t, &Hot::Grip(3));
    for keep in [false, true] {
        t.app.press(x, y, false, false, false);
        t.app.point(x + 26.0, y);
        t.rest();
        if !keep {
            t.press(Keysym::Escape, "");
        }
        t.app.release();
        assert_eq!(
            t.here(),
            if keep { "Trip\n- tent\n  - pegs\n  - food\n- maps" } else { "Trip\n- tent\n  - pegs\n- food\n- maps" }
        );
        t.rest();
        t.app.scene();
    }
    assert!(t.app.asks.is_empty());
}
