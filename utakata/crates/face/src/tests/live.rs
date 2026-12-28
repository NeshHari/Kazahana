//! Numbers that are held, by pointer and by key, and the names they go by.
use super::*;
use crate::{hand::Shape, look::Tone};

/// The middle of the first place in the note in front where this stands, in the window.
fn spot_of(t: &mut Try, what: &str) -> (f32, f32) {
    t.app.scene();
    let (x0, _) = t.app.column(t.app.right);
    let at = t.here().find(what).unwrap_or_else(|| panic!("no {what} in {}", t.here()));
    let App { words, pages, current, .. } = &mut t.app;
    let p = pages.get_mut(current).unwrap();
    let (a, y, h) = p.spot(words, at);
    let (b, ..) = p.spot(words, at + what.len());
    (x0 + (a + b) / 2.0, crate::app::HEAD + (y - p.top.value) as f32 + h / 2.0)
}
fn answers(t: &mut Try) -> Vec<String> {
    t.app
        .page()
        .reading()
        .lines
        .iter()
        .filter_map(|l| l.answer.as_ref())
        .map(|a| a.shown.replace('\u{2009}', " "))
        .collect()
}

#[test]
fn a_number_is_dragged_and_the_note_follows() {
    let before = "math\nrent: 900 EUR\nrent * 12\nrent / 3";
    let mut t = tried(&[before]);
    t.rest();
    let (x, y) = spot_of(&mut t, "900");
    assert_eq!(t.app.point(x, y), Shape::Sideways);
    t.app.press(x, y, false, false, false);
    for i in 1..=28 {
        t.app.point(x + i as f32, y);
        t.app.scene();
    }
    assert_eq!(t.here(), "math\nrent: 940 EUR\nrent * 12\nrent / 3");
    assert_eq!(answers(&mut t), ["11 280.00 EUR", "313.33 EUR"]);
    // It goes by where the pointer is: back is back. Never below nothing.
    t.app.point(x - 600.0, y);
    assert_eq!(t.here().lines().nth(1), Some("rent: 0 EUR"));
    t.app.point(x + 70.0, y);
    t.app.release();
    assert_eq!(t.here().lines().nth(1), Some("rent: 1010 EUR"));
    t.rest();
    // All of it is one step.
    t.press(Keysym::z, "c");
    assert_eq!(t.here(), before);
    t.press(Keysym::y, "c");
    assert_eq!(t.here().lines().nth(1), Some("rent: 1010 EUR"));
    t.app.settle_now();
    // Escape while it is held puts it back.
    t.wait(1.0);
    let (x, y) = spot_of(&mut t, "1010");
    t.app.press(x, y, false, false, false);
    t.app.point(x + 50.0, y);
    assert_ne!(t.here().lines().nth(1), Some("rent: 1010 EUR"));
    t.press(Keysym::Escape, "");
    t.app.point(x + 80.0, y);
    t.app.release();
    assert_eq!((t.here().lines().nth(1), t.app.asks.len()), (Some("rent: 1010 EUR"), 0));
}

#[test]
fn a_press_on_a_number_puts_the_caret_and_text_can_still_be_selected() {
    let note = "math\nrent: 900 EUR\n900 people came\nplain 900";
    let mut t = tried(&[note]);
    let (x, y) = spot_of(&mut t, "900");
    t.app.press(x, y, false, false, false);
    t.app.release();
    let at = t.app.page().lead();
    assert!((11..=14).contains(&at), "{at}");
    // From beside the number, or down from it, it selects.
    for (from, to) in [((x - 40.0, y), (x + 60.0, y)), ((x, y), (x + 5.0, y + 60.0))] {
        t.wait(1.0);
        t.app.press(from.0, from.1, false, false, false);
        for i in 1..=10 {
            let p = i as f32 / 10.0;
            t.app.point(from.0 + (to.0 - from.0) * p, from.1 + (to.1 - from.1) * p);
        }
        t.app.release();
        assert!(!t.app.page().ink.leading().is_empty());
    }
    assert_eq!(t.here(), note);
    // Two clicks take the word.
    t.wait(1.0);
    for _ in 0..2 {
        t.app.press(x, y, false, false, false);
        t.app.release();
    }
    let r = t.app.page().ink.leading().range();
    assert_eq!(&t.here()[r], "900");
}

