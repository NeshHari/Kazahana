import test from "node:test";
import assert from "node:assert/strict";
import { ARRIVAL, arrival, TRAIL, smear, shadows, gleam } from "./effects.mjs";

test("what joins the pool is neither more nor less on the way", () => {
	for (const s of [0, 0.3, 0.7, 1]) for (let t = 0; t < ARRIVAL.length - ARRIVAL.fade; t += 0.004) {
		const a = arrival(520, s, t), all = a.heap * a.wide * Math.sqrt(2 * Math.PI) + a.drops.reduce((n, d) => n + Math.PI * d[2] ** 2, 0);
		assert.ok(Math.abs(all - 520) < 1e-6, `${s} at ${t}: ${all}`);
	}
});
test("droplets rise, fall back before it is over, and nothing is left", () => {
	let high = 0;
	for (let t = 0; t < ARRIVAL.length; t += 0.002) for (const d of arrival(520, 1, t).drops) high = Math.max(high, d[1]);
	assert.ok(high > 14 && high < 60, `as high as ${high}`);
	assert.equal(arrival(520, 1, ARRIVAL.length - ARRIVAL.fade).drops.length, 0);
	const end = arrival(520, 1, ARRIVAL.length);
	assert.ok(end.over && end.heap < 1e-9 && Math.abs(end.swing) < 1e-9);
	assert.equal(arrival(520, ARRIVAL.from - 0.01, 0.1).drops.length, 0, "laid down gently, nothing splashes");
});
test("nothing leaps from one step to the next", () => {
	let had = arrival(520, 1, 0);
	for (let t = 0.001; t < ARRIVAL.length; t += 0.001) {
		const now = arrival(520, 1, t);
		assert.ok(Math.abs(now.heap + now.swing - had.heap - had.swing) < 1, `the heap at ${t}`);
		had = now;
	}
});
test("a trail is as long as the way in one look, and none for what is slow", () => {
	assert.deepEqual(smear(60, 0), [0, 0]);
	const [x, y] = smear(-2000, 0);
	assert.ok(Math.abs(x + 2000 * TRAIL.shutter) < 1e-9 && Math.abs(y) < 1e-9);
	assert.ok(Math.hypot(...smear(9e4, 9e4)) <= TRAIL.most + 1e-9);
	let had = 0; for (let v = 0; v < 6000; v += 10) { const l = smear(v, 0)[0]; assert.ok(l >= had - 1e-9 && l - had < 1.5); had = l; }
});
test("higher is softer and further below, and speed leaves the shadow behind", () => {
	const low = shadows(0), high = shadows(1), fast = shadows(1, 4000, 0);
	assert.ok(high.far[2] > low.far[2] && high.far[1] > low.far[1] && high.near[3] < low.near[3]);
	assert.ok(fast.far[0] < 0 && high.far[0] === 0);
});
test("the light turns with the way, and comes from above at rest", () => {
	const rest = gleam([-0.5, -0.85]), right = gleam([-0.5, -0.85], 5000, 0);
	assert.ok(rest.y < -0.8 && rest.lively === 0 && right.x > rest.x && right.lively > 0.9);
	assert.ok(Math.abs(Math.hypot(right.x, right.y) - 1) < 1e-9);
});
