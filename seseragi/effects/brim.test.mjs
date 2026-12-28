import assert from "node:assert/strict";
import test from "node:test";
import * as S from "./brim.mjs";

const line = v => JSON.stringify([400, 400, 0, ...new Array(32).fill(v)]);
const run = (b, seconds, pace = 0, fps = 60) => { let n = 0; for (; n < seconds * fps && S.step(b, 1 / fps, pace); n++); return n / fps; };
// `seconds` of a tune with four notes a second.
const play = (b, seconds, pace = 0, seen = () => {}) => {
	for (let i = 0; i < seconds * 60; i++) {
		S.hear(b, line(Math.round(120 + 600 * Math.exp(-4 * (i / 15 % 1)))));
		S.step(b, 1 / 60, pace);
		seen(b);
	}
};

test("it comes in from the start, fills, and lies still at its place", () => {
	const b = S.brim(); S.place(b, 0.6);
	const t = run(b, 5);
	assert.ok(t < 2, `${t} s`); assert.equal(b.high, 1); assert.ok(Math.abs(b.at - 0.6) < 0.002); assert.equal(S.moves(b), false);
});
test("the surface is the sound: it rises and sinks with each note, and what was heard runs on", () => {
	const b = S.brim(); S.place(b, 0.5, true); S.flat(b);
	let top = -1, low = 1;
	play(b, 3); play(b, 1, 0, b => { top = Math.max(top, b.now); low = Math.min(low, b.now); });
	assert.ok(top > 0.3 && low < -0.1, `${low} to ${top}`);
	assert.ok(Math.max(...b.past) - Math.min(...b.past) > 0.25);
	assert.ok(b.past.every(p => Math.abs(p) <= 1));
});
test("after the sound it is flat within three seconds, and nothing moves", () => {
	const b = S.brim(); S.place(b, 0.5, true); S.flat(b); play(b, 3); S.hush(b);
	const t = run(b, 10);
	assert.ok(t < 3, `${t} s`); assert.ok(b.now === 0 && b.past.every(p => p === 0));
});
test("a line of nothing, or half a one, is none", () => {
	const b = S.brim();
	assert.equal(S.hear(b, line(0)), false);
	assert.equal(S.hear(b, "[1,2"), false);
	assert.equal(S.hear(b, "[1,2]"), false);
	assert.equal(b.goal, 0);
});
test("while a song plays it goes on by itself, and a small correction is no leap", () => {
	const b = S.brim(); S.place(b, 0.2, true); S.flat(b);
	let had = b.at; play(b, 5, 1 / 200, b => { assert.ok(b.at >= had && b.at - had < 0.001); had = b.at; });
	assert.ok(Math.abs(b.at - 0.225) < 0.004, `${b.at}`);
	S.place(b, 0.23); assert.equal(b.runs, false);
});
test("a seek flows there without a leap, hardly past it", () => {
	const b = S.brim(); S.place(b, 0.2, true); S.flat(b);
	assert.equal(S.place(b, 0.8), true);
	let had = 0.2, most = 0; while (S.step(b, 1 / 60)) { assert.ok(Math.abs(b.at - had) < 0.08); had = b.at; most = Math.max(most, b.at); }
	assert.ok(most < 0.82 && Math.abs(b.at - 0.8) < 0.002);
});
test("another song: it runs out before it comes in anew from the start", () => {
	const b = S.brim(); S.place(b, 0.7, true); S.flat(b); S.pour(b); S.place(b, 0.01);
	let empty = false, before = b.high;
	while (S.step(b, 1 / 60)) { if (b.high < 0.05) empty = true; if (!empty) assert.ok(b.at > 0.6 || b.high < before); before = b.high; }
	assert.ok(empty); assert.ok(b.at < 0.02 && b.high === 1);
});
test("slow frames change nothing", () => {
	const b = S.brim(); S.place(b, 0.6); run(b, 5, 0, 8);
	assert.ok(Math.abs(b.at - 0.6) < 0.002 && b.high === 1);
});