#[test]
fn a_number_by_keys() {
    let mut t = tried(&["math\nrent: 900 EUR\nrent * 12"]);
    t.press(Keysym::Up, "").press(Keysym::End, "");
    for _ in 0..12 {
        t.press(Keysym::Up, "ca");
    }
    // It goes on in the steps it began with, also past a thousand and back.
    assert_eq!(t.here(), "math\nrent: 1020 EUR\nrent * 12");
    t.press(Keysym::Down, "cas").press(Keysym::Down, "ca");
    assert_eq!(t.here(), "math\nrent: 910 EUR\nrent * 12");
    t.press(Keysym::z, "c");
    assert_eq!(t.here(), "math\nrent: 900 EUR\nrent * 12");
    // Typing in between begins another step.
    t.press(Keysym::Up, "ca").write("5").press(Keysym::Up, "ca");
    assert_eq!(t.here(), "math\nrent: 9110 EUR\nrent * 12");
    t.press(Keysym::z, "c").press(Keysym::z, "c");
    assert_eq!(t.here(), "math\nrent: 910 EUR\nrent * 12");
    // In a sentence it works as well. Where there is none it says so, and a locked note stays.
    let mut t = tried(&["Tell 12 people\nnobody"]);
    t.press(Keysym::Up, "ca");
    assert_eq!(t.said(), "There is no number in this line");
    t.press(Keysym::Up, "").press(Keysym::Up, "cas");
    assert_eq!(t.here(), "Tell 22 people\nnobody");
    t.press(Keysym::l, "c").press(Keysym::Up, "ca");
    assert_eq!(t.here(), "Tell 22 people\nnobody");
}

#[test]
fn a_number_in_a_table_is_dragged_where_it_stands() {
    let note = "Boat\n\n| what | price | how many | sum = price * how many |\n|---|---|---|---|\n| rope | 2.50 EUR | 40 | |\n| Total | | | |\n";
    let mut t = tried(&[note]);
    t.press(Keysym::End, "c").rest();
    let id = t.app.current.clone();
    let mut p = t.app.pages.remove(&id).unwrap();
    let line = p.line_of(note.find("rope").unwrap());
    let w = p.width();
    let (s, l) = p.lay(&mut t.app.words, line, w, false);
    let (x, y) = (
        t.app.column(false).0 + s.cells[2].1 + s.cells[2].0.width() / 2.0,
        crate::app::HEAD + (p.y_of(line) - p.top.value) as f32 + l.height / 2.0,
    );
    t.app.pages.insert(id, p);
    t.app.scene();
    assert_eq!(t.app.point(x, y), Shape::Sideways);
    t.app.press(x, y, false, false, false);
    t.app.point(x + 28.0, y);
    t.app.scene();
    t.app.release();
    assert!(t.here().contains("| rope | 2.50 EUR | 44 | |"), "{}", t.here());
}

#[test]
fn a_name_shows_where_it_comes_from() {
    let mut t = tried(&["math\nrent: 900 EUR\nfood: 300 EUR\nrent * 12\nrent + food"]);
    let under = |t: &mut Try| t.app.scene().items.iter().filter(|i| i.tone == Tone::Companion && i.at.h <= 1.5).count();
    t.press(Keysym::Home, "c").rest();
    let (x, y) = spot_of(&mut t, "rent *");
    t.app.point(x - 10.0, y);
    assert_eq!(under(&mut t), 2);
    let (x, y) = spot_of(&mut t, "food:");
    t.app.point(x, y);
    assert_eq!(under(&mut t), 1);
    t.app.left();
    assert_eq!(under(&mut t), 0);
    // The caret on it does the same, once the hand rests.
    t.wait(1.0).press(Keysym::End, "c");
    assert_eq!(under(&mut t), 1);
}

/// The middle of the answer in this line, in the window.
fn answer_of(t: &mut Try, line: usize) -> (f32, f32) {
    t.app.scene();
    t.app
        .hots
        .iter()
        .find(|h| h.1 == crate::app::Hot::Answer(line))
        .map(|h| (h.0.x + h.0.w / 2.0, h.0.y + h.0.h / 2.0))
        .unwrap_or_else(|| panic!("no answer in line {line}"))
}
const FLAT: &str = "math\nrent: 900 EUR\npower: 65 EUR\nrent + power\nrent * 12";

