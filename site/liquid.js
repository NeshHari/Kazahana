// What fills up, for Seseragi's page: bars and round glasses with the desktop's own sums (kasa.mjs and bowl.mjs) and its own
// shaders. site/build puts the sums where module() stands. What it needs of the page comes from the piece in look/70-pieces.js.
globalThis.LIQUID = ({ Water, LEVEL, clock, make, fill, button, answer, wayOf, resized, hear, inSight, paint, rgba, thick, clamp, calm, root, LOOKS }) => {
module("Kasa", "seseragi/effects/kasa.mjs");
module("Bowl", "seseragi/effects/bowl.mjs");
const pieces = {}, mix = (a, b, x) => rgba(`color-mix(in srgb, ${a}, ${b} ${x}%)`),
	hex = c => `rgb(${c.slice(0, 3).map(x => Math.round(x * 255)).join(" ")})`;
const wears = () => { const of = LOOKS[root.dataset.look]; return { of, own: of.accents[root.dataset.accent].fill, far: of.accents[root.dataset.accent].with }; };
const percent = x => `${Math.round(x * 100)}%`;

// ---------------------------------------------------------------- Bars
// As high as the bars of the control centre; here they are drawn larger.
const HIGH = 16;
pieces.kasa = el => {
	/** One bar, or one that stands. tone: neutral for what is only set, the accent for what is at work, and the lead runs on to its companion. */
	const bar = (stuff, value, has = {}) => ({ k: Kasa.kasa(), stuff, value, long: 200, ...has });
	const draws = (draw, b, box, area, dots) => {
		const { of, own, far } = wears(), of_ = Kasa.STUFF[b.stuff], w = Array.from({ length: Kasa.SPOTS }, (_, i) => Kasa.high(b.k, i)),
			high = b.up ? area[0] : area[1], long = b.up ? area[1] : area[0];
		const tone = b.neutral ? hex(mix(of.ground, of.ink, 44)) : own, reach = Math.max(b.up ? 3 : 0, Math.min(long, b.k.at * long));
		if (reach > 0) draw("kasa", box, {
			dots, radius: b.up ? 3 : high / 2, front: reach + Math.min(1, reach / 20) * of_.wash * w[15],
			depth: Math.min(5, 1 + high * 0.13), loose: Kasa.loose(b.k), lean: b.k.lean, bow: b.k.bow, lit: b.k.lit, drip: b.k.drop,
			glass: b.up ? 1 : 0, mark: -1, area, waves: w, color: rgba(tone), shine: mix(tone, of.ink, 30),
			gleam: thick(rgba(of.light ? of.ground : of.ink, of.light ? 0.85 : 0.42)), beyond: rgba(tone), to: rgba(b.lead ? far : tone) });
	};
	const rows = [
		{ name: "Volume", says: "Water: it swings past its mark and settles", bars: [bar("water", 0.4, { lead: true })], slides: true },
		{
			name: "Brightness", says: "Light: it has no weight, so it lights up instead", bars: [bar("light", 0.55, { neutral: true })],
			slides: true
		},
		{ name: "Battery", says: "Heavy: each percent falls in as a drop", bars: [bar("heavy", 0.62)], every: 2.6, next: b => {
			b.value = b.value >= 0.99 ? 0.3 : b.value + 0.01;
			Kasa.drop(b.k);
		} },
		{ name: "Download", says: "A stream: each piece pushes from behind", bars: [bar("stream", 0.12)], every: 0.8, next: b => {
			b.value = b.value >= 1 ? 0 : Math.min(1, b.value + 0.03 + 0.09 * Math.random());
		} },
		{ name: "Memory", says: "Thick: it creeps, foot first", bars: [bar("thick", 0.35)], every: 3.4, next: b => {
			b.value = b.value > 0.5 ? 0.3 + 0.1 * Math.random() : 0.6 + 0.15 * Math.random();
		} },
		{
			name: "Processor", says: "Choppy: the busier a core, the rougher",
			bars: Array.from({ length: 8 }, (_, i) => bar("choppy", [0.7, 0.2, 0.45, 0.1, 0.85, 0.3, 0.15, 0.5][i], { up: true })),
			every: 1.2,
			next: (b, i) => { b.value = clamp(b.value + (Math.random() - 0.5) * 0.7, 0.04, 0.97); Kasa.stir(b.k, b.value, i % 2 ? 1 : -1); } },
	];
	for (const r of rows) {
		r.canvas = make("canvas", { "aria-hidden": "true" }); r.num = make("span", { class: "num" }); r.wait = r.every * 0.5;
		r.box = make(
			"div",
			{
				class: "vessel" + (r.slides ? " live" : ""),
				...(r.slides ? { role: "slider", tabindex: "0", "aria-label": r.name, "aria-valuemin": 0, "aria-valuemax": 100 } : {})
			},
			r.canvas
		);
		r.line = make("div", { class: "fills" }, make("b", {}, r.name), r.box, r.num, make("small", {}, r.says));
		r.show = () => {
			paint(r.canvas, (draw, W, H) => {
				const n = r.bars.length;
				if (n === 1) { const d = H / HIGH; r.bars[0].long = W / d; draws(draw, r.bars[0], [0, 0, 1, 1], [W / d, HIGH], d); return; }
				// The cores stand side by side, each in a glass of its own.
				const d = H / 34, wide = W / d, gap = 6, one = (wide - gap * (n - 1)) / n;
				r.bars.forEach((b, i) => { b.long = 34; draws(draw, b, [i * (one + gap) / wide, 0, one / wide, 1], [one, 34], d); });
			});
			const says = r.bars.length > 1 ? "" : percent(r.bars[0].value);
			if (r.num.textContent !== says) {
				r.num.textContent = says;
				if (r.slides) r.box.setAttribute("aria-valuenow", Math.round(r.bars[0].value * 100));
			}
		};
		r.go = held => {
			for (const b of r.bars) {
				Kasa.place(b.k, b.value, b.long, Kasa.STUFF[calm() ? "plain" : b.stuff], held);
				if (calm()) Kasa.flat(b.k);
			}
			r.show();
			if (!calm()) clock.add(run);
		};
		if (r.slides) {
			const set = (v, held) => {
				r.bars[0].value = clamp(v, 0, 1);
				r.go(held);
			}, at = e => {
				const q = r.box.getBoundingClientRect();
				return (e.clientX - q.x) / q.width;
			};
			let from = null, held = false;
			r.box.addEventListener("pointerdown", e => {
				if (e.button) return;
				from = e.clientX;
				held = false;
				r.box.setPointerCapture(e.pointerId);
				set(at(e));
			});
			r.box.addEventListener("pointermove", e => {
				if (from === null) return;
				held ||= Math.abs(e.clientX - from) > 3;
				if (held) set(at(e), true);
			});
			for (const end of ["pointerup", "pointercancel"]) r.box.addEventListener(end, () => { from = null; });
			r.box.addEventListener(
				"keydown",
				e => answer(LEVEL, e, { step: k => set(r.bars[0].value + 0.05 * wayOf(k)[0]), ends: k => set(k.key === "End" ? 1 : 0) })
			);
		}
	}
	let works = false;
	const run = { advance(dt) {
		let on = works;
		for (const r of rows) {
			let moves = false;
			if (works && r.every && (r.wait -= dt) <= 0) {
				r.wait = r.every * (0.7 + 0.6 * Math.random());
				r.bars.forEach(r.next);
				for (const b of r.bars) Kasa.place(b.k, b.value, b.long, Kasa.STUFF[b.stuff]);
				moves = true;
			}
			for (const b of r.bars) if (Kasa.moves(b.k)) { Kasa.step(b.k, dt, b.long, Kasa.STUFF[b.stuff]); moves = true; }
			if (moves) r.show();
			on ||= moves;
		}
		return on;
	} };
	const both = make("div", { class: "levels_" }, ...rows.map(r => r.line));
	fill(el, both);
	for (const r of rows) for (const b of r.bars) { Kasa.place(b.k, b.value, 200); Kasa.flat(b.k); }
	const show = () => { for (const r of rows) r.show(); };
	show();
	const off = hear("look", show), sized = resized(show); sized.observe(both);
	const seen = inSight(both, run, () => works, () => { works = true; clock.add(run); });
	return () => { off(); sized.disconnect(); seen.disconnect(); clock.all.delete(run); };
};

// ---------------------------------------------------------------- Round glasses
pieces.bowl = el => {
	const WIDE = 132, THICK = 7, REACH = WIDE / 2 - THICK / 2 - 1, SPILLS = Math.ceil(REACH * Bowl.BOWL.out + 2);
	/** A glass with its number in it and its buttons below. */
	const glass = (kind, name, says) => {
		const g = {
			b: Bowl.bowl(), kind, value: 0, on: false, last: false, way: 1, canvas: make("canvas", { "aria-hidden": "true" }),
			num: make("b", { class: "num" }), row: make("div", { class: "row" })
		};
		g.el = make(
			"div", { class: "glass_" }, make("div", { class: "round" }, g.canvas, g.num),
			make("p", {}, make("b", {}, name), make("small", {}, says)), g.row
		);
		g.show = () => paint(g.canvas, (draw, W, H) => {
			const dots = W / WIDE, { of, own } = wears(), b = g.b, d = b.drop, bead = Math.max(1.3, REACH * 0.055);
			draw("bowl", [0, 0, 1, 1], {
				dots, reach: REACH, thick: THICK, gap: 1.5, level: Bowl.height(b.at, THICK / REACH) * REACH, lean: b.lean,
				swell: b.swell * Math.min(1.6, REACH * 0.018), phase: b.phase,
				ripple: b.ripple * Math.min(5, REACH * 0.09), beat: b.beat, clear: of.light ? 0.2 : 0.15, lens: WIDE * 0.018, gloss: 0.7,
				glow: 0, stream: b.stream * bead * 0.62, area: [WIDE, WIDE * H / W],
				drop: !d ? null : d.out ? [d.x * REACH, d.y * REACH - THICK * 0.2, Math.max(bead, THICK * 0.32), d.left]
					: [0, d.y * (REACH - THICK / 2), bead, 1],
				color: rgba(own), deep: mix(own, of.light ? of.ink : of.ground, 12),
				shine: mix(own, of.light ? of.ground : of.ink, of.light ? 20 : 55), film: thick(rgba(of.ink, of.light ? 0.1 : 0.09)) });
		});
		g.to = v => { g.value = v; Bowl.place(g.b, v, kind, calm()); };
		g.says = text => { if (g.num.textContent !== text) g.num.textContent = text; };
		return g;
	};
	const timer = glass("clock", "A timer", "It swings with the seconds and runs out. In the last ten it hurries"),
		focus = glass("tide", "A focus session", "The tide comes in until the ring closes. The break is the ebb"),
		done = glass("pool", "To-dos", "Each one done falls in and raises the pool");
	const all = [timer, focus, done], LONG = 24, SESSION = 25, HASTE = 90;
	let left = LONG, goes = false, rests = 0, minutes = 9, ebbs = false, ticked = 2;
	const start = button("Start", () => { goes = !goes; if (goes && left <= 0) { left = LONG; timer.to(1); } told(); wake(); });
	timer.row.append(start, button("Add 5 s", () => {
		left = Math.min(LONG, Math.max(0, left) + 5);
		timer.to(left / LONG);
		told();
		wake();
	}));
	const turn = button("Take a break", () => { ebbs = !ebbs; told(); wake(); }); focus.row.append(turn);
	done.row.append(button("Tick one off", () => { ticked = ticked >= 5 ? 0 : ticked + 1; done.to(ticked / 5); told(); wake(); }));
	const told = () => {
		start.textContent = goes ? "Pause" : "Start"; turn.textContent = ebbs ? "Back to work" : "Take a break";
		timer.on = goes && left > 0; timer.last = goes && left <= 10; focus.on = goes; focus.way = ebbs ? -1 : 1;
		timer.says(String(Math.ceil(Math.max(0, left)))); focus.says(`${Math.floor(minutes)} min`); done.says(`${ticked} of 5`);
	};
	const run = { advance(dt) {
		if (goes) {
			if (left > 0) { left -= dt; timer.to(Math.max(0, left) / LONG); if (left <= 0) rests = 2.4; }
			// It has run out, and somebody still looks: it is filled again.
			else if ((rests -= dt) <= 0) { left = LONG; timer.to(1); }
			minutes = clamp(minutes + dt * HASTE / 60 * (ebbs ? -5 : 1), 0, SESSION); focus.to(minutes / SESSION);
			if (minutes === SESSION && !ebbs) ebbs = true; else if (minutes === 0 && ebbs) ebbs = false;
		}
		told();
		let on = goes;
		for (const g of all) { const runs = g.on && !calm(); on = Bowl.step(g.b, dt, g.kind, runs, g.last, g.way) || on; g.show(); }
		return on;
	} };
	const wake = () => clock.add(run), box = make("div", { class: "glasses" }, ...all.map(g => g.el));
	fill(el, box);
	for (const [g, v] of [[timer, 1], [focus, minutes / SESSION], [done, ticked / 5]]) {
		Bowl.flat(g.b, v);
		g.value = v;
		g.canvas.style.aspectRatio = `${WIDE} / ${WIDE + SPILLS}`;
	}
	const show = () => { for (const g of all) g.show(); };
	told(); show();
	const off = hear("look", show), sized = resized(show); sized.observe(box);
	const seen = inSight(box, run, () => goes, () => { goes = true; wake(); });
	return () => { goes = false; off(); sized.disconnect(); seen.disconnect(); clock.all.delete(run); };
};
return pieces;
};
