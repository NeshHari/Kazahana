import test from "node:test";
import assert from "node:assert/strict";
import { PLUNGE, calm, press, step, over, landed, falling, reach, shade, tone } from "./plunge.mjs";

const RED = [1, 0, 0, 1], BLUE = [0, 0, 1, 1], GREEN = [0, 1, 0, 1], end = Math.hypot(0.8, 0.5), there = 0.47, dt = 1 / 60;
/** Runs it with presses at these times; what it was after every step. */
function run(presses, seconds = 3) {
	const said = []; let s = calm(), left = [...presses];
	for (let t = 0; t < seconds; t += dt) {
		while (left.length && left[0][0] <= t) s = press(s, left.shift()[1]);
		s = step(s, dt, end, there);
		said.push(Object.assign({ at: t + dt }, s));
	}
	return said;
}

test("one is over in about a second, and says once when its colour is there", () => {
	const all = run([[0, RED]]), gone = all.find(over).at, told = all.filter(s => s.reached);
	assert.ok(gone > 0.85 && gone < 1.02, `${gone} s`);
	assert.equal(told.length, 1);
	assert.deepEqual(told[0].reached, RED);
	assert.ok(told[0].at < 0.55, `the colour comes after ${told[0].at} s`);
});
test("it is seen in the first step, and falls onto its place", () => {
	const s = run([[0, RED]], dt)[0];
	assert.ok(falling(s.drop.t / s.drop.fall, [0.8, 0.03], [0.8, 0.5]).head[2] > 0.004);
	const last = falling(0.9999, [0.8, 0.03], [0.8, 0.5]);
	assert.ok(Math.abs(last.head[1] - 0.5) < 0.01 && last.lift < 0.002);
	// The ring begins as large as the drop that touched.
	assert.ok(Math.abs(last.head[2] - landed(0, end).front) < 0.02);
});
test("without a fall the ring begins with the first step", () => {
	const s = step(press(calm(), RED, 0), dt, end, 0);
	assert.equal(s.drop, null);
	assert.deepEqual([s.landings.length, s.reached], [1, RED]);
});
test("five in a row join: never more than two on the ground and one in the air, and the last colour wins", () => {
	for (const gap of [0.03, 0.08, 0.12, 0.2, 0.3]) {
		const all = run([RED, BLUE, RED, BLUE, GREEN].map((c, i) => [i * gap, c]), 4);
		assert.ok(Math.max(...all.map(s => s.landings.length)) <= 2, `gap ${gap}`);
		assert.deepEqual(all.filter(s => s.reached).at(-1).reached, GREEN, `gap ${gap}`);
		assert.ok(over(all.at(-1)));
		// A ring dropped for a younger one was past every corner by then.
		all.forEach((s, i) => {
			const was = all[i - 1]?.landings ?? [];
			if (was.length === 2 && s.landings.length === 2 && s.landings[1].t < was[1].t)
				assert.ok(landed(was[1].t, end).hollow > end - 0.1, `gap ${gap}`);
		});
	}
});
test("one asked for in the air takes the new colour without a leap, and grows no larger than it may", () => {
	let s = step(press(calm(), RED), dt, end, there);
	for (let i = 0; i < 9; i++) {
		const was = shade(s.drop);
		s = press(s, i % 2 ? RED : BLUE);
		shade(s.drop).forEach((x, k) => assert.ok(Math.abs(x - was[k]) < 1e-6));
	}
	assert.ok(s.drop.size <= PLUNGE.size * PLUNGE.most + 1e-9);
});
test("the ring only runs outwards, gets thin, and is past every corner at the end", () => {
	for (const far of [0.95, 1.1, 2]) {
		let last = landed(0, far);
		for (let t = dt; t <= PLUNGE.run; t += dt) {
			const l = landed(t, far);
			assert.ok(l.front > last.front && l.hollow >= last.hollow && l.hollow <= l.front);
			last = l;
		}
		assert.ok(landed(PLUNGE.run, far).hollow > far);
	}
});
test("once it runs, what lies under the middle of it is seen through it", () => {
	for (const day of [true, false]) assert.ok(tone(RED, day)[3] * landed(0.25, end).thick < 0.25);
	assert.equal(landed(0, end).thick, 1);
});
test("what is drawn is never less than there is of it, and nothing off the screen", () => {
	for (let t = 0; t < PLUNGE.run; t += dt) {
		const l = landed(t, end), [x, y, w, h] = reach([0.8, 0.5], l, null, 1.6);
		assert.ok(x >= 0 && y >= 0 && x + w <= 1.6 + 1e-9 && y + h <= 1 + 1e-9);
		assert.ok(x <= Math.max(0, 0.8 - l.front) && y <= Math.max(0, 0.5 - l.front));
	}
});
test("a grey stays grey, and nothing leaves the colours there are", () => {
	assert.deepEqual(tone([0.5, 0.5, 0.5, 1], false).slice(0, 3).map(x => +x.toFixed(6)), [0.5, 0.5, 0.5]);
	for (const c of [RED, BLUE, GREEN]) assert.ok(tone(c, false).every(x => x >= 0 && x <= 1));
});
