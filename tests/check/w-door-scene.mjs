// Where things are in the wallpapers on every shape of screen: node w-door-scene.mjs REPO
import assert from "node:assert/strict";
const door = `file://${process.argv[2]}/quickshell/.config/quickshell/island/door/`;
const { on, astray, arc, hourArc, scene, own, spot, disc, moon, measure, AIR } = await import(door + "place.mjs");
const { yoake, beside } = await import(door + "places/ukiyo.mjs");
const cross = (a, b) => a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;
const near = (a, b, by = 1e-6) => Math.abs(a - b) <= by;
let n = 0;
for (const [w, h] of [[1280, 800], [1366, 768], [1920, 1080], [2560, 1440], [3840, 2160], [3440, 1440], [5120, 1440], [1080, 1920], [800, 1280], [1440, 2560], [1200, 1200], [1024, 768]]) {
	const say = `${w}x${h}`;
	assert(measure(w, h).unit <= h && measure(w, h).size > 0.0012 * Math.min(w, h), `${say}: the bird is too small`);
	for (const name of ["yoake", "susuki", "garyu", "nagisa", "own"]) for (const living of [true, false]) {
		if (name === "own" && living) continue;
		// The middle of a still picture is the middle of the screen, and it covers all of it.
		if (!living) {
			for (const aspect of [1.6, 0.6, 3]) {
				const m = spot(name, false, aspect, w, h, 0.5, 0.5), a = spot(name, false, aspect, w, h, 0, 0),
					b = spot(name, false, aspect, w, h, 1, 1);
				assert(
					near(m.x, w / 2) && near(m.y, h / 2) && a.x <= 1e-6 && a.y <= 1e-6 && b.x >= w - 1e-6 && b.y >= h - 1e-6,
					`${say} ${name}: the picture does not cover the screen`
				);
			}
		}
		// At the shape it was drawn for, a living wallpaper matches the still one.
		if (living && name !== "own") for (const [u, v] of [[0.2, 0.3], [0.79, 0.4]]) {
			const p = spot(name, true, 1.6, 1600, 1000, u, v), q = spot(name, false, 1.6, 1600, 1000, u, v);
			assert(near(p.x, q.x, 1e-6) && near(p.y, q.y, 1e-6), `${name}: living and still are not one`);
		}
		for (let hour = 0; hour < 24; hour += 0.5) {
			const d = disc(name === "own" ? null : { name, light: hour > 6 && hour < 18 }, living, 1.6, w, h, hourArc(hour)); n++;
			assert(
				d.r > 0 && d.x > 0 && d.x < w && d.y > -d.r && d.y < h && /^#[0-9a-f]{6}$/.test(d.colour),
				`${say} ${name} at ${hour}: the desktop would go into nowhere`
			);
		}
	}
	// The user's own picture: the branch, the bird and the text keep out of each other's way.
	const p = yoake(w, h, false);
	for (const room of [p.timeRoom, p.fieldRoom])
		assert(
			room.x >= 0 && room.y >= 0 && room.x + room.width <= w && room.y + room.height <= h && room.height >= h * 0.09,
			`${say}: a room is off the screen or too small`
		);
	assert(!cross(p.timeRoom, p.fieldRoom), `${say}: the rooms cross`);
	for (const at of [p.perch, p.near]) {
		const b = beside(p.limbs[0], at, 0),
			box = { x: b.x - 80 * p.size, y: b.y - 150 * p.size, width: 160 * p.size, height: 155 * p.size };
		assert(box.x > 0 && box.x + box.width < w && box.y > 0, `${say}: the bird is off the screen`);
		assert(!cross(box, p.timeRoom) && !cross(box, p.fieldRoom), `${say}: the bird stands in the text`);
	}
}
assert.equal(arc(12), 0); assert.equal(arc(0), 0); assert.equal(arc(6), -1); assert(arc(17.9) > 0.95); assert.equal(hourArc(6), -0.85);
const c = [0, 0, 10, 0, 20, 0, 30, 0]; assert(near(on(c, 0.5).x, 15, 1e-9)); assert.equal(Math.abs(astray(0, 3)), 0);
// Only our own pictures are living scenes, wherever the folder lies.
assert.deepEqual(scene("/home/mika/wallpapers/ukiyo-light/susuki.png"), { name: "susuki", theme: "ukiyo-light", light: true, dress: 0 });
assert.deepEqual(scene("/home/mika/wallpapers/rose-pine/garyu.png"), { name: "garyu", theme: "rose-pine", light: false, dress: 1 });
assert.deepEqual(own("gruvbox-light"), { name: "yoake", theme: "gruvbox-light", light: true, dress: 1 });
assert.equal(own("somebodys").name, "nagisa");
for (
	const other of [
		"", null, "/home/mika/Pictures/Wallpapers/yoake.png", "/home/mika/wallpapers/dark/cat.png", "/x/wallpapers/ukiyo/yoake.png.jpg"
	]
) assert.equal(scene(other), null);
assert.equal(moon({ name: "garyu" }, 1920, 1080, 0, true), null);
for (const t of ["dark", "light", "ukiyo", "ukiyo-light", "rose-pine", "rose-pine-light", "gruvbox", "gruvbox-light"]) assert.equal(Object.keys(AIR[t]).join(), "flake,drop,mist");
console.log(`ok: ${n} discs and 12 screens: the picture covers each, and nothing stands in the text`);
