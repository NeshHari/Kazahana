import test from "node:test";
import assert from "node:assert/strict";
import * as W from "../water.mjs";

// The strand of bubbles, without a screen.
const F = W.FOAM, L = 200, S = 54;
const make = (count, place = 0, { out = true, there = true, pill = [540, 8, 200, 34] } = {}) => {
	const f = W.foam();
	f.count = count; f.goal = place; f.out = out && there;
	W.foamIn(f, 1280, 800, L, S, ...pill);
	W.foamThere(f);
	f.out = out;
	return f;
};
// It is at a place, give or take an invisible distance; Foam then sets it there.
const there = (f, at) => assert.ok(Math.abs(f.at - at) < 0.001, `${f.at} is not ${at}`);
// Lets it run until it is still: how long that took. `each` sees every step.
const rest = (f, each = () => {}, dt = 1 / 60, most = 6) => {
	let t = 0;
	while (!W.foamStill(f)) { W.foamStep(f, dt); t += dt; each(t); assert.ok(t < most, `not still after ${most} s`); }
	return t;
};
const sound = f => {
	for (const s of f.slots)
		for (const k of ["x", "y", "r", "lx", "ly", "px", "py", "dent", "way"])
			assert.ok(Number.isFinite(s[k]), `${k} of ${s.i} is ${s[k]}`);
};
const seen = f => Array.from({ length: Math.max(0, f.till - f.from + 1) }, (_, k) => W.foamAt(f, f.from + k));
// Where all of it is, to compare two of them.
const where = f => seen(f).map(s => [s.i, s.x, s.y, s.r]);
const apart = (a, b) => {
	assert.equal(a.length, b.length);
	return Math.max(0, ...a.flatMap((x, i) => x.map((v, k) => Math.abs(v - b[i][k]))));
};

test("what one loses on the way the next one gains", () => {
	const f = make(9, 4), all = d => W.foamRadius(f, d) ** 2 + W.foamRadius(f, 1 - d) ** 2;
	for (let d = 0; d <= 1; d += 0.05) assert.ok(Math.abs(all(d) / all(0) - 1) < 1e-9);
	for (let d = 0; d < 5; d += 0.01) {
		assert.ok(W.foamRadius(f, d + 0.01) <= W.foamRadius(f, d) + 1e-9);
		assert.ok(W.foamX(f, d + 0.01) > W.foamX(f, d));
	}
	for (const d of [-2.3, -0.4, 0, 0.7, 3.6]) assert.ok(Math.abs(W.foamD(f, W.foamX(f, d)) - d) < 1e-3, "the way back");
});

test("at rest none touches another, no neck is left, and the last step was no leap", () => {
	for (const [W_, H] of [[1280, 800], [1920, 1080], [2560, 1440], [1024, 768], [800, 1200]]) {
		const f = make(9, 4, { there: false });
		W.foamIn(f, W_, H, H / 4, 0.0675 * H, W_ / 2 - 100, 8, 200, 34);
		rest(f);
		const was = where(f), row = seen(f);
		assert.ok(row.length >= 3 && row.length <= 7);
		for (let k = 1; k < row.length; k++)
			assert.ok(Math.hypot(row[k].x - row[k - 1].x, row[k].y - row[k - 1].y) > row[k].r + row[k - 1].r + 2);
		for (const s of f.slots) assert.ok(!s.neck.joined);
		W.foamThere(f);
		assert.ok(apart(was, where(f)) < 0.6, `${apart(was, where(f))}`);
	}
});

test("the row hangs where it is told to", () => {
	const f = make(9, 4), y = W.foamAt(f, 4).y, by = W.foamAt(f, 6).y - y;
	assert.ok(Math.abs(y - F.middle * 800) < 1e-6);
	f.middle = 0.4; W.foamThere(f);
	assert.ok(Math.abs(W.foamAt(f, 4).y - 320) < 1e-6 && Math.abs(W.foamAt(f, 6).y - 320 - by) < 1e-6);
});

test("still is still: a step at rest changes nothing", () => {
	const f = make(9, 4), was = JSON.stringify(where(f));
	assert.ok(W.foamStill(f));
	W.foamStep(f, 0); assert.equal(JSON.stringify(where(f)), was);
	for (let k = 0; k < 60; k++) W.foamStep(f, 1 / 60);
	assert.equal(JSON.stringify(where(f)), was);
});

