// Times and days in plain words. Without Qt, so that node can test it:
//   node --test quickshell/.config/quickshell/island/tests/words.test.mjs
//
// Qt's JavaScript has no \p{L}, so letters are written as ranges.
// A day is a number, days since 1970, so that summer time cannot get in the way.
// A time of day is in minutes.

const DAYS = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const CODES = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];
const NTH = ["first", "second", "third", "fourth", "fifth"];
const two = n => String(n).padStart(2, "0");

export const day = (y, m, d) => Math.round(Date.UTC(y, m - 1, d) / 864e5);
/** The day a Date falls on, in local time. */
export const dayOf = date => day(date.getFullYear(), date.getMonth() + 1, date.getDate());
export function civil(n) { const d = new Date(n * 864e5); return { y: d.getUTCFullYear(), m: d.getUTCMonth() + 1, d: d.getUTCDate() }; }
/** 0 is Monday. */
export const weekday = n => (((n + 3) % 7) + 7) % 7;
export const monthLength = (y, m) => new Date(Date.UTC(y, m, 0)).getUTCDate();
/** Local midnight at the start of a day, as a Date. */
export function dateOf(n) { const c = civil(n); return new Date(c.y, c.m - 1, c.d); }
/** The ISO 8601 week of a day, which is the week its Thursday is in. */
export function week(n) { const th = n - weekday(n) + 3; return Math.floor((th - day(civil(th).y, 1, 1)) / 7) + 1; }
export const clock = minutes => two(Math.floor(minutes / 60)) + ":" + two(minutes % 60);
export const iso = (n, minutes) => {
	const c = civil(n);
	return c.y + "-" + two(c.m) + "-" + two(c.d) + (minutes === undefined ? "" : "T" + clock(minutes));
};

let monthFirst = false;
/** Whether "3/4" is the 4th of March, as in the United States, and not the 3rd of April. */
export function order(month) { monthFirst = month; }
const real = (y, m, d) => y > 99 && m >= 1 && m <= 12 && d >= 1 && d <= monthLength(y, m);
/** The day of "a/b" in a year. If only one of the two can be the month, it is. */
function slashed(y, a, b) {
	const [m, d] = monthFirst ? [a, b] : [b, a];
	return real(y, m, d) ? day(y, m, d) : real(y, d, m) ? day(y, d, m) : null;
}
/** Days and times as German and Japanese write them, for reading: "17.30 Uhr" is 17:30, "12月27日 15時" is 27 December 15:00. */
function foreign(text) {
	const clock = (all, h, m) => +h < 24 && +(m ?? 0) < 60 ? h + ":" + (m ?? "00") : all;
	return text.replace(/(^|[^\d.,:])(\d{1,2})(?:[.:](\d\d))?\s?Uhr(?![\w\u00c0-\u1fff])/g, 
		(all, gap, h, m) => gap + clock(all.slice(gap.length), h, m))
		.replace(/(\d{4})年(\d{1,2})月(\d{1,2})日/g, " $1-$2-$3 ")
		.replace(/(\d{1,2})月(\d{1,2})日/g, (all, m, d) => MONTHS[m - 1] ? " " + d + " " + MONTHS[m - 1] + " " : all)
		.replace(/(\d{1,2})時(?!間)(?:(\d{1,2})分)?/g, (all, h, m) => +h < 24 ? " " + clock(all, h, m && two(+m)) + " " : all);
}

const dayName = "mon(?:day)?|tue(?:s|sday)?|wed(?:s|nesday)?|thu(?:r|rs|rsday)?|fri(?:day)?|sat(?:urday)?|sun(?:day)?";
const monthName = "jan(?:uary)?|feb(?:ruary)?|mar(?:ch)?|apr(?:il)?|may|june?|july?|aug(?:ust)?|sept?(?:ember)?|oct(?:ober)?|nov(?:ember)?|dec(?:ember)?";
const numbers = {
	a: 1, an: 1, one: 1, two: 2, three: 3, four: 4, five: 5, six: 6, seven: 7, eight: 8, nine: 9, ten: 10, twelve: 12, other: 2
};
const number = "\\d+|a|an|one|two|three|four|five|six|seven|eight|nine|ten|twelve";
const nthName = "1st|first|2nd|second|3rd|third|4th|fourth|5th|fifth|last";
// Not the "Friday" in "Fridays" or "Friday's": those belong to the title.
const at = re => new RegExp("^(?:" + re + ")(?![\\w\\u00c0-\\u1fff\\u3040-\\ud7ff]|['’][a-z])", "i");
const dayAt = w => DAYS.findIndex(d => d.toLowerCase().startsWith(w.toLowerCase().slice(0, 3)));
const monthAt = w => MONTHS.findIndex(m => m.toLowerCase().startsWith(w.toLowerCase().slice(0, 3))) + 1;
const count = w => numbers[w.toLowerCase()] ?? Number(w);
export const LEAP = ";BYMONTH=2;BYMONTHDAY=29";
const nthOf = w => /last/i.test(w) ? -1 : /^\d/.test(w) ? parseInt(w) : NTH.indexOf(w.toLowerCase()) + 1;

// Several days of the week: "Monday, Wed and Fri", "mon-fri".
const dayList = "(?:" + dayName + ")s?(?:(?:\\s*,\\s*(?:and\\s+)?|\\s+and\\s+|\\s*[-–]\\s*|\\s+(?:to|through)\\s+|\\s+)(?:" + dayName
	+ ")s?)*";
function daysIn(words) {
	const out = new Set(), re = new RegExp("([-–]|\\bto\\b|\\bthrough\\b)?\\s*(" + dayName + ")", "gi");
	let last = -1;
	for (let m; (m = re.exec(words));) {
		const i = dayAt(m[2]);
		if (m[1] && last >= 0) for (let d = (last + 1) % 7; d !== i; d = (d + 1) % 7) out.add(d);
		out.add(i); last = i;
	}
	return [...out].sort((a, b) => a - b);
}

