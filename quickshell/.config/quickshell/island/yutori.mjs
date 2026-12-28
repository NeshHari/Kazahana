// Whether a machine keeps up, by how long the pictures of its movements take (Yutori.qml).

// few, many      frames a movement needs to be judged at its end; after `many` it is judged as it goes
// slow, fine     the share of late frames above which a movement is bad, and below which it is good
// bad, good      how many bad ones in a row lead one step down, and how many good ones back up
// wait, longest  how long to stay down before going back up, at first and at most, in ms
// steps          how many steps down there are
export const SEEN = { few: 4, many: 120, slow: 0.4, fine: 0.1, bad: 3, good: 8, wait: 60000, longest: 3600000, steps: 2 };
export function watch() { return { step: 0, fresh: true, n: 0, late: 0, quick: 1, bad: 0, good: 0, wait: SEEN.wait, at: 0, share: 0 }; }

/** One frame came `seconds` after the one before. True after `many`, so that something that never stops is judged too. */
export function count(w, seconds) {
	// The first frame comes after a rest, however long that was.
	if (w.fresh) { w.fresh = false; return false; }
	if (!(seconds > 0)) return false;
	w.n++;
	// `quick` is the shortest time so far: a screen that shows 30 a second is not late.
	if (seconds > 0.004) w.quick = Math.min(w.quick, seconds);
	if (seconds > (w.quick < 0.02 ? 0.028 : 0.045)) w.late++;
	return w.n >= SEEN.many;
}

/** Whether there is room to keep what is drawn ahead, some 80 MB, by what /proc/meminfo says: a share of the whole, or that many GB
 *  on a large machine, as Watari has it (watari/src/yutori.rs, tight). No if that cannot be read. */
export const ROOM = { share: 0.15, most: 1.5 };
export function roomy(meminfo) {
	const of = name => Number(new RegExp("^" + name + ":\\s+(\\d+) kB", "m").exec(meminfo ?? "")?.[1] ?? NaN);
	return of("MemAvailable") >= Math.min(ROOM.share * of("MemTotal"), ROOM.most * 1024 * 1024);
}

export function forget(w) { w.fresh = true; w.n = w.late = 0; }

/** A movement is over, at `now` in ms. Returns how many steps down it is now. */
export function judge(w, now) {
	const n = w.n, late = w.late;
	w.fresh = true;
	// Too few to judge by. They are kept for the next movement, as a very slow machine may never
	// draw more in one.
	if (n < SEEN.few) return w.step;
	w.n = w.late = 0;
	w.share = late / n;
	if (late > n * SEEN.slow) { w.bad++; w.good = 0; } else { w.bad = 0; if (late < n * SEEN.fine) w.good++; }
	if (w.bad >= SEEN.bad && w.step < SEEN.steps) {
		w.bad = 0;
		// Down again soon after coming back up: wait longer before the next try.
		if (w.back && now - w.at < SEEN.wait) w.wait = Math.min(SEEN.longest, w.wait * 4);
		w.at = now; w.back = false; w.step++;
	} else if (w.good >= SEEN.good && w.step > 0 && now - w.at > w.wait) { w.good = 0; w.at = now; w.back = true; w.step--; }
	return w.step;
}

// ---- What is made ahead.
//
// A widget is made ahead or it is not: letting go of it is of no use. Of some 70 MB that all of them take, 2 to 8 came back
// once they were gone, with their files and all that gc() finds. Some 55 MB are really let go of, but they lie scattered in
// pages that hold something of what stays, and only whole pages go back. And they cost much the same, 13 to 48 ms at the first opening
// and 1 to 12 MB each: so what is likely to be opened comes first, and no sum of costs does better.
// What does come back is the window under the bar with all that is drawn ahead in it, 100 MB and more: that goes where memory
// is short, and comes again (Bar.qml, Shabon.qml).

// What is not opened by its own name: "any" is with every panel, the others with the one that is named here.
const WITH = { glass: "any", shade: "any", bubbles: "wallpapers", scenes: "wallpapers" };
// These keep some 80 MB, a widget a few. A panel that is only read ahead keeps next to nothing, all together less than one MB.
const LARGE = ["bubbles", "scenes"];

/** What Watari says of the machine, one line in a file; null if that is not there or says something else. */
export function heard(text) {
	let s;
	try { s = JSON.parse(text); } catch (e) { return null; }
	if (!["ample", "usual", "tight", "none"].includes(s?.room) || !["free", "little", "none"].includes(s.work)) return null;
	return { room: s.room, work: s.work, full: s.full === true };
}

/** How likely a thing has to be where there is only little work to spare: it was opened once in the last days. */
export const SOON = 0.25;

/** How likely `name` is needed soon, from 0 to 1; `likely` says it of a panel or widget. */
export function chance(name, likely) { const w = WITH[name] ?? name; return w === "any" ? 1 : likely(w); }

// ---- The first start. Until it is done all of it serves the first picture, the first movement and the first opening.
//
// still          how long all has to be at rest before anything is made ahead, in ms
// most           by then it begins in any case: something may always move a little
// longest        by then the start counts as done, whatever is left
// pace, later    from one piece to the next, during the start and after it; patient: how long one waits for what moves
export const START = { still: 300, most: 8000, longest: 20000, pace: 100, later: 250, patient: 2750 };

