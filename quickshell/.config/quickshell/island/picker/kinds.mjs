// The logic of the picker without Qt, so that node can test it: what kind of thing was
// copied, what kind of file it is, the emoji sheet, and where an arrow key goes.
import { asks, solve } from "../sums.mjs";
import { path } from "../shelf.mjs";

// --- What was copied. Each kind: its symbol, its tint (Theme.hue), its name.
export const CLIPS = {
	text: ["notes", "blue", "Text"], link: ["link", "sky", "Link"], code: ["code", "teal", "Code"],
	colour: ["palette", "pink", "Colour"], picture: ["image", "mauve", "Picture"], files: ["draft", "peach", "File"]
};
const two = n => Math.round(n).toString(16).padStart(2, "0");

/** "#89b4fa", "rgb(137, 180, 250)" or "hsl(217 92% 76%)" as { r, g, b, a } from 0 to 1, or null. */
export function colour(text) {
	const t = (text || "").trim().toLowerCase();
	let m = /^#([0-9a-f]{3,4}|[0-9a-f]{6}|[0-9a-f]{8})$/.exec(t);
	if (m) {
		const h = m[1].length < 5 ? [...m[1]].map(c => c + c).join("") : m[1], at = i => parseInt(h.slice(i, i + 2), 16) / 255;
		return { r: at(0), g: at(2), b: at(4), a: h.length > 6 ? at(6) : 1 };
	}
	m = /^(rgb|hsl)a?\(\s*([\d.]+)(?:deg)?[\s,]+([\d.]+)(%?)[\s,]+([\d.]+)%?(?:[\s,/]+([\d.]+)(%?))?\s*\)$/.exec(t);
	if (!m) return null;
	const a = m[6] === undefined ? 1 : Math.min(1, Number(m[6]) / (m[7] ? 100 : 1)), [x, y, z] = [m[2], m[3], m[5]].map(Number);
	if (m[1] === "rgb") { const of = m[4] ? 100 : 255; return x > of || y > of || z > of ? null : { r: x / of, g: y / of, b: z / of, a }; }
	if (y > 100 || z > 100) return null;
	const s = y / 100, l = z / 100, f = n => {
		const k = (n + x / 30) % 12;
		return l - s * Math.min(l, 1 - l) * Math.max(-1, Math.min(k - 3, 9 - k, 1));
	};
	return { r: f(0), g: f(8), b: f(4), a };
}
/** A colour as hex, RGB and HSL. */
export function written(c) {
	const [r, g, b] = [c.r, c.g, c.b].map(v => Math.round(v * 255)), high = Math.max(c.r, c.g, c.b), low = Math.min(c.r, c.g, c.b),
		d = high - low, l = (high + low) / 2;
	const h = !d ? 0 : high === c.r ? ((c.g - c.b) / d + 6) % 6 : high === c.g ? (c.b - c.r) / d + 2 : (c.r - c.g) / d + 4;
	const s = !d ? 0 : d / (1 - Math.abs(2 * l - 1)), part = c.a < 1 ? Math.round(c.a * 100) / 100 : null;
	return [["Hex", "#" + two(r) + two(g) + two(b) + (part === null ? "" : two(c.a * 255))],
		["RGB", part === null ? `rgb(${r}, ${g}, ${b})` : `rgba(${r}, ${g}, ${b}, ${part})`],
		["HSL", `hsl(${Math.round(h * 60)} ${Math.round(s * 100)}% ${Math.round(l * 100)}%${part === null ? "" : " / " + part})`]];
}

