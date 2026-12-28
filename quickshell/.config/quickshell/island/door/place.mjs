// Where things are in the wallpapers on a screen of any shape: sizes, the sun or moon, and any point
// of the picture. There is no Qt in here, so node can test it (tests/check/w-door-scene).

/** The point of a cubic curve at t, and its direction there (dx, dy). */
export function on(c, t) {
	const u = 1 - t, k = [u * u * u, 3 * u * u * t, 3 * u * t * t, t * t * t], v = [3 * u * u, 6 * u * t, 3 * t * t];
	return { x: k[0] * c[0] + k[1] * c[2] + k[2] * c[4] + k[3] * c[6], y: k[0] * c[1] + k[1] * c[3] + k[2] * c[5] + k[3] * c[7],
		dx: v[0] * (c[2] - c[0]) + v[1] * (c[4] - c[2]) + v[2] * (c[6] - c[4]),
		dy: v[0] * (c[3] - c[1]) + v[1] * (c[5] - c[3]) + v[2] * (c[7] - c[5]) };
}

const bent = x => Math.abs(x - Math.floor(x) - 0.5) * 4 - 1;
/** How far a branch strays from its curve at t, as a share of its roughness: brush.vert does the same. */
export function astray(t, seed) { return (bent(t * 2.6 + seed * 0.37) * 0.68 + bent(t * 6.1 + seed * 0.71) * 0.32) * t * (1.35 - t); }

/** The hour as a way across the sky: -1 where the disc rises, 0 at noon and midnight, 1 where it sets. */
export function arc(hour) { const h = (hour + 24) % 24; return h >= 6 && h < 18 ? (h - 12) / 6 : (((h + 12) % 24) - 12) / 6; }

// The colours of snow, rain and fog in each theme.
export const AIR = {
	dark: { flake: "#e8e9ff", drop: "#a9b3e6", mist: "#8d78b4" }, light: { flake: "#ffffff", drop: "#5b6fa3", mist: "#ffffff" },
	ukiyo: { flake: "#f3ecdf", drop: "#b9b1a2", mist: "#7d8096" }, "ukiyo-light": { flake: "#fffdf6", drop: "#4a5a70", mist: "#fbf3e2" },
	"rose-pine": { flake: "#efeaf5", drop: "#b0bbe0", mist: "#8d7ea6" }, "rose-pine-light": { flake: "#fffaf3", drop: "#5c7296", mist: "#fffaf3" },
	gruvbox: { flake: "#f2e5bc", drop: "#a5ae98", mist: "#6f7667" }, "gruvbox-light": { flake: "#fffbe0", drop: "#4c6b66", mist: "#f7f0d2" },
};

// The middle of a round crop of each of our own wallpapers, as shares of its picture, and the zoom: the pagoda under
// the dragon's back, the gulls over the surf, the moon with the grass before it, the sun over the ridges.
const HEARTS = { garyu: [0.29, 0.5, 1.2], nagisa: [0.4, 0.44, 1.3], susuki: [0.31, 0.54, 1.15], yoake: [0.67, 0.44, 1.25] };
/** The round crop of the wallpaper at `path`, or of its small copy: { x, y, close }, or null if it is not one of ours. */
export function heart(path) {
	const h = HEARTS[scene(path)?.name ?? /\/door\/small\/[a-z-]+-([a-z]+)\.jpg$/.exec(path || "")?.[1]];
	return h ? { x: h[0], y: h[1], close: h[2] } : null;
}

// Where the sun or the moon of one of our own wallpapers is on a screen of w by h: { x, y, r, colour },
// or null if the picture has none. `scene` comes from scene(), `arc` from hourArc(). A still picture shows
// noon, cropped to the screen. Each colour is there twice, for `dress` 0 and 1. The numbers are those of
// seseragi/shaders/yoake.frag and susuki.frag.
const DISC = {
	yoake: { x: 0.67, dx: 0.08, y: 0.31, dy: 0.045, r: 0.098, night: ["#f2e8cf", "#eedfb4"], day: ["#d9472b", "#c9492a"] },
	susuki: { x: 0.29, dx: 0.07, y: 0.49, dy: 0.04, r: 0.172, night: ["#f0e5c8", "#f1d497"], day: ["#cf4a2c", "#cd5120"] },
};
export function moon(scene, w, h, arc, living) {
	const d = DISC[scene?.name];
	if (!d) return null;
	const wide = living ? w / h : 1.6, unit = living ? h : Math.max(w / 1.6, h), a = living ? arc : 0;
	return {
		x: w / 2 + (d.x + d.dx * a - 0.5) * wide * unit, y: h / 2 + (d.y + d.dy * a * a - 0.5) * unit,
		r: Math.min(d.r, wide * 0.24) * unit, colour: (scene.light ? d.day : d.night)[scene.dress ?? 0],
	};
}

/** Sizes on a screen of w by h: `unit` is its height (less on an upright screen), and `size` how
 *  many pixels one unit of the logo is, for the bird. */
