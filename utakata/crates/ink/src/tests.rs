//! What every key and every act does to a text and its carets.

use super::*;

/// A text with its carets drawn in: `|` is one, `[` … `|` a selection.
fn ink(drawn: &str) -> Ink {
    let (mut t, mut carets, mut from) = (String::new(), vec![], None);
    for c in drawn.chars() {
        match c {
            '⟦' => from = Some(t.len()),
            '|' => {
                carets.push(Caret { at: t.len(), from: from.take().unwrap_or(t.len()) });
            }
            c => t.push(c),
        }
    }
    let mut i = Ink::new(&t);
    i.choose(&carets);
    i
}
fn drawn(i: &Ink) -> String {
    let mut out = i.text().to_string();
    for c in i.carets().iter().rev() {
        out.insert(c.range().end, '|');
        if !c.is_empty() {
            out.insert(c.range().start, '⟦');
        }
    }
    out
}
fn act(i: &mut Ink, a: Act) {
    i.act(a, &|_, _| None);
}
#[track_caller]
fn does(before: &str, a: Act, after: &str) {
    let mut i = ink(before);
    let was = i.text().to_string();
    let edits = i.act(a.clone(), &|_, _| None);
    assert_eq!(drawn(&i), after, "{a:?} on {before:?}");
    let mut same = was.clone();
    for e in &edits {
        same.replace_range(e.at.clone(), &e.with);
    }
    assert_eq!(same, i.text(), "what it says it did");
    if !edits.is_empty() {
        let now = i.text().to_string();
        act(&mut i, Act::Back);
        assert_eq!(i.text(), was);
        act(&mut i, Act::Again);
        assert_eq!(i.text(), now);
    }
}
fn w(s: &str) -> Act {
    Act::Write(s.into())
}
fn p(s: &str) -> Act {
    Act::Paste(s.into())
}

#[test]
fn moving_selecting_erasing() {
    does("ab|c", w("x"), "abx|c");
    does("a⟦b|c|", w("x"), "ax|cx|");
    does("e\u{301}👩‍👧|", Act::Erase(To::Left), "e\u{301}|");
    does("e\u{301}|", Act::Erase(To::Left), "|");
    does("one two|", Act::Erase(To::WordLeft), "one |");
    does("one two|", Act::Erase(To::LineStart), "|");
    does("a\n|b", Act::Erase(To::LineStart), "a|b");
    does("one| two|", Act::Erase(To::Start), "|");
    does("a⟦bc|d", Act::Go { to: To::Left, select: false }, "a|bcd");
    does("a⟦bc|d", Act::Go { to: To::Right, select: true }, "a⟦bcd|");
    does("ab|", Act::All, "⟦ab|");
    does("one two| three", Act::Word(5), "one ⟦two| three");
    does("x| x x", Act::NextSame, "⟦x| x x");
    does("⟦x| x x", Act::NextSame, "⟦x| ⟦x| x");
    does("x x| x", Act::AllSame, "⟦x| ⟦x| ⟦x|");
    does("a|b|", Act::OneCaret, "ab|");
}

#[test]
fn a_closing_bracket_stands_under_its_line() {
    let code = |before: &str, s: &str| {
        let mut i = ink(before);
        i.ways.points = false;
        act(&mut i, w(s));
        drawn(&i)
    };
    assert_eq!(code("fn a() {\n    b();\n    |", "}"), "fn a() {\n    b();\n}|");
    assert_eq!(code("  x(\n      1,\n\n      |", ")"), "  x(\n      1,\n\n  )|");
    // Not when nothing was opened, in the middle of a line, or outside of code.
    assert_eq!(code("a\n    |", "}"), "a\n    }|");
    assert_eq!(code("a {\n    b|", "}"), "a {\n    b}|");
    does("a {\n    |", w("}"), "a {\n    }|");
}

