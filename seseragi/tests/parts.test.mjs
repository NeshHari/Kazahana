import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import {
	step, follow, capped, wrong, tune, FEELS, hand, touched, handSpeed, between, wave, waved, calmed, spaced, leapt, rolled, toLab, fromLab,
	blend
} from "../water.mjs";
import { necks, glassNeck, TEARS } from "./liquid.mjs";
const near = (a, b, e, what) => assert.ok(Math.abs(a - b) < e, `${what ?? ""} ${a} is not ${b}`);

// Spring
test("following: no lag behind a goal that moves evenly, where a plain spring has one", () => {
	const dt = 1 / 60, speed = 1000;
	let a = [0, 0], b = [0, 0], had = 0;
	for (let i = 1; i <= 60; i++) {
		const to = i * dt * speed;
		a = step(...a, to, ...FEELS.snap, dt);
		b = follow(...b, had, to, ...FEELS.snap, dt);
		had = to;
	}
	assert.ok(1000 - a[0] > 30, `the plain one is ${1000 - a[0]} behind`);
	near(b[0], 1000, 0.5, "following"); near(b[1], speed, 5, "and as fast");
});
test("following: the same at 60 and 240, and at rest it is a plain spring", () => {
	const go = hz => {
		let s = [0, 0], had = 0;
		for (let i = 1; i <= hz / 2; i++) { const to = 400 * i / hz; s = follow(...s, had, to, ...FEELS.flow, 1 / hz); had = to; }
		return s;
	};
	near(go(60)[0], go(240)[0], 1e-6); near(go(60)[1], go(240)[1], 1e-6);
	const f = follow(3, 50, 10, 10, ...FEELS.flow, 0.02), s = step(3, 50, 10, ...FEELS.flow, 0.02);
	near(f[0], s[0], 1e-12); near(f[1], s[1], 1e-12);
});
test("a swing that is capped: a share of a short way, no more than that of a long one", () => {
	assert.equal(capped(0.09, 100, 12), 0.09); assert.equal(capped(0.09, 5000, 0), 0.09); assert.equal(capped(0.09, 0, 12), 0.09);
	for (const way of [200, 816, -2000]) {
		const s = capped(0.09, way, 12); assert.ok(s * Math.abs(way) <= 12 && s * Math.abs(way) > 10.9, `${s * way}`);
		let x = [0, 0], top = 0;
		for (let i = 0; i < 600; i++) { x = step(...x, Math.abs(way), 0.56, s, 1 / 600); top = Math.max(top, x[0]); }
		assert.ok(top - Math.abs(way) <= 12.1, `it swings ${top - Math.abs(way)}`);
	}
});
test("a wrong character is told in words", () => {
	for (const f of Object.values(FEELS)) assert.equal(wrong(f), "");
	for (const f of [undefined, null, 3, [0.4], [NaN, 0], [-1, 0], [0.4, 2], [0.4, -0.1]])
		assert.ok(wrong(f).startsWith("feel "), String(f));
});
test("tune gives the same for the same, and different for close ones", () => {
	assert.equal(tune(0.3, 0.02), tune(0.3, 0.02)); assert.notEqual(tune(0.3, 0.02)[1], tune(0.3, 0.0201)[1]);
});

// Hand
test("a hand: its speed, though events come in lumps, and none once it rests", () => {
	const h = hand(); let t = 0;
	for (let i = 0; i < 30; i++) { t += [0.004, 0.012, 0.0005, 0.0155][i % 4]; touched(h, 800 * t, t); }
	near(handSpeed(h, t), 800, 1e-6); near(handSpeed(h, t + 0.01), 800, 1e-6, "a moment later");
	assert.ok(handSpeed(h, t + 0.06) < 400, "slowing"); assert.equal(handSpeed(h, t + 0.2), 0, "at rest");
	assert.equal(handSpeed(hand(), 1), 0);
	const one = hand(); touched(one, 5, 1); touched(one, 9, 1); assert.equal(handSpeed(one, 1), 0, "twice in one moment");
	const turn = hand(); for (let i = 0; i <= 40; i++) touched(turn, i < 25 ? i * 8 : 200 - (i - 25) * 8, i * 0.008);
	near(handSpeed(turn, 0.32), -1000, 1e-6, "turned round");
});
test("between: free inside, less and less outside, and it joins without a jump", () => {
	assert.equal(between(0.4, 0, 1, 0.3), 0.4); assert.equal(between(7, 0, 1), 1); assert.equal(between(-7, 0, 1), 0);
	assert.ok(between(1.2, 0, 1, 0.3) > 1 && between(99, 0, 1, 0.3) <= 1.3); near(between(1.0001, 0, 1, 0.3), 1, 1e-4);
	assert.equal(between(5, -Infinity, Infinity, 0.3), 5);
});

