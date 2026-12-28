// To-dos: reading them from plain words, their order, repeating ones, and days in a row.
// Without Qt, so that node can test it:
//   node --test quickshell/.config/quickshell/island/tests/tasks.test.mjs
//
// A to-do is { id, name, done } and, where it has them: day (since 1970, as in
// words.mjs), time (minutes of the day), some (true: some day), important, rule
// (as in a calendar), at (when it was done), next (id of the repeat made when it was done).
// The days and times are read by words.mjs, as an event's are.
import * as Words from "./words.mjs";

// A day far off, passed as "today" to words.mjs to tell whether the text named a day.
const FAR = 100000;
const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const DAYS = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const CODES = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];
const part = (rule, name) => new RegExp("(?:^|;)" + name + "=([^;]+)").exec(rule ?? "")?.[1];

/** Whether these words begin with a day or a time: "Friday", "5 pm", not "page 40". */
function begins(words, now) {
	const first = words.split(/\s+/)[0], e = Words.event("zz " + words, FAR, now);
	return !!e && (e.day !== FAR || !e.allDay) && e.title.split(/\s+/)[1] !== first;
}

/**
 * "Call the bank tomorrow 10:00 !": { name, day, time, some, important, rule }, or null
 * if it is empty. Text in quotes is taken as it is, and words that are not a day or a
 * time stay in the name: "Read for 30 min".
 */
