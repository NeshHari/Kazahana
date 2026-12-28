#!/usr/bin/env node
// How readable a terminal is over the wallpapers (wallpapers/CONTRAST.md).
//
//   node wallpapers/contrast.mjs             measure them, and write CONTRAST.md
//   node wallpapers/contrast.mjs --check     only measure; fails under 7:1, or 4.5:1 for secondary writing
//   node wallpapers/contrast.mjs --in DIR    other pictures, such as moments of the motion

import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { inflateSync } from "node:zlib";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const args = process.argv.slice(2), check = args.includes("--check");
const from = args.includes("--in") ? args[args.indexOf("--in") + 1] : join(here, "wallpapers");

const theme = name => JSON.parse(readFileSync(join(here, "../quickshell/.config/quickshell/island/themes", name + ".json"), "utf8"));
const lin = v => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
const hex = h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16) / 255);

const lumOf = rgb => 0.2126 * lin(rgb[0]) + 0.7152 * lin(rgb[1]) + 0.0722 * lin(rgb[2]);
const contrast = (a, b) => { const [x, y] = [lumOf(a), lumOf(b)].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05); };
const over = (top, a, under) => top.map((v, c) => v * a + under[c] * (1 - a));

function worstOfPng(file, light) {
	const b = readFileSync(file);
	let w = 0, h = 0, kind = 0;
	const idat = [];
	for (let at = 8; at < b.length;) {
		const len = b.readUInt32BE(at), type = b.toString("latin1", at + 4, at + 8), data = b.subarray(at + 8, at + 8 + len);
		if (type === "IHDR") {
			w = data.readUInt32BE(0); h = data.readUInt32BE(4); kind = data[9];
			if (data[8] !== 8 || (kind !== 2 && kind !== 6) || data[12]) throw new Error(file + ": only 8-bit RGB or RGBA");
		} else if (type === "IDAT") idat.push(data);
		at += 12 + len;
	}
	const n = kind === 6 ? 4 : 3, row = w * n, raw = inflateSync(Buffer.concat(idat));
	let prev = new Uint8Array(row), cur = new Uint8Array(row);
	let worst = light ? 2 : -1, worstAt = null;
	for (let y = 0; y < h; y++) {
		const f = raw[y * (row + 1)], line = raw.subarray(y * (row + 1) + 1, (y + 1) * (row + 1));
		for (let i = 0; i < row; i++) {
			const a = i >= n ? cur[i - n] : 0, up = prev[i], c = i >= n ? prev[i - n] : 0;
			let v = line[i];
			if (f === 1) v += a;
			else if (f === 2) v += up;
			else if (f === 3) v += (a + up) >> 1;
			else if (f === 4) {
				const p = a + up - c, pa = Math.abs(p - a), pb = Math.abs(p - up), pc = Math.abs(p - c);
				v += pa <= pb && pa <= pc ? a : pb <= pc ? up : c;
			}
			cur[i] = v;
		}
		for (let x = 0; x < row; x += n) {
			const rgb = [cur[x] / 255, cur[x + 1] / 255, cur[x + 2] / 255], l = lumOf(rgb);
			if (light ? l < worst : l > worst) { worst = l; worstAt = rgb; }
		}
		[prev, cur] = [cur, prev];
	}
	return worstAt;
}

// Every theme over the pictures it uses, its own or those of another one (`walls`).
const SETS = JSON.parse(readFileSync(join(here, "../quickshell/.config/quickshell/island/themes/index.json"), "utf8")).themes;
const worst = {}; // of a picture for a dark or a light theme: a theme may share those of another

const rows = [], bad = [];
for (const { name, walls, light } of SETS) {
	const t = theme(name);
	for (const design of readdirSync(join(from, walls)).filter(f => f.endsWith(".png")).map(f => f.slice(0, -4)).sort()) {
		const worstAt = worst[`${walls}/${design}`] ??= worstOfPng(join(from, walls, design + ".png"), light);
		const behind = over(hex(t.roles.terminal), t.opacity, worstAt);
		const text = contrast(hex(t.roles.text), behind), soft = contrast(hex(t.roles.soft), behind);
		let need = 0;
		for (let a = 0; a <= 1.0001; a += 0.01) {
			const b = over(hex(t.roles.terminal), a, worstAt);
			if (contrast(hex(t.roles.text), b) >= 7 && contrast(hex(t.roles.soft), b) >= 4.5) { need = a; break; }
		}
		const hexOf = c => "#" + c.map(v => Math.round(v * 255).toString(16).padStart(2, "0")).join("");
		rows.push(
			`| ${name} | ${design} | \`${hexOf(worstAt)}\` | ${t.opacity} | ${text.toFixed(2)}:1 | ${soft.toFixed(2)}:1 | ${need.toFixed(2)} |`
		);
		if (text < 7 || soft < 4.5) bad.push(`${name}/${design}: needs opacity ${need.toFixed(2)}, theme gives ${t.opacity}`);
	}
}
const table = `# The wallpapers' contrast

Written by \`node wallpapers/contrast.mjs\`, which measures the pictures that
\`wallpapers/draw\` made: the terminal's writing over its own background (at the
theme's opacity) over the spot where that is hardest to read, the brightest in a
dark theme and the darkest in a light one. Blur only makes that spot less
extreme. Writing needs 7:1, secondary writing 4.5:1. \`tests/check/stills\`
measures the scenes in motion in the same way.

| Theme | Wallpaper | Worst spot | Opacity | Writing | Secondary | Opacity needed |
|---|---|---|---|---|---|---|
${rows.join("\n")}
`;
if (!check && !args.length) writeFileSync(join(here, "CONTRAST.md"), table);
console.log(rows.join("\n"));
if (bad.length) { console.error("not readable enough:\n  " + bad.join("\n  ")); process.exit(1); }
