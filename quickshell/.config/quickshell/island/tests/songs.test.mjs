import { test } from "node:test";
import assert from "node:assert/strict";
import * as S from "../songs.mjs";

const said = (bus, title, artist = "", more = {}) => {
	const t = S.told({ bus: "org.mpris.MediaPlayer2." + bus, title, artist, ...more });
	return [t.title, t.artist];
};

test("a music program is taken at its word", () => {
	assert.deepEqual(said("spotify", "Slow Honey - Live in Kyoto", "The Tests"), ["Slow Honey - Live in Kyoto", "The Tests"]);
	assert.deepEqual(said("cider", "Slow Honey (feat. Reed)", "The Tests"), ["Slow Honey (feat. Reed)", "The Tests"]);
	assert.deepEqual(said("spotify", "Slow Honey - Remastered 2011", "The Tests"), ["Slow Honey", "The Tests"]);
	assert.deepEqual(said("spotify", "Slow Honey (2009 Remaster)", "Unknown Artist"), ["Slow Honey", ""]);
});
test("a page's title becomes a song and who sings it", () => {
	for (const [title, artist, out] of [
		["The Tests - Slow Honey (Official Video)", "TheTestsVEVO", ["Slow Honey", "The Tests"]],
		["The Tests - Slow Honey [Official Music Video] [4K]", "Some Label", ["Slow Honey", "The Tests"]],
		["The Tests - Slow Honey | House | NCS - Copyright Free Music", "NoCopyrightSounds", ["Slow Honey", "The Tests"]],
		["The Tests - Slow Honey (feat. Reed) [NCS Release]", "NoCopyrightSounds", ["Slow Honey (feat. Reed)", "The Tests"]],
		["Slow Honey", "The Tests - Topic", ["Slow Honey", "The Tests"]],
		["Slow Honey", "TheTestsVEVO", ["Slow Honey", "The Tests"]],
		["Slow Honey - The Tests", "The Tests", ["Slow Honey", "The Tests"]],
		["(3) The Tests – Slow Honey - YouTube", "", ["Slow Honey", "The Tests"]],
		["\u200eSlow Honey by The Tests on Apple Music", "", ["Slow Honey", "The Tests"]],
		["Slow Honey", "The Tests", ["Slow Honey", "The Tests"]],
		["The Tests - Slow Honey (Night Remix) (Lyric Video)", "Words", ["Slow Honey (Night Remix)", "The Tests"]],
	]) assert.deepEqual(said("firefox.instance_1_2", title, artist), out, title);
});
test("Spotify's page puts the song first", () => {
	for (const [title, out, url] of [
		["Never Gonna Give You Up - Rick Astley | Spotify", ["Never Gonna Give You Up", "Rick Astley"]],
		["Never Gonna Give You Up - song and lyrics by Rick Astley | Spotify", ["Never Gonna Give You Up", "Rick Astley"]],
		["Slow Honey - song by The Tests, Reed | Spotify", ["Slow Honey", "The Tests, Reed"]],
		["Slow Honey, a song by The Tests on Spotify", ["Slow Honey", "The Tests"]],
		["Slow Honey - Live in Kyoto - The Tests | Spotify", ["Slow Honey - Live in Kyoto", "The Tests"]],
		["Slow Honey - Remastered 2011 - song and lyrics by The Tests | Spotify", ["Slow Honey", "The Tests"]],
		["Stand by Me - song and lyrics by Ben E. King | Spotify", ["Stand by Me", "Ben E. King"]],
		["Slow Honey - Single by The Tests | Spotify", ["Slow Honey", "The Tests"]],
		["Jars - Part Two - Album by Jay-Z | Spotify", ["Jars - Part Two", "Jay-Z"]],
		["Evening - playlist by Ana | Spotify", ["Evening", "Ana"]],
		["Hedges, part two - Garden Hour | Podcast on Spotify", ["Hedges, part two", "Garden Hour"]],
		["Slow Honey • The Tests", ["Slow Honey", "The Tests"], "https://open.spotify.com/track/1"],
		["Slow Honey | Spotify", ["Slow Honey", ""]],
	]) assert.deepEqual(said("chromium.instance7", title, "", { url }), out, title);
	assert.deepEqual(
		said("firefox", "Slow Honey - Live", "The Tests", { url: "https://open.spotify.com/track/1" }), ["Slow Honey - Live", "The Tests"],
		"what the page says itself"
	);
	assert.deepEqual(said("firefox", "The Tests - Slow Honey | Spotify - YouTube"), ["Slow Honey | Spotify", "The Tests"]);
	assert.deepEqual(
		said("firefox", "The Tests - Slow Honey", "", { url: "https://notspotify.com/open.spotify.com" }), ["Slow Honey", "The Tests"]
	);
});
test("Bandcamp's page has a line between them", () => {
	const url = "https://thetests.bandcamp.com/album/slow-honey";
	for (const [title, out, more] of [
		["▶︎ Slow Honey | The Tests", ["Slow Honey", "The Tests"], { url }],
		["▶︎ Slow Honey | The Tests", ["Slow Honey", "The Tests"]],
		["▶ Slow Honey | The Tests", ["Slow Honey", "The Tests"], { url }],
		["Slow Honey | The Tests", ["Slow Honey", "The Tests"], { url }],
		["Slow Honey | The Tests | Bandcamp", ["Slow Honey", "The Tests"]],
		["▶︎ Slow Honey - Live in Kyoto | The Tests", ["Slow Honey - Live in Kyoto", "The Tests"], { url }],
		["▶︎ Side A | Side B | The Tests", ["Side A | Side B", "The Tests"], { url }],
		["▶︎ Slow Honey", ["Slow Honey", ""], { url }],
	]) assert.deepEqual(said("firefox", title, "", more), out, title);
	assert.deepEqual(
		said("firefox", "Slow Honey | Live", "The Tests", { url }), ["Slow Honey | Live", "The Tests"], "what the page says itself"
	);
	assert.deepEqual(said("firefox", "▶ Hedges | Garden Hour"), ["Hedges | Garden Hour", ""], "another page");
	assert.deepEqual(said("spotify", "▶ | Play", "The Tests"), ["▶ | Play", "The Tests"]);
});
test("a talk stays whole", () => {
	assert.deepEqual(
		said("chromium.instance7", "How to prune a hedge - part two", "Garden Hour"), ["How to prune a hedge - part two", "Garden Hour"]
	);
	assert.deepEqual(said("firefox", "Stand by me, said the hedge", ""), ["Stand by me, said the hedge", ""]);
	assert.deepEqual(said("firefox", "(Official Video)", "X"), ["(Official Video)", "X"], "never nothing");
});
test("one line, and not endless", () => {
	const [t] = said("spotify", "a\n b\t" + "👾".repeat(400));
	assert.equal(Array.from(t).length, 160); assert.ok(t.startsWith("a b 👾") && t.endsWith("👾…"));
	assert.deepEqual(said("mpv", undefined, undefined), ["", ""]);
	assert.deepEqual(said("mpv", "", "", { url: "file:///m/Slow%20Honey_2.flac" }), ["Slow Honey 2", ""]);
	assert.deepEqual(said("mpv", "", "", { url: "file:///m/100%_mine.flac" }), ["100% mine", ""]);
});
test("where the picture is", () => {
	const id = "abcdefghi_-", thumb = "https://i.ytimg.com/vi/" + id + "/hqdefault.jpg";
	assert.equal(S.cover("https://open.spotify.com/image/ab", ""), "https://i.scdn.co/image/ab");
	assert.equal(S.cover("/tmp/a.png", ""), "file:///tmp/a.png");
	assert.equal(S.cover("/m/C# 100%25?/è.png", ""), "file:///m/C%23%20100%2525%3F/%C3%A8.png");
	for (
		const u of [
			"https://www.youtube.com/watch?v=" + id, "https://music.youtube.com/watch?list=x&v=" + id + "&t=3",
			"https://youtu.be/" + id + "?t=1", "https://youtube.com/shorts/" + id
		]
	) assert.equal(S.cover("", u), thumb, u);
	assert.equal(S.cover("", "https://evil.example/youtube.com/watch?v=" + id), ""); assert.equal(S.cover("", ""), "");
	assert.equal(S.cover("file:///x.png", "https://youtu.be/" + id), "file:///x.png");
});
test("the last forty covers are known, as many as the folder keeps", () => {
	let kept = {};
	for (let i = 0; i < 40; i++) kept = S.known(kept, "a" + i, "file:///" + i);
	kept = S.known(kept, "a0", "file:///0");
	assert.equal(Object.keys(kept).length, 40);
	const next = S.known(kept, "b", "");
	assert.equal(Object.keys(next).length, 40);
	assert.equal(next.a1, undefined, "the oldest goes"); assert.equal(next.a0, "file:///0", "one that came again stays"); assert.equal(next.b, "");
	assert.equal(kept.a1, "file:///1", "what was there is not changed");
});
