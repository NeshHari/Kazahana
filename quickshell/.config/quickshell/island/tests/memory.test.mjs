import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

// Memory.qml's own put, take and write, with a file that can lose what is written to it and still
// report "saved", as Quickshell's does when the last step of writing goes wrong. The real file,
// with Quickshell's own order of reading and writing, is tested in tests/check/w-side-kept.
const qml = readFileSync(new URL("../Memory.qml", import.meta.url), "utf8");
const own = [...qml.matchAll(/^\tproperty (?:var|string|bool|int) (\w+): (.*)$/gm)].map(m => `let ${m[1]} = ${m[2]};`);
const does = [
	...qml.matchAll(/^\tfunction (put|take|write)\(([^)]*)\).*\{\n([^]*?)\n\t\}/gm)
].map(m => `function ${m[1]}(${m[2].replace(/: \w+/g, "")}) {\n${m[3]}\n}`);
const make = new Function(
	"file", "save", "tell", "root", [...own, ...does, "return { put, take, write, says: key => data[key] };"].join("\n")
);

function desktop(words) {
	const d = { disk: words, lose: 0, due: false, read: words };
	const file = { waitForJob() { }, reload() { d.read = d.disk; memory.take(d.read); }, text: () => d.read,
		setText(text) { if (d.lose > 0) d.lose--; else d.disk = text; d.read = text; d.due = true; } };
	const memory = make(file, { restart() { d.due = true; } }, { createObject() { } }, {});
	memory.take(words);
	// Writes until nothing is left to do.
	d.rest = () => {
		let n = 0;
		for (; d.due && n < 50; n++) { d.due = false; memory.write(); }
		assert.ok(n < 50, "it never comes to rest");
	};
	d.kept = key => JSON.parse(d.disk)[key];
	return Object.assign(d, memory);
}
const both = (d, side) => { assert.equal(d.kept("side"), side, "the file"); assert.equal(d.says("side"), side, "the bar"); };

test("a change that got lost on its way is written once more", () => {
	const d = desktop('{"side":"top"}');
	d.put("side", "left"); d.rest(); both(d, "left");
	d.lose = 1; d.put("side", "top"); d.rest();
	d.put("sounds", "drop"); d.rest(); both(d, "top");
});

test("where nothing can be written it stops trying, and the next change brings all", () => {
	const d = desktop('{"side":"top"}');
	d.lose = 99; d.put("side", "left"); d.rest(); assert.equal(d.says("side"), "left");
	d.lose = 0; d.put("sounds", "drop"); d.rest(); both(d, "left"); assert.equal(d.kept("sounds"), "drop");
});

test("an edit by the user after ours is kept as they wrote it", () => {
	const d = desktop('{"side":"top"}'), hand = '{\n  "side": "top",\n  "mine": 1\n}';
	d.put("side", "left"); d.write(); d.disk = hand; d.rest();
	both(d, "top"); assert.equal(d.disk, hand);
	d.put("sounds", "drop"); d.rest(); both(d, "top"); assert.equal(d.kept("mine"), 1);
});

test("a file with a mistake in it is not overwritten", () => {
	const d = desktop('{"side":"top"}');
	d.disk = '{ "side": '; d.put("sounds", "drop"); d.write(); d.write(); assert.equal(d.disk, '{ "side": ');
	d.disk = '{ "side": "left" }'; d.rest(); both(d, "left"); assert.equal(d.kept("sounds"), "drop");
});
