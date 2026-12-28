// The logic of drawing on a screenshot, without Qt. Marks are plain values in a list and are never
// changed in place: every function gives a new list or value, so undo can keep the old ones.
// Tested by tests/marks.test.mjs.
//
// A mark: { id, kind, style, x, y, w, h, turn, ink, size, text, … }. The drag began at x, y and went
// w, h from there, negative to the left and up. `turn` is in degrees, round the middle.

// --- Undo and redo.
// How many steps can be undone.
export const DEEP = 200;
// Adds `now`, { marks, ground }, to the past before a change. `tag` names the change: the same tag
// twice in a row is one step, so a whole drag is undone at once. "" is always a separate step.
export function step(past, now, tag, last) {
	return tag && tag === last ? past : [...past.slice(1 - DEEP), now];
}
// One step back or forth: { now, past, undone } afterwards, or null at the end.
export function back(now, past, undone) {
	return past.length ? { now: past[past.length - 1], past: past.slice(0, -1), undone: [...undone, now] } : null;
}
export function forth(now, past, undone) {
	return undone.length ? { now: undone[undone.length - 1], past: [...past, now], undone: undone.slice(0, -1) } : null;
}

// --- The list.
export const changed = (marks, id, what) => marks.map(m => m.id === id ? Object.assign({}, m, what) : m);
export const without = (marks, id) => marks.filter(m => m.id !== id);
export const fresh = marks => marks.reduce((n, m) => Math.max(n, m.id), 0) + 1;
// Moves a mark one place up or down within its layer. The list has the marks of all layers in one
// order, so marks of other layers are skipped.
export function lifted(marks, id, by, layer) {
	const at = marks.findIndex(m => m.id === id);
	if (at < 0) return marks;
	let to = at + by;
	while (marks[to] && layer(marks[to]) !== layer(marks[at])) to += by;
	if (!marks[to]) return marks;
	const all = marks.slice(), [it] = all.splice(at, 1);
	all.splice(to, 0, it);
	return all;
}
// The mark Tab goes to. With none chosen, the one chosen last, or else the newest.
export function next(marks, id, last, by) {
	if (!marks.length) return 0;
	const at = marks.findIndex(m => m.id === id);
	if (at < 0) return (marks.find(m => m.id === last) ?? marks[marks.length - 1]).id;
	return marks[(at + by + marks.length) % marks.length].id;
}
// The label of each number mark, counted in the order they were made, so a deleted one leaves no gap.
export function numbers(marks) {
	const said = {}, n = {};
	for (const m of marks.filter(m => m.kind === "number").sort((a, b) => a.id - b.id)) {
		n[m.style] = (n[m.style] ?? 0) + 1;
		said[m.id] = m.style === "letters" ? letter(n[m.style]) : String(n[m.style]);
	}
	return said;
}
export function letter(n) {
	let s = "";
	for (; n > 0; n = Math.floor((n - 1) / 26)) s = String.fromCharCode(65 + (n - 1) % 26) + s;
	return s;
}

