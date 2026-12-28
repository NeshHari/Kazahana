import test from "node:test";
import assert from "node:assert/strict";
import * as w from "../words.mjs";

// A Tuesday, twenty to nine in the evening.
const now = new Date(2026, 11, 22, 20, 40), today = w.dayOf(now);
const read = (text, base) => {
	const e = w.event(text, base ?? today, now);
	return e && [e.title, e.start, e.end, e.place, e.rule].join(" | ");
};

test("days: weekday, week, month", () => {
	assert.equal(w.weekday(today), 1);
	assert.equal(w.week(today), 52);
	assert.equal(w.week(w.day(2027, 1, 3)), 53);
	assert.equal(w.week(w.day(2027, 1, 4)), 1);
	assert.equal(w.week(w.day(2025, 12, 29)), 1);
	assert.equal(w.iso(w.day(2028, 2, 29), 65), "2028-02-29T01:05");
});
test("events in plain words", () => {
	const all = {
		"Dinner with Ana tomorrow 19:30 for 2h at Luigi's": "Dinner with Ana | 2026-12-23T19:30 | 2026-12-23T21:30 | Luigi's | ",
		"Lunch at Café Zoë on Friday 13:00": "Lunch | 2026-12-25T13:00 | 2026-12-25T14:00 | Café Zoë | ",
		"Call mum": "Call mum | 2026-12-22 | 2026-12-23 |  | ",
		"Call mum 9:00": "Call mum | 2026-12-23T09:00 | 2026-12-23T10:00 |  | ",
		"Call mum 21:15": "Call mum | 2026-12-22T21:15 | 2026-12-22T22:15 |  | ",
		"Film tonight at 9": "Film | 2026-12-22T21:00 | 2026-12-22T22:00 |  | ",
		"Dentist 3 March 8:15 for 45 min": "Dentist | 2027-03-03T08:15 | 2027-03-03T09:00 |  | ",
		"Dentist March 3rd, 2028 at 3": "Dentist | 2028-03-03T15:00 | 2028-03-03T16:00 |  | ",
		"Trip to Kanazawa 24-27 December": "Trip to Kanazawa | 2026-12-24 | 2026-12-28 |  | ",
		"Trip from 30 December until 2 January": "Trip | 2026-12-30 | 2027-01-03 |  | ",
		"Holiday 24.12. for 3 days": "Holiday | 2026-12-24 | 2026-12-27 |  | ",
		"Workshop 2027-01-12 9-17:30": "Workshop | 2027-01-12T09:00 | 2027-01-12T17:30 |  | ",
		"Drinks 7-9pm @ The Fox": "Drinks | 2026-12-23T19:00 | 2026-12-23T21:00 | The Fox | ",
		"Party on 31 December 22:00 until 3:00": "Party | 2026-12-31T22:00 | 2027-01-01T03:00 |  | ",
		"Night train 24 December 22:00 until 26 December 10:00": "Night train | 2026-12-24T22:00 | 2026-12-26T10:00 |  | ",
		"Stand-up every weekday 9:30 for 15m": "Stand-up | 2026-12-23T09:30 | 2026-12-23T09:45 |  | FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR",
		"Yoga every Tuesday and Thursday 18:00 until 19:00": "Yoga | 2026-12-24T18:00 | 2026-12-24T19:00 |  | FREQ=WEEKLY;BYDAY=TU,TH",
		"Yoga every other Wednesday until 3 March 18:00": "Yoga | 2026-12-23T18:00 | 2026-12-23T19:00 |  | FREQ=WEEKLY;INTERVAL=2;BYDAY=WE;UNTIL=20270303",
		"Rent every month on the 1st": "Rent | 2027-01-01 | 2027-01-02 |  | FREQ=MONTHLY;BYMONTHDAY=1",
		"Book club every last Friday 19:00 at the library": "Book club | 2026-12-25T19:00 | 2026-12-25T20:00 | the library | FREQ=MONTHLY;BYDAY=-1FR",
		"Ana's birthday 5 May every year": "Ana's birthday | 2027-05-05 | 2027-05-06 |  | FREQ=YEARLY",
		"Pills daily 8:00 10 times": "Pills | 2026-12-23T08:00 | 2026-12-23T09:00 |  | FREQ=DAILY;COUNT=10",
		"Pills daily 8:00 1 time": "Pills | 2026-12-23T08:00 | 2026-12-23T09:00 |  | FREQ=DAILY;COUNT=1",
		"Leave in 40 minutes": "Leave | 2026-12-22T21:20 | 2026-12-22T22:20 |  | ",
		"Leave in 4 hours for half an hour": "Leave | 2026-12-23T00:40 | 2026-12-23T01:10 |  | ",
		"Visit in 2 weeks": "Visit | 2027-01-05 | 2027-01-06 |  | ",
		"Review next Monday noon": "Review | 2026-12-28T12:00 | 2026-12-28T13:00 |  | ",
		"Review mon 10:00": "Review | 2026-12-28T10:00 | 2026-12-28T11:00 |  | ",
		// Words that only look like a time are left alone.
		"Buy sun cream and 3 lemons": "Buy sun cream and 3 lemons | 2026-12-22 | 2026-12-23 |  | ",
		"March to the station": "March to the station | 2026-12-22 | 2026-12-23 |  | ",
		"Ask Maya about May": "Ask Maya about May | 2026-12-22 | 2026-12-23 |  | ",
		"Room 12 inspection 10:00": "Room 12 inspection | 2026-12-23T10:00 | 2026-12-23T11:00 |  | ",
		'"Lunch at noon on Friday" tomorrow': "Lunch at noon on Friday | 2026-12-23 | 2026-12-24 |  | ",
	};
	for (const [text, want] of Object.entries(all)) assert.equal(read(text), want, text);
	assert.equal(read("Walk 10:00", w.day(2027, 2, 6)), "Walk | 2027-02-06T10:00 | 2027-02-06T11:00 |  | ");
	for (const none of ["", "   ", "tomorrow 19:30", "every day"]) assert.equal(read(none), null, none);
});
test("no words make it fail", () => {
	const bits = [
		"tomorrow", "at", "every", "until", "for", "25:99", "31 February", "\"", "in", "0", "-", "@", "from", "to", "🌸", "next", "1e9",
		"the 45th", "every 99 days", "12", "Friday", "\\", "$1"
	];
	for (let i = 0; i < 4000; i++) {
		const text = Array.from({ length: 1 + i % 6 }, (_, k) => bits[(i * 7 + k * 13 + (i >> 3) * k) % bits.length]).join(" ");
		const e = w.event(text, today, now);
		if (e) assert.ok(/^\d{4}-\d\d-\d\d(T\d\d:\d\d)?$/.test(e.start) && e.end >= e.start, text + " " + JSON.stringify(e));
	}
});
test("an event written out reads back the same", () => {
	const all = [
		["Dinner", "2026-12-23T19:30", "2026-12-23T21:30", "Luigi's", ""],
		["Dinner at noon", "2026-12-23T19:30", "2026-12-23T21:30", "", ""],
		["Trip", "2026-12-24", "2026-12-28", "", ""], ["Old", "2024-02-29", "2024-03-01", "", ""],
		["Night", "2026-12-24T22:00", "2026-12-25T06:00", "", ""],
		["Far", "2026-12-24T22:00", "2026-12-27T06:00", "Oslo", ""],
		["Yoga", "2026-12-22T18:00", "2026-12-22T19:00", "Room 12 at 5", "FREQ=WEEKLY;BYDAY=TU,TH;UNTIL=20270303"],
		["Rent", "2027-01-01", "2027-01-02", "", "FREQ=MONTHLY;BYMONTHDAY=1"],
		["Meet every day", "2027-01-01", "2027-01-02", "", "FREQ=MONTHLY;INTERVAL=3;BYMONTHDAY=-1"],
		["Club", "2026-12-25T19:00", "2026-12-25T20:00", "", "FREQ=MONTHLY;BYDAY=-1FR"],
		["B", "2027-05-05", "2027-05-06", "", "FREQ=YEARLY"], ["C", "2027-05-05", "2027-05-06", "", "FREQ=DAILY;INTERVAL=2;COUNT=5"],
		["D", "2027-05-05", "2027-05-06", "", "FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,WE"], ["E", "2026-12-24T22:00", "2026-12-24T22:00", "", ""],
	];
	for (const [title, start, end, place, rule] of all) {
		if (start === end) continue;
		const text = w.say({ title, start, end, place, rule }, now);
		assert.equal(read(text), [title, start, end, place, rule].join(" | "), text);
	}
	assert.equal(
		w.say({ title: "Dinner", start: "2026-12-23T19:30", end: "2026-12-23T21:30", place: "Luigi's", rule: "" }, now),
		"Dinner 23 December 19:30-21:30 at Luigi's"
	);
	assert.equal(w.rule("FREQ=MONTHLY;BYDAY=MO,TU;BYSETPOS=-1", today), "");
	assert.equal(w.rule("FREQ=DAILY;COUNT=2", today), "every day 2 times");
	assert.equal(w.rule("FREQ=DAILY;COUNT=1", today), "every day 1 time");
});
test("timers and alarms", () => {
	const t = s => { const x = w.timer(s); return x && x.seconds + " " + x.name; };
	assert.deepEqual(
		[
			"12m tea", "tea 12m", "1h30 roast", "90s", "25", "2:30 egg", "1 hour 15 minutes bread", "half an hour nap", "5 min for eggs"
		].map(t),
		["720 Tea", "720 Tea", "5400 Roast", "90 ", "1500 ", "150 Egg", "4500 Bread", "1800 Nap", "300 Eggs"]);
	assert.deepEqual(["", "tea", "0", "25h", "0m x"].map(t), [null, null, null, null, null]);
	const a = s => { const x = w.alarm(s); return x && [w.clock(x.minutes), w.onDays(x.days), x.name].join(" "); };
	assert.deepEqual(
		["7:30 weekdays gym", "7", "6:45 mon wed fri swim", "every day 8:00", "10pm bed", "Saturday 9:00", "9:00 weekends"].map(a),
		["07:30 Weekdays Gym", "07:00 Once ", "06:45 Mon, Wed, Fri Swim", "08:00 Every day ", "22:00 Once Bed", "09:00 Every Saturday ", "09:00 Weekends "]);
	assert.equal(w.alarm("gym"), null);
	// A length is no time of the day.
	assert.deepEqual(["5,5 min", "5 min tea", "5,5", "5 min walk at 7"].map(a), [null, null, null, "07:00 Once 5 min walk"]);
	assert.equal(new Date(w.rings(450, [], now)).toString(), new Date(2026, 11, 23, 7, 30).toString());
	assert.equal(new Date(w.rings(1300, [], now)).toString(), new Date(2026, 11, 22, 21, 40).toString());
	assert.equal(new Date(w.rings(450, [1], now)).toString(), new Date(2026, 11, 29, 7, 30).toString());
	assert.equal(new Date(w.rings(1240, [1], now)).toString(), new Date(2026, 11, 29, 20, 40).toString());
});
test("how long, and when", () => {
	assert.deepEqual(
		[0, 40, 60, 125, 1440, 1500, 4000].map(m => w.length(m * 60000)), ["0 min", "40 min", "1 h", "2 h 5 min", "1 day", "25 h", "2 days"]
	);
	const at = (from, to, allDay) => w.when(
		{ start: now.getTime() + from * 60000, end: now.getTime() + to * 60000, allDay }, now.getTime()
	);
	assert.deepEqual(
		[at(12, 60), at(-5, 5), at(-90, -30), at(240, 300), at(1000, 1100), at(3000, 3100), at(-5, 5, true)],
		["in 12 min", "now", "over", "in 4 h", "tomorrow", "in 2 days", "all day"]
	);
	assert.deepEqual([0, 28800, -12600, 20700, 1800].map(w.apart), ["same time", "+8 h", "−3½ h", "+5¾ h", "+½ h"]);
});
test("the sun", () => {
	const at = (lat, lon, ...t) => w.sun(lat, lon, Date.UTC(...t));
	assert.ok(Math.abs(at(51.5, 0, 2026, 5, 21, 12) - 61.9) < 0.6);
	assert.ok(at(35.7, 139.7, 2026, 11, 22, 3) > 25 && at(35.7, 139.7, 2026, 11, 22, 15) < -60);
	assert.ok(at(69.6, 18.9, 2026, 11, 22, 11) < 0 && at(69.6, 18.9, 2026, 5, 22, 23) > 0);
});
// Below: lines, typed quickly, that once got a wrong day, a wrong time or a broken title.
const reads = all => { for (const [text, want] of Object.entries(all)) assert.equal(read(text), want, text); };
test("a number right after the day is a time", () => {
	reads({
		"Dentist tomorrow 9": "Dentist | 2026-12-23T09:00 | 2026-12-23T10:00 |  | ",
		"Dentist fri 5": "Dentist | 2026-12-25T17:00 | 2026-12-25T18:00 |  | ",
		"Swim every Monday 7 at the pool": "Swim | 2026-12-28T07:00 | 2026-12-28T08:00 | the pool | FREQ=WEEKLY;BYDAY=MO",
		"Buy tomorrow 3 lemons": "Buy 3 lemons | 2026-12-23 | 2026-12-24 |  | ",
		"Room 9 tomorrow": "Room 9 | 2026-12-23 | 2026-12-24 |  | ",
		"Room tomorrow 101": "Room 101 | 2026-12-23 | 2026-12-24 |  | ",
	});
});
test("morning, evening and night go with the hour", () => {
	reads({
		"Dinner tomorrow evening at 7": "Dinner | 2026-12-23T19:00 | 2026-12-23T20:00 |  | ",
		"Dinner at 7 on Friday evening": "Dinner | 2026-12-25T19:00 | 2026-12-25T20:00 |  | ",
		"Run tomorrow morning at 6": "Run | 2026-12-23T06:00 | 2026-12-23T07:00 |  | ",
		"Tea Friday afternoon 12": "Tea | 2026-12-25T12:00 | 2026-12-25T13:00 |  | ",
		"Party tonight at 12": "Party | 2026-12-23T00:00 | 2026-12-23T01:00 |  | ",
		"Party tonight 1am": "Party | 2026-12-23T01:00 | 2026-12-23T02:00 |  | ",
		"Dinner tomorrow evening": "Dinner evening | 2026-12-23 | 2026-12-24 |  | ",
		"Dentist at half past 5": "Dentist | 2026-12-23T17:30 | 2026-12-23T18:30 |  | ",
		"Dentist tomorrow quarter to 9": "Dentist | 2026-12-23T08:45 | 2026-12-23T09:45 |  | ",
	});
});
test("from one day to another, however it is written", () => {
	const trip = "Trip | 2026-12-24 | 2026-12-28 |  | ";
	for (
		const text of [
			"Trip 24 to 27 December", "Trip 24 - 27 dec", "Trip dec 24-27", "Trip from 24 to 27 december", "Trip December 24 to 27, 2026",
			"Trip Dec 24 to Dec 27", "Trip 24 Dec - 27 Dec"
		]
	) assert.equal(read(text), trip, text);
	reads({
		"Trip from 3 to 7 March": "Trip | 2027-03-03 | 2027-03-08 |  | ",
		"Camp from Monday to Friday": "Camp | 2026-12-28 | 2027-01-02 |  | ",
		"Trip 16 October 10:00 until 18 October 21:20": "Trip | 2027-10-16T10:00 | 2027-10-18T21:20 |  | ",
		"Shop at 10 until 24 December": "Shop | 2026-12-23T10:00 | 2026-12-24T10:00 |  | ",
		"Shop from 9 to 17 tomorrow": "Shop | 2026-12-23T09:00 | 2026-12-23T17:00 |  | ",
	});
});
test("a title stays whole", () => {
	reads({
		"Friday's report": "Friday's report | 2026-12-22 | 2026-12-23 |  | ",
		"Tomorrow’s lunch": "Tomorrow’s lunch | 2026-12-22 | 2026-12-23 |  | ",
		"Friday's report on Thursday": "Friday's report | 2026-12-24 | 2026-12-25 |  | ",
		"Call Ana tomorrow.": "Call Ana. | 2026-12-23 | 2026-12-24 |  | ",
		"Call Ana (tomorrow)": "Call Ana | 2026-12-23 | 2026-12-24 |  | ",
		"Call Ana [9:00] about it": "Call Ana about it | 2026-12-23T09:00 | 2026-12-23T10:00 |  | ",
		"Study 2h tomorrow 9:00": "Study 2h | 2026-12-23T09:00 | 2026-12-23T10:00 |  | ",
		"Study 2h": "Study 2h | 2026-12-22 | 2026-12-23 |  | ",
		"Train 19h": "Train | 2026-12-23T19:00 | 2026-12-23T20:00 |  | ",
		"May the 4th party": "party | 2027-05-04 | 2027-05-05 |  | ",
		"Ana's birthday every 5 May": "Ana's birthday | 2027-05-05 | 2027-05-06 |  | FREQ=YEARLY",
	});
	assert.equal(read("tomorrow!"), null);
});
test("a date too far away for the calendar is none", () => {
	for (
		const text of [
			"Rest in 99999999 days", "Rest in 9999999999 months", "Rest in 99999999999999999999 hours", "Rest for 99999999999 days"
		]
	) assert.equal(read(text), text + " | 2026-12-22 | 2026-12-23 |  | ", text);
	assert.equal(w.timer("99999999999999 h"), null);
	// An address keeps its letters.
	assert.deepEqual(w.timer("2:48 github.com/Kaza"), { seconds: 168, name: "github.com/Kaza" });
});
test("so many minutes from now are so many, also when the clocks change", () => {
	const was = process.env.TZ;
	try {
		process.env.TZ = "Europe/Berlin";
		const at = (text, ...t) => w.event(text, w.dayOf(new Date(...t)), new Date(...t)).start;
		assert.equal(at("Tea in 20 min", 2027, 2, 28, 1, 50), "2027-03-28T03:10");
		assert.equal(at("Leave in 3 hours", 2027, 9, 31, 1, 0), "2027-10-31T03:00");
		assert.equal(at("Tea in 20 min", 2027, 2, 27, 23, 50), "2027-03-28T00:10");
	} finally { if (was === undefined) delete process.env.TZ; else process.env.TZ = was; }
});
test("timers and alarms, typed quickly", () => {
	const t = s => { const x = w.timer(s); return x && x.seconds + " " + x.name; };
	assert.deepEqual(
		["half a minute", "1/2 hour nap", "1 1/2 h roast", "5m30s egg", "3 min.", "(3 min) tea", "3 min 🍵"].map(t),
		["30 ", "1800 Nap", "5400 Roast", "330 Egg", "180 ", "180 Tea", "180 🍵"]
	);
	const a = s => { const x = w.alarm(s); return x && [w.clock(x.minutes), w.onDays(x.days), x.name].join(" "); };
	assert.deepEqual(
		[
			"7 30", "half past 7", "quarter to 7 run", "Room 5 at 7", "5 a day 7:00", "mon-fri 7:00", "7:15 saturday to monday",
			"7:30 Friday's run", "6h"
		].map(a),
		["07:30 Once ", "07:30 Once ", "06:45 Once Run", "07:00 Once Room 5", "07:00 Once 5 a day", "07:00 Weekdays ", "07:15 Mon, Sat, Sun ", "07:30 Once Friday's run", "06:00 Once "]);
});
test("an hour said as a word, after an \"at\"", () => {
	reads({
		"Tea at five": "Tea | 2026-12-23T17:00 | 2026-12-23T18:00 |  | ",
		"Tea at five with Ana": "Tea with Ana | 2026-12-23T17:00 | 2026-12-23T18:00 |  | ",
		"Tea at eleven tomorrow": "Tea | 2026-12-23T11:00 | 2026-12-23T12:00 |  | ",
		"Tea tomorrow at five o'clock at Luigi's": "Tea | 2026-12-23T17:00 | 2026-12-23T18:00 | Luigi's | ",
		"Run at six in the morning": "Run | 2026-12-23T06:00 | 2026-12-23T07:00 |  | ",
		"Tea at five on Friday": "Tea | 2026-12-25T17:00 | 2026-12-25T18:00 |  | ",
		"Swim every Monday at seven": "Swim | 2026-12-28T07:00 | 2026-12-28T08:00 |  | FREQ=WEEKLY;BYDAY=MO",
	});
	const on = " | 2026-12-22 | 2026-12-23 | ";
	reads({
		"Dinner at Five Guys": "Dinner" + on + "Five Guys | ", "Stay at five star hotels": "Stay" + on + "five star hotels | ",
		"Be at one with nature": "Be" + on + "one with nature | ",
		"Look at one": "Look" + on + "one | ", "Tea at five to seven": "Tea" + on + "five to seven | ",
		"Look at two, three": "Look" + on + "two, three | ",
		"Atone for it": "Atone for it" + on + " | ", "Count from one to ten": "Count from one to ten" + on + " | ",
		"Five": "Five" + on + " | ",
	});
	const a = s => { const x = w.alarm(s); return x && w.clock(x.minutes) + " " + x.name; };
	assert.deepEqual(["at six run", "run at six", "five", "Five Guys"].map(a), [null, "06:00 Run", null, null]);
});
test("an hour with a dot, after an \"at\"", () => {
	reads({
		"Train at 17.30": "Train | 2026-12-23T17:30 | 2026-12-23T18:30 |  | ",
		"Train at 17.30.": "Train. | 2026-12-23T17:30 | 2026-12-23T18:30 |  | ",
		"Train at 5.30 tomorrow": "Train | 2026-12-23T17:30 | 2026-12-23T18:30 |  | ",
		"Train at 05.30": "Train | 2026-12-23T05:30 | 2026-12-23T06:30 |  | ",
		"Class at 9.30-11.15": "Class | 2026-12-23T09:30 | 2026-12-23T11:15 |  | ",
		"Shop 9:30-11.15": "Shop | 2026-12-23T09:30 | 2026-12-23T11:15 |  | ",
	});
	const on = " | 2026-12-22 | 2026-12-23 | ";
	reads({
		"Sell at 17.30 €": "Sell" + on + "17.30 € | ", "Sold at 2.50 each": "Sold" + on + "2.50 each | ",
		"Shoes from 17.30": "Shoes from 17.30" + on + " | ", "Version 17.30": "Version 17.30" + on + " | ",
		"Loan at 3.75%": "Loan" + on + "3.75% | ", "Rate at 17.75": "Rate" + on + "17.75 | ", "Look at 10.04.2": "Look" + on + "10.04.2 | ",
		"Meet on 12.10.": "Meet | 2027-10-12 | 2027-10-13 |  | ",
	});
	assert.equal(w.clock(w.alarm("run at 6.45").minutes), "06:45"); 
	const a = s => { const x = w.alarm(s); return x && [w.clock(x.minutes), w.onDays(x.days), x.name].join(" ").trim(); };
	assert.deepEqual(
		["6.45", "7.30 gym", "19.30 film", "06.45 mon", "gym 7.30", "Room 2.05 at 7", "bus 5 7.30", "7.30 h"].map(a),
		["06:45 Once", "07:30 Once Gym", "19:30 Once Film", "06:45 Every Monday", "07:30 Once Gym", "07:00 Once Room 2.05", "07:30 Once Bus 5", "07:30 Once"]);
	assert.deepEqual(
		["5.30 min", "5.30 hours", "2.50 €", "€2.50", "2.50 each", "12.30.2026", "24.12.", "24.12.2026", "7.5", "7.305", "12,30", "25.30"].map(a),
		Array(12).fill(null));
});
test("next month, and a day with dashes", () => {
	reads({
		"Dentist next month": "Dentist | 2027-01-22 | 2027-01-23 |  | ",
		"Rent the 5th of next month": "Rent | 2027-01-05 | 2027-01-06 |  | ",
		"Dentist 24-12-2026 10:00": "Dentist | 2026-12-24T10:00 | 2026-12-24T11:00 |  | ",
		"Dentist 2026-12-24 10:00": "Dentist | 2026-12-24T10:00 | 2026-12-24T11:00 |  | ",
	});
	assert.equal(w.event("Pay next month", 0, new Date(2027, 0, 31, 9)).start, "2027-02-28", "a shorter month ends earlier");
	for (
		const text of [
			"Next month's plan", "Report for next month", "Nothing for the next month", "Call 12-24-2026", "Call 10-12-26",
			"Part 24-12-2026-7"
		]
	)
		assert.equal(read(text), text + " | 2026-12-22 | 2026-12-23 |  | ", text);
});
test("a day that is part of a name stays in it", () => {
	const roast = "Sunday roast | 2026-12-27 | 2026-12-28 |  | ";
	reads({
		"Sunday roast": roast, "Sunday school 10:00": "Sunday school | 2026-12-27T10:00 | 2026-12-27T11:00 |  | ",
		"Sunday roast 3 January": "Sunday roast | 2027-01-03 | 2027-01-04 |  | ",
		"Beef for the Sunday roast tomorrow": "Beef for the Sunday roast | 2026-12-23 | 2026-12-24 |  | ",
		"Beef for the Sunday roast": "Beef for the Sunday roast | 2026-12-22 | 2026-12-23 |  | ",
		"Black Friday deals": "Black Friday deals | 2026-12-22 | 2026-12-23 |  | ",
		// Any other word after it is what happens on that day.
		"Sunday lunch": "lunch | 2026-12-27 | 2026-12-28 |  | ",
		"On Sunday roast the beef": "roast the beef | 2026-12-27 | 2026-12-28 |  | ", "Sunday": null,
		"Every Sunday roast a chicken": "roast a chicken | 2026-12-27 | 2026-12-28 |  | FREQ=WEEKLY;BYDAY=SU",
	});
	const e = { title: "Sunday roast", place: "", start: "2026-12-24", end: "2026-12-25", rule: "" };
	assert.equal(read(w.say(e, now)), "Sunday roast | 2026-12-24 | 2026-12-25 |  | ", "said and read back");
});