// Wave
const F = FEELS.flow, run = (w, on, from, seconds, hz = 60) => {
	for (let i = 0; i < Math.round(seconds * hz); i++) w = waved(w, on, from, 0.03, ...F, 1 / hz);
	return w;
};
test("a wave: outward from where it begins, and all of them arrive", () => {
	const w = run(wave(9), true, 3, 0.12).values;
	assert.ok(w[3] > w[4] && w[4] > w[5] && w[5] > w[6]); near(w[2], w[4], 1e-12, "both sides alike"); assert.equal(w[8], 0);
	const end = run(wave(9), true, 3, 1.5); assert.ok(calmed(end, true, 3, 0.002)); assert.ok(!calmed(end, false, 3, 0.002));
});
test("a wave turned round: those not reached never move, and the last come back first", () => {
	let w = run(wave(9), true, 0, 0.13); const had = w.values.slice();
	assert.equal(had[6], 0);
	for (let i = 0; i < 90; i++) {
		w = waved(w, false, 0, 0.03, ...F, 1 / 60);
		assert.equal(w.values[6], 0);
		if (i === 5) assert.ok(w.velocities[4] < 0 && w.velocities[0] > 0, "the first still goes on");
	}
	assert.ok(calmed(w, false, 0, 0.002));
});
test("a long row comes in within a time, a short one keeps its gap, from wherever it begins", () => {
	assert.equal(spaced(5, 0, 0.02, 0), 0.02, "no limit");
	assert.equal(spaced(5, 0, 0.02, 0.12), 0.02);
	assert.equal(spaced(0, 0, 0.02, 0.12), 0.02);
	for (const from of [0, 6.5, 13]) {
		const gap = spaced(14, from, 0.03, 0.12), last = Math.max(from, 13 - from);
		assert.ok(gap < 0.03 && Math.abs(gap * last - 0.12) < 1e-9, `${from}: the last sets off after ${gap * last}`);
		let w = wave(14); for (let t = 0; t < 0.12 + 1 / 60; t += 1 / 60) w = waved(w, true, from, gap, ...F, 1 / 60);
		assert.ok(w.values.every(x => x > 0), `${from}: one has not set off`);
	}
});
test("a size that leaps flows, one that moves by itself is followed", () => {
	assert.ok(leapt(7, true, 6) && leapt(-40, true, 6)); assert.ok(!leapt(5, true, 6) && !leapt(0, true, 6));
	assert.ok(!leapt(30, false, 6), "a quick step of something already on its way");
	assert.ok(leapt(-300, false, 6), "another thing altogether");
});
test("a wave is the same at 30, 60, 144 and 1000 frames a second", () => {
	const fine = run(wave(7), true, 2.5, 0.2, 1000);
	for (const hz of [30, 60, 150]) run(wave(7), true, 2.5, 0.2, hz).values.forEach((x, i) => near(x, fine.values[i], 1e-9, `${hz}`));
	const empty = waved(wave(0), true, 0, 0.03, ...F, 0.1); assert.ok(calmed(empty, true, 0, 0.01));
	assert.equal(waved(wave(3), true, 0, 0, ...F, 0.1).front, 2.5, "without a gap all at once");
});

// Roll
test("a digit rolls the short way, up when both are as long, and shows the right one", () => {
	assert.equal(rolled(9, 0), 10);
	assert.equal(rolled(10, 9), 9);
	assert.equal(rolled(3, 7), 7);
	assert.equal(rolled(0, 5), 5);
	assert.equal(rolled(2, 8), -2);
	let x = 4;
	for (let i = 0; i < 500; i++) {
		const d = i * 7 % 10, y = rolled(x, d);
		assert.equal((y % 10 + 10) % 10, d);
		assert.ok(Math.abs(y - x) <= 5);
		x = y;
	}
});

