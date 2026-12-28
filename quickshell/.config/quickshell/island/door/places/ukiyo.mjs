// Where the bird, its branch and the text are in the two Ukiyo wallpapers, on a screen of any
// shape. There is no Qt in here, so node can test it (tests/check/w-door-ukiyo).
import { on, astray, moon } from "../place.mjs";

/** A point on a branch at t, moved `off` pixels sideways: downwards, if the branch is level. brush.vert does the same. */
export function beside(limb, t, off) {
	const c = limb.curve, o = on(c, t), l = Math.hypot(o.dx, o.dy) || 1,
		s = (c[6] < c[0] ? -1 : 1) * (off + astray(t, limb.seed) * limb.rough) / l;
	return { x: o.x - s * o.dy, y: o.y + s * o.dx };
}

/** How far the hour moves the disc to either side of noon (Living.sampleHour). */
export const ENDS = 0.85;
/** The disc of a scene at noon and at the two ends of its way. A still picture has it at noon. */
export function discs(name, w, h, living) { return [0, -ENDS, ENDS].map(arc => moon({ name }, w, h, arc, living)); }
/** The size of the bird when awake, in the logo's units from the middle of its feet. */
export const BIRD = { high: 162, wide: 74, middle: 72 };

/** The picture on a screen: a living scene fills any shape, a still one is cropped to it. */
export function frame(w, h, living) {
	const wide = living ? w / h : 1.6, unit = living ? h : Math.max(w / 1.6, h);
	return { unit, at: (u, v) => ({ x: w / 2 + (u - 0.5) * wide * unit, y: h / 2 + (v - 0.5) * unit }) };
}
const clip = (v, a, b) => Math.max(a, Math.min(b, v));
/** A branch from `from` to `to`. `belly` bends it: two control points, each as shares along the way and to the side. */
function stroke(from, to, belly, thick, seed, rough) {
	const dx = to.x - from.x, dy = to.y - from.y, p = ([t, off]) => [from.x + dx * t - dy * off, from.y + dy * t + dx * off];
	return { curve: [from.x, from.y, ...p(belly[0]), ...p(belly[1]), to.x, to.y], thick, seed, rough };
}
/** The t at which a branch passes x. */
export function across(limb, x) {
	let best = 0, near = Infinity;
	for (let t = 0; t <= 1; t += 0.002) { const d = Math.abs(on(limb.curve, t).x - x); if (d < near) { near = d; best = t; } }
	return best;
}

/** Yoake: the branch comes in from the right, below the disc and in front of the hills. */
export function yoake(w, h, living = true) {
	const f = frame(w, h, living), all = discs("yoake", w, h, living), [noon, left] = all;
	const tall = w < h * 1.3, u = h, size = Math.min(0.0015 * h, 0.0025 * w), edge = clip(w * 0.062, u * 0.045, u * 0.13);
	// Clear below the disc at every hour, and a little beside it.
	const x = clip(noon.x - 0.14 * u, 150 * size, w - 0.42 * u), y = noon.y + noon.r + 0.272 * u;
	const step = (tall ? 0.035 : 0.055) * u, tip = Math.max(tall ? 0.02 * w : 0, x - step - 0.255 * u);
	const root = { x: w + 0.05 * u, y: y - Math.min(0.17 * u, 0.34 * (w - x)) };
	const main = {
		curve: [root.x, root.y, x + (root.x - x) * 0.60, y - 0.012 * u, x + 0.10 * u, y + 0.030 * u, tip, y - 0.052 * u],
		thick: [0.0255 * u, 0.0042 * u], seed: 1, rough: 0.010 * u
	};
	const limbs = [main], perch = across(main, x), near = across(main, x - step);
	const grow = (from, dx, dy, belly, thick, seed) => {
		const at = across(main, from), o = beside(main, at, 0);
		limbs.push(
			Object.assign(
				stroke(o, { x: o.x + dx * u, y: o.y + dy * u }, belly, [thick * u, 0.0022 * u], seed, 0.050 * u * Math.hypot(dx, dy)),
				{ at }
			)
		);
	};
	if (x - step - 0.150 * u > 0.08 * u) grow(x - step - 0.150 * u, -0.055, -0.150, [[0.3, 0.16], [0.7, 0.20]], 0.0070, 2);
	grow(x + 0.215 * u, -0.100, 0.100, [[0.35, 0.18], [0.7, 0.16]], 0.0072, 3);
	if (w - x > 0.55 * u) grow(x + 0.430 * u, 0.050, -0.215, [[0.3, -0.10], [0.7, -0.14]], 0.0092, 4);
	// The field goes on the lake, or in the sky if the screen shows too little of the lake.
	const shore = f.at(0, 0.822).y, top = tall ? 0.045 * h : 0.115 * h;
	// The time ends left of the disc, and left of the bird if that reaches up so far.
	const free = Math.min(left.x - left.r - 0.05 * u, y - BIRD.high * size < top + 0.42 * h ? x - step - 0.17 * u : w);
	const timeRoom = {
		x: edge, y: top, width: tall ? w - 2 * edge : free - edge,
		height: tall ? Math.max(0.10 * h, noon.y - noon.r - 0.03 * h - top) : 0.27 * h
	};
	const wet = 0.952 * h - shore >= 0.127 * h;
	const fieldRoom = {
		x: edge, y: wet ? shore + 0.015 * h : timeRoom.y + timeRoom.height + 0.01 * h,
		width: tall ? w - 2 * edge : Math.min(0.62 * u, timeRoom.width), height: wet ? 0.952 * h - shore - 0.015 * h : 0.125 * h
	};
	const edgeRoom = { x: edge, y: (wet ? 0.956 : 0.016) * h, width: w - 2 * edge, height: 0.034 * h };
	return { tall, wet, shore, unit: u, size, discs: all, limbs, perch, near, x, y, timeRoom, fieldRoom, edgeRoom };
}
/** The buds of Yoake: on which limb (by its seed), where along it, how far beside it and how large, in the logo's units, and the turn in radians. */
export const BUDS = [
	{ on: 1, at: 0.990, off: -3, size: 11, turn: -0.5 }, { on: 2, at: 0.985, off: 0, size: 12, turn: 0.2 },
	{ on: 2, at: 0.58, off: 6, size: 9, turn: 1.1 },
	{ on: 3, at: 0.985, off: 1, size: 11, turn: 2.5 }, { on: 3, at: 0.55, off: -6, size: 8.5, turn: 0.7 },
	{ on: 1, at: 0.40, off: -8, size: 9, turn: 0.3 },
	{ on: 4, at: 0.990, off: 0, size: 12, turn: 0.1 }, { on: 4, at: 0.66, off: 7, size: 10, turn: 1.0 },
	{ on: 4, at: 0.36, off: -7, size: 8.5, turn: -0.8 },
];