test("a step to the next: they run together, part again, and it is over in time", () => {
	const f = make(9, 3); f.goal = 4;
	let joined = 0, parted = 0, had = false, widest = 0;
	const t = rest(f, () => {
		sound(f);
		const n = W.foamAt(f, 3).neck;
		if (n.joined && !had) joined++;
		if (!n.joined && had) parted++;
		had = n.joined;
		if (had) widest = Math.max(widest, n.y - n.R);
	});
	assert.equal(joined, 1); assert.equal(parted, 1);
	assert.ok(widest > 0.3 * S, `a neck of ${widest}`);
	assert.ok(t < 1.6, `${t} s`);
	there(f, 4);
});

test("turned round halfway it keeps its speed, and nothing leaps", () => {
	const f = make(9, 3); f.goal = 4;
	for (let k = 0; k < 9; k++) W.foamStep(f, 1 / 60);
	const v = f.v, at = f.at;
	assert.ok(v > 1 && at > 3.05 && at < 3.95);
	f.goal = 3;
	W.foamStep(f, 1e-4);
	assert.ok(Math.abs(f.v - v) < 0.1 * v, `${v} → ${f.v}`);
	let had = seen(f).map(s => [s.i, s.x, s.y, s.r]);
	rest(f, () => {
		for (const [i, x, y, r] of had) {
			const s = W.foamAt(f, i);
			if (s) assert.ok(Math.hypot(s.x - x, s.y - y) < 0.5 * L && Math.abs(s.r - r) < 0.3 * L);
		}
		had = where(f);
	});
	there(f, 3);
});

test("a hand: what is under it stays under it, and thrown it goes on to a whole one in the row", () => {
	const drag = (count, place, by, steps = 12) => {
		const f = make(count, place); W.foamHold(f, 640, 368);
		for (let k = 1; k <= steps; k++) { W.foamDrag(f, 640 + by * k, 368, by * 60); W.foamStep(f, 1 / 60); sound(f); }
		return f;
	};
	const slow = drag(9, 4, -2, 30);
	assert.ok(Math.abs(W.foamX(slow, 4 - slow.at) + 60) < 1, "it is where the hand is");
	for (const [count, place, by] of [[9, 4, -30], [9, 4, 30], [9, 0, 40], [9, 8, -40], [2, 0, -60], [1, 0, 50], [300, 150, -90]]) {
		const f = drag(count, place, by), to = W.foamLetGo(f);
		assert.ok(Number.isInteger(to) && to >= 0 && to < count, `${to} of ${count}`);
		if (place > 0 && place < count - 1) assert.equal(Math.sign(to - place), -Math.sign(by));
		rest(f); there(f, to);
	}
	const far = drag(9, 4, -8), farther = drag(9, 4, -45);
	assert.ok(W.foamLetGo(farther) >= W.foamLetGo(far), "harder is farther");
});

test("any number of them, and a row that changes under them", () => {
	for (const n of [0, 1, 2, 3, 7, 300]) for (const place of new Set([0, n >> 1, Math.max(0, n - 1)])) {
		const f = make(n, place, { there: false });
		rest(f, () => sound(f));
		assert.ok(f.till - f.from + 1 <= Math.min(n, 7) && f.till - f.from + 1 >= Math.min(n, 1));
		for (const s of seen(f)) assert.ok(s.i >= 0 && s.i < n);
		f.out = false; rest(f, () => sound(f)); assert.ok(f.till < f.from, "all gone");
	}
	const f = make(9, 8); f.count = 2; f.goal = 1; rest(f, () => sound(f)); there(f, 1); assert.equal(f.till, 1);
	f.count = 0; rest(f, () => sound(f)); assert.ok(f.till < f.from);
	const long = make(300, 4);
	long.goal = 290;
	const t = rest(long, () => { sound(long); assert.ok(seen(long).length >= 1); });
	assert.ok(t < 2.5, `${t} s for 286`);
});

test("out of the pill and back, turned round on the way", () => {
	for (const pill of [[540, 8, 200, 34], [6, 300, 34, 200], [1240, 300, 34, 200], [540, 760, 200, 34]]) {
		const f = make(9, 4, { there: false, pill });
		const mid = W.foamAt(f, 4), cx = pill[0] + pill[2] / 2, cy = pill[1] + pill[3] / 2;
		W.foamStep(f, 1 / 60);
		assert.ok(Math.abs(mid.x - cx) <= pill[2] && Math.abs(mid.y - cy) <= pill[3], "it begins in the pill");
		for (let k = 0; k < 14; k++) W.foamStep(f, 1 / 60);
		const t = mid.there; assert.ok(t > 0.1 && t < 0.98, `${t}`);
		f.out = false; W.foamStep(f, 1e-4); assert.ok(Math.abs(mid.there - t) < 0.01);
		rest(f, () => sound(f)); assert.ok(f.till < f.from);
		f.out = true; assert.ok(rest(f, () => sound(f)) < 2.2);
	}
});

