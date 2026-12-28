// The layout of Garyu and Nagisa on the lock (door/places/shore.mjs): node w-door-cat.mjs REPO
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
// With SHOTS (as for w-door-scene.qml) it prints where the text is in each picture, and in which ink, for w-door-cat.
const repo = process.argv[2], island = repo + "/quickshell/.config/quickshell/island", read = f => readFileSync(repo + f, "utf8");
const { garyu, nagisa, onArch, shows, stir, ARCHES, STONE } = await import(`file://${island}/door/places/shore.mjs`);
const { spot } = await import(`file://${island}/door/place.mjs`);

if (process.env.SHOTS) {
	const at = {};
	for (const [name, size, wall] of process.env.SHOTS.split(";").filter(Boolean).map(s => s.split("|"))) {
		const [w, h] = size.split("x").map(Number), [theme, scene] = wall.split("/"), p = (scene === "garyu" ? garyu : nagisa)(w, h);
		const qml = readFileSync(`${island}/door/places/${scene[0].toUpperCase() + scene.slice(1)}.qml`, "utf8"),
			ink = k => {
				const say = new RegExp(`^\\t${k}: (day \\?.+)$`, "m").exec(qml)?.[1];
				return say && new Function("day", "dress", `return ${say}`)(theme.endsWith("light"), /rose-pine|gruvbox/.test(theme) ? 1 : 0);
			};
		at[name] = {
			ink: ink("ink"), ground: ink("groundInk") ?? ink("ink"),
			rooms: { timeRoom: p.timeRoom, fieldRoom: p.fieldRoom, edgeRoom: p.edgeRoom }
		};
	}
	console.log(JSON.stringify(at)); process.exit();
}

// The shaders have the same numbers as shore.mjs.
const dragon = read("/seseragi/shaders/garyu.frag"), beach = read("/seseragi/shaders/nagisa.frag"),
	scene = read("/seseragi/LivingScene.qml");
for (const [name, a] of [["great", ARCHES[0]], ["second", ARCHES[1]]]) {
	const m = new RegExp(`${name} = place\\(vec2\\(([-.\\d]+) - [^,]*, ([.\\d]+)\\), ([.\\d]+), ([.\\d]+), ([.\\d]+)\\)`).exec(dragon);
	assert(m, `garyu.frag has its ${name} arch in another way now`);
	assert.deepEqual(m.slice(1).map(Number), [a.x, a.y, a.r, a.w, a.along], `the ${name} arch is somewhere else in garyu.frag`);
}
const stone = /STONES\[3\] = vec2\[3\]\(vec2\(([.\d]+), ([.\d]+)\)/.exec(beach), size = /SIZES\[3\] = float\[3\]\(([.\d]+)/.exec(beach);
assert.deepEqual(
	[stone?.[1], stone?.[2], size?.[1]].map(Number), [STONE.x, STONE.y, STONE.r], "the great stone is somewhere else in nagisa.frag"
);
// A uniform that the scene does not pass on would silently stay 0.
for (const [name, text] of [["garyu", dragon], ["nagisa", beach]]) {
	const own = text.slice(text.indexOf("vec2 origin;"), text.indexOf("\n};")).matchAll(/^\t(?:float|vec\d) (\w+);/gm);
	for (const [, n] of own)
		assert(new RegExp(`property (real|vector\\dd) ${n}\\b`).test(scene), `LivingScene.qml has no ${n}, which ${name}.frag reads`);
}

const cross = (a, b) => a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;
let n = 0;
for (const [w, h] of [
	[1280, 800], [1366, 768], [1920, 1080], [2560, 1440], [3840, 2160], [3440, 1440], [5120, 1440], [1080, 1920], [800, 1280], [1440, 2560],
	[1200, 1200], [1024, 768], [1280, 1024]
]) for (const living of [true, false]) for (const [name, make] of [["garyu", garyu], ["nagisa", nagisa]]) {
	if (!living && !shows(w, h)) continue;
	const p = make(w, h, living), say = `${name} on ${w}x${h}${living ? "" : ", still"}`, rooms = ["timeRoom", "fieldRoom", "edgeRoom"];
	n++;
	for (const r of rooms)
		assert(p[r].x >= 0 && p[r].y >= 0 && p[r].x + p[r].width <= w && p[r].y + p[r].height <= h, `${say}: ${r} is off the screen`);
	assert(
		p.timeRoom.width >= Math.min(w * 0.28, h * 0.42) && p.fieldRoom.width >= Math.min(w * 0.4, h * 0.36)
			&& p.fieldRoom.height >= h * 0.1,
		`${say}: a room is too small`
	);
	for (const [i, a] of rooms.entries()) for (const b of rooms.slice(i + 1)) assert(!cross(p[a], p[b]), `${say}: ${a} and ${b} cross`);
	for (const s of p.seats) {
		const at = p.arch ? onArch(p.arch, s.gap, s.v) : s, o = p.at.to(at.x, at.y), k = p.size;
		// Both ways to compute a place in the picture agree.
		const q = spot(name, living, 1.6, w, h, at.x / 1.6 + 0.5, p.arch ? at.y : at.y + 0.5);
		assert(Math.hypot(q.x - o.x, q.y - o.y) < 0.01 && Math.abs(q.k - p.at.k) < 0.01, `${say}: place.mjs has the place elsewhere`);
		const back = p.at.from(o.x, o.y); assert(Math.hypot(back.x - at.x, back.y - at.y) < 1e-9);
		const bird = { x: o.x - 76 * k, y: o.y - 150 * k, width: 152 * k, height: 158 * k };
		assert(bird.x > 0 && bird.x + bird.width < w && bird.y > 0, `${say}: the bird is off the screen`);
		for (const r of rooms) assert(!cross(bird, p[r]), `${say}: the bird stands in ${r}`);
		// Its feet are on the dragon's back, or on the stone.
		if (p.arch) assert(s.v < 1 && s.v > 0.85, `${say}: its feet are not on the scales`);
		else assert(Math.hypot(at.x - STONE.x, at.y - STONE.y) + 20 * k / p.at.k < STONE.r * 0.95, `${say}: its feet are not on the stone`);
	}
}

// How much the letters stir: more with each one typed, less with each one deleted, between 0 and 1, and
// different every time. The same number of letters varies so much that nobody can count them by it.
const many = (count, dice) => {
	let v = 0;
	for (let i = 0; i < count; i++) { const w = stir(v, 1, dice()); assert(w > v && w < 1); v = w; }
	return v;
};
for (let i = 0; i < 200; i++) {
	const v = many(1 + i % 14, Math.random), w = stir(v, -1, Math.random());
	assert(w <= Math.max(v, 0.05) && w > 0);
}
for (const count of [4, 8, 12])
	assert(many(count, () => 0.8) > many(count + 4, () => 0.2), `${count} letters can be told from ${count + 4}`);
console.log(
	`ok: ${n} plans of the dragon's back and the shore: the bird stands on them, nothing stands in the text, and the numbers are the shaders'`
);
