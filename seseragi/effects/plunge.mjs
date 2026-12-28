// The sums behind Plunge, without Qt: node --test seseragi/effects/plunge.test.mjs.
// Lengths are in heights of the screen, times in seconds.
import { blend } from "../water.mjs";
const clamp = (x, a, b) => Math.max(a, Math.min(b, x));
const smooth = x => { const t = clamp(x, 0, 1); return t * t * (3 - 2 * t); };
const mix = (a, b, t) => a + (b - a) * t;

// fall: from `home` to the ground. run: from there past the farthest corner. apart: the
// least time from one landing to the next, so that never more than two are seen.
export const PLUNGE = { fall: 0.26, run: 0.72, apart: 0.4, size: 0.075, more: 0.1, most: 1.4, count: 15, dye: 0.12 };

/** The drop at u, 0 to 1, of its way from `home` to `at`: its head and what trails behind as
 * [x, y, radius], and how high above the ground it is. */
export function falling(u, home, at, size = PLUNGE.size) {
	const place = v => { const k = clamp(v, 0, 1) ** 1.8; return [mix(home[0], at[0], k), mix(home[1], at[1], k)]; };
	const high = Math.sin(Math.PI * clamp(u, 0, 1) ** 0.8), r = size * smooth(u / 0.4 + 0.15) * (0.8 + 0.35 * high);
	const head = place(u), tail = place(u - 0.3), long = Math.hypot(head[0] - tail[0], head[1] - tail[1]);
	// While it is short it is no thinner behind than a cone, or it would have shoulders.
	const thin = Math.max(r * (0.1 + 0.22 * (1 - smooth(u * 1.2 - 0.2))), r - 0.38 * long);
	return { head: [...head, r], tail: [...tail, thin], lift: 0.09 * high };
}
/** The ring t seconds after the drop touched, if the farthest corner is `end` away: a front
 * that runs out, the hollow that opens behind it, and what was thrown ahead of it. */
export function landed(t, end, size = PLUNGE.size) {
	const u = clamp(t / PLUNGE.run, 0, 1), far = end + 0.12;
	const front = size + (far - size) * (1 - (1 - u) ** 1.8);
	// The same amount lies in an ever longer ring, so that gets thinner.
	const wide = front * Math.exp(-t / 0.075) + 0.14 * Math.exp(-t / 0.27) * smooth(t / 0.1) + 0.012;
	return {
		front, hollow: Math.max(front - wide, 0), tall: 1 - 0.35 * u, film: 0.2 * (1 - u) * smooth(t / 0.08),
		far: size + (far * 1.02 - size) * (1 - Math.exp(-t / 0.23)),
		bead: 0.4 * size * smooth(t / 0.06) * (1 - smooth((u - 0.35) / 0.5)) * (1 + 0.5 * Math.sin(Math.PI * clamp(u * 1.4, 0, 1))),
		drawn: 1.6 * Math.exp(-t / 0.14), bulge: 0.07 * smooth(t / 0.08) * Math.exp(-t / 0.25),
		// How much of its colour is left, so that what is written below can be read.
		thick: 1 - 0.62 * smooth((t - 0.03) / 0.2),
	};
}

/** Nothing yet: the state that `press` and `step` go on from. */
export const calm = () => ({ drop: null, landings: [], pressed: 0 });
export const over = s => !s.drop && !s.landings.length;
/** Lets go of a drop of this colour. One that is still in the air takes the colour and grows
 * a little, so many quick presses make one drop. `fall`: how long it falls at least. */
export function press(s, colour, fall = PLUNGE.fall) {
	const pressed = s.pressed + 1;
	if (s.drop)
		return Object.assign(
			{}, s,
			{
				pressed,
				drop: Object.assign(
					{}, s.drop,
					{
						was: shade(s.drop), colour, dye: 0,
						size: Math.min(s.drop.size + PLUNGE.size * PLUNGE.more, PLUNGE.size * PLUNGE.most)
					}
				)
			}
		);
	const last = s.landings[0]?.t ?? Infinity;
	return Object.assign(
		{}, s,
		{
			pressed,
			drop: {
				t: 0, fall: Math.max(fall, PLUNGE.apart - last), size: PLUNGE.size, was: colour, colour, dye: 1,
				turn: pressed * 0.618 % 1 * PLUNGE.count
			}
		}
	);
}
/** The colour a drop has now. */
export function shade(d) { return d.dye >= 1 ? d.colour : blend(d.was, d.colour, smooth(d.dye)); }
/** dt seconds on. `there`: how far `home` is from where the drop lands. `reached` is the colour
 * of a front that has just passed it, or null. */
export function step(s, dt, end, there) {
	let drop = s.drop, landings = s.landings, reached = null;
	landings = landings.map(l => Object.assign({}, l, { t: l.t + dt }));
	if (drop) {
		drop = Object.assign({}, drop, { t: drop.t + dt, dye: Math.min(1, drop.dye + dt / PLUNGE.dye) });
		if (drop.t >= drop.fall) {
			landings = [{ t: drop.t - drop.fall, colour: drop.colour, size: drop.size, turn: drop.turn, by: false }, ...landings];
			drop = null;
		}
	}
	// Reported first, then dropped: in a slow frame one may land and be over in a single step.
	landings = landings.map(l => {
		if (l.by || landed(l.t, end, l.size).front < there) return l;
		// The younger one's colour is the later one.
		reached = reached ?? l.colour;
		return Object.assign({}, l, { by: true });
	}).filter(l => l.t < PLUNGE.run).slice(0, 2);
	return Object.assign({}, s, { drop, landings, reached });
}
/** The part of a screen `ratio` wide and 1 high that has anything of these on it: [x, y, width, height]. */
export function reach(at, l, d, ratio) {
	let a = ratio, b = 1, c = 0, e = 0;
	const add = (x, y, r) => { a = Math.min(a, x - r); b = Math.min(b, y - r); c = Math.max(c, x + r); e = Math.max(e, y + r); };
	if (l)
		add(
			at[0], at[1], Math.max(l.front + l.bulge * 1.4, l.front + (l.far - l.front) * 1.29 + 1.35 * l.bead * (1 + 1.5 * l.drawn)) + 0.04
		);
	if (d) for (const [x, y, r] of [d.head, d.tail]) add(x, y, r + d.lift + 0.05);
	a = clamp(a, 0, ratio); b = clamp(b, 0, 1);
	return [a, b, Math.max(0, clamp(c, 0, ratio) - a), Math.max(0, clamp(e, 0, 1) - b)];
}
/** A colour as it looks in a thick liquid: on a dark screen a little richer, or it looks milky. */
export function tone(c, day) {
	const l = 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2], k = day ? 1 : 1.3;
	return [...c.slice(0, 3).map(x => clamp(l + (x - l) * k, 0, 1)), day ? 0.5 : 0.62];
}
