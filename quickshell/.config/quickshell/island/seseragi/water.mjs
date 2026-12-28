// The motion itself, without Qt, so that it can be tested alone and its numbers given to
// the compositors. MOTION.md says why it is built this way.
//
// Two numbers describe a movement: how long it takes to settle, in seconds, and its first
// overshoot, as a share of the distance (0 for none; `swing` in the code). Everything else
// follows from those two.

// The characters, [settle, swing]: one list for the island and for the windows
// of every desktop. seseragi/build writes the compositors' numbers from it.
export const FEELS = {
	still: [0.33, 0],       // text, colour, opacity
	calm: [0.43, 0],        // large things
	flow: [0.4, 0.035],     // most things: a slight overshoot
	drop: [0.56, 0.09],     // small things that land with a little bounce
	snap: [0.2, 0.001],     // under a finger
	honey: [0.34, 0],       // thick liquid, see also HONEY
	tile: [0.35, 0.005],    // windows moving and resizing, workspaces sliding
	overview: [0.38, 0.0015],
	open: [0.36, 0.01],     // a window that appears, as a panel of the island does
	fade: [0.53, 0],        // what only fades: borders, closing
	notice: [0.41, 0.07],   // the compositor's own notices
};

// How strongly the things in a row hold on to their neighbours, see together().
export const LINK = 0.6;

// A movement from rest has settled when the remaining distance and the speed, divided by
// the spring's frequency to make it a distance too, together are below this share of the
// way. That only ever shrinks, so there is exactly one such moment for every swing.
export const SETTLED = 0.01;

/** The swing past the goal as a damping ratio, and back. */
export function ratio(swing) {
	if (!(swing > 0)) return 1;
	const l = Math.log(Math.min(swing, 0.9));
	return -l / Math.sqrt(Math.PI * Math.PI + l * l);
}
export function swingOf(z) {
	return z >= 1 ? 0 : Math.exp(-Math.PI * z / Math.sqrt(1 - z * z));
}

// The exact solution for a unit mass on a spring of natural frequency w and
// damping ratio z (at most 1), dt seconds on, with d the distance to the goal.
// A slow frame lands where it should, and nothing can blow up.
//
// It returns its two numbers in the same list every time, so take them out before the next
// call. This runs for every spring on every step: a new list each time would have to be
// garbage collected, which can stop everything for a tenth of a second.
const pair = [0, 0];
const two = (out, a, b) => { out[0] = a; out[1] = b; return out; };
function exact(d, v, w, z, dt) {
	const fade = Math.exp(-z * w * dt);
	// So long that nothing is left of it. Without this, 0 times infinity would follow.
	if (fade === 0) return two(pair, 0, 0);
	if (z > 0.9999) {
		const b = v + w * d;
		return two(pair, (d + b * dt) * fade, (v - w * b * dt) * fade);
	}
	const wd = w * Math.sqrt(1 - z * z), s = Math.sin(wd * dt), c = Math.cos(wd * dt);
	const b = (v + z * w * d) / wd;
	return two(pair, fade * (d * c + b * s), fade * (v * c - (w * d + z * v) * w / wd * s));
}

const reach = new Map();
// How long, in the spring's own time (radians), it takes to settle at ratio z.
function settledAfter(z) {
	const key = Math.round(z * 1e9);
	let t = reach.get(key);
	if (t === undefined) {
		let lo = 0, hi = 400;
		for (let i = 0; i < 60; i++) {
			const m = (lo + hi) / 2, [d, v] = exact(1, 0, 1, z, m);
			if (Math.hypot(d, v) > SETTLED) lo = m; else hi = m;
		}
		reach.set(key, t = hi);
	}
	return t;
}

const tuned = new Map();
/** [natural frequency, damping ratio] of a character [settle, swing]. */
export function tune(settle, swing) {
	// Every spring calls this on every step, so it is looked up by the numbers themselves:
	// joining them to a string key took longer than the step.
	let by = tuned.get(settle);
	if (!by) tuned.set(settle, by = new Map());
	let t = by.get(swing);
	if (!t) {
		const z = ratio(Math.min(Math.max(swing, 0), 0.9));
		by.set(swing, t = [settle > 0 ? settledAfter(z) / settle : 0, z]);
	}
	return t;
}
/** The numbers for Minato, niri and Hyprland: a unit mass on this spring. */
export function stiffness(settle, swing) { const [w] = tune(settle, swing); return w * w; }
export function damping(settle, swing) { const [w, z] = tune(settle, swing); return 2 * z * w; }

/** One step of dt seconds in a character. Returns [value, velocity], in `out` if it is
 * given one to use again. A NaN would stay one and never come to rest, so it goes straight
 * to the goal. */
export function step(value, velocity, goal, settle, swing, dt, out = [0, 0]) {
	if (!(settle > 0) || !Number.isFinite(value + velocity)) return two(out, goal, 0);
	if (!(dt > 0)) return two(out, value, velocity);
	const t = tune(settle, swing), n = exact(value - goal, velocity, t[0], t[1], dt);
	return two(out, goal + n[0], n[1]);
}

/** One step towards a goal that is itself moving, as under a finger: it went from `had` to
 * `goal` in these dt seconds. Given only where the goal is now, a spring lags behind it (by
 * 0.06 s in the character "snap"). Given how the goal moves as well, it keeps up. */
export function follow(value, velocity, had, goal, settle, swing, dt, out = [0, 0]) {
	if (!(settle > 0) || !(dt > 0) || !Number.isFinite(value + velocity + had)) return two(out, goal, 0);
	const t = tune(settle, swing), pace = (goal - had) / dt, n = exact(value - had, velocity - pace, t[0], t[1], dt);
	return two(out, goal + n[0], n[1] + pace);
}

/** The swing of a character on a way this long, when it may pass the goal by no
 * more than `most`: a share looks right on a short way and wild on a long one.
 * In steps of an eighth of a halving, so that there are only a few of them. */
export function capped(swing, way, most) {
	if (!(most > 0) || !(swing * Math.abs(way) > most)) return swing;
	return Math.pow(2, Math.floor(Math.log2(most / Math.abs(way)) * 8) / 8);
}

/** What is wrong with a character, in words, or "". */
export function wrong(feel) {
	if (!feel || feel.length !== 2) return "feel is not [seconds to settle, share it swings past], such as [0.4, 0.03] or Water.flow";
	if (!(feel[0] >= 0) || !Number.isFinite(feel[0]))
		return `feel says it settles in ${feel[0]} seconds; that has to be a number from 0 up`;
	if (!(feel[1] >= 0 && feel[1] <= 0.9)) return `feel says it swings ${feel[1]} of the way past; that has to be from 0 to 0.9`;
	return "";
}

/** Whether it is at rest: both what is left of the way and the speed are too small to see. An
 * epsilon of 0 counts as a very small one, or the clock would never stop. */
export function still(value, velocity, goal, epsilon) {
	if (!(epsilon > 0)) epsilon = 1e-6;
	return Math.abs(value - goal) < epsilon && Math.abs(velocity) < epsilon * 20;
}

// The clock's steps. A frame is shown for a whole number of the screen's frame intervals
// (beats), but the time measured between two ticks jitters, and grows when something is being
// built. With the measured time movements would be uneven, and jump after a stall: a panel
// that took 0.1 s to make would be halfway down the first time it is seen.
// So the beat is estimated from the last few ticks. While they fit it, a step is a whole
// number of beats, and the difference is corrected little by little. While they do not (a
// screen that changes its rate, two screens at once), a step is the measured time. Either
// way the steps add up to the real time. Only a stall counts as one beat: the movement goes
// on from where it was last seen.
// A stall is a time and not a number of beats, because it is what the eye notices: at 144 Hz
// four missed beats go unseen.
export const PACE = { beat: 1 / 60, last: 9, stall: 2.5 / 60, loose: 0.4, change: 0.15, dark: 0.25 };
export function pacer() { return { beat: PACE.beat, ticks: [], order: [], debt: 0, fresh: true }; }
/** The clock starts after a rest: forget the time since then. Forget the beat too if it was
 * so slow that the screen must have been off, or the first step of the next movement would
 * be that long and end it at once. */
export function rested(p) {
	p.fresh = true; p.debt = 0;
	if (p.beat > PACE.dark) { p.beat = PACE.beat; p.ticks.length = 0; }
}
/** The first step of a movement, and the one after a stall: one beat. While much is being built every frame is
 * late, and the beat learned then is not the screen's: with 0.2 s a movement would be halfway when first seen. */
export const first = p => Math.min(p.beat, PACE.stall);
/** How far to move for a tick that came `seconds` after the one before. */
export function pace(p, seconds) {
	if (p.fresh || !(seconds > 0 && seconds < Infinity)) { p.fresh = false; return first(p); }
	p.ticks.push(seconds);
	if (p.ticks.length > PACE.last) p.ticks.shift();
	// The median of the last few is about one beat, whatever the outliers are. All that are
	// near a whole number of beats then give it more exactly.
	const all = p.ticks, order = p.order;
	order.length = all.length;
	for (let i = 0; i < all.length; i++) {
		let k = i;
		for (; k > 0 && order[k - 1] > all[i]; k--) order[k] = order[k - 1];
		order[k] = all[i];
	}
	const mid = order[all.length >> 1];
	let time = 0, beats = 0, on = 0;
	for (let i = 0; i < all.length; i++) {
		const t = all[i], n = Math.round(t / mid);
		if (n >= 1 && n <= 4 && Math.abs(t - n * mid) < PACE.loose * mid) { time += t; beats += n; on++; }
	}
	const sure = p.ticks.length >= 3, even = on * 4 >= p.ticks.length * 3;
	// Learned a little at a time while it is about right, at once when it is not.
	const beat = even && beats ? time / beats : mid;
	if (sure) p.beat += (beat - p.beat) * (Math.abs(beat - p.beat) < 0.1 * p.beat ? 0.2 : 1);
	if (seconds > Math.max(PACE.stall, p.beat * 2.5)) { p.debt = 0; return first(p); }
	const n = Math.round(seconds / p.beat);
	const step = even && n >= 1 && Math.abs(seconds - n * p.beat) < PACE.loose * p.beat ? n * p.beat : seconds;
	p.debt += seconds - step;
	const back = Math.max(p.debt * PACE.change, -step / 2);
	p.debt -= back;
	return step + back;
}