// Colours
test("colours: there and back, and halfway is as light as the middle", () => {
	for (const c of [[0, 0, 0], [1, 1, 1], [0.54, 0.71, 0.98], [0.95, 0.55, 0.66], [0, 1, 0]])
		fromLab(...toLab(...c)).forEach((x, i) => near(x, c[i], 1e-5));
	near(toLab(1, 1, 1)[0], 1, 1e-6); near(toLab(0.5, 0.5, 0.5)[1], 0, 1e-6);
	const a = [1, 0, 0, 1], b = [0, 0.4, 1, 0], m = blend(a, b, 0.5);
	near(toLab(...m)[0], (toLab(...a)[0] + toLab(...b)[0]) / 2, 0.02); assert.equal(m[3], 0.5);
	blend(a, b, 0).forEach((x, i) => near(x, a[i], 1e-5)); blend(a, b, 9).forEach((x, i) => near(x, b[i], 1e-5));
});

// Liquid. The shader's own sum, here to count what it fills.
const box = (p, r, R) => {
	const h = [r.width / 2, r.height / 2], c = [p[0] - r.x - h[0], p[1] - r.y - h[1]], k = Math.min(R, ...h),
		q = [Math.abs(c[0]) - h[0] + k, Math.abs(c[1]) - h[1] + k], o = [Math.max(q[0], 0), Math.max(q[1], 0)], l = Math.hypot(...o);
	const s = l > 0 ? [o[0] / l, o[1] / l] : q[0] > q[1] ? [1, 0] : [0, 1];
	return [l + Math.min(Math.max(...q), 0) - k, s[0] * (c[0] < 0 ? -1 : 1), s[1] * (c[1] < 0 ? -1 : 1)];
};
const smooth = (a, b, x) => { const t = Math.min(1, Math.max(0, (x - a) / (b - a))); return t * t * (3 - 2 * t); };
function filled(boxes, reaches, volume, W, H) {
	const n = necks(boxes, reaches, volume), less = (d, i) => [d[0] + n[i].by, d[1], d[2]];
	let area = 0;
	for (let y = 0.25; y < H; y += 0.5) for (let x = 0.25; x < W; x += 0.5) {
		let d = less(box([x, y], boxes[0], boxes[0].radius), 0);
		for (let i = 1; i < boxes.length; i++) {
			const b = less(box([x, y], boxes[i], boxes[i].radius), i), lo = d[0] < b[0] ? d : b, hi = d[0] < b[0] ? b : d, k = n[i];
			const reach = k.reach * (
				1 - smooth(k.half * 0.4, k.half + k.reach, Math.hypot(x - k.x, y - k.y))
			) * Math.min(1, Math.max(0, 1 - lo[1] * hi[1] - lo[2] * hi[2]));
			const h = Math.max(0, 1 - (hi[0] - lo[0]) / Math.max(reach, 0.001)), m = 0.5 * h * h;
			d = [lo[0] - h * h * h * reach / 6, lo[1] + (hi[1] - lo[1]) * m, lo[2] + (hi[2] - lo[2]) * m];
		}
		if (d[0] < 0) area += 0.25;
	}
	return area;
}
const drop = g => [{ x: 20, y: 10, width: 200, height: 34, radius: 16 }, { x: 70, y: 44 + g, width: 100, height: 30, radius: 14 }];
const side = g => [{ x: 10, y: 20, width: 140, height: 34, radius: 16 }, { x: 150 + g, y: 20, width: 34, height: 34, radius: 17 }];
test("liquid: a neck comes out of the boxes it joins", () => {
	for (const [name, f, W] of [["below", drop, 240], ["beside", side, 210]]) for (const g of [1, 2, 3, 4, 5, 6, 7, 8]) {
		const bare = filled(f(g), [0, 0], 0, W, 90), free = filled(f(g), [0, 26], 0, W, 90) - bare,
			kept = filled(f(g), [0, 26], 1, W, 90) - bare;
		assert.ok(free > 0, `${name} ${g}: there is a neck`);
		assert.ok(
			Math.abs(kept) < Math.min(bare * 0.02, Math.max(30, free * 0.5)),
			`${name} at ${g}: it adds ${free.toFixed(0)}, and ${kept.toFixed(0)} is left over`
		);
	}
});
test("liquid: it lets go at a third of its reach, and is whole again", () => {
	const joined = g => {
		const b = drop(g), n = necks(b, [0, 26])[1], mid = 44 + g / 2;
		return n.reach > 0 && g / 2 - n.reach / 6 < 0 && Math.abs(mid - n.y) < 1e-9;
	};
	assert.ok(joined(26 * TEARS - 0.1) && !joined(26 * TEARS + 0.1));
	const apart = necks(drop(10), [0, 26]); assert.equal(apart[0].by, 0); assert.equal(apart[1].by, 0); assert.equal(apart[1].reach, 0);
});
test("liquid: a neck thins as it is drawn out", () => {
	let last = 999; for (let g = 0; g < 8.6; g += 0.2) { const h = necks(drop(g), [0, 26])[1].half; assert.ok(h < last); last = h; }
});
test("liquid: nothing leaps as a box is drawn right through another", () => {
	let was = null;
	for (let g = -60; g < 30; g += 0.25) {
		const n = necks(drop(g), [0, 26]);
		if (was) for (const i of [0, 1]) {
			near(n[i].by, was[i].by, 0.2, `by at ${g}`);
			near(n[i].reach, was[i].reach, g > 8.6 && g < 10.2 ? 9 : 1, `reach at ${g}`);
		}
		was = n;
	}
});
test("liquid: six boxes, each to the nearest before it; one that is not there or lies in another has no neck", () => {
	const row = [0, 1, 2, 3, 4, 5].map(i => ({ x: i * 40, y: 0, width: 34, height: 34 })), n = necks(row, [0, 26, 26, 26, 26, 26]);
	for (let i = 1; i < 6; i++) near(n[i].x, i * 40 - 3, 1e-9);
	const none = { x: 0, y: 0, width: 0, height: 0 }, m = necks([row[0], none, row[1], none], [0, 26, 26, 26]);
	assert.equal(m[1].reach, 0); assert.ok(m[2].reach > 0);
	const inside = necks([{ x: 0, y: 0, width: 200, height: 40 }, { x: 60, y: 5, width: 80, height: 30 }], [0, 26])[1];
	assert.equal(inside.reach, 0);
	const around = necks([{ x: 60, y: 8, width: 80, height: 30 }, { x: 0, y: 8, width: 200, height: 400 }], [0, 26]);
	assert.equal(around[1].reach, 0);
	assert.equal(around[0].by, 0);
});

