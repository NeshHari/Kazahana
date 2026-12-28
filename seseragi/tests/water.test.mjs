import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import {
	step, still, glide, rubber, tune, ratio, swingOf, stiffness, damping, together, stillAll, FEELS, SETTLED, LINK, pacer, pace, rested
} from "../water.mjs";

// The values the island and the desktops are checked against. seseragi/build writes them.
const values = JSON.parse(readFileSync(new URL("motion.json", import.meta.url)));

const run = (hz, seconds, f, from = 0, v = 0, goal = 100) => {
	let s = [from, v], top = from;
	for (let i = 0; i < Math.round(seconds * hz); i++) { s = step(s[0], s[1], goal, f[0], f[1], 1 / hz); top = Math.max(top, s[0]); }
	return { x: s[0], v: s[1], top };
};
const near = (a, b, e, what) => assert.ok(Math.abs(a - b) < e, `${what ?? ""} ${a} is not ${b}`);

test("the engine gives the values everything is checked against", () => {
	assert.equal(values.settled, SETTLED);
	assert.deepEqual(Object.keys(values.feels).sort(), Object.keys(FEELS).sort());
	for (const [name, f] of Object.entries(values.feels)) {
		near(stiffness(f.settle, f.swing), f.stiffness, 1e-3, name);
		near(damping(f.settle, f.swing), f.damping, 1e-3, name);
		for (const [t, x] of f.path) near(step(0, 0, 1, f.settle, f.swing, t)[0], x, 1e-6, `${name} at ${t}`);
	}
	const r = values.row;
	for (const [t, xs] of r.at)
		together(
			r.from, r.from.map(() => 0), r.goals, r.settle, r.swing, r.link, t
		)[0].forEach((x, i) => near(x, xs[i], 1e-4, `row ${i} at ${t}`));
	for (const [v, d] of values.glide.at) near(glide(v), d, 1e-4, `glide ${v}`);
	for (const [o, d] of values.rubber.at) near(rubber(o, values.rubber.size), d, 1e-4, `rubber ${o}`);
});
test("tiles move as niri and Hyprland moved them before", () => {
	near(stiffness(...FEELS.tile), 224, 1, "stiffness"); near(ratio(FEELS.tile[1]), 0.86, 0.002, "ratio");
});
test("it settles when it says, and swings as far as it says", () => {
	for (const f of [[0.35, 0], [0.35, 0.005], [0.5, 0.05], [0.8, 0.3]]) {
		const [w] = tune(...f), at = t => { const [x, v] = step(0, 0, 1, f[0], f[1], t); return Math.hypot(1 - x, v / w); };
		near(at(f[0]), SETTLED, 1e-6, `settle ${f}`); assert.ok(at(f[0] * 0.95) > SETTLED);
		near(run(2000, 3, f, 0, 0, 1).top - 1, f[1], 1e-4, `swing ${f}`);
		near(swingOf(ratio(f[1])), f[1], 1e-12);
	}
});
test("the same path at 30, 60, 144 and 1000 frames a second", () => {
	for (const f of [[0.35, 0], [0.38, 0.008], [0.56, 0.045]]) for (const t of [0.1, 0.2, 0.5]) {
		const fine = run(1000, t, f);
		for (const hz of [30, 60, 144]) {
			const n = Math.round(t * hz);
			let s = [0, 0];
			for (let i = 0; i < n; i++) s = step(s[0], s[1], 100, f[0], f[1], t / n);
			near(s[0], fine.x, 1e-6, "place");
			near(s[1], fine.v, 1e-4, "speed");
		}
	}
});
test("velocity is the derivative of the place", () => {
	for (const f of [[0.4, 0], [0.4, 0.1]]) {
		const h = 1e-6, p = step(0, 250, 100, f[0], f[1], 0.07), q = step(0, 250, 100, f[0], f[1], 0.07 + h);
		near((q[0] - p[0]) / h, p[1], 0.05);
	}
});
test("no swing never passes the goal", () => { assert.ok(run(120, 2, [0.4, 0]).top <= 100.0001); });
test("told to go elsewhere halfway it keeps its speed", () => {
	const s = run(60, 0.15, FEELS.flow), n = step(s.x, s.v, -50, ...FEELS.flow, 1e-6);
	near(n[1], s.v, 0.2); near(n[0], s.x, 0.01);
});
test("comes to rest, also after a very long frame", () => {
	for (const sw of [0, 0.3, 0.9]) {
		const s = step(0, 9999, 100, 0.5, sw, 1000);
		near(s[0], 100, 0.01);
		assert.ok(still(s[0], s[1], 100, 0.1));
	}
	const s = run(60, 0.8, FEELS.flow); assert.ok(still(s.x, s.v, 100, 0.2));
});
test("nonsense does not spread", () => {
	assert.deepEqual(step(3, 4, 5, 0, 0, 0.1), [5, 0]);
	assert.ok(Number.isFinite(step(0, 0, 1, 1e-6, 5, 1)[0]));
	assert.ok(Number.isFinite(step(0, 0, 1, 1, -5, 1)[0]));
});
test("rubber gives way less and less", () => {
	let last = 0, gain = 99;
	for (let x = 10; x < 2000; x += 10) {
		const y = rubber(x, 100);
		assert.ok(y > last && y < 100 && y - last <= gain);
		gain = y - last;
		last = y;
	}
	assert.equal(rubber(-40, 100), -rubber(40, 100));
	assert.equal(rubber(5, 0), 0);
});
test("a slow push stops soon, a fast one runs far", () => {
	assert.ok(glide(200) / 200 < 0.25 && glide(3000) / 3000 > 0.4); assert.equal(glide(-500), -glide(500)); assert.equal(glide(0), 0);
});
test("a row: one pushed pulls its neighbours, and all settle together", () => {
	const goals = [0, 0, 0, 0, 0], v0 = goals.map(() => 0);
	let x = [100, 0, 0, 0, 0], v = v0, seen = 0;
	for (let i = 0; i < 30; i++) { [x, v] = together(x, v, goals, ...FEELS.flow, LINK, 1 / 60); seen = Math.max(seen, x[1]); }
	assert.ok(seen > 3, `the next one moved ${seen}`);
	const loose = together([100, 0, 0], [0, 0, 0], [0, 0, 0], ...FEELS.flow, 0, 0.1)[0];
	near(loose[1], 0, 1e-9, "without a link it does not"); near(loose[0], step(100, 0, 0, ...FEELS.flow, 0.1)[0], 1e-9, "and moves alone");
	let y = [100, 0, 0, 0, 0], u = v0;
	for (let i = 0; i < 90; i++) [y, u] = together(y, u, goals, ...FEELS.flow, LINK, 1 / 60);
	assert.ok(stillAll(y, u, goals, 0.2), y.join(" "));
});
test("a row at 40 and 160 frames a second goes the same way", () => {
	const g = [10, 40, 90], go = (hz) => {
		let x = [0, 0, 0], v = [0, 0, 0];
		for (let i = 0; i < hz / 4; i++) [x, v] = together(x, v, g, ...FEELS.drop, LINK, 1 / hz);
		return x;
	};
	go(40).forEach((x, i) => near(x, go(160)[i], 1e-6));
});

