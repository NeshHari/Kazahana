import test from "node:test";
import assert from "node:assert/strict";
import {
	watch, count, judge, forget, roomy, heard, chance, may, scarce, soon, opened, likely, known, part, stale, rests, begins, starting,
	FRESH, SEEN, START
} from "../yutori.mjs";

const move = (w, now, ms, n = 20) => { for (let i = 0; i <= n; i++) count(w, ms / 1000); return judge(w, now); };

test("a machine that keeps up never hears of it, nor from one long wait", () => {
	const w = watch();
	for (let i = 0; i < 50; i++) { count(w, 0.4); count(w, 0.3); assert.equal(move(w, i * 1000, 16.7), 0); }
	for (let i = 0; i < 50; i++) assert.equal(move(w, i * 1000, 6.9), 0);
});
test("a screen with 30 pictures a second is not late, a machine that can do more is", () => {
	const w = watch();
	for (let i = 0; i < 20; i++) assert.equal(move(w, i, 33.4), 0);
	move(w, 21, 16.7);
	assert.deepEqual([22, 23, 24].map(t => move(w, t, 33.4)), [0, 0, 1]);
});
test("three late movements in a row are a step, two and a good one are none", () => {
	const w = watch();
	assert.deepEqual([60, 60, 16, 60, 60, 60].map((ms, t) => move(w, t, ms)), [0, 0, 0, 0, 0, 1]);
});
test("the slowest, with two pictures in a movement, is seen as well, and what was forgotten is not", () => {
	const w = watch(); let t = 0;
	while (move(w, t, 220, 2) === 0) assert.ok(++t < 10);
	const x = watch();
	for (let i = 0; i < 9; i++) { for (let k = 0; k < 9; k++) count(x, 0.2); forget(x); assert.equal(judge(x, i), 0); }
});
test("it comes back after a calm time, and later each time that was too soon", () => {
	const w = watch(); let now = 1000;
	const down = () => { for (let i = 0; i < 9; i++) if (move(w, now += 100, 60) > 0) return; assert.fail("no step"); };
	const back = () => {
		const from = now;
		while (now - from < 2 * SEEN.longest) if (move(w, now += 5000, 16) === 0) return now - from;
		assert.fail("never back");
	};
	down(); const first = back(); assert.ok(first > SEEN.wait && first < 2 * SEEN.wait);
	down(); const second = back(); assert.ok(second > 3 * SEEN.wait);
	// Late again long after it came back: no reason to wait longer before the next try.
	for (let i = 0; i < 100; i++) move(w, now += 5000, 16);
	const wait = w.wait; down(); assert.equal(w.wait, wait);
	for (let i = 0; i < 9; i++) move(w, now += 100, 60);
	assert.equal(w.step, SEEN.steps, "and never further than the last step");
});
test("it is drawn ahead with 15 percent of the memory free, or 1.5 GB of a large one, and not where nobody knows", () => {
	const of = (kB, all = 8000000) => `MemTotal:        ${all} kB\nMemFree:         7000000 kB\nMemAvailable:   ${kB} kB\nBuffers:         1 kB\n`;
	assert.deepEqual([1200000, 9000000, 1199999, 400000, 0].map(kB => roomy(of(kB))), [true, true, false, false, false]);
	assert.deepEqual([1572864, 1572863].map(kB => roomy(of(kB, 32000000))), [true, false]);
	assert.deepEqual(
		[1000000, 500000].map(kB => roomy(of(kB, 4000000))), [true, false], "a small machine with a gigabyte free is not short"
	);
	assert.deepEqual(["", undefined, "MemTotal: 8123456 kB\nMemFree: 7000000 kB"].map(roomy), [false, false, false]);
});

const say = (room, work = "free", full = false) => ({ room, work, full });

