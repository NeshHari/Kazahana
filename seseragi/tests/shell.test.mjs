import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

// Water.qml leaves out some characters of water.mjs. A misspelled or missing one is found
// here, not in the first frame that uses it.
test("all Water members used in island QML are exported by seseragi", () => {
	const shell = fileURLToPath(new URL("../../quickshell/.config/quickshell/island/", import.meta.url));
	const water = readFileSync(new URL("../Water.qml", import.meta.url), "utf8");
	const members = new Set([...water.matchAll(/(?:property\s+\w+|function)\s+(\w+)/g)].map(m => m[1]));
	function visit(dir) {
		for (const entry of readdirSync(dir, { withFileTypes: true })) {
			const path = join(dir, entry.name);
			if (entry.isDirectory()) visit(path);
			else if (entry.name.endsWith(".qml")) {
				const qml = readFileSync(path, "utf8").replace(/\/\/[^\n]*/g, "");
				for (const [, name] of qml.matchAll(/\bWater\.(\w+)/g))
					assert.ok(members.has(name), path + " uses unknown Water." + name);
			}
		}
	}
	visit(shell);
});