// The numbers of SPLASH come from real water. These check that it still behaves like that.
import { SPLASH } from "../water.mjs";
const omega = k => Math.sqrt(SPLASH.gravity * k + SPLASH.tension * k ** 3);
test("ripples: short ones run ahead of long ones, and the finest fade first", () => {
	// Group speed dω/dk, by a small step.
	const group = k => (omega(k + 1e-3) - omega(k - 1e-3)) / 2e-3;
	assert.ok(group(120) > group(40), "surface tension carries the short ones faster");
	assert.ok(group(3) > group(25), "and gravity the very long ones, with the slowest between");
	const left = k => Math.exp(-2 * SPLASH.viscosity * k * k * 0.3);
	assert.ok(left(140) < 0.05 && left(20) > 0.9, `${left(140)} ${left(20)}`);
});
test("the wallpaper's ripple has the dispersion of SPLASH", async () => {
	const { RIPPLE, CALM, STRONGEST, groupVelocity, waveAt, rippleSlope, SPLASH } = await import("../water.mjs");
	const slowest = groupVelocity(CALM);
	for (const v of [slowest * 1.01, 1.6, 2.26, 3, 3.9]) {
		for (const kind of [-1, 1]) {
			const k = waveAt(v, kind);
			assert.ok(Math.abs(groupVelocity(k) - v) < 1e-6 * v, `the wave at ${v} (${kind}) carries its energy at ${v}`);
			assert.ok(kind < 0 ? k < CALM : k > CALM, "long waves on one side of the calm wavenumber, short on the other");
		}
		assert.ok(waveAt(v * 1.2, 1) > waveAt(v, 1), "further out, the short waves are shorter: they run ahead");
		assert.ok(waveAt(v * 1.2, -1) < waveAt(v, -1), "and the long ones longer");
	}
	const t = 0.5 * RIPPLE.seconds;
	for (let r = 0.001; r < slowest * t; r += 0.01) assert.equal(rippleSlope(r, t), 0, "calm in the middle");
	const front = groupVelocity(STRONGEST) * t;
	let near = 0, far = 0;
	for (let r = slowest * t; r < front; r += 0.002) near = Math.max(near, Math.abs(rippleSlope(r, t)));
	for (let r = front * 1.6; r < groupVelocity(SPLASH.kmax) * t; r += 0.002) far = Math.max(far, Math.abs(rippleSlope(r, t)));
	assert.ok(near > 0 && far > 0 && far < near / 4, "the shortest ripples run out ahead, faint");
	let early = 0, late = 0;
	for (let r = 0.01; r < 8; r += 0.002) {
		early = Math.max(early, Math.abs(rippleSlope(r, 0.2)));
		late = Math.max(late, Math.abs(rippleSlope(r, 1.4)));
	}
	assert.ok(late < early / 4, "and it calms as it spreads");
});

