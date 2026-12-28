// The sums behind the effects, without Qt, so that they can be tested alone:
// node --test seseragi/effects/effects.test.mjs. README.md says what each effect is for.

const smooth = x => { const t = Math.max(0, Math.min(1, x)); return t * t * (3 - 2 * t); };
// The same small differences every time, so that a landing can be checked.
const jitter = i => { const x = Math.sin(i * 78.233 + 2.7183) * 43758.5453; return x - Math.floor(x); };

// What joins a pool. Lengths are in pixels, times in seconds. `sink` is how long a droplet
// takes to come out of the surface, and to go into it again.
export const ARRIVAL = {
	length: 0.72, fade: 0.2, first: 24, spread: 14, sink: 0.055, pull: 2300, most: 5, thrown: 0.42, from: 0.2, swing: 0.55, beat: 5.2,
	calm: 0.13
};

/** The surface t seconds after `volume` (an area, in px²) joined it with a `strength` of
 * 0 to 1: a bell-shaped heap, `heap` high and `wide` wide, a swing of the surface that adds
 * nothing, and the droplets in the air as [x, y, radius], y away from the surface. Heap and
 * droplets together are always the volume, until the last `fade` seconds, in which the pool
 * takes it in. */
export function arrival(volume, strength, t) {
	const A = ARRIVAL, s = Math.max(0, Math.min(1, strength));
	const n = s < A.from ? 0 : Math.round(2 + (A.most - 2) * s), drops = [];
	let out = 0, share = 0;
	const parts = Array.from({ length: n }, (_, i) => 0.5 + jitter(i + 1));
	for (const p of parts) share += p;
	for (let i = 0; i < n; i++) {
		const born = 0.015 + 0.035 * jitter(i + 20), up = (250 + 190 * jitter(i + 40)) * (0.55 + 0.45 * s);
		const flight = 2 * up / A.pull, tau = t - born;
		const area = volume * A.thrown * s * parts[i] / share * smooth(tau / A.sink) * (1 - smooth((tau - flight) / A.sink));
		if (!(area > 0)) continue;
		out += area;
		const r = Math.sqrt(area / Math.PI), side = (i - (n - 1) / 2) / Math.max(1, n - 1) * 2;
		// Those that fly wide start wide. Before it sets out it lies its own radius deep.
		drops.push([
			side * (10 + (170 + 80 * jitter(i + 60)) * Math.max(0, tau)), up * tau - A.pull * tau * tau / 2 - (tau < 0 ? r : 0), r
		]);
	}
	const wide = A.first * Math.sqrt(1 + A.spread * Math.max(0, t)), taken = 1 - smooth((t - A.length + A.fade) / A.fade);
	const heap = (volume - out) / (wide * Math.sqrt(2 * Math.PI)) * taken;
	return {
		heap, wide, swing: heap * A.swing * s * Math.exp(-t / A.calm) * Math.cos(2 * Math.PI * A.beat * t), drops, over: t >= A.length
	};
}

// The shutter time in seconds; the longest trail, and the shortest that is drawn, in pixels.
export const TRAIL = { shutter: 0.034, most: 150, least: 3 };
/** The way over which something at this speed (px/s) is smeared. Nothing for what is slow,
 * so that no trail hangs on at the end of a movement. */
export function smear(vx, vy) {
	const l = Math.hypot(vx, vy) * TRAIL.shutter;
	if (!(l > TRAIL.least && l < Infinity)) return [0, 0];
	const k = Math.min(TRAIL.most, l) / l * smooth((l - TRAIL.least) / 9);
	return [vx * TRAIL.shutter * k, vy * TRAIL.shutter * k];
}

/** The two shadows of something this high (0 lies on what is under it, 1 is an open panel) at
 * this speed, each [x, y, softness, strength]. Lifted, the far one goes down and gets softer
 * and stronger, and the near one, where it touches the ground, fades. */
export function shadows(height, vx = 0, vy = 0) {
	const h = Math.max(0, height), lag = v => 10 * Math.tanh(v / 5000) * Math.min(1, h);
	return {
		far: [-lag(vx), 2 + 13 * h - lag(vy) * 0.6, 3 + 17 * h, 0.16 + 0.34 * Math.min(1, h)],
		near: [0, 1.5, 2.2, 0.3 * Math.max(0, 1 - h * 0.7)]
	};
}

/** Where the light comes from for something that moves: from `light`, turned towards where
 * it goes. `lively`, 0 to 1, is how much brighter that makes the rim. */
export function gleam(light, vx = 0, vy = 0) {
	const l = Math.hypot(light[0], light[1]) || 1;
	const x = light[0] / l + 0.7 * Math.tanh(vx / 2600), y = light[1] / l + 0.35 * Math.tanh(vy / 2600), m = Math.hypot(x, y) || 1;
	return { x: x / m, y: y / m, lively: Math.tanh(Math.hypot(vx, vy) / 2600) };
}