test("the first one looks out of the pill with the first picture", () => {
	for (const pill of [[540, 8, 200, 34], [8, 300, 34, 200]]) {
		const f = make(9, 4, { there: false, pill }), [x, y, w, h] = pill;
		W.foamStep(f, 1 / 60);
		const s = W.foamAt(f, 4), out = Math.max(x - s.x + s.r, s.x + s.r - x - w, y - s.y + s.r, s.y + s.r - y - h);
		assert.ok(out > 3 && out < 34, `it is ${out} out`);
		assert.ok(seen(f).filter(o => o.i !== 4).every(o => o.there < 0.05), "the others come after it");
	}
});

test("less motion: everything is simply there", () => {
	const f = make(9, 2); f.goal = 6; W.foamPoke(f, 6, 700, 300, 1); W.foamThere(f);
	assert.ok(W.foamStill(f)); assert.equal(f.at, 6); assert.ok(W.foamAt(f, 6).r === W.foamRadius(f, 0));
	W.foamBurst(f, 6, 0.2, 0.1); W.foamThere(f);
	assert.ok(W.foamStill(f));
	assert.equal(W.foamAt(f, 6).empty, 1);
	assert.equal(W.foamAt(f, 6).tear, -1);
	assert.ok(Math.abs(W.foamAt(f, 6).r - F.empty * L) < 1e-6);
	W.foamRefill(f, 6); W.foamThere(f); assert.equal(W.foamAt(f, 6).empty, 0); assert.equal(W.foamAt(f, 6).r, L);
	f.out = false; W.foamThere(f); assert.ok(W.foamStill(f) && f.till < f.from);
});

test("30, 60 and 144 pictures a second show the same", () => {
	const at = (hz, t) => {
		const f = make(9, 3);
		f.goal = 5;
		for (let k = 0; k < Math.round(t * hz); k++) W.foamStep(f, 1 / hz);
		return f;
	};
	for (const t of [0.1, 0.2, 0.5]) {
		const f = at(60, t);
		for (const hz of [30, 120])
			assert.ok(apart(where(f), where(at(hz, t))) < 0.06 * L, `${hz} Hz at ${t} s: ${apart(where(f), where(at(hz, t)))}`);
	}
	const f = make(9, 3); f.goal = 5; W.foamStep(f, 1.5); sound(f);
});

test("the hollow touches both balls and is as thick as was asked", () => {
	const o = {};
	for (const [a, b] of [[200, 200], [200, 54], [60, 180], [50, 3]]) for (const gap of [-0.1, 0, 0.1, 0.3]) {
		const least = Math.min(a, b), D = a + b + gap * least, A = (D * D + a * a - b * b) / (2 * D),
			chord = Math.sqrt(Math.max(0, a * a - A * A));
		for (const h of [0.2, 0.5, 0.66].map(k => Math.max(k * least, chord * 1.22))) {
			W.foamHollow(a, b, D, h, o);
			if (o.R <= 0.5 || o.R >= 40 * Math.max(a, b)) continue;
			assert.ok(
				Math.abs(Math.hypot(o.x, o.y) - a - o.R) < 0.02 && Math.abs(Math.hypot(D - o.x, o.y) - b - o.R) < 0.02,
				`${a} ${b} ${gap} ${h}`
			);
			assert.ok(Math.abs(o.y - o.R - h) < 1e-9);
		}
	}
});

test("both halves of a neck tell the same, and a torn end stands out of its bubble to the last", () => {
	const f = make(9, 3), a = [], b = [], ends = []; f.goal = 4;
	rest(f, () => {
		const s = W.foamAt(f, 3), o = W.foamAt(f, 4);
		if (!s || !o) return;
		W.foamSide(f, s, 1, a); W.foamSide(f, o, -1, b);
		for (const v of [...a, ...b]) assert.ok(Number.isFinite(v));
		if (s.neck.joined) {
			assert.ok(Math.abs(a[0] + b[0]) < 1e-9 && Math.abs(a[4] - b[4]) < 1e-9 && Math.abs(a[6] - b[6]) < 1e-9);
			assert.ok(Math.abs(a[5] + b[5] - a[2]) < 1e-6 && Math.abs(a[7] + b[7] - a[2]) < 1e-6);
			assert.ok(a[7] > 0 && a[7] < a[2], "the seam is between them");
		} else if (a[4] > 0) { ends.push(a[2] + a[3] - s.r); assert.ok(a[2] >= s.r, "its ball is outside"); assert.ok(a[4] > 0.5 || a[3] < 1, "a hollow, not an edge"); }
	});
	assert.ok(ends.length > 1 && ends.at(-1) < ends[0]);
});

