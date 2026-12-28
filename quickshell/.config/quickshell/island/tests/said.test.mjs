import { test } from "node:test";
import assert from "node:assert/strict";
import { atMorning, headline, morning, plain, short, signs, term, today } from "../notices/said.mjs";

test("a notification without its marks reads as it was meant", () => {
	assert.equal(plain("It&#39;s <b>here</b> &amp; it&#8217;s yours &#x1F426;"), "It's here & it\u2019s yours \u{1F426}");
	assert.equal(plain("5 < 6 and 7 > 3"), "5 < 6 and 7 > 3");
	assert.equal(plain("one<br>two&#0;&#9999999999;"), "one two");
	assert.equal(plain("&amp;#39; stays as it was written"), "&#39; stays as it was written");
	assert.equal(plain(undefined), "");
});

test("only what came today may be told by the time alone", () => {
	const now = new Date(2026, 11, 25, 9, 0).getTime();
	assert.ok(today(new Date(2026, 11, 25, 0, 1).getTime(), now));
	assert.ok(!today(new Date(2026, 11, 24, 23, 59).getTime(), now));
});

test("do not disturb ends in the morning that is meant, and says when", () => {
	const at = (d, h, m = 0) => new Date(2026, 2, d, h, m).getTime();
	assert.equal(morning(at(10, 23, 30)), at(11, 7));
	assert.equal(morning(at(10, 9)), at(11, 7));
	// After midnight it is the one about to begin.
	assert.equal(morning(at(11, 2)), at(11, 7));
	assert.equal(morning(at(11, 5)), at(12, 7));
	// Over the night the clocks change.
	assert.equal(morning(at(28, 22)), at(29, 7));
	assert.ok(atMorning(morning(at(10, 9))) && !atMorning(at(10, 9) + 3600000));
	assert.equal(term(at(10, 15, 5), at(10, 14, 5)), "until 15:05");
	assert.equal(term(at(11, 7), at(10, 23)), "until tomorrow, 07:00");
	assert.equal(term(at(11, 7), at(11, 1)), "until 07:00");
});

test("nothing is cut in the middle of a letter", () => {
	for (const one of ["e\u0301", "👍🏽", "🇯🇵", "👩‍👩‍👧", "नि", "ที่", "が", "ى\u0670", "❤️"])
		assert.deepEqual(signs("a" + one + "b"), ["a", one, "b"], one);
	assert.deepEqual(signs("🇯🇵🇫🇷"), ["🇯🇵", "🇫🇷"]);
	assert.deepEqual(signs(undefined), []);
	assert.equal(short("👍🏽".repeat(40)), "👍🏽".repeat(32) + "…");
});

test("a notice without a title goes by its text, or else by its program", () => {
	assert.equal(headline("Dinner", "at eight", "Calendar"), "Dinner");
	assert.equal(headline(" ", "<b>At</b> eight", "Calendar"), "At eight");
	assert.equal(headline("", undefined, "org.gnome.Calendar"), "Calendar");
});