#[test]
fn enter_in_lists() {
    does("- a|", Act::Enter, "- a\n- |");
    does("- a\n- |", Act::Enter, "- a\n|");
    does("- a\n  - |\n- b", Act::Enter, "- a\n- |\n- b");
    does("1. a|\n2. b\n3. c", Act::Enter, "1. a\n2. |\n3. b\n4. c");
    does("1. a|b\n2. c", Act::Enter, "1. a\n2. |b\n3. c");
    does("9. a|\n10. b", Act::Enter, "9. a\n10. |\n11. b");
    does("1. a|\n1. b\n1. c", Act::Enter, "1. a\n1. |\n1. b\n1. c");
    does("1. a|\n2. b\n1. c", Act::Enter, "1. a\n2. |\n3. b\n1. c");
    does("- [x] a|", Act::Enter, "- [x] a\n- [ ] |");
    does("- a|\n  - b", Act::Enter, "- a\n  - |\n  - b");
    does("1. a\n   - |", Act::Enter, "1. a\n2. |");
    does("|- a", Act::Enter, "\n|- a");
    does("  word|", Act::Enter, "  word\n  |");
    does("2) a|", Act::Enter, "2) a\n3) |");
}

#[test]
fn backspace_and_loss_in_lists() {
    does("- |a", Act::Erase(To::Left), "|a");
    does("- a\n  - |b", Act::Erase(To::Left), "- a\n- |b");
    does("1. a\n   1. |b\n   2. c\n2. d", Act::Erase(To::Left), "1. a\n2. |b\n   1. c\n3. d");
    does("1. a\n⟦2. b\n|3. c\n4. d", Act::Erase(To::Left), "1. a\n|2. c\n3. d");
    does("⟦1. a\n|2. b\n3. c", Act::Erase(To::Left), "|1. b\n2. c");
    does("1. a⟦\n2. b|\n3. c", Act::Erase(To::Left), "1. a|\n2. c");
    does("⟦x\n|2026. was", Act::Erase(To::Left), "|2026. was");
}

#[test]
fn setting_in_and_out() {
    does("- a\n- b|\n  - c\n- d", Act::In, "- a\n  - b|\n    - c\n- d");
    does("- a\n  - b|\n    - c\n- d", Act::Out, "- a\n- b|\n  - c\n- d");
    does("1. a\n2. b|\n3. c", Act::In, "1. a\n   1. b|\n2. c");
    does("1. a\n   1. b|\n2. c", Act::Out, "1. a\n2. b|\n3. c");
    does("1. a\n   1. x\n   2. y|\n   3. z\n2. b", Act::Out, "1. a\n   1. x\n2. y|\n   1. z\n3. b");
    does("- a\n⟦- b\n- c|", Act::In, "- a\n⟦  - b\n  - c|");
    does("- a\n\t- x\n- b|", Act::In, "- a\n\t- x\n\t- b|");
    does("a|b", Act::In, "a |b");
    does("⟦a\nb|", Act::In, "⟦  a\n  b|");
    does("  a|", Act::Out, "a|");
    does("a|", Act::Out, "a|");
}

#[test]
fn moving_lines() {
    does("a\nb|\nc", Act::LinesUp, "b|\na\nc");
    does("a\nb|", Act::LinesUp, "b|\na");
    does("a|\nb", Act::LinesDown, "b\na|");
    does("a|\n", Act::LinesDown, "a|\n");
    does("- a\n  - x\n- b|\n  - y\n", Act::LinesUp, "- b|\n  - y\n- a\n  - x\n");
    does("- a|\n  - x\n- b\n  - y\nz", Act::LinesDown, "- b\n  - y\n- a|\n  - x\nz");
    does("1. a\n2. b|\n3. c", Act::LinesUp, "1. b|\n2. a\n3. c");
    does("1. a|\n2. b\n3. c", Act::LinesDown, "1. b\n2. a|\n3. c");
    does("a\n⟦b\nc|\nd", Act::LinesUp, "⟦b\nc|\na\nd");
    does("a\n⟦b\nc|\nd", Act::LinesDown, "a\nd\n⟦b\nc|");
    does("a|\nb\nc|\nd", Act::LinesDown, "b\na|\nd\nc|");
    does("a|\nb\nc|\nd", Act::LinesUp, "a|\nc|\nb\nd");
    does("a|\nb", Act::Double, "a\na|\nb");
    does("1. a|\n2. b", Act::Double, "1. a\n2. a|\n3. b");
    does("x⟦ab|y", Act::Double, "xab⟦ab|y");
}