test("the clock: even steps from uneven ticks, no leap after a stall, true to time", () => {
	const p = pacer(); rested(p);
	assert.equal(pace(p, 0.4), 1 / 60, "the first tick after a rest is one beat, whatever was measured");
	let real = 0, moved = 0, least = 9, most = 0;
	// 60 a second, measured up to 4 ms early or late.
	for (let i = 0; i < 600; i++) {
		const t = 1 / 60 + 0.004 * (Math.sin(i * 2.1) - Math.sin((i - 1) * 2.1)) / 2, d = pace(p, t);
		real += t; moved += d;
		if (i > 20) { least = Math.min(least, d); most = Math.max(most, d); }
	}
	assert.ok(Math.abs(real - moved) < 0.016, `it lost ${real - moved} s in ten`);
	assert.ok(most - least < 0.0022, `steps from ${least} to ${most}`);
	assert.ok(Math.abs(pace(p, 0.12) - p.beat) < 1e-9, "a stall of 120 ms is no time");
	assert.ok(Math.abs(pace(p, 2 / 60) - 2 / 60) < 0.002, "a single frame missed is made up for");
	// Other screens, and a machine that is slow all the time.
	for (const hz of [144, 75, 20]) {
		const q = pacer(); pace(q, 0); let a = 0, b = 0;
		for (let i = 0; i < 200; i++) { const d = pace(q, 1 / hz); if (i > 60) { a += 1 / hz; b += d; } }
		assert.ok(Math.abs(a - b) < 0.004, `${hz} a second: ${b} s for ${a}`);
		assert.ok(Math.abs(q.beat - 1 / hz) < 1e-3);
	}
});