#[test]
fn an_answer_is_set_and_the_note_finds_its_way_back() {
    let mut t = tried(&[FLAT]);
    t.press(Keysym::Return, "ca").write("15000").press(Keysym::Return, "");
    assert_eq!(t.here(), FLAT.replace("900", "1250"));
    assert_eq!(answers(&mut t), ["1315.00 EUR", "15 000.00 EUR"]);
    t.press(Keysym::z, "c");
    assert_eq!(t.here(), FLAT);
    // Where two numbers lead there, one chooses. The likelier one is first.
    t.press(Keysym::Up, "").press(Keysym::Return, "ca").write("1500 EUR");
    assert_eq!(
        t.app.live.aim.as_ref().unwrap().ways.iter().map(|w| w.to.as_str()).collect::<Vec<_>>(),
        ["1435", "600"]
    );
    t.press(Keysym::Down, "").press(Keysym::Return, "");
    assert_eq!(t.here(), FLAT.replace("65", "600"));
    // Escape leaves everything as it is, and the note has the keys again.
    t.press(Keysym::Return, "ca").write("7").press(Keysym::Escape, "").rest();
    assert!(t.app.live.aim.is_none());
    t.press(Keysym::End, "").write("!");
    assert_eq!(t.here(), FLAT.replace("65", "600").replace("rent + power", "rent + power!"));
}

#[test]
fn what_no_number_leads_to_is_said() {
    let mut t = tried(&[FLAT]);
    t.press(Keysym::Return, "ca").write("-5");
    assert!(t.app.live.aim.as_ref().unwrap().ways.is_empty());
    // Enter does nothing then, and with the answer as it was it only closes.
    t.press(Keysym::Return, "");
    assert!(t.app.aiming());
    t.press(Keysym::Escape, "").rest().press(Keysym::Return, "ca").press(Keysym::Return, "").rest();
    let gone = t.app.live.aim.is_none();
    assert_eq!((t.here(), gone), (FLAT, true));
    t.press(Keysym::Home, "c").press(Keysym::Return, "ca");
    assert_eq!(t.said(), "There is no answer in this line");
    t.press(Keysym::End, "c").press(Keysym::l, "c").press(Keysym::Return, "ca");
    assert!(!t.app.aiming());
}

#[test]
fn an_answer_is_dragged_and_the_number_behind_it_goes_along() {
    let mut t = tried(&[FLAT]);
    let (x, y) = answer_of(&mut t, 4);
    t.app.point(x, y);
    t.app.press(x, y, false, false, false);
    for i in 1..=76 {
        assert_eq!(t.app.point(x + i as f32, y), if i > 4 { Shape::Sideways } else { Shape::Hand });
        t.app.scene();
    }
    assert_eq!(t.here(), FLAT.replace("900", "1000"));
    assert_eq!(answers(&mut t), ["1065.00 EUR", "12 000.00 EUR"]);
    t.app.point(x, y);
    assert_eq!(t.here(), FLAT);
    t.app.point(x + 76.0, y);
    t.app.release();
    // It was no click, and it is one step to undo.
    assert!(t.app.copied.is_none());
    t.press(Keysym::z, "c");
    assert_eq!(t.here(), FLAT);
    // Escape puts it back.
    t.wait(1.0);
    t.app.press(x, y, false, false, false);
    t.app.point(x - 90.0, y);
    assert_ne!(t.here(), FLAT);
    t.press(Keysym::Escape, "");
    t.app.release();
    assert_eq!(t.here(), FLAT);
    // One click copies as ever, a second one opens the field, and a click beside it closes that.
    t.wait(1.0);
    let (x, y) = answer_of(&mut t, 4);
    t.app.point(x, y);
    t.app.press(x, y, false, false, false);
    t.app.release();
    assert_eq!((t.app.copied.map(|c| c.0), t.app.aiming()), (Some(4), false));
    // The words are on the clipboard at once. That it says so waits, as the second click would only cut it off.
    assert!(t.wishes.try_iter().any(|w| matches!(w, Wish::Copy(_))));
    let said = |t: &mut Try| {
        t.app.scene();
        t.app.page().said[&4].new.clone()
    };
    assert_ne!(said(&mut t), "Copied");
    t.wait(0.15);
    assert_ne!(said(&mut t), "Copied");
    t.app.press(x, y, false, false, false);
    t.app.release();
    assert!(t.app.aiming());
    t.rest().wait(0.3);
    assert_ne!(said(&mut t), "Copied");
    t.app.press(30.0, 60.0, false, false, false);
    t.app.release();
    assert!(!t.app.aiming());
    // One click alone says so after a moment, and not for long.
    t.rest().wait(1.0);
    t.app.press(x, y, false, false, false);
    t.app.release();
    t.wait(0.26);
    assert_eq!(said(&mut t), "Copied");
    t.wait(1.2);
    assert_ne!(said(&mut t), "Copied");
}

