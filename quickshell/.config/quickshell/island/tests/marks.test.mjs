import test from "node:test";
import assert from "node:assert/strict";
import * as Marks from "../shot/marks.mjs";

const near = (a, b, off = 0.001) => assert.ok(Math.abs(a - b) <= off, `${a} is not ${b}`);

test("undo and redo end where they began, and one drag is one step", () => {
	let now = { marks: [] }, past = [], undone = [], last = "";
	const seen = [now];
	for (let i = 0; i < 5; i++) { past = Marks.step(past, now, "", last); now = { marks: [...now.marks, { id: i }] }; seen.push(now); }
	for (let i = 4; i >= 0; i--) { const to = Marks.back(now, past, undone); ({ now, past, undone } = to); assert.equal(now, seen[i]); }
	assert.equal(Marks.back(now, past, undone), null);
	for (let i = 1; i <= 5; i++) { ({ now, past, undone } = Marks.forth(now, past, undone)); assert.equal(now, seen[i]); }
	assert.equal(Marks.forth(now, past, undone), null);
	assert.equal(Marks.step([1], 2, "move 3", "move 3").length, 1);
	assert.equal(Marks.step([1], 2, "move 4", "move 3").length, 2);
	assert.equal(Marks.step(Array(Marks.DEEP).fill(0), 1, "", "").length, Marks.DEEP);
});
test("a change makes a new list, and only that mark is another", () => {
	const old = [{ id: 1, x: 1 }, { id: 2, x: 2 }], now = Marks.changed(old, 2, { x: 9 });
	assert.deepEqual(now, [{ id: 1, x: 1 }, { id: 2, x: 9 }]);
	assert.equal(old[1].x, 2);
	assert.equal(now[0], old[0]);
	assert.deepEqual(Marks.without(old, 1), [{ id: 2, x: 2 }]);
	assert.equal(Marks.fresh(old), 3);
});
test("above and below, past those of another layer", () => {
	const layer = m => m.l, ids = l => l.map(m => m.id).join("");
	const all = [{ id: 1, l: 1 }, { id: 2, l: 0 }, { id: 3, l: 1 }];
	assert.equal(ids(Marks.lifted(all, 1, 1, layer)), "231");
	assert.equal(ids(Marks.lifted(all, 3, -1, layer)), "312");
	assert.equal(Marks.lifted(all, 3, 1, layer), all);
	assert.equal(Marks.lifted(all, 2, 1, layer), all);
});
test("Tab begins with the last one and goes round, both ways", () => {
	const all = [{ id: 4 }, { id: 5 }, { id: 9 }];
	assert.equal(Marks.next(all, 0, 0, 1), 9);
	assert.equal(Marks.next(all, 0, 5, 1), 5);
	assert.equal(Marks.next(all, 9, 5, 1), 4);
	assert.equal(Marks.next(all, 4, 5, -1), 9);
	assert.equal(Marks.next([], 0, 0, 1), 0);
});
test("numbers count on by themselves and leave no gap", () => {
	const n = (id, style = "numbers") => ({ id, kind: "number", style });
	assert.deepEqual(Marks.numbers([n(1), { id: 2, kind: "box" }, n(5), n(3)]), { 1: "1", 3: "2", 5: "3" });
	assert.deepEqual(Marks.numbers([n(1, "letters"), n(2), n(4, "letters")]), { 1: "A", 2: "1", 4: "B" });
	assert.deepEqual([1, 26, 27, 52, 53, 703].map(Marks.letter), ["A", "Z", "AA", "AZ", "BA", "AAA"]);
});
test("a box is pulled and what lies across stays, turned or not", () => {
	const b = { x: 100, y: 100, w: 80, h: 40 };
	for (const deg of [0, 30, 90, -135]) for (const side in Marks.SIDES) for (const square of [false, true]) {
		const [sx, sy] = Marks.SIDES[side], c = Marks.centre(b);
		const across = Marks.turned({ x: b.x + b.w * (1 - sx), y: b.y + b.h * (1 - sy) }, c, deg);
		const to = Marks.stretched(
			b, side, Marks.turned({ x: b.x + b.w * sx + 30 * (sx * 2 - 1), y: b.y + b.h * sy + 20 * (sy * 2 - 1) }, c, deg), deg, square
		);
		const c2 = Marks.centre(to), stays = Marks.turned({ x: to.x + to.w * (1 - sx), y: to.y + to.h * (1 - sy) }, c2, deg);
		near(stays.x, across.x); near(stays.y, across.y);
		if (!square) { near(to.w, 80 + (sx === 0.5 ? 0 : 30)); near(to.h, 40 + (sy === 0.5 ? 0 : 20)); }
		else if (sx !== 0.5 && sy !== 0.5) near(to.w, to.h);
	}
	// Pulled past the opposite side: the width stays positive.
	const over = Marks.stretched(b, "e", { x: 60, y: 120 }, 0, false);
	assert.deepEqual(over, { x: 60, y: 100, w: 40, h: 40 });
});
test("Shift: square, and straight", () => {
	assert.deepEqual(Marks.squared(-30, 10), { w: -30, h: 30 });
	assert.deepEqual(Marks.straight(100, 7), { w: 100, h: 0 });
	const d = Marks.straight(-50, 48);
	near(d.w, -49); near(d.h, 49);
	near(Marks.angle({ x: 0, y: 0 }, { x: 10, y: 0 }), 90);
	assert.equal(Marks.angle({ x: 0, y: 0 }, { x: 10, y: -9 }, true), 45);
});
test("what is hit: the line, the inside, or nothing", () => {
	const b = { x: 0, y: 0, w: 100, h: 60 };
	assert.equal(Marks.onBox({ x: 1, y: 30 }, b, 6), "line");
	assert.equal(Marks.onBox({ x: 50, y: 30 }, b, 6), "inside");
	assert.equal(Marks.onBox({ x: -9, y: 30 }, b, 6), "");
	assert.equal(Marks.onBox({ x: 2, y: 2 }, b, 6, true), "");
	assert.equal(Marks.onBox({ x: 50, y: 1 }, b, 6, true), "line");
	near(Marks.onBent({ x: 50, y: 20 }, { x: 0, y: 0 }, { x: 100, y: 0 }, { x: 0, y: 20 }), 0, 0.2);
	near(Marks.onBent({ x: 50, y: 0 }, { x: 0, y: 0 }, { x: 100, y: 0 }, { x: 0, y: 0 }), 0);
});
test("snapping takes the nearest within reach", () => {
	assert.deepEqual(Marks.nearest([10, 50], [13, 52], 6), { by: 2, at: 52 });
	assert.equal(Marks.nearest([10], [30], 6), null);
	const t = Marks.targets(
		{ x: 0, y: 0, w: 10, h: 10 }, { down: [[40, 0, 50], [70, 500, 600]], across: [] }, [{ x: 5, y: 5, w: 10, h: 10 }],
		{ x: 0, y: 0, width: 100, height: 100 }
	);
	assert.ok(t.xs.includes(40) && !t.xs.includes(70) && t.xs.includes(15) && t.ys.includes(50));
});
test("the marker lies on lines of text, as text is chosen", () => {
	const lines = [[100, 10, 300, 14], [100, 30, 300, 14], [100, 50, 200, 14], [500, 30, 90, 14]];
	assert.deepEqual(Marks.bands(lines, { x: 150, y: 17 }, { x: 220, y: 20 }, 20), [[150, 8, 70, 18]]);
	assert.deepEqual(Marks.bands(lines, { x: 220, y: 17 }, { x: 150, y: 12 }, 20), [[150, 8, 70, 18]]);
	const many = Marks.bands(lines, { x: 350, y: 17 }, { x: 160, y: 57 }, 20);
	assert.deepEqual(many, [[350, 8, 52, 18], [98, 28, 304, 18], [98, 48, 62, 18]]);
	assert.deepEqual(Marks.bands(lines, { x: 160, y: 57 }, { x: 350, y: 17 }, 20), many);
	assert.deepEqual(Marks.bands(lines, { x: 700, y: 200 }, { x: 600, y: 230 }, 20), [[600, 190, 100, 20]]);
	assert.deepEqual(Marks.round(many), { x: 98, y: 8, w: 304, h: 58 });
});
test("the pen: smooth, with few points, and never far from the hand", () => {
	const points = [];
	const hand = [];
	for (let i = 0; i <= 400; i++) {
		const p = { x: i, y: 100 + 50 * Math.sin(i / 40) + (i % 2 ? 0.8 : -0.8) };
		hand.push(p);
		Marks.inked(points, p);
	}
	const few = Marks.thinned(points);
	assert.ok(few.length < points.length / 2, `${few.length} of ${points.length}`);
	for (const [x, y] of few) assert.ok(hand.some(p => Math.hypot(p.x - x, p.y - y) < 3));
	assert.match(Marks.path(few), /^M[\d.,-]+(Q[\d., -]+)+L[\d.,-]+$/);
	assert.equal(Marks.path([[1, 2]]), "M1,2l0.01,0");
	assert.equal(Marks.path([[1, 2], [3, 4]], 2, 1), "M2,2L6,4");
	// Drawn in stretches it is the same line, each beginning where the last one ends.
	const all = Marks.path(points), whole = [0, 32, 64, 96].map((a, i, l) => Marks.stretch(points, a, l[i + 1] ?? points.length));
	assert.equal(whole.map((d, i) => i ? d.replace(/^M[^QL]+/, "") : d).join(""), all);
	assert.equal(Marks.stretch(points, 0, points.length), all);
	const many = Array.from({ length: 20000 }, (_, i) => [i, Math.sin(i) * 9]), t = Date.now();
	// 0.1 s on a laptop, up to 1.5 s on GitHub's machines.
	Marks.thinned(many); assert.ok(Date.now() - t < 5000);
});
test("the magnifier stands beside what it shows, inside the part", () => {
	const part = { x: 0, y: 0, width: 600, height: 400 };
	for (const b of [{ x: 20, y: 20, w: 60, h: 40 }, { x: 520, y: 340, w: 60, h: 40 }, { x: 270, y: 180, w: 60, h: 40 }]) {
		const c = Marks.centre(b), at = Marks.beside(b, 3, part), x = c.x + at.x, y = c.y + at.y;
		assert.ok(x - 90 >= 0 && x + 90 <= 600 && y - 60 >= 0 && y + 60 <= 400);
		assert.ok(Math.abs(at.x) >= 90 + 30 || Math.abs(at.y) >= 60 + 20, "over what it shows");
	}
});
test("a picture is drawn in whole dots at every scale", () => {
	for (const dense of [1, 1.25, 1.5, 1.75, 2, 2.4]) for (const dots of [600, 897, 1497, 3839]) {
		const units = Marks.whole(dots / dense, dense);
		assert.ok(units * dense >= dots - 0.01);
		near(units * dense, Math.round(units * dense));
	}
	assert.equal(Marks.hex(137, 180, 250), "#89b4fa");
});
test("a new one by key lies in the middle and fits", () => {
	assert.deepEqual(Marks.middle({ x: 100, y: 50, width: 40, height: 30 }, "box"), { x: 112, y: 59, w: 16, h: 12 });
	assert.deepEqual(Marks.middle({ x: 0, y: 0, width: 900, height: 900 }, "point"), { x: 450, y: 450, w: 0, h: 0 });
});
test("what touches a hidden part is not known until it is looked at again", () => {
	const seen = {
		lines: [[10, 10, 200, 12], [10, 40, 200, 12]], across: [[60, 0, 300], [15, 0, 300]], down: [[120, 0, 100], [250, 0, 100]]
	};
	assert.deepEqual(Marks.beyond(seen, [[100, 8, 50, 16]]), { lines: [[10, 40, 200, 12]], across: [[60, 0, 300]], down: [[250, 0, 100]] });
	assert.deepEqual(Marks.beyond(seen, []), seen);
});
