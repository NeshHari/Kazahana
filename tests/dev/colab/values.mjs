// The values that each shader gets in the notebook, for a screen of 1920x1080 and for 3840x2160.
// Each shader fills the whole screen, whatever its size is in the island, so that the times can be
// compared and show the most it can cost. Only the bubbles and the last item, the whole desktop at
// once, have their real size. ./pack puts this into the zip.
//
//   node values.mjs        all of it, as JSON
//
// An item is { name, about, over, rings?, parts }. A part is { shader, at, size, set, with }:
// one draw, `at` and `size` in pixels, `set` by the names in the shader, `with` the
// pictures it reads. A part with `into` is drawn into a picture of that name instead of the
// screen, and later parts can read it. Items are drawn over the picture `over`. The
// pictures are drawn by our own wallpapers' shaders, so that no picture has to be in the zip.
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { SPLASH, CALM, RIPPLE } from "../../../seseragi/water.mjs";
import { landed, falling, reach } from "../../../seseragi/effects/plunge.mjs";
import { opened } from "../../../seseragi/effects/wash.mjs";
import { shadows } from "../../../seseragi/effects/effects.mjs";
import * as Uneri from "../../../seseragi/effects/uneri.mjs";

const W = 1920, H = 1080, R = W / H;
const base = [0.07, 0.07, 0.11, 0.95], rim = [0.44, 0.44, 0.44, 0.44], accent = [0.8, 0.65, 0.97, 1], pink = [0.95, 0.55, 0.66, 1],
	blue = [0.54, 0.71, 0.98, 1], white = [1, 1, 1, 1], black = [0, 0, 0, 1], none = [0, 0, 0, 0];
const { gravity, tension, viscosity, sharpness, kmin, kmax } = SPLASH;
const water = { gravity, tension, viscosity, sharpness, kmin, kmax, calm: CALM, caustic: RIPPLE.caustic };

const scene = (light, more, size) => ({
	light, quality: 1, mistFlow: 0, parallax: 0, partAmt: 0, wakeAmt: 0, sunShift: 0, windBias: 0, dress: 0, area: size, origin: [0.5, 0.5], ...more
});
// Uniforms for the birds in two scenes. Only the lock and the login set them; on the desktop they are all 0 (LivingScene.qml).
const none2 = [0, 0], none4 = [0, 0, 0, 0], homes = {
	nagisa: { perch: none4, tide: 0, raked: 0, ripple: 0, swept: 0, away: 0, hushed: 0, hush: none4 },
	garyu: { perch: none4, nest: none2, warm: 0, glide: 0, stirs: 0, hushed: 0, hush: none4, hush2: none4, before: 0, spines: none2 },
};
const pictures = dots => [
	...["nagisa", "garyu"].flatMap(
		name => [["", [W * dots, H * dots]], ["-large", [960, 540]], ["-small", [360, 202]]].map(
			([end, size]) => ({ name: name + end, shader: name, size, set: scene(0, homes[name], size) })
		)
	),
	{ name: "nagisa-day", shader: "nagisa", size: [W * dots, H * dots], set: scene(1, homes.nagisa, [W * dots, H * dots]) },
];

// The bubbles are those that ../shader-cost measures on a Mac.
const strands = JSON.parse(
	execFileSync(process.execPath, [fileURLToPath(new URL("../shader-cost/strand.mjs", import.meta.url)), "."], { maxBuffer: 1 << 26 })
);
function strand(name, only, dots) {
	return strands.find(s => s.name === name).parts.filter(p => p.shader === only).map(p => ({
		shader: p.shader, at: p.at.map(v => Math.round(v * dots)), size: p.size.map(v => v * dots),
		set: p.set.pixel ? { ...p.set, pixel: p.set.pixel / dots } : p.set,
		with: Object.fromEntries(Object.entries(p.with).map(([k, v]) => [k, v.replace(/^.*\/|\.png$/g, "")])),
	}));
}

// Music for a second and a half, loud in the deep notes, with a beat a moment ago.
function ring() {
	const r = Uneri.ring(), places = new Array(32).fill(0);
	const line = beat => JSON.stringify([
		620, 700, beat, ...Array.from({ length: Uneri.BANDS }, (_, i) => Math.round(520 + 380 * Math.sin(i * 1.7) * Math.cos(i * 0.6)))
	]);
	for (let i = 0; i < 90; i++) { Uneri.hear(r, line(i === 72 ? 999 : 0)); Uneri.step(r, 1 / 60); }
	r.drops.forEach((d, i) => {
		if (!d.on) return;
		const far = Uneri.reach(r, d.angle) + d.out;
		places.splice(4 * i, 3, Math.sin(d.angle) * far, Math.cos(d.angle) * far, d.size);
	});
	return {
		sounds: r.sounds, bass: r.now.slice(0, 6).reduce((a, b) => a + b, 0) / 6, level: r.level * r.sounds, flow: r.flow, drift: r.drift,
		dust: r.sounds,
		nowA: r.now.slice(0, 16), nowB: r.now.slice(16), lateA: r.late.slice(0, 16), lateB: r.late.slice(16), dropsA: places.slice(0, 16),
		dropsB: places.slice(16) };
}