test("Watari's word is taken as it is, and anything else is no word", () => {
	assert.deepEqual(heard('{"full":false,"power":"battery","room":"tight","why":"x","work":"little"}\n'), say("tight", "little"));
	assert.deepEqual(heard('{"room":"ample","work":"none","full":true}'), say("ample", "none", true));
	for (
		const t of [
			"", undefined, "{", "null", "[]", "3", '{"room":"plenty","work":"free"}', '{"room":"ample"}', '{"room":"ample","work":"much"}'
		]
	) assert.equal(heard(t), null, String(t));
});
const names = ["today", "music", "control", "settings", "glass", "shade", "bubbles", "scenes"],
	made = (said, by = () => 0) => names.filter(n => may(n, said, by));
test("without Watari's word, and with ample or the usual room, all is made", () => {
	for (const s of [null, say("ample"), say("usual")]) assert.deepEqual(made(s), names);
});
test("none, no work to spare, or a film over the whole screen: nothing is made", () => {
	for (const s of [say("none"), say("tight", "none"), say("ample", "none"), say("ample", "free", true)])
		assert.deepEqual(made(s, () => 1), []);
});
test("tight: what is opened often, and nothing large; what keeps no memory as with room", () => {
	const by = n => n === "music" || n === "wallpapers" ? 0.6 : 0;
	assert.deepEqual(made(say("tight"), by), ["music", "glass", "shade"]);
	assert.deepEqual(made(say("tight", "little"), by), ["music", "glass", "shade"]);
	assert.ok(may("settings", say("tight"), by, true));
	assert.ok(!may("settings", say("tight", "little"), by, true));
	assert.ok(!may("settings", say("none"), by, true));
	assert.deepEqual(["ample", "usual", "tight", "none"].map(r => scarce(say(r))), [false, false, true, true]);
	assert.equal(scarce(null), false);
	assert.deepEqual([null, say("none", "none"), say("ample", "free", true)].map(soon), [true, true, false]);
});
test("as long as nobody is known, what most people open is likely, and soon only what this one does", () => {
	const at = (all, n) => likely(all, n, noon, known(all, noon)) >= 0.25; let h = {};
	assert.deepEqual(["today", "control", "calendar", "links"].map(n => at(h, n)), [true, true, true, false]);
	for (let i = 0; i < 9; i++) h = opened(h, "links", noon);
	assert.deepEqual(["today", "links"].map(n => at(h, n)), [false, true]); assert.equal(known(null, noon), 0);
});
test("little work: only what is likely, and what every panel needs", () => {
	assert.deepEqual(made(say("ample", "little"), n => n === "music" ? 0.6 : 0), ["music", "glass", "shade"]);
	assert.deepEqual(made(say("usual", "little"), n => n === "wallpapers" ? 0.6 : 0), ["glass", "shade", "bubbles", "scenes"]);
	assert.deepEqual(
		made(say("usual", "little"), n => likely(opened({}, "music", noon), n, noon)), ["music", "glass", "shade"], "once is enough"
	);
	assert.equal(chance("scenes", n => n === "wallpapers" ? 0.6 : 0), 0.6);
});

test("what the widgets show is asked for ahead: the next one first, then round about, and nothing twice", () => {
	const row = ["a", "b", "c", "d", "e", "f", "g"], all = (said, way = 1, likely = () => 0, asked = {}, now = 1e6) => {
		const out = []; for (let w; (w = stale(row, 0, way, asked, now, said, likely)); asked[w] = now) out.push(w); return out; };
	assert.deepEqual(all(null), ["b", "g", "c", "f", "d", "e"]); assert.deepEqual(all(say("ample"), -1), ["g", "b", "f", "c", "e", "d"]);
	assert.deepEqual(all(say("usual", "little")), ["b"], "on battery the next one alone");
	assert.deepEqual(all(say("usual", "little"), 1, n => n === "e" ? 0.6 : 0), ["b", "e"]);
	assert.deepEqual(all(say("tight")), ["b"], "and where memory is short");
	for (const s of [say("none"), say("ample", "none"), say("ample", "free", true)]) assert.deepEqual(all(s, 1, () => 1), []);
	const asked = {}; all(null, 1, () => 0, asked);
	assert.deepEqual(all(null, 1, () => 0, asked, 1e6 + FRESH.near), ["b", "g", "c"], "those beside it more often");
	assert.deepEqual(all(null, 1, () => 0, asked, 1e6 + FRESH.far).length, 6);
	assert.equal(stale(["a"], 0, 1, {}, 0, null, () => 1), "");
	assert.equal(stale(["a", "", "c"], 0, 1, {}, 0, null, () => 1), "c", "one that is not made is not asked");
});

