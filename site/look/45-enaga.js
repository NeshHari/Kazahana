// Enaga, drawn by its own shader with its own springs (the island's door/Bird.qml). Nothing about
// the bird itself is changed here.
class Enaga {
	/** size: pixels to one of its units; feet: where it stands, in shares of the canvas; bed: what it stands on. */
	constructor(canvas, { size, feet, mood = "awake", bed = [36, 8, -3, 5] }) {
		Object.assign(this, { canvas, size, feet, mood, bed }); this.flight = 0; this.wrongs = 0; this.shaken = mood !== "asleep";
		const s = (v, feel, e) => new Spring(v, feel, e);
		this.s = {
			wake: s(mood === "asleep" ? 0 : 1, [1.25, 0]), cap: s(mood === "asleep" ? 1 : 0, [3.2, 0], 0.004),
			yaw: s(0, [0.72, 0.34], 0.003), pitch: s(0, [0.6, 0.12], 0.003), roll: s(0, [0.62, 0.14]), press: s(0, [0.62, 0.36], 0.0015),
			lean: s(0, [0.7, 0.4], 0.0015),
			tuft: s(0, [0.55, 0.3], 0.004), bristle: s(0, [0.8, 0], 0.004), tail: s(0, [0.7, 0.3]), wide: s(0, [0.3, 0.04], 0.003),
			flap: s(0, [0.62, 0.6], 0.004),
			feet: s(1, [0.3, 0], 0.004), blink: s(0, [0.26, 0], 0.01), tired: s(0, [0.35, 0], 0.004), joy: s(0, [0.25, 0], 0.004),
			song: s(0, [0.3, 0.1], 0.004),
			lookX: s(0, [0.36, 0], 0.004), lookY: s(0, [0.36, 0], 0.004), blush: s(1, [0.3, 0], 0.004),
		};
		this.eyes = [0, 0]; this.capitals = false;
		this.aim(); for (const k in this.s) this.s[k].jump();
		this.motion = new Motion(Object.values(this.s), () => this.show());
		this.show();
	}
	aim() {
		const s = this.s, m = this.mood, on = (k, goal, feel) => { s[k].goal = goal; if (feel) s[k].feel = feel; };
		const asleep = m === "asleep", going = m === "open", tired = m === "tired", no = m === "no", looking = m === "looking",
			puzzled = no && this.wrongs === 2, patient = no && this.wrongs > 2, off = going && this.flight > 0;
		on("wake", asleep ? 0 : 1, asleep ? [1.9, 0] : m === "awake" ? [1.25, 0] : [0.45, 0]);
		on("cap", this.shaken ? 0 : 1, this.shaken ? [0.3, 0] : [3.2, 0]);
		on("yaw", going ? -0.34 : -0.42 + this.eyes[0] * 0.62 * s.wake.value, no ? [1.0, 0.62] : [0.72, 0.34]);
		on("pitch", asleep ? 0.75 : tired ? 0.42 : going ? -0.5 : patient ? 0.3 : looking ? -0.12 : this.eyes[1] * 0.8 + 0.1);
		on("roll", looking ? 0.3 : puzzled ? -0.34 : asleep ? 0.05 : tired ? 0.07 : no ? -0.05 : 0);
		on("press", asleep ? -0.13 : tired || patient ? -0.055 : off ? 0.03 : going ? -0.06 : looking ? 0.035 : 0);
		on("lean", looking ? 0.05 : 0);
		on("tuft", asleep ? -0.6 : tired ? -0.35 : going ? 0.4 : puzzled ? 0.5 : this.capitals ? 1 : looking ? 0.35 : no ? -0.35 : 0);
		on("bristle", asleep ? 0.75 : tired || patient ? 0.55 : this.capitals ? 0.45 : 0.34);
		on("tail", asleep ? 0.34 : tired ? 0.14 : going ? -0.25 : this.capitals ? -0.16 : 0);
		on("wide", off ? 1 : going ? 0.22 : 0);
		on("feet", off ? 0 : 1);
		on("tired", tired ? 0.62 : patient ? 1 : 0, tired ? [2.4, 0] : patient ? [0.4, 0] : [0.35, 0]);
		on("joy", going ? 1 : 0); on("song", going ? 0.8 : 0);
		on("lookX", this.eyes[0]); on("lookY", this.eyes[1]);
		on("blush", going || this.capitals ? 1.25 : 1);
	}
	is(mood) {
		const s = this.s;
		if (mood === "no") this.wrongs++;
		this.mood = mood;
		if (mood === "no") {
			this.shaken = true;
			if (this.wrongs === 2) { s.tuft.speed += 5; s.press.speed += 1.2; }
			else if (this.wrongs > 2) { s.bristle.speed += 7; s.press.speed -= 1.6; }
			else { s.yaw.speed += 34; s.lean.speed += 1.4; s.tuft.speed -= 5; s.bristle.speed += 3; }
		}
		if (mood === "open") { s.press.speed -= 2.2; s.tuft.speed += 4; }
		if (mood === "awake" && s.wake.value > 0.9) this.wink();
		if (mood === "asleep") this.shaken = false;
		this.go();
	}
	wink() { if (this.mood !== "asleep") { this.s.blink.speed += 15; this.go(); } }
	nod() { const s = this.s; s.pitch.speed += 2.4; s.press.speed -= 1.1; s.tuft.speed += 2.2; this.go(); }
	/** Looks at a point of the window. */
	look(x, y) {
		const r = this.canvas.getBoundingClientRect(), dx = x - (r.x + r.width * this.feet[0]),
			dy = y - (r.y + r.height * this.feet[1] - 60);
		this.eyes = [clamp(dx / 420, -1, 1), clamp(dy / 320, -1, 1)];
		this.go();
	}
	go() { this.aim(); this.motion.wake(); }
	show() {
		const s = this.s;
		// It shakes the snow off once it is awake enough.
		if (this.mood !== "asleep" && !this.shaken && s.wake.value > 0.74) {
			this.shaken = true; s.yaw.speed += 34; s.bristle.speed += 9; s.lean.speed += 1; s.press.speed -= 0.9; this.aim();
		}
		paint(this.canvas, (draw, w, h, dots) => this.draw(draw, w, h, dots));
	}
	draw(draw, w, h, dots) {
		const s = this.s, of = LOOKS[root.dataset.look], day = of.light, size = this.size, part = (v, a, b) => {
			const t = clamp((v - a) / (b - a), 0, 1);
			return t * t * (3 - 2 * t);
		};
		const shut = clamp(s.blink.value, 0, 1), tired = clamp(s.tired.value, 0, 1), press = s.press.value,
			light = (BIRDLIGHT[root.dataset.scene] ?? BIRDLIGHT.own)[day ? 1 : 0];
		const c = (a, b) => rgba(day ? a : b), wide = s.wide.value > 0.002;
		const values = {
			unit: size * dots, lean: s.lean.value, roll: s.roll.value, ball: 1 - part(s.wake.value, 0.25, 1),
			fluff: Math.max(0, s.bristle.value), tuft: clamp(s.tuft.value, -0.8, 1.6),
			spread: clamp(s.wide.value, 0, 1.2), flap: clamp(s.flap.value, -1.1, 1.1), tail: s.tail.value, snow: clamp(s.cap.value, 0, 1),
			joy: clamp(s.joy.value, 0, 1), song: clamp(s.song.value, 0, 1),
			blush: s.blush.value, feet: s.feet.value, lit: 1, ground: 1, dusk: day ? 0 : 1, squash: [1 - press * 0.55, 1 + press],
			face: [clamp(s.yaw.value, -2.2, 2.2), clamp(s.pitch.value, -1.5, 1.5)],
			look: [s.lookX.value + 0.3, s.lookY.value],
			lids: [part(s.wake.value, 0.12, 0.42) * (1 - shut) * (1 - tired), part(s.wake.value, 0.5, 0.72) * (1 - shut) * (1 - tired)],
			tired,
			sun: light.from, ink: c("#4c4f69", "#313244"), white: c("#faf6ee", "#f3ecdf"), shade: c("#e2d9c8", "#dce0e8"),
			sheen: c("#209fb5", "#74c7ec"), black: rgba("#11111b"),
			cheek: c("#ea76cb", "#f5c2e7"), grey: c("#6c6f85", "#585b70"), glow: rgba(light.rim), frost: rgba("#fbfcff"), strength: 0.7,
			slope: 0,
			keyLight: rgba(light.key), fillLight: rgba(light.fill), rimLight: rgba(light.rim),
			shadow: thick([0.12, 0.11, 0.27, day ? 0.4 : 0.76]), bed: this.bed,
		};
		for (const [behind, box] of [[1, [140, 140, 120, 130]], [0, wide ? [-60, -70, 376, 290] : [24, 28, 208, 190]]]) {
			const k = size * dots;
			draw(
				"bird", [this.feet[0] + (box[0] - 128) * k / w, this.feet[1] + (box[1] - 202) * k / h, box[2] * k / w, box[3] * k / h],
				{ ...values, behind, span: box }
			);
		}
	}
}
// Where the light comes from in each picture, as in the island's door/places.
const BIRDLIGHT = {
	nagisa: [
		{ from: [-0.9, -0.44], key: "#eaf6ff", fill: "#9dadda", rim: "#8fe0ff" },
		{ from: [-0.756, -0.655], key: "#f6fdff", fill: "#9dbadd", rim: "#7fe6f4" }
	],
	garyu: [
		{ from: [-0.85, 0.53], key: "#ffe3c8", fill: "#b3a3c0", rim: "#ffab6e" },
		{ from: [-0.45, -0.89], key: "#fff3e4", fill: "#b3a9dc", rim: "#ffa75e" }
	],
	yoake: [
		{ from: [0.5, -0.86], key: "#fff8e6", fill: "#a9b6de", rim: "#fff6da" },
		{ from: [0.5, -0.86], key: "#ffeedb", fill: "#d5c2cb", rim: "#ff8a4e" }
	],
	susuki: [
		{ from: [-0.6, -0.8], key: "#fffaea", fill: "#8791b4", rim: "#fff6d6" },
		{ from: [-0.6, -0.8], key: "#ffeedd", fill: "#b2949e", rim: "#ff8d55" }
	],
	// Any other picture, as in Own.qml.
	own: [
		{ from: [0.5, -0.86], key: "#fff8ee", fill: "#b4bcd8", rim: "#fff0d8" },
		{ from: [0.5, -0.86], key: "#fff8ee", fill: "#e0dde6", rim: "#fff0d8" }
	],
};