// --- Where things are.
export const sized = (size, by) => Math.max(2, Math.min(16, size + by));
// A mark made by key starts in the middle of the part.
export function middle(part, by) {
	const w = Math.min(160, part.width * 0.4), h = Math.min(90, part.height * 0.4);
	const cx = part.x + part.width / 2, cy = part.y + part.height / 2;
	return by === "point" ? { x: cx, y: cy, w: 0, h: 0 } : { x: cx - w / 2, y: cy - h / 2, w: w, h: h };
}
export const box = m => ({ x: Math.min(m.x, m.x + m.w), y: Math.min(m.y, m.y + m.h), w: Math.abs(m.w), h: Math.abs(m.h) });
// Turns p round c by `deg` degrees.
export function turned(p, c, deg) {
	if (!deg) return { x: p.x, y: p.y };
	const a = deg * Math.PI / 180, s = Math.sin(a), k = Math.cos(a), x = p.x - c.x, y = p.y - c.y;
	return { x: c.x + x * k - y * s, y: c.y + x * s + y * k };
}
export const centre = b => ({ x: b.x + b.w / 2, y: b.y + b.h / 2 });
// The eight grips of a box, as shares of its width and height.
export const SIDES = { nw: [0, 0], n: [0.5, 0], ne: [1, 0], e: [1, 0.5], se: [1, 1], s: [0.5, 1], sw: [0, 1], w: [0, 0.5] };
// A box after one grip is pulled to p. The opposite side stays where it is on the screen, even when the box is turned.
export function stretched(b, side, p, deg, square) {
	const c = centre(b), q = turned(p, c, -(deg ?? 0)), [sx, sy] = SIDES[side];
	let l = b.x, t = b.y, r = b.x + b.w, d = b.y + b.h;
	if (sx === 0) l = q.x; else if (sx === 1) r = q.x;
	if (sy === 0) t = q.y; else if (sy === 1) d = q.y;
	if (square && sx !== 0.5 && sy !== 0.5) {
		const most = Math.max(Math.abs(r - l), Math.abs(d - t)), w = Math.sign(r - l || 1) * most, h = Math.sign(d - t || 1) * most;
		if (sx === 0) l = r - w; else r = l + w;
		if (sy === 0) t = d - h; else d = t + h;
	}
	const w = Math.abs(r - l), h = Math.abs(d - t);
	const m = turned({ x: (l + r) / 2, y: (t + d) / 2 }, c, deg ?? 0);
	return { x: m.x - w / 2, y: m.y - h / 2, w: w, h: h };
}
const tidy = v => Math.abs(v) < 1e-9 ? 0 : v;
// With Shift: a box becomes a square, a line snaps to steps of 45 degrees.
export function squared(w, h) {
	const most = Math.max(Math.abs(w), Math.abs(h));
	return { w: Math.sign(w || 1) * most, h: Math.sign(h || 1) * most };
}
export function straight(w, h) {
	const a = Math.round(Math.atan2(h, w) / (Math.PI / 4)) * Math.PI / 4, far = Math.abs(w * Math.cos(a) + h * Math.sin(a));
	return { w: tidy(far * Math.cos(a)), h: tidy(far * Math.sin(a)) };
}
// The angle from c to the pointer, 0 being up. With Shift in steps of 15 degrees; near 0 it snaps to 0.
export function angle(c, p, even) {
	const a = Math.atan2(p.x - c.x, c.y - p.y) * 180 / Math.PI;
	return even ? Math.round(a / 15) * 15 : Math.abs(a) < 2 ? 0 : a;
}

// --- Hitting.
export function gap(p, a, b) {
	const x = b.x - a.x, y = b.y - a.y, l = x * x + y * y;
	const t = l ? Math.max(0, Math.min(1, ((p.x - a.x) * x + (p.y - a.y) * y) / l)) : 0;
	return Math.hypot(p.x - a.x - t * x, p.y - a.y - t * y);
}
export const inside = (p, b, more = 0) => p.x >= b.x - more && p.y >= b.y - more && p.x <= b.x + b.w + more && p.y <= b.y + b.h + more;
// "line" on the edge of a box or an oval, "inside" within it, "" elsewhere.
export function onBox(p, b, near, oval) {
	if (oval) {
		const rx = b.w / 2, ry = b.h / 2, c = centre(b), far = Math.hypot((p.x - c.x) / Math.max(1, rx), (p.y - c.y) / Math.max(1, ry)),
			wide = near / Math.max(1, Math.min(rx, ry));
		return Math.abs(far - 1) <= wide ? "line" : far < 1 ? "inside" : "";
	}
	if (!inside(p, b, near)) return "";
	return inside(p, { x: b.x + near, y: b.y + near, w: b.w - 2 * near, h: b.h - 2 * near }) && b.w > 2 * near && b.h > 2 * near ? "inside"
		: "line";
}
// bent: the point at t (0 to 1) on a bent line. onBent: how far p is from the whole line.
// `bend` is how far its middle was pulled away from the straight line.
export function bent(a, b, bend, t) {
	const cx = (a.x + b.x) / 2 + 2 * bend.x, cy = (a.y + b.y) / 2 + 2 * bend.y, s = 1 - t;
	return { x: s * s * a.x + 2 * s * t * cx + t * t * b.x, y: s * s * a.y + 2 * s * t * cy + t * t * b.y };
}
export function onBent(p, a, b, bend) {
	let least = Infinity, was = a;
	for (let i = 1; i <= 16; i++) { const q = bent(a, b, bend, i / 16); least = Math.min(least, gap(p, was, q)); was = q; }
	return least;
}

