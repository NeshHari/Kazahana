// Measures the pictures of w-honey.qml for tests/check/w-honey: w-honey.mjs LOG FOLDER
import { readFileSync } from "node:fs";
const [log, folder] = process.argv.slice(2);
const frames = [...readFileSync(log, "utf8").matchAll(/honey (\{.*\})/g)].map(m => JSON.parse(m[1]));
const W = 620;
// A PPM: the size as text, then three bytes for each pixel.
const picture = (f, which) => {
	const all = readFileSync(`${folder}/${f.name}-${String(f.step).padStart(3, "0")}-${which}.ppm`);
	return all.subarray(all.length - W * f.high * 3);
};
const lum = (() => {
	const t = Array.from({ length: 256 }, (_, v) => (v /= 255) <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
	return (p, k) => 0.2126 * t[p[k]] + 0.7152 * t[p[k + 1]] + 0.0722 * t[p[k + 2]];
})();
const contrast = (a, b) => (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
const hex = c => [1, 3, 5].map(i => parseInt(c.slice(-6).padStart(7, "#").slice(i, i + 2), 16));
let bad = 0; const no = t => { bad++; if (bad < 25) console.log("  " + t); };
const names = [...new Set(frames.map(f => f.name))]; let least = 99, where = "", tested = 0;

// How readable a button's words are, for each stretch of eight pixels, by the best pixel in it.
const BAND = 8;
function bands(f, a, b) {
	const out = [];
	for (const [i, [bx, by, bw, bh]] of (f.boxes.length ? f.boxes : [[30, 30, 200, 34]]).entries()) for (let x0 = Math.round(bx); x0 < bx + bw; x0 += BAND) {
		let best = 1, inside = false;
		for (let y = Math.max(0, Math.round(by)); y < Math.min(f.high, by + bh); y++) for (let x = x0; x < Math.min(x0 + BAND, bx + bw); x++) {
			const k = (y * W + x) * 3; const c = contrast(lum(a, k), lum(b, k)); best = Math.max(best, c);
			if (c > 1.15 && x > x0 && x < x0 + BAND - 1) inside = true;
		}
		// `inside` is false if only the soft edge of a letter reaches in; that letter counts in the next stretch.
		out.push([i, x0, best, inside]);
	}
	return out;
}
// How many pieces of the chosen button's highlight there are, of more than six pixels. The highlight is thin, so its
// colour depends on what is below it (f.below: a button, the ground, the highlight under the pointer, or anything between
// two of them while that highlight fades) and on how far it has turned to the companion colour (f.plates, in five
// tones). A pixel belongs to the highlight if it is clearly nearer to its colours than to those below.
const near = (p, a, b) => {
	const d = a.map((v, i) => b[i] - v), l = d.reduce((s, v) => s + v * v, 0),
		t = l ? Math.max(0, Math.min(1, d.reduce((s, v, i) => s + v * (p[i] - a[i]), 0) / l)) : 0;
	return Math.hypot(...p.map((v, i) => v - a[i] - d[i] * t));
};
const nearest = (p, three) => Math.min(near(p, three[0], three[1]), near(p, three[0], three[2]), near(p, three[1], three[2]));
// In Rosé Pine Dawn and in Gruvbox some of the highlight's tones are within two to five of 255 of what lies below:
// no colour tells them apart there, so the pieces are counted in the themes where they are at least six away.
const told = Math.min(...frames[0].plates.flat().map(c => nearest(hex(c), frames[0].below.map(hex)))) >= 6;
function pieces(f, b) {
	const H = f.high, on = new Uint8Array(W * H), plates = f.plates.map(t => t.map(hex)), below = f.below.map(hex), known = new Map();
	const its = (r, g, bl) => {
		const k = r << 16 | g << 8 | bl;
		let v = known.get(k);
		if (v === undefined) {
			const c = [r, g, bl];
			known.set(k, v = Math.min(...plates.map(t => nearest(c, t))) < 0.5 * nearest(c, below) ? 1 : 0);
		}
		return v;
	};
	for (let i = 0; i < W * H; i++) on[i] = its(b[i * 3], b[i * 3 + 1], b[i * 3 + 2]);
	let n = 0; const stack = [];
	for (let i = 0; i < W * H; i++) if (on[i] === 1) {
		let size = 0; stack.push(i); on[i] = 2;
		while (stack.length) {
			const j = stack.pop();
			size++;
			for (const d of [-1, 1, -W, W]) if (on[j + d] === 1) { on[j + d] = 2; stack.push(j + d); }
		}
		if (size > 6) n++;
	}
	return n;
}
for (const name of names) {
	const all = frames.filter(f => f.name === name), rest = all[0]; let before = null; const pace = { head: 0, tail: 0 };
	for (const f of all) {
		const a = picture(f, "a"), b = picture(f, "b");
		// Words that can be read at rest can be read in every frame. Not checked while one theme fades
		// into another: then all words of the island fade, with the highlight or without.
		const melts = f.base !== rest.base && f.base !== all.at(-1).base;
		const now = melts ? [] : bands(f, a, b),
			had = name.startsWith("lone") || name === "column-slid" || name.startsWith("tools") ? null
				: bands(rest, picture(rest, "a"), picture(rest, "b"));
		for (const [n, [i, x, c, inside]] of now.entries()) {
			if (had ? had[n][2] < 4.5 || !had[n][3] : c < 1.6 || !inside) continue;
			tested++; if (c < least) { least = c; where = `${name} ${f.step}, button ${i}, at ${x}`; }
			// The aim is 3, but a stroke of Nunito is thinner than a pixel, so its darkest pixel gets a little less.
			if (c < 2.8) no(`${name}, frame ${f.step}: the words of button ${i} at ${x} have a contrast of ${c.toFixed(2)}`);
		}
		if (told && !name.startsWith("lone") && name !== "theme") {
			const p = pieces(f, b);
			if (p > 1) no(`${name}, frame ${f.step}: ${p} plates in the accent`);
			if (p === 0 && !/hop|out|in$/.test(name)) no(`${name}, frame ${f.step}: no plate`);
		}
		if (before && !f.away && !before.away && before.there > 0.1 && f.there > 0.1) {
			// The longest way it may have to go: from its head or its tail to the goal before or the goal now.
			const to = (g, from) => Math.hypot(g[0] - from[0] + g[2] / 2, g[1] - from[1] + g[3] / 2);
			const way = Math.max(40, ...[before.goal, f.goal].flatMap(g => [to(g, before.head), to(g, before.tail)]));
			for (const part of ["head", "tail"]) {
				const d = Math.hypot(f[part][0] - before[part][0], f[part][1] - before[part][1]);
				if (
					d > 0.31 * way + pace[part] + (name === "column-slid" ? 14 : 1)
					+ Math.max(
						...f.boxes.map(
							(x, i) => before.boxes[i] ? Math.abs(x[0] - before.boxes[i][0]) + Math.abs(x[2] - before.boxes[i][2]) : 0
						),
						0
					)
				) no(`${name}, frame ${f.step}: its ${part} leaps ${d.toFixed(1)} on a way of ${way.toFixed(0)}`);
				pace[part] = d;
			}
		}
		// A highlight on a wide row that goes up or down has no neck: it is nowhere much narrower than the row.
		if (name.startsWith("wide")) {
			const y0 = Math.min(f.head[1] - f.head[3], f.tail[1] - f.tail[3]) + 30,
				y1 = Math.max(f.head[1] + f.head[3], f.tail[1] + f.tail[3]) + 30, accs = f.plates.flat().map(hex);
			let least = 540;
			for (let y = Math.ceil(y0) + 1; y < Math.floor(y1) - 1; y++) {
				let n = 0;
				for (let x = 0; x < W; x++) {
					const k = (y * W + x) * 3;
					if (accs.some(acc => Math.abs(b[k] - acc[0]) + Math.abs(b[k + 1] - acc[1]) + Math.abs(b[k + 2] - acc[2]) < 30)) n++;
				}
				least = Math.min(least, n);
			}
			if (least < 440) no(`${name}, frame ${f.step}: a neck of ${least} in a row of 540`);
		}
		// It stays between the button it comes from and the one it goes to, wherever these are in this frame.
		if (name.startsWith("tools") && f.boxes.length) {
			const [p, q] = name === "tools" ? [0, 3] : [4, 1], l = Math.min(f.boxes[p][0], f.boxes[q][0]) - 30,
				r = Math.max(f.boxes[p][0] + f.boxes[p][2], f.boxes[q][0] + f.boxes[q][2]) - 30;
			for (const part of ["head", "tail"])
				if (f[part][0] - f[part][2] < l - 0.5 || f[part][0] + f[part][2] > r + 0.5)
					no(
						`${name}, frame ${f.step}: its ${part} is outside, ${(f[part][0] - f[part][2]).toFixed(1)} to ${(f[part][0] + f[part][2]).toFixed(1)} in ${l.toFixed(1)} to ${r.toFixed(1)}`
					);
		}
		before = f;
	}
	const end = all.at(-1);
	if (name === "hop-cut" && !all.some(f => f.away)) no(`${name}: it runs in from out of sight`);
	if (all.length > 20 && (end.moving || end.clock)) no(`${name}: still moving after ${all.length} frames`);
	console.log(`ok: ${name}, ${all.length} frames`);
}
for (const [x, y] of [["rest", "rest-plain"], ["rest-grid", "rest-grid-plain"]]) if (names.includes(x)) for (const w of ["a", "b"]) {
	const p = picture(frames.findLast(f => f.name === x), w), q = picture(frames.findLast(f => f.name === y), w); let n = 0, most = 0;
	for (let i = 0; i < p.length; i++) if (p[i] !== q[i]) { n++; most = Math.max(most, Math.abs(p[i] - q[i])); }
	// The glow may be rounded differently, by one step in a pixel or two.
	if (most > 1 || n > 6) no(`${x}: ${n} values differ from the button's own box, by ${most} at most`);
}
for (const [n, i] of [["shown", 3], ["calm", 0]])
	for (const f of frames.filter(f => f.name === n))
		if (f.moving || Math.abs(f.head[0] - f.boxes[i][0] + 30 - f.boxes[i][2] / 2) > 0.01) no(`${n}: the highlight is not simply there`);
console.log(`words: ${tested} places looked at, the least contrast is ${least.toFixed(2)} (${where})${told ? "" : "; its pieces were not counted"}`);
process.exit(bad ? 1 : 0);
