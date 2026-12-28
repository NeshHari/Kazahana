// The sums behind Kasa, without Qt: a liquid fills a bar as far as there is of something. Its front
// goes to its place on a spring. What moves the front also heaps the liquid up there, and that runs
// back along the surface as a wave, is thrown back at the end of the bar and comes to the front
// again, ever lower. The face of the front leans as it runs, and rocks once it stands.
import { step as spring, capped } from "../water.mjs";

export const SPOTS = 16;
// What a liquid is like. Lengths are pixels of the bar, `front` and `rock` are [seconds, swing] as everywhere.
const like = {
	front: [0.2, 0.001], most: 0, rock: [0.5, 0.3], leans: 0, waves: 0, kick: 0, runs: 300, tires: 3, thick: 0.02, wash: 0, lit: 0
};
const as = own => Object.assign({}, like, own);
export const STUFF = {
	plain: like,
	// Volume. It swings past its mark, by a few pixels at most, and goes on rocking for a moment.
	water: as({
		front: [0.34, 0.1], most: 5, rock: [0.72, 0.42], leans: 1, waves: 9, kick: 2.4, runs: 330, tires: 3, thick: 0.015, wash: 0.5
	}),
	// Brightness. It has no weight, so nothing swings: it lights up as it runs, and that fades.
	light: as({ front: [0.3, 0], lit: 1 }),
	// A battery. It takes its time, and only its front gives a little.
	heavy: as({ front: [0.9, 0], rock: [0.8, 0.1], leans: 0.6 }),
	// A download. Each piece that comes in runs through from behind and pushes the front on.
	stream: as({ front: [0.8, 0.02], most: 3, rock: [0.6, 0.2], leans: 0.6, waves: -20, runs: 210, tires: 2.1, thick: 0.01, wash: 2.2 }),
	// A processor. It does not flow anywhere: stir() makes it choppy, by the load.
	choppy: as({ front: [0.62, 0], rock: [0.62, 0.5], leans: 0 }),
	// Memory. It creeps, foot first, and closes up behind.
	thick: as({ front: [1.3, 0], rock: [1.5, 0], leans: 1.6 }),
};

export function kasa() {
	return {
		at: 0, aim: 0, speed: 0, past: 0, // the front, as a share of the bar, and how far it swings past its mark
		lean: 0, leaning: 0,       // how far its foot is ahead of its top, -1 to 1
		bow: 0, bowing: 0,         // how far its middle is ahead of both
		up: new Array(SPOTS).fill(0), going: new Array(SPOTS).fill(0), // the surface, from the closed end to the front
		lit: 0,
		drop: 0, falls: 0,         // a drop on its way in: how far, 0 to 1, and how fast. 0 is none
		rest: 0,                   // time that did not fill a whole step yet
	};
}

const STEP = 1 / 120;
const soft = x => x / Math.sqrt(1 + x * x);

/** Everything at its place at once, and flat. */
export function flat(k) {
	k.at = k.aim; k.speed = k.lean = k.leaning = k.bow = k.bowing = k.lit = k.drop = k.falls = k.rest = 0;
	k.up.fill(0); k.going.fill(0);
}
/** What a way of `by`, a share of the bar, does to the liquid. */
function heap(k, by, of) {
	if (of.waves) {
		// From behind it is pushed on, at the front it heaps up or sinks.
		const here = of.waves < 0 ? [0, 1, 2] : [SPOTS - 1, SPOTS - 2, SPOTS - 3], much = by * Math.abs(of.waves);
		k.up[here[0]] += much; k.up[here[1]] += much * 0.7; k.up[here[2]] += much * 0.25;
	}
	if (of.lit) k.lit = Math.min(1, k.lit + Math.abs(by) * 5 * of.lit);
}
/**
 * The front has to go to `aim`, 0 to 1, in a bar `long` pixels long. `held`: it is under a finger, so it is there
 * at once. False if that is too little to be seen; it is there then, without a movement.
 */