/** Since when all is at rest, or -1. `s`: the bar has landed, every screen has its wallpaper, nothing comes from another desktop, no spring moves. */
export function rests(since, s, now) { return s.landed && s.painted && s.arrived && !s.moving ? since < 0 ? now : since : -1; }
/** Whether to begin, `now` ms after the start. */
export function begins(since, now) { return since >= 0 && now - since >= START.still || now >= START.most; }

/** The machine as it counts during the start: that all its programs start as well takes nothing from what is likely to be opened first. */
export function starting(said) { return said?.work === "none" && !said.full ? Object.assign({}, said, { work: "little" }) : said; }

/** Memory is short: what comes back at once is given back. During the start only where there is none left. */
export function scarce(said, starts) { return said?.room === "none" || !starts && said?.room === "tight"; }

/** Whether `name` may be made ahead now. `said` is from heard(); where nobody says how the machine is, it may, as before anybody could.
 *  With little work or little memory to spare it has to be likely. `small`: it keeps no memory worth speaking of. */
export function may(name, said, likely, small) {
	if (!said) return true;
	if (said.full || said.work === "none" || said.room === "none") return false;
	if (said.room === "tight" && !small) { if (LARGE.includes(name)) return false; } else if (said.work === "free") return true;
	return chance(name, likely) >= SOON;
}

/** Whether something may be made that somebody is about to need: it was used just now, or lies beside what is open. Not under a film or a game. */
export function soon(said) { return !said?.full; }

// ---- What a widget of the stream shows is asked for before anybody gets there: the next ones first, then the others.
//
// near, far      how old it may be at the place next to the one in sight, and further off, in ms
// little         so many times as old with little work or memory to spare: then only the next one the way it goes, and what is likely
export const FRESH = { near: 15000, far: 90000, little: 3 };

/** The widget to ask next, or "". `at` is the place of the one in sight and `way` where the last step went, 1 or -1; `asked` has when each was. */
export function stale(names, at, way, asked, now, said, likely) {
	if (said && (said.full || said.work === "none" || said.room === "none")) return "";
	const n = names.length, little = said?.work === "little" || said?.room === "tight";
	let best = "", far = Infinity;
	for (let i = 0; i < n; i++) {
		if (!names[i] || i === at) continue;
		const on = ((i - at) * way % n + n) % n, d = Math.min(on, n - on + 0.5), near = little ? on === 1 : d <= 2;
		if (!near && !may(names[i], said, likely)) continue;
		if (now - (asked[names[i]] ?? -Infinity) < (near ? FRESH.near : FRESH.far) * (little ? FRESH.little : 1)) continue;
		if (d < far) { far = d; best = names[i]; }
	}
	return best;
}

// ---- What is opened how often: { NAME: { at, n: [night, morning, afternoon, evening] } }. Names and numbers, nothing else.
const WEEK = 6048e5;
/** Which quarter of the day it is, by the clock on the wall. */
export function part(now) { return Math.floor(new Date(now).getHours() / 6); }
// What is a week old counts for half. A clock that was set back makes nothing count for more.
const faded = (o, now) => {
	const f = Math.pow(0.5, Math.max(0, now - (Number(o?.at) || 0)) / WEEK);
	return [0, 1, 2, 3].map(i => (Number(o?.n?.[i]) || 0) * f);
};
const round = x => Math.round(x * 100) / 100, sum = n => n.reduce((a, b) => a + b, 0);

/** It was opened once more. What has nearly faded goes, and never more than `most` names stay. */
export function opened(all, name, now, most = 60) {
	const rest = Object.entries(all ?? {}).filter(([k]) => k !== name).map(([k, o]) => [k, { at: now, n: faded(o, now).map(round) }])
		.filter(([, o]) => sum(o.n) >= 0.05).sort((a, b) => sum(b[1].n) - sum(a[1].n)).slice(0, most - 1);
	const n = faded(all?.[name], now); n[part(now)]++;
	// Qt's JavaScript has no Object.fromEntries.
	const out = {};
	for (const [k, o] of rest) out[k] = o;
	out[name] = { at: now, n: n.map(round) };
	return out;
}

/** How often anything was opened lately: how well this person is known. */
export function known(all, now) { return Object.values(all ?? {}).reduce((s, o) => s + sum(faded(o, now)), 0); }

// What most people open, for as long as nobody knows better: it counts as opened once, and ever less the more is known.
const FIRST = ["today", "control", "notifications", "music", "calendar"];

/** From 0 to 1. At this time of the day it counts in full, at others for a quarter; four times lately is two thirds.
 *  `much` is from known(); without it nothing is guessed. */
export function likely(all, name, now, much = Infinity) {
	const n = faded(all?.[name], now), here = n[part(now)],
		x = here + (sum(n) - here) / 4 + (FIRST.includes(name) ? 1 / (1 + much / 10) : 0);
	return x / (x + 2);
}
