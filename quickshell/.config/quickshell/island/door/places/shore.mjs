// Where things are on the dragon (Garyu) and on the shore (Nagisa), on a screen of any shape.
// There is no Qt in here, so node can test it (tests/check/w-door-cat.mjs).
//
// Both scenes adapt to the shape of the screen, so points in them are given in the scene's own
// coordinates, where 1 is the height of the picture. The numbers are those of
// seseragi/shaders/garyu.frag and nagisa.frag: change them in both.

const clamp = (v, a, b) => Math.max(a, Math.min(b, v));

/** From the dragon's coordinates (x from the middle, y from the top) to pixels of a screen of w by h, and
 * back. `living`: the scene is drawn for this screen; otherwise it is the still picture, cropped to it. */
export function dragon(w, h, living = true) {
	const R = living ? w / h : 1.6, unit = living ? h : Math.max(w / 1.6, h);
	const zoom = clamp(R / 1.25, 0.62, 1), over = 0.62 * (1 - zoom), k = unit * zoom;
	return {
		k, over,
		to: (x, y) => ({ x: w / 2 + (x + over) * k, y: h / 2 + unit / 2 - (1 - y) * k }),
		from: (px, py) => ({ x: (px - w / 2) / k - over, y: 1 - (h / 2 + unit / 2 - py) / k }),
	};
}

// The two arches the bird can sit on: middle, radius, half the width, and where along the body the top is.
export const ARCHES = [{ x: -0.36, y: 0.95, r: 0.60, w: 0.135, along: 0 }, { x: 0.63, y: 0.90, r: 0.41, w: 0.088, along: 1.9 }];
/** A point on an arch: `an` radians from its top, `v` from its belly (-1) to the ridge (1). `breath` is how far the dragon has breathed in. */
export function onArch(a, an, v, breath = 0) {
	const wide = a.w * (1 + 0.035 * breath) * (1 - 0.10 * an), l = a.r + v * wide;
	return { x: a.x + l * Math.sin(an), y: a.y - l * Math.cos(an), u: an * a.r + a.along };
}
/** The nth gap between two spines of the mane: its angle from the arch's top. */
export const gap = (a, n) => ((n + 0.07) * 0.733 * a.w - a.along) / a.r;

/** From the shore's coordinates (from the middle of the picture) to pixels, and back. */
export function shore(w, h, living = true) {
	const R = living ? w / h : 1.6, unit = living ? h : Math.max(w / 1.6, h), zoom = Math.max(1, 1.30 / R), k = unit / zoom;
	return { k, to: (x, y) => ({ x: w / 2 + x * k, y: h / 2 + y * k }), from: (px, py) => ({ x: (px - w / 2) / k, y: (py - h / 2) / k }) };
}
/** Whether a still picture, cropped to the screen, still shows the bird's perch. If not, the lock draws
 * the scene over it, laid out for this screen. */
export const shows = (w, h) => w > h * 1.5 && w < h * 2;
export const STONE = { x: 0.47, y: 0.20, r: 0.088 };

/** The layout on the dragon: where the bird, the time and the field are. */
export function garyu(w, h, living = true) {
	const at = dragon(w, h, living), right = at.from(w, 0).x, tall = w < h * 1.1;
	// On an upright screen the second arch is off the screen, and on a narrow one there is no room beside it.
	const far = right > 0.62, narrow = !tall && right < 0.74, arch = ARCHES[far ? 1 : 0];
	const seats = !far ? [-1, 0] : narrow ? [27, 26] : [28, 27];
	const under = at.to(-0.36, 0).x, square = tall && w > h * 0.8;
	const size = at.k * (far ? 0.00142 : square ? 0.00140 : 0.00160);
	// Beside the great arch's foot, with room at its right end for the eye that shows the word.
	const field = square || narrow ? under : tall ? w / 2 : at.to(Math.min(right - 0.235, 0.60), 0).x,
		wide = tall ? w * (square ? 0.50 : 0.58) : h * (narrow ? 0.50 : 0.37);
	const time = tall ? w * 0.84 : Math.min(h * 0.56, 2 * (under - w * 0.03));
	return {
		at, arch, tall, size, seats: seats.map(n => ({ gap: gap(arch, n), v: far ? 0.94 : 0.92 })),
		// The spines in front of the bird, one on each side. Those of the large arch are as high as its face, so there only the one behind its back.
		spines: seats.map(n => [far ? n - 2 : n + 1, n + 1]),
		// In front of the sparks.
		aim: at.to(far ? 0.24 : -0.02, far ? 0.27 : -0.05),
		timeRoom: tall ? { x: w * 0.08, y: h * (square ? 0.04 : 0.06), width: time, height: h * (square ? 0.145 : 0.2) }
			: { x: under - time / 2, y: h * (narrow ? 0.658 : 0.725), width: time, height: h * (narrow ? 0.16 : 0.22) },
		fieldRoom: { x: field - wide / 2, y: h * (tall ? 0.80 : narrow ? 0.824 : 0.796), width: wide, height: h * 0.126 },
		edgeRoom: { x: w * 0.045, y: h * 0.955, width: w * 0.91, height: h * 0.03 },
	};
}

/** The layout on the shore. */
export function nagisa(w, h, living = true) {
	const at = shore(w, h, living), tall = w < h * 1.1, square = tall && w > h * 0.8;
	// The field and the line at the edge are on the sand beside the small stone; on an upright screen that line starts where the foam ends.
	const right = at.from(w, 0).x, from = tall ? w * (square ? 0.24 : 0.08) : at.to(0.165, 0).x,
		to = tall ? w * 0.92 : at.to(Math.min(right - 0.03, 0.75), 0).x;
	const foam = tall ? Math.max(w * 0.045, at.to(-0.34, 0).x) : from;
	return {
		at, tall, size: at.k * (tall ? 0.00160 : 0.00140), seats: [{ x: 0.456, y: 0.176 }, { x: 0.440, y: 0.184 }],
		// Where the three white birds are.
		aim: at.to(-0.17, -0.12),
		timeRoom: tall ? { x: w * 0.08, y: h * 0.065, width: w * (square ? 0.46 : 0.84), height: h * (square ? 0.17 : 0.19) }
			: { x: w * 0.055, y: h * 0.085, width: Math.min(h * 0.47, w * 0.33), height: h * 0.22 },
		fieldRoom: { x: from, y: h * (square ? 0.85 : tall ? 0.80 : 0.824), width: to - from, height: h * (square ? 0.10 : 0.126) },
		edgeRoom: { x: foam, y: h * 0.955, width: w * 0.955 - foam, height: h * 0.03 },
	};
}

/** The new share (0 to 1) of embers or rings after one letter more or less. `dice` is a random number from
 * 0 to 1. The steps are random and shrink as it fills, so nobody can count the letters by it. */
export function stir(had, way, dice) {
	return way > 0 ? had + (0.98 - had) * (0.07 + 0.20 * dice) : Math.max(0.05, had * (0.93 - 0.20 * dice));
}