// Something let go glides on as if through water. The water takes away a share of its speed
// (drag: the seconds in which it would lose all of it at the initial rate) and a constant
// amount as well (grip, in units a second squared), so a slow push stops soon and a fast one
// goes far.
export const GLIDE = { drag: 0.5, grip: 200 };
/** How far something let go at this speed, in units a second, goes on. */
export function glide(velocity, drag = GLIDE.drag, grip = GLIDE.grip) {
	const v = Math.abs(velocity);
	if (!(v > 0) || !(drag > 0)) return 0;
	if (!(grip > 0)) return Math.sign(velocity) * v * drag;
	const g = grip * drag;
	return Math.sign(velocity) * drag * (v - g * Math.log1p(v / g));
}

/** The resistance past the end of a range: each further bit of pull has less effect than the
 * one before, and the total never reaches `size`. give: the effect of the first bit, as a share. */
export function rubber(over, size, give = 0.55) {
	if (!(size > 0)) return 0;
	return Math.sign(over) * size * -Math.expm1(-Math.abs(over) * give / size);
}

// A hand, and how fast it goes. The speed is the slope of the line that best fits its last
// positions, so one late or doubled event does little. A hand that rests before it lets go has
// no speed.
export const HAND = { span: 0.08, rest: 0.02 };
export function hand() { return { at: [] }; }
/** The hand is at x at t seconds. */
export function touched(h, x, t) {
	h.at.push([t, x]);
	while (h.at.length > 2 && t - h.at[0][0] > HAND.span) h.at.shift();
}
/** Its speed at t seconds, in units a second. */
export function handSpeed(h, t) {
	const at = h.at.filter(p => t - p[0] <= HAND.span), end = at[at.length - 1];
	if (!end) return 0;
	if (t - end[0] > HAND.rest) at.push([t, end[1]]);
	let mt = 0, mx = 0, tt = 0, tx = 0;
	for (const [a, b] of at) { mt += a / at.length; mx += b / at.length; }
	for (const [a, b] of at) { tt += (a - mt) * (a - mt); tx += (a - mt) * (b - mx); }
	// Two events within the same millisecond say nothing about the speed.
	return tt > 1e-6 ? tx / tt : 0;
}
/** x between low and high; past either it gives way less and less, up to `give`. */
export function between(x, low, high, give = 0) {
	const past = x < low ? x - low : x > high ? x - high : 0;
	return past ? Math.max(low, Math.min(high, x)) + rubber(past, give) : x;
}

// A wave through a row: items start one after another, by their distance from where the wave
// begins. A front runs along the row, one item every `gap` seconds, and every item it has
// passed moves to 1. Reversed, the front runs back from where it is: the last to start are
// the first to return, and those it never reached never move.
export function wave(n) { return { front: 0, values: new Array(n).fill(0), velocities: new Array(n).fill(0) }; }
const farthest = (n, from) => Math.max(from, n - 1 - from, 0) + 0.5;
/** The gap between one item and the next, if the last may start no later than `within`. */
export function spaced(n, from, gap, within) {
	return within > 0 ? Math.min(gap, within / Math.max(1, farthest(n, from) - 0.5)) : gap;
}
/** Whether a change of size by this much is a jump. calm: it stood still until now. If it was
 * already moving, only a change much larger than one step is a jump. */
export function leapt(by, calm, leap) { return Math.abs(by) > (calm ? leap : 7 * leap); }
/** One step of dt seconds. Returns the new wave. */
export function waved(w, on, from, gap, settle, swing, dt) {
	if (!(dt > 0)) dt = 0;
	const n = w.values.length, far = farthest(n, from), end = on ? far : 0, way = gap > 0 ? dt / gap : far;
	const front = on ? Math.min(end, w.front + way) : Math.max(end, Math.min(w.front, far) - way);
	const values = [], velocities = [], next = [0, 0];
	for (let i = 0; i < n; i++) {
		const k = Math.abs(i - from), was = w.front > k ? 1 : 0, is = front > k ? 1 : 0;
		let x = w.values[i], v = w.velocities[i], left = dt;
		// The front passes it within this step, and until then it was moving to the other goal.
		// Solved in two parts, the wave is the same at every frame rate.
		if (was !== is) {
			const first = Math.min(dt, Math.abs(k - w.front) * Math.max(gap, 0));
			step(x, v, was, settle, swing, first, next);
			x = next[0];
			v = next[1];
			left -= first;
		}
		step(x, v, is, settle, swing, left, next);
		values.push(next[0]); velocities.push(next[1]);
	}
	return { front, values, velocities };
}
/** Whether a wave has come to rest. */
export function calmed(w, on, from, epsilon) {
	if (w.front !== (on ? farthest(w.values.length, from) : 0)) return false;
	const goal = on ? 1 : 0;
	return w.values.every((x, i) => still(x, w.velocities[i], goal, epsilon));
}

/** The target of a rolling digit that is at x (3.0 is a 3, and so is 13.0) and has to show the
 * digit d: by the shorter way, and upwards if both are as long. */
export function rolled(x, d) {
	const by = ((d - Math.round(x)) % 10 + 10) % 10;
	return Math.round(x) + (by > 5 ? by - 10 : by);
}

// Honey: a rounded box that is poured from one place to the next. Its front starts at once.
// The body follows a point that itself follows the goal, so it hardly moves at first and
// then catches up fast: that looks thick, and stretches the box in between. Neither overshoots.
// Both are solved exactly, so it is the same at every frame rate, and a new goal halfway
// changes neither position nor speed.
//
// The state is the distance of each from the goal, not its position. So when the goal itself
// is moved, by a list that scrolls or a button that moves, everything moves with it.
// Five numbers (the middle x and y, width, height, corner), and for each of them six: the
// front, the point the body follows, and the body, each as a distance and a speed.
export const HONEY = {
	// Seconds, as in FEELS, of the front and of each half of the body.
	front: 0.155, body: 0.21,
	// The most it is stretched, in its own lengths.
	most: 2.4,
};
export function honey() { return new Array(30).fill(0); }
/** The goal has moved by this much, in number i of the five. */
export function honeySent(s, i, by) {
	// A distance that is not a number cannot be travelled: it is there at once.
	if (!Number.isFinite(by)) { s.fill(0, i * 6, i * 6 + 6); return; }
	s[i * 6] += by; s[i * 6 + 2] += by; s[i * 6 + 4] += by;
}
/** Be there at once. */
export function honeyThere(s) { for (let i = 0; i < 30; i++) s[i] = 0; }
/** One step of dt seconds. */
export function honeyStep(s, dt) {
	if (!(dt > 0)) return;
	dt = Math.min(dt, 60);
	const w1 = tune(HONEY.front, 0)[0], w = tune(HONEY.body, 0)[0], f1 = Math.exp(-w1 * dt), f = Math.exp(-w * dt);
	for (let i = 0; i < 30; i += 6) {
		const a = s[i], q1 = s[i + 1] + w1 * a;
		s[i] = (a + q1 * dt) * f1; s[i + 1] = (q1 - w1 * (a + q1 * dt)) * f1;
		const p = s[i + 2], q = s[i + 3] + w * p, b = s[i + 4], c = s[i + 5] + w * b;
		s[i + 2] = (p + q * dt) * f; s[i + 3] = (q - w * (p + q * dt)) * f;
		// One following the other, solved together.
		const at = b + c * dt + w * w * dt * dt * (p / 2 + q * dt / 6), by = c + w * w * dt * (p + q * dt / 2);
		s[i + 4] = at * f; s[i + 5] = (by - w * at) * f;
	}
}
/** Whether it is at rest. */
export function honeyStill(s, epsilon = 0.2) {
	for (let i = 0; i < 30; i += 2) if (!still(s[i], s[i + 1], 0, epsilon)) return false;
	return true;
}
const soft = (a, b, x) => { const t = Math.min(1, Math.max(0, (x - a) / (b - a))); return t * t * (3 - 2 * t); };
/** What to draw, into `out`: the front (middle x and y, half its width and height, corner),
 * the rear (the same five), the thickness of the thread between them, the distance at which
 * they attract each other, and how much wider and higher than a thread it is, for a long box
 * that moves across its length. there: 0 to 1, how far it has grown. shaders/honey.glsl
 * draws it. */
