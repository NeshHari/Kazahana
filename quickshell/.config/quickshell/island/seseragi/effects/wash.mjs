// The sums behind Wash, without Qt: node --test seseragi/effects/wash.test.mjs.
// Lengths are in heights of the screen, times in seconds.
import { FEELS, blend, step as spring } from "../water.mjs";
import { tone } from "./plunge.mjs";
const clamp = (x, a, b) => Math.max(a, Math.min(b, x));
const smooth = x => { const t = clamp(x, 0, 1); return t * t * (3 - 2 * t); };

// size: what wells up at once. creep: how much more comes, ever slower, for as long as nobody
// lets it go. rush: how fast the front runs out, in turns of its spring. past: how far beyond
// the farthest corner that spring pulls, so that it is still quick where the screen ends.
export const WASH = { size: 0.056, creep: 0.027, rush: 7.6, past: 1.28, dye: 0.12, ebb: 0.07 };

/** A drop that has been welling up for t seconds: its radius, and how far its rim swings. It
 * never stands still, and only ever grows: a picture taken of it lies below it for good. */
export function swollen(t) {
	const radius = WASH.size * (1 - Math.exp(-t / 0.08)) + WASH.creep * Math.log1p(t / 0.35);
	return { radius, sway: radius * (0.026 + 0.05 * Math.exp(-t / 0.2)) * smooth(t / 0.05) };
}
/** The same t seconds after it was let go, if the farthest corner is `end` away: a front that
 * runs out, and the hollow behind it. Below nothing the hollow is not open yet. `from`: the drop. */
export function opened(t, end, from) {
	const w = WASH.rush * t, front = from.radius + (WASH.past * end - from.radius) * (1 - (1 + w) * Math.exp(-w));
	const wide = 2 * front * Math.exp(-t / 0.05) + (0.026 + 0.07 * Math.exp(-t / 0.26)) * smooth(t / 0.1);
	return {
		front, hollow: front - wide, sway: from.sway * Math.exp(-t / 0.12) + 0.013 * smooth(t / 0.16),
		// It is honey as it lets go, and clear once it is thin.
		thick: 1 - 0.83 * smooth(t / 0.17), film: 0.12 * smooth(t / 0.1) * Math.exp(-t / 0.22), pull: 0.012 * smooth(t / 0.1),
	};
}
/** Whether nothing of the old picture is left. */
export const cleared = (o, end) => o.hollow - o.sway > end;

/** Nothing yet: the state that the functions below go on from. */
export const calm = () => ({ drops: [], ring: null, count: 0 });
export const wells = s => s.drops.length > 0;
/** A drop wells up at `at`. One that does already, and is in no picture, runs there and takes the colour. */
export function well(s, at, colour, day) {
	const last = s.drops[s.drops.length - 1];
	if (last && !last.held)
		return Object.assign(
			{}, s, { drops: [...s.drops.slice(0, -1), Object.assign({}, last, { to: at, was: shade(last), colour, dye: 0, day, gone: false })] }
		);
	const drop = { t: 0, at, to: at, speed: [0, 0], was: colour, colour, dye: 1, day, held: false, gone: false, left: 1, turn: s.count * 2.4 };
	return Object.assign({}, s, { drops: [...s.drops, drop], count: s.count + 1 });
}
/** The picture of the screen has them in it now, and what was opening with them: they stay where they are. */
export function hold(s) {
	return Object.assign({}, s, { ring: null, drops: s.drops.slice(-1).map(d => Object.assign({}, d, { held: true, to: d.at, speed: [0, 0] })) });
}
/** The one in the picture lets go; if there is none, it begins at `at` with nothing. */
export function flow(s, at, colour, day) {
	const d = s.drops.find(d => d.held), from = d ? swollen(d.t) : { radius: 0, sway: 0 };
	from.radius *= d?.left ?? 1;
	const ring = {
		t: 0, from, at: d?.at ?? at, was: d ? shade(d) : colour, colour, dye: d ? 0 : 1, day: d?.day ?? day,
		turn: d?.turn ?? s.count * 2.4, clock: d?.t ?? 0
	};
	return Object.assign({}, s, { ring, drops: s.drops.filter(x => x !== d) });
}
/** Nothing came of them: they draw back. */
export function ebb(s) { return Object.assign({}, s, { drops: s.drops.map(d => Object.assign({}, d, { gone: true })) }); }
export function shade(d) { return d.dye >= 1 ? d.colour : blend(d.was, d.colour, smooth(d.dye)); }
/** dt seconds on. `end`: how far a corner is from a point. `still`: what opens stays as it is. */
export function step(s, dt, end, still = false) {
	const dyed = x => Math.min(1, x.dye + dt / WASH.dye);
	const drops = s.drops.map(d => {
		const x = spring(d.at[0], d.speed[0], d.to[0], ...FEELS.flow, dt), y = spring(d.at[1], d.speed[1], d.to[1], ...FEELS.flow, dt);
		return Object.assign({}, d, {
			t: d.t + dt, dye: dyed(d), at: [x[0], y[0]], speed: [x[1], y[1]], left: d.gone ? d.left * Math.exp(-dt / WASH.ebb) : 1
		});
	}).filter(d => d.left > 0.02);
	let ring = s.ring;
	if (ring && !still) {
		ring = Object.assign({}, ring, { t: ring.t + dt, clock: ring.clock + dt, dye: dyed(ring) });
		if (cleared(opened(ring.t, end(ring.at), ring.from), end(ring.at))) ring = null;
	}
	return Object.assign({}, s, { drops, ring });
}
/** What the shader is told of a drop, or of what opens. */
export function look(d, end) {
	const c = tone(shade(d), d.day);
	if (!d.from) {
		const o = swollen(d.t), r = o.radius * d.left;
		return { at: d.at, front: r, hollow: -r, sway: o.sway * d.left, thick: 1, film: 0, pull: 0, below: 0, turn: d.turn, clock: d.t, colour: c };
	}
	return Object.assign(opened(d.t, end, d.from), { at: d.at, turn: d.turn, clock: d.clock, colour: c, below: d.from.radius });
}
/** The part of a screen `ratio` wide and 1 high that a drop and its shadow lie in: [x, y, width, height]. */
export function reach(l, ratio) {
	const r = l.front * 1.5 + l.sway + 0.02, a = clamp(l.at[0] - r, 0, ratio), b = clamp(l.at[1] - r, 0, 1);
	return [a, b, clamp(l.at[0] + r, 0, ratio) - a, clamp(l.at[1] + r, 0, 1) - b];
}