// --- Snapping.
// The line nearest to any of `sides` within `reach`: { by, at }, how far to move and the line itself.
export function nearest(sides, lines, reach) {
	let best = null;
	for (const s of sides) for (const l of lines) {
		const d = l - s;
		if (Math.abs(d) <= reach && (!best || Math.abs(d) < Math.abs(best.by))) best = { by: d, at: l };
	}
	return best;
}
// What a box can snap to: the part's edges and middle, the other marks, and the edges in the picture
// near it. `edges` comes from Watari: { across: [[y, from, to]], down: [[x, from, to]] }.
export function targets(b, edges, others, part, reach = 60) {
	const xs = [part.x, part.x + part.width / 2, part.x + part.width], ys = [part.y, part.y + part.height / 2, part.y + part.height];
	for (const [x, from, to] of edges.down ?? []) if (to >= b.y - reach && from <= b.y + b.h + reach) xs.push(x);
	for (const [y, from, to] of edges.across ?? []) if (to >= b.x - reach && from <= b.x + b.w + reach) ys.push(y);
	for (const o of others) { xs.push(o.x, o.x + o.w / 2, o.x + o.w); ys.push(o.y, o.y + o.h / 2, o.y + o.h); }
	return { xs, ys };
}

// What Watari found, without anything that touches one of `hidden`, each [x, y, w, h].
export function beyond(seen, hidden) {
	const free = (x, y, w, h) => !hidden.some(b => x <= b[0] + b[2] && x + w >= b[0] && y <= b[1] + b[3] && y + h >= b[1]);
	return {
		lines: seen.lines.filter(l => free(...l)), across: seen.across.filter(([y, from, to]) => free(from, y, to - from, 0)),
		down: seen.down.filter(([x, from, to]) => free(x, from, 0, to - from))
	};
}

// --- The marker, on lines of text.
// The bands from a to b, as when selecting text: one for each line of text Watari found. Away from
// any text it is one straight band, `thick` high. Each is [x, y, w, h].
export function bands(lines, a, b, thick) {
	const pad = 2, over = (l, p) => p.y >= l[1] - 4 && p.y <= l[1] + l[3] + 4 && p.x >= l[0] - 12 && p.x <= l[0] + l[2] + 12;
	const first = lines.find(l => over(l, a));
	if (!first) return [[Math.min(a.x, b.x), a.y - thick / 2, Math.max(1, Math.abs(b.x - a.x)), thick]];
	const band = (l, from, to) => [
		Math.max(l[0] - pad, from), l[1] - pad, Math.max(1, Math.min(l[0] + l[2] + pad, to) - Math.max(l[0] - pad, from)), l[3] + 2 * pad
	];
	const same = b.y >= first[1] - 4 && b.y <= first[1] + first[3] + 4;
	if (same) return [band(first, Math.min(a.x, b.x), Math.max(a.x, b.x))];
	// The lines of the same column between the two points, from top to bottom.
	const down = b.y > a.y, top = down ? a : b, end = down ? b : a;
	const rows = lines.filter(
		l => l[0] < first[0] + first[2] && l[0] + l[2] > first[0] && l[1] + l[3] >= top.y && l[1] <= end.y
	).sort((p, q) => p[1] - q[1]);
	return rows.map((l, i) => {
		const head = i === 0 && top.y <= l[1] + l[3], tail = i === rows.length - 1 && end.y >= l[1];
		return band(l, head ? top.x : l[0] - pad, tail ? end.x : l[0] + l[2] + pad);
	}).filter(r => r[2] > 1);
}
export function round(rects) {
	const x = Math.min(...rects.map(r => r[0])), y = Math.min(...rects.map(r => r[1]));
	return { x, y, w: Math.max(...rects.map(r => r[0] + r[2])) - x, h: Math.max(...rects.map(r => r[1] + r[3])) - y };
}