#[test]
fn ticking() {
    does("- [ ] a|", Act::Tick, "- [x] a|");
    does("- [x] a|", Act::Tick, "- [ ] a|");
    does("- a|", Act::Tick, "- [ ] a|");
    does("milk|", Act::Tick, "- [ ] milk|");
    does("⟦- [ ] a\n- [x] b|", Act::Tick, "⟦- [x] a\n- [x] b|");
    let mut i = ink("milk|");
    i.ways.list = true;
    act(&mut i, Act::Tick);
    assert_eq!(drawn(&i), "- [x] milk|");
    let mut i = ink("- [ ] a|\n  - b\n- [ ] c\n- [x] d\nend");
    i.ways.ticked_last = true;
    act(&mut i, Act::Tick);
    assert_eq!(drawn(&i), "- [ ] c\n- [x] d\n- [x] a|\n  - b\nend");
    act(&mut i, Act::Tick);
    assert_eq!(drawn(&i), "- [ ] c\n- [ ] a|\n  - b\n- [x] d\nend");
    let mut i = ink("⟦1. [ ] a\n2. [ ] b|\n3. [ ] c");
    i.ways.ticked_last = true;
    act(&mut i, Act::Tick);
    assert_eq!(i.text(), "1. [ ] c\n2. [x] a\n3. [x] b");
}

#[test]
fn marks_round_it() {
    does("a ⟦word| b", Act::Around("**"), "a **⟦word|** b");
    does("a **⟦word|** b", Act::Around("**"), "a ⟦word| b");
    does("a ⟦**word**| b", Act::Around("**"), "a ⟦word| b");
    does("a **⟦word|** b", Act::Around("*"), "a ***⟦word|*** b");
    does("a ***⟦word|*** b", Act::Around("*"), "a **⟦word|** b");
    does("wo|rd", Act::Around("*"), "*wo|rd*");
    does("word|", Act::Around("*"), "*word|*");
    does("|word", Act::Around("*"), "*|word*");
    does("a | b", Act::Around("**"), "a **|** b");
    does("⟦- a\n- b |", Act::Around("**"), "⟦- **a**\n- **b** |");
    does("a⟦b|c", w("("), "a(⟦b|)c");
    does("a⟦b|c⟦d|", w("\""), "a\"⟦b|\"c\"⟦d|\"");
}

#[test]
fn pasting() {
    does("a|", p("x\u{a0}y\r\nz"), "ax y\nz|");
    does("see ⟦this| now", p("https://a.b/c"), "see [this](https://a.b/c)| now");
    does("⟦https://x.y|", p("https://a.b/c"), "https://a.b/c|");
    does("|", p("• a\n• b\n"), "- a\n- b|");
    does("- a|", p("* b\n* c"), "- a\n- b\n- c|");
    does("1. a\n2. |\n3. z", p("• b\n  ◦ sub\n• c"), "1. a\n2. b\n  - sub\n3. c|\n4. z");
    does("- [ ] |", p("- b\n- [x] c"), "- [ ] b\n- [x] c|");
    does("- a|b", p("- x"), "- ax|b");
    does("a|\nb|", p("1\n2"), "a1|\nb2|");
}

