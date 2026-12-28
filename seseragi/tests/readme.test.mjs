import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync, existsSync } from "node:fs";

// The reference is complete, and names nothing that does not exist.
const read = f => readFileSync(new URL("../" + f, import.meta.url), "utf8");
const page = read("README.md");
const parts = [...read("qmldir").matchAll(/^(?:singleton )?(\w+) 1\.0 (\S+)$/gm)].map(m => [m[1], m[2]]);
const section = name => page.split(`\n### ${name}\n`)[1]?.split(/\n##/)[0];

test("every part is in the reference, and its file is there", () => {
	assert.ok(parts.length > 12);
	for (const [name, file] of parts) {
		assert.ok(existsSync(new URL("../" + file, import.meta.url)), file);
		assert.ok(page.includes("`" + name + "`"), `${name} is not in README.md`);
	}
});
for (const [name, file] of parts.filter(([n]) => section(n))) test(`${name}: all it can do is in its table, and nothing else`, () => {
	const own = read(file).split(/\n\t\/\/ (?:Private|What the parts themselves use)/)[0], said = section(name);
	// Only what the part itself has, one step in.
	const has = new Set(
		[...own.matchAll(/^\t(?:default |readonly |required )*(?:property [\w<>]+|function|signal) (\w+)/gm)].map(m => m[1])
	);
	const table = said.split("\n").filter(l => l.startsWith("|")).map(l => l.split("|")[1]).join(" ");
	const told = new Set();
	for (const [, words] of table.matchAll(/`([^`]+)`/g)) told.add(words.replace(/\(.*/, ""));
	// `a` … `f` stands for all between.
	for (const [, a, b] of table.matchAll(/`(\w+)` … `(\w+)`/g))
		for (let c = a.charCodeAt(a.length - 1); c <= b.charCodeAt(b.length - 1); c++) told.add(a.slice(0, -1) + String.fromCharCode(c));
	for (const x of has) assert.ok(told.has(x), `${name}.${x} is not in README.md`);
	for (const x of told) assert.ok(has.has(x), `README.md has ${name}.${x}, which is not there`);
	if (name !== "Water") assert.ok(said.includes("```qml"), "it has an example");
});