export function read(text, now) {
	const kept = [], today = Words.dayOf(now);
	const keep = s => { kept.push(s); return "\ue000".repeat(kept.length) + "\ue001"; };
	const back = s => s.replace(/(\ue000+)\ue001/g, (_, x) => kept[x.length - 1]);
	let t = (text ?? "").replace(/[\x01\x02\ue000\ue001]/g, " ").replace(/["“”]([^"“”]*)["“”]/g, (_, q) => keep(q));
	const bare = t.replace(/(^|\s)!+(?=\s|$)|!+\s*$/g, "$1"), important = bare !== t;
	t = bare.replace(/\s+/g, " ").trim();
	if (!back(t).trim()) return null;
	const some = /^(?:some ?day|sometime)(?:[:,]\s*|\s+)(?=\S)|\s+(?:some ?day|sometime)$/i;
	const whole = { name: back(t).trim(), day: null, time: null, some: false, important, rule: "" };
	if (some.test(t)) return Object.assign(whole, { name: back(t.replace(some, "")).trim(), some: true });
	// A length ("for 30 min") is not a time.
	t = t.replace(
		/(^|\s)(for (?:an?|one|two|three|half an|\d+(?:[.,]\d+)?)\s?(?:h|hours?|m|min|mins|minutes?|days?|weeks?|months?)(?: and a half)?)(?=\s|$)/gi,
		(_, a, b) => a + keep(b)
	);
	// "by Friday", "due 5 March", "until 17:00": drop the first word along with the day.
	const by = /(^|\s)(by|due|before|until|till)\s+(?=\S)/gi;
	for (let m; (m = by.exec(t));) {
		const start = m.index + m[1].length, rest = t.slice(m.index + m[0].length), head = t.slice(0, start);
		if (/^(until|till)$/i.test(m[2]) && /(every|daily|weekly|monthly|yearly|weekdays)/i.test(head)) continue;
		const at = /^\d{1,2}(?=\s*$|\s+(?:today|tomorrow|on)\b)/i.test(rest) ? "at " : "";
		if (at || begins(rest, now)) { t = head + at + rest; by.lastIndex = start; }
	}
	let e = Words.event(t, FAR, now);
	if (!e || !e.said || e.day === FAR && e.allDay && !e.rule) {
		// No day or time, so the whole text is the name; "at the shop" is not taken out as a place.
		return Object.assign(whole, { name: back(t).trim() });
	}
	const time = e.allDay ? null : Number(e.start.slice(11, 13)) * 60 + Number(e.start.slice(14, 16));
	const name = back(e.title + (e.place ? " at " + e.place : "")).trim();
	let day = e.day, rule = e.rule;
	// A time without a day is the next time the clock shows it.
	if (rule || day >= FAR) day = Words.event(t, today, now).day;
	// "Every month" keeps its day of the month, also after a shorter February.
	if (/FREQ=MONTHLY/.test(rule) && !/;BY/.test(rule)) rule += ";BYMONTHDAY=" + Words.civil(day).d;
	// A leap day also stays one, after the years without it.
	const c = Words.civil(day ?? today);
	if (/FREQ=YEARLY/.test(rule) && !/;(?:BY|INTERVAL)/.test(rule) && c.m === 2 && c.d === 29)
		rule = rule.replace("FREQ=YEARLY", "FREQ=YEARLY" + Words.LEAP);
	return { name, day, time, some: false, important, rule };
}

/** The to-do as text that read() turns back into the same to-do. */
export function say(t, now) {
	const today = Words.dayOf(now), by = (t.day ?? today) - today, again = Words.rule(t.rule, today);
	const day = t.day == null ? "" : by === 0 ? "today" : by === 1 ? "tomorrow" : Words.date(t.day, today);
	const time = t.time == null ? "" : Words.clock(t.time);
	const plain = '"' + t.name.replace(/["“”]/g, "'") + '"';
	for (const name of [t.name, plain]) for (const when of again || t.time != null ? ["", day] : [day]) {
		const s = [name, when, time, again, t.some ? "some day" : "", t.important ? "!" : ""].filter(Boolean).join(" "), r = read(s, now);
		if (
			r && r.name === t.name && r.day === (t.day ?? null) && r.time === (t.time ?? null) && r.some === !!t.some
			&& r.important === !!t.important && r.rule === (t.rule ?? "")
		) return s;
	}
	return [plain, day, time, again, t.some ? "some day" : "", t.important ? "!" : ""].filter(Boolean).join(" ");
}

/** A day in a word: "Today", "Friday", "24 Dec". In the past week: "Since Friday". */
export function dayWord(n, today) {
	const by = n - today, c = Words.civil(n);
	if (by === 0) return "Today";
	if (by === 1) return "Tomorrow";
	if (by === -1) return "Yesterday";
	if (by > 1 && by < 7) return DAYS[Words.weekday(n)];
	if (by < 0 && by > -7) return "Since " + DAYS[Words.weekday(n)];
	return c.d + " " + MONTHS[c.m - 1] + (c.y === Words.civil(today).y || by > 0 && by < 300 ? "" : " " + c.y);
}
/** What read() understood, piece by piece, to show while typing. */
export function understood(t, now) {
	if (!t) return [];
	const out = [];
	if (t.day !== null && t.day !== undefined) out.push({ kind: "day", symbol: "event", text: dayWord(t.day, Words.dayOf(now)) });
	if (t.time !== null && t.time !== undefined) out.push({ kind: "time", symbol: "notifications", text: Words.clock(t.time) });
	if (t.rule) out.push({ kind: "rule", symbol: "repeat", text: again(t.rule, Words.dayOf(now)) });
	if (t.some) out.push({ kind: "some", symbol: "bedtime", text: "Some day" });
	if (t.important) out.push({ kind: "important", symbol: "priority_high", text: "Important" });
	return out;
}
export function again(rule, today) { const s = Words.rule(rule, today); return s.charAt(0).toUpperCase() + s.slice(1); }

/** When a to-do is due, in milliseconds (local time), or 0. */
export function due(t) {
	if (t.done || t.day == null || t.time == null) return 0;
	const c = Words.civil(t.day);
	return new Date(c.y, c.m - 1, c.d, Math.floor(t.time / 60), t.time % 60).getTime();
}

const fits = (rule, from, d) => {
	const a = Words.civil(from), b = Words.civil(d), n = Number(part(rule, "INTERVAL") ?? 1), by = part(rule, "BYDAY")?.split(","),
		md = Number(part(rule, "BYMONTHDAY") ?? 0);
	const last = Words.monthLength(b.y, b.m);
	switch (part(rule, "FREQ")) {
	case "DAILY": return (d - from) % n === 0;
	case "WEEKLY": return ((d - Words.weekday(d)) - (from - Words.weekday(from))) / 7 % n === 0
		&& (by ? by.includes(CODES[Words.weekday(d)]) : Words.weekday(d) === Words.weekday(from));
	case "MONTHLY":
		if ((b.y * 12 + b.m - a.y * 12 - a.m) % n) return false;
		if (by) {
			const k = parseInt(by[0]);
			return CODES[Words.weekday(d)] === by[0].slice(-2) && (k > 0 ? Math.ceil(b.d / 7) === k : b.d > last - 7);
		}
		return b.d === (md < 0 ? last : Math.min(last, md || a.d));
	case "YEARLY": return (b.y - a.y) % n === 0 && b.m === Number(part(rule, "BYMONTH") ?? a.m) && b.d === Math.min(last, md || a.d);
	}
	return false;
};
/** When a repeating to-do comes next, after today and after its own day: { day, rule }, or null. */
export function following(t, today) {
	if (!t.rule) return null;
	const count = Number(part(t.rule, "COUNT") ?? 0), until = part(t.rule, "UNTIL"), from = t.day ?? today;
	if (count === 1) return null;
	const end = until ? Words.day(+until.slice(0, 4), +until.slice(4, 6), +until.slice(6, 8)) : Infinity;
	for (let d = Math.max(from, today) + 1; d <= end && d < Math.max(from, today) + 3700; d++)
		if (fits(t.rule, from, d)) return { day: d, rule: count ? t.rule.replace(/COUNT=\d+/, "COUNT=" + (count - 1)) : t.rule };
	return null;
}

/** Its group. Without a day it counts as today. */
export function group(t, today) { return t.done ? "done" : t.some ? "some" : (t.day ?? today) > today ? "coming" : "today"; }
export const GROUPS = [
	{ name: "today", title: "Today" }, { name: "coming", title: "Coming" }, { name: "some", title: "Some day" },
	{ name: "done", title: "Done" }
];
/** The groups that are not empty, in the order shown: { name, title, list, count }. */
export function groups(all, today, most) {
	return GROUPS.map(g => {
		let list = all.filter(t => group(t, today) === g.name);
		// Coming is sorted by day and time; the order set by hand only counts among equals.
		if (g.name === "coming")
			list = list.map((t, i) => [t, i]).sort(
				(a, b) => a[0].day - b[0].day || (a[0].time ?? -1) - (b[0].time ?? -1) || a[1] - b[1]
			).map(x => x[0]);
		if (g.name === "done")
			list = list.map((t, i) => [t, i]).sort((a, b) => (b[0].at ?? 0) - (a[0].at ?? 0) || b[1] - a[1]).map(x => x[0]);
		return Object.assign({ count: list.length }, g, { list: g.name === "done" && most ? list.slice(0, most) : list });
	}).filter(g => g.count);
}
/** Moves it one place up or down within its group. The same list if it cannot move. */
export function moved(all, id, by, today) {
	const t = all.find(t => t.id === id), g = t && !t.done && groups(all, today).find(g => g.list.includes(t));
	const other = g?.list[g.list.indexOf(t) + by];
	if (!other || g.name === "coming" && (other.day !== t.day || (other.time ?? -1) !== (t.time ?? -1))) return all;
	const next = all.slice(), a = all.indexOf(t), b = all.indexOf(other);
	next[a] = other; next[b] = t;
	return next;
}
/**
 * The list after to-do `id` is dropped at `index` of a group ("today", "coming" or "some"),
 * counted without itself. The same list if that changes nothing or is not possible. In another
 * group it gets a day that fits: in Coming, the day of the one above it.
 */
export function dropped(all, id, name, index, today) {
	const t = all.find(t => t.id === id), from = t && group(t, today);
	if (!t || t.done || name === "done" || name === "some" && t.rule) return all;
	const list = (groups(all, today).find(g => g.name === name)?.list ?? []).filter(x => x !== t);
	const at = Math.max(0, Math.min(list.length, index)), above = list[at - 1], below = list[at];
	let what = {};
	if (name === "some" && from !== "some") what = { day: null, time: null, some: true };
	if (name === "today" && from !== "today") what = { day: today, some: false };
	if (name === "coming" && (from !== "coming" || (above || below) && above?.day !== t.day && below?.day !== t.day))
		what = { day: (above ?? below)?.day ?? today + 1, some: false };
	const next = all.filter(x => x !== t);
	next.splice(below ? next.indexOf(below) : above ? next.indexOf(above) + 1 : next.length, 0, Object.assign({}, t, what));
	const order = l => (groups(l, today).find(g => g.name === name)?.list ?? []).map(x => x.id).join();
	return from === name && !Object.keys(what).length && order(next) === order(all) ? all : next;
}
/** Sooner (-1) or later (1): today, tomorrow, in a week, some day. */
export function slid(t, by, today) {
	const at = t.some ? Infinity : t.day ?? today, steps = [today, today + 1, today + 7, ...(t.rule ? [] : [Infinity])];
	const to = by > 0 ? steps.find(s => s > at) : steps.filter(s => s < at).pop();
	if (to === undefined) return null;
	return to === Infinity ? { day: null, time: null, some: true } : { day: to, some: false };
}

/** Days in a row up to today, or up to yesterday while today is still open. "has" says whether a day counts. */
export function streak(has, today) {
	let n = has(today) ? 1 : 0;
	for (let d = today - 1; has(d); d--) n++;
	return n;
}
const NUMBERS = ["", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten"];
/** The same in kind words: a day off is nothing to scold for. */
export function kindly(has, today) {
	const n = streak(has, today), days = NUMBERS[n] ?? String(n);
	if (!n) return has(today - 2) || has(today - 3) ? "Rested, and ready again" : "A good day to begin";
	if (!has(today)) return n === 1 ? "You did some yesterday" : days + " days in a row, and today is open";
	return n === 1 ? "Today is a start" : days + " days in a row";
}
/** The numbers of this week, Monday to Sunday, from a table by day. */
export function columns(table, today) {
	const mon = today - Words.weekday(today);
	return [0, 1, 2, 3, 4, 5, 6].map(i => table?.[mon + i] ?? 0);
}
/** "1 h 5 min", "40 min". */
export function lasted(seconds) {
	const m = Math.round(seconds / 60), h = Math.floor(m / 60);
	return (h ? h + " h" : "") + (m % 60 || !h ? (h ? " " : "") + m % 60 + " min" : "");
}
