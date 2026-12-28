// The layout of Yoake and Susuki on the lock (door/places/ukiyo.mjs) on every shape of screen:
// node w-door-ukiyo.mjs REPO. With SHOTS it prints the rooms and inks for w-door-ukiyo to measure.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
const places = `${process.argv[2]}/quickshell/.config/quickshell/island/door/places`;
const { yoake, susuki, lights, beside, across, discs, BUDS, BIRD, ENDS } = await import(`file://${places}/ukiyo.mjs`);
const { moon, on } = await import(`file://${places}/../place.mjs`);

if (process.env.SHOTS) {
	const inks = name => {
		const s = readFileSync(`${places}/${name}.qml`, "utf8"), all = {};
		for (const k of ["ink", "groundInk"]) all[k] = s.match(new RegExp(`^\\t${k}: (.*)$`, "m"))?.[1];
		return all;
	};
	const out = {};
	for (const shot of process.env.SHOTS.split(";").filter(Boolean)) {
		const [name, size, wall] = shot.split("|"), [w, h] = size.split("x").map(Number), [theme, scene] = wall.split("/"),
			plan = { yoake, susuki }[scene](w, h, !process.env.STILL), root = { day: theme.endsWith("light"), plan };
		const ink = inks(scene[0].toUpperCase() + scene.slice(1)),
			say = text => new Function("day", "plan", "dress", `return ${text}`)(root.day, plan, /gruvbox|rose-pine/.test(theme) ? 1 : 0);
		out[name] = {
			rooms: { timeRoom: plan.timeRoom, fieldRoom: plan.fieldRoom, edgeRoom: plan.edgeRoom }, ink: say(ink.ink),
			ground: say(ink.groundInk ?? ink.ink)
		};
	}
	console.log(JSON.stringify(out));
	process.exit();
}

const cross = (a, b) => a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;
// The gap between a disc and a box.
const apart = (d, b) => Math.hypot(Math.max(b.x - d.x, 0, d.x - b.x - b.width), Math.max(b.y - d.y, 0, d.y - b.y - b.height)) - d.r;
let n = 0;
for (const [w, h] of [
	[1280, 800], [1366, 768], [1920, 1080], [2560, 1440], [3840, 2160], [3440, 1440], [5120, 1440], [1080, 1920], [800, 1280], [1440, 2560],
	[1200, 1200], [1024, 768]
]) for (const living of [true, false]) for (const [name, make] of [["yoake", yoake], ["susuki", susuki]]) {
	const p = make(w, h, living), say = `${name} at ${w}x${h}${living ? "" : ", still"}`, rooms = [p.timeRoom, p.fieldRoom, p.edgeRoom];
	n++;
	for (const r of rooms)
		assert(r.x >= 0 && r.y >= 0 && r.x + r.width <= w + 0.5 && r.y + r.height <= h + 0.5, `${say}: a room is off the screen`);
	assert(
		p.timeRoom.width >= Math.min(w * 0.28, h * 0.45) && p.timeRoom.height >= h * 0.09 && p.fieldRoom.width >= h * 0.35
			&& p.fieldRoom.height >= h * 0.11,
		`${say}: a room is too small`
	);
	for (const [a, b] of [[0, 1], [0, 2], [1, 2]]) assert(!cross(rooms[a], rooms[b]), `${say}: two rooms cross`);
	// The bird asleep, awake and halfway between: whole on the screen, clear of the text, its feet on the branch.
	for (const t of [p.perch, (p.perch + p.near) / 2, p.near]) {
		const at = beside(p.limbs[0], t, 0), s = p.size,
			box = { x: at.x - BIRD.wide * 1.3 * s, y: at.y - BIRD.high * s, width: BIRD.wide * 2.6 * s, height: BIRD.high * s };
		assert(box.x > 0 && box.x + box.width < w && box.y > 0 && at.y < h * 0.8, `${say}: the bird is off the screen`);
		for (const r of rooms) assert(!cross(box, r), `${say}: the bird stands in the text`);
		assert(Math.abs(at.x - p.x) < 0.09 * h, `${say}: the bird is not where the branch is`);
		for (const d of p.discs) {
			// Below the disc at every hour in Yoake; in Susuki most of the disc is seen beside it.
			const far = Math.hypot(at.x - d.x, at.y - BIRD.middle * s - d.y);
			if (name === "yoake") assert(far > d.r + BIRD.middle * s, `${say}: the bird hides the disc`);
		}
	}
	if (living) {
		if (name === "susuki" && !p.tall)
			assert(
				Math.hypot(p.x - p.discs[0].x, p.y - BIRD.middle * p.size - p.discs[0].y) > p.discs[0].r + BIRD.middle * p.size * 0.3,
				`${say}: the bird stands before the disc`
			);
		for (const d of p.discs) for (const r of rooms.slice(0, 2)) assert(apart(d, r) > 0, `${say}: the disc stands in the text`);
	}
	assert(p.near !== p.perch && p.near < 0.95 && p.limbs.every(l => l.curve.every(Number.isFinite)), `${say}: the branch`);
	// Lights: enough of them, each on the screen and out of the way, by night and by day.
	if (name === "susuki") for (const day of [false, true]) {
		const all = lights(p, w, h, day); assert(all.length >= 14, `${say}: only ${all.length} lights`);
		for (const l of all) {
			assert(rooms.every(r => !cross(r, { x: l.x, y: l.y, width: 1, height: 1 })), `${say}: a light in the text`);
			assert(p.discs.every(d => Math.hypot(l.x - d.x, l.y - d.y) > d.r), `${say}: a light on the disc`);
		}
	}
	const seeds = p.limbs.map(l => l.seed); assert.equal(new Set(seeds).size, seeds.length);
}
// The disc has the wallpaper's own numbers, and the branch bends as in its shader.
assert.deepEqual(discs("yoake", 1600, 1000, true)[1], moon({ name: "yoake" }, 1600, 1000, -ENDS, true));
const c = { curve: [0, 0, 10, 0, 20, 0, 30, 0], seed: 1, rough: 0 };
assert(Math.abs(beside(c, 0.5, 4).y - 4) < 1e-9 && Math.abs(on(c.curve, across(c, 15)).x - 15) < 0.1);
// The side stays the same on a branch that stands upright.
const up = { curve: [0, 0, 1, -10, -1, -20, 0.5, -30], seed: 1, rough: 0 },
	sides = [0.05, 0.3, 0.5, 0.7, 0.95].map(t => Math.sign(beside(up, t, 4).x - on(up.curve, t).x));
assert.equal(new Set(sides).size, 1);
for (const b of BUDS) assert(b.on >= 1 && b.at > 0 && b.at < 1);
console.log(`ok: Yoake and Susuki on ${n} screens: the bird beside the disc, nothing in the text`);
