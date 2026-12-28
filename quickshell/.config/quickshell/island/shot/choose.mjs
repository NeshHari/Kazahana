// The geometry of choosing a part of the screen, without Qt. Tested by tests/choose.test.mjs.
// A part is { x, y, width, height } in units, and lies on whole pixels, `dense` to a unit.

const round = (v, dense) => Math.round(v * dense) / dense;
const held = (v, low, high) => Math.max(low, Math.min(high, v));

/** Fits a part onto the screen, no smaller than `least`. */
export function within(r, width, height, dense, least = 4) {
	const x = held(round(r.x, dense), 0, width - least), y = held(round(r.y, dense), 0, height - least);
	return { x, y, width: round(held(r.width, least, width - x), dense), height: round(held(r.height, least, height - y), dense) };
}
/** Moves a part without changing its size; it stops at the screen's edges. */
export function moved(p, dx, dy, width, height, dense) {
	return within(
		{ x: held(p.x + dx, 0, width - p.width), y: held(p.y + dy, 0, height - p.height), width: p.width, height: p.height }, width, height,
		dense
	);
}
/** The side under the pointer: [-1, 0] is the left one, [1, 1] the lower right corner, null none. */
export function grip(p, x, y, reach = 9) {
	const far = reach * 1.6, inner = (size, near) => Math.min(near, size / 4);
	const l = x - p.x, r = x - p.x - p.width, t = y - p.y, b = y - p.y - p.height;
	if (l < -far || r > far || t < -far || b > far) return null;
	const on = (low, high, size, near) => low >= -near && low <= inner(size, near) ? -1 : high <= near && high >= -inner(size, near) ? 1
		: 0;
	// A corner is easier to get than a side.
	const cx = on(l, r, p.width, far), cy = on(t, b, p.height, far);
	if (cx && cy) return [cx, cy];
	const sx = on(l, r, p.width, reach), sy = on(t, b, p.height, reach);
	return sx || sy ? [sx, sy] : null;
}
/** The eight handles, clockwise from the upper left. */
export const GRIPS = [[-1, -1], [0, -1], [1, -1], [1, 0], [1, 1], [0, 1], [-1, 1], [-1, 0]];

/** The position of the nearest edge within `reach` of v that runs beside low..high, else NaN. An edge is
 * [position, from, to]. */
export function near(v, lines, low, high, reach) {
	let best = NaN, least = reach;
	for (let i = 0; i < lines.length; i++) {
		const l = lines[i], d = Math.abs(l[0] - v);
		if (d <= least && l[1] <= high + 24 && l[2] >= low - 24) { if (d < least || Number.isNaN(best)) best = l[0]; least = d; }
	}
	return best;
}
/** The next edge after v that runs beside low..high, forwards (1) or backwards (-1); the last is the screen's own. */
export function next(v, step, lines, low, high, end) {
	let best = step > 0 ? end : 0;
	for (let i = 0; i < lines.length; i++) {
		const l = lines[i];
		if (l[1] > high || l[2] < low) continue;
		if (step > 0 ? l[0] > v + 1.5 && l[0] < best : l[0] < v - 1.5 && l[0] > best) best = l[0];
	}
	return best;
}
/** The box between two corners, whichever way it was drawn. */
export function between(x1, y1, x2, y2) {
	return { x: Math.min(x1, x2), y: Math.min(y1, y2), width: Math.abs(x2 - x1), height: Math.abs(y2 - y1) };
}

/** The part after a drag from (fromX, fromY) to (x, y), starting from `was`. how: "new", "move", or a side as
 * from grip(). Gives { part, x, y }: x and y are the edges it snapped to, or NaN. With reach 0 nothing snaps. */
export function pulled(how, was, fromX, fromY, x, y, lines, reach, width, height, dense) {
	const dx = x - fromX, dy = y - fromY;
	let atX = NaN, atY = NaN, p;
	if (how === "move") {
		p = {
			x: held(was.x + dx, 0, width - was.width), y: held(was.y + dy, 0, height - was.height), width: was.width, height: was.height
		};
		if (reach) {
			const l = near(p.x, lines.x, p.y, p.y + p.height, reach), r = near(p.x + p.width, lines.x, p.y, p.y + p.height, reach);
			const t = near(p.y, lines.y, p.x, p.x + p.width, reach), b = near(p.y + p.height, lines.y, p.x, p.x + p.width, reach);
			const left = !(Math.abs(r - p.x - p.width) < Math.abs(l - p.x)) && !Number.isNaN(l),
				up = !(Math.abs(b - p.y - p.height) < Math.abs(t - p.y)) && !Number.isNaN(t);
			if (left) { atX = l; p.x = l; } else if (!Number.isNaN(r)) { atX = r; p.x = r - p.width; }
			if (up) { atY = t; p.y = t; } else if (!Number.isNaN(b)) { atY = b; p.y = b - p.height; }
		}
		return { part: moved(p, 0, 0, width, height, dense), x: atX, y: atY };
	}
	// (ax, ay) is the corner that stays, (bx, by) the one that follows the pointer.
	const [sx, sy] = how === "new" ? [1, 1] : how;
	let ax = how === "new" ? fromX : sx < 0 ? was.x + was.width : was.x, ay = how === "new" ? fromY : sy < 0 ? was.y + was.height : was.y;
	let bx = how === "new" ? x : sx < 0 ? was.x + dx : was.x + was.width + (sx ? dx : 0),
		by = how === "new" ? y : sy < 0 ? was.y + dy : was.y + was.height + (sy ? dy : 0);
	bx = held(bx, 0, width); by = held(by, 0, height);
	if (reach && sx) { atX = near(bx, lines.x, Math.min(ay, by), Math.max(ay, by), reach); if (!Number.isNaN(atX)) bx = atX; }
	if (reach && sy) { atY = near(by, lines.y, Math.min(ax, bx), Math.max(ax, bx), reach); if (!Number.isNaN(atY)) by = atY; }
	return { part: within(between(ax, ay, bx, by), width, height, dense), x: atX, y: atY };
}
/** The part after an arrow key: by `step`, or with `edge` as far as the next edge. */
export function keyed(p, way, sizing, step, edge, lines, width, height, dense) {
	let dx = way[0] * step, dy = way[1] * step;
	if (edge) {
		const x = p.x + (sizing ? p.width : 0), y = p.y + (sizing ? p.height : 0);
		dx = way[0] ? next(x, way[0], lines.x, p.y, p.y + p.height, width) - x : 0;
		dy = way[1] ? next(y, way[1], lines.y, p.x, p.x + p.width, height) - y : 0;
	}
	return sizing ? within({ x: p.x, y: p.y, width: p.width + dx, height: p.height + dy }, width, height, dense)
		: moved(p, dx, dy, width, height, dense);
}
/** The first window under a point. */
export function under(offers, x, y) { return offers.findIndex(r => x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height); }
