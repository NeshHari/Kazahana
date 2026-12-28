import test from "node:test";
import assert from "node:assert/strict";
import { wobble, wobbleFree, wobbleFreed, wobbleRim, wobbleRound, wobbleStep, wobbleStill } from "../water.mjs";
const go = (s, seconds, hand, hz = 120, each) => {
	for (let i = 0; i < Math.round(seconds * hz); i++) { wobbleStep(s, ...hand(i / hz), 1 / hz); each?.(s, (i + 1) / hz); }
	return s;
};
// How far its edge stands from the hand on the side the angle a points to, in halves of the ball.
const edge = (s, a) => s[0] * Math.cos(a) + s[1] * Math.sin(a) + wobbleRim(s, a);
const swells = list => {
	const all = [];
	for (let i = 1; i < list.length - 1; i++) if ((list[i] - list[i - 1]) * (list[i + 1] - list[i]) < 0) all.push(list[i]);
	return all;
};

test("wobble: at rest it is round, and nothing is to be drawn", () => {
	const s = go(wobble(), 0.2, () => [0, 0]);
	assert.ok(wobbleStill(s));
	for (let a = 0; a < 7; a += 0.3) assert.equal(edge(s, a), 1);
});
test("wobble: carried along, it is long behind the hand and full in front, on every way", () => {
	for (const speed of [400, 1500, 6000]) for (const way of [0, 0.8, 2, -2.5]) {
		const s = go(wobble(), 2, () => [speed * Math.cos(way), speed * Math.sin(way)]);
		const back = edge(s, way + Math.PI), front = edge(s, way), side = (edge(s, way + Math.PI / 2) + edge(s, way - Math.PI / 2)) / 2;
		assert.ok(back > 1.04 && back > front + 0.04 && side < 1, `${speed} ${way}: ${back} ${front} ${side}`);
		// No plain ellipse: about its own middle too, it is fuller before it than behind.
		assert.ok(wobbleRim(s, way + 0.9) > wobbleRim(s, way + Math.PI - 0.9), "fuller in front");
	}
});
test("wobble: where the hand stops it swings on a little, once or twice, and rests", () => {
	const s = go(wobble(), 1.5, () => [2000, 0]), seen = [];
	go(s, 3, () => [0, 0], 120, s => seen.push(edge(s, 0) - 1));
	const all = swells(seen).filter(x => Math.abs(x) > 0.008);
	assert.ok(all.length >= 1 && all.length <= 3, `${all}`);
	assert.ok(all[0] > 0.03 && all[0] < 0.12, `on by ${all[0]}`);
	for (let i = 1; i < all.length; i++) assert.ok(Math.abs(all[i]) < 0.55 * Math.abs(all[i - 1]), `${all}`);
	assert.ok(wobbleStill(s));
});
test("wobble: it is over a second and a half after the hand has stopped", () => {
	for (const speed of [300, 2000, 9000]) {
		const s = go(wobble(), 1, () => [speed, -speed]);
		go(s, 1.5, () => [0, 0]);
		assert.ok(wobbleStill(s), `${speed}: ${s}`);
	}
});
test("wobble: a turn rolls it round, by the shortest way and without a leap", () => {
	const s = go(wobble(), 1.5, () => [1500, 0]); let before = [...s], angles = [];
	go(s, 0.8, () => [0, 1500], 120, s => {
		for (let i = 0; i < 6; i++) assert.ok(Math.abs(s[i] - before[i]) < 0.03, `${i} leaps by ${s[i] - before[i]}`);
		before = [...s]; angles.push(Math.atan2(-s[1], -s[0]));
	});
	assert.ok(
		Math.abs(angles[0]) < 0.1 && Math.abs(angles.at(-1) - Math.PI / 2) < 0.2 && angles.every(a => a > -0.1 && a < 2), `${angles.at(-1)}`
	);
});
test("wobble: however wildly it is shaken, it stays within bounds and all of a piece", () => {
	for (const speed of [2000, 1e4, 1e6]) for (const hz of [0.7, 1.2, 1.8, 2.5, 4, 8]) go(wobble(), 6, t => [Math.sign(Math.cos(t * hz * 6.283)) * speed, Math.sin(t * hz * 9) * speed], 120, s => {
		assert.ok(Math.hypot(s[0], s[1]) < 0.32, `sway ${Math.hypot(s[0], s[1])}`);
		for (let a = 0; a < 6.3; a += 0.35) { const r = wobbleRim(s, a); assert.ok(r > 0.7 && r < 1.3, `rim ${r}`); }
	});
});
test("wobble: a quick tremble of the hand hardly moves it", () => {
	const s = wobble(); let most = 0;
	go(s, 3, t => [900 * Math.sin(t * 6.283 * 12), 0], 120, s => { most = Math.max(most, Math.hypot(s[0], s[1])); });
	assert.ok(most < 0.02, `${most}`);
});
test("wobble: it is the same at every frame rate", () => {
	const hand = t => t < 0.5 ? [1800, 200] : t < 0.8 ? [0, -1500] : [0, 0];
	const a = go(wobble(), 1.1, hand, 240);
	for (const hz of [60, 90, 144 / 1.44]) {
		const b = go(wobble(), 1.1, hand, hz);
		for (let i = 0; i < 6; i++) assert.ok(Math.abs(a[i] - b[i]) < 0.012, `${hz}: ${i} ${a[i]} ${b[i]}`);
	}
});
test("wobble: let go it keeps its shape and only gets round, whenever that is", () => {
	for (let when = 0.05; when < 2; when += 0.07) {
		const s = go(wobble(), when, t => t < 0.6 ? [2500, 400] : t < 0.9 ? [-900, 1800] : [0, 0]), had = s.slice(0, 6);
		wobbleFree(s); assert.deepEqual(s.slice(0, 6), had);
		let last = had;
		for (let i = 0; i < 120; i++) {
			wobbleFreed(s, 1 / 120);
			for (let k = 0; k < 6; k++)
				assert.ok(Math.abs(s[k]) <= Math.abs(last[k]) + 1e-12 && s[k] * last[k] >= 0, `${when}: ${k} from ${last[k]} to ${s[k]}`);
			last = s.slice(0, 6);
		}
		assert.ok(wobbleStill(s));
	}
});
test("wobble: round is round", () => { const s = go(wobble(), 0.3, () => [900, 0]); wobbleRound(s); assert.deepEqual(s, wobble()); });
