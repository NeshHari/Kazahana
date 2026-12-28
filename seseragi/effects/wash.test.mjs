import test from "node:test";
import assert from "node:assert/strict";
import { WASH, calm, wells, well, hold, flow, ebb, step, shade, swollen, opened, cleared, look, reach } from "./wash.mjs";

const RED = [1, 0, 0, 1], BLUE = [0, 0, 1, 1], dt = 1 / 60, ratio = 16 / 9;
const end = p => Math.hypot(Math.max(p[0], ratio - p[0]), Math.max(p[1], 1 - p[1]));
const near = c => c.map(x => Math.round(x * 100) / 100);
const on = (s, seconds, seen = () => {}) => { for (let t = 0; t < seconds; t += dt) { s = step(s, dt, end); seen(s); } return s; };

test("the drop is seen in the first step, only ever grows, and never stands still", () => {
	assert.ok(swollen(dt).radius > 0.008);
	for (let t = dt; t < 8; t += dt) {
		const a = swollen(t), b = swollen(t + dt * 4);
		assert.ok(b.radius > a.radius, `at ${t}`);
		// What the picture has of it stays below it from one frame of the picture to the next.
		if (t > 0.1 && t < 1) assert.ok(swollen(t + 0.1).radius - swollen(t + 0.1).sway * 0.5 > a.radius - a.sway * 0.5, `at ${t}`);
	}
	assert.ok(swollen(0.3).radius > 0.05 && swollen(8).radius < 0.15);
});
test("the ring begins as the drop, runs only outwards, and is past every corner in half a second", () => {
	for (const [at, held] of [[[0.89, 0.03], 0.2], [[1.2, 0.3], 0.5], [[0, 0.5], 0], [[0.89, 0.5], 6]]) {
		const from = held ? swollen(held) : { radius: 0, sway: 0 }, far = end(at), first = opened(0, far, from);
		assert.ok(Math.abs(first.front - from.radius) < 1e-9 && Math.abs(first.hollow + from.radius) < 1e-9 && first.thick === 1);
		assert.ok(Math.abs(first.sway - from.sway) < 1e-9);
		let was = first, t = 0;
		while (!cleared(was, far)) {
			t += dt;
			const now = opened(t, far, from);
			assert.ok(now.front >= was.front && Math.max(now.hollow, 0) >= Math.max(was.hollow, 0) - 1e-9, `${at} at ${t}`);
			// No leap: less than a fifth of the screen in one frame.
			assert.ok(now.front - was.front < 0.2, `${now.front - was.front}`);
			was = now;
			assert.ok(t < 1);
		}
		assert.ok(t > 0.3 && t < 0.56, `${at}: ${t} s`);
	}
});
test("asked for again before the picture, the drop runs to the new place and takes its colour; after it, a second one wells up", () => {
	let s = on(well(calm(), [0.5, 0.3], RED, false), 0.1);
	s = well(s, [0.5, 0.4], BLUE, true);
	assert.equal(s.drops.length, 1);
	assert.deepEqual([s.drops[0].at, near(shade(s.drops[0]))], [[0.5, 0.3], RED]);
	s = on(s, 0.6);
	assert.ok(Math.abs(s.drops[0].at[1] - 0.4) < 0.002);
	assert.deepEqual(near(shade(s.drops[0])), BLUE);
	s = hold(s);
	s = well(s, [0.9, 0.3], RED, false);
	assert.deepEqual(s.drops.map(d => d.held), [true, false]);
	const front = look(s.drops[0], 1).front;
	s = flow(s, [0, 0], BLUE, true);
	assert.deepEqual([s.drops.length, near(s.ring.at), look(s.ring, 1).front], [1, [0.5, 0.4], front]);
	// The next picture has that ring and the second drop in it.
	s = hold(on(s, 0.2));
	assert.deepEqual([s.ring, s.drops.length, s.drops[0].held], [null, 1, true]);
});
test("what opens stays while a new picture of it is taken, and the drop goes on", () => {
	let s = on(flow(hold(on(well(calm(), [0.5, 0.3], RED, false), 0.2)), [0, 0], RED, false), 0.1);
	s = well(s, [0.9, 0.3], BLUE, false);
	const t = s.ring.t, next = step(s, dt, end, true);
	assert.ok(next.ring.t === t && next.drops[0].t > s.drops[0].t);
});
test("one that nothing comes of is gone in a third of a second", () => {
	const s = on(ebb(on(well(calm(), [0.5, 0.3], RED, false), 0.4)), 0.33);
	assert.ok(!wells(s));
});
test("without a drop it begins at its place, and is over", () => {
	let s = flow(calm(), [0, 0.5], RED, false);
	assert.equal(look(s.ring, 1).front, 0);
	s = on(s, 0.6);
	assert.equal(s.ring, null);
});
test("the part that is drawn has the whole drop in it, and is on the screen", () => {
	const l = look(on(well(calm(), [0.9, 0.02], RED, false), 0.5).drops[0], 1), [x, y, w, h] = reach(l, ratio);
	assert.ok(y === 0 && x < 0.9 - l.front - l.sway && x + w > 0.9 + l.front + l.sway && y + h > 0.02 + l.front + l.sway);
	assert.ok(WASH.size > 0);
});

test("while it waits, the drop is seen to move in every frame", () => {
	// On a screen 1440 dots high, 60 times a second: a quarter of a dot is seen at a clean edge.
	for (let i = 1; i < 120; i++) {
		const by = (swollen(i / 60).radius - swollen((i - 1) / 60).radius) * 1440;
		assert.ok(by > 0.25, `${by.toFixed(2)} dots in frame ${i}`);
	}
});
