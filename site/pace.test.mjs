// The site moves by time and not by frames, and draws less where a card is slow: node site/pace.test.mjs
import assert from "node:assert";
import { readFileSync } from "node:fs";
import test from "node:test";
import * as Water from "../seseragi/water.mjs";
import * as Uneri from "../seseragi/effects/uneri.mjs";

const read = f => readFileSync(new URL("look/" + f, import.meta.url), "utf8");
const part = (text, from, to) => text.slice(text.indexOf(from), text.indexOf(to));
const base = read("10-base.js"), glass = read("20-glass.js");

/** The clock, a spring and the measure of the card, on a screen that is only made of numbers. */
function site(hz, jitter = 0) {
	const beat = 1000 / hz, waiting = [];
	let now = 0, n = 0;
	const code = "const clamp = (x, a, b) => Math.max(a, Math.min(b, x)), coarse = new Set();"
		+ part(base, "// One clock.", "/** Some springs") + part(glass, "// How much this computer", "power.begin();")
			+ "return { clock, Spring, power };";
	const it = new Function("Water", "requestAnimationFrame", "sessionStorage", code)(
		Water, f => waiting.push(f), { getItem: () => null, setItem() {} }
	);
	/** One frame, `late` beats after the last. */
	it.frame = (late = 1) => { now += beat * late; n++; for (const f of waiting.splice(0)) f(now + jitter * beat * Math.sin(n * 2.3)); };
	return it;
}

test("the same way on every screen", () => {
	const way = (hz, feel, at) => {
		const s = site(hz, 0.05), spring = new s.Spring(0, feel);
		s.clock.begin();
		for (let i = 0; i < 10; i++) s.frame();
		spring.goal = 1; s.clock.add(spring);
		for (let i = 0; i < Math.round(at * hz); i++) s.frame();
		return spring.value;
	};
	let most = 0, end = 0;
	for (const feel of [...Object.keys(Water.FEELS), [2.8, 0], [2, 0.04], [0.3, 0.6]]) for (const at of [1 / 12, 1 / 4, 1 / 2, 6]) {
		const [a, b, c] = [60, 120, 144].map(hz => way(hz, feel, at)), far = Math.max(Math.abs(a - b), Math.abs(a - c));
		if (at === 6) end = Math.max(end, far); else most = Math.max(most, far);
	}
	console.log(`springs at 60, 120 and 144 Hz: at most ${(most * 100).toFixed(1)} % of the way apart while they move, ${end} at the end`);
	assert(most < 0.02 && end === 0);
});

test("a strand of bubbles and the ring too", () => {
	const strand = hz => {
		const f = Water.foam();
		f.count = 8;
		f.stands = -1;
		Water.foamIn(f, 900, 400, 120, 44, 410, -10, 80, 8);
		Water.foamThere(f);
		f.goal = 3;
		for (let i = 0; i < 0.4 * hz; i++) Water.foamStep(f, 1 / hz);
		return f.at;
	};
	const ring = hz => {
		const r = Uneri.ring();
		Uneri.hear(r, JSON.stringify([500, 800, 0, ...new Array(32).fill(600)]));
		for (let i = 0; i < 0.5 * hz; i++) Uneri.step(r, 1 / hz);
		return r.now[4];
	};
	for (const [name, f, tolerance] of [["strand", strand, 0.02], ["ring", ring, 0.02]]) {
		const [a, b, c] = [60, 120, 144].map(f);
		console.log(`${name}: ${a.toFixed(4)}, ${b.toFixed(4)}, ${c.toFixed(4)}`);
		assert(Math.abs(a - b) < tolerance && Math.abs(a - c) < tolerance);
	}
});

/** A card that needs `cost` seconds for a million dots; the picture has `size` million. */
function card(hz, cost, size, busy = 0, frames = 400) {
	const s = site(hz), shares = [];
	let late = 1;
	s.clock.add({ advance() {
		const dots = size * 1e6 * s.power.share ** 2;
		s.power.dots += dots;
		late = Math.max(1, Math.ceil((busy + cost * dots / 1e6) * hz - 0.01));
		shares.push(s.power.share);
		return true;
	} });
	for (let i = 0; i < frames; i++) s.frame(late);
	return {
		shares, end: s.power.share, frame: late / hz, changes: shares.filter((x, i) => i && x !== shares[i - 1]).length,
		last: shares.findLastIndex((x, i) => i && x !== shares[i - 1])
	};
}
test("a slow card gets fewer dots within some frames, and then nothing changes any more", () => {
	for (const hz of [60, 120, 144]) for (const [name, cost] of [["fast", 0.001], ["weak", 0.012], ["very weak", 0.03]]) {
		const r = card(hz, cost, 3);
		console.log(
			`${hz} Hz, ${name}: ${Math.round(r.end * 100)} % of the width, ${(r.frame * 1000).toFixed(0)} ms a frame, settled after ${Math.max(0, r.last)} frames`
		);
		assert(r.frame < 0.034 && r.last < 30, JSON.stringify([hz, name, r.frame, r.last]));
		assert(r.shares.every((x, i) => !i || x <= r.shares[i - 1]), "it went up again");
		if (name === "fast") assert.equal(r.end, 1);
	}
});
test("if fewer dots do not help, they come back and stay", () => {
	const r = card(60, 0.0005, 3, 0.03);
	assert.equal(r.end, 1); assert.equal(r.changes, 2);
});
test("one late frame changes nothing", () => {
	const s = site(60);
	s.clock.add({ advance() { s.power.dots += 1e6; return true; } });
	for (let i = 0; i < 100; i++) s.frame(i === 40 ? 12 : 1);
	assert.equal(s.power.share, 1);
});