/** A day and month without a year: this year's, or the next one's if that was over 30 days ago. */
function nearest(m, d, today) {
	const y = civil(today).y;
	for (let i = 0; i < 9; i++) if (real(y + i, m, d) && day(y + i, m, d) >= today - 30) return day(y + i, m, d);
	return null;
}
/** The same day n months later, or the last day of a shorter month. */
function months(from, n) {
	const c = civil(from), i = c.y * 12 + c.m - 1 + n, y = Math.floor(i / 12), m = i % 12 + 1;
	return day(y, m, Math.min(c.d, monthLength(y, m)));
}
const dates = [
	[at("(?:the\\s+)?day after tomorrow"), (m, t) => t + 2],
	[at("today|tonight|this evening"), (m, t) => t],
	[at("tomorrow|tmrw?"), (m, t) => t + 1],
	[at("yesterday"), (m, t) => t - 1],
	[at("next week"), (m, t) => t + 7],
	// "The next month" and "for next month" say how long or what for, not when.
	[at("next month"), (m, t, before) => /(?:^|\s)(?:the|this|every|each|for|of|about)\s+$/i.test(before) ? null : months(t, 1)],
	[at("(?:the\\s+)?(\\d{1,2})(?:st|nd|rd|th) of next month"), (m, t) => {
		const c = civil(months(t - civil(t).d + 1, 1));
		return real(c.y, c.m, +m[1]) ? day(c.y, c.m, +m[1]) : null;
	}],
	[at("in (" + number + ") (days?|weeks?|months?)"), (m, t) => {
		const n = count(m[1]);
		return /^d/i.test(m[2]) ? t + n : /^w/i.test(m[2]) ? t + 7 * n : months(t, n);
	}],
	[at("(\\d{4})-(\\d{1,2})-(\\d{1,2})"), m => real(+m[1], +m[2], +m[3]) ? day(+m[1], +m[2], +m[3]) : null],
	[at("(\\d{1,2})[./](\\d{1,2})[./](\\d{4}|\\d{2})"), m => {
		const y = +m[3] < 100 ? 2000 + +m[3] : +m[3];
		if (m[0].includes("/")) return slashed(y, +m[1], +m[2]);
		return real(y, +m[2], +m[1]) ? day(y, +m[2], +m[1]) : null;
	}],
	// With dashes only if the year has four digits: "10-12-26" may be anything.
	[at("(\\d{1,2})-(\\d{1,2})-(\\d{4})(?!-\\d)"), m => real(+m[3], +m[2], +m[1]) ? day(+m[3], +m[2], +m[1]) : null],
	[/^(\d{1,2})\.(\d{1,2})\.(?!\d)/, (m, t) => +m[2] <= 12 ? nearest(+m[2], +m[1], t) : null],
	[at("(\\d{1,2})/(\\d{1,2})"), (m, t) => {
		const [month, d] = monthFirst && +m[1] <= 12 ? [+m[1], +m[2]] : [+m[2], +m[1]];
		return month <= 12 ? nearest(month, d, t) : null;
	}],
	[
		at("(?:the\\s+)?(\\d{1,2})(?:st|nd|rd|th|\\.)?(?:\\s+of)?\\s+(" + monthName + ")(?:,?\\s+(\\d{4}))?"),
		(m, t) => m[3] ? (real(+m[3], monthAt(m[2]), +m[1]) ? day(+m[3], monthAt(m[2]), +m[1]) : null) : nearest(monthAt(m[2]), +m[1], t)
	],
	[
		at("(" + monthName + ")\\s+(?:the\\s+)?(\\d{1,2})(?:st|nd|rd|th)?(?:,?\\s+(\\d{4}))?"),
		(m, t) => m[3] ? (real(+m[3], monthAt(m[1]), +m[2]) ? day(+m[3], monthAt(m[1]), +m[2]) : null) : nearest(monthAt(m[1]), +m[2], t)
	],
	[at("the (\\d{1,2})(?:st|nd|rd|th)"), (m, t) => {
		let c = civil(t);
		for (let i = 0; i < 12; i++) {
			if (real(c.y, c.m, +m[1]) && day(c.y, c.m, +m[1]) >= t) return day(c.y, c.m, +m[1]);
			c = c.m === 12 ? { y: c.y + 1, m: 1 } : { y: c.y, m: c.m + 1 };
		}
		return null;
	}],
	[at("next (" + dayName + ")"), (m, t) => t - weekday(t) + 7 + dayAt(m[1])],
	[at("(?:this |coming )?(monday|tuesday|wednesday|thursday|friday|saturday|sunday)"), (m, t) => t + (dayAt(m[1]) - weekday(t) + 7) % 7],
	// The short ones are words too ("sun", "sat", "wed"), so only at the end or before a time or the like.
	[
		/^(mon|tues?|wed|thu(?:rs?)?|fri|sat|sun)(?=\s*$|\s*[,\x01\x03]|\s+(?:\d|at\b|@|for\b|from\b|all day|until\b|every\b))/i,
		(m, t) => t + (dayAt(m[1]) - weekday(t) + 7) % 7
	]
];
// The last day there is: years have four digits.
const LAST = day(9999, 12, 31);
function dateAt(s, today, before = "") {
	const on = /^(?:on\s+)/i.exec(s), rest = on ? s.slice(on[0].length) : s;
	for (const [re, f] of dates) {
		const m = re.exec(rest), d = m && f(m, today, before);
		if (m && d !== null && d < LAST)
			return { day: d, size: (on ? on[0].length : 0) + m[0].length, part: /tonight|evening/i.test(m[0]) ? "evening" : "" };
	}
	return null;
}
/**
 * A time as it was said, like 7, in the part of the day said with it: { min, next }.
 * `next` is set for a time after midnight, like "twelve in the evening".
 */
