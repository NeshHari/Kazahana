// The machine's readings in words, and as a line to draw. Without Qt, so that node can
// test it: tests/machine.test.mjs.

/** Bytes as 7.4 GB. Memory counts in 1024, all else in 1000. */
export function size(n, base = 1000) {
	if (n === null || n === undefined || !Number.isFinite(n)) return "";
	let k = 0;
	while (n >= base * 0.9995 && k < 5) { n /= base; k++; }
	return (k === 0 ? Math.round(n) : n < 9.95 ? n.toFixed(1) : Math.round(n)) + " " + ["B", "KB", "MB", "GB", "TB", "PB"][k];
}
/** Bytes a second. Below 1 KB/s it shows only that: single bytes change too fast to read. */
export function rate(n) { return !(n >= 1000) ? (n > 0 ? "< 1 KB/s" : "0 KB/s") : size(n) + "/s"; }
/** 7.4 of 16 GB: the unit only once if it is the same. */
export function part(used, all, base = 1000) {
	const a = size(used, base), b = size(all, base), at = a.indexOf(" ");
	return (a.slice(at) === b.slice(b.indexOf(" ")) ? a.slice(0, at) : a) + " of " + b;
}
export function percent(share) { return Math.round(Math.max(0, Math.min(1, share || 0)) * 100) + "%"; }
/** A length of time in its two largest units: "3 days 4 h", "2 h 5 min". */
export function lasting(s) {
	const m = Math.floor(s / 60), h = Math.floor(m / 60), d = Math.floor(h / 24);
	const say = (n, one, more) => n + " " + (n === 1 ? one : more);
	if (d) return say(d, "day", "days") + (h % 24 ? " " + h % 24 + " h" : "");
	if (h) return h + " h" + (m % 60 ? " " + m % 60 + " min" : "");
	return m < 1 ? "less than a minute" : m + " min";
}
/** The top of the scale: the next 1, 2 or 5 followed by zeros, so that it does not jump about. */
export function roof(peak, least = 50000) {
	const want = Math.max(peak, least), ten = Math.pow(10, Math.floor(Math.log10(want)));
	return ten * (want <= ten ? 1 : want <= 2 * ten ? 2 : want <= 5 * ten ? 5 : 10);
}

/** The index of a reading among the last `count` seconds, or -1 if it is too old. */
export function slot(at, now, count) {
	const i = count - 1 - Math.round((now - at) / 1000);
	return i >= 0 && i < count ? i : -1;
}
/**
 * The readings, newest last, spread over one slot a second, null where there is none.
 * Readings up to 2.6 seconds apart are joined, since timers on a busy machine run late.
 */
export function laid(readings, count, value) {
	const out = new Array(count).fill(null), n = readings.length;
	if (!n) return out;
	const now = readings[n - 1].at;
	let last = -1, had = 0, when = 0;
	for (let i = 0; i < n; i++) {
		const r = readings[i], k = slot(r.at, now, count);
		if (k < 0) continue;
		const v = value(r);
		if (v === null || v === undefined) continue;
		if (last >= 0 && k > last + 1 && r.at - when < 2600)
			for (let j = last + 1; j < k; j++) out[j] = had + (v - had) * (j - last) / (k - last);
		out[k] = v; last = k; had = v; when = r.at;
	}
	return out;
}
/**
 * A smooth line through every value without overshooting (monotone cubic), as an SVG
 * path. A null leaves a gap. "down" draws from the top edge downwards; "closed" closes
 * the path along the edge, for filling.
 */
export function line(values, width, height, top, down, closed) {
	const n = values.length, step = width / Math.max(1, n - 1), foot = down ? 0 : height;
	const y = v => { const h = Math.max(0, Math.min(1, v / top)) * (height - 1.5); return down ? h : height - h; };
	let d = "", i = 0;
	while (i < n) {
		if (values[i] === null) { i++; continue; }
		let j = i;
		while (j + 1 < n && values[j + 1] !== null) j++;
		if (j > i) {
			const x0 = (i * step).toFixed(1);
			d += "M" + x0 + " " + (closed ? foot + "L" + x0 + " " : "") + y(values[i]).toFixed(1);
			let slope = y(values[i + 1]) - y(values[i]);
			for (let k = i; k < j; k++) {
				const a = y(values[k]), b = y(values[k + 1]), here = b - a, next = k + 2 <= j ? y(values[k + 2]) - b : here;
				const end = here * next <= 0 ? 0 : 2 * here * next / (here + next);
				d += "C" + ((k + 1 / 3) * step).toFixed(1) + " " + (a + slope / 3).toFixed(1) + " " + ((k + 2 / 3) * step).toFixed(1)
					+ " " + (b - end / 3).toFixed(1) + " " + ((k + 1) * step).toFixed(1) + " " + b.toFixed(1);
				slope = end;
			}
			if (closed) d += "L" + (j * step).toFixed(1) + " " + foot + "Z";
		}
		i = j + 1;
	}
	return d;
}

/** What the processor is doing, in a few words. */
export function busy(cpu, top, name) {
	if (cpu < 0.04) return "Hardly anything to do";
	if (top && top.cpu > cpu * 0.45 && top.cpu > 0.02) return "Mostly " + name;
	return cpu > 0.85 ? "As much as it can" : cpu > 0.45 ? "Many things at once" : "A little of everything";
}
/**
 * The sizes that a screen has room for, at most `most` of them, as more do not fit beside their name: a large screen
 * has eight. Those go that lie closest to another, never the first, the last or one of `keep`.
 */
export function fewer(sizes, keep, most) {
	const left = [...sizes];
	while (left.length > most) {
		let at = -1, near = 0;
		for (let i = 1; i < left.length - 1; i++) {
			const by = Math.max(left[i - 1] / left[i], left[i] / left[i + 1]);
			if (!keep.includes(left[i]) && by >= near) { at = i; near = by; }
		}
		if (at < 0) break;
		left.splice(at, 1);
	}
	return left;
}