// --- The pen.
// Adds a point to the line once it is far enough from the last, pulled a little towards it to smooth out a shaky hand.
// Into the same array: a copy for every point would make a long line slower and slower. Says whether it did.
export function inked(points, p, least = 3) {
	const n = points.length;
	if (!n) { points.push([p.x, p.y]); return true; }
	const [x, y] = points[n - 1];
	if (Math.hypot(p.x - x, p.y - y) < least) return false;
	points.push([x + (p.x - x) * 0.6, y + (p.y - y) * 0.6]);
	return true;
}
// Drops the points the shape does not need, those within `off` of it (Douglas and Peucker).
export function thinned(points, off = 0.6) {
	if (points.length < 3) return points;
	const keep = new Uint8Array(points.length), todo = [[0, points.length - 1]];
	keep[0] = keep[points.length - 1] = 1;
	while (todo.length) {
		const [a, b] = todo.pop();
		let far = off, at = -1;
		for (let i = a + 1; i < b; i++) {
			const d = gap({ x: points[i][0], y: points[i][1] }, { x: points[a][0], y: points[a][1] }, { x: points[b][0], y: points[b][1] });
			if (d > far) { far = d; at = i; }
		}
		if (at > 0) { keep[at] = 1; todo.push([a, at], [at, b]); }
	}
	return points.filter((_, i) => keep[i]);
}
// The points as one smooth SVG path: curves between the midpoints, with the points themselves as
// control points. `sx` and `sy` stretch it.
export function path(points, sx = 1, sy = 1) {
	const f = v => +v.toFixed(2), P = points.map(([x, y]) => [x * sx, y * sy]);
	if (!P.length) return "";
	if (P.length === 1) return `M${f(P[0][0])},${f(P[0][1])}l0.01,0`;
	let d = `M${f(P[0][0])},${f(P[0][1])}`;
	for (let i = 1; i < P.length - 1; i++)
		d += `Q${f(P[i][0])},${f(P[i][1])} ${f((P[i][0] + P[i + 1][0]) / 2)},${f((P[i][1] + P[i + 1][1]) / 2)}`;
	const z = P[P.length - 1];
	return d + `L${f(z[0])},${f(z[1])}`;
}
// A piece of the same path, from the midpoint before point `from` to the midpoint before `to`, or
// to the end. While a line is being drawn, only its last piece is built again.
export function stretch(points, from, to) {
	const f = v => +v.toFixed(2), mid = i => [(points[i - 1][0] + points[i][0]) / 2, (points[i - 1][1] + points[i][1]) / 2],
		n = points.length;
	const [x, y] = from ? mid(from) : points[0];
	let d = `M${f(x)},${f(y)}`;
	for (let i = Math.max(1, from); i < Math.min(to, n - 1); i++) {
		const m = mid(i + 1);
		d += `Q${f(points[i][0])},${f(points[i][1])} ${f(m[0])},${f(m[1])}`;
	}
	return to >= n ? d + `L${f(points[n - 1][0])},${f(points[n - 1][1])}` : d;
}

// --- The magnifier.
// Where the enlarged copy goes: beside the original and inside the part, on the first side with
// room, or else the side with the most. Gives its middle relative to the middle of the original.
export function beside(b, zoom, part) {
	const w = b.w * zoom, h = b.h * zoom, c = centre(b), space = 24;
	const room = {
		right: part.x + part.width - (b.x + b.w), left: b.x - part.x, below: part.y + part.height - (b.y + b.h), above: b.y - part.y
	};
	const fits = [["right", w], ["below", h], ["left", w], ["above", h]].find(([s, need]) => room[s] >= need + space);
	const to = fits ? fits[0] : Object.keys(room).sort((p, q) => room[q] - room[p])[0];
	const x = to === "right" ? c.x + b.w / 2 + space + w / 2 : to === "left" ? c.x - b.w / 2 - space - w / 2 : c.x;
	const y = to === "below" ? c.y + b.h / 2 + space + h / 2 : to === "above" ? c.y - b.h / 2 - space - h / 2 : c.y;
	const held = (v, half, from, all) => all < 2 * half ? from + all / 2 : Math.max(from + half + 4, Math.min(from + all - half - 4, v));
	return { x: held(x, w / 2, part.x, part.width) - c.x, y: held(y, h / 2, part.y, part.height) - c.y };
}

// --- Saving.
// Qt draws a whole number of units, which at a scale of 1.5 may not be whole pixels. unit() is the
// fewest units that are; the picture is drawn up to the next multiple of it, and Watari trims it.
export function unit(dense) {
	for (let n = 1; n < 120; n++) if (Math.abs(n * dense - Math.round(n * dense)) < 0.001) return n;
	return 120;
}
export const whole = (length, dense) => Math.ceil(length / unit(dense) - 0.001) * unit(dense);
export const hex = (r, g, b) => "#" + [r, g, b].map(v => Math.round(v).toString(16).padStart(2, "0")).join("");
