//! Notes come, go and come back, lie beside each other and on the table, and change elsewhere.
use super::*;

#[test]
fn writing_is_kept_and_an_empty_note_goes() {
    let mut t = tried(&["first", "second", "third"]);
    t.write(" and more").rest();
    assert_eq!(t.here(), "first and more");
    // Past the newest there is a new note. Left empty, it is gone.
    t.press(Keysym::Left, "a").rest();
    assert_eq!((t.here(), t.texts().len()), ("", 4));
    // An empty note does not give another new one.
    t.press(Keysym::Left, "a").rest();
    assert_eq!(t.texts().len(), 4);
    t.press(Keysym::Right, "a").rest();
    assert_eq!((t.here(), t.texts().len()), ("first and more", 3));
    t.press(Keysym::Right, "a").press(Keysym::Right, "a").press(Keysym::Right, "a").rest();
    assert_eq!(t.here(), "third");
    t.press(Keysym::n, "c").write("new\none").rest();
    assert_eq!(t.texts(), ["new\none", "first and more", "second", "third"]);
    t.app.settle_now();
    let all =
        fs::read_dir(&t.folder).unwrap().flatten().filter(|f| f.path().extension().is_some_and(|e| e == "md")).count();
    assert_eq!(all, 4);
}

#[test]
fn thrown_away_and_brought_back() {
    let mut t = tried(&["a", "b"]);
    t.app.act_on(Do::PutSlot(3));
    t.press(Keysym::w, "c").rest();
    assert_eq!((t.here(), t.texts().len()), ("b", 1));
    assert!(t.app.keep.in_slot(3).is_none());
    t.press(Keysym::T, "cs").rest();
    assert_eq!((t.here(), t.texts().len()), ("a", 2));
    assert_eq!(t.app.keep.in_slot(3).map(|n| n.text.as_str()), Some("a"));
    // With the last one gone there is still something to write in.
    t.press(Keysym::w, "c").press(Keysym::w, "c").rest();
    assert_eq!(t.texts(), [""]);
}

#[test]
fn what_is_thrown_away_runs_into_the_message_and_comes_back_out_of_it() {
    let mut t = tried(&["one\n- [ ] milk", "two"]);
    t.press(Keysym::w, "c");
    t.app.scene();
    assert!(t.app.fall.is_some() && t.app.flow.still());
    // The next note takes letters while the other still falls.
    t.write("!");
    assert_eq!(t.here(), "two!");
    t.rest();
    assert!(t.app.fall.is_none());
    t.press(Keysym::T, "cs");
    t.app.scene();
    assert!(t.app.fall.as_ref().is_some_and(|f| f.back));
    assert!(t.here().starts_with("one"));
    // Whoever writes in it sees all of it at once.
    t.write("?");
    assert!(t.app.fall.is_none());
    t.rest();
    // The message has gone: it comes from its side, as any other does.
    t.press(Keysym::w, "c").rest().wait(9.0).rest().press(Keysym::T, "cs");
    assert!(t.app.fall.is_none());
    t.rest();
    assert_eq!(t.texts().len(), 2);
}

#[test]
fn locked_is_locked() {
    let mut t = tried(&["stay"]);
    t.press(Keysym::l, "c").write("x").press(Keysym::BackSpace, "").press(Keysym::w, "c");
    t.app.paste("y");
    assert_eq!(t.texts(), ["stay"]);
    assert!(t.said().starts_with("This note is locked"));
    t.press(Keysym::l, "c").write("s").rest();
    assert_eq!(t.here(), "stays");
}

#[test]
fn two_beside_each_other() {
    let mut t = tried(&["one", "two", "three"]);
    t.press(Keysym::backslash, "c").rest().write("!").rest();
    assert_eq!(t.texts(), ["one", "two!", "three"]);
    // The other half, and from there to the note after the one shown already.
    t.press(Keysym::F6, "").write("?").press(Keysym::Right, "a").rest();
    let b = t.app.beside.as_ref().unwrap().id.clone();
    assert_ne!(t.app.current, b);
    assert_eq!((t.texts()[0], t.here()), ("one?", "three"));
    // The note with the keys stays.
    t.press(Keysym::F6, "").press(Keysym::backslash, "c").rest();
    assert_eq!((t.here(), t.app.beside.is_none()), ("two!", true));
}

