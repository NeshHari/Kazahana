import { test } from "node:test";
import assert from "node:assert/strict";
import { evening, greeting, free, clear, height, light } from "../today/layout.mjs";

test("the evening begins with the sunset", () => {
	const winter = { rise: 7.05, set: 16.9, known: true }, summer = { rise: 5, set: 21.4, known: true },
		north = { rise: 11, set: 12.5, known: true }, none = { rise: 6.5, set: 18.5, known: false };
	assert.equal(greeting(17 + 55 / 60, winter), "Good evening");
	assert.equal(greeting(16.8, winter), "Good afternoon");
	assert.equal(free(17, winter), "The evening is yours");
	assert.equal(greeting(17.9, summer), "Good afternoon"); assert.equal(greeting(18, summer), "Good evening");
	assert.equal(greeting(13, north), "Good afternoon"); assert.equal(evening(north), 15);
	for (const sun of [none, undefined]) {
		assert.equal(greeting(16.9, sun), "Good afternoon");
		assert.equal(greeting(17, sun), "Good evening");
		assert.equal(free(16.9, sun), "The day is yours");
	}
	assert.equal(greeting(4, winter), "Good night");
	assert.equal(greeting(5, winter), "Good morning");
	assert.equal(greeting(12, winter), "Good afternoon");
	assert.equal(greeting(22, winter), "Good night");
});

test("the sun and the moon pass the texts at every hour of every day", () => {
	const words = [
		{ x: 18, y: 16, w: 190, h: 74 }, { x: 226, y: 12, w: 180, h: 28 }, { x: 422, y: 12, w: 280, h: 28 },
		{ x: 560, y: 64, w: 142, h: 26 }
	];
	for (const [rise, set] of [[4, 22], [5, 21.4], [6.5, 18.5], [7.05, 16.9], [11, 12.5], [0, 24], [12, 12]]) {
		const sun = { rise, set }, high = { true: clear(words, sun, 720, 146, true), false: clear(words, sun, 720, 146, false) };
		assert.ok(high.true > 36 && high.false > 24, `${rise} to ${set}: ${high.true} ${high.false}`);
		for (let h = 0; h < 24; h += 1 / 60) {
			const s = height(h, sun), r = s.day ? 16 : 13, x = 30 * h, y = 146 - s.up * high[s.day];
			for (const w of words) assert.ok(x + r < w.x || x - r > w.x + w.w || y - r > w.y + w.h, `${h}`);
		}
	}
});

test("the sun of a day in June may set after midnight, and that is still a sunset", () => {
	const north = light({ sunrise: "2026-06-21T02:55", sunset: "2026-06-22T00:03" }, true);
	assert.ok(north.known && north.rise < 3 && Math.abs(north.set - 24.05) < 0.001);
	assert.ok(height(23.9, north).day && !height(1, north).day);
	assert.deepEqual(light({ sunrise: "2026-06-21T00:00", sunset: "2026-06-21T00:00" }, true), { rise: 0, set: 24, known: false });
	assert.deepEqual(light({ sunrise: "2026-12-21T08:10", sunset: "2026-12-21T16:20" }, false), { rise: 8 + 10 / 60, set: 16 + 20 / 60, known: true });
});

test("the sun of a place in another time zone is not drawn on this clock", () => {
	const day = { sunrise: "2026-12-21T07:15", sunset: "2026-12-21T17:30" }, none = { rise: 6.5, set: 18.5, known: false };
	for (const zone of [0, 28800, 20700, -12600]) assert.deepEqual(light(day, true, zone, zone), { rise: 7.25, set: 17.5, known: true });
	for (const [there, here] of [[28800, 0], [20700, 19800], [-18000, 28800]]) assert.deepEqual(light(day, true, there, here), none);
	assert.deepEqual(light(null, false, undefined, 28800), none);
	assert.equal(greeting(17, light(day, true, 28800, 0)), "Good evening");
});
