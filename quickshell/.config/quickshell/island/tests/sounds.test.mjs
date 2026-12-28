import test from "node:test";
import assert from "node:assert/strict";
import { chosen, KINDS, panel, side, stronger } from "../sounds.mjs";

const near = (a, b) => assert.ok(Math.abs(a - b) < 1e-9, a + " is not " + b);

test("the order of the kinds", () => {
	assert.deepEqual(
		KINDS,
		[
			"move", "release", "press", "close", "open", "overview", "space", "off", "on", "choose", "take", "burst", "splash", "done",
			"notice", "no"
		]
	);
	assert.equal(stronger("release", "on"), "on");
	assert.equal(stronger("close", "release"), "close");
	assert.equal(stronger("space", "choose"), "choose");
	assert.equal(stronger("", "move"), "move");
});
test("panels", () => {
	assert.deepEqual(
		[panel("", "music"), panel("music", ""), panel("music", "today"), panel("", "ask"), panel("ask", ""), panel("", "")],
		["open", "close", "move", "", "", ""]
	);
	assert.deepEqual([panel("", "overview"), panel("music", "overview"), panel("overview", "")], ["overview", "overview", "close"]);
});
test("panels after Enter", () => {
	assert.deepEqual(
		[panel("overview", "", true), panel("music", "today", true), panel("music", "overview", true)], ["choose", "choose", "choose"]
	);
	assert.deepEqual([panel("", "music", true), panel("", "overview", true)], ["open", "overview"]);
	assert.deepEqual(
		[panel("music", "ask", true), panel("ask", "", true), panel("music", "music", true), panel("", "", true)], ["", "", "", ""]
	);
});
test("left and right", () => {
	[[0, -0.35], [480, -0.175], [960, 0], [1920, 0.35], [-50, -0.35], [5000, 0.35]].forEach(([x, is]) => near(side(x, 1920), is));
	for (const [x, wide] of [[undefined, 1920], [null, 1920], [NaN, 1920], [100, 0], [0, 0], [100, -5], [100, undefined], [100, NaN]])
		assert.equal(side(x, wide), 0);
});
test("words", () => {
	const sets = ["cream", "drop", "off"];
	assert.deepEqual(chosen("", "cream", sets), { set: "drop" });
	assert.deepEqual(chosen(undefined, "off", sets), { set: "cream" });
	assert.deepEqual(chosen("off", "drop", sets), { set: "off" });
	assert.deepEqual(chosen("40", "drop", sets), { volume: 0.4 });
	assert.deepEqual(chosen("400", "drop", sets), { volume: 1 });
	assert.deepEqual(chosen("loud", "drop", sets), {});
});
