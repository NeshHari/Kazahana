import test from "node:test";
import assert from "node:assert/strict";
import { pacer, pace, rested, first, PACE } from "../water.mjs";

// Made-up clocks. `shown(i)` is how long frame i was really on the screen, and the clock
// measures that with a jitter of up to `late` seconds either way.
let seed = 7;
const chance = () => (seed = seed * 16807 % 2147483647) / 2147483647 - 0.5;
function play(shown, late, ticks = 900, from = 60) {
	seed = 7;
	const p = pacer(); pace(p, 0);
	let real = 0, moved = 0, was = 0, off = 0, early = 0, rough = 0;
	for (let i = 0; i < ticks; i++) {
		const t = shown(i), e = late * chance(), d = pace(p, Math.max(1e-4, t + e - was));
		was = e; real += t; moved += d;
		if (i < from) early = Math.max(early, Math.abs(real - moved));
		else { off = Math.max(off, Math.abs(real - moved)); rough += ((d - t) / t) ** 2; }
	}
	return { p, early, off, rough: Math.sqrt(rough / (ticks - from)) };
}

for (const hz of [30, 60, 75, 90, 120, 144, 165, 240])
	test(`${hz} frames a second: true to time and even`, () => {
		const r = play(() => 1 / hz, Math.min(0.003, 0.25 / hz));
		assert.ok(r.early < 0.012, `at first it is ${r.early * 1000} ms off`);
		assert.ok(r.off < 0.003, `then ${r.off * 1000} ms`);
		assert.ok(r.rough < 0.05, `the steps are ${r.rough * 100}% uneven`);
		assert.ok(Math.abs(r.p.beat - 1 / hz) < 0.03 / hz, `it takes ${1 / r.p.beat} for the rate`);
	});
test("a screen that changes its rate from 48 to 144 and back", () => {
	const r = play(i => 1 / (96 + 48 * Math.sin(i / 60)), 0.0005);
	assert.ok(r.off < 0.008 && r.rough < 0.02, `${r.off * 1000} ms, ${r.rough * 100}%`);
});
test("a screen without any rhythm stays true to time", () => {
	const r = play(i => 1 / (96 + 48 * Math.sin(i / 9)), 0.0005);
	assert.ok(r.off < 0.025, `${r.off * 1000} ms`);
});
test("two screens at once, 60 and 144: the ticks of both, true to time", () => {
	const at = [];
	for (let i = 0; i < 1000; i++) at.push(i / 60, i / 144 + 0.002);
	at.sort((a, b) => a - b);
	const r = play(i => Math.max(1e-4, at[i + 1] - at[i]), 0);
	assert.ok(r.off < 0.004, `${r.off * 1000} ms`);
});
test("moved from a screen of 60 to one of 144 and back", () => {
	const r = play(i => i % 600 < 300 ? 1 / 60 : 1 / 144, 0.001);
	assert.ok(r.off < 0.008, `${r.off * 1000} ms`);
});
test("frames missed now and then are made up for", () => {
	for (const [hz, miss] of [[60, 2], [144, 2], [144, 5]]) {
		const r = play(i => (i % 50 === 7 ? miss : 1) / hz, 0.001);
		assert.ok(r.off < 0.003, `${miss} beats of ${hz}: ${r.off * 1000} ms`);
	}
});
test("a stall is no time, at any rate, and what follows is even at once", () => {
	for (const hz of [60, 120, 144]) {
		const p = pacer(); pace(p, 0);
		for (let i = 0; i < 100; i++) pace(p, 1 / hz);
		for (const long of [0.06, 0.12, 0.5]) {
			assert.ok(Math.abs(pace(p, long) - 1 / hz) < 1e-4, `${long} s at ${hz}`);
			for (let i = 0; i < 9; i++) assert.ok(Math.abs(pace(p, 1 / hz) - 1 / hz) < 1e-4, `after ${long} s at ${hz}`);
		}
	}
	assert.ok(PACE.stall < 0.05);
});
test("two ticks in the same moment: no step backward, and none lost", () => {
	const p = pacer(); pace(p, 0);
	for (let i = 0; i < 50; i++) pace(p, 1 / 60);
	const a = pace(p, 0.0001), b = pace(p, 2 / 60 - 0.0001);
	assert.ok(a >= 0 && a < 0.001 && Math.abs(a + b - 2 / 60) < 0.001, `${a} ${b}`);
	rested(p); assert.equal(pace(p, 9), p.beat);
});
test("a movement that begins while every frame is late begins with a small step, and goes on with one after a stall", () => {
	for (const late of [0.06, 0.12, 0.2, 0.24]) {
		const p = pacer(); pace(p, 0);
		for (let i = 0; i < 9; i++) pace(p, late);
		assert.ok(p.beat > PACE.stall, "that is what it learns");
		assert.ok(first(p) <= PACE.stall && pace(p, 3) <= PACE.stall, `${late} s`);
		rested(p);
		assert.ok(first(p) <= PACE.stall && pace(p, 0.016) <= PACE.stall, `${late} s, after a rest`);
	}
	const q = pacer(); pace(q, 0);
	for (let i = 0; i < 9; i++) pace(q, 1 / 144);
	assert.equal(first(q), q.beat, "on a quick screen it is one frame");
});
