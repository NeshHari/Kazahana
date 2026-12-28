//! Writing in one note, by the usual keys and in the manner of Vim, and what becomes of it.
use super::*;

#[test]
fn the_words_are_counted_while_one_writes() {
    let mut t = tried(&["one"]);
    t.wait(0.5);
    assert_eq!(t.app.counted.as_ref().unwrap().1, 1);
    // Never a pause, and yet the foot is never behind what is written.
    for n in 2..26 {
        t.write(" more").wait(0.01).app.scene();
        let said = &t.app.feet[&format!("{} words", t.app.current)].new;
        assert_eq!((t.app.counted.as_ref().unwrap().1, said.as_str()), (n, format!("{n} words").as_str()));
    }
    // Also when all of it is written anew.
    t.press(Keysym::a, "c").write("new").app.scene();
    assert_eq!(t.app.feet[&format!("{} words", t.app.current)].new, "1 word");
}

#[test]
fn what_could_be_written_waits_for_a_rest() {
    let mut t = tried(&["math"]);
    t.press(Keysym::End, "c").write("\nmonthly rent: 9\n");
    // Never in the middle of quick writing, and nothing is left to come when the word is finished.
    for c in "2 * mon".chars() {
        t.write(&c.to_string()).wait(0.06);
        assert!(t.app.offers.is_none(), "at {c}");
    }
    t.wait(0.2);
    assert!(t.app.offers.is_some());
    // Once there, they go along with each letter.
    t.write("t");
    assert!(t.app.offers.is_some());
    t.press(Keysym::Escape, "").wait(0.5);
    assert!(t.app.offers.is_none());
    // Whoever takes the first does not have to wait for it, and a step away forgets it.
    t.write("h").press(Keysym::Left, "").wait(0.5);
    assert!(t.app.offers.is_none());
    t.press(Keysym::End, "").write("\n3 * mon").press(Keysym::Tab, "");
    assert!(t.here().trim_end().ends_with("3 * monthly rent"), "{}", t.here());
}

#[test]
fn a_box_that_was_ticked_comes_to_rest() {
    let mut t = tried(&["one\n- [ ] milk **and** bread"]);
    t.press(Keysym::End, "c").press(Keysym::Return, "c");
    t.app.scene();
    assert!(t.app.moving());
    t.rest();
    assert!(t.here().contains("[x]"));
    t.press(Keysym::Return, "c").rest();
    assert_eq!(t.here(), "one\n- [ ] milk **and** bread");
}

/// Whether the note's caret is in the picture, when nothing moves any more.
fn drawn(t: &mut Try) -> bool {
    t.rest();
    let with = t.app.scene();
    t.app.active = false;
    let without = t.app.scene();
    t.app.active = true;
    !with.changed(&without).is_empty()
}

#[test]
fn no_caret_stands_in_what_was_just_ticked() {
    let mut t = try_with(&["one\n- [ ] milk\n- [ ] bread"], Taste { sink: false, ..Taste::default() });
    t.press(Keysym::End, "c").press(Keysym::Left, "");
    assert!(drawn(&mut t));
    let at = t.app.caret_seen();
    t.press(Keysym::Return, "c");
    assert!(t.here().ends_with("- [x] bread") && !drawn(&mut t));
    // Its place is kept, also for an input method, which may speak up without a word.
    assert_eq!(t.app.caret_seen(), at);
    t.app.compose(utakata_ink::Composed::default());
    assert!(!drawn(&mut t));
    // Any key that moves or writes brings it back, even one that has nowhere to go.
    t.press(Keysym::End, "c");
    assert!(drawn(&mut t));
    t.press(Keysym::Return, "c").press(Keysym::Return, "c");
    assert!(t.here().ends_with("- [x] bread") && !drawn(&mut t));
    t.press(Keysym::End, "c");
    assert!(drawn(&mut t));
    // Taking the tick away shows it, and so does undoing it.
    t.press(Keysym::Return, "c");
    assert!(t.here().ends_with("- [ ] bread") && drawn(&mut t));
    t.press(Keysym::Return, "c");
    assert!(!drawn(&mut t));
    t.press(Keysym::z, "c");
    assert!(t.here().ends_with("- [ ] bread") && drawn(&mut t));
    t.press(Keysym::Return, "c").write("s");
    assert!(t.here().ends_with("- [x] breads") && drawn(&mut t));
    // A line that only becomes an item is still to be written.
    t.press(Keysym::Home, "c").press(Keysym::Return, "c");
    assert!(t.here().starts_with("- [ ] one") && drawn(&mut t));
}

