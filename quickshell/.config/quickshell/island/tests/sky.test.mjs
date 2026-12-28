import { test } from "node:test";
import assert from "node:assert/strict";
import * as Sky from "../sky.mjs";

const start = Date.UTC(2026, 11, 22), HOUR = 3600000;
// Nine even days in a place an hour ahead; "more" changes columns.
function made(more = {}, now = {}) {
	const n = 216, col = f => Array.from({ length: n }, (_, i) => f(i));
	return Object.assign({
		time: "2026-12-22T13:30", offset: 3600, temperature: 9, feels: 7, wind: 15, code: 1, night: false, yesterday: { high: 5, low: 1 },
		days: Array.from(
			{ length: 9 },
			(_, i) => ({
				date: `2026-12-${22 + i}`, code: 3, high: 9 + i, low: 3, sunrise: `2026-12-${22 + i}T08:00`,
				sunset: `2026-12-${22 + i}T16:00`
			})
		),
		hours: Object.assign({
			start: "2026-12-22T00:00", temperature: col(i => 5 + i % 24 / 4), code: col(() => 3), rain: col(() => 0),
			amount: col(() => 0), wind: col(() => 10),
			gusts: col(() => 20), day: col(i => i % 24 >= 8 && i % 24 < 16 ? 1 : 0), uv: col(() => 1)
		}, more) }, now);
}
const at = (h, m = 0) => start + (h - 1) * HOUR + m * 60000;
const from = (i, value, rest = 0) => Array.from({ length: 216 }, (_, k) => k >= i[0] && k < i[1] ? value : rest);

