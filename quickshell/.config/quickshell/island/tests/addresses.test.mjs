import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { uri, path } from "../shelf.mjs";
import { clip, paths } from "../picker/kinds.mjs";
import * as Notice from "../notices/said.mjs";

const HARD = [
	"C# notes.png", "100%.png", "50%20off.png", "what?.png", "a b.png", "it's \"one\".png", "two\nlines.png", "-rf.png", "桜とè.png", "🌸.png",
	"a;$(id)`id`&.png", "a+b=c.png", "back\\slash.png"
];

test("any name goes into an address and comes back out of it", () => {
	for (const name of HARD) {
		const file = "/home/x y/" + name, at = uri(file);
		assert.match(at, /^file:\/\/\/[^\s#?"]+$/, name);
		assert.equal(path(at), file); assert.equal(new URL(at).hash + new URL(at).search, "");
		// As Qt writes an address for display: only characters that would mean something else are escaped.
		assert.equal(path("file://" + file.replace(/[%#?\n]/g, encodeURIComponent)), file);
		assert.deepEqual(paths(at + "\r\n" + uri("/b")), [file, "/b"]);
	}
});
test("an address that is no file here gives nothing", () => {
	for (
		const at of [
			"", null, undefined, "https://a.example/b", "file://-rf", "file://other/a.png", "file://", "file:///a%00b",
			"file:///caf%E9.png", "/a/b"
		]
	) assert.equal(path(at), "", String(at));
	assert.equal(path("file://localhost/a%20b"), "/a b");
	assert.equal(path("file:///m/100%_mine"), "/m/100%_mine");
	assert.equal(path("file:///a.html#part"), "/a.html");
	assert.deepEqual(paths("file://-rf"), []); assert.notEqual(clip("file://-rf").kind, "files");
});
test("a notice that is only a file says its name", () => {
	assert.equal(Notice.tidy("file:///home/x/My%20film%20%231.mp4"), "My film #1.mp4");
	assert.equal(Notice.tidy("/home/x/50%20off.png"), "50%20off.png");
});
test("a path becomes an address in one place only", () => {
	const root = new URL("../", import.meta.url), wrong = [];
	for (const f of readdirSync(root, { recursive: true })) {
		if (!/\.(qml|mjs)$/.test(f) || /(^|\/)tests\/|^shelf\.mjs$/.test(f)) continue;
		readFileSync(new URL(uri("/" + f).slice(8), root), "utf8").split("\n").forEach((line, i) => {
			if (/"file:\/\/\/?" *\+|decodeURIComponent\([^)]*slice\(7\)/.test(line)) wrong.push(f + ":" + (i + 1));
		});
	}
	assert.deepEqual(wrong, []);
});
