// Checks the contrast of every theme with every accent, by WCAG 2: 4.5 to 1 for text, 3 to 1
// for symbols. The colours are worked out by the own functions of Look.qml and Theme.qml, taken from its
// source. To check another text on another ground, add a line to `pairs`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";

const at = new URL("../", import.meta.url);
const source = ["Look.qml", "Theme.qml"].map(f => readFileSync(new URL(f, at), "utf8")).join("\n");
const themes = readdirSync(new URL("themes/", at)).map(
	f => JSON.parse(readFileSync(new URL("themes/" + f, at), "utf8"))
).filter(t => t.accents);

const colour = c => typeof c !== "string" ? c
	: {
		r: parseInt(c.slice(1, 3), 16) / 255, g: parseInt(c.slice(3, 5), 16) / 255, b: parseInt(c.slice(5, 7), 16) / 255, a: 1,
		toString: () => c
	};
const Qt = { color: colour, rgba: (r, g, b, a) => ({ r, g, b, a }) };
const hex = c => "#" + [c.r, c.g, c.b].map(v => Math.round(v * 255).toString(16).padStart(2, "0")).join("");

// The value of a property or the body of a function: to the end of its line or its block. The value goes on
// where a bracket is open, or where the next line begins with what joins it.
function body(from) {
	if (source[from] !== "{") {
		const open = to => source.slice(from, to).replace(/[^([{]/g, "").length > source.slice(from, to).replace(/[^)\]}]/g, "").length;
		let to = source.indexOf("\n", from);
		while (open(to) || /^\s*(\?|:|\|\||&&|\+) /.test(source.slice(to + 1, to + 99))) to = source.indexOf("\n", to + 1);
		return "return (" + source.slice(from, to) + ")";
	}
	let deep = 0, i = from;
	do { deep += source[i] === "{" ? 1 : source[i] === "}" ? -1 : 0; i++; } while (deep);
	return source.slice(from + 1, i - 1);
}
// Theme.qml with this theme and this accent.
function worn(data, accent) {
	const root = {
		Qt, Math, data, roles: data.roles, colours: data.colours, lightTheme: data.light, accents: data.accents, goal: colour(accent),
		accent: colour(accent)
	};
	for (const [, name, args] of source.matchAll(/^\tfunction (linear|luminance|lightness|contrast|mix|readable|breathe|stands|companionOf|alpha)\((.*?)\)/gm)) {
		const names = args.split(",").map(a => a.trim().split(":")), start = source.indexOf("{", source.indexOf(`function ${name}(`));
		const does = new Function("root", ...names.map(n => n[0]), `with (root) { ${body(start)} }`);
		root[name] = (...given) => does(root, ...names.map((n, i) => n[1].trim() === "color" ? colour(given[i]) : given[i]));
	}
	for (const name of ["gilt", "dye", "pointedStep", "lineStep", "leastTint", "tint", "leastDim", "dim", "steep", "live", "papers", "breath", "base", "raised", "surface", "hover", "line", "text", "soft", "faint", "red", "yellow", "green", "peach", "mark", "marked", "pressed", "overUrgent", "overAccent", "beside", "companionMark", "lively", "overLively"]) {
		const line = source.match(new RegExp(`^\\t(?:readonly )?property (\\w+) ${name}: `, "m"));
		assert.ok(line, `Look.qml has no ${name}`);
		const does = new Function("root", `with (root) { ${body(line.index + line[0].length)} }`);
		Object.defineProperty(root, name, { get() {
			const v = line[1] === "color" ? colour(does(root)) : does(root);
			Object.defineProperty(root, name, { value: v });
			return v;
		}, configurable: true });
	}
	return root;
}

