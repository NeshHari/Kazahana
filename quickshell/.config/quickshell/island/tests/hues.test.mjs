// The colours of a song (hues.mjs), for many covers in every theme.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { hues, contrast, mix, GLOW, RAIL } from "../hues.mjs";
import { toLab, fromLab } from "../seseragi/water.mjs";

const at = new URL("../themes/", import.meta.url);
const rgb = c => ({ r: parseInt(c.slice(1, 3), 16) / 255, g: parseInt(c.slice(3, 5), 16) / 255, b: parseInt(c.slice(5, 7), 16) / 255 });
const hex = c => "#" + [c.r, c.g, c.b].map(v => Math.round(v * 255).toString(16).padStart(2, "0")).join("");
const themes = readdirSync(at).map(f => JSON.parse(readFileSync(new URL(f, at), "utf8"))).filter(t => t.accents)
	.map(t => ({ name: t.name, day: !!t.light, ground: rgb(t.roles.ground), text: rgb(t.roles.text), soft: rgb(t.roles.soft) }));
const strength = c => { const [, a, b] = toLab(c.r, c.g, c.b); return Math.hypot(a, b); };
const angle = (a, b) => {
	const h = c => { const l = toLab(c.r, c.g, c.b); return Math.atan2(l[2], l[1]) * 180 / Math.PI; }, d = Math.abs(h(a) - h(b)) % 360;
	return Math.min(d, 360 - d);
};

// Each step of 51 in each channel, alone and beside others: loud, pale, dark and grey ones.
const colours = [];
for (let r = 0; r <= 255; r += 51)
	for (let g = 0; g <= 255; g += 51) for (let b = 0; b <= 255; b += 51) colours.push({ r: r / 255, g: g / 255, b: b / 255 });
const covers = colours.flatMap(
	(c, i) => [[c], [c, colours[(i * 7 + 31) % colours.length]], [c, colours[(i * 53 + 9) % colours.length], { r: 1, g: 1, b: 1 }]]
);

test("every cover gives colours that can be seen, and read on, in every theme", () => {
	assert.equal(themes.length, 8);
	const bad = [];
	for (const on of themes) for (const cover of covers) {
		const h = hues(cover, on);
		const [a, b] = [h.lead, h.companion], glow = mix(on.ground, a, GLOW), rail = mix(glow, on.text, RAIL);
		// The place runs from the one to the other: its middle too.
		for (const c of [a, mix(a, b, 0.5), b]) for (const [what, ground, need] of [["the button's sign", on.ground, 4.5], ["the ground", glow, 3], ["the rail", rail, 3]]) {
			const got = contrast(c, ground);
			if (got < need) bad.push(`${on.name}, ${cover.map(hex)}: ${hex(c)} and ${what} have ${got.toFixed(2)}, not ${need}`);
		}
	}
	assert.deepEqual(bad.slice(0, 20), []);
});

// Half way from song to song.
test("on the way to the next song it can be read too", () => {
	for (const on of themes) for (let i = 0; i < covers.length; i += 5) {
		const [a, b] = [covers[i], covers[(i * 11 + 200) % covers.length]].map(c => {
			const { r, g, b } = hues(c, on).lead;
			return toLab(r, g, b);
		});
		const [r, g, k] = fromLab(...a.map((v, n) => (v + b[n]) / 2));
		assert.ok(contrast({ r, g, b: k }, on.ground) >= 4.2, `${on.name}: ${hex({ r, g, b: k })}`);
	}
});

test("loud covers are tamed, pale ones gentle, and grey ones grey", () => {
	for (const on of themes) {
		for (const c of covers)
			for (const v of Object.values(hues(c, on)).filter(v => v.r !== undefined)) assert.ok(strength(v) < 0.15, hex(v));
		const pale = hues([rgb("#fff0ea"), rgb("#ffe4d6")], on).lead, loud = hues([rgb("#ff0000")], on).lead;
		assert.ok(strength(pale) > 0.03 && strength(pale) < 0.7 * strength(loud), `${hex(pale)} ${hex(loud)}`);
		const grey = hues([rgb("#000000"), rgb("#f4f4f4"), rgb("#808080")], on);
		assert.ok(strength(grey.lead) <= strength(on.soft) + 0.005 && grey.grey && hex(grey.lead) === hex(grey.companion), hex(grey.lead));
	}
});

test("the lead has the cover's hue, and the companion is its neighbour", () => {
	for (const on of themes) {
		for (const c of ["#d02020", "#2040d0", "#20a040", "#8030c0"]) assert.ok(angle(rgb(c), hues([rgb(c)], on).lead) < 6, c);
		for (const c of covers) {
			const h = hues(c, on);
			if (strength(h.lead) > 0.04) assert.ok(angle(h.lead, h.companion) < 80, `${c.map(hex)} ${hex(h.lead)} ${hex(h.companion)}`);
		}
	}
	// A purple cover with a yellow spot is purple.
	for (const on of themes) assert.ok(angle(rgb("#6a1fb8"), hues(["#7a22d0", "#5a18a0", "#3a1070", "#f2c14e"].map(rgb), on).lead) < 12);
	// By day yellow is amber, not olive, and in Uneri not brown.
	const day = hues([rgb("#ffe000")], themes.find(t => t.name === "light")).lead;
	assert.ok(day.r > day.g * 1.3, hex(day));
	const ring = hues([rgb("#ffe000")], themes.find(t => t.name === "light")).crest;
	assert.ok(ring.r > ring.g * 1.3 && ring.r > day.r + 0.08, hex(ring));
	// Cream, peach and sand by day are apricot there, not brown.
	const peach = hues(["#b78f85", "#f0bc9a", "#f1ccb0", "#f3e4d2"].map(rgb), themes.find(t => t.name === "light"));
	for (const c of [peach.crest, peach.warm, peach.spray]) assert.ok(strength(c) > 0.09 && c.r > 0.75, hex(c));
});

// The eye gives eight tones, each about an eighth of the cover.
test("of one hue the strong tone leads if a fair part of the cover has it", () => {
	const [yellow, amber, cream, straw] = ["#ffd800", "#f7c600", "#f3e6b8", "#efdfa6"].map(rgb), white = rgb("#fbfaf6");
	for (const on of themes) {
		const full = strength(hues([yellow], on).lead), much = cover => strength(hues(cover, on).lead) / full;
		for (
			const cover of [
				[cream, yellow, straw, amber, cream, straw, white, white], [yellow, amber, yellow, cream, straw, cream, straw, cream]
			]
		) assert.ok(much(cover) > 0.9, `${on.name}: ${much(cover)}`);
		// A pale cover with a small strong spot stays quiet.
		assert.ok(
			much([cream, straw, cream, straw, cream, white, white, yellow]) < 0.75,
			`${on.name}: ${much([cream, straw, cream, straw, cream, white, white, yellow])}`
		);
	}
});

test("without colours there are none", () => { for (const none of [[], null, undefined]) assert.equal(hues(none, themes[0]), null); });