export function honeyForm(s, x, y, width, height, radius, there, out) {
	const hx = x + s[0], hy = y + s[6], tx = x + s[4], ty = y + s[10];
	let hw = Math.max(1, width + s[12]) / 2, hh = Math.max(1, height + s[18]) / 2, tw = Math.max(1, width + s[16]) / 2,
		th = Math.max(1, height + s[22]) / 2;
	const hr = Math.max(0, radius + s[24]), tr = Math.max(0, radius + s[28]);
	// It grows from a little less than its size.
	const less = (1 - there) * 0.2 * Math.min(width, height);
	hw = Math.max(0.5, hw - less); hh = Math.max(0.5, hh - less); tw = Math.max(0.5, tw - less); th = Math.max(0.5, th - less);
	const wx = hx - tx, wy = hy - ty, way = Math.sqrt(wx * wx + wy * wy), dx = way > 1e-6 ? wx / way : 0, dy = way > 1e-6 ? wy / way : 0;
	const long = 2 * (Math.abs(dx) * (hw + tw) / 2 + Math.abs(dy) * (hh + th) / 2);
	const out_ = long > 0 ? long * HONEY.most * Math.tanh(way / (long * HONEY.most)) : 0;
	// How much of it has gone ahead: the body is still thick while the point it follows is
	// near it, and a thread once that has arrived.
	const mx = s[2] - s[4], my = s[8] - s[10], gone = way > 1e-6 ? Math.min(1, Math.sqrt(mx * mx + my * my) / way) : 0;
	const thin = Math.max(soft(0.55, 1, gone), 0.7 * soft(0.5, 1.6, long > 0 ? out_ / long : 0)) * Math.min(1, out_ / 13);
	// A wide row gives up no more of its width than its height allows.
	const give = thin * 1.5 * Math.min(tw, th);
	const bw = Math.max(Math.min(tw, 2), tw - Math.min(give, tw * thin * (0.25 * dx * dx + 0.72 * dy * dy))),
		bh = Math.max(Math.min(th, 2), th - Math.min(give, th * thin * (0.25 * dy * dy + 0.72 * dx * dx)));
	out[0] = hx; out[1] = hy; out[2] = hw; out[3] = hh; out[4] = Math.min(hr, hw, hh);
	// The rear loses its volume at the front, so its end stays where it is.
	out[5] = hx - dx * (out_ + tw - bw); out[6] = hy - dy * (out_ + th - bh); out[7] = bw; out[8] = bh;
	const round = Math.min(bw, bh); out[9] = Math.min(tr, round) + (round - Math.min(tr, round)) * thin;
	const least = Math.min(hw, hh, bw, bh);
	out[10] = least * (1 - 0.4 * soft(0.2, 1.2, long > 0 ? out_ / long : 0));
	out[11] = Math.min(24, 2.5 * out_, 2 * Math.min(hw, hh));
	// A wide, low row that goes up or down has no neck in the middle: it stays nearly as wide
	// as it is, and its sides draw in by a share of its height.
	const ax = Math.min(hw, bw), ay = Math.min(hh, bh), in_ = out[10] + 0.3 * least * thin;
	out[12] = dy * dy * soft(1.8, 4, Math.min(hw / hh, tw / th)) * Math.max(0, ax - in_);
	out[13] = dx * dx * soft(1.8, 4, Math.min(hh / hw, th / tw)) * Math.max(0, ay - in_);
	return out;
}

// Colours. Mixed in red, green and blue, the middle of two colours is often duller and darker
// than both. In OKLab (Björn Ottosson, 2020) equal steps look equal, so the change is even.
// Arguments and results are 0 to 1.
const linear = c => c <= 0.04045 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4);
const coded = c => { const x = Math.min(1, Math.max(0, c)); return x <= 0.0031308 ? x * 12.92 : 1.055 * Math.pow(x, 1 / 2.4) - 0.055; };
export function toLab(r, g, b) {
	const R = linear(r), G = linear(g), B = linear(b);
	const l = Math.cbrt(0.4122214708 * R + 0.5363325363 * G + 0.0514459929 * B);
	const m = Math.cbrt(0.2119034982 * R + 0.6806995451 * G + 0.1073969566 * B);
	const s = Math.cbrt(0.0883024619 * R + 0.2817188376 * G + 0.6299787005 * B);
	return [
		0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s, 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
		0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s
	];
}
export function fromLab(L, a, b) {
	const l = (L + 0.3963377774 * a + 0.2158037573 * b) ** 3, m = (L - 0.1055613458 * a - 0.0638541728 * b) ** 3,
		s = (L - 0.0894841775 * a - 1.2914855480 * b) ** 3;
	return [
		4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s, -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
		-0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s
	].map(coded);
}
/** The colour a share of the way from one to the other, each [r, g, b, a]. */
export function blend(from, to, part) {
	const p = Math.min(1, Math.max(0, part)), a = toLab(...from), b = toLab(...to);
	return [...fromLab(a[0] + (b[0] - a[0]) * p, a[1] + (b[1] - a[1]) * p, a[2] + (b[2] - a[2]) * p), from[3] + (to[3] - from[3]) * p];
}

// A row of items, each on a spring to its own goal and coupled to its neighbours: push one
// and the next ones follow, and the row comes to rest as one. Its movement is a sum of
// independent modes. In the slowest, all items move together, exactly with the chosen
// character; in the others neighbours move against each other. Those are stiffer the more
// they bend the row, so they die away first. Each is solved exactly, like one spring.

const shapes = new Map();
function shapesOf(n) {
	let s = shapes.get(n);
	if (!s) {
		s = [];
		for (let m = 0; m < n; m++) {
			const row = [], scale = Math.sqrt((m === 0 ? 1 : 2) / n);
			for (let i = 0; i < n; i++) row.push(scale * Math.cos(Math.PI * m * (i + 0.5) / n));
			s.push({ row, bend: 2 - 2 * Math.cos(Math.PI * m / n) });
		}
		shapes.set(n, s);
	}
	return s;
}

/** One step of dt seconds for a row. link: how strongly neighbours are coupled, 0 for not at
 * all. Returns [values, velocities], as new arrays. */
export function together(values, velocities, goals, settle, swing, link, dt) {
	const n = goals.length;
	if (!(settle > 0) || n === 0) return [goals.slice(), goals.map(() => 0)];
	if (!(dt > 0)) dt = 0;
	const t = tune(settle, swing), all = shapesOf(n);
	const x = goals.slice(), v = new Array(n).fill(0);
	for (let m = 0; m < all.length; m++) {
		const row = all[m].row;
		let d = 0, u = 0;
		for (let i = 0; i < n; i++) {
			if (Number.isFinite(values[i])) d += row[i] * (values[i] - goals[i]);
			if (Number.isFinite(velocities[i])) u += row[i] * velocities[i];
		}
		if (d === 0 && u === 0) continue;
		const next = exact(d, u, t[0] * Math.sqrt(1 + Math.max(link, 0) * all[m].bend), t[1], dt);
		for (let i = 0; i < n; i++) { x[i] += row[i] * next[0]; v[i] += row[i] * next[1]; }
	}
	return [x, v];
}

/** Whether a row is at rest. */
export function stillAll(values, velocities, goals, epsilon) {
	for (let i = 0; i < goals.length; i++) if (!still(values[i], velocities[i], goals[i], epsilon)) return false;
	return true;
}

// Water that a drop fell on. Lengths are in drop diameters, times in seconds after the
// impact. A wave of wavenumber k has the frequency ω(k) = √(gravity·k + tension·k³). So the
// short ripples, driven by surface tension, run ahead of the long ones, driven by gravity,
// and the middle becomes calm. Viscosity damps each at a rate of 2·viscosity·k² a second, so
// the finest fade first.
export const SPLASH = {
	gravity: 40, tension: 0.05, viscosity: 3e-4,
	// The wavenumbers that the impact excites, in 1/diameter. The rim of its hole is about a
	// fortieth of a diameter wide.
	sharpness: 0.025, kmin: 2, kmax: 140,
};

// The same small differences between droplets every time, so that a torn bubble can be checked.
const jitter = i => { const x = Math.sin(i * 12.9898 + 4.1414) * 43758.5453; return x - Math.floor(x); };

// A thick drop that is let go over a surface: honey, seen from above. It touches, sinks,
// carries on a little in the direction it was thrown, and spreads as one round front until it
// lies flat in all of its basin. It is a growing disc, clipped by the basin's sides; so it
// reaches the sides one after another and the corners last.
//
// There is no spring here, so nothing swings back. Every value is a monotonic function of the
// time since the touch and ends exactly at its goal. The curve resembles a critically damped
// spring (it starts from rest, is fast early and slow for long), but it ends in finite time:
// 1 − (1 − s)^p · (1 + p·s) has the slope p·(p + 1)·s·(1 − s)^(p − 1), which is 0 at both ends
// and never negative.
export const OOZE = {
	// Seconds from letting go to the touch, and from there to rest: laid down gently, thrown hard.
	fall: 0.08, slow: 0.68, fast: 0.56,
	// How far it leans, in seconds of its speed, and at most, in half drops.
	lean: 0.055, most: 0.8,
	// Without a basin: how far it runs, in half drops.
	open: 2.2,
	// The largest elongation of the drop as it touches, as a share.
	drawn: 0.6,
};
/** How hard a drop thrown at this speed, in pixels a second, lands: 0 to 1. */
export function oozeStrength(speed) { return 0.35 + 0.65 * Math.tanh(Math.max(0, speed || 0) / 2200); }
/** Seconds from touch to rest. */
export function oozeLength(strength) { return OOZE.slow + (OOZE.fast - OOZE.slow) * Math.min(1, Math.max(0, strength || 0)); }