test("a count shows every second once, also where the timer comes early and one begins meanwhile", () => {
	for (const early of [0, 1, 3, 5, 9, 16]) for (const slow of [0, 1, 2, 7]) {
		// The clock as Day.qml goes by it: look, show, and wait for what `falls` or `rises` says, and four more.
		let t = 1000, seen = [], up = [];
		const end = 1000 + 30000 + 6, start = 1000 - 6;
		for (let i = 0; t < end && i < 9999; i++) {
			const shown = t;
			seen.push(Math.ceil((end - shown) / 1000)); up.push(Math.floor((shown - start) / 1000));
			t += slow;
			t += Math.max(1, Math.max(1, Math.min(w.falls(end, shown, t), w.rises(start, shown, t)) + 4) - early);
		}
		for (const all of [seen, up]) for (let i = 1; i < all.length; i++)
			assert.ok(Math.abs(all[i] - all[i - 1]) <= 1, `${early} early, ${slow} slow: ${all[i - 1]}, then ${all[i]}`);
	}
	// 85 is shown, and a moment later 84 has begun: it is due at once. Counted from that moment it would never be seen.
	assert.equal(w.falls(100000, 15999, 16001), 0);
	assert.equal(w.falls(100000, 16000, 16000), 1000);
	assert.equal(w.rises(0, 999, 1001), 0);
});

