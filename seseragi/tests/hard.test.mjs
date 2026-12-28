import test from "node:test";
import assert from "node:assert/strict";
import * as W from "../water.mjs";

// What should never happen, and does: a frame of 5 seconds or of none, a size of 0, a goal
// that is no number. Whatever it was, a moment later all is finite, and it comes to rest.
const BAD = [NaN, Infinity, -Infinity];
const finite = (all, what) => { for (const x of all) assert.ok(Number.isFinite(x), `${what}: ${all}`); };

test("a spring that was given no number is there, and rests", () => {
	for (const feel of Object.values(W.FEELS)) for (const bad of BAD) for (const [x, v] of [[bad, 0], [3, bad], [bad, bad]]) {
		const s = W.step(x, v, 100, ...feel, 1 / 60), f = W.follow(x, v, 90, 100, ...feel, 1 / 60);
		assert.deepEqual([...s], [100, 0], `step from ${x}, ${v}`); assert.deepEqual([...f], [100, 0], `follow from ${x}, ${v}`);
	}
	finite(W.follow(3, 0, NaN, 100, ...W.FEELS.snap, 1 / 60), "a goal that was none");
});
test("a frame of no time, of less than none and of ever so long", () => {
	for (const feel of Object.values(W.FEELS)) {
		for (const dt of [0, -1 / 60, -5, NaN]) assert.deepEqual([...W.step(3, 50, 100, ...feel, dt)], [3, 50], `${dt} s changes nothing`);
		for (const dt of [5, 1e4, Infinity]) {
			const s = W.step(3, 50, 100, ...feel, dt);
			assert.ok(W.still(...s, 100, 0.002), `${dt} s: ${s}`);
		}
	}
});
test("goals that change every frame, wildly: never past what they were by more than its swing, and then rest", () => {
	for (const feel of Object.values(W.FEELS)) {
		let s = [0, 0];
		for (let i = 0; i < 2000; i++) {
			s = W.step(...s, i % 2 ? 1000 : -1000, ...feel, [1 / 60, 0, 0.2, 5, 1e-6][i % 5]);
			assert.ok(Math.abs(s[0]) < 1200, `${s}`);
		}
		for (let i = 0; i < 240; i++) s = W.step(...s, 7, ...feel, 1 / 60);
		assert.ok(W.still(...s, 7, 0.002));
	}
});
test("what is exactly there is at rest, whatever size of a change was said to be unseen", () => {
	for (const e of [0, -1, NaN, 0.2]) {
		assert.ok(W.still(5, 0, 5, e), `${e}`);
		let s = [0, 0], n = 0;
		while (!W.still(...s, 1, e)) { s = W.step(...s, 1, ...W.FEELS.flow, 1 / 60); assert.ok(++n < 300, `never still with ${e}`); }
	}
	assert.ok(!W.still(5, 1, 5, 0) && !W.still(5.1, 0, 5, 0));
});

