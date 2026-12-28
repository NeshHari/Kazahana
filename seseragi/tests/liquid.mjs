import { readFileSync } from "node:fs";

// necks() of shaders/pool.vert, run here: the shader's own text with its types taken off,
// so that what is tested is what is drawn.
const text = readFileSync(new URL("../shaders/pool.vert", import.meta.url), "utf8");
const from = text.indexOf("// They let go"), to = text.indexOf("void main");
if (from < 0 || to < from) throw new Error("pool.vert has changed its shape: see tests/liquid.mjs");
const bare = text => text
	.replace(/const float/g, "const")
	.replace(/^(?:float|void) (\w+)\(([^)]*)\)/gm, (_, name, given) => `function ${name}(${given.replace(/\b(?:float|vec4) /g, "")})`)
	.replace(/\b(?:float|int|vec4) (?=\w+ =)/g, "let ");
const run = new Function("box", "pull", "volume", "BOXES", `
	const { max, min, sqrt } = Math, vec4 = (x, y, z, w) => ({ x, y, z, w }), neck = [], by = [];
	${bare(text.slice(from, to))}
	necks(volume);
	return [neck, by];`);
/** For every box { x, y, half, reach } of its neck, and by how much it draws in. */
export function necks(boxes, reaches, volume = 1) {
	const of = i => boxes[i] ?? { x: 0, y: 0, width: 0, height: 0 }, n = boxes.length > 6 ? 11 : 6,
		all = Array.from({ length: n }, (_, i) => i);
	const [neck, by] = run(
		all.map(i => ({ x: of(i).x, y: of(i).y, z: of(i).width, w: of(i).height })), all.map(i => reaches[i] ?? 0), volume, n
	);
	return all.map(i => ({ x: neck[i].x, y: neck[i].y, half: neck[i].z, reach: neck[i].w, by: by[i] }));
}
export const TEARS = Number(text.match(/TEARS = ([0-9.]+)/)[1]);

// The Glass on a Pool has the same sum for its two boxes.
const glass = readFileSync(new URL("../effects/shaders/glass.frag", import.meta.url), "utf8");
const begins = glass.indexOf("float beyond("), ends = glass.indexOf("vec2 slope(");
if (begins < 0 || ends < begins) throw new Error("glass.frag has changed its shape: see tests/liquid.mjs");
const lie = new Function("p", "q", "reach", `
	const { max, min, sqrt } = Math, vec2 = (x, y) => ({ x, y }), vec4 = (x, y, z, w) => ({ x, y, z, w });
	${bare(glass.slice(begins, ends).replace(/^vec\d (?:neck|less);/gm, ""))
		.replace("neck = vec4", "let neck, less; neck = vec4").replace(/return;/g, "return [neck, less];").replace(/\}\s*$/, "return [neck, less]; }")}
	return necks(p, q, reach);`);
/** The neck between two boxes as Glass draws it: { x, y, half, reach, by, other }. */
export function glassNeck(p, q, reach) {
	const [neck, less] = lie(...[p, q].map(b => ({ x: b.x, y: b.y, z: b.width, w: b.height })), reach);
	return { x: neck.x, y: neck.y, half: neck.z, reach: neck.w, by: less.x, other: less.y };
}
