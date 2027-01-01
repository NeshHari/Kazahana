// Where the cards of Today stand, and where an arrow key leads, without Qt.
//
// Only cards with something to show get a place: up to five, below the picture of the
// day, in one to three columns. The fewer there are, the larger each is, and with one or
// none the picture grows instead.

const GAP = 10, DAY = 200, LOW = 100, HEAD = 38, PAD = 12;

/** Names: the cards, the most important first. Returns { day: its height, at: { NAME: { x, y, w, h, tall, column } } } */
export function places(names, width, height) {
	const at = {}, n = Math.min(5, names.length);
	if (!n) return { day: height, at };
	if (n === 1) {
		at[names[0]] = { x: 0, y: height - LOW, w: width, h: LOW, tall: false, column: 0 };
		return { day: height - LOW - GAP, at };
	}
	const room = height - DAY - GAP, wide = n === 2 ? [380, width - 390] : [252, (width - 272) / 2, (width - 272) / 2];
	const columns = n === 2 ? [1, 1] : n === 3 ? [1, 1, 1] : n === 4 ? [1, 1, 2] : [1, 2, 2];
	let x = 0, next = 0;
	columns.forEach((many, c) => {
		const h = (room - (many - 1) * GAP) / many;
		for (let i = 0; i < many; i++) at[names[next++]] = { x, y: DAY + GAP + i * (h + GAP), w: wide[c], h, tall: many === 1, column: c };
		x += wide[c] + GAP;
	});
	return { day: DAY, at };
}

/** The rows of a card that is a list: how many side by side, how many below each other, and how high. */
export function rows(slot) {
	const across = slot.w > 500 ? 3 : 1, tall = slot.tall ? 32 : 26;
	return { across, down: Math.floor((slot.h - HEAD - PAD + 4) / tall), tall, wide: (slot.w - 2 * PAD - (across - 1) * 12) / across };
}
/** Where row i is, inside the card. */
export function row(slot, i) {
	const r = rows(slot), c = i % r.across;
	return { x: PAD + c * (r.wide + 12), y: HEAD + Math.floor(i / r.across) * r.tall, w: r.wide, h: r.tall - 2 };
}
/** Habit i of n: a row on a tall card, one circle in a line on a low one. */
export function habit(slot, i, n) {
	if (!slot.tall) return { x: PAD + i * 34, y: 48, w: 30, h: 30 };
	const h = Math.min(32, (slot.h - HEAD - PAD) / n);
	return { x: PAD, y: HEAD + i * h, w: slot.w - 2 * PAD, h: h - 2 };
}

/**
 * The next stop from `id` in that direction: the nearest beyond its edge, straight
 * ahead before to the side. `id` itself if there is none.
 */
export function step(stops, id, dx, dy) {
	const a = stops.find(s => s.id === id);
	if (!a) return stops[0]?.id ?? "";
	const beside = (p, pl, q, ql) => Math.max(0, q - (p + pl), p - (q + ql));
	let best = null, least = Infinity;
	for (const b of stops) {
		if (b === a) continue;
		const ahead = dx > 0 ? b.x - (a.x + a.w) : dx < 0 ? a.x - (b.x + b.w) : dy > 0 ? b.y - (a.y + a.h) : a.y - (b.y + b.h);
		if (ahead < -6) continue;
		const off = dx ? beside(a.y, a.h, b.y, b.h) : beside(a.x, a.w, b.x, b.w);
		const middle = dx ? Math.abs(a.y + a.h / 2 - b.y - b.h / 2) : Math.abs(a.x + a.w / 2 - b.x - b.w / 2);
		const far = ahead + off * 3 + middle * 0.1;
		if (far < least) { least = far; best = b; }
	}
	return best?.id ?? id;
}

/**
 * Sunrise and sunset today, in hours, from the forecast. Without one, those of a day in
 * spring with "known" false, so that no times are shown. `clear`: where the sun does not
 * rise or set today, whether it is light all day. The times are those of the weather's
 * place, so without them also if its zone, `offset`, is not the machine's, `here`.
 */
export function light(day, clear, offset, here) {
	const of = t => { const m = /T(\d\d):(\d\d)/.exec(t ?? ""); return m ? Number(m[1]) + Number(m[2]) / 60 : NaN; };
	if (!day || offset !== here) return { rise: 6.5, set: 18.5, known: false };
	const date = t => (t ?? "").slice(0, 10), rise = of(day.sunrise);
	// Far in the north the sun of a day in June sets after midnight.
	const set = of(day.sunset) + (date(day.sunset) > date(day.sunrise) ? 24 : 0);
	if (set > rise) return { rise, set, known: true };
	return clear ? { rise: 0, set: 24, known: false } : { rise: 12, set: 12, known: false };
}
/** How high the sun stands at noon, in degrees, on day n of the year. */
export function noon(latitude, n) { return Math.max(0, 90 - Math.abs(latitude + 23.44 * Math.cos(2 * Math.PI * (n + 10) / 365))); }

/** How high the sun or the moon stands at an hour, 0 to 1. day: it is the sun. */
export function height(hour, sun) {
	const long = sun.set - sun.rise;
	if (long > 0 && hour >= sun.rise && hour <= sun.set) return { day: true, up: Math.sin(Math.PI * (hour - sun.rise) / long) };
	const since = (hour - sun.set + 24) % 24;
	return { day: false, up: Math.sin(Math.PI * Math.min(1, since / Math.max(0.1, 24 - long))) };
}

/**
 * How high the way of the sun (day) or of the moon may rise at most, in pixels, so that it passes
 * the texts at every hour. words: { x, y, w, h } on a picture of that width.
 */
export function clear(words, sun, width, horizon, day) {
	const far = day ? 20 : 17; // Half of it, and some air.
	let most = Infinity;
	for (let h = 0; h <= 24; h += 0.1) {
		const s = height(h, sun), x = width * h / 24;
		if (s.day !== day || s.up < 0.01) continue;
		for (const w of words) if (x + far > w.x && x - far < w.x + w.w) most = Math.min(most, (horizon - w.y - w.h - far) / s.up);
	}
	return Math.max(0, most);
}

/**
 * The hour the evening begins: at sunset, but not before 15:00 or after 18:00. At 17:00
 * when the sunset is not known.
 */
export function evening(sun) { return sun?.known ? Math.min(18, Math.max(15, sun.set)) : 17; }
export function greeting(hour, sun) {
	return hour < 5 ? "Good night" : hour < 12 ? "Good morning" : hour < evening(sun) ? "Good afternoon" : hour < 22 ? "Good evening"
		: "Good night";
}
/** The title of a day with no cards. */
export function free(hour, sun) {
	return hour < 5 ? "All is quiet" : hour < evening(sun) ? "The day is yours" : hour < 22 ? "The evening is yours" : "All is quiet";
}
