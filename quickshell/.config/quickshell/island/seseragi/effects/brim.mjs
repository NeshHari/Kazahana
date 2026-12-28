// The sums behind Brim, without Qt: a thick liquid lies in a pill as far as a song has come, and
// the song's sound runs over its surface. The sound comes in at its front, where the song is
// now, and what was heard before moves away from there, wider and lower the longer ago it was. So
// the surface is the last seconds of the song.
import { step as spring } from "../water.mjs";
import { heard } from "./uneri.mjs";

export const SPOTS = 32;
export const BRIM = {
	rate: 16,        // how many spots it moves on in a second
	gain: 7,         // how much a sound that stands out lifts it
	thick: 0.07,     // how much a spot gives to those beside it on the way to the next
	runs: [0.62, 0.012], // to another place in the song: seconds, and how far past it
	drains: [0.24, 0],
	fills: [0.62, 0.05],
	leap: 0.03,      // a step in the song that is seen as one, as a share of it
};

/** One with nothing in it. */
export function brim() {
	return {
		// What is heard now, and before, the newest first; `phase`: how much of the way to the next spot is behind them.
		past: new Array(SPOTS - 1).fill(0), phase: 0, now: 0, goal: 0, usual: 0,
		// Where its front is and should be, 0 to 1, how fast it goes, and how full it is.
		at: 0, aim: 0, speed: 0, high: 0, rise: 0,
		// 1 drains for another song, 0 is full or fills.
		drains: false, runs: false,
	};
}

/** Takes a line of `watari hear`. False for one that is not complete or has nothing in it. */
export function hear(b, line) {
	const all = heard(line);
	if (!all) return false;
	const mean = (from, to) => { let s = 0; for (let i = from; i < to; i++) s += all[3 + i]; return s / (to - from) / 999; };
	const loud = 0.5 * mean(0, 8) + 0.32 * mean(8, 20) + 0.18 * mean(20, 32);
	if (loud <= 0) { hush(b); return false; }
	// Against what is usual in this passage: a loud song would else stand high and still.
	if (b.usual === 0) b.usual = loud;
	b.usual += (loud - b.usual) * 0.014;
	b.goal = Math.tanh(BRIM.gain * (loud - b.usual));
	return true;
}
/** Nothing is heard any more. */
export function hush(b) { b.goal = 0; b.usual = 0; }

/** The place in the song, 0 to 1. True if it is so far from here that it should be seen to flow there. */
export function place(b, aim, still = false) {
	b.aim = Math.max(0, Math.min(1, aim));
	if (still) { b.at = b.aim; b.speed = 0; b.runs = false; if (!b.drains) return false; }
	if (Math.abs(b.aim - b.at) >= BRIM.leap) b.runs = true;
	return b.runs || b.drains || b.high < 1;
}
/** Another song: it runs out, and comes in anew. */
export function pour(b) { if (b.high > 0.02) b.drains = true; else { b.at = 0; b.speed = 0; } }

/** Everything where it belongs at once, and flat. */
export function flat(b) {
	b.past.fill(0); b.phase = b.now = b.goal = b.usual = b.speed = b.rise = 0;
	b.at = b.aim; b.high = 1; b.drains = b.runs = false;
}

const toward = (from, to, rate, dt) => to + (from - to) * Math.exp(-rate * dt);

/** dt seconds on, with a song that goes on by `pace` a second. False once all of it lies still. */
export function step(b, dt, pace = 0) {
	const all = dt > 0 ? Math.min(dt, 5) : 0, n = Math.max(1, Math.ceil(all * 30 - 0.01));
	for (let k = 0; k < n; k++) part(b, all / n, pace);
	if (moves(b)) return true;
	if (b.goal === 0) { b.past.fill(0); b.now = 0; }
	return false;
}
/** Whether it flows, or its surface is not flat yet. */
export function moves(b) { return flows(b) || b.goal !== 0 || Math.abs(b.now) > 0.012 || b.past.some(p => Math.abs(p) > 0.012); }
/** Whether it goes to another place or fills: that is drawn as often as the screen can. */
export function flows(b) { return b.runs || b.drains || b.high !== 1; }

const out = [0, 0];
function part(b, dt, pace) {
	b.now = toward(b.now, b.goal, b.goal > b.now ? 17 : 11, dt);
	b.phase += dt * BRIM.rate;
	while (b.phase >= 1) {
		b.phase -= 1;
		b.past.pop(); b.past.unshift(b.now);
		// Thick, it evens itself out on the way.
		let had = b.past[0];
		for (let i = 1; i < b.past.length - 1; i++) {
			const own = b.past[i];
			b.past[i] = own + BRIM.thick * (had - 2 * own + b.past[i + 1]);
			had = own;
		}
	}
	// Without a sound it lies flat within two seconds.
	if (b.goal === 0) for (let i = 0; i < b.past.length; i++) b.past[i] *= Math.exp(-2.4 * dt);

	spring(b.high, b.rise, b.drains ? 0 : 1, ...(b.drains ? BRIM.drains : BRIM.fills), dt, out);
	[b.high, b.rise] = out;
	if (b.drains && b.high < 0.03) { b.drains = false; b.high = b.rise = 0; b.at = 0; b.speed = 0; b.runs = true; }
	if (!b.drains && Math.abs(b.high - 1) < 0.004 && Math.abs(b.rise) < 0.02) { b.high = 1; b.rise = 0; }

	b.aim = Math.min(1, b.aim + pace * dt);
	if (b.drains) return;
	if (b.runs) {
		spring(b.at, b.speed, b.aim, ...BRIM.runs, dt, out);
		[b.at, b.speed] = out;
		if (Math.abs(b.at - b.aim) < 0.0015 && Math.abs(b.speed) < 0.01) { b.runs = false; b.speed = 0; }
	} else b.at = toward(b.at, b.aim, 2.5, dt);
}
