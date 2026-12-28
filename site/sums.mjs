// A few of the sums Utakata understands, for its page: names, percent, one currency, shared bills and loans. The real
// ones are in utakata/crates/think, and what is worked out here comes to the same there (sums.test.mjs).

const MONEY = { EUR: "EUR", USD: "USD", GBP: "GBP", "€": "EUR", $: "USD", "£": "GBP" };
const escaped = s => s.replace(/[^a-z0-9 ]/gi, "\\$&");

/** What a line without names comes to: { v, unit, each } or null. */
function work(src, names, total) {
	let s = src.trim(), unit = "", each = "";
	let got = /^loan (.+?) at ([\d.]+)\s*% over (\d+) (years|months)$/i.exec(s);
	if (got) {
		const of = work(got[1], names, total), n = got[3] * (/^y/i.test(got[4]) ? 12 : 1), r = got[2] / 1200;
		return of && n > 0 ? { v: r ? of.v * r / (1 - (1 + r) ** -n) : of.v / n, unit: of.unit, each: "/month" } : null;
	}
	s = s.replace(
		/\s+between\s+(\d+)(\s+people)?$/i, " / $1"
	).replace(/×/g, "*").replace(/÷/g, "/").replace(/−/g, "-").replace(/(\d)[,\u2009\u202f](?=\d{3}\b)/g, "$1");
	// The longest name first: "rent paid" is not "rent".
	for (const [n, of] of [...names].sort((a, b) => b[0].length - a[0].length)) s = s.replace(new RegExp(`(?<![a-z])${escaped(n)}(?![a-z])`, "gi"), () => {
		unit ||= of.unit;
		return `(${of.v})`;
	});
	s = s.replace(/(?<![a-z])total(?![a-z])/gi, () => { unit ||= total.unit; return `(${total.v})`; });
	s = s.replace(/EUR|USD|GBP|[€$£]/g, u => { unit ||= MONEY[u]; return " "; });
	s = s.replace(/([\d.]+)\s*%\s*(?:tip\s+)?(?:of|on)\s+/gi, "($1/100)*").replace(/([\d.]+)\s*%\s*off\s+/gi, "(1-$1/100)*").replace(
		/([+-])\s*([\d.]+)\s*%/g, (_, o, n) => `*(1${o}${n}/100)`
	).replace(/\b(times|x)\b/gi, "*").replace(/\bnights? at\b/gi, "*").replace(/\bplus\b/gi, "+").replace(/\bminus\b/gi, "-");
	// "coffee 3.50 EUR": what it is for does not count.
	s = s.replace(/^\s*[a-z][a-z ]*(?=\s[\d.])/i, "");
	if (/[^\d.\s+\-*/^()]/.test(s)) return null;
	const parts = s.match(/\d+\.?\d*|\.\d+|[-+*/^()]/g); let i = 0;
	if (!parts || !/\d/.test(s)) return null;
	const eat = t => parts[i] === t && ++i, value = () => {
		if (eat("(")) { const v = sum(); eat(")"); return v; }
		if (eat("-")) return -power();
		return parseFloat(parts[i++]);
	};
	const power = () => { const v = value(); return eat("^") ? v ** power() : v; };
	const times = () => { let v = power(); for (;;) if (eat("*")) v *= power(); else if (eat("/")) v /= power(); else return v; };
	const sum = () => { let v = times(); for (;;) if (eat("+")) v += times(); else if (eat("-")) v -= times(); else return v; };
	const v = sum();
	return i === parts.length && Number.isFinite(v) ? { v, unit, each } : null;
}

/** Every line of a note: its value, and whether an answer stands beside it. */
export function read(text) {
	const names = new Map(), lines = text.split("\n"), whole = /^\s*(math|sum)\s*$/i.test(lines[0] ?? ""), total = { v: 0, unit: "" };
	const out = lines.map((line, i) => {
		const ask = /=\s*$/.test(line), named = /^\s*([a-z][a-z0-9 ]*?)\s*[:=]\s*(.+?)\s*=?\s*$/i.exec(line),
			src = named ? named[2] : line.replace(/=\s*$/, "");
		if (i === 0 && whole || !(named || ask || whole) || !src.trim()) return null;
		const is = work(src, names, total);
		if (!is) return null;
		if (named) names.set(named[1].toLowerCase(), is);
		total.v += is.v; total.unit ||= is.unit;
		return { ...is, name: named?.[1] ?? "", shown: /[-+*/^%×÷]|between|loan|at/i.test(src) || !/\d/.test(src) };
	});
	return { lines: out, foot: /^\s*sum\s*$/i.test(lines[0] ?? "") ? total : null };
}