test("a row: none, one and 300 of them, one that is no number, any time", () => {
	for (const n of [0, 1, 300]) {
		const to = Array.from({ length: n }, (_, i) => i * 18); let v = to.map(() => 0), x = to.map(() => 0), k = 0;
		do {
			[x, v] = W.together(x, v, to, ...W.FEELS.flow, W.LINK, 1 / 60);
			finite([...x, ...v], n);
			assert.ok(++k < 200);
		} while (!W.stillAll(x, v, to, 0.2));
	}
	for (const bad of BAD) for (const [x, v] of [[[0, bad, 0], [0, 0, 0]], [[0, 0, 0], [0, bad, 0]]]) {
		const [a, b] = W.together(x, v, [10, 20, 30], ...W.FEELS.flow, W.LINK, 1 / 60); finite([...a, ...b], "after " + bad);
		assert.ok(a[0] < 10, "the others are still on their way");
	}
	const [a, b] = W.together([0, 0], [5, 5], [10, 20], ...W.FEELS.flow, W.LINK, -1);
	[a, b].flat().forEach((x, i) => assert.ok(Math.abs(x - [0, 0, 5, 5][i]) < 1e-9, `${[a, b]}`));
});
test("a wave through none, one and 300, begun beside the row, turned round, at any time", () => {
	for (const n of [0, 1, 300]) for (const from of [-1, 0, 0.5, n]) for (const gap of [0.025, 0, -1]) for (const dt of [1 / 60, 5]) {
		let w = W.wave(n), k = 0;
		for (const on of [true, false, true]) {
			w = W.waved(w, on, from, gap, ...W.FEELS.flow, 0); finite([w.front, ...w.values, ...w.velocities], "no time");
			for (let i = 0; i < 3; i++) w = W.waved(w, on, from, gap, ...W.FEELS.flow, dt);
			finite([w.front, ...w.values, ...w.velocities], `${n} from ${from}`);
		}
		while (!W.calmed(w, true, from, 0.002)) {
			w = W.waved(w, true, from, gap, ...W.FEELS.flow, dt);
			assert.ok(++k < 800, `${n} from ${from}, gap ${gap}`);
		}
	}
	for (const bad of BAD) {
		let w = W.wave(5), k = 0; w.values[2] = bad; w.velocities[3] = bad;
		while (!W.calmed(w, true, 0, 0.002)) {
			w = W.waved(w, true, 0, 0.025, ...W.FEELS.flow, 1 / 60);
			assert.ok(++k < 200, `with ${bad}`);
		}
	}
});

test("the clock: no step is less than none, and a clock that was slow forgets it when it rests", () => {
	for (const all of [[5, 5, 5, 5], [0, 0, 0], [-1, NaN, -5], [Infinity, Infinity, Infinity, Infinity], [1e-9, 1e-9, 1e-9, 5, 1 / 60]]) {
		const p = W.pacer(); W.pace(p, 0);
		for (const s of all) { const d = W.pace(p, s); assert.ok(d >= 0 && Number.isFinite(d), `${s} s: a step of ${d}`); }
		for (let i = 0; i < 20; i++) W.pace(p, 1 / 60);
		assert.ok(Math.abs(W.pace(p, 1 / 60) - 1 / 60) < 1e-4, `even again after ${all}`);
	}
	// A dark screen gets one frame a second. The first step of what moves next is one beat.
	const p = W.pacer(); W.pace(p, 0);
	for (let i = 0; i < 9; i++) W.pace(p, 1);
	W.rested(p);
	assert.ok(p.beat <= W.PACE.dark, `the next movement begins with a step of ${p.beat} s`);
	assert.ok(W.pace(p, 60) < 0.05 && W.pace(p, 1 / 60) < 0.05);
	const q = W.pacer();
	W.pace(q, 0);
	for (let i = 0; i < 30; i++) W.pace(q, 1 / 144);
	const beat = q.beat;
	W.rested(q);
	assert.equal(q.beat, beat, "a quick one is kept");
});

test("honey: absurd times, sizes of nothing, and a place that was none", () => {
	const out = new Array(14).fill(0);
	for (const dt of [0, -1, NaN]) {
		const s = W.honey();
		W.honeySent(s, 0, 300);
		W.honeyStep(s, 0.05);
		const was = [...s];
		W.honeyStep(s, dt);
		assert.deepEqual(s, was, `${dt} s changes nothing`);
	}
	for (const dt of [5, Infinity]) {
		const s = W.honey();
		W.honeySent(s, 0, 300);
		W.honeyStep(s, dt);
		assert.ok(W.honeyStill(s), `${dt} s`);
	}
	for (const bad of BAD) {
		const s = W.honey(); W.honeySent(s, 0, bad); W.honeySent(s, 1, 40);
		let k = 0; while (!W.honeyStill(s)) { W.honeyStep(s, 1 / 60); assert.ok(++k < 200, `never still after ${bad}`); }
		finite(s, bad);
	}
	for (const [w, h, r] of [[0, 0, 0], [0, 40, 9], [300, 0, 9], [40, 40, 500]]) for (const there of [0, 0.5, 1]) {
		const s = W.honey(); W.honeySent(s, 0, 300); W.honeySent(s, 1, -80); W.honeySent(s, 2, -50);
		for (let k = 0; k < 60; k++) { finite(W.honeyForm(s, 0, 0, w, h, r, there, out), `${w} by ${h}`); W.honeyStep(s, 1 / 60); }
	}
});