function items(dots) {
	const size = [W * dots, H * dots], pixel = 1 / (H * dots), all = [];
	const item = (name, about, shader, set, more = {}) => all.push({
		name, about, over: more.over ?? "nagisa", ...(more.rings ? { rings: { exact: 0, ...water, ...more.rings } } : {}),
		parts: more.parts ?? [{ shader, at: more.at ?? [0, 0], size: more.size ?? size, set: { area: [W, H], ...set }, with: more.with ?? {} }] });

	// The living wallpapers while a window closes, which is when most of the picture moves. `wakeAmt`
	// is how far a scene is woken: 0 is still, and it swings a little past 1.
	const stirred = { partAmt: 0.8, wakeAmt: 1, mistFlow: 1.2, sunShift: 0.6, windBias: 0.8, parallax: -0.3, origin: [0.3, 0.7] };
	for (
		const [name, about] of [
			["garyu", "a sleeping dragon"], ["nagisa", "a shore from above"], ["yoake", "ridges over a lake"], ["susuki", "silver grass"]
		]
	)
		for (const [light, when] of [[0, "night"], [1, "day"]])
			item(`${name}-${when}`, `${about}, by ${when}`, name, scene(light, { ...stirred, ...homes[name] }, size));
	// The nearest blades of susuki again, which the lock draws in front of what stands in the grass
	// (door/places/Meadow.qml). Here they cover the whole picture.
	for (const [light, when] of [[0, "night"], [1, "day"]])
		item(
			`meadow-${when}`, `the nearest grass, drawn in front, by ${when}`, "meadow",
			scene(light, { ...stirred, room: [0, 0, 1, 1], tuft: [R / 2 - 0.185, 0.095, 1, 0] }, size), light ? { over: "nagisa-day" } : {}
		);

	// The liquid of the island, and what moves in it.
	const boxes = {
		a: [560, 60, 800, 120], b: [620, 190, 320, 260], c: [980, 188, 330, 420], d: [300, 470, 420, 330], e: [740, 640, 460, 300],
		f: [1330, 560, 380, 380], radiusA: 60, radiusB: 40, radiusC: 60, radiusD: 50, radiusE: 70, radiusF: 90,
		reachB: 90, reachC: 90, reachD: 110, reachE: 110, reachF: 110, volume: 1, shadeSize: 48, shadeDrop: 16, color: base, edge: rim,
		shade: [0, 0, 0, 0.6] };
	const tones = [accent, base, pink, base, blue], toned = Object.fromEntries("BCDEF".split("").map((k, i) => [`tone${k}`, tones[i]]));
	item("pool", "six boxes of one liquid", "pool", { ...boxes, ...toned, toned: 1 });
	item("pool-more", "eleven boxes of one liquid", "pool-more", {
		...boxes, ...Object.fromEntries("BCDEF".split("").map(k => [`tone${k}`, base])), toned: 0,
		four: [80, 80, 300, 160, 90, 300, 180, 140, 1420, 90, 380, 150, 1500, 290, 260, 220], last: [60, 860, 640, 140], moreRadius: 40,
		moreReach: 90 });
	item("bead", "a drop being stretched", "bead", { ink: accent, strain: 0.62, lead: 0.7 });
	const pour = {
		headX: 1360, headY: 560, headW: 380, headH: 300, headR: 150, tailX: 480, tailY: 480, tailW: 300, tailH: 170, tailR: 170, thread: 90,
		reach: 340, wideX: 0, wideY: 0, originX: 0, originY: 0, wide: W, high: H
	};
	item(
		"poured", "the light under a button, on its way to the next", "poured",
		{ ...pour, glow: 0.4, glowSize: 40, dye: 0.6, color: accent, end: blue, was: pink, wasEnd: accent, trail: pink }
	);
	item("dipped", "text over that light", "dipped", { ...pour, solid: 1, beside: white, over: base }, { with: { source: "nagisa" } });
	item(
		"ooze", "a window landing", "ooze",
		{
			corner: 10, spread: 0, hasPicture: 1, lean: [0.3, 0.1], ink: [0.4, 0.33, 0.49, 0.5], shine: [0.7, 0.7, 0.7, 0.7], shade: black,
			bare: base, disc: [1010, 550, 800, 70], along: [1, 0, 800], sides: [1, 1, W - 2, H - 2], seen: [1, 1, W - 2, H - 2], meet: 100,
			high: 0.35, gather: 1
		},
		{ with: { picture: "garyu" } }
	);
	item(
		"lens", "a window carried in a ball", "lens",
		{
			roundness: 1, midst: [0.5, 0.5], fit: [1, 1], body: [960, 960], sway: [-60, 10], drawn: [0.09, 0.03], pear: [-0.03, 0.02],
			tint: accent, edge: rim, shade: [0, 0, 0, 0.5], shadeSize: 60, shadeDrop: 24, settled: 0
		},
		{ with: { picture: "garyu" } }
	);
	item("blur", "one of the two passes of a blur", "blur", { strideUV: [40 / (12 * W), 0] }, { with: { picture: "garyu" } });

	// The bubbles, as large as they are in use.
	item("soap", "the strand of bubbles", "", {}, { parts: strand("strand", "soap", dots) });
	item("soap-runs", "two bubbles merging", "", {}, { parts: strand("strand-runs", "soap", dots) });
	item("spray", "the droplets of a burst bubble", "", {}, { parts: strand("strand-drops", "spray", dots) });

	// Water. The row of slopes that these two read is drawn first, and counted.
	const corner = Math.hypot(R / 2, 0.98) + 0.25, unit = 2.26 * 1.66 / corner,
		both = { before: "garyu", after: "nagisa", soft: "nagisa", softBefore: "garyu" };
	const ripple = {
		depth: 0, dim: 0.1, part: 0.45, had: 1, bend: 0.014, ratio: R, at: [0.5, 0.02], beforeFit: [1, 1], afterFit: [1, 1], ground: base,
		softHad: 0, burst: 0, turned: 0, sink: 1, speck: pixel, spot: [0.5, 0.5, 0.25, 0.25], seat: [0, 0, 1, 1],
		seedA: [0.54, 0.84, -0.42, 0.91], seedB: [-0.99, 0.14], pace: unit / 10, echo: 0.6, split: 0.6,
		...Object.fromEntries("ABCDEF".split("").map(k => [`drop${k}`, [0, 0, 0]]))
	};
	item(
		"ripple", "from one wallpaper to the next", "ripple", ripple, { rings: { width: 2048, time: 0.45 * 1.66, reach: 10 }, with: both }
	);
	// Out of a bubble in the middle that is half as high as the screen, as Ripple.qml has it.
	const part = 0.45, far = Math.hypot(R / 2, 0.5), edge = 0.25 + (far + 0.15) * part,
		sink = (t => t * t * (3 - 2 * t))(Math.min(1, (edge - 0.25) / 0.25)), k = 0.5 + 0.5 * sink;
	item("ripple-burst", "a wallpaper spreading from its bubble", "ripple", {
		...ripple, burst: 1, bend: 0.021, sink, spot: [0.5, 0.5, 0.25, edge], seat: [0.5 - k / 2, 0.5 - k / 2, k, k],
		pace: 2.26 * 1.66 / (far + 0.15) / 10,
		...Object.fromEntries("ABCDEF".split("").map((d, i) => [
			`drop${d}`, [(edge + 0.1) * Math.cos(i), (edge + 0.1) * Math.sin(i), 0.03]
		])) }, { rings: { width: 2048, time: part * 1.66, reach: 10 }, with: both });
	item(
		"wash", "a new theme spreading", "wash",
		{
			part: [0, 0, R, 1], ratio: R, pixel, ...opened(0.22, Math.hypot(R / 2, 0.98), { radius: 0.064, sway: 0 }), below: 0.064,
			turn: 0, clock: 0.6, old: 1, cast_: 1, at: [R / 2, 0.02], color: accent, shine: [0.9, 0.9, 0.9, 0.92], shade: [0, 0, 0, 0.5]
		},
		{ over: "nagisa-day", with: { before: "garyu" } }
	);

	// The effects.
	const at = [R / 2, 0.5], end = Math.hypot(...at),
		still = {
			front: 0, hollow: 0, tall: 1, film: 0, far: 0, bead: 0, drawn: 0, bulge: 0, falling: 0, lift: 0, head: [0, 0, 0],
			tail: [0, 0, 0]
		};
	const paint = {
		pixel, at, lean: [0, 1], count: 15, turn: 0.4, color: [0.5, 0.4, 0.6, 0.62], next: [0.6, 0.35, 0.42, 0.62],
		shine: [0.92, 0.92, 0.92, 0.92], shade: [0, 0, 0, 0.9], under: [0, 0, 0, 0.9]
	};
	const { thick, ...runs } = landed(0.3, end), air = { falling: 1, ...falling(0.6, [R / 2, 0.022], at) }, seen = reach(at, runs, air, R);
	item(
		"plunge", "a new accent bursting", "plunge", { ...still, ...paint, ...runs, ...air, part: seen },
		{ at: [seen[0] * H * dots, seen[1] * H * dots].map(Math.round), size: [seen[2] * H * dots, seen[3] * H * dots].map(Math.round) }
	);
	const panel = [160, 160, 1200, 760];
	item(
		"glass", "glass over a wallpaper", "glass",
		{
			radius: 32, otherRadius: 32, reach: 60, band: 32, bend: 60, clarity: 0.8, lively: 0.4, hasPicture: 1, night: 1,
			light: [-0.5, -0.85], box1: panel, box2: [1380, 200, 360, 200], seen: [0, 0, W, H], body: [0.07, 0.07, 0.11, 0.7], rim
		},
		{ over: "garyu", with: { tex: "garyu" } }
	);
	item("rim", "the outline of a selected item", "rim", { radius: 32, thick: 6, color: accent, end: blue }, { over: "garyu" });
	item(
		"sheen", "light passing over a panel", "sheen", { part: 0.5, radius: 32, wide: 380, strength: 0.25, color: white },
		{ over: "garyu" }
	);
	item(
		"depth", "a panel's two shadows", "depth",
		{ radius: 32, hollow: 1, body: panel, far: [0, 30, 40, 0.5], near: [0, 3, 4, 0.2], color: black }, { over: "nagisa-day" }
	);
	item(
		"behind", "the shade behind a panel", "behind", { part: 1, near: 0.16, far: 0.46, middle: [960, 250], color: black },
		{ over: "nagisa-day" }
	);
	item(
		"touch", "where a button was pressed", "touch",
		{
			radius: 32, held: 0.5, speed: 1600, life: 0.62, night: 1, spot: [500, 400], one: [500, 400, 0.15, 1], two: [1300, 700, 0.3, 1],
			three: [900, 200, 0.05, 1], color: white
		}
	);
	item(
		"trail", "the trail of something moving fast", "trail",
		{ radius: 80, hollow: 0, way: [900, 160], body: [960, 520, 520, 360], color: accent }
	);
	item(
		"arrival", "a drop returning to the island", "arrival",
		{
			shore: 160, ends: [120, 1800], middle: 960, heap: 260, wide: 260, swing: 40, one: [600, 420, 46, 0], two: [900, 640, 40, 0],
			three: [1080, 560, 52, 0], four: [1300, 460, 36, 0], five: none, color: accent, edge: rim
		}
	);
	item(
		"uneri", "the ring that moves to music", "uneri",
		{
			...ring(), area: size, unit: 0.24 * H * dots, night: 1, centre: [0.5, 0.5], colour: accent, warm: pink, cool: blue, crest: pink,
			spray: blue, ground: [0.07, 0.07, 0.11, 1], ink: [0.8, 0.84, 0.96, 1]
		}
	);
	const waves = Array.from({ length: 32 }, (_, i) => Math.sin(i * 0.9) * Math.exp(-i / 14));
	item(
		"brim", "the song in the bar", "brim",
		{
			dots, area: [W, 34 * 8], radius: 17 * 8, front: 0.6 * W, source: 0.6 * W, rest: 56, swing: 48, phase: 0.3, spot: 34, reach: 880,
			lean: 0, both: 0, glass: 0, clear: 72, thin: 0.3, pastA: waves.slice(0, 16), pastB: waves.slice(16), color: accent, deep: blue,
			shine: white, film: rim
		},
		{ size: [W * dots, 34 * 8 * dots].map(Math.round) }
	);
	item(
		"kasa", "a bar that fills, mid-wave", "kasa",
		{
			dots, area: [W, 40 * 8], radius: 10 * 8, front: 0.6 * W, depth: 5 * 8, loose: 0.8, lean: 0.4, bow: 0.2, lit: 0.5, drip: 0,
			glass: 0, mark: -1, waves: waves.slice(0, 16), color: [0.27, 0.27, 0.35, 1], shine: [0.55, 0.57, 0.68, 1],
			gleam: [0.8, 0.84, 0.96, 0.42], beyond: [0.98, 0.7, 0.53, 1], to: [0.4, 0.45, 0.6, 1]
		}
	);
	item(
		"bowl", "a focus session as a tide in a round glass", "bowl",
		{
			dots, area: [H, H], reach: 0.43 * H, thick: 0.05 * H, gap: 14, level: 0.05 * H, lean: 0.03, swell: 8, phase: 2, ripple: 10,
			beat: 4, clear: 0.16, lens: 16, gloss: 0.8, glow: 0.14, stream: 4, drop: [0, 0.2 * H, 24, 1], color: accent, deep: blue,
			shine: white, film: rim
		},
		{ size: [H * dots, H * dots].map(Math.round) }
	);

	// All of the desktop in one frame, each as large and in the order as in use: the wallpaper
	// that moves, its small copy blurred across and down, the veil, a panel of the island with its
	// shadow and its glass, the light under a button on its way to the next, the line round a
	// field, and the bubbles, which come while the panel is still going.
	const whole = (shader, set, more = {}) => ({
		shader, at: (more.at ?? [0, 0]).map(v => v * dots), size: (more.size ?? [W, H]).map(v => v * dots),
		set: { area: more.size ?? [W, H], ...set }, with: more.with ?? {}, ...(more.into ? { into: more.into } : {})
	});
	const soft = [240, 135], open = [700, 520], left = (W - open[0]) / 2, { far: below, near } = shadows(1),
		room = Math.ceil(12 + below[2] * 2.6);
	const liquid = { at: [left - 60, 0], size: [open[0] + 120, 8 + open[1] + 60] }, body = [60, 8, ...open], pill = [310, 8, 200, 34];
	const button = [left + 24, 90, 150, 36], next = [left + 24, 134, 150, 36],
		light = { at: [button[0] - 25, button[1] - 25], size: [200, 130] };
	const halves = ([x, y, w, h], name) => ({
		[`${name}X`]: x + w / 2, [`${name}Y`]: y + h / 2, [`${name}W`]: w / 2, [`${name}H`]: h / 2, [`${name}R`]: 9
	});
	all.push({ name: "desktop", about: "wallpaper, blur, island and bubbles, one after the other", over: "garyu", parts: [
		whole("garyu", scene(0, { ...stirred, ...homes.garyu }, size)),
		whole("blur", { strideUV: [7 / (12 * soft[0]), 0] }, { size: soft, with: { picture: "garyu-small" }, into: "across" }),
		whole("blur", { strideUV: [0, 7 / (12 * soft[1])] }, { size: soft, with: { picture: "across" }, into: "haze" }),
		whole("behind", { part: 1, near: 0.16, far: 0.46, middle: [W / 2, 8 + open[1] / 2], color: black }),
		whole(
			"depth", { radius: 16, hollow: 1, body: [room, room, ...open], far: below, near, color: black },
			{ at: [left - room, 8 - room], size: [open[0] + 2 * room, open[1] + 2 * room + 14] }
		),
		whole("pool", {
			...Object.fromEntries("abcdef".split("").map(k => [k, none])),
			...Object.fromEntries("ABCDEF".split("").map(k => [`radius${k}`, 0])),
			...Object.fromEntries("BCDEF".split("").flatMap(k => [[`reach${k}`, 26], [`tone${k}`, base]])),
			a: pill, radiusA: 17, c: body, radiusC: 16, volume: 1, toned: 0, shadeSize: 34, shadeDrop: 10, color: base, edge: rim, shade: none }, liquid),
		whole(
			"glass",
			{
				box1: body, radius: 16, box2: pill, otherRadius: 17, reach: 26, band: 16, bend: 30, clarity: 0.85, lively: 0, hasPicture: 1,
				night: 1, light: [-0.51, -0.86], seen: [-liquid.at[0], 0, W, H], body: base, rim
			},
			{ ...liquid, with: { tex: "haze" } }
		),
		whole(
			"poured",
			{
				...halves(next, "head"), ...halves(button, "tail"), thread: 14, reach: 30, wideX: 0, wideY: 0, originX: light.at[0],
				originY: light.at[1], wide: light.size[0], high: light.size[1], glow: 0.4, glowSize: 7, dye: 1, color: accent, was: accent,
				end: blue, wasEnd: blue, trail: pink
			},
			light
		),
		whole("rim", { radius: 9, thick: 1.5, color: accent, end: blue }, { at: [left + 200, 90], size: [476, 40] }),
		...strand("strand", "soap", dots),
	] });
	return all;
}

const screens = {};
for (const dots of [1, 2]) screens[`${W * dots}x${H * dots}`] = { pictures: pictures(dots), items: items(dots) };
console.log(JSON.stringify({ meshes: { susuki: [64, 40], meadow: [32, 20] }, screens }));