/** What to draw t seconds after the touch, into `out`. half: half the drop as it touches.
 * (x, y): where. (bx, by, bw, bh): the basin, bw 0 for none. (vx, vy): its velocity.
 * (wx, wy): how elongated it is as it touches: the direction, with the amount as its length.
 * It becomes round as it spreads, and neither half-axis ever shrinks.
 *   0 1 2  the disc: its middle, and its half-axis along the stretch
 *   3      how far the basin's sides stand out, while a drop wider than it draws in
 *   4      how round it meets the sides
 *   5      from its edge to its top
 *   6      how high it stands, 1 at the touch and 0 at the end
 *   7      how much of the picture is still squeezed into it, 1 to 0
 *   8      covered: the share of the basin it has reached
 *   9 10   which way it leans, and how much, up to 1
 *   11     its half-axis across the stretch
 *   12 13  the direction of the stretch */
export function oozeForm(t, strength, half, x, y, bx, by, bw, bh, vx, vy, wx, wy, out) {
	const s = Math.min(1, Math.max(0, t / oozeLength(strength))), left = 1 - s, p = 3 + strength;
	const u = 1 - Math.pow(left, p) * (1 + p * s), open = !(bw > 0 && bh > 0);
	const l = bx - x, r = bx + bw - x, o = by - y, d = by + bh - y;
	const far = (dx, dy) => open ? half * OOZE.open
		: Math.hypot(Math.max(Math.abs(l - dx), Math.abs(r - dx)), Math.max(Math.abs(o - dy), Math.abs(d - dy)));
	// It leans by no more than its front gains meanwhile, or its back edge would draw in.
	const drawn = Math.hypot(wx, wy), more = 1 + Math.min(OOZE.drawn, drawn), long = half * more, thin = half / more;
	const ax = drawn > 0 ? wx / drawn : 1, ay = drawn > 0 ? wy / drawn : 0;
	const speed = Math.hypot(vx, vy), most = Math.max(0, Math.min((far(0, 0) - long) / 3, half * OOZE.most));
	const by_ = most > 0 ? most * Math.tanh(speed * OOZE.lean / most) : 0;
	const nx = speed > 0 ? vx / speed : 0, ny = speed > 0 ? vy / speed : 0;
	const lean = by_ * u * (2 - u), end = Math.max(long, far(nx * by_, ny * by_) + 2);
	const ran = s >= 1 ? end : long + (end - long) * u, across = s >= 1 ? end : thin + (end - thin) * u;
	out[0] = x + nx * lean; out[1] = y + ny * lean; out[2] = ran; out[11] = across; out[12] = ax; out[13] = ay;
	const wide = Math.hypot(long * ax, thin * ay), high = Math.hypot(long * ay, thin * ax);
	const over = open ? 0 : Math.max(0, wide - Math.min(-l, r), high - Math.min(-o, d));
	out[3] = over * (1 - soft(0, 0.45, s));
	out[4] = 0.9 * half * (1 - soft(0.3, 1, s));
	out[5] = thin * (0.95 - 0.6 * soft(0, 0.6, s));
	// Its volume stays the same, so it gets lower as it gets wider.
	out[6] = half > 0 ? Math.pow(half * half / (ran * across), 0.25) * (1 - soft(0.35, 1, s)) : 0;
	out[7] = Math.pow(1 - Math.min(1, 2 * u), 2);
	out[8] = s >= 1 ? 1 : open ? u : covers(out[0], out[1], ran, across, ax, ay, bx, by, bw, bh);
	const tilt = most > 0 ? by_ / (half * OOZE.most) : 0;
	out[9] = nx * tilt; out[10] = ny * tilt;
	return out;
}
// The share of a box that a disc stretched along (ax, ay) covers, added up strip by strip.
function covers(x, y, long, thin, ax, ay, bx, by, bw, bh) {
	const p = 1 / (long * long), q = 1 / (thin * thin), a = p * ax * ax + q * ay * ay, b = (p - q) * ax * ay, c = p * ay * ay + q * ax * ax;
	let sum = 0;
	for (let i = 0; i < 48; i++) {
		const dx = bx + bw * (i + 0.5) / 48 - x, in_ = c - p * q * dx * dx;
		if (in_ > 0) {
			const m = y - b * dx / c, h = Math.sqrt(in_) / c;
			sum += Math.max(0, Math.min(by + bh, m + h) - Math.max(by, m - h));
		}
	}
	return Math.min(1, sum / (48 * bh));
}

// WOBBLE: a thick ball that is carried about. Its middle is where the hand is, and its body
// follows. It deforms in three ways, each a damped spring:
//   sway    its mass lags behind, and swings on when the hand stops
//   long    it is stretched in the direction it moves, and gets thinner
//   pear    a tail behind, and full in front
// Only the hand's speed drives them, through tanh: however wildly it is shaken, none goes
// further than its share times (1 + swing) / (1 - swing). As each has its own settle time,
// the rim gives way unevenly, and at a turn the mass rolls round.
export const WOBBLE = {
	// In radii of the ball, at full speed; and the character of each.
	sway: 0.13, long: 0.15, pear: 0.055,
	feels: { sway: [1.3, 0.4], long: [1, 0.14], pear: [1.2, 0.26] },
	// The speed, in pixels a second, that gives three quarters of it.
	speed: 1100,
	// Seconds over which the hand's speed is smoothed, so that it does not follow each jerk.
	slow: 0.045,
	// The tail lies a little to one side, in radians, since no real one is straight behind.
	skew: 0.16,
	// Let go, it only becomes round again.
	free: [0.34, 0],
};
const wobbles = [WOBBLE.feels.sway, WOBBLE.feels.sway, WOBBLE.feels.long, WOBBLE.feels.long, WOBBLE.feels.pear, WOBBLE.feels.pear];
const aims = [0, 0, 0, 0, 0, 0];
/** A ball at rest: 0 1 sway, 2 3 long (by twice its angle), 4 5 pear (by three times),
 * then the speeds of those six, and the hand's as the ball feels it. The rim at the angle
 * a is 1 + long . (cos 2a, sin 2a) + pear . (cos 3a, sin 3a) from the swayed middle. */
export function wobble() { return new Array(14).fill(0); }
const moved = [0, 0];
/** dt seconds on, with the hand going (vx, vy) pixels a second. */
export function wobbleStep(s, vx, vy, dt) {
	if (!(dt > 0)) return;
	if (!Number.isFinite(vx)) vx = 0;
	if (!Number.isFinite(vy)) vy = 0;
	const less = Math.exp(-dt / WOBBLE.slow);
	const x = s[12] = vx + (s[12] - vx) * less, y = s[13] = vy + (s[13] - vy) * less;
	const speed = Math.hypot(x, y), much = Math.tanh(speed / WOBBLE.speed), c = speed > 0 ? x / speed : 1, d = speed > 0 ? y / speed : 0;
	const a = Math.atan2(d, c) * 3 + WOBBLE.skew * 3;
	aims[0] = -c * much * WOBBLE.sway; aims[1] = -d * much * WOBBLE.sway;
	aims[2] = (c * c - d * d) * much * WOBBLE.long; aims[3] = 2 * c * d * much * WOBBLE.long;
	aims[4] = -Math.cos(a) * much * WOBBLE.pear; aims[5] = -Math.sin(a) * much * WOBBLE.pear;
	for (let i = 0; i < 6; i++) {
		const n = step(s[i], s[i + 6], aims[i], wobbles[i][0], wobbles[i][1], dt, moved);
		s[i] = n[0]; s[i + 6] = n[1];
	}
}
/** Let go: from here on it only becomes round, and nothing swings to the other side. */
export function wobbleFree(s) {
	const w = tune(WOBBLE.free[0], WOBBLE.free[1])[0];
	for (let i = 0; i < 6; i++) {
		const out = s[i] < 0 ? -1 : 1, v = s[i + 6] * out;
		s[i + 6] = out * Math.min(0, Math.max(-w * Math.abs(s[i]), v));
	}
	s[12] = s[13] = 0;
}
export function wobbleFreed(s, dt) {
	for (let i = 0; i < 6; i++) {
		const n = step(s[i], s[i + 6], 0, WOBBLE.free[0], WOBBLE.free[1], dt, moved);
		s[i] = n[0]; s[i + 6] = n[1];
	}
}
/** Whether it is at rest, and so round. */
export function wobbleStill(s, epsilon = 0.0015) {
	if (Math.hypot(s[12], s[13]) > 2) return false;
	for (let i = 0; i < 6; i++) if (!still(s[i], s[i + 6], 0, epsilon)) return false;
	return true;
}
export function wobbleRound(s) { for (let i = 0; i < 14; i++) s[i] = 0; }
/** How far its rim is from its middle at the angle a, in radii. */
export function wobbleRim(s, a) {
	return 1 + s[2] * Math.cos(2 * a) + s[3] * Math.sin(2 * a) + s[4] * Math.cos(3 * a) + s[5] * Math.sin(3 * a);
}

