import { test } from "node:test";
import assert from "node:assert/strict";
import { existsSync, readdirSync } from "node:fs";
import { heart, hour, small } from "../door/place.mjs";

const at = new URL("../", import.meta.url), walls = new URL("../../../../wallpapers/wallpapers/", at);

// Without its small copy the island would show nothing, or unpack ten megabytes in the middle of a change of theme.
test("every wallpaper of ours has its small copy, cut like the wallpaper", () => {
	const all = readdirSync(walls).flatMap(t => readdirSync(new URL(t + "/", walls)).map(n => `/home/me/wallpapers/${t}/${n}`));
	assert.equal(all.length, 16);
	for (const path of all) {
		assert.ok(existsSync(new URL(small(path), at)), small(path));
		assert.deepEqual(heart("file:///island/" + small(path)), heart(path));
	}
	assert.equal(readdirSync(new URL("door/small/", at)).length, all.length);
});
test("a picture that is not ours has no small copy", () => {
	for (const path of ["", "/home/me/Pictures/Wallpapers/lake.png", "/home/me/wallpapers/dark/yoake.png", "/home/me/wallpapers/ukiyo/nagisa.png"])
		assert.equal(small(path), null);
	assert.equal(heart("/home/me/Pictures/lake.jpg"), null);
});

// For weeks it was always midnight in them: null, which stands for a variable that is not set, counts as 0.
test("the hour in a living wallpaper is the clock's, unless a test sets one", () => {
	const now = new Date(2026, 11, 28, 8, 42);
	for (const none of [null, undefined, "", "noon"]) assert.equal(hour(none, now), 8.7);
	assert.equal(hour("0", now), 0);
	assert.equal(hour("20.5", now), 20.5);
});
