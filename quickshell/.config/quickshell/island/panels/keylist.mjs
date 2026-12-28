// The part of the list of keys (KeyList.qml) that needs no Qt; tests/check/w-panels tests it.
// QML reads it too, and knows no newer JavaScript than this.

const last = list => list[list.length - 1];

/** The keys of one desktop. A key of the user's own replaces the one it takes. */
export function replaced(all, own, kind) {
	const here = keys => keys.filter(k => k.on.includes(kind)), mine = here(own), taken = mine.map(k => k.keys.join());
	return here(all).filter(k => !taken.includes(k.keys.join())).concat(mine);
}

/** Keys that differ only in their number are one line: "Super 6 – 9". */
export function fold(keys) {
	const out = [];
	const plain = (does, digit) => does.split(digit).join("#");
	for (const k of keys) {
		const digit = last(k.keys), held = k.keys.slice(0, -1), run = last(out);
		const next = /^\d$/.test(digit) && run && run.digits && Number(digit) === run.digits[1] + 1;
		if (
			next && run.group === k.group && run.keys.slice(0, -1).join() === held.join()
			&& plain(run.does, String(run.digits[0])) === plain(k.does, digit)
		) run.digits[1]++;
		else out.push(Object.assign({}, k, { digits: /^\d$/.test(digit) ? [Number(digit), Number(digit)] : null }));
	}
	return out.map(k => !k.digits || k.digits[0] === k.digits[1] ? k : Object.assign({}, k, {
		keys: k.keys.slice(0, -1).concat(k.digits[0] + " – " + k.digits[1]),
		does: k.does.split(String(k.digits[0])).join(k.digits[0] + " to " + k.digits[1]) }));
}

/** What this desktop does differently, picked from the note for all of them. */
export function near(note, kind) {
	const said = [];
	for (const s of (note || "").replace(/\.\s+/g, ".\n").split("\n")) {
		const low = s.toLowerCase();
		if (/^(xmonad|niri|hyprland) only\b/.test(low) || !low.includes(kind)) continue;
		// "niri: the first column." needs no name on niri itself.
		const bare = (low.startsWith(kind + ":") ? s.slice(kind.length + 1) : s).trim().replace(/\.$/, "");
		said.push((/^(xmonad|niri)/.test(bare) ? bare.charAt(0) : bare.charAt(0).toUpperCase()) + bare.slice(1));
	}
	return said.join(". ");
}

/**
 * The keys that have every word that was typed, in what they do, their group or their name.
 * A single letter is a key: "super shift w" is that one, not all with a w in them.
 */
export function find(keys, typed) {
	const words = typed.toLowerCase().split(/[\s+]+/).filter(w => w);
	return keys.filter(k => {
		const caps = k.keys.map(c => c.toLowerCase()), all = (k.does + " " + k.group + " " + k.keys.join(" ")).toLowerCase();
		return words.every(w => w.length === 1 ? caps.includes(w) || all.split(/[\s.,:;()]+/).includes(w) : all.includes(w));
	});
}

/** Splits what a key does into a few words and the rest, which is written smaller: "Go to a program" and "Then b browser, …". */
export function halves(k) {
	const at = k.does.search(/[:;] /);
	if (at < 0 || k.does.length < 34) return k;
	const more = k.does.slice(at + 2);
	return Object.assign({}, k, { does: k.does.slice(0, at), more: more.charAt(0).toUpperCase() + more.slice(1) });
}

/**
 * Rows in columns, read down the first and then the next, about equally long. A
 * heading ({ head }) never stands alone at a column's end. `long` is how many letters
 * fit on a line.
 */
export function columns(rows, n, long) {
	const small = text => text ? 0.45 * Math.ceil(text.length / (long * 1.15)) : 0;
	const high = r => r.head ? 1.3 : 1 + 0.5 * (Math.ceil(r.does.length / long) - 1) + small(r.more) + small(r.near);
	const out = [];
	for (let i = 0; i < n; i++) out.push([]);
	let left = rows.reduce((sum, r) => sum + high(r), 0), at = 0, had = 0;
	rows.forEach((r, i) => {
		const h = high(r), with_ = r.head && rows[i + 1] ? h + high(rows[i + 1]) : h;
		const full = had + with_ > left / (n - at) + h / 2;
		if (at < n - 1 && had > 0 && full && !last(out[at]).head) { left -= had; at++; had = 0; }
		out[at].push(r);
		had += h;
	});
	return out;
}