test("a ball: a hand without a speed, and absurd times", () => {
	for (const bad of BAD) {
		const s = W.wobble();
		W.wobbleStep(s, 900, 0, 1 / 60);
		W.wobbleStep(s, bad, 200, 1 / 60);
		W.wobbleStep(s, 0, bad, 1 / 60);
		finite(s, bad);
		let k = 0; while (!W.wobbleStill(s)) { W.wobbleStep(s, 0, 0, 1 / 60); assert.ok(++k < 400, `never still after ${bad}`); }
	}
	for (const dt of [0, -5, NaN]) {
		const s = W.wobble();
		W.wobbleStep(s, 900, 300, 0.05);
		const was = [...s];
		W.wobbleStep(s, 900, 300, dt);
		assert.deepEqual(s, was, `${dt} s`);
	}
	const s = W.wobble(); W.wobbleStep(s, 900, 300, 5); finite(s, "5 s"); W.wobbleFree(s); W.wobbleFreed(s, 5); assert.ok(W.wobbleStill(s));
});

test("a drop that lands: hardness, size and basin of nothing or of none", () => {
	const out = [];
	for (const s of [0, 1, -3, 9, NaN]) {
		const l = W.oozeLength(s);
		assert.ok(l >= W.OOZE.fast && l <= W.OOZE.slow, `it is over after ${l} s`);
	}
	for (const half of [0, 100])
		for (const [bw, bh] of [[0, 0], [400, 0], [1, 1], [400, 90]]) for (const v of [0, 5000]) for (const t of [-1, 0, 0.2, 5])
		finite(W.oozeForm(t, 0.6, half, 0, 0, -50, -40, bw, bh, v, -v, 0, 0, out), `half ${half}, basin ${bw} by ${bh}, ${t} s`);
	for (const v of [NaN, undefined, -9, Infinity]) assert.ok(W.oozeStrength(v) >= 0 && W.oozeStrength(v) <= 1);
});

test("a hand: events in one moment, a clock set back, ends the wrong way round", () => {
	const h = W.hand(); assert.equal(W.handSpeed(h, 1), 0);
	for (const t of [5, 5, 5, 4, 4.001, 9]) { W.touched(h, t * 100, t); finite([W.handSpeed(h, t)], t); }
	finite([W.between(5, 10, 0, 3), W.between(5, 0, 0, 0), W.between(1e9, 0, 1, 0.5)], "between");
	assert.equal(W.glide(NaN), 0);
	assert.equal(W.rubber(5, 0), 0);
});

// The strand of bubbles.
const strand = (count, place, out = true, [w, h] = [1280, 800], there = true) => {
	const f = W.foam(), large = Math.max(2, Math.min(0.25 * h, 0.28 * w)); f.count = count; f.goal = place; f.out = out && there;
	W.foamIn(f, Math.max(1, w), Math.max(1, h), large, Math.max(1, 0.27 * large), w / 2 - 60, 0, 120, 30);
	W.foamThere(f);
	f.out = out;
	return f;
};
const whole = f => {
	finite([f.at, f.v, f.front], "strand");
	for (const s of f.slots) finite([s.x, s.y, s.r, s.lx, s.px, s.ox, s.oy, s.dent, s.way, s.neck.h, s.neck.R, s.neck.x], `bubble ${s.i}`);
};
const rest = (f, what, dt = 1 / 60) => {
	let k = 0;
	while (!W.foamStill(f)) { W.foamStep(f, dt); whole(f); assert.ok(++k < 600, `never still: ${what}`); }
};

