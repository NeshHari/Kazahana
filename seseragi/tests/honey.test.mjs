import test from "node:test";
import assert from "node:assert/strict";
import { honey, honeySent, honeyStep, honeyStill, honeyThere, honeyForm } from "../water.mjs";
const near = (a, b, e, what) => assert.ok(Math.abs(a - b) < e, `${what ?? ""} ${a} is not ${b}`);
const sent = (dx, dy = 0, dw = 0, dh = 0) => {
	const s = honey();
	honeySent(s, 0, -dx);
	honeySent(s, 1, -dy);
	honeySent(s, 2, dw);
	honeySent(s, 3, dh);
	return s;
};
const form = (s, w = 41, h = 32, r = 9, there = 1) => honeyForm(s, 0, 0, w, h, r, there, []).slice();

test("honey: a neighbour in about 0.35 s, the longest way in half a second", () => {
	const time = d => { const s = sent(d); let t = 0; while (!honeyStill(s)) { honeyStep(s, 1 / 240); t += 1 / 240; } return t; };
	assert.ok(time(46) > 0.3 && time(46) < 0.38, `${time(46)}`); assert.ok(time(2000) < 0.5, `${time(2000)}`);
});
test("honey: it sets out at once, the body after it, and neither swings past", () => {
	const s = sent(100); honeyStep(s, 1 / 60);
	assert.ok(s[0] > -85, `after one frame the front is ${s[0]} away`); assert.ok(s[4] < -98, "and the body has hardly moved");
	let last = [s[0], s[4]];
	for (let i = 0; i < 60; i++) {
		honeyStep(s, 1 / 60);
		assert.ok(s[0] >= last[0] && s[4] >= last[1] && s[0] <= 0 && s[4] <= 0);
		last = [s[0], s[4]];
	}
});
test("honey: the same at 30, 60, 144 and 1000 frames a second, also turned round halfway", () => {
	const go = hz => {
		const s = sent(100, 40, 20, -8);
		for (let i = 0; i < hz / 10; i++) honeyStep(s, 1 / hz);
		honeySent(s, 0, 100);
		for (let i = 0; i < hz / 10; i++) honeyStep(s, 1 / hz);
		return s;
	};
	const fine = go(1000); for (const hz of [30, 60, 140]) go(hz).forEach((x, i) => near(x, fine[i], 1e-7, `${hz}, ${i}`));
});
test("honey: turned round it keeps its place and its speed", () => {
	const s = sent(100); for (let i = 0; i < 5; i++) honeyStep(s, 1 / 60);
	const at = [100 + s[0], 100 + s[4]], v = [s[1], s[5]]; honeySent(s, 0, 100);
	near(s[0], at[0], 1e-9); near(s[4], at[1], 1e-9); assert.deepEqual([s[1], s[5]], v);
	honeyStep(s, 1e-4); near(s[0], at[0] + v[0] * 1e-4, 0.01); near(s[4], at[1] + v[1] * 1e-4, 0.01);
});
test("honey: at rest it is the box and nothing else, drawn out it has a waist, a thread at the end", () => {
	const s = honey(); assert.deepEqual(form(s), [0, 0, 20.5, 16, 9, 0, 0, 20.5, 16, 9, 16, 0, 0, 0]);
	const far = sent(200); for (let i = 0; i < 6; i++) honeyStep(far, 1 / 60); const o = form(far);
	assert.equal(o[3], 16, "the front keeps its height"); assert.ok(o[8] < 12 && o[10] < o[8], `behind ${o[8]}, thread ${o[10]}`);
	const last = sent(46); for (let i = 0; i < 9; i++) honeyStep(last, 1 / 60); assert.ok(form(last)[8] < 8);
	honeyThere(far); assert.deepEqual(form(far), form(honey()));
	assert.ok(form(honey(), 41, 32, 9, 0)[2] < 15, "it wells up from less");
});
test("honey: a wide row going down stays wide, a button keeps its thread", () => {
	const half = (w, h, dx, dy) => {
		const s = sent(dx, dy);
		let least = 1e9;
		for (let i = 0; i < 12; i++) {
			honeyStep(s, 1 / 60);
			const o = form(s, w, h);
			least = Math.min(least, dy ? o[10] + o[12] : o[10] + o[13]);
		}
		return least;
	};
	assert.ok(half(500, 40, 0, 160) > 210, `${half(500, 40, 0, 160)}`); assert.ok(half(40, 500, 160, 0) > 210);
	const s = sent(0, 90); for (let i = 0; i < 6; i++) honeyStep(s, 1 / 60); assert.equal(form(s, 41, 32)[12], 0);
	const r = sent(300); for (let i = 0; i < 6; i++) honeyStep(r, 1 / 60); assert.deepEqual(form(r, 220, 30).slice(12), [0, 0]);
});
test("honey: its shape never leaps, whichever way it is sent and turned", () => {
	const ways = [[46, 0], [0, 33], [-150, 60], [2, 1], [600, 0], [0, 0, 60, 30]];
	for (const a of ways) for (const b of ways) for (const turn of [0.02, 0.06, 0.15]) {
		const s = sent(...a); let was = form(s), t = 0, turned = false;
		for (let i = 0; i < 500; i++) {
			honeyStep(s, 1 / 1000); t += 1 / 1000;
			if (!turned && t >= turn) { turned = true; b.forEach((d, k) => honeySent(s, k, d)); was = form(s); continue; }
			const now = form(s), pace = 3 + 0.05 * (Math.hypot(...a) + Math.hypot(...b));
			// Where it ends on each side, which is what is seen.
			const ends = o => [
				Math.min(o[0] - o[2], o[5] - o[7]), Math.max(o[0] + o[2], o[5] + o[7]), Math.min(o[1] - o[3], o[6] - o[8]),
				Math.max(o[1] + o[3], o[6] + o[8])
			];
			ends(now).forEach((x, k) => near(x, ends(was)[k], pace, `${a} then ${b} at ${t.toFixed(3)}, side ${k}:`));
			was = now;
		}
	}
});
test("honey: no number is ever lost, whatever it is asked", () => {
	for (const [w, h] of [[0, 0], [1, 400], [400, 1]]) {
		const s = sent(5, 5);
		honeyStep(s, 0);
		honeyStep(s, 3);
		assert.ok(form(s, w, h, 99, 0.5).every(Number.isFinite));
	}
});