#[test]
fn a_click_on_a_box_takes_the_caret_away_too() {
    let mut t = try_with(&["one\n- [ ] milk\n- [ ] bread"], Taste { sink: false, ..Taste::default() });
    t.press(Keysym::End, "c").rest();
    come(&mut t);
    let at = t.app.caret_seen();
    tap(&mut t, Hot::Box(1));
    assert!(t.here().contains("- [x] milk") && !drawn(&mut t));
    assert_eq!(t.app.caret_seen(), at);
    // A click into the text, even to where it was.
    let end = t.here().len();
    let (x, y) = spot(&mut t, end);
    click(&mut t, x, y);
    assert!(drawn(&mut t));
    t.wait(1.0);
    tap(&mut t, Hot::Box(2));
    assert!(t.here().ends_with("- [x] bread") && !drawn(&mut t));
    tap(&mut t, Hot::Box(2));
    assert!(t.here().ends_with("- [ ] bread") && drawn(&mut t));
}

#[test]
fn vim_keys_bring_the_caret_back_too() {
    let mut t = try_with(&["one\n- [ ] milk"], Taste { keys: "vim".into(), ..Taste::default() });
    t.write("G").press(Keysym::Return, "c");
    assert!(t.here().ends_with("- [x] milk") && !drawn(&mut t));
    t.write("l");
    assert!(drawn(&mut t));
}

#[test]
fn results_come_and_change_and_go_along() {
    let mut t = tried(&["4 * 4 ="]);
    t.app.scene();
    let turn = |t: &Try, l: usize| {
        t.app.pages[&t.app.current].said.get(&l).map(|t| (t.old.clone(), t.new.clone(), t.part.value))
    };
    // An answer that was there already does not animate.
    assert_eq!(turn(&t, 0).map(|x| (x.1, x.2)), Some(("16".into(), 1.0)));
    t.press(Keysym::Home, "").write("1");
    t.app.scene();
    assert_eq!(turn(&t, 0), Some(("16".into(), "56".into(), 0.0)));
    assert!(t.app.moving());
    t.rest();
    // A line above it moves it down.
    t.press(Keysym::Home, "").press(Keysym::Return, "").rest();
    assert_eq!(turn(&t, 1).map(|x| (x.1, x.2)), Some(("56".into(), 1.0)));
}

