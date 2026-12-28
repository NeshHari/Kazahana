import { test } from "node:test";
import assert from "node:assert/strict";
import * as S from "../shelf.mjs";

const now = new Date(2026, 11, 23, 15, 4, 30).getTime(), MIN = 60000, HOUR = 60 * MIN, DAY = 24 * HOUR;

test("sizes and lengths in words", () => {
	for (
		const [n, w] of [
			[0, "0 B"], [999, "999 B"], [1000, "1 KB"], [340400, "340 KB"], [999600, "1.0 MB"], [1240000, "1.2 MB"], [48e6, "48 MB"],
			[2.5e9, "2.5 GB"]
		]
	) assert.equal(S.size(n), w);
	for (const [n, w] of [[0, "0:00"], [6.6, "0:07"], [59.6, "1:00"], [750, "12:30"], [3723, "1:02:03"]]) assert.equal(S.length(n), w);
});
test("how old it is, short and in full", () => {
	for (const [ago, short, full] of [
		[5000, "now", "Just now"], [5 * MIN, "5 min", "Today at 14:59"], [3 * HOUR, "3 h", "Today at 12:04"],
		[DAY, "yesterday", "Yesterday at 15:04"], [16 * HOUR, "yesterday", "Yesterday at 23:04"],
		[3 * DAY, "Sun", "Sunday at 15:04"], [19 * DAY, "4 Dec", "4 December at 15:04"], [400 * DAY, "2025", "18 November 2025 at 15:04"]]) {
		assert.equal(S.age(now - ago, now), short); assert.equal(S.when(now - ago, now), full);
	}
	assert.equal(S.age(now + 2 * HOUR, now), "now", "a clock that was wrong");
});
test("what is said of a file", () => {
	assert.deepEqual(
		S.facts({ kind: "recording", type: "video", when: now, seconds: 12, w: 1920, h: 1080, size: 3e6 }, now),
		["Just now", "0:12 long", "1920 × 1080", "3.0 MB"]
	);
	assert.deepEqual(
		S.facts({ kind: "download", type: "archive", ext: "zip", when: now - DAY, size: 3e6 }, now), ["Yesterday at 15:04", "3.0 MB", "ZIP"]
	);
	assert.deepEqual(S.facts({ kind: "download", type: "folder", items: 1, when: now, size: 0 }, now), ["Just now", "1 item"]);
	assert.deepEqual(S.facts({ coming: true, size: 0 }, now), ["On its way"]);
	assert.deepEqual(S.facts(null, now), []);
	assert.equal(S.title({ kind: "shot", name: "2026-12-23-15:04:05.png" }), "Screenshot");
	assert.equal(S.title({ kind: "download", name: "a.pdf" }), "a.pdf");
	assert.equal(S.uri("/home/x/A b #1%.png"), "file:///home/x/A%20b%20%231%25.png");
});
const items = [
	[1920, 1080], [600, 400], [0, 0], [300, 3000], [4000, 200], [800, 600], [1280, 800], [1000, 1000]
].map(([w, h]) => ({ w, h, type: "image" }));
const ends = (sums, i, at, swell = 1) => S.start(sums, i, at, swell)
	+ S.ratio(items[i]) * (S.SMALL + (S.LARGE - S.SMALL) * S.near(i, at) * swell);
test("nothing on the shelf overlaps or leaps, wherever it stands", () => {
	const sums = S.sums(items);
	let had = null;
	for (let at = -0.4; at <= items.length - 0.6; at += 0.01) {
		for (let i = 1; i < items.length; i++) assert.ok(S.start(sums, i, at, 1) - ends(sums, i - 1, at) >= S.GAP - 0.001, `${i} at ${at}`);
		const x = items.map((_, i) => S.start(sums, i, at, 1) + S.shift(sums, at, 1, 744));
		if (had) x.forEach((v, i) => assert.ok(Math.abs(v - had[i]) < 12, `${i} leaps ${v - had[i]} at ${at}`));
		had = x;
	}
});
test("what is looked at is always whole in sight, and there is no empty room at the ends", () => {
	const sums = S.sums(items);
	for (let at = 0; at < items.length; at++) {
		const by = S.shift(sums, at, 1, 744), a = S.start(sums, at, at, 1) + by, b = ends(sums, at, at) + by;
		assert.ok(a >= 0 && b <= 744, `${at}: ${a} to ${b}`);
		assert.ok(by <= 0);
	}
	assert.equal(S.shift(sums, 0, 1, 744), 0);
	const one = S.sums(items.slice(0, 1));
	assert.ok(S.shift(one, 0, 1, 744) > 100, "a single one stands in the middle");
	assert.equal(S.shift([0], 0, 1, 744), 0);
});
test("shapes", () => {
	assert.equal(S.ratio({ w: 300, h: 3000 }), 0.56);
	assert.equal(S.ratio({ w: 4000, h: 200 }), 1.9);
	assert.equal(S.ratio({ type: "pdf" }), 0.78);
	assert.deepEqual(S.fitted(1920, 1080, 744, 360), { w: 640, h: 360 });
	assert.deepEqual(S.fitted(100, 50, 744, 360), { w: 100, h: 50 });
	assert.deepEqual(S.within({ x: -50, y: 40, w: 400, h: 300 }, { x: 0, y: 0, w: 1600, h: 1000 }), { x: 0, y: 40, w: 350, h: 300 });
	assert.equal(S.within({ x: 1600, y: 0, w: 400, h: 300 }, { x: 0, y: 0, w: 1600, h: 1000 }), null);
});
test("a long name loses its middle, never its ending", () => {
	const room = n => t => t.length <= n;
	assert.equal(S.middle("short.pdf", room(9)), "short.pdf");
	assert.equal(S.middle("Photos from the garden.zip", room(15)), "Photos...en.zip");
	assert.equal(S.middle("Photos from the garden.zip", room(2)), "...");
});
