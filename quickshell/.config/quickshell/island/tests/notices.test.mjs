import { test } from "node:test";
import assert from "node:assert/strict";
import * as S from "../notices/said.mjs";

test("a picture in a notification is a file or came with it, and never fetched from the network", () => {
	for (
		const s of [
			"https://example.org/a.png", "http://192.0.2.1/a", "image://icon/https://example.org/a.png", "ftp://example.org/a",
			"HTTPS://example.org/a"
		]
	) assert.equal(S.uri(s), "", s);
	assert.equal(S.uri("/a b/#1.png"), "file:///a%20b/%231.png");
	assert.equal(S.uri("file:///a/b.png"), "file:///a/b.png");
	assert.equal(S.uri("image://icon//a/b.png"), "file:///a/b.png");
	assert.equal(S.uri("image://qsimage/3/1"), "image://qsimage/3/1");
	assert.equal(S.uri("image://icon/mail"), "");
});