// FOAM: soap bubbles on a strand, one of them large in the middle. The strand has a single
// position, the place that is in the middle. Every bubble follows it, those farther out a
// little later, so the strand stretches and closes up again and swings as one body.
// There can be any number of them: only those near the middle are kept, in slots that go to
// other bubbles while they are out of sight.
export const FOAM = {
	slots: 11, seen: 3.6,
	// The character of the strand; [settle, more per place farther out, overshoot] of a bubble.
	feel: [0.68, 0.02], tail: [0.08, 0.06, 0.16],
	// Sent farther than this many places, it skips the middle of the way.
	far: 9,
	// The one beside the middle, in radii of a small one; the gap between them at rest, in radii
	// of the large one.
	beside: 1.5, gap: 0.17,
	// How high the ends of the strand hang over its middle, in heights of the area.
	arc: 0.12, middle: 0.46,
	// Out of `home` and back into it; seconds from one to the next.
	leaves: [0.72, 0.05], returns: [0.4, 0], wave: 0.055,
	// Pulled by a hand or leaning to it, and how much of that the next one feels.
	give: [0.5, 0.16], link: 0.4, pull: 70, leans: 0.07,
	// Stretched by its speed, in radii; the speed for three quarters of it, in large radii a second.
	long: 0.12, pear: 0.03, speed: 5, wobble: [0.62, 0.3],
	dent: [0.3, 0.12],
	// Emptied, it has this share of its size.
	empty: 0.7, fill: [0.6, 0.06],
	// Seconds that the torn skin takes to run together, and until its last droplet is gone.
	tear: 0.2, tearing: 0.8, drops: 16, closed: 0.3,
	// Two that touch merge. neck: how thick the neck gets, in radii of the smaller one. holds: the
	// gap at which it still holds, in large radii, for two far out and with one in the middle. thin:
	// it tears below this. thick, thins: the characters with which it thickens and thins. dry: from
	// when to when after they have separated it dries, in seconds. draws: how far it pulls the two
	// together, in large radii. ends, kick: how the ends of a torn one draw in and swing.
	neck: 0.86, holds: [0.16, 0.5], thin: 0.07, thick: [0.12, 0], thins: [0.2, 0], dry: [0.1, 0.42], draws: 0.055, ends: [0.34, 0.12],
	kick: 0.9,
};
function foamSlot() {
	return {
		i: -1, p: 0, pv: 0, ox: 0, oxv: 0, oy: 0, oyv: 0, lx: 0, ly: 0, lxv: 0, lyv: 0, px: 0, pxv: 0, py: 0, pyv: 0,
		out: 0, outv: 0, gx: 0, gy: 0, dent: 0, dentv: 0, dentTo: 0, dx: 0, dy: 0, hadX: 0, hadY: 0, fresh: true,
		// What is seen of it.
		x: 0, y: 0, r: 0, squash: 0, lean: 0, near: 0, there: 0, empty: 0, tear: -1, tearX: 0, tearY: 0,
		// How far it has come, in large radii: its film swirls by that. And how fast it grows.
		way: 0, had: 0, grows: 0, dim: 0, clear: 0, skin: 1, free: 1,
		// The neck to the next one.
		neck: {
			joined: false, age: 0, pull: 0, h: 0, hv: 0, a: 0, av: 0, a0: 1, b: 0, bv: 0, b0: 1, flow: 0, R: 0, x: 0, y: 0, D: 0, seam: 0
		},
	};
}
/** A strand at rest inside its `home`. */
export function foam() {
	const slots = [];
	for (let k = 0; k < FOAM.slots; k++) slots.push(foamSlot());
	return { at: 0, v: 0, goal: 0, count: 0, out: false, stands: -1, front: 0, held: false, holds: -1, pullY: 0, slots, marks: new Map(),
		W: 1, H: 1, middle: FOAM.middle, large: 1, small: 1, hx: 0, hy: 0, hw: 0, hh: 0, xs: [0, 0, 0, 0, 0, 0], from: 0, till: -1 };
}
/** The area, the two radii and the box they come out of (`home`), all in pixels. */
export function foamIn(f, W, H, large, small, hx, hy, hw, hh) {
	// A new area is not a movement: what is measured by the way starts afresh.
	if (W !== f.W || H !== f.H || large !== f.large || small !== f.small) for (const s of f.slots) s.fresh = true;
	f.W = W; f.H = H; f.large = large; f.small = small; f.hx = hx; f.hy = hy; f.hw = hw; f.hh = hh;
	// How far from the middle the bubbles 0.5, 1, 2, 3 and 4 places away are. Halfway they just
	// touch; the last to be seen hangs half out of the area, if it is wide enough for that.
	const one = foamRadius(f, 1), two = foamRadius(f, 2), three = foamRadius(f, 3), gap = FOAM.gap * large;
	const a = 0.92 * foamRadius(f, 0.5), b = large + one + gap, rest = (W / 2 + 0.15 * small - b) / 2;
	const c = b + Math.max(one + two + 0.6 * gap, rest), d = c + Math.max(two + three + 0.6 * gap, rest);
	f.xs[1] = a; f.xs[2] = b; f.xs[3] = c; f.xs[4] = d; f.xs[5] = 2 * d - c;
}
/** The radius d places from the middle. What one loses the next one gains: on the way from one
 * bubble to the next, the areas of the two always add up to the same. */
export function foamRadius(f, d) {
	const a = Math.abs(d), one = Math.min(f.large, FOAM.beside * f.small);
	if (a >= 1) return f.small + (one - f.small) / (1 + 1.6 * (a - 1) * (a - 1));
	const c = Math.cos(Math.PI * a / 2);
	return Math.sqrt(one * one + (f.large * f.large - one * one) * c * c);
}
const KNOTS = [0, 0.5, 1, 2, 3, 4];
/** The horizontal distance from the middle, in pixels, d places away: a smooth curve through the
 * knots that never turns back. */