export function measure(w, h) {
	const tall = w < h * 1.4, unit = tall ? Math.min(h * 0.62, w * 1.02) : h;
	return { unit, size: unit * (tall ? 0.0021 : 0.00192), tall };
}

// The folders in ~/wallpapers, one for each theme: the scene it is drawn for, and which of the scene's two sets of
// colours it has (LivingScene.dress). Those that end in "light" are by day.
const FOLDERS = {
	dark: ["nagisa", 0], light: ["nagisa", 0], ukiyo: ["yoake", 0], "ukiyo-light": ["yoake", 0],
	"rose-pine": ["nagisa", 1], "rose-pine-light": ["nagisa", 1], gruvbox: ["yoake", 1], "gruvbox-light": ["yoake", 1],
};
/** Which of our own scenes a picture is: { name, theme, light, dress }, or null. */
export function scene(path) {
	const m = /\/wallpapers\/([a-z-]+)\/(yoake|susuki|garyu|nagisa)\.png$/.exec(path || "");
	return m && FOLDERS[m[1]] ? Object.assign(own(m[1]), { name: m[2] }) : null;
}
/** The small copy of one of our own wallpapers, or null: door/small/THEME-NAME.jpg, 640 wide, from wallpapers/draw. To
 *  show the file itself that small, all of it has to be unpacked first: up to half a second. */
export function small(path) {
	const s = scene(path);
	return s && ["garyu", "nagisa"].includes(s.name) === (FOLDERS[s.theme][0] === "nagisa") ? `door/small/${s.theme}-${s.name}.jpg` : null;
}
/** The scene a theme is drawn for, in place of a picture that cannot be read. */
export function own(theme) {
	const [name, dress] = FOLDERS[theme] ?? FOLDERS.dark;
	return { name: name, theme: theme, light: theme.endsWith("light"), dress: dress };
}

/** From a point (u, v) of the 16:10 picture in wallpapers/, as shares from 0 to 1, to pixels of a screen
 *  of w by h. Each living scene adapts to the shape of the screen in its own way (see the first lines
 *  of main() in its shader); a still picture, `aspect` wide for 1 high, is cropped to it. */
export function spot(name, living, aspect, w, h, u, v) {
	const R = w / h;
	if (!living) { const s = Math.max(w / aspect, h); return { x: w / 2 + (u - 0.5) * aspect * s, y: h / 2 + (v - 0.5) * s, k: s }; }
	if (name === "garyu") {
		const zoom = Math.min(1, Math.max(0.62, R / 1.25)), over = 0.62 * (1 - zoom);
		return { x: (((u - 0.5) * 1.6 + over) * zoom / R + 0.5) * w, y: (1 - (1 - v) * zoom) * h, k: zoom * h };
	}
	if (name === "nagisa") {
		const zoom = Math.max(1, 1.3 / R);
		return { x: ((u - 0.5) * 1.6 / zoom / R + 0.5) * w, y: ((v - 0.5) / zoom + 0.5) * h, k: h / zoom };
	}
	return { x: u * w, y: v * h, k: h };
}

/** The hour of the day at `now`, 0 to 24, or the one a test has set. Quickshell gives null for a variable that is not set, and Number(null) is 0. */
export function hour(set, now) { return set && Number.isFinite(Number(set)) ? Number(set) : now.getHours() + now.getMinutes() / 60; }
/** The hour as the living scenes take it: from -0.85 to 0.85 by day, and again by night. */
export function hourArc(h) { return Math.max(-1, Math.min(1, arc(h) * 0.85)); }

// The light of the two scenes without a sun or a moon, its colours for `dress` 0 and 1.
const LIGHTS = {
	garyu: { u: 0.64, v: 0.14, r: 0.07, night: ["#ffb27a", "#f6c177"], day: ["#ffc98f", "#f4ca8b"] },
	nagisa: { u: 0.30, v: 0.22, r: 0.10, night: ["#7fe0ff", "#9ccfd8"], day: ["#ffffff", "#fffaf3"] }
};

/** The disc the desktop goes into and comes out of, in pixels, and its colour: the moon, the sun, or
 *  where the light comes from. `scene` comes from scene(), or is null for any other picture. */
export function disc(scene, living, aspect, w, h, arc) {
	const at = moon(scene, w, h, arc, living), l = LIGHTS[scene?.name], { unit } = measure(w, h);
	if (at) return at.x > 0 && at.x < w ? at : Object.assign(at, { x: w * 0.55, y: h * 0.35 });
	if (!l) return { x: w * 0.66, y: h * 0.32, r: unit * 0.1, colour: "#ffe2c0" };
	const p = spot(scene.name, living, aspect, w, h, l.u, l.v);
	// If the crop leaves it off the screen, on an upright or a very wide one: a free place in the sky.
	const r = l.r * p.k, there = p.x > r && p.x < w - r && p.y > 0 && p.y < h - r;
	return { x: there ? p.x : 0.55 * w, y: there ? p.y : 0.35 * h, r, colour: (scene.light ? l.day : l.night)[scene.dress ?? 0] };
}
