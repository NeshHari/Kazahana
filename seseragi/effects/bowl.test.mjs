import assert from "node:assert/strict";
import test from "node:test";
import * as S from "./bowl.mjs";

const run = (b, kind, seconds, { on = false, last = false, seen = () => {} } = {}) => {
	let n = 0;
	for (; n < seconds * 60 && S.step(b, 1 / 60, kind, on, last); n++) seen(b);
	return n / 60;
};
const at = (value) => { const b = S.bowl(); S.flat(b, value); return b; };

test("the wet part of the wall is the share, empty at 0 and full at 1", () => {
	for (const s of [0.05, 0.25, 0.5, 0.8, 0.95]) assert.ok(Math.abs(Math.acos(-S.height(s, 0.1)) / Math.PI - s) < 1e-9);
	assert.ok(S.height(0, 0.1) < -1.05 && S.height(1, 0.1) > 1.05);
	let had = -9; for (let s = 0; s <= 1; s += 0.001) { const h = S.height(s, 0.1); assert.ok(h > had); had = h; }
});
test("time that passes is not seen as a movement, minutes added are poured in", () => {
	const b = at(0.5); assert.equal(S.place(b, 0.49, "clock"), false);
	let stream = 0, lean = 0; assert.equal(S.place(b, 0.7, "clock"), true);
	const t = run(b, "clock", 9, { seen: b => { stream = Math.max(stream, b.stream); lean = Math.max(lean, Math.abs(b.lean)); } });
	assert.ok(t < 4, `${t} s`);
	assert.equal(b.at, 0.7);
	assert.ok(stream > 0.9);
	assert.ok(lean > 0.04 && lean < 0.2, `${lean}`);
	assert.equal(b.lean, 0);
});
test("a timer swings a little with the seconds, much in the last ten, and lies flat when it is paused", () => {
	const b = at(0.5), most = [0, 0], see = i => b => { most[i] = Math.max(most[i], Math.abs(b.lean)); };
	run(b, "clock", 6, { on: true, seen: see(0) }); run(b, "clock", 6, { on: true, last: true, seen: see(1) });
	assert.ok(most[0] > 0.02 && most[0] < 0.03 && most[1] > 0.17, `${most}`);
	const t = run(b, "clock", 9); assert.ok(t < 2.5, `${t} s`); assert.equal(b.lean, 0);
});
test("at the end the last drop falls, and then comes what is shown next", () => {
	for (const next of [0, 1]) {
		const b = at(0.0125); S.place(b, next, "clock"); assert.ok(b.drop.out);
		let least = 0, empty = false;
		const t = run(b, "clock", 9, { seen: b => {
			if (b.drop) { least = Math.min(least, b.drop.y); assert.ok(b.at < 0.1); }
			if (b.at < 0.001) empty = true;
		} });
		assert.ok(t < 5, `${t} s`); assert.ok(empty && least < -1.4); assert.equal(b.at, next); assert.equal(b.drop, null);
	}
});
test("a timer that is over and starts again is filled", () => {
	const b = at(0);
	S.place(b, 1, "clock");
	assert.equal(b.drop, null);
	run(b, "clock", 9);
	assert.equal(b.at, 1);
});
test("the tide has waves only while it runs", () => {
	const b = at(0.3); run(b, "tide", 6, { on: true }); assert.ok(b.swell > 0.95 && b.lean === 0);
	const t = run(b, "tide", 9); assert.ok(t < 4, `${t} s`); assert.equal(b.swell, 0);
});
test("a thing done falls in first, and then the pool rises", () => {
	const b = at(0.25); S.place(b, 0.5, "pool");
	let rose = 0; const t = run(b, "pool", 9, { seen: b => { if (b.drop) assert.equal(b.at, 0.25); else rose = Math.max(rose, b.at); } });
	assert.ok(t < 4, `${t} s`); assert.ok(rose > 0.505); assert.equal(b.at, 0.5);
	S.place(b, 0.25, "pool"); assert.equal(b.drop, null); run(b, "pool", 9); assert.equal(b.at, 0.25);
});
test("taken back while it falls, two at once, and turned round halfway", () => {
	const b = at(0.25); S.place(b, 0.5, "pool"); run(b, "pool", 0.1); S.place(b, 0.25, "pool"); run(b, "pool", 9); assert.equal(b.at, 0.25);
	S.place(b, 0.5, "pool"); run(b, "pool", 0.1); S.place(b, 0.75, "pool"); run(b, "pool", 9); assert.equal(b.at, 0.75);
	const c = at(0.2);
	S.place(c, 0.9, "clock");
	run(c, "clock", 0.25);
	const had = c.at, speed = c.speed;
	S.place(c, 0.3, "clock");
	S.step(c, 1 / 60, "clock");
	assert.ok(Math.abs(c.at - had) < 0.1 && speed > 0); run(c, "clock", 9); assert.equal(c.at, 0.3);
});
test("a long pause between two pictures changes nothing much", () => {
	const b = at(0.5);
	S.place(b, 0.8, "clock");
	S.step(b, 5, "clock");
	assert.ok(Math.abs(b.at - 0.8) < 0.01);
	assert.ok(Math.abs(b.lean) < 0.01);
});