#[test]
fn taking_back() {
    let mut i = Ink::new("");
    for c in "one two".chars() {
        act(&mut i, w(&c.to_string()));
    }
    act(&mut i, Act::Back);
    assert_eq!(i.text(), "one ");
    act(&mut i, Act::Back);
    assert_eq!(i.text(), "");
    act(&mut i, w("other"));
    act(&mut i, Act::Again);
    assert_eq!(i.text(), "other");
    // What was gone back over is still there.
    act(&mut i, Act::Earlier);
    assert_eq!(i.text(), "one two");
    act(&mut i, Act::Later);
    assert_eq!(i.text(), "other");
    assert_eq!(i.steps().len(), 4);
    // A pause parts what is typed.
    i.clock(10_000);
    act(&mut i, w("s"));
    i.clock(10_100);
    act(&mut i, w("s"));
    i.clock(12_000);
    act(&mut i, w("s"));
    act(&mut i, Act::Back);
    assert_eq!(i.text(), "otherss");
    act(&mut i, Act::Back);
    assert_eq!(i.text(), "other");
    // Carets come back too, and many carets are one step.
    let mut i = ink("a|\nb|");
    act(&mut i, w("x"));
    act(&mut i, w("y"));
    act(&mut i, Act::Back);
    assert_eq!(drawn(&i), "a|\nb|");
}

#[test]
fn others_change_it() {
    let mut i = ink("alpha\nbeta|\ngamma");
    act(&mut i, w(" mine"));
    i.renew("zero\nalpha\nbeta mine\ngamma theirs");
    assert_eq!(drawn(&i), "zero\nalpha\nbeta mine|\ngamma theirs");
    act(&mut i, Act::Back);
    assert_eq!(drawn(&i), "zero\nalpha\nbeta|\ngamma theirs");
    act(&mut i, Act::Again);
    assert_eq!(drawn(&i), "zero\nalpha\nbeta mine|\ngamma theirs");
    // What was taken back can still be done again on top of theirs.
    act(&mut i, Act::Back);
    i.renew("alpha\nbeta\ngamma theirs");
    act(&mut i, Act::Again);
    assert_eq!(i.text(), "alpha\nbeta mine\ngamma theirs");
    // In the same words theirs is a step of its own.
    i.renew("alpha\nbeta yours\ngamma theirs");
    act(&mut i, Act::Back);
    assert_eq!(i.text(), "alpha\nbeta mine\ngamma theirs");
}

#[test]
fn finding_and_replacing() {
    let mut i = ink("one two| one");
    assert_eq!(i.find("ONE", false), [0..3, 8..11]);
    assert!(i.find("ONE", true).is_empty());
    let f = Find::plain("one").ready().unwrap();
    assert_eq!((i.next(&f, false), i.next(&f, true)), (Some(8..11), Some(0..3)));
    let all = i.find("one", true);
    i.replace(&all, "three");
    assert_eq!(drawn(&i), "three two| three");
    act(&mut i, Act::Back);
    assert_eq!(drawn(&i), "one two| one");
}

#[test]
fn input_methods() {
    let mut i = ink("ab|c");
    let e = i.compose(Composed { preedit: Preedit { text: "ni".into(), caret: Some(2..2) }, ..Composed::default() });
    assert!(e.is_empty() && i.preedit().text == "ni" && i.text() == "abc");
    i.compose(Composed { before: 1, commit: Some("你".into()), ..Composed::default() });
    assert_eq!((drawn(&i), i.preedit().text.as_str()), ("a你|c".into(), ""));
    assert_eq!(i.surrounding(), ("a你c", 4, 4));
}

#[test]
fn where_it_changed() {
    let e = |a, b, w: &str| Edit { at: a..b, with: w.into() };
    assert_eq!(changed(&[]), None);
    assert_eq!(changed(&[e(10, 12, "abc"), e(2, 2, "xy")]), Some(2..15));
    assert_eq!(changed(&[e(2, 2, "xy"), e(12, 14, "")]), Some(2..12));
}

