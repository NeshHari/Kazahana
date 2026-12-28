import test from "node:test";
import assert from "node:assert/strict";
import * as P from "./plunge.mjs";
import * as U from "./uneri.mjs";
import * as E from "./effects.mjs";

// Frames that take too long, and values that are not numbers.
const finite = (all, what) => { for (const x of all) assert.ok(Number.isFinite(x), `${what}: ${all}`); };
const RED = [1, 0, 0, 1], end = Math.hypot(0.8, 0.5);

test("a plunge says that its colour is there, however slow the pictures come", () => {
	for (const there of [0, 0.47, end]) for (const dt of [1 / 240, 1 / 60, 0.1, 0.2, 0.3, 0.5, 1, 5]) {
		let s = P.press(P.calm(), RED), told = 0, k = 0;
		while (!P.over(s)) {
			s = P.step(s, dt, end, there);
			if (s.reached) { told++; assert.deepEqual(s.reached, RED); }
			assert.ok(++k < 1000);
		}
		assert.equal(told, 1, `${told} times at ${dt} s a picture, ${there} away`);
	}
	const s = P.step(P.press(P.calm(), RED), 0, end, 0.4); assert.ok(s.drop && s.drop.t === 0);
});
test("the ring of music: slow pictures do not blow it up, and it comes to rest", () => {
	const loud = JSON.stringify([900, 999, 999, ...new Array(U.BANDS).fill(900)]), none = JSON.stringify(new Array(3 + U.BANDS).fill(0));
	for (const dt of [1 / 144, 1 / 30, 0.1, 0.2, 0.3, 5]) {
		const r = U.ring();
		for (let k = 0; k < 40; k++) {
			U.hear(r, k % 2 ? none : loud);
			U.step(r, dt);
			finite([r.give, r.speed, r.flow, r.drift, ...r.now, ...r.drops.map(d => d.out)], `${dt} s`);
			assert.ok(Math.abs(r.give) < 0.2, `the cover gives ${r.give} at ${dt} s`);
			for (const d of r.drops) if (d.on) assert.ok(Math.abs(d.out) < 2, `a drop is ${d.out} out at ${dt} s`);
		}
		U.hear(r, none); let k = 0; while (U.step(r, dt)) assert.ok(++k < 2000, `never still at ${dt} s`);
	}
});
test("a line with something in it that is no number changes nothing", () => {
	const r = U.ring(), was = JSON.stringify(r);
	for (const bad of ["x", {}, [1, 2]]) for (const at of [0, 1, 2, 9]) {
		const all = new Array(3 + U.BANDS).fill(500);
		all[at] = bad;
		assert.equal(U.hear(r, JSON.stringify(all)), false);
		assert.equal(JSON.stringify(r), was);
	}
});
test("joining, smearing and shadows for no size, no time and any speed", () => {
	for (const v of [0, 400]) for (const s of [0, 0.1, 1]) for (const t of [-1, 0, 0.3, 5]) {
		const a = E.arrival(v, s, t);
		finite([a.heap, a.wide, a.swing, ...a.drops.flat()], `${v} ${s} ${t}`);
	}
	for (const v of [NaN, Infinity, -Infinity]) { finite(E.smear(v, 0), `smeared at ${v}`); finite(E.smear(0, v), `smeared at ${v}`); }
	const g = E.gleam([0, 0]); finite([g.x, g.y, g.lively], "no light");
});