test("the neck between two that change places is thick for a while, thins and tears by itself", () => {
	for (const [from, to] of [[3, 4], [4, 3]]) {
		const f = make(9, from), a = [], dt = 1 / 120; let thick = 0, joined = 0, last = 0, t = 0; f.goal = to;
		rest(f, () => {
			t += dt; const s = W.foamAt(f, 3), o = W.foamAt(f, 4); W.foamSide(f, s, 1, a);
			if (!s.neck.joined) return;
			joined += dt; last = t; if (a[6] - a[4] > 0.35 * Math.min(s.r, o.r)) thick += dt;
		}, dt);
		assert.ok(thick > 0.3, `thick for ${thick} s`); assert.ok(joined > 0.45 && last < 0.9, `one for ${joined} s, torn at ${last} s`);
		assert.ok(!W.foamAt(f, 3).neck.joined);
	}
});

test("the light comes from above and leans to the moon, more the nearer it is", () => {
	const f = make(9, 4), by = (i, x, y) => W.foamLight(f, W.foamAt(f, i), x, y, [0, 0, 0]);
	for (const i of [3, 4, 5]) for (const [x, y] of [[0.3, 0.1], [0.9, 0.9], [0.34, -0.5], [W.foamAt(f, i).x / f.W, W.foamAt(f, i).y / f.H]]) {
		const l = by(i, x, y);
		assert.ok(l.every(Number.isFinite));
		assert.ok(Math.abs(Math.hypot(l[0], l[1]) - 1) < 1e-9);
		assert.ok(l[2] >= 0 && l[2] <= 1);
	}
	assert.equal(by(4, 0.34, -0.5)[2], 0, "none on the wall"); assert.ok(by(4, 0.34, -0.5)[1] < -0.8, "from above");
	assert.ok(by(3, 0.05, 0.3)[2] > by(5, 0.05, 0.3)[2]); assert.ok(by(4, 0, 0.3)[0] < 0 && by(4, 1, 0.3)[0] > 0);
	assert.notDeepEqual(by(3, 0.5, 0.1), by(5, 0.5, 0.1), "each a little different");
});

test("a key held through hundreds: all that is on the screen is drawn, seven at most", () => {
	for (const [w, h] of [[1920, 1080], [1280, 800], [3440, 1440], [1080, 1920]]) for (const every of [1 / 30, 1 / 6]) {
		const f = W.foam(), large = Math.min(0.29 * h, 0.28 * w); f.count = 300; f.goal = 20; f.out = true;
		W.foamIn(f, w, h, large, 0.28 * large, w / 2 - 100, 8, 200, 34); W.foamThere(f);
		for (let t = 0, next = 0; t < 2.5; t += 1 / 60) {
			if (t > next && t < 2) { f.goal++; next += every; }
			W.foamStep(f, 1 / 60); sound(f); assert.ok(f.till - f.from < 7);
			for (const s of f.slots)
				if (s.i >= 0 && s.i < f.count && s.x + s.r > 0 && s.x - s.r < w)
					assert.ok(s.i >= f.from && s.i <= f.till, `${s.i} is at ${s.x}, and not drawn`);
		}
	}
});

test("the film swirls to and fro, however far it has come, and another area is no way", () => {
	const f = make(300, 20), s = W.foamAt(f, 20), way = s.way;
	for (const far of [0, 3, 400, 1e6]) { s.way = far; assert.ok(Math.abs(W.foamSwirl(s)) <= 2); }
	s.way = way; W.foamIn(f, 2560, 1440, 2 * L, 2 * S, 1180, 8, 200, 34); W.foamStep(f, 1 / 60);
	assert.ok(s.way - way < 0.1, `it went ${s.way - way}`);
});