#[test]
fn a_key_moves_as_far_as_one_sees() {
    let go = |to| Act::Go { to, select: false };
    does("x\n- [ ] |milk", go(To::Left), "x|\n- [ ] milk");
    does("x|\n- [ ] milk", go(To::Right), "x\n- [ ] |milk");
    does("x\n- [x] |milk", go(To::WordLeft), "x|\n- [x] milk");
    does("x|\n- [x] milk", go(To::WordRight), "x\n- [x] |milk");
    does("x\n- (|milk", go(To::Left), "x\n- |(milk");
    does("- |milk", go(To::Left), "- |milk");
    // A number is seen, so one can go into it.
    does("x\n1. |milk", go(To::Left), "x\n1.| milk");
    // The indent before it is not.
    does("1. x\n   |1. milk", go(To::Left), "1. x|\n   1. milk");
    does("1. x|\n   1. milk", go(To::Right), "1. x\n   |1. milk");
    does("1. x\n   |1. milk", Act::Erase(To::Left), "1. x\n|2. milk");
}

#[test]
fn the_next_item_comes_up_without_its_bullet() {
    does("- milk|\n- [ ] bread", Act::Erase(To::Right), "- milk|bread");
    does("1. a|\n2. b\n3. c", Act::Erase(To::Right), "1. a|b\n2. c");
    does("|\n- b", Act::Erase(To::Right), "|- b");
}

#[test]
fn boxes_as_people_type_them() {
    does("x\n[]|", w(" "), "x\n- [ ] |");
    does("x\n  - []|", w(" "), "x\n  - [ ] |");
    does("a[]|", w(" "), "a[] |");
    // Room above a ticked line does not untick it.
    does("- [x] |milk", Act::Enter, "- [ ] \n- [x] |milk");
    does("1. [x] |milk\n2. [ ] b", Act::Enter, "1. [ ] \n2. [x] |milk\n3. [ ] b");
}

#[test]
fn lines_of_a_list_note_are_items() {
    let list = |before: &str, a: Act| {
        let mut i = ink(before);
        i.ways.list = true;
        act(&mut i, a);
        drawn(&i)
    };
    assert_eq!(list("list\nmilk\noat|", Act::In), "list\nmilk\n  oat|");
    assert_eq!(list("list\nmilk|\n  oat\nrye", Act::In), "list\n  milk|\n    oat\nrye");
    assert_eq!(list("list\nmilk\n  oat|", Act::Out), "list\nmilk\noat|");
    assert_eq!(list("list\nmilk\n  |oat", Act::Erase(To::Left)), "list\nmilk\n|oat");
    assert_eq!(list("list\nmilk\n  |", Act::Enter), "list\nmilk\n|");
    assert_eq!(list("list\nmilk\n  |oat", Act::Go { to: To::Left, select: false }), "list\nmilk|\n  oat");
    assert_eq!(list("list\nmilk|\n  oat\nrye", Act::LinesDown), "list\nrye\nmilk|\n  oat");
}

#[test]
fn carried_to_another_place() {
    let to = |line, to, wide| Act::Carry { line, to, wide };
    does("- a|\n- b\n- c", to(0, 8, 0), "- b\n- a|\n- c");
    does("- a|\n- b\n- c", to(0, 11, 0), "- b\n- c\n- a|");
    does("- a\n  - x\n- b|\n- c", to(10, 0, 0), "- b|\n- a\n  - x\n- c");
    does("1. a|\n2. b\n3. c", to(0, 10, 3), "1. b\n   1. a|\n2. c");
    does("- a\n- b|", to(4, 4, 2), "- a\n  - b|");
    let i = ink("- a\n  - x\n- b|");
    assert_eq!(
        (i.rungs(10, 4), i.rungs(10, 10), i.rungs(10, 0)),
        (vec![(1, 2)], vec![(0, 0), (1, 2), (2, 4)], vec![(0, 0)])
    );
}