/** How an answer is written: money with two decimals, everything else as it comes. */
export function said({ v, unit, each = "" }) {
	const [a, b] = (unit ? Math.abs(v).toFixed(2) : String(parseFloat(Math.abs(v).toPrecision(6)))).split(".");
	return (v < 0 && +(+v).toFixed(2) !== 0 ? "−" : "") + a.replace(/(\d)(?=(\d{3})+$)/g, "$1\u202f") + (b ? "." + b : "")
		+ (unit ? ` ${unit}${each}` : "");
}

/** The numbers of a line that can be held: [from, to]. */
export function grips(line) { return [...line.matchAll(/(?<![\w.])\d+(?:\.\d+)?/g)].map(m => [m.index, m.index + m[0].length]); }

/** By how much one step changes a number that is written like this, as in solve.rs: 900 by 10, 4.5 by 0.1. */
export function step(text) {
	const places = (text.split(".")[1] ?? "").length, n = Number(text.replace(".", "")), unit = 10 ** -places;
	if (n === 0) return places === 2 ? 0.1 : unit;
	if (places === 2 && [95, 99].includes(n % 100)) return 1;
	const digits = String(n).length;
	if (digits < 3) return unit;
	const most = 10 ** Math.max(1, digits - 3); let by = 1;
	while (by < most && n % (by * 10) === 0) by *= 10;
	return (by === 1 && n % 5 === 0 ? 5 : by) * unit;
}
/** The same number so many steps further, never below nothing. */
export function moved(text, steps) {
	const places = (text.split(".")[1] ?? "").length;
	return Math.max(0, Number(text) + step(text) * steps).toFixed(places);
}

/** The note with another number at a place of a line. */
export function put(text, line, [from, to], number) {
	const all = text.split("\n");
	all[line] = all[line].slice(0, from) + number + all[line].slice(to);
	return all.join("\n");
}

/** Where f is nothing, near x0 and not below nothing: by the secant, and where that runs off by halving. */
function root(f, x0) {
	let a = x0, b = x0 ? x0 * 1.01 : 1, fa = f(a), fb = f(b);
	for (let n = 0; n < 60 && Math.abs(fb) > 1e-9 && fb !== fa; n++) {
		const c = b - fb * (b - a) / (fb - fa);
		if (!(c > 0)) break;
		[a, fa] = [b, fb];
		b = c;
		fb = f(b);
	}
	if (Math.abs(fb) <= 1e-7) return b;
	const from = x0 || 1, f0 = f(from);
	for (let k = 1; k < 20; k++) for (const x of [from / 2 ** k, from * 2 ** k]) {
		if (!(f(x) * f0 <= 0)) continue;
		let [low, high] = [from, x];
		for (let n = 0; n < 80; n++) { const m = (low + high) / 2; if (f(m) * f0 > 0) low = m; else high = m; }
		return high;
	}
	return null;
}

/**
 * The numbers that lead to `goal` as the answer of a line when one of them is changed, the likeliest first:
 * { line, at, name, from, to, exact }. `near`: how far from the goal is near enough. `only`: no other than this one.
 */
export function seek(text, line, goal, near, only) {
	const lines = text.split("\n"), now = read(text).lines, money = now[line]?.unit;
	near ??= money ? 0.0051 : Math.max(1e-9, Math.min(6e-5, Math.abs(goal) * 1e-4));
	const ways = [];
	if (!now[line] || Math.abs(now[line].v - goal) <= near) return [];
	for (const [i, l] of lines.entries()) {
		if (i > line || i !== line && !now[i]?.name) continue;
		const all = grips(l), own = all.length === 1 && !!now[i]?.name && !now[i].shown;
		for (const at of all) {
			if (only && (only.line !== i || only.at[0] !== at[0])) continue;
			const from = l.slice(...at), off = x => {
				const is = read(put(text, i, at, String(x))).lines[line];
				return is ? is.v - goal : NaN;
			};
			const plain = x => Math.abs(x) < 1e15 ? x.toFixed(9) : "0", x0 = Number(from);
			const b = root(x => off(plain(x)), x0);
			if (b === null || Math.abs(off(plain(b))) > near || b > 1e6 * Math.max(x0, 1)) continue;
			// As few decimals as will do. A price keeps its cents.
			const cents = /^\s*(EUR|USD|GBP)/.test(l.slice(at[1])) || /[€$£]\s*$/.test(l.slice(0, at[0])), most = cents ? 2 : 6;
			let p = cents ? (from.split(".")[1] ?? "").length : 0;
			while (p < most && Math.abs(off(b.toFixed(p))) > near) p++;
			const to = b.toFixed(p); if (to === from) continue;
			ways.push({
				line: i, at, name: now[i]?.name && now[i].name !== now[line].name ? now[i].name : "", from, to,
				exact: Math.abs(off(to)) <= near, own, p, far: x0 && b ? Math.abs(Math.log(b / x0)) : 9
			});
		}
	}
	// One with many decimals is no tidy number: only if there is no other, or if it has a name of its own. That one comes first.
	const tidy = ways.filter(w => w.p <= 2), best = tidy.filter(w => w.exact);
	const some = best.length ? best : tidy.length ? tidy : ways;
	return ways.filter(w => w.own || some.includes(w)).sort((a, b) => b.own - a.own || b.exact - a.exact || a.p - b.p || a.far - b.far);
}