export function foamX(f, d) {
	const a = Math.abs(d), xs = f.xs, side = d < 0 ? -1 : 1, n = KNOTS.length - 1;
	if (a >= KNOTS[n]) return side * (xs[n] + (a - KNOTS[n]) * (xs[n] - xs[n - 1]));
	let k = 0;
	while (a > KNOTS[k + 1]) k++;
	const slope = j => {
		if (j === n) return xs[n] - xs[n - 1];
		const w1 = j === 0 ? KNOTS[1] : KNOTS[j] - KNOTS[j - 1], s1 = j === 0 ? xs[1] / KNOTS[1] : (xs[j] - xs[j - 1]) / w1;
		const w2 = KNOTS[j + 1] - KNOTS[j], s2 = (xs[j + 1] - xs[j]) / w2;
		return s1 * s2 > 0 ? (3 * (w1 + w2)) / ((2 * w2 + w1) / s1 + (w2 + 2 * w1) / s2) : 0;
	};
	const w = KNOTS[k + 1] - KNOTS[k], t = (a - KNOTS[k]) / w, u = 1 - t;
	return side * (xs[k] * u * u * (1 + 2 * t) + xs[k + 1] * t * t * (3 - 2 * t) + w * (slope(k) * t * u * u - slope(k + 1) * t * t * u));
}
/** The inverse of foamX: how many places from the middle something x pixels from it is. */
export function foamD(f, x) {
	const a = Math.abs(x), n = KNOTS.length - 1, last = f.xs[n] - f.xs[n - 1];
	if (a >= f.xs[n]) return Math.sign(x) * (KNOTS[n] + (a - f.xs[n]) / Math.max(1e-6, last));
	let lo = 0, hi = KNOTS[n];
	for (let i = 0; i < 40; i++) { const m = (lo + hi) / 2; if (foamX(f, m) < a) lo = m; else hi = m; }
	return (x < 0 ? -1 : 1) * (lo + hi) / 2;
}
const slotOf = (f, i) => f.slots[((i % FOAM.slots) + FOAM.slots) % FOAM.slots];
/** The bubble with number i, or null where it is too far out to be kept. */
export function foamAt(f, i) { const s = slotOf(f, i); return s.i === i && i >= 0 && i < f.count ? s : null; }
// Give a slot that is out of sight to another bubble. It moves as the one beside it does.
function foamTake(f, s, i) {
	const inner = foamAt(f, i < f.at ? i + 1 : i - 1);
	s.i = i; s.fresh = true;
	s.p = inner ? inner.p : f.at; s.pv = inner ? inner.pv : f.v;
	s.ox = inner ? inner.ox : 0; s.oy = inner ? inner.oy : 0; s.oxv = s.oyv = 0;
	s.lx = s.ly = s.lxv = s.lyv = s.px = s.py = s.pxv = s.pyv = 0;
	s.way = inner ? inner.way : 0; s.dim = inner ? inner.dim : 0; s.clear = inner ? inner.clear : 0;
	s.dent = s.dentv = s.dentTo = 0;
	foamApart(s.neck);
	if (inner) foamApart(inner.neck);
	s.outv = 0;
	s.out = f.out && f.front > Math.abs(i - f.at) ? 1 : 0;
}
function foamApart(n) { n.joined = false; n.h = n.hv = n.a = n.av = n.b = n.bv = n.flow = n.R = 0; }
function foamKeep(f) {
	const mid = Math.round(f.at), half = (FOAM.slots - 1) / 2;
	for (let i = mid - half; i <= mid + half; i++) { const s = slotOf(f, i); if (s.i !== i) foamTake(f, s, i); }
}
const got = [0, 0];
// In steps, because tune() remembers every number of seconds it was ever given.
const even = seconds => Math.round(seconds * 50) / 50;
const sprung = (x, v, to, feel, dt, slower = 1) => step(x, v, to, slower === 1 ? feel[0] : even(feel[0] * slower), feel[1], dt, got);
// Works out where bubble s is seen.
function foamPlace(f, s) {
	const d = s.i - s.p, X = foamX(f, d), t = s.out, far = X / (f.W / 2 || 1), m = f.marks.get(s.i);
	const lx = f.W / 2 + X, ly = f.H * f.middle - f.H * FOAM.arc * far * far, lr = foamRadius(f, d) * (m ? m.size : 1);
	// It leaves the box straight out of its long side first, and then goes along it.
	const tall = f.hh > f.hw, off = 0.32 * Math.tanh(d * 0.6), ar = 0.4 * Math.min(f.hw, f.hh);
	const ax = f.hx + f.hw * (tall ? 0.5 : 0.5 + off), ay = f.hy + f.hh * (tall ? 0.5 + off : 0.5);
	const e1 = t * (0.12 + 0.88 * t), e2 = t * (0.3 + 1.2 * t - 0.5 * t * t), er = t * (0.3 + 0.7 * t);
	const ex = tall ? e2 : e1, ey = tall ? e1 : e2;
	// Out of a box at the side, the ones that belong beyond the large bubble go round it, one
	// above and the next below.
	const past = tall ? Math.max(0, Math.min(1, d * Math.sign(f.W / 2 - ax))) : 0, bow = t < 1 ? 29 * t * t * t * (1 - t) * (1 - t) : 0;
	s.x = ax + (lx - ax) * ex + s.ox;
	s.y = ay + (ly - ay) * ey + s.oy + past * bow * (s.i % 2 ? -1 : 1) * 1.25 * f.large;
	s.r = Math.max(1, ar + (lr - ar) * er);
	const near = Math.max(0, 1 - Math.abs(d));
	s.near = near * near * (3 - 2 * near); s.there = t; s.empty = m ? m.empty : 0;
	s.squash = Math.hypot(s.lx, s.ly); s.lean = s.squash > 1e-6 ? Math.atan2(s.ly, s.lx) / 2 : 0;
	s.tear = m && m.clock < FOAM.tearing ? m.clock : -1; s.tearX = m ? m.x : 0; s.tearY = m ? m.y : 0;
}
function foamSee(f) {
	f.from = 0; f.till = -1;
	if (!f.count) return;
	const mid = Math.min(f.count - 1, Math.max(0, Math.round(f.at)));
	// Not by its place: when the strand runs, a bubble that lags behind is still seen.
	const seen = i => { const s = foamAt(f, i); return s && s.out > 0.004 && s.x + s.r > 0 && s.x - s.r < f.W; };
	let a = mid, b = mid;
	while (seen(a - 1)) a--;
	while (seen(b + 1)) b++;
	while (b - a > 6) { if (f.at - a > b - f.at) a++; else b--; }
	if (a === b && !seen(a)) return;
	f.from = a; f.till = b;
}
// A goal that is not a number: it stays where it is.
function foamSent(f) { if (Number.isNaN(f.goal)) f.goal = Math.round(f.at); }
/** Finish all movement at once. */
export function foamThere(f) {
	foamSent(f);
	f.goal = Math.max(0, Math.min(Math.max(0, f.count - 1), f.goal));
	f.at = f.goal; f.v = 0; f.front = f.out ? FOAM.slots : 0;
	foamKeep(f);
	for (const s of f.slots) {
		s.p = f.at; s.pv = 0; s.out = f.out ? 1 : 0; s.outv = 0; s.dent = s.dentTo; s.dentv = 0;
		s.ox = s.oy = s.oxv = s.oyv = s.lx = s.ly = s.lxv = s.lyv = s.px = s.py = s.pxv = s.pyv = 0;
	}
	for (const [i, m] of f.marks) {
		m.empty = m.to;
		m.size = 1 + (FOAM.empty - 1) * m.to;
		m.ev = m.sv = 0;
		m.clock = FOAM.tearing;
		m.torn = true;
		if (!m.to) f.marks.delete(i);
	}
	for (const s of f.slots) { foamPlace(f, s); s.hadX = s.x; s.hadY = s.y; s.had = s.r; s.grows = 0; s.fresh = false; foamApart(s.neck); }
	foamSee(f);
}
/** One step of dt seconds, in small parts, because things follow others that move. */
export function foamStep(f, dt) {
	if (!(dt > 0)) return;
	foamSent(f);
	// No more than this: all of it is over long before, and each part costs time.
	dt = Math.min(dt, 10);
	if (f.out && !f.front && f.count) { foamStand(f); foamLip(f); }
	const n = Math.max(1, Math.ceil(dt * 125 - 0.01));
	for (let k = 0; k < n; k++) foamPart(f, dt / n);
	foamSee(f);
}
// Bubble `stands` is in its place from the start, and only the others come out. It goes back
// into the box with all of them.
function foamStand(f) {
	const s = foamAt(f, f.stands);
	if (!s || f.slots.some(o => o.out > 0.004)) return;
	s.out = 1; s.outv = 0; s.fresh = true;
}
// The first bubble starts at the edge of the box. The beginning of its way lies hidden behind
// the box, and would only be a wait after the key.
function foamLip(f) {
	const s = foamAt(f, Math.min(f.count - 1, Math.max(0, Math.round(f.at))));
	if (!s || f.slots.some(o => o.out > 0.004)) return;
	const lip = 0.1 * Math.min(f.hw, f.hh);
	const under = () => s.x - s.r > f.hx - lip && s.x + s.r < f.hx + f.hw + lip && s.y - s.r > f.hy - lip && s.y + s.r < f.hy + f.hh + lip;
	for (let k = 0; k < 25 && under(); k++) foamPart(f, 1 / 250);
}
function foamPart(f, dt) {
	const end = Math.max(0, f.count - 1);
	if (!f.held) {
		const goal = Math.max(0, Math.min(end, f.goal)), way = goal - f.at, side = Math.sign(way), long = Math.abs(way) > FOAM.far + 1;
		step(f.at, f.v, long ? f.at + side * FOAM.far : goal, FOAM.feel[0], FOAM.feel[1], dt, got); f.at = got[0]; f.v = got[1];
		// Far away: bubbles go by, but not all of them. Moving all by a whole number of places
		// changes nothing that is seen, as long as there are some on both sides.
		const over = side * (Math.floor(Math.abs(goal - f.at)) - FOAM.far), edge = FOAM.slots / 2;
		if (long && over * side > 0 && f.at > edge && f.at < end - edge) {
			f.at += over;
			for (const s of f.slots) { s.p += over; s.i += over; }
			foamReseat(f);
		}
	}
	foamKeep(f);
	const front = f.out ? Math.min(FOAM.slots, f.front + dt / FOAM.wave) : Math.max(0, Math.min(f.front, FOAM.seen + 1) - dt / FOAM.wave);
	f.front = front;
	for (const s of f.slots) {
		const d = Math.abs(s.i - f.at);
		step(s.p, s.pv, f.at, even(FOAM.tail[0] + FOAM.tail[1] * d), FOAM.tail[2], dt, got); s.p = got[0]; s.pv = got[1];
		sprung(s.out, s.outv, front > d ? 1 : 0, f.out ? FOAM.leaves : FOAM.returns, dt); s.out = got[0]; s.outv = got[1];
		if (!f.out && s.out < 0) { s.out = 0; s.outv = 0; }
		// Each is tied to the one that is nearer to the hand.
		const mine = s.i === f.holds, by = mine || f.holds < 0 ? null : foamAt(f, s.i < f.holds ? s.i + 1 : s.i - 1),
			lean = -Math.min(0, s.dentTo) * FOAM.leans * s.r;
		s.gx = (by ? by.ox * FOAM.link : 0) + s.dx * lean; s.gy = (mine && f.held ? f.pullY : by ? by.oy * FOAM.link : 0) + s.dy * lean;
		// A neck draws the two at its ends together, the smaller one more.
		const on = s.neck.joined ? foamAt(f, s.i + 1) : null, back = foamAt(f, s.i - 1), was = back?.neck.joined ? back : null;
		for (const [o, k] of [[on, s.neck], [was, was?.neck]]) if (o) {
			const D = Math.max(1, Math.hypot(o.x - s.x, o.y - s.y)), much = k.pull * f.large * 2 * o.r / (o.r + s.r) / D;
			s.gx += (o.x - s.x) * much;
			s.gy += (o.y - s.y) * much;
		}
		sprung(s.ox, s.oxv, s.gx, FOAM.give, dt); s.ox = got[0]; s.oxv = got[1];
		sprung(s.oy, s.oyv, s.gy, FOAM.give, dt); s.oy = got[0]; s.oyv = got[1];
		sprung(s.dent, s.dentv, s.dentTo, FOAM.dent, dt); s.dent = got[0]; s.dentv = got[1];
	}
	for (const [i, m] of f.marks) {
		m.clock += dt;
		// The skin is gone, and a new one, small and clear, closes in its place.
		if (m.to && m.clock > FOAM.tear && !m.torn) { m.torn = true; m.empty = 1; m.ev = 0; m.size = FOAM.closed; m.sv = 0; }
		if (m.torn || !m.to) {
			sprung(m.empty, m.ev, m.to, FOAM.fill, dt); m.empty = got[0]; m.ev = got[1];
			sprung(m.size, m.sv, 1 + (FOAM.empty - 1) * m.to, FOAM.fill, dt); m.size = got[0]; m.sv = got[1];
		}
		if (!m.to && m.clock >= FOAM.tearing && still(m.empty, m.ev, 0, 0.002) && still(m.size, m.sv, 1, 0.002)) f.marks.delete(i);
	}
	for (const s of f.slots) {
		foamPlace(f, s);
		const vx = s.fresh ? 0 : (s.x - s.hadX) / dt, vy = s.fresh ? 0 : (s.y - s.hadY) / dt;
		s.hadX = s.x; s.hadY = s.y;
		s.grows = s.fresh ? 0 : (s.r - s.had) / dt; s.had = s.r;
		const speed = Math.hypot(vx, vy), much = Math.tanh(speed / (FOAM.speed * f.large)), c = speed > 0 ? vx / speed : 1,
			e = speed > 0 ? vy / speed : 0;
		s.fresh = false; s.way += speed * dt / f.large;
		// A large one gives way slowly, a small one trembles.
		const slow = Math.max(0.6, Math.min(1.25, Math.sqrt(s.r / (0.6 * f.large))));
		sprung(s.lx, s.lxv, (c * c - e * e) * much * FOAM.long, FOAM.wobble, dt, slow); s.lx = got[0]; s.lxv = got[1];
		sprung(s.ly, s.lyv, 2 * c * e * much * FOAM.long, FOAM.wobble, dt, slow); s.ly = got[0]; s.lyv = got[1];
		const a = 3 * Math.atan2(e, c);
		sprung(s.px, s.pxv, -Math.cos(a) * much * FOAM.pear, FOAM.wobble, dt, slow * 0.8); s.px = got[0]; s.pxv = got[1];
		sprung(s.py, s.pyv, -Math.sin(a) * much * FOAM.pear, FOAM.wobble, dt, slow * 0.8); s.py = got[0]; s.pyv = got[1];
	}
	foamNecks(f, dt);
}
/** Two balls (radii a and b, D apart) and the round hollow that joins them, whose neck has the
 * radius h. Its edge is a circle of radius R that touches both, with its middle at (x, y),
 * counted from the first ball along the line to the second and across it. */