export function place(k, aim, long, of = STUFF.plain, held = false) {
	k.aim = Math.max(0, Math.min(1, Number.isFinite(aim) ? aim : 0));
	const way = k.aim - k.at;
	if (held) { k.at = k.aim; k.speed = 0; heap(k, way, of); k.leaning += way * long * 0.5 * of.leans; return moves(k); }
	if (Math.abs(way) * long < 0.6 && Math.abs(k.speed) * long < 4) { k.at = k.aim; k.speed = 0; return moves(k); }
	k.past = of.most ? capped(of.front[1], way * long, of.most) : of.front[1];
	return true;
}
/** Rough by `much`, 0 to 1: for what does not go anywhere. `way`, -1 or 1: to which side first. */
export function stir(k, much, way = 1) { k.leaning += way * much * 17; k.bowing -= way * much * 13; }
/** One drop comes in. */
export function drop(k) { k.drop = Math.max(k.drop, 0.001); if (k.falls <= 0) k.falls = 0.4; }

/** dt seconds on, in a bar `long` pixels long. False once it lies still. */
export function step(k, dt, long, of = STUFF.plain) {
	// After a long pause only a second is worked out: by then it is calm.
	k.rest += dt > 0 ? Math.min(dt, 1) : 0;
	while (k.rest >= STEP - 1e-9) { k.rest -= STEP; part(k, STEP, long, of); }
	if (moves(k)) return true;
	flat(k);
	return false;
}
const big = (x, v) => Math.abs(x) > 0.04 || Math.abs(v) > 0.5;
export function moves(k) {
	return k.at !== k.aim || k.speed !== 0 || k.drop > 0 || k.lit > 0.01 || big(k.lean, k.leaning) || big(k.bow, k.bowing)
		|| k.up.some((u, i) => big(u, k.going[i]));
}
/** The highest its surface stands from its rest: it makes that much room under the glass. */
export function loose(k) { let most = 0; for (const u of k.up) most = Math.max(most, Math.abs(u)); return soft(most); }
/** The surface at a spot, -1 to 1, however hard it was hit. */
export function high(k, i) { return soft(k.up[i]); }

const out = [0, 0];
function part(k, dt, long, of) {
	const had = k.at, fast = k.speed;
	spring(k.at, k.speed, k.aim, of.front[0], k.past, dt, out);
	[k.at, k.speed] = out;
	if (Math.abs(k.at - k.aim) * long < 0.1 && Math.abs(k.speed) * long < 3) { k.at = k.aim; k.speed = 0; }
	heap(k, k.at - had, of);
	// Setting off throws it up, and stopping draws it down behind that.
	if (of.kick) { const jolt = of.kick * soft((k.speed - fast) * 0.6); k.up[SPOTS - 1] += jolt; k.up[SPOTS - 2] += jolt * 0.6; }

	// A foot that is ahead: 200 pixels a second is a full lean.
	spring(k.lean, k.leaning, of.leans * soft(k.speed * long / 200), of.rock[0], of.rock[1], dt, out);
	[k.lean, k.leaning] = out;
	spring(k.bow, k.bowing, 0, of.rock[0] * 0.7, of.rock[1], dt, out);
	[k.bow, k.bowing] = out;
	k.lit *= Math.exp(-3.4 * dt);

	if (k.drop > 0) {
		k.falls += 7 * dt; k.drop += k.falls * dt;
		// It is taken in, and the front feels it.
		if (k.drop >= 1) { k.drop = k.falls = 0; k.bowing += 7; }
	}

	if (!of.waves) return;
	// One wave runs along the surface at `runs` pixels a second, whatever the bar's length, but no
	// faster than these spots can say.
	const { up, going } = k, wide = Math.max(of.runs * dt * 1.4, k.at * long / (SPOTS - 1)), pull = (of.runs / wide) ** 2,
		calm = Math.exp(-of.tires * dt);
	let mean = 0;
	for (let i = 0; i < SPOTS; i++) {
		const bend = up[Math.max(0, i - 1)] - 2 * up[i] + up[Math.min(SPOTS - 1, i + 1)];
		going[i] = (going[i] + pull * bend * dt) * calm;
	}
	let before = going[0];
	for (let i = 0; i < SPOTS; i++) {
		const own = going[i], after = going[Math.min(SPOTS - 1, i + 1)];
		going[i] = own + of.thick * (before - 2 * own + after); before = own;
		up[i] += going[i] * dt; mean += up[i] / SPOTS;
	}
	// What was heaped up spreads: over all of it the surface goes back to where it was.
	const less = mean * (1 - Math.exp(-7 * dt));
	for (let i = 0; i < SPOTS; i++) up[i] = (up[i] - less) * Math.exp(-0.5 * of.tires * dt);
}
