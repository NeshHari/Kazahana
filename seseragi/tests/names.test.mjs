import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join, relative } from "node:path";
import { fileURLToPath } from "node:url";

// QML finds the files beside a file without an import. So a part of Seseragi with the same
// name as a file of the island may be taken for it, or the other way round.
const island = fileURLToPath(new URL("../../quickshell/.config/quickshell/island/", import.meta.url));
const parts = f => [...readFileSync(new URL("../" + f, import.meta.url), "utf8").matchAll(/^(?:singleton )?(\w+) 1\.0 /gm)].map(m => m[1]);
const ours = [...parts("qmldir"), ...parts("effects/qmldir")];
const files = [];
(function visit(dir) {
	for (const entry of readdirSync(dir, { withFileTypes: true })) {
		const path = join(dir, entry.name), from = relative(island, path);
		if (entry.isDirectory()) { if (from !== "seseragi") visit(path); }
		else if (entry.name.endsWith(".qml")) files.push(from);
	}
})(island);
// These two are there twice, and what uses them has been tried. Add no more.
const KNOWN = ["Arrival.qml", "shot/kit/Arrow.qml"];

test("no part has the name of a file in the island's own folders", () => {
	assert.ok(ours.length > 25 && files.length > 100);
	const both = files.filter(f => ours.includes(f.split("/").pop().slice(0, -4)));
	assert.deepEqual(both.filter(f => !KNOWN.includes(f)), [], "give the new one another name");
	for (const f of KNOWN) assert.ok(both.includes(f), `${f} is no longer there twice: take it off the list`);
});
test("no two parts have one name", () => assert.equal(new Set(ours).size, ours.length));