#[test]
fn all_at_once_and_into_one() {
    let mut t = tried(&["apple", "pear\nin the garden", "plum", "fig"]);
    t.press(Keysym::o, "c").rest();
    assert_eq!(t.app.grid.as_ref().unwrap().order.len(), 4);
    t.write("garden").rest();
    assert_eq!(t.app.grid.as_ref().unwrap().order.len(), 1);
    t.press(Keysym::Return, "").rest();
    assert_eq!((t.here(), t.app.grid.is_none()), ("pear\nin the garden", true));
    // Two chosen, both thrown away.
    t.press(Keysym::o, "c").rest().press(Keysym::Right, "s").press(Keysym::Delete, "").rest();
    assert_eq!(t.texts(), ["apple", "fig"]);
    t.press(Keysym::Escape, "").rest();
    assert!(t.app.grid.is_none());
}

#[test]
fn dragging_a_card_puts_it_there() {
    let mut t = tried(&["a", "b", "c", "d"]);
    t.press(Keysym::o, "c").rest();
    t.app.scene();
    let card = |t: &Try, n: usize| t.app.hots.iter().find(|h| h.1 == crate::app::Hot::Card(n)).unwrap().0;
    let (from, to) = (card(&t, 0), card(&t, 2));
    t.app.point(from.x + 20.0, from.y + 20.0);
    t.app.press(from.x + 20.0, from.y + 20.0, false, false, false);
    for i in 1..=10 {
        let p = i as f32 / 10.0;
        t.app.point(from.x + 20.0 + (to.x - from.x) * p, from.y + 20.0 + (to.y - from.y) * p);
        t.app.scene();
        t.app.tick(1.0 / 60.0);
    }
    t.app.release();
    t.rest();
    assert_eq!(t.texts(), ["b", "c", "a", "d"]);
}

#[test]
fn back_in_time_and_forth() {
    let mut t = tried(&["one\ntwo"]);
    t.app.settle_now();
    t.wait(120.0).write("\nthree").rest();
    t.app.settle_now();
    t.press(Keysym::t, "c").rest();
    if t.app.slide.is_none() {
        panic!("{}", t.said());
    }
    t.press(Keysym::Home, "").rest().press(Keysym::Return, "").rest();
    assert_eq!((t.here(), t.app.slide.is_none()), ("one\ntwo", true));
}

#[test]
fn another_program_writes_in_it() {
    let mut t = tried(&["mine"]);
    t.app.settle_now();
    let file = fs::read_dir(&t.folder)
        .unwrap()
        .flatten()
        .map(|f| f.path())
        .find(|p| p.extension().is_some_and(|e| e == "md"))
        .unwrap();
    fs::write(&file, "mine\nand theirs").unwrap();
    for _ in 0..100 {
        t.app.look_round();
        if t.here() != "mine" {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(t.here(), "mine\nand theirs");
    t.press(Keysym::End, "c").write("!");
    assert_eq!(t.here(), "mine\nand theirs!");
    t.app.settle_now();
    t.press(Keysym::z, "c");
    t.app.settle_now();
    assert_eq!(t.here(), "mine\nand theirs");
    assert_eq!(fs::read_to_string(&file).unwrap(), t.here());
    t.press(Keysym::y, "c");
    t.app.settle_now();
    assert_eq!(fs::read_to_string(&file).unwrap(), "mine\nand theirs!");
}

/// The rates are asked for where there is money, however old those are that are here, and not with every key.
#[test]
fn money_asks_for_the_rates() {
    let asked = |t: &Try| t.wishes.try_iter().filter(|w| *w == Wish::Rates).count();
    let mut t = tried(&["words", "100 USD in EUR ="]);
    t.app.shown();
    assert_eq!(asked(&t), 0);
    t.press(Keysym::Right, "a").rest();
    assert_eq!((t.here(), asked(&t)), ("100 USD in EUR =", 1));
    // Without a network it stays at that for a while.
    t.write("\n20 EUR");
    t.app.hidden();
    t.app.shown();
    assert_eq!(asked(&t), 0);
    // The next day the note is still open, and the rates here are those of yesterday.
    t.app.taste.rates = [("USD".to_string(), 1.25)].into();
    t.wait(86_400.0).app.hidden();
    t.app.shown();
    assert_eq!(asked(&t), 1);

    let mut t = tried(&["words"]);
    t.write("\nlunch in France 12");
    assert_eq!(asked(&t), 0);
    t.write(" EUR and more EUR");
    assert_eq!(asked(&t), 1);

    // The first time, the guide is there with a sum of ours about money. A new desktop asks the network for nothing.
    let mut t = tried(&[]);
    t.app.shown();
    t.press(Keysym::Right, "a").rest();
    assert!(t.app.page().text().contains("3 nights at 95 EUR ="));
    t.app.hidden();
    t.wait(86_400.0).app.shown();
    assert_eq!(asked(&t), 0);
    t.write("\n20 EUR ");
    assert_eq!(asked(&t), 1);
}