test("the square a bubble is drawn in holds its half of the neck, however it leans", () => {
	const f = make(9, 3), side = []; f.goal = 5; let leant = 0;
	rest(f, () => { for (let i = f.from; i <= f.till; i++) for (const to of [-1, 1]) {
		const s = W.foamAt(f, i);
		W.foamSide(f, s, to, side);
		const [x, y, D, r, R, along, beside, seam] = side, far = Math.max(1.32 * s.r, W.foamReach(side, false));
		if (!(R > 0) || seam > 9e3) continue;
		for (let k = 0; k <= 10; k++) {
			const touch = s.r * along / Math.hypot(along, beside), at = touch + (seam - touch) * k / 10,
				wide = beside - Math.sqrt(R * R - (at - along) ** 2);
			for (const e of [-wide, wide]) assert.ok(Math.max(Math.abs(at * x - e * y), Math.abs(at * y + e * x)) <= far + 1, `${i} ${to}`);
		}
		if (Math.abs(y) > 0.1) leant++;
	} });
	assert.ok(leant > 5, "some lean");
});

test("torn open: a hole, then a small clear one closes; filled again it is as it was", () => {
	const f = make(5, 2), s = W.foamAt(f, 2); W.foamBurst(f, 2, -0.3, -0.2);
	W.foamStep(f, F.tear / 2);
	assert.ok(s.tear > 0 && s.tear < F.tear);
	assert.equal(s.tearX, -0.3);
	assert.ok(s.empty < 0.5 && s.r > 0.9 * L);
	W.foamStep(f, F.tear); assert.ok(s.r < 0.7 * L && s.empty > 0.9);
	rest(f); assert.equal(s.tear, -1); assert.ok(Math.abs(s.r - F.empty * L) < 1); assert.ok(s.empty > 0.99);
	W.foamRefill(f, 2); W.foamStep(f, 0.03); W.foamBurst(f, 2, 0, 0); W.foamStep(f, 0.03); sound(f);
	W.foamRefill(f, 2);
	rest(f, () => sound(f));
	assert.ok(s.empty < 0.01 && Math.abs(s.r - L) < 1);
	W.foamThere(f);
	assert.equal(f.marks.size, 0);
});

test("the droplets start at the hole's edge, fly on, fall and are gone", () => {
	for (const [x, y] of [[0, 0], [-0.4, 0.3], [0.9, 0]]) for (let k = 0; k < F.drops; k++) {
		const o = [], first = []; let was = null, there = 0;
		for (let t = 0; t <= F.tearing + 0.01; t += 1 / 120) {
			W.foamDrop(k, t, x, y, o);
			if (o[4] > 0) {
				there++;
				if (!was) {
					first.push(...o);
					assert.ok(Math.hypot(o[0], o[1]) < 1.2);
				} else assert.ok(Math.hypot(o[0] - was[0], o[1] - was[1]) < 0.12);
				was = [...o];
			}
		}
		assert.ok(there > 20); assert.equal(o[4], 0, "gone");
		assert.ok(was[3] > first[3] || first[3] > 0.3, "it falls");
	}
});

test("pressed it dents, leaned on it follows, and let alone it is round again", () => {
	const f = make(5, 2), s = W.foamAt(f, 2), x = s.x;
	W.foamPoke(f, 2, x + 100, s.y, 1); rest(f); assert.ok(s.dent > 0.99 && s.dx > 0.9);
	W.foamPoke(f, 2, x + 100, s.y, -1);
	rest(f);
	assert.ok(s.x > x + 3 && s.x < x + 0.2 * L);
	assert.ok(W.foamAt(f, 3).ox > 0, "the next one is drawn along");
	W.foamPoke(f, 2, 0, 0, 0); rest(f); assert.ok(Math.abs(s.dent) < 0.01 && Math.abs(s.x - x) < 0.6);
});

test("one that is painted on the wall stands in its place from the first step, and the others come out", () => {
	const f = make(9, 2, { there: false }), to = make(9, 2);
	f.stands = 2;
	rest(f, () => {
		const s = W.foamAt(f, 2);
		assert.equal(s.there, 1);
		if (!f.slots.some(o => o.neck.joined || o.neck.a > 0 || o.neck.b > 0) && Math.abs(s.ox) + Math.abs(s.oy) < 0.01)
			assert.deepEqual([s.x, s.y, s.r].map(Math.round), [W.foamAt(to, 2).x, W.foamAt(to, 2).y, W.foamAt(to, 2).r].map(Math.round));
	});
	assert.ok(apart(where(f), where(to)) < 0.5);
	f.out = false; rest(f); assert.ok(f.till < f.from, "it goes back with the others");
});