#[test]
fn keys_in_the_manner_of_vim() {
    let long = "alpha beta ".repeat(20);
    let mut t = try_with(&["one two\nthree\nfour", "second", &long], Taste { keys: "vim".into(), ..Taste::default() });
    t.write("gg0dw").rest();
    assert_eq!(t.here(), "two\nthree\nfour");
    // Letters are commands, and an unfinished one is not in the way of Utakata's own keys.
    t.write("itext ").press(Keysym::Escape, "").write("jdd.").rest();
    assert_eq!(t.here(), "text two");
    t.write("u").rest();
    assert_eq!(t.here(), "text two\nfour");
    // Copy and paste go through the clipboard, also when it is empty.
    t.write("ggyy").rest();
    assert!(t.wishes.try_iter().any(|w| w == Wish::Copy("text two\n".into())));
    t.write("p");
    assert_eq!(std::mem::take(&mut t.app.asks), [crate::app::Ask::Paste]);
    t.app.paste("text two\n");
    assert_eq!(t.here(), "text two\ntext two\nfour");
    t.write("p").app.asks.clear();
    t.app.paste("");
    t.write("gg0x").rest();
    assert_eq!(t.here(), "ext two\ntext two\nfour");
    // Another note begins in normal mode.
    t.write("i").press(Keysym::Right, "a").write("x").rest();
    assert_eq!(t.here(), "secon");
    t.press(Keysym::l, "c").write("xiq").rest();
    assert_eq!(t.here(), "secon");
    assert!(t.said().contains("locked"));
    // By lines as shown: a wrapped line counts as several.
    t.press(Keysym::Right, "a").rest();
    t.write("0gj");
    let at = t.app.page().lead();
    assert!(at > 20 && at < 200, "{at}");
    t.write("gk");
    assert_eq!(t.app.page().lead(), 0);
    t.press(Keysym::Escape, "");
    assert_eq!(t.app.asks, [crate::app::Ask::Hide]);
}

#[test]
fn what_stands_for_marks() {
    use crate::page::Lead;
    let mut t = tried(&[
        "Things\n- a point\n• another\n  - [x] done\n3. third\n![](files/a.png)\n![the cat](files/b.png)\n**bold** word\n",
    ]);
    let p = t.app.page();
    let seen: Vec<_> = (1..8)
        .map(|i| {
            let s = p.shown(i, true);
            (s.text, s.lead, s.picture)
        })
        .collect();
    let is = |text: &str, lead, picture: Option<&str>| (text.to_string(), lead, picture.map(String::from));
    assert_eq!(
        seen,
        [
            is("a point", Lead::Dot, None),
            is("another", Lead::Dot, None),
            is("done", Lead::Tick(true), None),
            is("3. third", Lead::None, None),
            is("", Lead::None, Some("files/a.png")),
            is("the cat", Lead::None, Some("files/b.png")),
            is("bold word", Lead::None, None)
        ]
    );
}

#[test]
fn the_ground_of_code_has_room_at_its_edges() {
    let mut t = tried(&["Things\nrun `make sail`, then `x`\n"]);
    let p = t.app.page();
    let s = p.shown(1, true);
    assert_eq!(s.text, "run \u{a0}make sail\u{a0}, then \u{a0}x\u{a0}");
    assert_eq!(
        s.ground.iter().map(|r| &s.text[r.clone()]).collect::<Vec<_>>(),
        ["\u{a0}make sail\u{a0}", "\u{a0}x\u{a0}"]
    );
    // A place in the text is found again, though a mark is shown as something else.
    let raw = "run `make sail`, then `x`";
    for (at, _) in raw.match_indices(|c| c != '`') {
        assert_eq!(&s.text[s.seen(at)..][..1], &raw[at..at + 1]);
        assert!((0..=raw.len()).contains(&s.real(s.seen(at))));
    }
    // With the caret in it, it is as it was written.
    t.press(Keysym::Up, "");
    assert_eq!(t.app.page().shown(1, false).text, raw);
}

#[test]
fn a_long_first_line_is_a_title_only_in_its_note() {
    let mut t = tried(&[&"word ".repeat(12), &"word ".repeat(13)]);
    let sizes: Vec<_> = t
        .app
        .keep
        .notes()
        .iter()
        .map(|n| n.text.clone())
        .collect::<Vec<_>>()
        .iter()
        .map(|text| {
            let mut p = t.app.fresh("", text);
            let note = p.shown(0, true).size;
            p.card = true;
            (note, p.shown(0, true).size)
        })
        .collect();
    assert_eq!(sizes[0].0, sizes[0].1);
    assert_eq!(sizes[1].0, sizes[0].0);
    assert!(sizes[1].1 < sizes[1].0);
    t.press(Keysym::o, "c").rest();
}

