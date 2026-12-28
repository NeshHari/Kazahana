import test from "node:test";
import assert from "node:assert/strict";
import { oozeForm, oozeLength, oozeStrength, OOZE } from "../water.mjs";
// Windows of every shape, the drop in the middle and beside it, laid down and thrown.
const basins = [[900, 600], [1880, 1010], [3400, 300], [240, 1300], [120, 90], [0, 0]];
const cases = [];
for (const [w, h] of basins)
	for (const [ax, ay] of [[0.5, 0.5], [0.2, 0.7]])
		for (const speed of [0, 600, 6000])
			for (const way of [0, 2.4]) for (const strength of [0.18, 0.7, 1]) for (const [wx, wy] of [[0, 0], [0.3, 0], [-0.4, 0.5]])
	cases.push({ w, h, x: w * ax, y: h * ay, vx: speed * Math.cos(way), vy: speed * Math.sin(way), strength, half: 148, wx, wy });
const at = (c, t) => oozeForm(t, c.strength, c.half, c.x, c.y, 0, 0, c.w, c.h, c.vx, c.vy, c.wx ?? 0, c.wy ?? 0, []);
const said = c => JSON.stringify(c);
const film = (c, hz = 120) => {
	const all = [];
	for (let t = 0; t <= oozeLength(c.strength) + 0.05; t += 1 / hz) all.push(at(c, t));
	return all;
};

test("ooze: it only ever spreads: every disc holds the one before it", () => {
	for (const c of cases) film(c).reduce((a, b) => {
		// Seen from every side its edge only ever goes outward.
		for (let i = 0; i < 24; i++) {
			const n = [Math.cos(i * Math.PI / 12), Math.sin(i * Math.PI / 12)],
				edge = o => o[0] * n[0] + o[1] * n[1]
					+ Math.hypot(o[2] * (n[0] * o[12] + n[1] * o[13]), o[11] * (n[1] * o[12] - n[0] * o[13]));
			assert.ok(edge(b) >= edge(a) - 1e-9, `${i} ${said(c)}`);
		}
		assert.ok(b[8] >= a[8] - 1e-12, `covered goes back ${said(c)}`);
		return b;
	});
});
test("ooze: nothing swings: it sinks, narrows, leans and lets go one way only", () => {
	for (const c of cases) film(c).reduce((a, b) => {
		for (const i of [3, 4, 5, 6, 7]) assert.ok(b[i] <= a[i] + 1e-9, `${i} comes back ${said(c)}`);
		assert.ok((b[0] - a[0]) * Math.sign(c.vx) >= -1e-9 && (b[1] - a[1]) * Math.sign(c.vy) >= -1e-9, `it leans back ${said(c)}`);
		return b;
	});
});
test("ooze: it begins as the drop that touches, from rest", () => {
	for (const c of cases) {
		const a = at(c, 0), b = at(c, 1 / 240);
		assert.deepEqual([a[0], a[1], a[2], a[6]], [c.x, c.y, c.half * (1 + Math.min(OOZE.drawn, Math.hypot(c.wx, c.wy))), 1]);
		assert.ok(Math.abs(a[2] * a[11] - c.half ** 2) < 1e-6, "its area is that of the drop");
		assert.ok(b[2] - a[2] < Math.max(4, 0.01 * Math.hypot(c.w, c.h)), `it leaps by ${b[2] - a[2]} ${said(c)}`);
	}
});
test("ooze: at the end it is at rest: all of the basin, flat, nothing left over", () => {
	for (const c of cases) {
		const T = oozeLength(c.strength), o = at(c, T), before = at(c, T - 1 / 60);
		assert.deepEqual([o[3], o[4], o[6], o[7], o[8], o[2] - o[11]], [0, 0, 0, 0, 1, 0]);
		if (c.w)
			for (const [x, y] of [[0, 0], [c.w, 0], [0, c.h], [c.w, c.h]])
				assert.ok(Math.hypot(x - o[0], y - o[1]) < o[2], `a corner is dry ${said(c)}`);
		assert.ok(before[6] < 0.01 && o[2] - before[2] < 2, `it stops with a jolt: ${before[6]}, ${o[2] - before[2]} ${said(c)}`);
		assert.deepEqual(at(c, 9), o);
	}
});
test("ooze: from touch to rest in 0.5 to 0.7 s, sooner when thrown", () => {
	assert.ok(oozeLength(0) <= 0.7 && oozeLength(1) >= 0.5 && oozeLength(1) < oozeLength(0.5));
	assert.ok(oozeStrength(0) > 0 && oozeStrength(9000) <= 1 && oozeStrength(3000) > oozeStrength(500));
	assert.equal(oozeStrength(NaN), oozeStrength(0));
});
test("ooze: the corners come last", () => {
	for (const c of cases.filter(c => c.w > 500 && c.x === c.w / 2)) {
		const first = film(c).findIndex(o => o[2] >= Math.min(c.w, c.h) / 2 + c.half),
			all = film(c).findIndex(o => Math.hypot(Math.max(o[0], c.w - o[0]), Math.max(o[1], c.h - o[1])) <= o[2]);
		assert.ok(first < 0 || first < all, said(c));
	}
});
test("ooze: how hard it is thrown is seen in how far it leans", () => {
	const lean = v => at({ w: 1200, h: 800, x: 600, y: 400, vx: v, vy: 0, strength: 0.7, half: 148 }, 0.3)[0] - 600;
	assert.equal(lean(0), 0);
	assert.ok(lean(400) > 8 && lean(1500) > 1.8 * lean(400) && lean(90000) <= 148 * OOZE.most, `${lean(400)} ${lean(1500)} ${lean(90000)}`);
});