function inPart(min, part) {
	if (/evening|night/i.test(part))
		return min < 300 ? { min, next: true } : min < 720 ? { min: min + 720 } : min < 780 ? { min: min - 720, next: true } : { min };
	if (/afternoon/i.test(part)) return { min: min >= 60 && min < 720 ? min + 720 : min };
	return { min };
}
/** "19:30", "7pm", "7.30 pm", "19h", "noon", "half past 7"; with "bare", also "7". */
function timeAt(s, bare) {
	let m = at("noon|midday").exec(s);
	if (m) return { min: 720, size: m[0].length, sure: true };
	m = at("midnight").exec(s);
	if (m) return { min: 0, size: m[0].length, sure: true };
	m = /^(\d{1,2})(?:[:.](\d{2}))?\s?([ap])\.?m\.?(?![\w\u00c0-\u1fff\u3040-\ud7ff])/i.exec(s);
	if (m && +m[1] >= 1 && +m[1] <= 12 && +(m[2] ?? 0) < 60)
		return { min: (+m[1] % 12 + (/p/i.test(m[3]) ? 12 : 0)) * 60 + +(m[2] ?? 0), size: m[0].length, sure: true };
	m = /^(\d{1,2}):(\d{2})(?![\w\u00c0-\u1fff\u3040-\ud7ff:])/.exec(s) ?? /^(\d{1,2})h(\d{2})?(?![\w\u00c0-\u1fff\u3040-\ud7ff])/i.exec(s);
	if (m && +m[1] < 24 && +(m[2] ?? 0) < 60) return { min: +m[1] * 60 + +(m[2] ?? 0), size: m[0].length, sure: true };
	m = /^(half|(?:a )?quarter) (past|to) (\d{1,2})(?![\w\u00c0-\u1fff\u3040-\ud7ff:./])/i.exec(s);
	if (m && +m[3] > 0 && +m[3] < 13) {
		const by = /half/i.test(m[1]) ? 30 : 15;
		return said({ min: +m[3] * 60 + (/to/i.test(m[2]) ? -by : by), size: m[0].length, sure: false }, s);
	}
	m = bare && /^(\d{1,2})(?:\s+o['’]?clock)?(?![\w\u00c0-\u1fff\u3040-\ud7ff:./])/.exec(s);
	if (m && +m[1] < 24 && (bare === "span" || s[m[0].length] !== "-")) return said({ min: +m[1] * 60, size: m[0].length, sure: false }, s);
	return null;
}
// What follows a number that is a price or a measure: "at 17.30 €", "at 2.50 each".
const priced = /^\s*(?:[%€$£¥°]|(?:each|per|apiece|a piece|percent|euros?|dollars?|pounds?|eur|usd|gbp|chf|km|kg|cm|mm|m|met(?:er|re)s?|miles?|degrees?)(?![\w\u00c0-\u1fff\u3040-\ud7ff]))/i;
/** "17.30": a time only after an "at", as it may be a number too, and with a dot after it a date. */
function dotted(s) {
	const m = /^(\d{1,2})\.(\d{2})(?:\s?h)?(?![\w\u00c0-\u1fff\u3040-\ud7ff]|[.,:\/-]\d)/i.exec(s), rest = m && s.slice(m[0].length);
	if (!m || +m[1] > 23 || +m[2] > 59 || priced.test(rest) || rest[0] === "." && real(2000, +m[2], +m[1])) return null;
	return said({ min: +m[1] * 60 + +m[2], size: m[0].length, sure: m[1][0] === "0" }, s);
}
const HOURS = ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];
/** "five" after an "at", unless it counts what follows or is part of a name: "at five star hotels", "at Five Guys". */
function hourWord(s, before) {
	const m = new RegExp("^(" + HOURS.join("|") + ")(\\s+o['’]?clock)?(?![\\w\\u00c0-\\u1fff\\u3040-\\ud7ff'’-])").exec(s);
	if (
		!m || /(?:^|\s)(?:look(?:s|ed|ing)?|aim(?:s|ed|ing)?|good)\s+$/i.test(before)
		|| m[1] === "one" && /(?:^|\s)(?:be|is|are|feel|all)\s+$/i.test(before)
	) return null;
	const t = said({ min: (HOURS.indexOf(m[1]) + 1) * 60, size: m[0].length, sure: false }, s), rest = s.slice(t.size);
	if (m[2] || t.sure) return t;
	if (new RegExp("^\\s*,\\s*(?:and\\s+)?(?:" + HOURS.join("|") + ")(?![\\w'’-])", "i").test(rest)) return null;
	const day = "(?:on\\s+|this\\s+|next\\s+)?(?:" + dayName + "|" + monthName
		+ "|\\d)|today|tonight|tomorrow|tmrw?|this evening|next (?:week|month)|every";
	return new RegExp(
		"^\\s*(?:$|[,;.!?)\\]\\x01\\x03]|(?:" + day + (m[1] === "one" ? "" : "|with|for") + "|at|sharp)(?![a-z])|@)", "i"
	).test(rest)
		? t
		: null;
}
/** "7 in the evening", "11 at night": this settles which 7 it is. */
function said(t, s) {
	const m = /^\s+(?:in the (morning|afternoon|evening)|at (night))(?![\w\u00c0-\u1fff\u3040-\ud7ff])/i.exec(s.slice(t.size));
	return m ? { min: inPart(t.min, m[1] ?? m[2]).min, size: t.size + m[0].length, sure: true } : t;
}
/** "2h", "1h30", "90 min", "half an hour", "2 hours 30 minutes", "3 days": seconds. */
function lengthAt(s) {
	const units = { d: 86400, h: 3600, m: 60, s: 1, w: 604800 }, unit = "(days?|d|weeks?|hours?|hrs?|h|minutes?|mins?|m|seconds?|secs?|s)";
	const long = (n, u, m) => n > 0 && n < Infinity
		? { s: Math.round(n * units[u[0].toLowerCase()]), size: m[0].length, days: /^[dw]/i.test(u) }
		: null;
	let m = at("half an? (hour|minute|day)").exec(s);
	if (m) return long(0.5, m[1], m);
	m = at("(?:an?|one|1) (hour|minute|day) and a half").exec(s);
	if (m) return long(1.5, m[1], m);
	m = at("(" + number + ") and a half " + unit).exec(s);
	if (m) return long(count(m[1]) + 0.5, m[2], m);
	// "1/2 hour", "1 1/2 h".
	m = at("(?:(\\d+)\\s+)?(\\d+)/(\\d+)\\s?(?:of an?\\s+)?" + unit).exec(s);
	if (m) return long(+(m[1] ?? 0) + m[2] / m[3], m[4], m);
	m = /^(\d+)\s?m\s?(\d{1,2})(?![\w\u00c0-\u1fff\u3040-\ud7ff:])/i.exec(s);
	if (m && +m[2] < 60) return { s: +m[1] * 60 + +m[2], size: m[0].length };
	m = /^(\d+)\s?h\s?(\d{1,2})(?:\s?m(?:in)?)?(?![\w\u00c0-\u1fff\u3040-\ud7ff:])/i.exec(s);
	if (m && +m[2] < 60) return { s: +m[1] * 3600 + +m[2] * 60, size: m[0].length };
	const one = new RegExp(
		"^(\\d+(?:[.,]\\d+)?|" + number + ")\\s?" + unit + "(?:(?![\\w\\u00c0-\\u1fff\\u3040-\\ud7ff])|(?=\\d{1,2}\\s?[ms]))", "i"
	);
	let size = 0, all = 0, rest = s, days = false;
	for (;;) {
		m = one.exec(rest);
		if (!m || /^an?$/i.test(m[1]) && m[2].length < 3) break;
		all += (numbers[m[1].toLowerCase()] ?? Number(m[1].replace(",", "."))) * units[m[2][0].toLowerCase()];
		days = days || /^[dw]/i.test(m[2]);
		size = s.length - rest.length + m[0].length;
		rest = s.slice(size).replace(/^(?:\s*,\s*|\s+and\s+|\s*)/i, "");
	}
	return size ? { s: Math.round(all), size, days } : null;
}
/**
 * "every 2 weeks on Monday and Friday until 3 March", "every last Friday", "weekdays".
 * "every 5 May" names the first day as well, which is given as `on`.
 */
function repeatAt(s, today) {
	let m, rule = null, size = 0, on = null;
	const names = dayList, listed = t => daysIn(t).map(i => CODES[i]).join(",");
	const every = n => n > 1 ? ";INTERVAL=" + n : "";
	if ((m = at("(?:every |on )?(weekdays?|workdays?)").exec(s)) && !/^weekday$|^workday$/i.test(m[0]))
		rule = "FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR";
	else if ((m = at("every weekend|(?:on )?weekends").exec(s))) rule = "FREQ=WEEKLY;BYDAY=SA,SU";
	else if (
		(m = at("(?:every|on the) (" + nthName + ") (" + dayName + ")(?: of (?:the|every|each) month)?").exec(s))
			&& (/^every/i.test(m[0]) || /month$/i.test(m[0]))
		|| (m = at("(?:every month|monthly) on the (" + nthName + ") (" + dayName + ")").exec(s))) rule = "FREQ=MONTHLY;BYDAY=" + nthOf(m[1]) + CODES[dayAt(m[2])];
	else if ((m = at("(?:every(?: (" + number + "|other))? months?|monthly) on the (?:(\\d{1,2})(?:st|nd|rd|th)|(last) day)").exec(s))
		|| (m = at("()(?:every|on the) (\\d{1,2})(?:st|nd|rd|th) of (?:the|every|each) month").exec(s))) {
		if (m[3] || +m[2] <= 31) rule = "FREQ=MONTHLY" + every(count(m[1] || "1")) + ";BYMONTHDAY=" + (m[3] ? -1 : +m[2]);
	}
	else if ((m = at("(?:every (?:(other|" + number + ") )?weeks?|weekly|fortnightly)(?: on (" + names + "))").exec(s)))
		rule = "FREQ=WEEKLY" + every(/^fort/i.test(m[0]) ? 2 : count(m[1] ?? "1")) + ";BYDAY=" + listed(m[2]);
	else if ((m = at("every (?:(other|2nd|second) )?(" + names + ")").exec(s)))
		rule = "FREQ=WEEKLY" + every(m[1] ? 2 : 1) + ";BYDAY=" + listed(m[2]);
	else if ((m = at("every (?:(other|" + number + ") )?(day|week|month|year)s?").exec(s)))
		rule = "FREQ=" + ({ d: "DAILY", w: "WEEKLY", m: "MONTHLY", y: "YEARLY" })[m[2][0].toLowerCase()] + every(count(m[1] ?? "1"));
	else if ((m = at("daily|weekly|monthly|yearly|annually|fortnightly").exec(s)))
		rule = "FREQ="
			+ ({ d: "DAILY", w: "WEEKLY", m: "MONTHLY", y: "YEARLY", a: "YEARLY", f: "WEEKLY;INTERVAL=2" })[m[0][0].toLowerCase()];
	else if ((m = at("every (?:the )?(\\d{1,2})(?:st|nd|rd|th|\\.)?(?: of)? (" + monthName + ")").exec(s)) || (m = at("every ()(" + monthName + ") (?:the )?(\\d{1,2})(?:st|nd|rd|th)?").exec(s))) {
		const mm = monthAt(m[2]), d = +(m[1] || m[3]);
		on = nearest(mm, d, today);
		// 29 February needs its own rule, or programs skip it for good after a year without one.
		if (on !== null) rule = "FREQ=YEARLY" + (mm === 2 && d === 29 ? LEAP : "");
	}
	if (!rule) return null;
	size = m[0].length;
	const more = s.slice(size), until = /^\s*,?\s*(?:until|till)\s+/i.exec(more), end = until && dateAt(more.slice(until[0].length), today);
	if (end) { rule += ";UNTIL=" + iso(end.day).replace(/-/g, ""); size += until[0].length + end.size; }
	else if ((m = /^\s*,?\s*(?:for\s+)?(\d{1,3}(?= times)|1(?= time)) times?(?![\w\u00c0-\u1fff\u3040-\ud7ff])/i.exec(more)) && +m[1]) {
		rule += ";COUNT=" + +m[1];
		size += m[0].length;
	}
	return { rule, size, on };
}
/** The first day from `from` on that fits a rule, for an event with no day of its own. */
function firstOf(rule, from) {
	const by = /BYDAY=([^;]+)/.exec(rule)?.[1], md = /BYMONTHDAY=(-?\d+)/.exec(rule)?.[1];
	for (let d = from; d < from + 800; d++) {
		const c = civil(d), n = monthLength(c.y, c.m);
		if (md && (+md > 0 ? c.d === +md : c.d === n)) return d;
		if (by && by.split(",").some(p => {
			const nth = parseInt(p) || 0;
			return CODES[weekday(d)] === p.slice(-2) && (!nth || nth > 0 && Math.ceil(c.d / 7) === nth || nth < 0 && c.d > n - 7);
		})) return d;
		if (!by && !md) return d;
	}
	return from;
}

/** Takes the first thing `find` knows out of the text, and leaves a mark in its place: \x03 for a day, \x01 for the rest. */
function take(text, find, mark = "\x01") {
	for (let i = 0; i < text.length; i++) {
		if (i && /[\w\u00c0-\u1fff\u3040-\ud7ff'’:.\/-]/.test(text[i - 1]) || /\s/.test(text[i])) continue;
		const got = find(text.slice(i), text.slice(0, i));
		if (got) return { got, text: text.slice(0, i) + mark + text.slice(i + got.size) };
	}
	return { got: null, text };
}
function tidy(s) {
	const taken = s.includes("\x01");
	// Punctuation around what was taken goes with it: "(tomorrow)", "tomorrow.", "tomorrow: tea".
	if (taken)
		s = s.replace(/[(\[{][\x01\s]*\x01[\x01\s]*[)\]}]/g, "\x01").replace(
			/[\x01\s]*\x01[\x01\s]*(?=[.!?]+(?:\s|$))/g, ""
		).replace(/^([\x01\s]*):\s/, "$1 ");
	s = s.replace(/[\x01\s]+/g, " ").replace(/\s+,/g, ",").replace(/^[\s,;–-]+|[\s,;–-]+$/g, "").trim();
	return taken && /^[\s.,;:!?()[\]{}–-]*$/.test(s) ? "" : s;
}

// A weekday that is part of a name stays in the title. Those in `held` still fall on that day.
const held = "(?:sunday\\s+(?:roasts?|school|mass|league)|friday\\s+prayers?)";
const names = new RegExp(
	"(^|\\s)(" + held
		+ "|sunday\\s+(?:best|papers?)|good\\s+friday|black\\s+friday|cyber\\s+monday|easter\\s+(?:saturday|sunday|monday)|whit\\s+monday|ash\\s+wednesday|palm\\s+sunday|maundy\\s+thursday|(?:shrove|pancake)\\s+tuesday)(?![\\w\\u00c0-\\u1fff\\u3040-\\ud7ff]|['’][a-z])",
	"gi"
);
// After these it is a day after all: "Every Sunday roast a chicken", "Saturday and Sunday roast".
const leads = new RegExp(
	"(?:^|\\s)(?:every|each|other|on|this|next|coming|from|until|till|to|by|and|" + dayName + ")\\s*$|[,–-]\\s*$", "i"
);

/**
 * Reads "Dinner with Ana tomorrow 19:30 for 2h at Luigi's". Gives null if there is no title.
 * `base` is the day meant when none is said, `now` a Date. Text in quotes is taken as it is.
 * { title, place, start, end, allDay, rule, day, said }: start and end are "2026-12-24T19:30",
 * or "2026-12-24" for whole days, where the end is the day after the last. `said` is whether
 * the text had a day, a time or a repeat in it.
 */
export function event(text, base, now) {
	const today = dayOf(now), quotes = [];
	let rest = (text || "").replace(/[\x01-\x03]/g, " ").replace(/["“”]([^"“”]*)["“”]/g, (_, q) => {
		quotes.push(q);
		return "\x02" + "x".repeat(quotes.length) + "\x02";
	});
	rest = foreign(rest);
	let ofName = null;
	rest = rest.replace(names, (all, gap, name, at) => {
		const before = rest.slice(0, at) + gap;
		if (leads.test(before)) return all;
		if (!before.trim() && new RegExp("^" + held + "$", "i").test(name)) ofName = today + (dayAt(name) - weekday(today) + 7) % 7;
		quotes.push(name);
		return gap + "\x02" + "x".repeat(quotes.length) + "\x02";
	});
	const back = s => s.replace(/\x02(x+)\x02/g, (_, x) => quotes[x.length - 1]);
	const next = (find, mark) => { const r = take(rest, find, mark); rest = r.text; return r.got; };
	let start = null, end = null, sure = true, first = null, last = null, length = null, part = "";

	const repeat = next(s => repeatAt(s, today), "\x03");
	const times = repeat && !/UNTIL|COUNT/.test(repeat.rule) && next(s => {
		const m = /^(?:for\s+)?(\d{1,3}(?= times)|1(?= time)) times?(?![\w\u00c0-\u1fff\u3040-\ud7ff])/i.exec(s);
		return m && +m[1] ? { n: +m[1], size: m[0].length } : null;
	});
	if (times) repeat.rule += ";COUNT=" + times.n;
	const whole = next(s => { const m = at("all[ -]day|the whole day").exec(s); return m && { size: m[0].length }; });
	// "24-27 December", "3 to 7 March", "Dec 24-27", "Monday to Friday".
	const days = next((s, before) => {
		// "at 9 to 10 December" is no span of days, and "Dec 24 to Dec 27" names both itself.
		if (new RegExp("(?:^|\\s)(?:at|@|" + monthName + ")\\s*$", "i").test(before)) return null;
		let m = at("(?:from\\s+)?(next\\s+)?(" + dayName + ")\\s*(?:-|–|to\\s|until\\s|till\\s)\\s*(" + dayName + ")").exec(s);
		if (m) {
			const a = dayAt(m[2]), n = (dayAt(m[3]) - a + 7) % 7,
				from = m[1] ? today - weekday(today) + 7 + a : today + (a - weekday(today) + 7) % 7;
			return n ? { from, to: from + n, size: m[0].length } : null;
		}
		// "24.12.-26.12.", "24/12-2/1"
		m = /^(?:from\s+)?(\d{1,2}\.\d{1,2}\.|\d{1,2}\/\d{1,2})\s*[-–]\s*(?=\d{1,2}([.\/])\d{1,2}(?!\d))/i.exec(s);
		if (m && m[1].includes(m[2])) {
			const a = dateAt(m[1], today), b = a && dateAt(s.slice(m[0].length), a.day);
			return b && b.day > a.day ? { from: a.day, to: b.day, size: m[0].length + b.size } : null;
		}
		m = at(
			"(?:from\\s+)?(" + monthName
			+ ")\\s+(\\d{1,2})(?:st|nd|rd|th)?\\s*(?:-|–|to|until)\\s*((\\d{1,2})(?:st|nd|rd|th)?(?:,?\\s+\\d{4})?(?![:./]\\d|\\s+(?:"
			+ monthName + ")))"
		).exec(s);
		const d = m ? dateAt(m[1] + " " + m[3], today)
			: (m = /^(from\s+)?(\d{1,2})(?:st|nd|rd|th|\.)?\s*(-|–|to|until)\s*/i.exec(s)) && (m[1] || !/until/i.test(m[3]))
				? dateAt(s.slice(m[0].length), today)
			: null;
		if (!d || !m[4] && !/[a-z]/i.test(s.slice(m[0].length, m[0].length + d.size))) return null;
		const c = civil(d.day), first = +m[2];
		return first < c.d && first > 0 ? { from: d.day - c.d + first, to: d.day, size: m[0].length + (m[4] ? 0 : d.size) } : null;
	}, "\x03");
	if (days) { first = days.from; last = days.to; }
	// From when to when: both times, "from 9 to 17", "7-9pm", "19:30–21:00".
	const span = next(s => {
		const from = /^from\s+/i.exec(s), hour = /^(?:at\s+|@\s*)/i.exec(s),
			dots = hour && /^(\d{1,2}\.\d{2})\s*(?:-|–|—|to|until|till)\s*(.*)$/i.exec(s.slice(hour[0].length));
		// "at 9.30-11.15"
		if (dots) {
			const a = dotted(dots[1]), b = dotted(dots[2]) ?? timeAt(dots[2], false);
			if (a && b) return { a, b, size: s.length - dots[2].length + b.size };
		}
		const a = timeAt(s.slice(from?.[0].length ?? 0), "span");
		if (!a) return null;
		let n = (from?.[0].length ?? 0) + a.size;
		const to = /^\s*(?:-|–|—|to|until|till)\s*/i.exec(s.slice(n)), then = to && s.slice(n + to[0].length),
			b = to && (timeAt(then, true) ?? (a.sure ? dotted(then) : null));
		if (!b || !(from || a.sure || b.sure)) return null;
		// "10:00 until 18 October 21:20": the 18 is a day, not an hour.
		if (!b.sure && at("\\s+(?:" + monthName + ")").test(s.slice(n + to[0].length + b.size))) return null;
		n += to[0].length + b.size;
		// In "7-9pm" both are in the evening.
		if (!a.sure && /p\.?m/i.test(s.slice(0, n)) && a.min < 720 && a.min + 720 < b.min) a.min += 720;
		return { a, b, size: n };
	});
	if (span) { start = span.a.min; end = span.b.min; sure = span.a.sure || span.b.sure; }
	const soon = start === null && next(s => {
		const m = /^in\s+/i.exec(s), l = m && lengthAt(s.slice(m[0].length));
		return l && !l.days && l.s < 3e9 ? { s: l.s, size: m[0].length + l.size } : null;
	});
	const long = next(s => {
		const m = /^for\s+/i.exec(s), l = m && lengthAt(s.slice(m[0].length));
		return l && l.s && l.s < 3e9 ? { s: l.s, days: l.days, size: m[0].length + l.size } : null;
	});
	if (long) length = long;
	// "until 3 March 10:00", "until 21:00": where it ends.
	const stop = next(s => {
		const m = /^(?:until|till|to|-|–)\s+/i.exec(s);
		if (!m) return null;
		let n = m[0].length;
		const d = dateAt(s.slice(n), today);
		if (d) n += d.size;
		const gap = d ? /^\s*(?:at\s+)?/i.exec(s.slice(n))[0].length : 0, t = timeAt(s.slice(n + gap), false);
		if (!d && !t) return null;
		return { day: d?.day ?? null, min: t?.min ?? null, size: n + (t ? gap + t.size : 0) };
	});
	if (stop) { last = stop.day; if (stop.min !== null) end = stop.min; }
	if (start === null && !soon) {
		// "2h" may also be a length, so "19:30" is looked for first, and under 6h needs an "at".
		const time = hours => next((s, before) => {
			const m = /^(?:at|@|from)\s*/i.exec(s), n = m?.[0].length ?? 0,
				t = timeAt(s.slice(n), !!m) ?? (/^(?:at\s|@)/i.test(s) ? dotted(s.slice(n)) ?? hourWord(s.slice(n), before) : null),
				h = t && !m && /^\d+h$/i.test(s.slice(0, t.size));
			return t && !(h && (!hours || t.min < 360)) ? { min: t.min, sure: t.sure, size: n + t.size } : null;
		});
		const t = time(false) ?? time(true);
		if (t) { start = t.min; sure = t.sure; }
	}
	if (first === null) {
		const d = next((s, before) => {
			const f = /^from\s+/i.exec(s)?.[0].length ?? 0, d = dateAt(s.slice(f), today, before);
			return d && { day: d.day, part: d.part, size: f + d.size };
		}, "\x03");
		if (d) { first = d.day; part = d.part; }
		else if (repeat?.on) first = repeat.on;
		else if (ofName !== null) first = ofName;
	}
	// What follows right after the day: "tomorrow 9", "Friday evening at 7", "tonight 8-10".
	if (!soon) {
		const m = /\x03(?:\s+(morning|afternoon|evening|night))?(?:\s+(\d{1,2})(?:\s*(?:-|–|to)\s*(\d{1,2}))?(?:\s+o['’]?clock)?(?=\s*(?:$|[\x01\x03]|[.!?](?:\s|$)|at\s|@)))?/i.exec(rest);
		const hour = m?.[2] && start === null && +m[2] < 24 && +(m[3] ?? 0) < 24
			&& !/MONTHLY|YEARLY/.test(first === null && repeat ? repeat.rule : "");
		if (hour) { start = +m[2] * 60; sure = false; if (m[3]) end = +m[3] * 60; }
		if (m && start !== null && m[1]) part = m[1];
		if (m && start !== null && (hour || m[1]))
			rest = rest.slice(0, m.index) + "\x01" + (hour ? "" : m[2] ? " " + m[0].slice(m[0].indexOf(m[1]) + m[1].length) : "")
				+ rest.slice(m.index + m[0].length);
	}
	rest = rest.replace(/\x03/g, "\x01");
	// The place: "at" or "@" and what follows, up to the next mark.
	let place = "";
	const where = /(^|[\s\x01])(?:at\s+|@\s*)([^\x01]+)/i.exec(rest);
	if (where) { place = tidy(where[2]); rest = rest.slice(0, where.index) + "\x01" + rest.slice(where.index + where[0].length); }
	let title = back(tidy(rest));
	place = back(place);
	if (!title && place) { title = place; place = ""; }

	// "at 7" and "at 3" are in the afternoon or evening; twelve and one "tonight" are after midnight.
	let late = false;
	if (start !== null && !sure) {
		const a = part ? inPart(start, part) : { min: start >= 60 && start < 420 && !(end >= 720) ? start + 720 : start };
		start = a.min; late = !!a.next;
		// "from 9 to 5", and the end of an evening.
		if (end !== null && end <= start && end < 720 && end + 720 > start) end += 720;
	} else if (start !== null && /evening|night/i.test(part) && start < 300) late = true;
	const minute = now.getHours() * 60 + now.getMinutes();
	// "in 40 minutes" counts real minutes, also in the night when the clocks change.
	if (soon) {
		const t = new Date(Math.floor(now.getTime() / 60000) * 60000 + Math.ceil(soon.s / 60) * 60000);
		first = dayOf(t);
		start = t.getHours() * 60 + t.getMinutes();
	}
	if (late && first !== null && !repeat && !(first === today && minute < start)) first++;
	const said = first !== null;
	if (first === null) first = base ?? today;
	if (!said && start !== null && first === today && start <= minute) first++;
	if (!said && repeat) first = firstOf(repeat.rule, first);
	const allDay = start === null || !!whole;
	const out = {
		title, place, rule: repeat?.rule ?? "", allDay, day: first, said: said || start !== null || !!repeat || !!length || !!whole
	};
	if (allDay) {
		const n = length?.days ? Math.max(1, Math.round(length.s / 86400)) : last !== null && last >= first ? last - first + 1 : 1;
		out.start = iso(first); out.end = iso(first + n);
	} else {
		let to, on = first;
		if (length) { to = start + Math.max(1, Math.round(length.s / 60)); on += Math.floor(to / 1440); to %= 1440; }
		else if (end !== null) { to = end; on = last !== null && last >= first ? last : end <= start ? first + 1 : first; }
		else if (last !== null && last > first) { to = start; on = last; }
		else { to = start + 60; on += Math.floor(to / 1440); to %= 1440; }
		if (on === first && to < start) on++;
		out.start = iso(first, start); out.end = iso(on, to);
	}
	return title ? out : null;
}

const list = all => all.length < 2 ? all.join("") : all.slice(0, -1).join(", ") + " and " + all[all.length - 1];
const nth = n => n === -1 ? "last" : NTH[n - 1];
const th = n => n + (n % 10 === 1 && n !== 11 ? "st" : n % 10 === 2 && n !== 12 ? "nd" : n % 10 === 3 && n !== 13 ? "rd" : "th");
/** A rule in words that event() can read back, or "" if there are none for it. */
export function rule(text, today) {
	const r = {};
	for (const p of (text || "").split(";").filter(Boolean)) r[p.split("=")[0]] = p.split("=")[1];
	if (r.FREQ === "YEARLY" && r.BYMONTH) {
		if (r.BYMONTH !== "2" || r.BYMONTHDAY !== "29" || r.BYDAY || r.INTERVAL) return "";
		r.leap = true;
		delete r.BYMONTH; delete r.BYMONTHDAY;
	}
	const known = ["leap", "FREQ", "INTERVAL", "BYDAY", "BYMONTHDAY", "UNTIL", "COUNT", "WKST"];
	if (!r.FREQ || Object.keys(r).some(k => !known.includes(k))) return "";
	const n = Number(r.INTERVAL ?? 1), by = r.BYDAY?.split(","),
		unit = { DAILY: "day", WEEKLY: "week", MONTHLY: "month", YEARLY: "year" }[r.FREQ];
	let out = "every " + (r.leap ? "29 February" : n === 1 ? unit : n === 2 ? "other " + unit : n + " " + unit + "s");
	if (r.FREQ === "WEEKLY" && by) {
		if (by.some(d => d.length !== 2)) return "";
		const at = by.map(d => CODES.indexOf(d)).sort((a, b) => a - b), names = list(at.map(i => DAYS[i]));
		out = n === 1 ? at.join() === "0,1,2,3,4" ? "every weekday" : at.join() === "5,6" ? "every weekend" : "every " + names
			: out + " on " + names;
	} else if (r.FREQ === "MONTHLY" && by && !r.BYMONTHDAY) {
		const i = parseInt(by[0]);
		if (by.length > 1 || !i || i < -1 || i > 5 || n > 1) return "";
		out += " on the " + nth(i) + " " + DAYS[CODES.indexOf(by[0].slice(-2))];
	} else if (r.FREQ === "MONTHLY" && r.BYMONTHDAY && !by) {
		const d = Number(r.BYMONTHDAY);
		if (!(d >= 1 && d <= 31 || d === -1)) return "";
		out += " on the " + (d < 0 ? "last day" : th(d));
	} else if (by || r.BYMONTHDAY) return "";
	if (r.UNTIL) { const u = r.UNTIL; out += " until " + date(day(+u.slice(0, 4), +u.slice(4, 6), +u.slice(6, 8)), today); }
	if (r.COUNT) out += " " + r.COUNT + (+r.COUNT === 1 ? " time" : " times");
	return out;
}
/** "24 December", with the year if it would be read as another one without. */
export function date(n, today) {
	const c = civil(n);
	return c.d + " " + MONTHS[c.m - 1] + (nearest(c.m, c.d, today) === n ? "" : " " + c.y);
}
/** An event as text that event() reads back as the same one. */
export function say(e, now) {
	const today = dayOf(now), all = e.start.length === 10;
	const at = s => ({ day: day(+s.slice(0, 4), +s.slice(5, 7), +s.slice(8, 10)), time: s.slice(11, 16) });
	const a = at(e.start), b = at(e.end);
	const when = all ? date(a.day, today) + (b.day - a.day > 1 ? " until " + date(b.day - 1, today) : "")
		: date(a.day, today) + " " + a.time
			+ (b.day === a.day || b.day === a.day + 1 && b.time <= a.time ? "-" + b.time : " until " + date(b.day, today) + " " + b.time);
	const again = rule(e.rule, today);
	const write = (t, p) => [t, when, p ? "at " + p : "", again].filter(Boolean).join(" ");
	const quote = s => s ? '"' + s.replace(/["“”]/g, "'") + '"' : "";
	for (const s of [write(e.title, e.place), write(quote(e.title), e.place), write(quote(e.title), quote(e.place))]) {
		const got = event(s, a.day, now);
		if (
			got && got.title === e.title && got.place === (e.place || "") && got.start === e.start && got.end === e.end
			&& got.rule === (again ? e.rule : "")
		) return s;
	}
	return write(quote(e.title), quote(e.place));
}

/** "12m tea", "tea 1h30", "90s", "25": { seconds, name }, or null. A number alone is minutes. */
export function timer(text) {
	const t = (text || "").trim().replace(/^(?:for|in)\s+/i, "");
	let { got, text: rest } = take(t, s => {
		const m = /^(\d{1,2}):(\d{2})(?::(\d{2}))?(?![\w\u00c0-\u1fff\u3040-\ud7ff])/.exec(s);
		return m ? { s: m[3] ? +m[1] * 3600 + +m[2] * 60 + +m[3] : +m[1] * 60 + +m[2], size: m[0].length } : lengthAt(s);
	});
	if (!got) ({ got, text: rest } = take(t, s => {
		const m = /^(\d{1,4}(?:[.,]\d+)?)(?![\w/\u00c0-\u1fff\u3040-\ud7ff])/.exec(s);
		return m && { s: Math.round(Number(m[1].replace(",", ".")) * 60), size: m[0].length };
	}));
	if (!got || got.s < 1 || got.s > 86400) return null;
	const name = tidy(rest).replace(/^for\s+/i, "");
	// An address stays as it was written.
	return { seconds: got.s, name: /^\S+[./]\S/.test(name) ? name : name.charAt(0).toUpperCase() + name.slice(1) };
}
const lasting = /^\d+(?:[.,]\d|\s?m(?:in(?:ute)?s?)?(?![\w.])|\s?s(?:ec(?:ond)?s?)?(?![\w.]))/i;
/** "7:30 weekdays gym": { minutes, days (0 is Monday; none means once), name }, or null. */
export function alarm(text) {
	let r = take(foreign(text || "").trim(), s => {
		let m = at("(?:every ?day|daily)").exec(s);
		if (m) return { days: [0, 1, 2, 3, 4, 5, 6], size: m[0].length };
		if ((m = at("(?:every |on )?(?:weekdays?|workdays?)").exec(s))) return { days: [0, 1, 2, 3, 4], size: m[0].length };
		if ((m = at("(?:every |on )?weekends?").exec(s))) return { days: [5, 6], size: m[0].length };
		m = at("(?:every |on )?" + dayList).exec(s);
		return m && { days: daysIn(m[0]), size: m[0].length };
	});
	const days = r.got?.days ?? [];
	// "7:15" is tried before "7 15", and "at 7" before any other number: "Room 5 at 7". Then "7.30", then "7".
	const time = kind => take(r.text, (s, before) => {
		const m = /^at\s+/i.exec(s), n = m?.[0].length ?? 0, apart = /^(\d{1,2}) ([0-5]\d)(?=\s*$)/.exec(s.slice(n));
		if (kind === 1) return apart && +apart[1] < 24 ? { min: +apart[1] * 60 + +apart[2], size: n + apart[0].length } : null;
		// "7.30 gym": here a number with a point is a time without an "at", unless it is a price or a length.
		if (kind === 3) {
			const t = /[%€$£¥]\s?$/.test(before) ? null : dotted(s);
			return t && !/^\s?(?:h(?:ou)?rs?|hours?|min(?:ute)?s?|s(?:ec(?:ond)?s?)?)(?![\w.])/i.test(s.slice(t.size)) ? { min: t.min, size: t.size } : null;
		}
		// "5 min" and "5,5" are no time of the day: better none than 05:00.
		if (kind === 4 && (lasting.test(s) || /\d[.,]$/.test(before))) return null;
		const t = kind === 2 && !m ? null
			: timeAt(s.slice(n), kind > 1) ?? (kind === 2 ? dotted(s.slice(n)) ?? hourWord(s.slice(n), before) : null);
		return t && { min: t.min, size: n + t.size };
	});
	r = [0, 1, 2, 3, 4].map(time).find(x => x.got);
	if (!r) return null;
	const name = tidy(r.text);
	return { minutes: r.got.min, days, name: name.charAt(0).toUpperCase() + name.slice(1) };
}
/** The days of an alarm in words. */
export function onDays(days) {
	const at = (days ?? []).join();
	return !at ? "Once" : at === "0,1,2,3,4,5,6" ? "Every day" : at === "0,1,2,3,4" ? "Weekdays" : at === "5,6" ? "Weekends"
		: days.length === 1 ? "Every " + DAYS[days[0]] : days.map(d => DAYS[d].slice(0, 3)).join(", ");
}
/** When an alarm rings next after a Date, in milliseconds. It goes by the clock, not by steps of 24 hours. */
export function rings(minutes, days, after) {
	for (let i = 0; i < 9; i++) {
		const n = dayOf(after) + i, c = civil(n), t = new Date(c.y, c.m - 1, c.d, Math.floor(minutes / 60), minutes % 60).getTime();
		if (t > after.getTime() && (!days?.length || days.includes(weekday(n)))) return t;
	}
	return 0;
}

/** A length to the minute, in two parts at most: "2 h 5 min", "40 min", "3 days". */
export function length(ms) {
	const m = Math.max(0, Math.round(ms / 60000)), h = Math.floor(m / 60), d = Math.floor(h / 24);
	if (d >= 2 || d && !(h % 24)) return d + (d === 1 ? " day" : " days");
	return h ? h + " h" + (m % 60 ? " " + m % 60 + " min" : "") : m + " min";
}
/** When an event begins, in words: "in 12 min", "now", "tomorrow", "in 3 days", "over". */
export function when(e, now) {
	const start = new Date(e.start), today = dayOf(new Date(now)), by = dayOf(start) - today;
	if (e.end <= now && e.end > e.start || e.start < now - 60000 && e.end === e.start) return "over";
	if (e.start <= now) return e.allDay ? "all day" : "now";
	if (!e.allDay && (by === 0 || e.start - now < 6 * 36e5))
		return "in " + (
			e.start - now < 60000 ? "a moment"
			: length(e.start - now > 108e5 ? Math.round((e.start - now) / 36e5) * 36e5 : Math.ceil((e.start - now) / 60000) * 60000)
		);
	return by === 1 ? "tomorrow" : by < 14 ? "in " + by + " days" : by < 60 ? "in " + Math.round(by / 7) + " weeks"
		: "in " + Math.round(by / 30.4) + " months";
}

/** The height of the sun over a place in degrees, right to about one; below 0 it has set. */
export function sun(lat, lon, ms) {
	const d = ms / 864e5 - 10957.5, r = Math.PI / 180;
	const g = (357.529 + 0.98560028 * d) * r, l = (280.459 + 0.98564736 * d + 1.915 * Math.sin(g) + 0.02 * Math.sin(2 * g)) * r;
	const e = 23.439 * r, dec = Math.asin(Math.sin(e) * Math.sin(l)), ra = Math.atan2(Math.cos(e) * Math.sin(l), Math.cos(l));
	const turn = ((18.697374558 + 24.06570982441908 * d) * 15 + lon) * r - ra;
	return Math.asin(Math.sin(lat * r) * Math.sin(dec) + Math.cos(lat * r) * Math.cos(dec) * Math.cos(turn)) / r;
}
/** A difference in time, in words: "+8 h", "−3½ h", "same time". */
export function apart(seconds) {
	const m = Math.round(Math.abs(seconds) / 60);
	return !m ? "same time"
		: (seconds < 0 ? "−" : "+") + (Math.floor(m / 60) || "") + ({ 0: "", 15: "¼", 30: "½", 45: "¾" }[m % 60] ?? ":" + two(m % 60))
			+ " h";
}

// How many ms after `at` a count changes that was last shown as it stood at `now`: one that goes down to `end`, and one
// that goes up from `start`. Where the change has gone by unseen between the two moments, it is due: 0.
export function falls(end, now, at) { return Math.max(0, end - (Math.ceil((end - now) / 1000) - 1) * 1000 - at); }
export function rises(start, now, at) { return Math.max(0, start + (Math.floor((now - start) / 1000) + 1) * 1000 - at); }
