// Uneri's stage: the ring, a made-up beat and four made-up covers. The covers give their colours by the desktop's own
// sums (hues.mjs), which site/build puts where module() stands. What it needs of the page comes from look/70-pieces.js.
globalThis.RING = ({ Water, Uneri, tuneAt, Spring, COVER, clock, make, fill, foot, button, answer, wayOf, resized, hear, inSight, paint, rgba, token, clamp, calm, root, LOOKS }) => {
module("Hues", "quickshell/.config/quickshell/island/hues.mjs");
/** name, what comes of it, the colours that are found in it, and how it is drawn with them. */
const COVERS = [
	[
		"Low Tide", "Orange leads, blue goes with it", ["#e8703a", "#f2a65a", "#21506b", "#f6e3c5"],
		c => `<path fill="${c[3]}" d="M0 0h60v60H0z"/><circle cx="38" cy="26" r="15" fill="${c[0]}"/><path fill="${c[1]}" d="M0 38q15-8 30 0t30 0v22H0z"/><path fill="${c[2]}" d="M0 46q15-8 30 0t30 0v14H0z"/>`
	],
	[
		"Lemon Street", "Yellow. By day it turns to amber, as yellow cannot be seen on white", ["#f4c71d", "#f7d548", "#e8a81c"],
		c => `<path fill="${c[0]}" d="M0 0h60v60H0z"/><circle cx="24" cy="32" r="17" fill="${c[1]}"/><circle cx="24" cy="32" r="13" fill="#fff6d2"/><path stroke="${c[0]}" stroke-width="2" d="M24 19v26M11 32h26M15 23l18 18M33 23L15 41"/><path fill="${c[2]}" d="M44 0h5v60h-5z"/>`
	],
	[
		"Night Ferry", "Violet, with pink in the drops", ["#5b3fd1", "#e0559c", "#1a1440", "#8d7bf0"],
		c => `<path fill="${c[2]}" d="M0 0h60v60H0z"/><path fill="${c[0]}" d="M0 34h60v26H0z"/><circle cx="16" cy="15" r="6" fill="${c[1]}"/><path fill="${c[3]}" d="M14 34h34l-5 9H19zM24 26h14v8H24z"/><path stroke="${c[1]}" stroke-width="2" d="M8 49h18M34 53h18"/>`
	],
	[
		"Snow", "No colour, so the accent stays", ["#e9e9e9", "#8b8b8b", "#2c2c2c", "#c4c4c4"],
		c => `<path fill="${c[1]}" d="M0 0h60v60H0z"/><path fill="${c[3]}" d="M0 60V38l18-20 16 18 9-9 17 17v16z"/><path fill="${c[0]}" d="M18 18l9 10-6 3-5-4-6 3zM43 27l7 7-6 2-6-4z"/><path fill="${c[2]}" d="M0 52h60v8H0z"/>`
	],
];
return el => {
	const canvas = make("canvas", { "aria-hidden": "true" }), it = Uneri.ring(), told = make("p", { class: "told", role: "status" });
	let plays = false, t = 0, last = -1, cover = -1, from = null;
	const flat = (of, from) => of.slice(from, from + 16), places = new Array(32).fill(0), turns = new Spring(1, "calm");
	const quiet = () => Uneri.hear(it, JSON.stringify(new Array(3 + Uneri.BANDS).fill(0)));
	const seen = c => ({ r: c[0], g: c[1], b: c[2] }), css = c => `rgb(${c.slice(0, 3).map(x => Math.round(x * 255)).join(" ")})`,
		mix = (a, b, x) => a.map((v, i) => v + (b[i] - v) * x);
	/** The colours it should have, as in uneri.qml: with a cover the body is a calm tone, and the full colours are for what is loud. */
	const goal = () => {
		const of = LOOKS[root.dataset.look], a = of.accents[root.dataset.accent], own = rgba(a.fill), near = rgba(a.with),
			soft = rgba(token("soft"));
		const h = cover < 0 ? null
			: Hues.hues(
				COVERS[cover][2].map(c => seen(rgba(c))),
				{ day: of.light, ground: seen(rgba(of.ground)), text: seen(rgba(of.ink)), soft: seen(soft) }
			);
		if (!h || h.grey) return { lead: own, body: own, crest: own, spray: near, warm: near, cool: own };
		const [lead, crest, spray, warm] = [h.lead, h.crest, h.spray, h.warm].map(c => [c.r, c.g, c.b, 1]),
			body = mix(crest, soft, of.light ? 0.25 : 0.5);
		return { lead, body, crest, spray, warm: mix(warm, soft, of.light ? 0.2 : 0.4), cool: body };
	};
	let to = goal();
	const now = () => from ? Object.fromEntries(Object.entries(to).map(([k, c]) => [k, mix(from[k], c, clamp(turns.value, 0, 1))])) : to;
	const show = () => paint(canvas, (draw, w, h, dots) => {
		it.drops.forEach((d, i) => {
			const far = d.on ? Uneri.reach(it, d.angle) + d.out : 0;
			places[4 * i] = Math.sin(d.angle) * far;
			places[4 * i + 1] = Math.cos(d.angle) * far;
			places[4 * i + 2] = d.on ? d.size * clamp((d.out + 0.1) / 0.22, 0.05, 1) : 0;
		});
		const of = LOOKS[root.dataset.look], c = now();
		draw("uneri", [0, 0, 1, 1], {
			unit: Math.min(w, h) * 0.24, night: of.light ? 0 : 1, sounds: it.sounds,
			bass: it.now.slice(0, 6).reduce((x, y) => x + y, 0) / 6, level: it.level * it.sounds, flow: it.flow, drift: it.drift,
			give: it.give,
			dust: calm() ? 0 : it.sounds, centre: [0.5, 0.5], area: [w, h], nowA: flat(it.now, 0), nowB: flat(it.now, 16),
			lateA: flat(it.late, 0), lateB: flat(it.late, 16), dropsA: flat(places, 0), dropsB: flat(places, 16),
			colour: c.body, warm: c.warm, cool: c.cool, crest: c.crest, spray: c.spray, ground: rgba(of.ground), ink: rgba(of.ink) });
	}, 1.5);
	const run = { advance(dt) {
		t += dt;
		if (plays) { if (Math.floor(t * 30) !== last) { last = Math.floor(t * 30); Uneri.hear(it, tuneAt(t)); } } else quiet();
		const turning = turns.advance(dt), on = Uneri.step(it, dt, calm()); show(); return on || plays || turning;
	} };
	/** The button is filled with the song's colour, and the theme's ground is what is written on it. */
	const wear = () => { box.classList.toggle("hued", to.lead !== to.body); box.style.setProperty("--song", css(to.lead)); };
	const put = n => {
		if (n === cover) return;
		from = now(); cover = n; to = goal(); turns.jump(calm() ? 1 : 0); turns.goal = 1; wear();
		list.forEach((b, i) => { b.setAttribute("aria-checked", String(i - 1 === n)); b.tabIndex = i - 1 === n ? 0 : -1; });
		told.textContent = n < 0 ? "No cover: the ring has your accent" : `${COVERS[n][0]}. ${COVERS[n][1]}`; clock.add(run);
	};
	const list = [[null, "No cover"], ...COVERS].map(([name, says, , draws], i) => {
		const b = make(
			"button",
			{
				type: "button", role: "radio", "aria-checked": String(!i), tabindex: i ? "-1" : "0",
				"aria-label": name ? `Cover ${name}` : says, title: name ?? says, ...(i ? {} : { class: "none" }), onclick: () => put(i - 1)
			},
			i ? null : "None"
		);
		if (i) b.innerHTML = `<svg viewBox="0 0 60 60" aria-hidden="true">${draws(COVERS[i - 1][2])}</svg>`;
		return b;
	});
	const acts = { which: e => {
		put((cover + 1 + wayOf(e)[0] + list.length) % list.length - 1);
		list[cover + 1].focus({ preventScroll: true });
	}, play: () => beats() };
	const play = button("Give it a beat", () => beats()), beats = () => {
		plays = !plays;
		play.textContent = plays ? "Make it quiet" : "Give it a beat";
		if (plays) { t = 0; last = -1; }
		clock.add(run);
	};
	const covers = make("div", { class: "covers", role: "radiogroup", "aria-label": "Cover of the song" }, ...list);
	covers.addEventListener("keydown", e => answer(COVER, e, acts));
	const box = fill(
		el, make("div", { class: "pool tall live" }, canvas), make("div", { class: "row" }, play), covers, told, foot(COVER, acts)
	);
	show(); wear();
	const off = hear("look", () => { from = null; to = goal(); wear(); show(); }), sized = resized(show); sized.observe(canvas);
	const eye = inSight(canvas, run, () => plays, beats);
	return () => { plays = false; off(); sized.disconnect(); eye.disconnect(); clock.all.delete(run); };
};
};
