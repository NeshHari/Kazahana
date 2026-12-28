// The launcher before anything is typed: the chosen row stays chosen while the others change.
import test from "node:test";
import assert from "node:assert/strict";
import { kept, same, pieces, tally, measure } from "../picker/kinds.mjs";

const spots = (...rows) => rows.map(row => ({ row })), app = id => ({ id, name: id }),
	win = (n, name = "w") => ({ id: "", win: n, name, about: "window on 1" }), copy = n => ({ copy: n, name: "same words" });
const full = spots(app("a"), app("b"), win(1), win(2), win(3), copy(7), copy(8), app("p-day"));

test("the chosen row stays chosen when copies arrive or a window above it closes", () => {
	const at = full.length - 1, held = same(full[at].row);
	assert.equal(kept(spots(app("a"), app("b"), win(1), win(2), app("p-day")), at, held), 4);
	assert.equal(kept(spots(app("a"), app("b"), win(2), win(3), copy(7), app("p-day")), 3, "window 2"), 2);
	assert.equal(kept(spots(app("a"), app("b"), win(1), win(2, "another title")), 3, "window 2"), 3);
});
test("when the chosen window closes, the next window is chosen, not a copied text", () => {
	assert.equal(kept(spots(app("a"), win(1), win(3), copy(7)), 2, "window 2"), 2);
	assert.equal(kept(spots(app("a"), win(1), win(2), copy(7)), 3, "window 3"), 2);
	assert.equal(kept(spots(app("a"), copy(7)), 1, "window 3"), 1);
});
test("the first row stays chosen while it is the first, and an empty list is fine", () => {
	assert.equal(kept(spots(app("b"), app("a")), 0, ""), 0);
	assert.equal(kept([], 4, "window 3"), 0);
	assert.equal(kept(spots(app("a")), 4, "x"), 0);
});

test("a long copy is laid out and counted a piece at a time, and nothing is lost", () => {
	const text = "one two three\nfour 😀 five\n" + "x".repeat(30) + "\n", all = pieces(text, 12);
	assert.deepEqual(all.slice(0, 3), ["one two", "three", "four 😀 five"]);
	assert.ok(all.every(p => p.length <= 13));
	assert.equal(all.join("").replace(/\s/g, ""), text.replace(/\s/g, ""));
	let so = tally(text, undefined, 5);
	while (so.at < text.length) so = tally(text, so, 5);
	assert.deepEqual(measure(so), ["57 letters", "7 words", "3 lines"]);
	assert.deepEqual(measure(so), measure(tally(text)));
});
