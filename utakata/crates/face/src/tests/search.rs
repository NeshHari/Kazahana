//! Searching, and the links from one note to another.
use super::*;

#[test]
fn finding_and_putting_something_else_there() {
    let mut t = tried(&["tea and Tea\ntea"]);
    t.press(Keysym::h, "c").write("tea").press(Keysym::Tab, "").write("milk").press(Keysym::Return, "c").rest();
    assert_eq!(t.here(), "milk and milk\nmilk");
    assert_eq!(t.said(), "Replaced in 3 places");
    t.press(Keysym::Escape, "").press(Keysym::z, "c").rest();
    assert_eq!(t.here(), "tea and Tea\ntea");
}
#[test]
fn a_search_opens_at_the_place() {
    let long =
        format!("Ferry\n{}the old lighthouse\n{}and the lighthouse again", "a line\n".repeat(60), "more\n".repeat(60));
    let mut t = tried(&["one", &long, "three"]);
    t.press(Keysym::k, "c").write("lighthose ferry").rest().press(Keysym::Return, "").rest();
    let at = t.here().find("lighthouse").unwrap();
    let p = &t.app.pages[&t.app.current];
    // "Ferry" in the title comes first, F3 goes on to the others and round.
    assert_eq!((p.found.len(), p.lead()), (3, 5));
    t.press(Keysym::F3, "").rest();
    assert_eq!(picked(&t), "lighthouse");
    assert_eq!(t.app.pages[&t.app.current].ink.leading().range().start, at);
    assert!(t.app.pages[&t.app.current].top.value > 500.0 && t.app.find.is_none());
    // A letter takes the marks away. It is still the same search on the next Ctrl K, until something else is typed.
    t.press(Keysym::End, "").write("!").rest();
    assert!(t.app.pages[&t.app.current].found.is_empty());
    t.press(Keysym::k, "c").rest();
    assert_eq!(
        (t.app.grid.as_ref().unwrap().field.text(), t.app.grid.as_ref().unwrap().order.len()),
        ("lighthose ferry", 1)
    );
    t.write("three").rest();
    assert_eq!(t.app.grid.as_ref().unwrap().order.len(), 1);
    t.press(Keysym::Return, "").rest();
    assert_eq!(t.here(), "three");
    // And back to where one was.
    t.press(Keysym::B, "cs").rest();
    assert!(t.here().starts_with("Ferry"));
}

#[test]
fn links_lead_there_and_back() {
    let mut t = tried(&[
        "Plan\nsee [[harbour]] and [[Winter]]",
        "Harbour\nat seven",
        "list: Boat\n[[Harbour]] keys",
        "Tuesday\nnear the harbour",
    ]);
    t.press(Keysym::Right, "a").rest().wait(1.0);
    assert_eq!(t.app.foot_links(&t.app.current), Some(("2 notes link here".into(), Do::Links)));
    t.press(Keysym::L, "cs").rest();
    let all = |t: &Try| {
        t.app
            .palette
            .as_ref()
            .unwrap()
            .list
            .iter()
            .map(|e| format!("{}, {}, {}", e.name, e.keys, e.more))
            .collect::<Vec<_>>()
    };
    let mut seen = all(&t);
    seen.sort();
    assert_eq!(
        seen,
        [
            "Plan, links here, see harbour and Winter",
            "Tuesday, names it, near the harbour",
            "list: Boat, links here, Harbour keys"
        ]
    );
    // Enter goes to the place of the link.
    t.write("plan").press(Keysym::Return, "").rest();
    assert_eq!((t.here().lines().next().unwrap(), t.app.pages[&t.app.current].lead()), ("Plan", 20));
    t.press(Keysym::O, "cs").rest();
    assert!(t.here().starts_with("Harbour"));
    t.press(Keysym::B, "cs").rest().press(Keysym::L, "cs").rest();
    assert_eq!(all(&t), ["Harbour, linked from here, at seven", "Winter, not written yet, "]);
    // A note that is not there yet is made, and goes again if nothing is written in it.
    t.press(Keysym::Down, "").press(Keysym::Return, "").rest();
    assert_eq!((t.here(), t.texts().len()), ("Winter\n", 5));
    t.press(Keysym::B, "cs").rest();
    assert_eq!((t.texts().len(), t.here().starts_with("Plan")), (4, true));
    // The way back ends.
    for _ in 0..4 {
        t.press(Keysym::B, "cs").rest();
    }
    assert_eq!(t.said(), "You have not come here from another note");
}

#[test]
fn a_look_at_the_note_behind_a_link() {
    let mut t = tried(&["Plan\n\n\nsee [[harbour]]", "Harbour\nat seven"]);
    t.press(Keysym::Home, "c").rest();
    t.app.scene();
    let link = Hot::Link("[[harbour]]".into());
    let (x, y) = middle(&t, &link);
    t.app.point(x, y);
    t.wait(0.1);
    assert!(t.app.links.peek.is_none());
    t.wait(0.5).rest();
    t.app.scene();
    let now = t.app.links.peek.as_ref().unwrap().open.now;
    assert!(now.y > y && now.y + now.h < 480.0);
    // On its way onto the note it stays, and a click there goes to it.
    t.app.point(x, now.y - 3.0);
    t.app.point(x, now.y + 40.0);
    t.rest();
    assert!(t.app.links.peek.is_some());
    click(&mut t, x, now.y + 40.0);
    assert_eq!(t.here(), "Harbour\nat seven");
    assert!(t.app.links.peek.is_none());
    // Away from it, and with any key, it closes.
    t.press(Keysym::B, "cs").rest();
    t.app.scene();
    for key in [false, true] {
        t.app.point(x, y);
        t.wait(0.5).rest();
        assert!(t.app.links.peek.is_some());
        if key {
            t.press(Keysym::Shift_L, "");
        } else {
            t.app.point(500.0, 420.0);
        }
        t.rest();
        assert!(t.app.links.peek.is_none());
        t.app.point(500.0, 420.0);
    }
}

#[test]
fn searches_to_choose_from() {
    let mut t = tried(&["a #tea", "b #tea", "list: c\nmilk", "d", "e", "f", "g", "h"]);
    t.press(Keysym::o, "c").rest();
    t.app.scene();
    tap(&mut t, Hot::Seek("#tea".into()));
    let g = t.app.grid.as_ref().unwrap();
    assert_eq!((g.field.text(), g.order.len()), ("#tea", 2));
    // What finds every note is not offered.
    t.press(Keysym::Escape, "").rest();
    t.app.scene();
    assert!(!t.app.hots.iter().any(|h| h.1 == Hot::Seek("today".into())));
}
