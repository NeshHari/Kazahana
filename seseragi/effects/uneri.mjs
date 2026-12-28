// The sums behind Uneri, without Qt: what the numbers of `watari hear` do to a ring of
// something thick. Lengths are in radii of the ring.

export const BANDS = 32;
export const DROPS = 8;

/** A ring at rest. */
export function ring() {
	return {
		now: new Array(BANDS).fill(0), late: new Array(BANDS).fill(0), heard: new Array(BANDS).fill(0),
		level: 0, bass: 0, beat: 0, sounds: 0,
		// How far the slow waves, and the dust, have gone.
		flow: 0, drift: 0,
		// How far a beat has pushed out what lies in the middle, and how fast.
		give: 0, speed: 0,
		drops: Array.from({ length: DROPS }, () => ({ on: false, angle: 0, out: 0, speed: 0, size: 0, turn: 0 })),
		thrown: 0,
	};
}

/** The numbers in a line of `watari hear`, or null for one that is not complete. */
export function heard(line) {
	let all;
	try { all = JSON.parse(line); } catch (e) { return null; }
	return Array.isArray(all) && all.length === 3 + BANDS && all.every(Number.isFinite) ? all : null;
}
/** Takes a line of `watari hear`. One that is not complete changes nothing. */
export function hear(r, line) {
	const all = heard(line);
	if (!all) return false;
	r.level = all[0] / 999; r.bass = all[1] / 999;
	for (let i = 0; i < BANDS; i++) {
		// What stands out from its neighbours is made to stand out more, or all would be one hill.
		const at = k => all[3 + Math.max(0, Math.min(BANDS - 1, k))] / 999, own = at(i),
			round = (at(i - 2) + at(i - 1) + at(i + 1) + at(i + 2)) / 4;
		// The deep notes sound together, and hang from the middle like a drop.
		r.heard[i] = Math.max(0, Math.min(1, own + 0.75 * (own - round))) * (i < 8 ? 0.34 + 0.66 * (1 - i / 8) ** 2 : 1);
	}
	const beat = all[2] / 999;
	if (beat > r.beat + 0.2) strike(r);
	r.beat = beat;
	return true;
}

// A beat: the middle is pushed out, and near where the ring is highest it lets go of a drop on
// either side.
function strike(r) {
	r.speed += 0.55;
	let at = 6;
	for (let i = 7; i < BANDS - 3; i++) if (r.now[i] > r.now[at]) at = i;
	// Not always from the same place.
	r.thrown = (r.thrown + 1) % 1024;
	at += [0, 5, -3, 9, 2, -5][r.thrown % 6];
	at = Math.max(3, Math.min(BANDS - 3, at));
	for (const side of [1, -1]) {
		const d = r.drops.find(d => !d.on);
		if (!d) return;
		d.on = true;
		d.angle = side * at / (BANDS - 1) * Math.PI;
		d.turn = side * 0.12;
		d.out = 0.02; d.speed = 1.55 + 0.75 * r.bass + (side > 0 ? 0.15 : 0);
		d.size = 0.05 + 0.035 * r.bass + (side > 0 ? 0.008 : 0);
	}
}

const toward = (from, to, rate, dt) => to + (from - to) * Math.exp(-rate * dt);

/** dt seconds on. False once all of it lies still. calm: with less motion. */
export function step(r, dt, calm = false) {
	// Its springs are only right in small steps. In one of a tenth of a second they would
	// swing wider each time, so a slow frame is made of several.
	const all = dt > 0 ? Math.min(dt, 10) : 0, n = Math.max(1, Math.ceil(all * 30 - 0.01));
	for (let k = 0; k < n; k++) if (!part(r, all / n, calm)) return false;
	return true;
}
function part(r, dt, calm) {
	const loud = r.level > 0.002 || r.heard.some(h => h > 0.002);
	r.sounds = toward(r.sounds, loud ? 1 : 0, loud ? 3 : 1.4, dt);
	let still = !loud && r.sounds < 0.004;
	const share = calm ? 0.35 : 1;
	for (let i = 0; i < BANDS; i++) {
		r.now[i] = toward(r.now[i], r.heard[i] * share, 20, dt);
		r.late[i] = toward(r.late[i], r.now[i], 4.2, dt);
		if (r.now[i] > 0.002 || r.late[i] > 0.002) still = false;
	}
	if (!calm) {
		r.flow += dt * r.sounds * (0.35 + 1.5 * r.level);
		r.drift += dt * r.sounds * (0.05 + 0.5 * r.bass);
	}
	// A spring that settles in half a second and hardly swings.
	r.speed += (-190 * r.give - 19 * r.speed) * dt;
	r.give += r.speed * dt * (calm ? 0 : 1);
	if (Math.abs(r.give) > 5e-4 || Math.abs(r.speed) > 5e-3) still = false;
	for (const d of r.drops) {
		if (!d.on) continue;
		still = false;
		// Pulled back like honey: slower the farther it gets, and never in a hurry.
		d.speed += (-5.2 * d.out - 1.1 - 1.7 * d.speed) * dt;
		d.out += d.speed * dt;
		d.angle += d.turn * dt;
		if (calm || d.out < -0.1 && d.speed < 0) d.on = false;
	}
	if (still) {
		r.now.fill(0); r.late.fill(0);
		r.sounds = r.give = r.speed = 0;
	}
	return !still;
}

/** About how far from the middle the ring reaches at this angle, as in uneri.frag. */
export function reach(r, angle) {
	const x = Math.min(1, Math.abs(angle) / Math.PI) * (BANDS - 1), i = Math.min(BANDS - 2, Math.floor(x));
	return 1 + 0.05 * r.bass + 0.56 * (r.now[i] + (r.now[i + 1] - r.now[i]) * (x - i));
}