// Signs of code that prose never has. One match is enough.
const CODE = [
	/^(?:#!|#include\b|<\?xml|<!doctype|@import\b)/i,
	/^(?:export\s+)?(?:const|let|var)\s+(?:[\w$]+|[{[][^=]*)\s*(?::[^=]+)?=/,
	/^(?:export\s+)?(?:default\s+)?(?:async\s+)?(?:function|interface|enum)\b[^.]*[({]/,
	/^(?:pub\s+)?(?:fn|struct|impl|mod|trait)\s+[\w<]+.*[{(;]/, /^use\s+\w+::/, /^(?:async\s+)?def\s+\w+\s*\(/, /^class\s+\w+\s*[({:]/,
	/^import\s+(?:[\w{*].*\sfrom\s+)?["'][^"']+["']/, /^import\s+[\w.]+(?:\s+as\s+\w+)?$/, /^from\s+[\w.]+\s+import\b/,
	/^select\s.+\sfrom\s/i, /^(?:sudo|cd|npm|cargo|curl|docker|pacman|systemctl|ssh|mkdir|chmod|grep|sed)\s+[-~./\w]/,
	/^git\s+(?:add|clone|commit|push|pull|log|diff|status|switch|checkout|rebase|merge|fetch)\b/,
	/<(\w+)[^<>]*>.*<\/\1>/, /=>/, /\w\([^()]*\)\s*[{;]/, /[{[]\s*"[\w-]+"\s*:/, /;\s*[}\w$].*;\s*$/, /[!=]==|&&|\|\|/, /^[\w.-]+\s*[:=]\s*[^;]+;$/
];
const spoken = s => { try { return decodeURIComponent(s); } catch (e) { return s; } };
const last = path => path.replace(/\/+$/, "").split("/").pop() || "/";

/** The paths in what was copied, if it is files and nothing else. */
export function paths(text) {
	const all = (text || "").trim().split(/\s+/);
	if (all[0].startsWith("file://")) { const files = all.map(path); return files.includes("") ? [] : files; }
	const lines = (text || "").trim().split(/\r?\n/);
	return lines.every(l => /^(?:~|\/[\w.@ -]+)(?:\/[^/\n]+)+\/?$/.test(l)) ? lines : [];
}
/** What a copy is, and its words in the list: { kind, title, about }. */
export function clip(text, format) {
	const t = (text || "").trim();
	if (format) return { kind: "picture", title: format.toUpperCase() + " picture", about: "" };
	if (colour(t)) return { kind: "colour", title: t, about: "" };
	const link = /^(?:(?:https?|ftp):\/\/|www\.)([^\s/?#]+)([^\s]*)$/i.exec(t);
	if (link)
		return {
			kind: "link", title: link[1].replace(/^www\./i, "").replace(/^[^@]*@/, ""), about: link[2].length > 1 ? spoken(link[2]) : ""
		};
	const files = paths(t);
	if (files.length)
		return {
			kind: "files", title: last(files[0]), about: files.length > 1 ? "and " + (files.length - 1) + " more" : folderOf(files[0])
		};
	return { kind: CODE.some(c => c.test(t)) ? "code" : "text", title: t.replace(/\s+/g, " ") || "Empty", about: "" };
}
/** "~/Pictures" for /home/somebody/Pictures/a.png */
export function folderOf(path) { return path.slice(0, path.lastIndexOf("/")).replace(/^\/(?:home|Users)\/[^/]+/, "~") || "/"; }
/** A text in pieces of at most `size` letters, to be laid out one below the other: whole lines, and a line that is longer
    is parted at a space, or anywhere. */
export function pieces(text, size = 1500) {
	const out = [];
	for (let at = 0; ;) {
		if (text.length - at <= size) { out.push(text.slice(at)); return out; }
		let end = text.lastIndexOf("\n", at + size), skip = 1;
		if (end <= at) end = text.lastIndexOf(" ", at + size);
		if (end <= at) { end = at + size; skip = 0; if (/[\ud800-\udbff]/.test(text[end - 1])) end--; }
		out.push(text.slice(at, end)); at = end + skip;
	}
}
/** Counts some thousand letters more of a text, whole words of them, and says how far it is: { at, letters, words, lines }. */
export function tally(text, so = { at: 0, letters: 0, words: 0, lines: 1 }, much = 6000) {
	const space = /\s/g; space.lastIndex = so.at + much;
	const part = text.slice(so.at, space.exec(text)?.index), at = so.at + part.length, count = what => (part.match(what) || []).length;
	return {
		at, letters: so.letters + part.length - count(/[\ud800-\udbff]/g), words: so.words + count(/\S+/g),
		lines: so.lines + count(/\n/g) - (at === text.length && part.endsWith("\n") ? 1 : 0)
	};
}
/** What was counted, as phrases. */
export function measure({ letters: n, words, lines }) {
	return [n === 1 ? "1 letter" : n + " letters", ...(words > 1 ? [words + " words"] : []), ...(lines > 1 ? [lines + " lines"] : [])];
}

// --- Files, by their extension: symbol, tint, name.
const FILES = [
	["png jpg jpeg webp avif gif bmp svg heic tif tiff", "image", "sky", "Picture"],
	["mov mp4 m4v webm mkv avi", "movie", "mauve", "Video"],
	["mp3 flac m4a opus ogg wav", "music_note", "green", "Sound"], ["pdf epub ps", "picture_as_pdf", "red", "PDF"],
	["zip tar gz xz zst bz2 7z rar tgz", "folder_zip", "yellow", "Archive"],
	["csv tsv ods xls xlsx numbers", "table_chart", "green", "Table"],
	["odt doc docx rtf pages", "article", "blue", "Document"], ["odp ppt pptx key", "slideshow", "peach", "Slides"],
	["md txt org tex log rst", "description", "blue", "Text"],
	[
		"rs py js mjs ts jsx tsx hs qml c h cpp hpp go java rb lua sh fish zsh nu nix css html vue swift kt sql patch diff vert frag",
		"code", "teal", "Code"
	],
	["toml yaml yml json jsonl ini conf kdl xml lock desktop service env", "settings", "lavender", "Settings"],
	["ttf otf woff woff2", "font_download", "pink", "Font"],
	["iso img deb rpm appimage", "package_2", "yellow", "Package"]
];
const byEnding = {};
for (const [ends, symbol, hue, word] of FILES) for (const e of ends.split(" ")) byEnding[e] = { symbol, hue, word };
export function file(ext) {
	return byEnding[(ext || "").toLowerCase()] ?? { symbol: "draft", hue: "lavender", word: ext ? ext.toUpperCase() + " file" : "File" };
}
/** How to preview a file: "picture", "page", "film", "code", "text" or "none". An unknown extension may still be text. */
export function look(ext) {
	const w = file(ext).word;
	return /^(?:png|jpe?g|gif|bmp|webp)$/i.test(ext) ? "picture" : /^pdf$/i.test(ext) ? "page" : w === "Video" ? "film"
		: w === "Code" || w === "Settings" || w === "Table" ? "code"
		: ["Sound", "Archive", "Font", "Package", "Document", "Slides", "Picture", "PDF"].includes(w) ? "none" : "text";
}

// --- Sums, for the launcher.
/** The answer to what was typed, or null. Without a leading = (`asked`) the line needs something to work out. */
export function answer(text, asked, context) {
	return asked || asks(text) ? solve(text, context) : null;
}
/** The answer as it is copied. */
export function copied(got) { return got.plain + (got.unit && got.kind !== "time" ? " " + got.unit : ""); }

// --- Emoji on a sheet: the names of the groups, and under each its rows.
export const HEAD = 34;
/**
 * groups: [{ name, list }]. Gives { rows, flat, height }: a row is { y, head, count } or
 * { y, first, cells }, and flat is every emoji in order.
 */
export function sheet(groups, wide, tall) {
	const rows = [], flat = [];
	let y = 0;
	for (const g of groups) {
		if (!g.list.length) continue;
		rows.push({ y, head: g.name, count: g.list.length });
		y += HEAD;
		for (let i = 0; i < g.list.length; i += wide) {
			rows.push({ y, first: flat.length, cells: g.list.slice(i, i + wide) });
			flat.push(...g.list.slice(i, i + wide));
			y += tall;
		}
		y += 6;
	}
	return { rows, flat, height: Math.max(0, y - 6) };
}
/** The row with item number `at`, and the last row that starts at or above y. */
export function rowOf(rows, at) { return rows.findIndex(r => r.cells && at >= r.first && at < r.first + r.cells.length); }
export function rowAt(rows, y) {
	let low = 0, high = rows.length - 1;
	while (low < high) { const mid = (low + high + 1) >> 1; if (rows[mid].y <= y) low = mid; else high = mid - 1; }
	return low;
}
/** One row up or down: the same column, or the end of a shorter row. */
export function across(rows, at, by) {
	const from = rowOf(rows, at);
	if (from < 0) return at;
	for (let i = from + by; i >= 0 && i < rows.length; i += by)
		if (rows[i].cells) return rows[i].first + Math.min(at - rows[from].first, rows[i].cells.length - 1);
	return at;
}
/** The first item of the next group; backwards, first the start of this group, then of the one before. */
export function group(rows, at, by) {
	const heads = rows.map((r, i) => r.head !== undefined ? rows[i + 1].first : -1).filter(f => f >= 0);
	return by > 0 ? heads.find(f => f > at) ?? at : [...heads].reverse().find(f => f < at) ?? 0;
}

/** A row's identity: a window or a copy by its number, the rest by id or name. */
export function same(row) {
	return !row ? "" : row.win ? "window " + row.win : row.copy ? "copy " + row.copy : row.id || row.name + "\n" + (row.about ?? "");
}
/** Where the chosen row is after the spots changed. `held` is "" for the first spot, which stays the first.
    If the row is gone, the next of its kind takes over, or else the last. */
export function kept(spots, at, held) {
	const there = held ? spots.findIndex(s => same(s.row) === held) : -1;
	if (there >= 0) return there;
	const kind = /^(?:window|copy) /.exec(held)?.[0], is = s => same(s?.row).startsWith(kind);
	if (kind && !is(spots[at])) { const last = spots.map(is).lastIndexOf(true); if (last >= 0) return last; }
	return Math.max(0, Math.min(at, spots.length - 1));
}

/** The nearest spot in that direction, or the same one at the edge. Spots are { x, y, w, h }. */
export function toward(spots, at, dx, dy) {
	const from = spots[at];
	if (!from) return 0;
	const cx = from.x + from.w / 2, cy = from.y + from.h / 2;
	let best = at, near = Infinity;
	spots.forEach((s, i) => {
		const x = s.x + s.w / 2 - cx, y = s.y + s.h / 2 - cy;
		// Sideways only within the row; up and down first what lies straight above or below, then the nearest row.
		const beside = Math.max(0, s.x - from.x - from.w, from.x - s.x - s.w);
		const far = dx ? (Math.abs(y) < 6 && x * dx > 1 ? Math.abs(x) : Infinity)
			: y * dy > 6 ? beside * 1000 + Math.abs(y) * 100 + Math.abs(x) : Infinity;
		if (far < near) { near = far; best = i; }
	});
	return best;
}