#[test]
fn an_answer_is_not_pointed_at_while_the_pointer_is_hidden() {
    let mut t = tried(&[FLAT]);
    let (x, y) = answer_of(&mut t, 4);
    // The ground under the answer.
    let lit = |t: &mut Try| t.app.scene().items.iter().any(|i| i.tone == Tone::Picked && i.at.has(x, y));
    t.app.point(x, y);
    assert!(lit(&mut t));
    t.app.typing();
    t.press(Keysym::End, "c").write(" ");
    assert!(!lit(&mut t));
    t.app.point(x + 1.0, y);
    assert!(lit(&mut t));
}

#[test]
fn a_half_written_unit_does_not_pile_up_digits() {
    use crate::paint::What;
    for frames in 1..=8 {
        let mut t = tried(&["math\n"]);
        t.press(Keysym::End, "c").rest();
        for c in "20% off 80 EUR".chars() {
            t.write(&c.to_string());
            for _ in 0..frames {
                let scene = t.app.scene();
                // Digits that are well seen, right of the text and above the foot.
                let seen: Vec<_> = scene
                    .items
                    .iter()
                    .filter(|i| i.alpha > 110 && matches!(i.what, What::Words(_)) && i.at.x > 320.0)
                    .map(|i| i.pixels())
                    .filter(|p| p.y0 > 60 && p.y1 < 400)
                    .collect();
                for (i, a) in seen.iter().enumerate() {
                    for b in &seen[i + 1..] {
                        let both = a.both(*b);
                        assert!(both.empty() || both.x1 - both.x0 <= 3, "{frames} frames after {c:?}: {a:?} {b:?}");
                    }
                }
                t.app.tick(1.0 / 60.0);
            }
        }
        t.rest();
        assert_eq!(t.app.page().said[&1].new, "64.00 EUR");
    }
}

#[test]
fn a_way_is_chosen_with_the_pointer() {
    let mut t = tried(&[FLAT]);
    t.press(Keysym::Up, "").press(Keysym::Return, "ca").write("1500").rest();
    let r = t.app.hots.iter().find(|h| h.1 == crate::app::Hot::Way(1)).unwrap().0;
    let (x, y) = (r.x + 20.0, r.y + r.h / 2.0);
    assert_eq!(t.app.point(x, y), Shape::Hand);
    t.app.press(x, y, false, false, false);
    t.app.release();
    assert_eq!(t.here(), FLAT.replace("65", "600"));
}

#[test]
fn answers_roll_on_smoothly_under_the_finger() {
    let mut t = tried(&["math\nrent: 900 EUR\nrent * 12\nrent / 3"]);
    t.rest();
    let (x, y) = spot_of(&mut t, "900");
    t.app.point(x, y);
    t.app.press(x, y, false, false, false);
    // The hundreds of "10 800.00 EUR" while the pointer moves two pixels with each frame.
    let hundreds = |t: &mut Try| {
        t.app
            .page()
            .said
            .get(&2)
            .and_then(|s| s.digits.as_ref())
            .and_then(|d| d.cells.iter().find(|c| c.place.1 == 2 && !c.place.2))
            .and_then(|c| c.spin)
            .map(|s| s.value)
    };
    let (mut last, mut seen) = (None::<f64>, 0);
    for i in 1..=100 {
        t.app.point(x + 2.0 * i as f32, y);
        t.app.scene();
        t.app.tick(1.0 / 60.0);
        let now = hundreds(&mut t);
        // Whole turns that nobody could count are left out, and otherwise it only goes on, never by a leap.
        if let (Some(a), Some(b)) = (last, now) {
            let by = (b - a).rem_euclid(10.0);
            assert!(by < 3.0 || by > 9.99, "frame {i}: from {a} to {b}");
            seen += 1;
        }
        last = now;
    }
    assert!(seen > 80, "{seen}");
    t.app.release();
    t.rest();
    assert!(t.app.page().said.values().all(|s| s.still()));
}
