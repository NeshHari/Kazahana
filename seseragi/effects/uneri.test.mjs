import assert from "node:assert/strict";
import test from "node:test";
import * as S from "./uneri.mjs";

const line = (level, bass, beat, band) => JSON.stringify([level, bass, beat, ...new Array(S.BANDS).fill(band)]);
const run = (r, seconds, calm, fps = 60) => {
	let steps = 0;
	for (let t = 0; t < seconds && S.step(r, 1 / fps, calm); t += 1 / fps) steps++;
	return steps;
};

test("at rest it lies still", () => assert.equal(S.step(S.ring(), 1 / 60), false));

test("it rises with the sound, and lies still again soon after", () => {
	const r = S.ring();
	S.hear(r, line(600, 700, 999, 800));
	run(r, 1);
	assert.ok(r.now[12] > 0.79 && r.late[12] > 0.7);
	S.hear(r, line(0, 0, 0, 0));
	const steps = run(r, 20);
	assert.ok(steps < 60 * 6, `${steps} steps`);
	assert.ok(r.now.every(n => n === 0) && r.drops.every(d => !d.on));
});

test("what stands out stands out more", () => {
	const r = S.ring(), all = [500, 0, 0, ...new Array(S.BANDS).fill(400)];
	all[3 + 15] = 700;
	S.hear(r, JSON.stringify(all));
	assert.ok(r.heard[15] > 0.9 && r.heard[14] < 0.4 && Math.abs(r.heard[25] - 0.4) < 0.01);
});

test("a beat lets go of drops, once, and they come back", () => {
	const r = S.ring();
	for (const beat of [999, 860, 740]) S.hear(r, line(500, 800, beat, 500));
	assert.equal(r.drops.filter(d => d.on).length, 2);
	let most = 0;
	for (let i = 0; i < 180; i++) { S.step(r, 1 / 60); most = Math.max(most, ...r.drops.map(d => d.on ? d.out : 0)); }
	assert.ok(most > 0.3 && most < 0.8, `out as far as ${most}`);
	assert.equal(r.drops.filter(d => d.on).length, 0);
});

test("many beats never need more drops than there are", () => {
	const r = S.ring();
	for (let i = 0; i < 600; i++) { S.hear(r, line(900, 999, i % 13 ? 0 : 999, 900)); S.step(r, 1 / 60); }
	assert.equal(r.drops.length, S.DROPS);
	assert.ok(r.drops.every(d => Number.isFinite(d.out) && d.out < 1));
});

test("it looks the same at 30 and at 144 frames a second", () => {
	const at = fps => { const r = S.ring(); S.hear(r, line(600, 700, 999, 800)); run(r, 0.5, false, fps); return r; };
	const a = at(30), b = at(144);
	assert.ok(
		Math.abs(a.now[3] - b.now[3]) < 0.01 && Math.abs(a.drops[0].out - b.drops[0].out) < 0.06, `${a.drops[0].out} ${b.drops[0].out}`
	);
});

test("less motion: no drops, no drifting, and a low swell", () => {
	const r = S.ring();
	S.hear(r, line(600, 700, 999, 900));
	run(r, 1, true);
	assert.ok(r.now[12] < 0.33 && r.now[12] > 0.2 && r.flow === 0 && r.drift === 0 && r.give === 0 && r.drops.every(d => !d.on));
});

test("what is not a whole line changes nothing", () => {
	const r = S.ring();
	for (const bad of ["", "[1,2", "[1,2,3]", "{}", "null"]) assert.equal(S.hear(r, bad), false);
});