#[test]
fn a_web_page_keeps_its_links_and_code_takes_only_words() {
    // However long the lines are, the caret is in sight afterwards, whole.
    let mut t = tried(&[""]);
    t.app.paste_web(
        &format!(
            "{}| a |\n",
            "a line that goes on for much longer than the window is wide, and then some more of it\n".repeat(12)
        ),
        "",
    );
    t.rest();
    let foot = t.app.low();
    let p = t.app.page();
    let y = p.y_of(p.line_of(p.lead())) - p.top.value + (HEAD + 24.0) as f64;
    assert!(y < (foot - FOOT) as f64, "{y} of {foot}");
    let mut t = tried(&["a\n"]);
    t.press(Keysym::End, "c");
    t.app.paste_web("- [Ana](https://a.b)", "Ana");
    assert_eq!(t.here(), "a\n- [Ana](https://a.b)");
    let mut t = tried(&["code rust\n"]);
    t.press(Keysym::End, "c");
    t.app.paste_web("**let**", "let");
    assert_eq!(t.here(), "code rust\nlet");
}

/// Every row of an item begins under its first word, at every level, and the points of 9. and 10. are under each other.
#[test]
fn a_wrapped_item_hangs_under_its_text() {
    let long = "words that go on ".repeat(20);
    let mut t = tried(&[&format!(
        "List\n9. {long}\n10. {long}\n100. {long}\n    12. {long}\n- {long}\n- [ ] {long}\n1. \n1. עברית"
    )]);
    t.app.page();
    let id = t.app.front();
    let mut p = t.app.pages.remove(&id).unwrap();
    let mut heads = vec![];
    for i in 1..7 {
        let (s, l) = p.lay(&mut t.app.words, i, 400.0, true);
        let head = s.number.unwrap_or(0);
        let first = s.left() + l.x_of(0, head);
        assert!(l.rows.len() > 3);
        for (n, r) in l.rows.iter().enumerate().skip(1) {
            assert!((s.left() + r.letters[0].x - first).abs() < 0.6, "line {i}, row {n}");
        }
        assert!(l.rows.iter().all(|r| s.left() + r.letters.last().unwrap().x <= 400.0));
        heads.push((first * 10.0).round() / 10.0);
    }
    assert_eq!(heads, [27.0, 27.0, 27.0, 51.0, 27.0, 27.0]);
    // The caret of an empty item stands where its text will be.
    let (s, l) = p.lay(&mut t.app.words, 7, 400.0, true);
    assert!((s.left() + l.x_of(0, 3) - 27.0).abs() < 0.6);
    // In writing from the right the number stands at the right.
    assert!(p.lay(&mut t.app.words, 8, 400.0, true).1.x_of(0, 0) > 300.0);
}

#[test]
fn whole_rows_of_a_table_are_selected_and_cut() {
    let mut t = tried(&["Tea\n| what | price |\n| tea | 4 |\n| cake | 6 |\nend"]);
    t.press(Keysym::End, "c").press(Keysym::Home, "").rest();
    t.press(Keysym::Up, "s").press(Keysym::Up, "s").press(Keysym::x, "c");
    assert_eq!(t.here(), "Tea\n| what | price |\nend");
}
/// One key can change every number of a long list: the page and the file follow all of them.
#[test]
fn a_long_list_is_renumbered_on_the_page_and_in_the_file() {
    let list = |n: usize| (1..=n).map(|i| format!("{i}. x\n")).collect::<String>();
    let mut t = tried(&[&format!("List\n{}", list(120))]);
    t.press(Keysym::Home, "c").press(Keysym::Down, "").press(Keysym::End, "").write("\nx");
    let want = format!("List\n{}", list(121));
    assert_eq!(t.here(), want);
    let p = t.app.page();
    assert!((0..p.lines()).all(|i| p.at(i).start == 0 || want.as_bytes()[p.at(i).start - 1] == b'\n'));
}
