// The sums behind Bowl, without Qt: a liquid in a round glass, as much of the glass's wall wet as
// something has come. Lengths are in radii of the glass, angles in radians. What is measured
// decides how it behaves (KINDS), and everything can be turned round halfway.
import { step as spring } from "../water.mjs";

export const KINDS = {
	// A water clock: it runs out, and swings to and fro with the seconds.
	clock: { runs: [0.62, 0.09], swings: 0.026, restless: 0.2, swells: 0, leans: 0.10, leap: 0.03, falls: true, drops: false },
	// The tide: it comes in, or goes out, without anybody seeing it move; only its waves are seen.
	tide: { runs: [1.7, 0], swings: 0, restless: 0, swells: 1, leans: 0.02, leap: 0.03, falls: false, drops: false },
	// A pool: each thing done falls into it, and makes it rise.
	pool: { runs: [0.75, 0.12], swings: 0, restless: 0, swells: 0, leans: 0, leap: 0.004, falls: false, drops: true },
};
export const BOWL = {
	falls: 9.5,      // how fast a drop gets faster
	out: 0.62,       // how far below the glass the last drop is gone
	seconds: 0.5,    // how often it swings to and fro in a second, and how often in the last ten
	hurry: 1,
	swell: 0.95,     // how fast the slow waves run
	beat: 11, calms: 2.3, // how fast the ring of a drop runs, and how fast it is gone
	sways: 7.5, eases: 1.9, // the same for the swinging after something was poured in
	poured: 0.34,    // how long a stream runs at least, in seconds
};

export function bowl() {
	return {
		at: 0, aim: 0, speed: 0, runs: false,
		// How it swings: with the seconds, and after a push.
		swing: 0, turn: 0, push: 0, pushed: 0, lean: 0,
		swell: 0, phase: 0, ripple: 0, beat: 0,
		stream: 0, pours: 0,
		// { x, y, v, left, out }: one that falls in, or the last one, that falls out.
		drop: null,
		// What the level goes to once the drop has landed, or once the last one has fallen.
		next: null,
	};
}

const share = x => Math.max(0, Math.min(1, x));

/** As much as there should be, 0 to 1. True if that is to be seen to happen. */
export function place(b, value, kind, still = false) {
	const k = KINDS[kind], to = share(value);
	if (still) { flat(b, to); return false; }
	const from = b.next ?? b.aim, by = to - from;
	if (by === 0) return moves(b);
	// It has run out, and something else is shown at once, as that the time is up: first the last drop falls.
	if (k.falls && b.at > 0 && b.at < 0.1 && (to === 0 || to > 0.97)) { b.aim = 0; b.runs = true; b.next = to; letGo(b); return true; }
	if (b.drop) { b.next = to; return true; }
	if (k.drops && by > 0) { b.next = to; b.drop = { x: 0, y: 0.93, v: 0, left: 1, out: false }; return true; }
	b.aim = to; b.next = null;
	if (Math.abs(b.aim - b.at) >= k.leap) {
		b.runs = true;
		if (by > 0 && k.falls) { b.pours = BOWL.poured; b.pushed += (b.lean < 0 ? -1 : 1) * k.leans * BOWL.sways; }
		else if (k.leans) b.pushed -= k.leans * BOWL.sways * 0.5;
	} else if (!b.runs) return moves(b);
	return true;
}
// It leaves from where what is left of it has swung to.
function letGo(b) { b.drop = { x: Math.sin(b.lean), y: -Math.cos(b.lean), v: 0, left: 1, out: true }; }

/** Everything where it belongs at once, and flat. */
export function flat(b, to = b.next ?? b.aim) {
	Object.assign(b, bowl(), { at: to, aim: to });
}

/** How high it stands: the wet part of the wall is the share. Nothing is left at 0, and the glass is full at 1. */
export function height(at, thick) {
	const s = share(at), end = s < 0.03 ? -((1 - s / 0.03) ** 2) : s > 0.97 ? (1 - (1 - s) / 0.03) ** 2 : 0;
	return -Math.cos(Math.PI * s) + end * (thick / 2 + 0.06);
}

