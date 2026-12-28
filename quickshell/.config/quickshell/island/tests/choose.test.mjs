import test from "node:test";
import assert from "node:assert/strict";
import * as C from "../shot/choose.mjs";

const win = { x: 100, y: 100, width: 400, height: 300 };
const lines = { x: [[500, 100, 400], [300, 700, 800]], y: [[400, 100, 500], [90, 0, 1000]] };
const pull = (how, from, to, reach = 7, was = win) => C.pulled(how, was, ...from, ...to, lines, reach, 1000, 800, 1);

test("a part stays on the screen and on whole dots", () => {
	assert.deepEqual(C.within({ x: -20, y: 790, width: 2000, height: 50 }, 1000, 800, 1), { x: 0, y: 790, width: 1000, height: 10 });
	assert.deepEqual(
		C.within({ x: 10.2, y: 10.4, width: 33.2, height: 5 }, 1000, 800, 1.5), { x: 10, y: 32 / 3, width: 100 / 3, height: 16 / 3 }
	);
	assert.deepEqual(C.moved(win, 5000, -5000, 1000, 800, 1), { x: 600, y: 0, width: 400, height: 300 });
});
test("a finger gets the side or the corner it is on", () => {
	assert.deepEqual(C.grip(win, 98, 250), [-1, 0]);
	assert.deepEqual(C.grip(win, 505, 408), [1, 1]);
	assert.deepEqual(C.grip(win, 300, 93), [0, -1]);
	assert.equal(C.grip(win, 300, 250), null);
	assert.equal(C.grip(win, 700, 400), null);
	// Even a very small one has a middle.
	assert.equal(C.grip({ x: 0, y: 0, width: 20, height: 20 }, 10, 10), null);
});
test("a side settles on an edge that is near, and only where that edge is", () => {
	const a = pull([1, 0], [500, 200], [504, 200]);
	assert.equal(a.x, 500); assert.equal(a.part.width, 400);
	const b = pull([1, 0], [500, 200], [303, 200]);
	assert.ok(Number.isNaN(b.x)); assert.equal(b.part.width, 203);
	assert.equal(pull([1, 0], [500, 200], [504, 200], 0).part.width, 404);
});
test("drawn from any corner, turned over, moved", () => {
	assert.deepEqual(pull("new", [700, 600], [650, 500]).part, { x: 650, y: 500, width: 50, height: 100 });
	assert.deepEqual(pull([-1, 0], [100, 200], [560, 200]).part, { x: 500, y: 100, width: 60, height: 300 });
	const m = pull("move", [200, 200], [205, 192]);
	assert.deepEqual([m.part.x, m.part.y, m.part.width], [100, 90, 400]);
});
test("keys: by steps, in size, and to the next edge", () => {
	const key = (way, sizing, edge) => C.keyed(win, way, sizing, 10, edge, lines, 1000, 800, 1);
	assert.equal(key([1, 0], false, false).x, 110);
	assert.equal(key([0, -1], true, false).height, 290);
	assert.equal(key([1, 0], false, true).x, 500);
	assert.equal(key([0, -1], false, true).y, 90);
	assert.equal(key([1, 0], true, true).width, 900);
	assert.equal(C.under([win, { x: 0, y: 0, width: 1000, height: 800 }], 50, 50), 1);
});
