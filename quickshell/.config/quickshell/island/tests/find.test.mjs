import { test } from "node:test";
import assert from "node:assert/strict";
import { fit, plain, initials, intent, rank, best, emoji, sum, press, ready, wanted, heap, search } from "../find.mjs";

test("names fit what was typed, best first", () => {
	assert.equal(fit("Firefox", "firefox"), 100);
	assert.ok(fit("Firefox", "fire") > fit("LibreOffice Writer", "fire"));
	assert.ok(fit("Visual Studio Code", "vsc") >= 60, "by the first letters of its words");
	assert.ok(fit("Visual Studio Code", "code") >= 55, "a word of it");
	assert.ok(fit("Thunar File Manager", "tfm") > fit("Thunar File Manager", "tnr"));
	assert.ok(fit("Ghostty", "gsty") > 0, "the letters in order");
	assert.equal(fit("Ghostty", "xyz"), 0);
	assert.equal(fit("", "a"), 0);
	assert.equal(fit("Anything", ""), 1);
});

test("a search over many names finds what each by itself would", () => {
	const lines = [["Files", "manager"], ["Firefox", "Web browser", "internet"], ["Café [2]"], ["Fire"], ["Browser", "web"], ["fáfnir"]];
	const all = heap(lines.map(l => l.map(ready)), ["files", "firefox"]), names = (typed, how) => search(all, wanted(typed), how).map(f => lines[f.at][0]);
	assert.deepEqual(names("fire"), ["Fire", "Firefox"]);
	assert.deepEqual(names("cafe"), ["Café [2]"], "without the accent");
	assert.deepEqual(names("[2]"), ["Café [2]"], "a letter that means something to a pattern is a letter");
	assert.deepEqual(names("browser", { shares: [1, 0.7] }), ["Browser", "Firefox"], "another name of it counts less");
	assert.deepEqual(names("fi", { used: { firefox: 9 } })[0], "Firefox", "what is chosen often goes first");
	assert.deepEqual(names("", { most: 3 }), ["Browser", "Café [2]", "fáfnir"], "nothing typed: by name");
	assert.deepEqual(names("xq"), []);
});

test("what others call a command finds it, but only from the start of the word", () => {
	const names = ["Shut down", "Settings", "Wi-Fi"], all = heap(names.map(n => [ready(n)]), [], [["turn off", "power off"], ["options"]]);
	const found = typed => search(all, wanted(typed)).map(f => [names[f.at], f.score]);
	assert.deepEqual(found("turn o"), [["Shut down", 60]]);
	assert.deepEqual(found("opt"), [["Settings", 60]]);
	assert.deepEqual(found("off"), []);
	assert.deepEqual(found("").map(f => f[1]), [1, 1, 1], "nothing typed: none before the others");
});

test("first letters of words", () => {
	assert.equal(initials("Visual Studio Code"), "vsc");
	assert.equal(initials("LibreOffice"), "lo");
	assert.equal(initials("do-not-disturb"), "dnd");
	assert.equal(initials("GIMP 3"), "g3");
});

test("what a leading sign asks for", () => {
	assert.deepEqual(intent("> lock"), { kind: "action", words: "lock" });
	assert.deepEqual(intent("=2+2"), { kind: "sum", words: "2+2" });
	assert.deepEqual(intent(":smile"), { kind: "emoji", words: "smile" });
	assert.deepEqual(intent("  firefox "), { kind: "all", words: "firefox" });
});

test("used often comes first, but never without fitting", () => {
	assert.equal(rank(0, 100), 0);
	assert.ok(rank(40, 5) > rank(55, 0));
	assert.equal(rank(40, 1000), 65, "at most 25 more");
	const rows = best([{ name: "b", score: 40 }, { name: "a", score: 40 }, { name: "c", score: 0 }, { name: "d", score: 90 }]);
	assert.deepEqual(rows.map(r => r.name), ["d", "a", "b"]);
});

test("emoji from Unicode's list, without skin tones", () => {
	const text = `# group: Smileys & Emotion
1F600                                                  ; fully-qualified     # 😀 E1.0 grinning face
263A                                                   ; unqualified         # ☺ E0.6 smiling face
1F44B                                                  ; fully-qualified     # 👋 E0.6 waving hand
1F44B 1F3FB                                            ; fully-qualified     # 👋🏻 E1.0 waving hand: light skin tone`;
	assert.deepEqual(emoji(text), [
		{ char: "😀", name: "grinning face", group: "Smileys & Emotion" },
		{ char: "👋", name: "waving hand", group: "Smileys & Emotion" },
	]);
});

test("sums, and what is not one", () => {
	assert.equal(sum("2+2"), "4");
	assert.equal(sum("(1+2)*3^2"), "27");
	assert.equal(sum("10 / 4"), "2.5");
	assert.equal(sum("1,5*2"), "3");
	assert.equal(sum("firefox"), null);
	assert.equal(sum("2+"), null);
	assert.equal(sum("alert(1)+1"), null);
});

test("what cannot be undone asks for a second press", () => {
	const off = { id: "power-off", danger: true }, lock = { id: "lock" };
	assert.equal(press(lock, ""), "run");
	assert.equal(press(off, ""), "ask");
	assert.equal(press(off, "log-out"), "ask");
	assert.equal(press(off, "power-off"), "run");
});
test("letters are found without their marks, and with others", () => {
	assert.equal(plain("Café Łódź Straße"), "Cafe Lodz Strasse");
	assert.equal(plain("ガイド 한글 हिन्दी"), "がいど 한글 हिन्दी", "other scripts keep theirs");
	for (
		const [name, typed] of [
			["Café", "cafe"], ["Łódź", "lodz"], ["Straße", "strasse"], ["Tiếng Việt", "tieng viet"], ["Ёлка", "елка"], ["Cafe", "café"],
			["カフェ", "かふぇ"], ["ｶﾌｪ", "カフェ"], ["さくら", "サクラ"], ["Ｋａｚａｈａｎａ", "kazahana"], ["الْعَرَبِيَّة", "العربية"]
		]
	) assert.equal(fit(name, typed), 99, name);
	assert.ok(fit("Café", "café") > fit("Cafe", "café") && fit("Cafe", "cafe") > fit("Café", "cafe"), "as it was typed comes first");
	assert.ok(fit("Un café noir", "cafe") >= 50, "a word of it");
	assert.equal(fit("Décor", "cor"), fit("Decor", "cor"), "a letter with a mark ends no word");
	assert.equal(initials("École Directe"), "ed");
	assert.equal(fit("Café", "cage"), 0);
	assert.equal(fit("ガイド", "カイト"), 0);
	assert.equal(fit(undefined, "a"), 0);
	assert.equal(fit("Café", undefined), 1);
});