/** Susuki: a low bough comes out of the meadow on the left, in front of the large disc. */
export function susuki(w, h, living = true) {
	const all = discs("susuki", w, h, living), [noon, , late] = all;
	const tall = w < h * 1.3, u = h, size = Math.min(0.00128 * h, 0.0022 * w), edge = clip(w * 0.062, u * 0.045, u * 0.13);
	// Beside the disc and lower, so that the bird covers only a sliver of it.
	const x = clip(noon.x + (tall ? 0.165 : 0.19) * u, 0.24 * u, w - 0.22 * u),
		y = Math.min(noon.y + noon.r * (tall ? 1.27 : 1.22), 0.72 * h);
	const step = 0.02 * u, root = { x: -0.05 * u, y: Math.min(y + 0.16 * u, 0.93 * h) }, tip = x + step + 0.185 * u;
	const main = {
		curve: [root.x, root.y, x * 0.42, y + 0.055 * u, x - 0.05 * u, y + 0.028 * u, tip, y - 0.040 * u], thick: [0.0250 * u, 0.0040 * u],
		seed: 6, rough: 0.010 * u
	};
	const limbs = [main], perch = across(main, x), near = across(main, x + step);
	const grow = (from, dx, dy, belly, thick, seed) => {
		const at = across(main, from), o = beside(main, at, 0);
		limbs.push(
			Object.assign(
				stroke(o, { x: o.x + dx * u, y: o.y + dy * u }, belly, [thick * u, 0.0020 * u], seed, 0.050 * u * Math.hypot(dx, dy)),
				{ at }
			)
		);
	};
	if (x > 0.42 * u) grow(x - 0.330 * u, -0.075, -0.150, [[0.3, 0.12], [0.7, 0.16]], 0.0082, 7);
	grow(x + step + 0.105 * u, 0.070, -0.095, [[0.3, -0.14], [0.7, -0.18]], 0.0056, 8);
	const free = Math.max(late.x + late.r + 0.05 * u, x + step + 0.13 * u), room = w - edge - free, wide = Math.min(room, 0.84 * u);
	const timeRoom = tall ? { x: edge, y: 0.052 * h, width: w - 2 * edge, height: Math.min(0.14 * h, noon.y - noon.r - 0.205 * h) }
		: { x: free + room - wide, y: 0.10 * h, width: wide, height: 0.27 * h };
	const fieldRoom = { x: timeRoom.x, y: timeRoom.y + timeRoom.height + 0.012 * h, width: timeRoom.width, height: 0.13 * h };
	const edgeRoom = { x: edge, y: 0.016 * h, width: w - 2 * edge, height: 0.034 * h };
	return { tall, unit: u, size, discs: all, limbs, perch, near, x, y, timeRoom, fieldRoom, edgeRoom };
}

/** Where fireflies can light up in the meadow, or by day petals in the air above it: never on the text, the disc or the bird. */
export function lights(plan, w, h, day = false, many = 34) {
	const out = [], u = plan.unit, part = n => { const v = Math.sin(n * 127.1 + 11.7) * 43758.5453; return v - Math.floor(v); };
	const off = (r, x, y, by) => x < r.x - by || x > r.x + r.width + by || y < r.y - by || y > r.y + r.height + by;
	for (let i = 0; i < 900 && out.length < many; i++) {
		// Two of three are around the bird, the rest anywhere in the grass.
		const wide = i % 3 ? 0.62 * u : w, x = i % 3 ? plan.x + (part(i) - 0.38) * 2 * wide * 0.8 : part(i) * w,
			y = h * (day ? 0.24 + 0.50 * part(i + 0.37) : 0.40 + 0.50 * Math.sqrt(part(i + 0.37))), big = part(i + 0.71);
		if (x < 0.02 * u || x > w - 0.02 * u) continue;
		if (plan.discs.some(d => Math.hypot(x - d.x, y - d.y) < d.r + 0.03 * u)) continue;
		if (Math.abs(x - plan.x - 0.02 * u) < 125 * plan.size && y < plan.y + 0.05 * u) continue;
		if (![plan.timeRoom, plan.fieldRoom, plan.edgeRoom].every(r => off(r, x, y, 0.03 * u))) continue;
		if (out.some(o => Math.hypot(o.x - x, o.y - y) < Math.min(0.055 * u, 0.07 * w))) continue;
		out.push({ x, y, big, turn: part(i + 0.13) });
	}
	return out;
}