test("liquid: five more boxes hold on as the six do, and change nothing for those", () => {
	const row = Array.from({ length: 11 }, (_, i) => ({ x: i * 40, y: 0, width: 34, height: 34 })),
		reach = [0, ...new Array(10).fill(26)], n = necks(row, reach);
	assert.equal(n.length, 11); for (let i = 1; i < 11; i++) { near(n[i].x, i * 40 - 3, 1e-9); near(n[i].reach, n[1].reach, 1e-9); }
	const gone = { x: 0, y: 0, width: 0, height: 0 }, six = necks(row.slice(0, 6), reach);
	assert.deepEqual(necks([...row.slice(0, 6), gone, gone, gone, gone, gone], reach).slice(0, 6), six);
	const vert = readFileSync(new URL("../shaders/pool.glsl", import.meta.url), "utf8"); assert.match(vert, /#ifdef MORE\s+mat4 four;/);
});

// Glass
test("the glass on a pool has the pool's own necks: none on a box that lies in the other, torn where it is torn", () => {
	const pill = { x: 560, y: 8, width: 150, height: 34 };
	const at = (dx, dy, w, h) => ({ x: pill.x + pill.width / 2 - w / 2 + dx, y: dy, width: w, height: h });
	let drawn = 0;
	for (const [w, h] of [[684, 620], [300, 40], [80, 34], [34, 300]]) for (let dy = -h - 20; dy < 90; dy += 7) for (const dx of [0, 90, 340]) {
		const panel = at(dx, dy, w, h), was = necks([pill, { width: 0, height: 0 }, panel], [0, 26, 26])[2],
			is = glassNeck(panel, pill, 26);
		for (const k of ["reach", ...(was.reach ? ["x", "y", "half"] : []), "by"])
			near(is[k], was[k], 1e-4, `${k} at ${dx},${dy} of ${w}x${h}`);
		if (was.reach) drawn++;
	}
	assert.ok(drawn > 20, "nothing was compared");
	assert.equal(glassNeck(at(0, 8, 684, 620), pill, 26).reach, 0, "a hump over the pill");
});
