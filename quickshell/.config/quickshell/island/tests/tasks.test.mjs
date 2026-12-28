import test from "node:test";
import assert from "node:assert/strict";
import * as T from "../tasks.mjs";
import * as Words from "../words.mjs";

// A Wednesday, a quarter past two.
const now = new Date(2026, 11, 23, 14, 15), today = Words.dayOf(now), d = (y, m, n) => Words.day(y, m, n);
const got = s => {
	const r = T.read(s, now);
	return r && [
		r.name, r.day === null ? null : r.day - today, r.time === null ? null : Words.clock(r.time),
		(r.some ? "some " : "") + (r.important ? "!" : ""), r.rule
	];
};
const is = (s, name, day = null, time = null, more = "", rule = "") => assert.deepEqual(got(s), [name, day, time, more, rule], s);

test("a to-do in plain words", () => {
	is("Buy milk", "Buy milk");
	is("Call the bank tomorrow 10:00 !", "Call the bank", 1, "10:00", "!");
	is("tomorrow call the bank at 10", "call the bank", 1, "10:00");
	is("Water the plants on Friday", "Water the plants", 2);
	is("Pay the rent by Friday", "Pay the rent", 2);
	is("Tax papers due 5 March", "Tax papers", d(2027, 3, 5) - today);
	is("Send it by 17:00", "Send it", 0, "17:00");
	is("Send it by 5 tomorrow", "Send it", 1, "17:00");
	is("Hand it in until Monday", "Hand it in", 5);
	is("Lunch 12:00", "Lunch", 1, "12:00");
	is("Learn to sail some day", "Learn to sail", null, null, "some ");
	is("someday: paint the fence!", "paint the fence", null, null, "some !");
	is("! Fix the roof", "Fix the roof", null, null, "!");
	is("Tea in 20 min", "Tea", 0, "14:35");
});
test("what is no day or time stays", () => {
	is("Read for 30 min tomorrow", "Read for 30 min", 1);
	is("Read until page 40 tomorrow", "Read until page 40", 1);
	is("Look at the garden", "Look at the garden");
	is("Meet Tom at Luigi's tomorrow 19:30", "Meet Tom at Luigi's", 1, "19:30");
	is("Stand by the door", "Stand by the door");
	is("Order 12 chairs by 10 people", "Order 12 chairs by 10 people");
	is("Buy sun cream", "Buy sun cream");
	is('Watch "Tomorrow at 10:00" on Friday', "Watch Tomorrow at 10:00", 2);
	is("tomorrow", "tomorrow");
	is("Müll rausbringen tomorrow", "Müll rausbringen", 1);
	is("明日の準備", "明日の準備");
	assert.equal(got("   "), null); assert.equal(got("!"), null); assert.equal(got('""'), null);
});
test("repeating tasks", () => {
	is("Take out the bins every Monday", "Take out the bins", 5, null, "", "FREQ=WEEKLY;BYDAY=MO");
	is("Stretch every day 7:00", "Stretch", 1, "07:00", "", "FREQ=DAILY");
	is("Back up every month", "Back up", 0, null, "", "FREQ=MONTHLY;BYMONTHDAY=23");
	const after = (rule, day, from = today) => {
		const n = T.following({ rule, day }, from);
		return n && Words.iso(n.day) + (n.rule !== rule ? " " + n.rule : "");
	};
	assert.equal(after("FREQ=WEEKLY;BYDAY=MO", d(2026, 12, 21)), "2026-12-28");
	assert.equal(after("FREQ=WEEKLY;BYDAY=MO", d(2026, 12, 28)), "2027-01-04");
	assert.equal(after("FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,FR", d(2026, 12, 21)), "2026-12-25");
	assert.equal(after("FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,FR", d(2026, 12, 25)), "2027-01-04");
	assert.equal(after("FREQ=DAILY", d(2026, 12, 1)), "2026-12-24");
	assert.equal(after("FREQ=MONTHLY;BYMONTHDAY=31", d(2027, 1, 31)), "2027-02-28");
	assert.equal(after("FREQ=MONTHLY;BYMONTHDAY=31", d(2027, 2, 28)), "2027-03-31");
	assert.equal(after("FREQ=MONTHLY;BYDAY=-1FR", d(2026, 12, 25)), "2027-01-29");
	assert.equal(after("FREQ=YEARLY", d(2026, 12, 23)), "2027-12-23");
	assert.equal(after("FREQ=DAILY;COUNT=3", today), "2026-12-24 FREQ=DAILY;COUNT=2");
	assert.equal(after("FREQ=DAILY;COUNT=1", today), null);
	assert.equal(after("FREQ=DAILY;UNTIL=20261223", today), null);
	assert.equal(T.following({ day: today }, today), null);
});
test("written out, it reads back as the same", () => {
	for (const s of [
		"Buy milk", "Call the bank tomorrow 10:00 !", "Tax papers due 5 March", "Learn to sail some day", "Take out the bins every Monday",
		"Stretch every other day 7:00", "Back up every month",
		'Watch "Tomorrow at 10:00" on Friday', '"Buy milk tomorrow"', "Read for 30 min tomorrow", "Pay 3 January 2029", '"Really!"', "Lunch at Luigi's 12:00", "Look at the garden"]) {
		const t = T.read(s, now);
		assert.deepEqual(T.read(T.say(t, now), now), t, s + " -> " + T.say(t, now));
	}
	const old = { name: "Late", day: today - 60, time: null, some: false, important: false, rule: "" };
	assert.deepEqual(T.read(T.say(old, now), now), old);
	assert.equal(T.say({ name: "Buy milk", done: false }, now), "Buy milk");
});
test("days in a word", () => {
	const w = n => T.dayWord(today + n, today);
	assert.deepEqual(
		[0, 1, -1, 2, 6, 7, -3, 40].map(w), ["Today", "Tomorrow", "Yesterday", "Friday", "Tuesday", "30 Dec", "Since Sunday", "1 Feb"]
	);
	assert.deepEqual(
		T.understood(T.read("Bins every Monday 7:00 !", now), now).map(p => p.text), ["Monday", "07:00", "Every Monday", "Important"]
	);
});
test("groups, their order, and moving about", () => {
	const all = [
		{ id: "a", name: "a", done: false }, { id: "b", name: "b", done: false, day: today + 3 }, { id: "c", name: "c", done: true, at: 5 },
		{ id: "d", name: "d", done: false, day: today - 2 },
		{ id: "e", name: "e", done: false, day: today + 1, time: 600 }, { id: "f", name: "f", done: false, some: true },
		{ id: "g", name: "g", done: true, at: 9 }, { id: "h", name: "h", done: false, day: today + 3 }];
	const shape = l => T.groups(l, today).map(g => g.name + ":" + g.list.map(t => t.id).join("")).join(" ");
	assert.equal(shape(all), "today:ad coming:ebh some:f done:gc");
	assert.equal(shape(T.moved(all, "d", -1, today)), "today:da coming:ebh some:f done:gc");
	assert.equal(shape(T.moved(all, "h", -1, today)), "today:ad coming:ehb some:f done:gc");
	assert.equal(T.moved(all, "b", -1, today), all);
	assert.equal(T.moved(all, "a", -1, today), all);
	assert.equal(T.groups(all, today, 1)[3].list.length, 1); assert.equal(T.groups(all, today, 1)[3].count, 2);
	const way = []; let t = { day: today - 4, time: 600 };
	for (let s; (s = T.slid(t, 1, today)); t = Object.assign({}, t, s)) way.push(s.some ? "some" : s.day - today);
	assert.deepEqual(way, [0, 1, 7, "some"]); assert.equal(t.time, null);
	assert.deepEqual(T.slid(t, -1, today), { day: today + 7, some: false });
	assert.equal(T.slid({ day: today + 7, rule: "FREQ=DAILY" }, 1, today), null);
	assert.equal(T.slid({}, -1, today), null);
});
test("carried to another place", () => {
	const all = [
		{ id: "a", done: false }, { id: "b", done: false }, { id: "c", done: false, day: today + 1 },
		{ id: "d", done: false, day: today + 5, time: 600 }, { id: "e", done: false, some: true },
		{ id: "r", done: false, rule: "FREQ=DAILY" }, { id: "z", done: true, at: 1 }
	];
	const shape = l => T.groups(l, today).map(g => g.name + ":" + g.list.map(t => t.id).join("")).join(" "),
		one = (l, id) => l.find(t => t.id === id);
	assert.equal(shape(all), "today:abr coming:cd some:e done:z");
	assert.equal(shape(T.dropped(all, "b", "today", 0, today)), "today:bar coming:cd some:e done:z");
	assert.equal(shape(T.dropped(all, "a", "today", 2, today)), "today:bra coming:cd some:e done:z");
	assert.equal(T.dropped(all, "a", "today", 0, today), all);
	let l = T.dropped(all, "a", "coming", 1, today);
	assert.equal(shape(l), "today:br coming:cad some:e done:z"); assert.equal(one(l, "a").day, today + 1);
	l = T.dropped(all, "a", "coming", 0, today);
	assert.equal(one(l, "a").day, today + 1);
	assert.equal(shape(l), "today:br coming:acd some:e done:z");
	l = T.dropped(all, "d", "today", 1, today);
	assert.deepEqual([one(l, "d").day, one(l, "d").time], [today, 600]);
	assert.equal(shape(l), "today:adbr coming:c some:e done:z");
	l = T.dropped(all, "d", "some", 1, today);
	assert.deepEqual([one(l, "d").day, one(l, "d").time, one(l, "d").some], [null, null, true]);
	assert.equal(shape(l), "today:abr coming:c some:ed done:z");
	l = T.dropped(all, "e", "today", 9, today); assert.deepEqual([one(l, "e").day, one(l, "e").some], [today, false]);
	// Nothing moves to Done, a done one does not move, and one that repeats cannot be for some day.
	for (const x of [["a", "done", 0], ["z", "today", 0], ["r", "some", 0], ["none", "today", 0]])
		assert.equal(T.dropped(all, ...x, today), all);
	// Alone in Coming it keeps its day.
	const lone = [{ id: "a", done: false, day: today + 4 }]; assert.equal(T.dropped(lone, "a", "coming", 0, today), lone);
});
test("due by the clock on the wall", () => {
	assert.equal(T.due({ day: today, time: 615 }), new Date(2026, 11, 23, 10, 15).getTime());
	assert.equal(T.due({ day: today }), 0); assert.equal(T.due({ day: today, time: 1, done: true }), 0);
});
test("days in a row, told kindly", () => {
	const s = (...days) => T.kindly(n => days.includes(today - n), today), n = (...days) => T.streak(x => days.includes(today - x), today);
	assert.deepEqual([n(), n(0), n(1, 2), n(0, 1, 2, 4)], [0, 1, 2, 3]);
	assert.equal(s(), "A good day to begin"); assert.equal(s(0), "Today is a start"); assert.equal(s(0, 1, 2), "Three days in a row");
	assert.equal(s(1, 2), "Two days in a row, and today is open");
	assert.equal(s(1), "You did some yesterday");
	assert.equal(s(2, 3), "Rested, and ready again");
	assert.deepEqual(T.columns({ [today]: 50, [today - 2]: 25, [today - 3]: 9 }, today), [25, 0, 50, 0, 0, 0, 0]);
	assert.deepEqual([0, 40, 60, 65, 1500].map(m => T.lasted(m * 60)), ["0 min", "40 min", "1 h", "1 h 5 min", "25 h"]);
});
test("what is done on a leap day keeps its day", () => {
	const t = T.read("Ana's birthday 29 Feb every year", now), way = [];
	assert.equal(t.name, "Ana's birthday");
	for (let i = 0, at = t; i < 5; i++) { way.push(Words.iso(at.day)); at = Object.assign({}, at, T.following(at, at.day)); }
	assert.deepEqual(way, ["2028-02-29", "2029-02-28", "2030-02-28", "2031-02-28", "2032-02-29"]);
	assert.deepEqual(T.read(T.say(t, now), now), t);
	assert.equal(T.understood(t, now).at(-1).text, "Every 29 February");
});
test("a day and a bare hour", () => {
	is("Call the bank tomorrow 9", "Call the bank", 1, "09:00");
	is("Send it by Friday 5", "Send it", 2, "17:00");
	is("Rest in 99999999 days", "Rest in 99999999 days");
	is("Call Ana tomorrow.", "Call Ana.", 1);
});
test("hours in words, next month, and days that are part of a name", () => {
	is("Call Ana at five", "Call Ana", 0, "17:00");
	is("Call Ana at 17.30", "Call Ana", 0, "17:30");
	is("Rent next month", "Rent", 31);
	is("Passport 24-12-2026", "Passport", 1);
	is("Sunday roast", "Sunday roast", 4);
	is("Beef for the Sunday roast", "Beef for the Sunday roast");
	is("Beef for the Sunday roast tomorrow", "Beef for the Sunday roast", 1);
	for (
		const text of [
			"Lunch at Five Guys", "Look at two flats", "Sell at 17.30 €", "Report for next month", "Beef before Sunday roast",
			"Plan until 17.30", "Black Friday list"
		]
	) is(text, text);
	for (const t of [{ name: "Sunday roast" }, { name: "Tea at five", day: today + 2 }, { name: "Next month", time: 600, day: today }]) {
		const r = T.read(T.say(t, now), now);
		assert.deepEqual([r.name, r.day, r.time], [t.name, t.day ?? null, t.time ?? null], T.say(t, now));
	}
});