export function foamHollow(a, b, D, h, out) {
	const B = (a - b) / D, A = (D * D + a * a - b * b) / (2 * D);
	// (h + R)² + (A + B·R)² = (a + R)², the other ball follows from A and B.
	const q = B * B, l = h - a + A * B, c = h * h + A * A - a * a, root = Math.sqrt(Math.max(0, l * l - q * c));
	const R = c > 0 && root - l > 0 ? Math.min(c / (root - l), 40 * Math.max(a, b)) : 0.5;
	out.R = Math.max(0.5, R); out.x = A + B * out.R; out.y = h + out.R; out.D = D;
	return out;
}
// How much of its own swing a bubble has left while a neck holds it.
const bound = (s, h) => { s.free = Math.min(s.free, 1 - 0.85 * Math.min(1, h / (0.4 * s.r))); };
const torn = s => s.tear >= 0 && s.tear < FOAM.tear * 1.5;
function foamNecks(f, dt) {
	for (const s of f.slots) s.free = 1;
	for (const s of f.slots) {
		const n = s.neck, o = foamAt(f, s.i + 1);
		if (!o || s.i < 0) { if (n.R) foamApart(n); continue; }
		const dx = o.x - s.x, dy = o.y - s.y, D = Math.max(1, Math.hypot(dx, dy)), gap = D - s.r - o.r, least = Math.min(s.r, o.r);
		const holds = f.large * (FOAM.holds[0] + (FOAM.holds[1] - FOAM.holds[0]) * Math.max(s.near, o.near));
		const both = s.there > 0.9 && o.there > 0.9 && gap > -0.35 * least && !torn(s) && !torn(o);
		if (!n.joined && both && gap < 0) { n.joined = true; n.age = 0; n.h = 0; n.hv = 0; n.a = n.b = 0; }
		if (n.joined) {
			const part = Math.min(1, Math.max(0, gap / holds)), A = (D * D + s.r * s.r - o.r * o.r) / (2 * D),
				chord = Math.sqrt(Math.max(0, s.r * s.r - A * A));
			// It lasts longer than the touch: parted, they still hang together until it runs dry.
			n.age = gap < 0 ? 0 : n.age + dt;
			const run = Math.min(1, Math.max(0, (n.age - FOAM.dry[0]) / (FOAM.dry[1] - FOAM.dry[0]))), wet = 1 - run * run * (3 - 2 * run);
			const goal = FOAM.neck * least * (1 - part * part) * wet;
			n.pull = FOAM.draws * Math.min(1, n.h / (0.5 * least));
			sprung(n.h, n.hv, goal, goal > n.h ? FOAM.thick : FOAM.thins, dt); n.h = got[0]; n.hv = got[1];
			// Never thinner than where the two overlap, and enough beyond that for the hollow to be
			// round from the first touch on.
			const h = Math.min(0.96 * least, Math.max(n.h, chord * 1.22));
			sprung(n.flow, 0, Math.tanh((o.grows - s.grows) / (3 * f.large)), FOAM.thick, dt); n.flow = got[0];
			foamHollow(s.r, o.r, D, h, n);
			bound(s, h); bound(o, h);
			if (part >= 1 || !both || gap > 0 && n.hv <= 0 && h < FOAM.thin * least) {
				// It tears where it is thinnest. Each side draws its end in and swings, because
				// the neck had held it stretched.
				n.joined = false; n.h = n.hv = 0;
				n.a = n.a0 = Math.max(0, n.x - s.r); n.b = n.b0 = Math.max(0, D - n.x - o.r); n.av = n.bv = 0;
				const c = dx / D, e = dy / D;
				for (const [t, end] of [[s, n.a], [o, n.b]]) {
					const k = FOAM.kick * Math.min(0.2, end / Math.max(1, t.r)) * 14;
					t.lxv += (c * c - e * e) * k;
					t.lyv += 2 * c * e * k;
				}
			}
			const from = s.r * n.x / (s.r + n.R), to = D - o.r * (D - n.x) / (o.r + n.R);
			n.seam = Math.max(from + 0.1 * (to - from), Math.min(to - 0.1 * (to - from), n.x + 0.8 * n.flow * (to - from)));
		} else if (n.a > 0 || n.b > 0) {
			sprung(n.a, n.av, 0, FOAM.ends, dt); n.a = Math.max(0, got[0]); n.av = got[1];
			sprung(n.b, n.bv, 0, FOAM.ends, dt); n.b = Math.max(0, got[0]); n.bv = got[1];
			if (n.a < 0.25 && n.b < 0.25) foamApart(n);
		} else if (n.R) foamApart(n);
	}
}
const spare = { R: 0, x: 0, y: 0, D: 0 };
/** What to draw for the neck of bubble s to the next one (side 1) or the one before
 * (side -1), measured from s, into `out`:
 *   0 1  the direction to it  2 3  the distance of the other end, and its radius
 *   4    the hollow's radius, 0 for no neck    5 6  its middle, along that line and beside it
 *   7    where the other one's half begins, along the line: far off for a torn end */
export function foamSide(f, s, side, out) {
	const o = foamAt(f, s.i + side), n = side > 0 ? s.neck : o ? o.neck : null;
	out[4] = 0; out[0] = side; out[1] = 0; out[2] = 1e4; out[3] = 1; out[5] = 1e4; out[6] = 1; out[7] = 1e4;
	if (!o || !n) return out;
	const dx = o.x - s.x, dy = o.y - s.y, D = Math.max(1, Math.hypot(dx, dy)), end = side > 0 ? n.a : n.b, long = side > 0 ? n.a0 : n.b0;
	out[0] = dx / D; out[1] = dy / D;
	if (n.joined) {
		out[2] = n.D;
		out[3] = o.r;
		out[4] = n.R;
		out[5] = side > 0 ? n.x : n.D - n.x;
		out[6] = n.y;
		out[7] = side > 0 ? n.seam : n.D - n.seam;
	} else if (end > 0.2) {
		// A torn end: a small ball at its tip that gets thicker as it is drawn in.
		// It stands out by more than its own radius to the last, or there would be no hollow behind it.
		const tip = Math.min(0.55 * end, Math.max(1.2, s.r * (0.02 + 0.2 * (1 - end / Math.max(end, long)))));
		foamHollow(s.r, tip, s.r + end - tip, tip * 0.97, spare);
		out[2] = spare.D; out[3] = tip; out[4] = spare.R; out[5] = spare.x; out[6] = spare.y;
	}
	return out;
}
/** Half the side of the upright square round the bubble that holds a neck from foamSide: up to
 * the seam, whose ends lie beside the way, or with `all` to the end of the other bubble. */
export function foamReach(side, all) {
	const [x, y, D, r, R, along, beside, seam] = side, ax = Math.abs(x), ay = Math.abs(y);
	if (!(R > 0)) return 0;
	if (all || seam > 9e3) return Math.max(ax, ay) * D + r;
	const wide = beside - Math.sqrt(Math.max(0, R * R - (seam - along) * (seam - along)));
	return Math.max(ax * seam + ay * wide, ay * seam + ax * wide);
}
/** How far the film of bubble s has swirled. It goes back and forth: in a neck two films merge,
 * and if each swirled on and on they would do so in stripes too fine to see. */
export function foamSwirl(s) { return 2 * Math.sin((s.way + 1.7 * s.i) / 2); }
/** Where the light on bubble s comes from: the moon or the sun at (x, y), in shares of the area,
 * and from above. And how strong the moon or sun is there: 0 if it is outside the area. */
export function foamLight(f, s, x, y, out) {
	const dx = x * f.W - s.x, dy = y * f.H - s.y, far = Math.hypot(dx, dy), soft = far + 0.25 * f.H,
		on = x >= 0 && x <= 1 && y >= 0 && y <= 1;
	const u = 0.95 * dx / soft, v = 0.95 * dy / soft - 0.62, l = Math.max(1e-6, Math.hypot(u, v));
	out[0] = u / l; out[1] = v / l; out[2] = on ? 1 / (1 + 0.8 * (far / f.H) * (far / f.H)) : 0;
	return out;
}
/** Droplet k of the torn skin, t seconds after it tore at (x, y), into `out`: its position from
 * the middle, its velocity and its size, all in radii of the bubble. Size 0: it is absent.
 * The edge of the hole runs over the bubble at constant speed, gathers the skin and throws it
 * off where it meets the rim: straight on, slowed by the air and pulled down. */