test("every weather code has a symbol and words", () => {
	for (const c of [0, 1, 2, 3, 45, 48, 51, 53, 55, 56, 57, 61, 63, 65, 66, 67, 71, 73, 75, 77, 80, 81, 82, 85, 86, 95, 96, 99]) for (const night of [true, false]) {
		const l = Sky.look(c, night);
		assert.ok(l.symbol && l.words && l.words !== "Cloudy" && l.cover >= 0 && l.cover <= 1, String(c));
	}
	assert.equal(Sky.look(0, true).symbol, "bedtime");
});
test("rain is said with its hour", () => {
	assert.equal(Sky.say(made({ code: from([15, 18], 61, 3), amount: from([15, 18], 1) }), at(13))[0], "Rain from 15:00");
	assert.equal(Sky.say(made({ code: from([10, 17], 61, 3), amount: from([10, 17], 1) }), at(13))[0], "Rain until 17:00");
	assert.equal(Sky.say(made({ code: from([32, 40], 73, 3), amount: from([32, 40], 1) }), at(13))[0], "Snow from 08:00 tomorrow");
	assert.equal(Sky.say(made({ code: from([10, 24], 61, 3), amount: from([10, 24], 1) }), at(13))[0], "Rain until midnight");
	assert.equal(Sky.say(made(), at(13))[0], "Dry for the next 24 hours");
	assert.equal(
		Sky.say(made({ code: from([14, 15], 61, 3), rain: from([14, 15], 20) }), at(13))[0], "Rain unlikely, at most 20%",
		"a chance of one in five is not rain, and not dry either"
	);
	assert.equal(Sky.say(made({ rain: from([17, 19], 45) }), at(13))[0], "Rain possible around 17:00");
	assert.equal(Sky.say(made({}, { code: 61 }), at(13, 40))[0], "Rain until 14:00", "it rains, though this hour was forecast dry");
});
test("today is what is left of it, so that its rain and the words agree", () => {
	const w = made({ code: from([6, 11], 63, 1), amount: from([6, 11], 2), rain: from([6, 11], 100) });
	Object.assign(w.days[0], { rain: 100, code: 63 }); Object.assign(w.days[1], { rain: 70, code: 61 });
	const early = Sky.days(w, at(8)), late = Sky.days(w, at(13));
	assert.deepEqual([early[0].rain, early[0].code, Sky.say(w, at(8))[0]], [100, 63, "Rain until 11:00"]);
	assert.deepEqual([late[0].rain, late[0].code, Sky.say(w, at(13))[0]], [0, 1, "Dry for the next 24 hours"]);
	assert.deepEqual([late[1].rain, late[1].code], [70, 61], "tomorrow is the whole day");
	assert.equal(w.days[0].rain, 100, "the forecast itself is not changed");
	// Whatever hour it is: never "dry" where today shows rain.
	for (let h = 0; h < 24; h++) if (Sky.days(w, at(h))[0].rain >= 5) assert.doesNotMatch(Sky.say(w, at(h))[0], /Dry/, String(h));
});
test("today beside yesterday, and in the evening tomorrow", () => {
	assert.ok(Sky.say(made(), at(13)).includes("Warmer than yesterday"));
	assert.ok(Sky.say(made({}, { yesterday: { high: 18, low: 3 } }), at(13)).includes("Much colder than yesterday"));
	assert.ok(Sky.say(made(), at(20)).includes("Tomorrow about as warm as today"));
	assert.ok(
		!Sky.say(made(), at(13) + 24 * HOUR).some(s => /yesterday/.test(s)), "an answer from the day before says nothing of yesterday"
	);
	assert.ok(Sky.say(made({ gusts: from([15, 16], 80, 10) }), at(13)).includes("Gusts of 80 km/h around 15:00"));
	assert.ok(Sky.say(made({ gusts: from([15, 16], 80, 10) }), at(13), true).includes("Gusts of 50 mph around 15:00"));
	assert.ok(Sky.say(made({ temperature: from([22, 30], -2, 4) }), at(13)).includes("Frost from 22:00"));
	assert.ok(Sky.say(made({ uv: from([9, 16], 7) }), at(13)).includes("Strong sun until 16:00"));
});
test("the hour there, whatever the hour is here", () => {
	assert.equal(Sky.present(made(), at(13, 40)).i, 13);
	assert.equal(Sky.present(made(), at(13, 40)).temperature, 9, "the reading, while it is new");
	assert.equal(Sky.present(made(), at(20)).temperature, 10, "the forecast's hour, after");
	assert.equal(Sky.present(made(), at(24 * 12)).known, false, "nothing is known of so late");
	assert.equal(
		Sky.present({ temperature: 20, feels: 20, wind: 32, code: 1, night: false, days: [], time: "" }, at(1)).words, "Mostly clear",
		"an answer without hours"
	);
	assert.equal(Sky.present(null, 0), null);
});
test("days that are over are gone", () => {
	assert.equal(Sky.days(made(), at(13)).length, 7);
	assert.equal(Sky.days(made(), at(13 + 48))[0].date, "2026-12-24"); assert.equal(Sky.days(made(), at(13 + 48)).length, 7);
	assert.equal(Sky.hours(made(), 210, 24).length, 6);
});
test("the sun and the moon on their way", () => {
	const w = made();
	assert.deepEqual([Sky.above(w, 12).day, Sky.above(w, 12).part, Sky.above(w, 12).light], [true, 0.5, 1]);
	assert.deepEqual([Sky.above(w, 24).day, Sky.above(w, 24).part, Sky.above(w, 24).light], [false, 0.5, 0]);
	assert.deepEqual([Sky.above(w, 0).day, Sky.above(w, 0).part], [false, 0.5], "the night before the first day");
	assert.ok(Math.abs(Sky.above(w, 8).light - 0.5) < 1e-9);
	for (let i = 0; i < 215; i += 0.25) {
		const a = Sky.above(w, i);
		assert.ok(a.part >= 0 && a.part <= 1 && a.light >= 0 && a.light <= 1, String(i));
	}
	const north = made({ day: from([0, 216], 0) }); for (const d of north.days) d.sunrise = d.sunset = d.date + "T00:00";
	assert.deepEqual([Sky.above(north, 12).day, Sky.above(north, 12).light], [false, 0], "a day the sun does not rise");
});
test("the moon", () => {
	assert.equal(Sky.moon(Date.UTC(2024, 0, 25, 17, 54)).words, "Full moon");
	assert.equal(Sky.moon(Date.UTC(2024, 3, 8, 18, 21)).words, "New moon");
});
test("words for numbers", () => {
	assert.equal(Sky.compass(350), "north");
	assert.equal(Sky.compass(225), "south-west");
	assert.equal(Sky.compass(null), "");
	assert.equal(Sky.air(20)[0], "Good");
	assert.equal(Sky.ultraviolet(6)[0], "High");
	assert.equal(Sky.ago(30000), "1 min ago");
	assert.equal(Sky.ago(HOUR), "1 hour ago");
	assert.equal(Sky.ago(HOUR * 72), "3 days ago");
	assert.equal(Sky.key({ lat: 35.0211, lon: 135.7538 }), "35.02,135.75");
	assert.equal(Sky.clock(Sky.read("2026-12-22T07:05")), "07:05"); assert.ok(isNaN(Sky.read("")));
	assert.equal(Sky.whole({ days: [] }), false);
});
test("the far north in June, where the sun sets after midnight or not at all", () => {
	const w = made(), night = n => w.days[n];
	w.days.forEach((d, i) => { d.sunrise = d.date + "T01:30"; d.sunset = (w.days[i + 1]?.date ?? "2099-01-01") + "T00:40"; });
	w.days.at(-1).sunset = w.days.at(-1).date + "T23:59";
	const at = h => { const a = Sky.above(w, h); return [a.day, a.part >= 0 && a.part <= 1]; };
	for (const h of [24.25, 48.5, 0.25]) assert.deepEqual(at(h), [true, true], "the sun is still up at " + h);
	for (const h of [25, 49.25, 1]) assert.deepEqual(at(h), [false, true], "a short night at " + h);
	assert.ok(Sky.above(w, 24.25).part > 0.95 && Sky.above(w, 24.25).set === Sky.read(night(1).date + "T00:40"));
	// From one minute to the next there is no jump in how light it is.
	for (let h = 0; h < 120; h += 1 / 60)
		assert.ok(Math.abs(Sky.above(w, h + 1 / 60).light - Sky.above(w, h).light) < 0.05, "a jump at " + h);
	const june = made({ day: from([0, 216], 1) });
	june.days.forEach(d => { d.sunrise = d.sunset = d.date + "T00:00"; });
	for (let h = 0; h < 200; h += 0.5) {
		const a = Sky.above(june, h);
		assert.deepEqual([a.day, a.light], [true, 1], "a day the sun does not set, at " + h);
	}
});