// ---- Search
const DAYS = ["sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday"],
	MONTHS = ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];
const DAY = 864e5, plain = s => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
/** One letter wrong, missing or too many, or two swapped; the word may go on. */
export function near(q, w) {
	if (w.startsWith(q)) return true;
	if (q.length < 4 || q[0] !== w[0]) return false;
	let i = 0; while (i < q.length && q[i] === w[i]) i++;
	const on = (a, b) => w.startsWith(q.slice(a), b);
	return on(i + 1, i + 1) || on(i + 1, i) || on(i, i + 1)
		|| i + 1 < q.length && q[i] === w[i + 1] && q[i + 1] === w[i] && on(i + 2, i + 2);
}
/** What somebody means: words, a time from-to in ms, a kind. */
export function meant(query, now = Date.now()) {
	const words = [], quoted = [], begin = new Date(now); begin.setHours(0, 0, 0, 0);
	let s = " " + plain(query).replace(/"([^"]+)"/g, (_, q) => {
		quoted.push(q);
		return " ";
	}) + " ", from = 0, to = Infinity, kind = "", when = "";
	const today = begin.getTime(), week = today - (begin.getDay() + 6) % 7 * DAY, take = (re, does) => {
		s = s.replace(re, (...m) => { const said = m[0].trim(); if (does(...m) === false) return m[0]; when ||= said; return " "; });
	};
	take(/ today(?= )/, () => { from = today; });
	take(/ yesterday(?= )/, () => { from = today - DAY; to = today; });
	take(/ this week(?= )/, () => { from = week; });
	take(/ last week(?= )/, () => { from = week - 7 * DAY; to = week; });
	take(/ since (\w+)(?= )/, (_, m) => {
		const i = MONTHS.findIndex(x => m.length > 2 && x.startsWith(m)), d = DAYS.findIndex(x => m.length > 2 && x.startsWith(m));
		if (i >= 0) {
			const y = begin.getFullYear() - (i > begin.getMonth() ? 1 : 0);
			from = new Date(y, i, 1).getTime();
		} else if (d >= 0) from = today - (begin.getDay() - d + 7) % 7 * DAY;
		else return false;
	});
	take(/ (20\d\d)(?= )/, (_, y) => { from = new Date(+y, 0, 1).getTime(); to = new Date(+y + 1, 0, 1).getTime(); });
	s = s.replace(/ (todos?|to-dos?|lists?|math|photos?|timers?)(?= )/, (_, k) => {
		kind = k.replace(/s$/, "").replace("to-do", "todo");
		return " ";
	});
	for (const w of s.split(/[^\p{L}\p{N}]+/u)) if (w) words.push(w);
	return { words, quoted, from, to, kind, when };
}
/** The notes that are meant, the best first. A note: { title, text, at }. */
export function find(notes, query, now) {
	const q = meant(query, now),
		is = {
			"": () => true, todo: n => /^- \[ \]/m.test(n.text), list: n => /^- \[/m.test(n.text), math: n => /^math/m.test(n.text),
			photo: n => /!\[/.test(n.text), timer: n => /^timer/m.test(n.text)
		}[q.kind];
	const hits = [];
	for (const n of notes) {
		const all = plain(n.title + "\n" + n.text), has = all.split(/[^\p{L}\p{N}]+/u), title = plain(n.title).split(/[^\p{L}\p{N}]+/u);
		if (
			n.at < q.from || n.at >= q.to || !is(n) || !q.quoted.every(x => all.includes(x))
			|| !q.words.every(w => has.some(h => near(w, h)))
		) continue;
		hits.push([q.words.filter(w => title.some(h => near(w, h))).length, n]);
	}
	return hits.sort((a, b) => b[0] - a[0] || b[1].at - a[1].at).map(h => h[1]);
}