export function foamDrop(k, t, x, y, out) {
	const n = FOAM.drops, a = Math.PI * 2 * (k + 0.7 * jitter(k + 2)) / n, px = 0.93 * Math.cos(a), py = 0.93 * Math.sin(a);
	const ox = px - x, oy = py - y, far = Math.max(0.05, Math.hypot(ox, oy)), born = Math.min(1, far / 1.95) * FOAM.tear * 0.92,
		tau = t - born;
	out[4] = 0;
	if (tau < 0) return out;
	const fast = (1.5 + 2.4 * jitter(k + 13)) * (0.55 + 0.45 * far), held = 3.4, u = -Math.expm1(-held * tau) / held,
		v = Math.exp(-held * tau), pull = 2.6;
	const cx = (ox / far + 0.5 * px) / 1.3, cy = (oy / far + 0.5 * py) / 1.3;
	out[0] = px + cx * fast * u; out[1] = py + cy * fast * u + pull * tau * tau / 2;
	out[2] = cx * fast * v; out[3] = cy * fast * v + pull * tau;
	const life = FOAM.tearing - FOAM.tear * 0.92 - 0.2 * jitter(k + 31), big = 0.022 + 0.05 * Math.pow(jitter(k + 5), 2);
	out[4] = big * Math.min(1, tau / 0.03) * Math.sqrt(Math.max(0, 1 - tau / life));
	return out;
}

/** The box round these droplets of foamDrop and their tails: left, top, right, bottom. */
export function foamSpray(all) {
	const b = [0, 0, 0, 0];
	let any = false;
	for (const [x, y, u, v, r] of all) {
		if (!(r > 0)) continue;
		const fx = 0.21 * Math.abs(u) + 2.2 * r + 0.01, fy = 0.21 * Math.abs(v) + 2.2 * r + 0.01;
		if (!any) { b[0] = b[2] = x; b[1] = b[3] = y; any = true; }
		b[0] = Math.min(b[0], x - fx); b[1] = Math.min(b[1], y - fy); b[2] = Math.max(b[2], x + fx); b[3] = Math.max(b[3], y + fy);
	}
	return b;
}

// The slots stand for other bubbles now: put each where its number belongs.
function foamReseat(f) {
	const all = f.slots.slice();
	for (const s of all) f.slots[((s.i % FOAM.slots) + FOAM.slots) % FOAM.slots] = s;
}
/** Whether the whole strand is at rest. */
export function foamStill(f) {
	if (f.held || !still(f.at, f.v, Math.max(0, Math.min(Math.max(0, f.count - 1), f.goal)), 0.0004)) return false;
	if (f.out ? f.front < FOAM.seen + 1 : f.front > 0) return false;
	for (const [, m] of f.marks)
		if (m.clock < FOAM.tearing || !still(m.empty, m.ev, m.to, 0.003) || !still(m.size, m.sv, 1 + (FOAM.empty - 1) * m.to, 0.002))
			return false;
	for (const s of f.slots) {
		if (Math.abs(s.i - f.at) > FOAM.seen + 1 || s.i < 0 || s.i >= f.count) continue;
		if (!still(s.out, s.outv, f.out ? 1 : 0, 0.0015)) return false;
		if (!f.out) continue;
		if (s.neck.joined ? s.i < f.count - 1 && Math.abs(s.neck.hv) > 2 : s.neck.a > 0 || s.neck.b > 0) return false;
		if (!still(s.p, s.pv, f.at, 0.0005) || !still(s.dent, s.dentv, s.dentTo, 0.004)) return false;
		if (!still(s.ox, s.oxv, s.gx, 0.15) || !still(s.oy, s.oyv, s.gy, 0.15)) return false;
		if (
			!still(s.lx, s.lxv, 0, 0.0015) || !still(s.ly, s.lyv, 0, 0.0015) || !still(s.px, s.pxv, 0, 0.0015)
			|| !still(s.py, s.pyv, 0, 0.0015)
		) return false;
	}
	return true;
}
/** A hand takes the strand at (x, y). What is under it stays under it. */
export function foamHold(f, x, y) {
	const d = foamD(f, x - f.W / 2);
	f.held = true; f.v = 0; f.grip = f.at + d; f.holds = Math.round(f.grip); f.startY = y;
	f.pullY = 0;
}
/** The hand is at (x, y) and moves sideways at `pace` pixels a second. */
export function foamDrag(f, x, y, pace) {
	if (!f.held) return;
	const end = Math.max(0, f.count - 1), d = foamD(f, x - f.W / 2);
	f.at = between(f.grip - d, 0, end, 0.7);
	const by = foamX(f, d + 0.01) - foamX(f, d - 0.01);
	f.v = -pace * 0.02 / Math.max(1e-6, by);
	f.pullY = rubber(y - f.startY, FOAM.pull, 0.8);
}
/** Let go. Returns the place it goes on to. */
export function foamLetGo(f) {
	if (!f.held) return f.goal;
	f.held = false; f.pullY = 0;
	const end = f.at + glide(f.v, 0.3, 0.5);
	return f.goal = Math.max(0, Math.min(Math.max(0, f.count - 1), Math.round(end)));
}
/** Pressed at (x, y) with a strength of 0 to 1. Below 0 it leans towards that point instead. */
export function foamPoke(f, i, x, y, strength) {
	const s = foamAt(f, i);
	if (!s) return;
	if (strength !== 0) { const l = Math.max(s.r * 0.25, Math.hypot(x - s.x, y - s.y)); s.dx = (x - s.x) / l; s.dy = (y - s.y) / l; }
	s.dentTo = Math.max(-1, Math.min(1, strength));
	if (!f.held) f.holds = i;
}
/** Tear its skin at (x, y), in its radii from its middle. It closes again without its picture. */
export function foamBurst(f, i, x, y) {
	const m = f.marks.get(i) ?? { empty: 0, ev: 0, size: 1, sv: 0 };
	m.to = 1; m.clock = 0; m.x = x; m.y = y; m.torn = false;
	f.marks.set(i, m);
}
/** Bring its picture back. */
export function foamRefill(f, i) { const m = f.marks.get(i); if (m) { m.to = 0; m.clock = FOAM.tearing; } }

// The wallpaper's ripple: the water of SPLASH on the whole screen. Summing 64 rings for
// every pixel would be too slow, so each computes which waves have just reached it: after t
// seconds, at distance r, those whose group velocity ω'(k) is r/t. This water has a minimum
// group velocity, so the middle is calm; farther out there are two such waves, a long one
// driven by gravity and a short one driven by surface tension. The new picture appears
// behind the strongest waves, and the shortest run ahead of it over the old one. Ripple
// chooses the unit of length so that the new picture reaches the far corner as `part`
// reaches 1.
export const RIPPLE = { seconds: 1.66, newton: 5, caustic: 0.008 };

const omega = k => Math.sqrt(SPLASH.gravity * k + SPLASH.tension * k * k * k);
/** How fast a wave of wavenumber k carries its energy, and how that changes with k. */
export function groupVelocity(k) { return (SPLASH.gravity + 3 * SPLASH.tension * k * k) / (2 * omega(k)); }
export function groupBend(k) {
	const w = omega(k), c = SPLASH.gravity + 3 * SPLASH.tension * k * k;
	return 3 * SPLASH.tension * k / w - c * c / (4 * w * w * w);
}
/** The wavenumber with the lowest group velocity. Nothing travels slower, so the middle is calm. */
export const CALM = (() => {
	let lo = 0.1, hi = 1000;
	for (let i = 0; i < 60; i++) { const m = Math.sqrt(lo * hi); if (groupBend(m) < 0) lo = m; else hi = m; }
	return Math.sqrt(lo * hi);
})();
/** Where the ripples are strongest: the slope weighs each wave by k³e^(−k²s²). */
export const STRONGEST = Math.sqrt(1.5) / SPLASH.sharpness;
/** The wavenumber whose group velocity is v. kind: -1 for the long wave, 1 for the short one. */
export function waveAt(v, kind) {
	const g = SPLASH.gravity, s = SPLASH.tension;
	const edge = k => kind < 0 ? Math.min(Math.max(k, 1e-3), CALM * 0.999) : Math.max(k, CALM * 1.001);
	let k = edge(kind < 0 ? g / (4 * v * v) : 4 * v * v / (9 * s));
	for (let i = 0; i < RIPPLE.newton; i++) k = edge(k - (groupVelocity(k) - v) / groupBend(k));
	return k;
}
/** The slope of the surface at distance r, t seconds after the drop. */
export function rippleSlope(r, t) {
	if (!(t > 0) || !(r > 0)) return 0;
	const v = r / t;
	if (v <= groupVelocity(CALM)) return 0;
	let sum = 0;
	for (const kind of [-1, 1]) {
		const k = waveAt(v, kind);
		if (k < SPLASH.kmin || k > SPLASH.kmax) continue;
		const bend = groupBend(k), a = Math.exp(-k * k * SPLASH.sharpness * SPLASH.sharpness) * k / 40;
		const amp = a * k / Math.sqrt(k * r * t * Math.max(Math.abs(bend), RIPPLE.caustic)) * Math.exp(-2 * SPLASH.viscosity * k * k * t);
		sum -= k * amp * Math.sin(k * r - omega(k) * t - Math.sign(bend) * Math.PI / 4);
	}
	return sum;
}