test("days and times as they are written elsewhere", () => {
	for (
		const [text, says] of [
			["Zahnarzt 17.30 Uhr", "Zahnarzt | 2026-12-23T17:30 | 2026-12-23T18:30 |  | "],
			["Zahnarzt 27.12. 9 Uhr", "Zahnarzt | 2026-12-27T09:00 | 2026-12-27T10:00 |  | "],
			["Fest 24.12.-26.12.", "Fest | 2026-12-24 | 2026-12-27 |  | "], ["Ski 28.12.–2.1.", "Ski | 2026-12-28 | 2027-01-03 |  | "],
			["歯医者12月27日15時30分", "歯医者 | 2026-12-27T15:30 | 2026-12-27T16:30 |  | "], ["旅行 2027年1月3日", "旅行 | 2027-01-03 | 2027-01-04 |  | "],
			["Dentist 12/27/2026", "Dentist | 2026-12-27 | 2026-12-28 |  | "], ["Dentist 3/4", "Dentist | 2027-04-03 | 2027-04-04 |  | "],
			["会議 3時間", "会議 3時間 | 2026-12-22 | 2026-12-23 |  | "], ["Bus 25.30 Uhr", "Bus 25.30 Uhr | 2026-12-22 | 2026-12-23 |  | "]
		]
	) assert.equal(read(text), says, text);
	assert.equal(w.alarm("6.45 Uhr").minutes, 405);
	w.order(true);
	try {
		for (const [text, day] of [["3/4", "2027-03-04"], ["12/27", "2026-12-27"], ["27/12", "2026-12-27"], ["3/4/2027", "2027-03-04"], ["3.4.", "2027-04-03"]])
			assert.equal(w.event("Dentist " + text, today, now).start, day, text);
	} finally { w.order(false); }
});