function pairs(t) {
	const on = [t.base, t.raised, t.surface, t.mix(t.base, t.dye, t.tint)];
	// A quiet button (parts/Button.qml), as it is and under the pointer.
	const quiet = [1, 1.35].map(k => t.mix(t.surface, t.dye, t.steep * k));
	const marked = [...on, t.mix(t.raised, t.dye, t.steep), t.mix(t.mix(t.raised, t.text, 0.055), t.dye, t.steep)];
	// A face without a picture (notices/Face.qml) and a sheet on the shelf (shelf/Piece.qml), at their strongest.
	const sheet = part => c => t.mix(t.surface, c, part);
	const tones = [
		"blue", "teal", "mauve", "peach", "green", "sapphire", "pink", "red", "yellow", "lavender", "sky"
	].map(n => t.colours[n]);
	const sheets = (what, part, all) => all.map(
		c => [what, t.readable(c, 4.5, [sheet(part)(c)]), [sheet(part)(c), t.mix(t.surface, c, part / 3)], 4.5]
	);
	return [
		["a quiet button's word", t.pressed, quiet, 4.5],
		...sheets("the sign on a face", t.lightTheme ? 0.36 : 0.3, [t.red, ...tones]),
		...sheets("the sign on a sheet", t.lightTheme ? 0.34 : 0.3, tones),
		["Urgent", t.overUrgent, [t.base, t.raised].map(g => t.mix(g, t.red, t.lightTheme ? 0.2 : 0.24)), 4.5],
		// stream/Notifications.qml: the red card, and the red light on it when it is chosen.
		...[["text", t.text], ["soft text", t.soft], ["Urgent", t.overUrgent]].map(
			([n, ink]) => [`${n} on a chosen urgent notice`, ink, [t.mix(t.mix(t.raised, t.red, t.lightTheme ? 0.12 : 0.14), t.red, t.lightTheme ? 0.09 : 0.1)], 4.5]
		),
		["text", t.text, [...on, t.hover], 4.5], ["soft text", t.soft, [...on, t.hover], 4.5], ["faint text", t.faint, on, 4.5],
		["faint signs under the pointer", t.faint, [t.hover], 3],
		...["red", "yellow", "green", "peach"].flatMap(n => [[n, t[n], on, 4.5], [`${n} signs under the pointer`, t[n], [t.hover], 3]]),
		["the mark", t.mark, [...marked, quiet[0]], 4.5], ["the companion's mark", t.companionMark, marked, 4.5],
		["what is written on the accent", t.overAccent, [t.goal, t.mix(t.goal, t.beside, 0.5), t.beside], 4.5],
		["what asks for the second press", t.base, [t.red], 4.5], ["the sign of what is on", t.overLively, [t.lively], 3],
		["the frame of the window one is in", t.roles.focus, [t.roles.ground], 3],
	];
}

test("in every theme with every accent everything can be read", () => {
	assert.equal(themes.length, 8);
	const bad = [];
	for (const data of themes) for (const accent of data.accents) {
		const t = worn(data, accent);
		for (const [what, ink, grounds, need] of pairs(t)) for (const g of grounds) {
			const got = t.contrast(ink, g);
			if (got < need)
				bad.push(
					`${data.name}, accent ${accent}: ${what} ${hex(colour(ink))} on ${hex(colour(g))} is ${got.toFixed(2)}, needs ${need}`
				);
		}
	}
	assert.deepEqual(bad, []);
});

// Steps in lightness (OKLab), in hundredths. A theme with other colours, or another accent, must not
// make the row under the pointer clearer than the chosen one, or let a line vanish by day.
test("the pointer, the chosen row and the lines are as clear in every theme with every accent", () => {
	const bad = [];
	for (const data of themes) for (const accent of data.accents) {
		const t = worn(data, accent), day = data.light, step = (a, b) => 100 * Math.abs(t.lightness(a) - t.lightness(b));
		const says = (what, got, least, most = 99) => {
			if (got < least - 0.1 || got > most + 0.1)
				bad.push(`${data.name}, accent ${accent}: ${what} is ${got.toFixed(1)}, not ${least} to ${most}`);
		};
		says("the highlight on a card", step(t.hover, t.raised), day ? 6 : 9, day ? 6 : 9);
		says("a line on a card", step(t.line, t.raised), day ? 12 : 16);
		// With `gilt` the chosen row is told by the line of pure accent round it (parts/Honey.qml), not by its ground.
		for (const g of [t.base, t.raised]) {
			const chosen = t.mix(g, t.dye, t.tint);
			if (t.gilt) for (const on of [g, chosen, t.hover]) says("the line round the chosen row, as contrast", t.contrast(t.goal, on), 3);
			else says("the chosen row beyond the one under the pointer", step(chosen, g) - step(t.hover, g), 0);
		}
	}
	assert.deepEqual(bad, []);
});

// The cap stays light by design, so at least its letter must not be fainter than the button's word.
test("a key's letter has the full ink of the word beside it", () => {
	assert.match(readFileSync(new URL("parts/KeyCap.qml", at), "utf8"), /Label \{[^}]*color: root\.ink[;\n]/);
});

// Theme.qml takes a new theme over a turn at a time. A turn past the last one would be taken over at the wrong
// moment, and a function that asks of() would be worked out anew at every turn by whatever calls it.
test("every turn of a new theme is one of those there are", () => {
	const theme = readFileSync(new URL("Theme.qml", at), "utf8"), seen = Number(/property int seen: (\d+)/.exec(theme)[1]);
	const turns = [...theme.replace(/^\s*\/\/.*$/gm, "").matchAll(/\bof\((\d+)\)/g)].map(m => Number(m[1]));
	assert.deepEqual([...new Set(turns)].sort((a, b) => a - b), Array.from({ length: seen }, (_, i) => i));
	assert.ok(!/^\tfunction (?!of\b).*\bof\(/m.test(theme));
});