test("a strand in an area of nothing, with none, one and 300", () => {
	for (const area of [[0, 0], [1, 800], [1280, 1], [30, 20]]) for (const n of [0, 1, 300]) {
		const f = strand(n, n >> 1, true, area, false); rest(f, `${n} in ${area}`);
		f.goal = n;
		rest(f, "past the end");
		f.goal = -5;
		rest(f, "before the beginning");
		f.out = false;
		rest(f, "back");
		assert.ok(f.till < f.from);
	}
});
test("a strand for absurd times", { timeout: 20000 }, () => {
	for (const dt of [0, -1, NaN]) {
		const f = strand(9, 3);
		f.goal = 6;
		W.foamStep(f, 0.1);
		const was = JSON.stringify(f);
		W.foamStep(f, dt);
		assert.equal(JSON.stringify(f), was, `${dt} s`);
	}
	const f = strand(9, 3, true, undefined, false);
	f.goal = 6;
	W.foamBurst(f, 6, 0, 0);
	W.foamStep(f, 5);
	whole(f);
	assert.ok(W.foamStill(f), "5 s are enough for all of it");
	const g = strand(9, 3);
	g.goal = 6;
	const from = Date.now();
	W.foamStep(g, 1e5);
	whole(g);
	assert.ok(W.foamStill(g) && Date.now() - from < 2000, `${Date.now() - from} ms for one step`);
});
test("a strand sent somewhere else every frame, and nowhere", () => {
	const f = strand(300, 0);
	for (let i = 0; i < 400; i++) { f.goal = i * 7919 % 300; W.foamStep(f, 1 / 60); whole(f); }
	rest(f, "sent about");
	assert.ok(Math.abs(f.at - f.goal) < 0.001);
	for (const bad of [NaN]) {
		const g = strand(9, 3);
		g.goal = 6;
		W.foamStep(g, 0.1);
		g.goal = bad;
		W.foamStep(g, 0.1);
		rest(g, `sent to ${bad}`);
		W.foamThere(g);
		whole(g);
		assert.ok(g.till >= g.from, "and they are there");
		g.goal = 2;
		rest(g, "and on");
		assert.ok(Math.abs(g.at - 2) < 0.001);
	}
	const t = strand(9, 3); t.goal = NaN; W.foamThere(t); whole(t); assert.ok(t.till >= t.from);
});
test("a strand that gets shorter while one is held, and is empty, and long again", () => {
	for (const left of [5, 1, 0]) {
		const f = strand(9, 8);
		W.foamPoke(f, 8, 640, 368, 1);
		W.foamHold(f, 640, 368);
		W.foamDrag(f, 600, 380, -300);
		W.foamStep(f, 1 / 60);
		f.count = left; for (let k = 0; k < 40; k++) { W.foamDrag(f, 600 - k, 380, -60); W.foamStep(f, 1 / 60); whole(f); }
		const to = W.foamLetGo(f); assert.ok(to >= 0 && to <= Math.max(0, left - 1), `${to} of ${left}`);
		rest(f, `let go with ${left} left`); assert.equal(f.till - f.from + 1 > 0, left > 0);
		f.count = 300; f.goal = 299; rest(f, "long again"); assert.ok(Math.abs(f.at - 299) < 0.001);
	}
});
test("one that stands where there is none, or far out of sight", () => {
	for (const stands of [-7, 9, 1e6, 8, 0]) for (const n of [0, 1, 9]) {
		const f = strand(n, 0, true, undefined, false);
		f.stands = stands;
		rest(f, `${stands} of ${n}`);
		assert.equal(f.till - f.from + 1 > 0, n > 0);
	}
	const f = strand(9, 3);
	W.foamPoke(f, 99, 0, 0, 1);
	W.foamBurst(f, 99, 0, 0);
	W.foamRefill(f, 98);
	rest(f, "one that is not there is torn");
	W.foamThere(f);
	whole(f);
});