const toward = (from, to, rate, dt) => to + (from - to) * Math.exp(-rate * dt);

/** dt seconds on. `on`: what it measures runs. `last`: only a few seconds are left. False once all of it lies still. */
export function step(b, dt, kind, on = false, last = false, way = 1) {
	const all = dt > 0 ? Math.min(dt, 5) : 0, n = Math.max(1, Math.ceil(all * 60 - 0.01));
	for (let i = 0; i < n; i++) part(b, all / n, KINDS[kind], on, last, way);
	if (on || moves(b)) return true;
	b.push = b.pushed = b.lean = b.swing = b.turn = b.swell = b.ripple = b.stream = 0;
	return false;
}
/** Whether it flows, falls, or is not flat yet. */
export function moves(b) {
	return flows(b) || Math.abs(b.push) > 0.0025 || Math.abs(b.pushed) > 0.02 || b.swing > 0.0025 || b.swell > 0.03 || b.ripple > 0.03;
}
/** Whether something happens to it, which is drawn as often as the screen can. */
export function flows(b) {
	return b.runs || b.drop !== null || b.pours > 0 || b.stream > 0 || b.ripple > 0.15 || Math.abs(b.push) > 0.012
		|| Math.abs(b.pushed) > 0.1;
}

const out = [0, 0];
function part(b, dt, k, on, last, way) {
	// With the seconds. As it stops it swings out, and does not halt at a side.
	b.swing = toward(b.swing, !on ? 0 : last ? k.restless : k.swings, last ? 1.6 : 2.2, dt);
	b.turn = b.swing > 0.0005 ? b.turn + dt * 2 * Math.PI * (last ? BOWL.hurry : BOWL.seconds) : 0;
	b.pushed += (-BOWL.sways * BOWL.sways * b.push - 2 * BOWL.eases * b.pushed) * dt;
	b.push += b.pushed * dt;
	b.lean = b.push + b.swing * Math.sin(b.turn);
	b.swell = toward(b.swell, on ? k.swells : 0, 1.1, dt);
	if (b.swell > 0.0005) b.phase = (b.phase + way * dt * BOWL.swell) % (200 * Math.PI);
	b.ripple = toward(b.ripple, 0, BOWL.calms, dt); b.beat += dt * BOWL.beat;

	b.pours = Math.max(0, b.pours - dt);
	if (b.pours > 0) { if (b.ripple < 0.02) b.beat = Math.PI; b.ripple = toward(b.ripple, 0.4, 9, dt); }
	b.stream = b.pours > 0 ? toward(b.stream, 1, 22, dt) : b.stream < 0.04 ? 0 : toward(b.stream, 0, 14, dt);

	if (b.drop) {
		const d = b.drop;
		d.v -= BOWL.falls * dt; d.y += d.v * dt;
		if (d.out) {
			d.left = share(1 - (-1 - d.y - 0.12) / (BOWL.out - 0.12));
			if (d.left === 0) { b.drop = null; const to = b.next ?? 0; b.next = null; b.at = b.speed = 0; b.aim = to; b.runs = to > 0; }
		} else if (d.y <= Math.min(0.86, height(b.at, 0))) {
			b.drop = null; b.ripple = 1; b.beat = Math.PI;
			if (b.next !== null) { b.aim = b.next; b.next = null; }
			b.runs = true;
		}
	}
	if (b.runs) {
		spring(b.at, b.speed, b.aim, ...(b.drop?.out ? [0.2, 0] : k.runs), dt, out);
		[b.at, b.speed] = out;
		if (Math.abs(b.at - b.aim) < 0.0012 && Math.abs(b.speed) < 0.008) { b.runs = false; b.speed = 0; b.at = b.aim; }
	} else b.at = Math.abs(b.aim - b.at) < 0.00002 ? b.aim : toward(b.at, b.aim, 2.5, dt);
}
