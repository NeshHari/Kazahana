import assert from "node:assert/strict";
import test from "node:test";
import * as S from "./kasa.mjs";

const long = 300;
// Until it lies still: how long that takes, and what is seen of it on the way.
const run = (k, of, seen = () => {}, fps = 60) => {
	let n = 0;
	while (S.step(k, 1 / fps, long, of) && n < 20 * fps) { n++; seen(k); }
	return n / fps;
};
const at = (v, of) => { const k = S.kasa(); S.place(k, v, long, of); S.flat(k); return k; };

test("each comes to rest at its very place, flat, in its own time", () => {
	const took = {};
	for (const [name, of] of Object.entries(S.STUFF)) {
		const k = at(0.2, of); assert.ok(S.place(k, 0.7, long, of)); took[name] = run(k, of);
		assert.equal(k.at, 0.7, name); assert.equal(S.loose(k), 0, name); assert.equal(S.moves(k), false, name);
	}
	assert.ok(took.plain < 0.35 && took.light < 1.6 && took.water < 2.2 && took.stream < 3, JSON.stringify(took));
	assert.ok(took.thick > took.water * 0.7 && took.thick < 3, JSON.stringify(took));
});
test("water swings past its mark, but by few pixels, however far it went", () => {
	for (const to of [0.25, 0.5, 1]) {
		const k = at(0.2, S.STUFF.water);
		let most = 0;
		S.place(k, to, long, S.STUFF.water);
		run(k, S.STUFF.water, k => most = Math.max(most, k.at));
		const past = (most - to) * long; assert.ok(past > 0.5 && past < 6.5, `${past} px at ${to}`);
	}
	for (const name of ["light", "heavy", "thick"]) {
		const k = at(0.2, S.STUFF[name]);
		let most = 0;
		S.place(k, 0.7, long, S.STUFF[name]);
		run(k, S.STUFF[name], k => most = Math.max(most, k.at));
		assert.ok(most < 0.701, name);
	}
});
test("a wave runs from the front to the closed end and back again", () => {
	const of = S.STUFF.water, k = at(0.6, of), first = [], last = []; S.place(k, 0.7, long, of);
	run(k, of, k => { first.push(k.up[0]); last.push(k.up[15]); });
	const peak = a => a.indexOf(Math.max(...a)) / 60;
	assert.ok(peak(last) < 0.25 && peak(first) > peak(last) + 0.3, `${peak(last)} s, then ${peak(first)} s`);
});
test("a download is pushed on from behind", () => {
	const of = S.STUFF.stream, k = at(0.4, of), first = [], last = []; S.place(k, 0.5, long, of);
	run(k, of, k => { first.push(k.up[0]); last.push(k.up[15]); });
	const peak = a => a.indexOf(Math.max(...a)) / 60;
	assert.ok(peak(first) < peak(last), `${peak(first)} s, then ${peak(last)} s`);
});
test("turned round halfway it does not leap", () => {
	const of = S.STUFF.water, k = at(0.2, of); S.place(k, 0.9, long, of);
	for (let i = 0; i < 8; i++) S.step(k, 1 / 60, long, of);
	const a = k.at, v = k.speed; S.place(k, 0.1, long, of); assert.equal(k.at, a); assert.equal(k.speed, v);
	let had = a; run(k, of, k => { assert.ok(Math.abs(k.at - had) * long < 40); had = k.at; }); assert.equal(k.at, 0.1);
});
test("under a finger it is there at once, and only the surface follows", () => {
	const of = S.STUFF.water, k = at(0.5, of);
	for (let i = 1; i <= 10; i++) {
		S.place(k, 0.5 + i / 100, long, of, true);
		assert.equal(k.at, 0.5 + i / 100);
		S.step(k, 1 / 60, long, of);
	}
	assert.ok(S.loose(k) > 0.1); assert.ok(run(k, of) < 2.5);
});
test("what cannot be seen does not move it", () => {
	const k = at(0.5, S.STUFF.thick); assert.equal(S.place(k, 0.5015, long, S.STUFF.thick), false); assert.equal(k.at, 0.5015);
	assert.equal(S.place(k, NaN, long), true); assert.equal(k.aim, 0);
});
test("the surface keeps within its bounds, however hard and at whatever rate", () => {
	for (const fps of [24, 60, 144, 7]) for (const [name, of] of Object.entries(S.STUFF)) {
		const k = at(0.02, of);
		for (let i = 0; i < 400; i++) {
			S.place(k, i % 9 ? k.aim : (i * 7 % 10) / 10, long, of);
			S.step(k, 1 / fps, long, of);
			for (let n = 0; n < 16; n++) assert.ok(Math.abs(S.high(k, n)) <= 1 && Math.abs(k.up[n]) < 20, `${name} at ${fps}: ${k.up[n]}`);
		}
		assert.ok(run(k, of, () => {}, fps) < 5, name);
	}
});
test("the rate of the screen changes nothing", () => {
	const of = S.STUFF.water, go = fps => {
		const k = at(0.3, of);
		S.place(k, 0.6, long, of);
		for (let i = 0; i < fps / 2; i++) S.step(k, 1 / fps, long, of);
		return k;
	};
	const a = go(60), b = go(120); assert.ok(Math.abs(a.at - b.at) < 1e-6); assert.ok(Math.abs(a.up[3] - b.up[3]) < 1e-6);
});
test("a drop comes in once, in under a second, and the front feels it", () => {
	const of = S.STUFF.heavy, k = at(0.5, of); let bow = 0; S.drop(k);
	const t = run(k, of, k => bow = Math.max(bow, Math.abs(k.bow)));
	assert.ok(t > 0.4 && t < 1.6, `${t}`);
	assert.ok(bow > 0.1);
	assert.equal(k.drop, 0);
});
test("a processor is rough by its load, and calm before the next reading but one", () => {
	const rough = much => {
		const k = at(0.5, S.STUFF.choppy);
		S.stir(k, much);
		let most = 0;
		const t = run(k, S.STUFF.choppy, k => most = Math.max(most, Math.abs(k.lean)));
		return [most, t];
	};
	assert.ok(rough(1)[0] > 3 * rough(0.2)[0] && rough(1)[0] < 1, rough(1).join()); assert.ok(rough(1)[1] < 1.2, `${rough(1)[1]} s`);
});
