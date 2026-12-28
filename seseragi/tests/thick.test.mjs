import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { HONEY, honey, honeySent, honeyStep, tune } from "../water.mjs";

// The thick liquid has one source: lump.glsl for its shape, HONEY for its pace. Our shaders
// include it. The terminal's cannot, so its own copy is compared with ours here.
const read = f => readFileSync(new URL("../" + f, import.meta.url), "utf8");
const lump = read("shaders/lump.glsl"), fluid = read("../ghostty/.config/ghostty/shaders/fluid.glsl");
/** The body of a function, without comments. */
function inside(text, name) {
	const from = text.search(new RegExp(`^\\w+ ${name}\\(`, "m"));
	assert.ok(from >= 0, `${name} is gone`);
	let i = text.indexOf("{", from), deep = 0; const begin = i + 1;
	for (; i < text.length; i++) { if (text[i] === "{") deep++; if (text[i] === "}" && --deep === 0) break; }
	return text.slice(begin, i).replace(/\/\/[^\n]*/g, "").replace(/\s+/g, " ").trim();
}
// One way to write it: 0.001 and 1e-3 are the same number.
const plain = text => text.replace(/\b\d+\.?\d*(?:e-?\d+)?\b/g, n => String(Number(n)));

test("thick: every shader of ours has the shape from lump.glsl and none of its own", () => {
	for (const f of ["shaders/pool.frag", "shaders/honey.glsl", "shaders/ooze.frag", "effects/shaders/uneri.frag"]) {
		const text = read(f);
		assert.match(text, /#include "[./a-z]*lump\.glsl"/, f);
		assert.doesNotMatch(text, /^vec3 (?:lump|run|melt)\(/m, `${f} has one of its own`);
	}
});
test("thick: the terminal's boxes and the way they run together are ours, word for word", () => {
	assert.equal(plain(inside(fluid, "join")), plain(inside(lump, "run")));
	const ours = inside(lump, "lump").replace(/\bk\b/g, "round_").replace("p - middle", "p - at").replace("float round_ =", "round_ =").replace("min(radius,", "min(round_,");
	assert.equal(plain(inside(fluid, "pool")), plain(ours));
});
test("thick: the terminal's oil runs at honey's pace", () => {
	const of = name => Number(fluid.match(new RegExp(`\\b${name} = ([0-9.]+)`))[1]);
	assert.ok(Math.abs(of("FRONT") - tune(HONEY.front, 0)[0]) < 1e-5, `FRONT is to be ${tune(HONEY.front, 0)[0]}`);
	assert.ok(Math.abs(of("BODY") - tune(HONEY.body, 0)[0]) < 1e-5, `BODY is to be ${tune(HONEY.body, 0)[0]}`);
	const sum = name => new Function(
		"t", "FRONT", "BODY", `const { max, exp } = Math; ${inside(fluid, name).replace(/float /g, "const ")}`
	);
	const s = honey(); honeySent(s, 0, 1);
	for (let t = 0; t < 0.6; t += 1 / 60) {
		assert.ok(Math.abs(sum("front")(t, of("FRONT"), of("BODY")) - s[0]) < 1e-5, `the front after ${t}`);
		assert.ok(Math.abs(sum("rest_")(t, of("FRONT"), of("BODY")) - s[4]) < 1e-5, `the body after ${t}`);
		honeyStep(s, 1 / 60);
	}
});
