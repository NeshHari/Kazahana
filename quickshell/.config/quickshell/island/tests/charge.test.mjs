import test from "node:test";
import assert from "node:assert/strict";
import { read, words, warn, notice, STATE } from "../charge.mjs";

const on = (part, state = STATE.discharging) => read(true, part, state, true), off = (part, state) => read(true, part, state, false);

test("what it does is what it says", () => {
	assert.equal(words(on(0.63), 11400), "63%, 3 h 10 min left");
	assert.equal(words(on(0.63), 0), "63%");
	assert.equal(words(off(0.47, STATE.charging), 3600), "47%, 1 h to full");
	assert.equal(words(off(0.47, STATE.charging), 0), "47%, charging", "just plugged in, it is not full");
	assert.equal(words(off(1, STATE.full), 0), "100%, full");
	assert.equal(words(off(0.8, STATE.waits), 0), "80%, plugged in", "a charge limit");
	assert.equal(words(off(0.6, STATE.discharging), 7200), "60%, 2 h left", "a charger that is too weak");
});
test("one that is gone or talks nonsense is not there", () => {
	for (const b of [read(false, 0.5, 2, true), read(true, NaN, 2, true), read(true, undefined, undefined, true), read(true, 0, 0, true), read(true, -1, 2, true)])
		assert.deepEqual([b.there, b.low, b.part, warn(0, b).now], [false, false, 0, false]);
	assert.equal(read(true, 1.4, 2, true).part, 1);
});
test("low is only what falls", () => {
	assert.deepEqual([on(0.15).low, on(0.16).low, off(0.09, STATE.charging).low, off(0.09, STATE.discharging).low], [true, false, false, true]);
});
// A day: each look at it, and the steps at which it warned.
const day = looks => { let told = 0; const said = []; for (const b of looks) { const w = warn(told, b); told = w.told; if (w.now) said.push(told); } return said; };
test("each step warns once", () => {
	const down = Array.from({ length: 48 }, (_, i) => on((47 - i) / 100));
	assert.deepEqual(day(down), [10, 5, 3]);
	assert.deepEqual(day([on(0.12), on(0.04), on(0.04)]), [5], "asleep past the first");
	assert.deepEqual(day([on(0.02)]), [3], "found nearly empty");
});
test("a loose plug warns no second time, a charge does", () => {
	const loose = Array.from({ length: 20 }, (_, i) => i % 2 ? off(0.1, STATE.charging) : on(0.1));
	assert.deepEqual(day(loose), [10]);
	assert.deepEqual(day([on(0.05), off(0.05, 1), off(0.09, 1), on(0.09), on(0.05)]), [5]);
	assert.deepEqual(day([on(0.05), off(0.11, 1), on(0.1), on(0.05)]), [5, 5], "10 is still told, 5 is new");
	assert.deepEqual(day([on(0.03), off(0.6, 1), on(0.1), on(0.05), on(0.03)]), [3, 10, 5, 3]);
	assert.deepEqual(day([on(0.1), read(false, 0, 0, false), on(0.1)]), [10], "it was away for a moment");
});
test("the notices", () => {
	assert.equal(notice(10, on(0.1), 1500).body, "10% left, 25 min. Plug in soon.");
	assert.equal(notice(5, on(0.05), 0).body, "5% left. Plug in now.");
	assert.match(notice(3, on(0.02), 0).body, /^2% left\. Save your work/);
});