const DAY = 864e5, noon = new Date(2026, 11, 7, 13).getTime();
test("habits: newer counts more, and so does the same time of the day", () => {
	let h = {};
	for (let d = 0; d < 7; d++) { h = opened(h, "music", noon + d * DAY + 7 * 36e5); h = opened(h, "weather", noon + d * DAY + 18 * 36e5); }
	const evening = noon + 7 * DAY + 7 * 36e5, morning = noon + 7 * DAY + 18 * 36e5;
	assert.ok(likely(h, "music", evening) > likely(h, "weather", evening));
	assert.ok(likely(h, "weather", morning) > likely(h, "music", morning));
	const now = likely(h, "music", evening); assert.ok(now > 0.5 && now < 1); assert.ok(likely(h, "music", evening + 28 * DAY) < now / 3);
	assert.equal(likely(h, "never", evening), 0); assert.equal(likely(undefined, "music", evening), 0);
});
test("habits stay small, hold names and numbers alone, and bear a broken file and a clock set back", () => {
	let h = {}; for (let i = 0; i < 300; i++) h = opened(h, "n" + i, noon + i * 1000);
	assert.equal(Object.keys(h).length, 60); assert.ok(h.n299 && JSON.stringify(h).length < 4000);
	for (const o of Object.values(h)) {
		assert.deepEqual(Object.keys(o), ["at", "n"]);
		assert.ok(o.n.length === 4 && o.n.every(Number.isFinite));
	}
	assert.deepEqual(Object.keys(opened(h, "music", noon + 365 * DAY)), ["music"], "what has faded goes");
	assert.ok(Number.isFinite(likely({ music: { at: "x", n: "?" } }, "music", noon)));
	assert.equal(opened({ music: null }, "music", noon).music.n[part(noon)], 1);
	h = opened({}, "music", noon + 30 * DAY); assert.ok(likely(h, "music", noon) <= 1 / 3 + 1e-9);
});

test("the start: it begins once all has been at rest for a moment, and in any case after a while", () => {
	const all = { landed: true, painted: true, arrived: true, moving: false };
	for (const k of ["landed", "painted", "arrived"]) assert.equal(rests(100, { ...all, [k]: false }, 200), -1, k);
	assert.equal(rests(100, { ...all, moving: true }, 200), -1, "what moves again starts it anew");
	assert.equal(rests(-1, all, 200), 200); assert.equal(rests(200, all, 400), 200);
	assert.ok(!begins(-1, 5000));
	assert.ok(!begins(200, 200 + START.still - 1));
	assert.ok(begins(200, 200 + START.still));
	assert.ok(begins(-1, START.most));
});
test("the start: nothing is given back but where no memory is left, and what is likely is made on a busy machine too", () => {
	assert.deepEqual(["ample", "usual", "tight", "none"].map(r => scarce(say(r), true)), [false, false, false, true]);
	assert.deepEqual(made(starting(say("usual", "none")), n => n === "music" ? 0.6 : 0), ["music", "glass", "shade"]);
	assert.deepEqual(made(starting(say("none", "none")), () => 1), []);
	assert.deepEqual(made(starting(say("ample", "none", true)), () => 1), []);
	for (const s of [null, say("ample"), say("usual", "little")]) assert.equal(starting(s), s);
});
