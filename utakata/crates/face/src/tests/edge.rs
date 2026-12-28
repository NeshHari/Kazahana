//! The window that goes by the note, and sheets that come out of what was pressed.
use super::*;

#[test]
fn the_window_goes_by_the_note() {
    let mut t = tried(&["one", &"line\n".repeat(60)]);
    t.app.room = Some(600.0);
    let high = |t: &mut Try| {
        let h = t.app.high();
        t.app.resize(640.0, h, 1.0);
        t.app.scene();
        h
    };
    assert_eq!(high(&mut t), 300.0);
    t.write(&"\nmore".repeat(8));
    let nine = high(&mut t);
    assert!(nine > 300.0 && nine < 420.0, "{nine}");
    // There is room for the next lines before the window is higher.
    t.press(Keysym::Return, "").press(Keysym::Return, "");
    let c = t.app.caret_place();
    assert!(c.y + c.h <= nine - 38.0, "{c:?} in {nine}");
    let ten = high(&mut t);
    assert!(ten > nine);
    // Deleting shrinks the window after a pause, not while typing.
    for _ in 0..5 {
        t.press(Keysym::BackSpace, "");
    }
    for _ in 0..5 {
        t.press(Keysym::BackSpace, "");
    }
    assert_eq!(high(&mut t), ten);
    t.wait(1.0);
    assert!(high(&mut t) < ten);
    // Never more than there is. A sheet over the note gets the room it needs while it is open.
    t.press(Keysym::Right, "a").rest();
    assert_eq!(high(&mut t), 600.0);
    t.press(Keysym::Left, "a").rest().wait(1.0);
    let low = high(&mut t);
    t.press(Keysym::slash, "c");
    assert!(high(&mut t) > 400.0);
    t.press(Keysym::Escape, "");
    assert_eq!(high(&mut t), low);
    t.press(Keysym::o, "c");
    assert_eq!(high(&mut t), 600.0);
}

#[test]
fn its_edge_flows_and_never_lies_over_the_caret() {
    let mut t = tried(&["one", &"line\n".repeat(60)]);
    t.app.room = Some(600.0);
    let look = |t: &mut Try| {
        t.app.tick(1.0 / 60.0);
        let h = t.app.reach();
        t.app.scene();
        h
    };
    // The first frame is as high as the last.
    assert_eq!((t.app.reach(), t.app.moving()), (300.0, false));
    t.press(Keysym::Right, "a");
    t.app.reach();
    let way: Vec<f32> = (0..60).map(|_| look(&mut t)).collect();
    assert!(
        way[0] < 420.0 && way[59] == 600.0 && way.windows(2).all(|w| w[1] - w[0] < 60.0 && w[0] - w[1] < 3.0),
        "{way:?}"
    );
    t.press(Keysym::Left, "a");
    for _ in 0..90 {
        look(&mut t);
    }
    assert_eq!(t.app.low(), 300.0);
    // Enter, held down: a new line in every second frame.
    for _ in 0..12 {
        t.press(Keysym::Return, "");
        for _ in 0..2 {
            let low = look(&mut t);
            let c = t.app.caret_place();
            assert!(c.y + c.h <= low - 38.0, "{c:?} in {low}");
        }
    }
    t.rest();
    // With less motion it is there at once.
    t.app.taste.still = true;
    t.press(Keysym::o, "c");
    t.app.reach();
    assert_eq!(look(&mut t), 600.0);
}

#[test]
fn a_sheet_comes_out_of_what_was_pressed_and_goes_on_to_the_next() {
    let mut t = with_settings(&["one two"]);
    t.app.scene();
    let (x, y) = spot(&mut t, 5);
    t.app.menu_at(x, y);
    t.app.scene();
    let at = t.app.menu.as_ref().unwrap().open.now;
    assert!(at.w < 20.0 && (at.x - x).abs() < 20.0 && (at.y - y).abs() < 20.0, "{at:?}");
    t.rest();
    t.app.scene();
    let menu = t.app.menu.as_ref().unwrap().open.now;
    // Its last line opens the palette, which takes over this very sheet.
    t.press(Keysym::Up, "").press(Keysym::Return, "");
    t.app.scene();
    assert_eq!(t.app.palette.as_ref().unwrap().open.now, menu);
    // It takes typing before it has arrived.
    t.write("what can be");
    t.rest();
    t.app.scene();
    let palette = t.app.palette.as_ref().unwrap().open.now;
    assert!(palette != menu && t.app.menu.is_none());
    t.press(Keysym::comma, "c");
    t.app.scene();
    t.rest();
    t.press(Keysym::Escape, "").rest();
    assert!(t.app.palette.is_none() && t.app.choose.is_none());
    // A closing one keeps its layout, although the window gets lower.
    t.app.room = Some(560.0);
    t.press(Keysym::comma, "c");
    t.app.reach();
    t.rest();
    t.app.scene();
    let was = t.app.choose.as_ref().unwrap().open.now;
    t.press(Keysym::Escape, "");
    t.app.reach();
    t.app.scene();
    assert!(was.h > 400.0 && t.app.h < 400.0 && t.app.choose.as_mut().unwrap().open.to(Rect::default(), false) == was);
    t.app.room = None;
    t.rest();
    // With less motion it is there at once.
    t.app.taste.still = true;
    t.press(Keysym::slash, "c");
    t.app.scene();
    t.app.tick(1.0 / 60.0);
    t.app.scene();
    assert!(!t.app.moving());
}
