// Suikin's page: the jar, and every sound of the desktop. Nothing here is heard before a click or a key.
// What it needs of the page comes from look/70-pieces.js.
globalThis.JAR = ({ Spring, LIST, clock, make, sign, fill, foot, button, choices, answer, resized, hear, token, calm, clamp, sound, heard, $ }) => {
const pieces = {};
/** The switch beside everything that rings: the same one as in the options. */
const muter = () => {
	const b = button("", () => sound.turn(), { class: "muter" }), show = () => {
		b.replaceChildren(sign(sound.on ? "sound" : "mute"), sound.on ? "Mute" : "Unmute");
		b.classList.toggle("off", !sound.on);
	};
	show(); return [b, hear("sound", show)];
};
/** From the side where a thing is, as on the desktop (sounds.mjs). */
const sideOf = it => {
	const r = it.getBoundingClientRect();
	return clamp((2 * (r.x + r.width / 2) / innerWidth - 1) * 0.35, -0.35, 0.35);
};

pieces.jar = el => {
	// It falls as long as the splash of colour does (plunge.mjs). Top and water are places in the drawing.
	const FALL = 0.26, TOP = 122, WATER = 338, id = "jar";
	const inner = "M290 90h20v28c92 4 158 64 158 146 0 52-16 88-35 116H167c-19-28-35-64-35-116 0-82 66-142 158-146z";
	const box = make(
		"div",
		{
			class: "jar live", role: "group", tabindex: "0",
			"aria-label": "A jar in the ground. Click for a drop of water, or walk through a list with the up and down arrows"
		}
	);
	box.innerHTML = `<svg viewBox="0 0 600 420" aria-hidden="true" focusable="false"><defs><clipPath id="${id}"><path d="${inner}"/></clipPath><radialGradient id="${id}-light" gradientUnits="userSpaceOnUse" cx="300" cy="96" r="250"><stop offset="0" stop-opacity="0.42"/><stop offset="0.35" stop-opacity="0.15"/><stop offset="1" stop-opacity="0"/></radialGradient></defs>
		<path class="earth" d="M0 84q40-9 90-3t96 1 84 0h60q40-6 88 1t92-1 90 3v336H0z"/>
		<g class="stones"><ellipse cx="236" cy="78" rx="27" ry="13"/><ellipse cx="193" cy="83" rx="19" ry="9"/><ellipse cx="362" cy="77" rx="30" ry="14"/><ellipse cx="412" cy="83" rx="20" ry="9"/><ellipse cx="156" cy="86" rx="12" ry="6"/><ellipse cx="446" cy="87" rx="11" ry="5"/></g>
		<path class="clay" d="M274 90h52v16c94 6 156 74 156 158 0 56-18 98-40 130H158c-22-32-40-74-40-130 0-84 62-152 156-158z"/><path class="air" d="${inner}"/><path d="${inner}" fill="url(#${id}-light)"/>
		<g clip-path="url(#${id})"><path class="water" d="M110 ${WATER}h380v60H110z"/><ellipse class="face" cx="300" cy="${WATER}" rx="158" ry="13"/><g class="rings"></g><g class="moves"></g></g></svg>`;
	const rings = $(".rings", box), moves = $(".moves", box), told = make("p", { class: "told", role: "status" });
	const turns = new suikin.Turns(), next = new Spring(1, [0.9, 0.02]); let falls = [];
	const drop = (x, y, r) => `<path class="drop" d="M${x} ${y - 2.1 * r}c${0.3 * r} ${0.8 * r} ${r} ${1.2 * r} ${r} ${2.1 * r}a${r} ${r} 0 0 1${-2 * r} 0c0 ${-0.9 * r} ${0.7 * r} ${-1.3 * r} ${r} ${-2.1 * r}z"/>`;
	const show = () => {
		let round = "", over = drop(300, TOP + 3 * next.value, 1 + 6 * clamp(next.value, 0, 1.2));
		for (const { t, hz, share } of falls) {
			if (t < 0) { const k = (t + FALL) / FALL; over += drop(300, TOP + (WATER - 6 - TOP) * k * k, 7); continue; }
			const left = share * Math.exp(-3.2 * t);
			// A low note has long waves.
			for (let i = 0; i < 4; i++) {
				const r = 330 * t - i * 26 * 440 / hz;
				if (r > 4)
					round += `<circle cx="300" cy="${WATER}" r="${r.toFixed(1)}" stroke-width="${(5 - i * 0.8).toFixed(1)}" opacity="${(left * (1 - i * 0.2)).toFixed(3)}"/>`;
			}
			for (let i = 0; i < 3; i++) {
				const r = 150 * (1 - Math.exp(-2.6 * (t - i * 0.09)));
				if (r > 2)
					over += `<ellipse class="wave" cx="300" cy="${WATER}" rx="${r.toFixed(1)}" ry="${(r * 0.082).toFixed(1)}" opacity="${clamp(1.1 * left, 0, 1).toFixed(3)}"/>`;
			}
			for (const [vx, vy] of [[-62, 150], [48, 175], [86, 120]]) {
				const y = vy * t - 620 * t * t;
				if (y > 0) over += `<circle class="bead" cx="${(300 + vx * t).toFixed(1)}" cy="${(WATER - y).toFixed(1)}" r="3.4"/>`;
			}
		}
		rings.innerHTML = round; moves.innerHTML = over;
	};
	const it = { advance(dt) {
		for (const f of falls) f.t += dt;
		falls = falls.filter(f => f.t < 1.6);
		const grows = next.advance(dt); show(); return grows || falls.length > 0;
	} };
	const NAMES = Object.fromEntries(Object.entries(SUIKIN.PITCHES).map(([k, v]) => [v, k]));
	const notes = suikin.names.filter(n => suikin.step(n)).map(
		n => button(
			NAMES[suikin.step(n)], () => land({ name: n, share: 1, tired: 0 }),
			{ class: "note", "aria-label": `The note ${NAMES[suikin.step(n)]}` }
		)
	);
	const lights = new Set();
	const land = ({ name, share, tired }) => {
		const hz = suikin.step(name), wait = calm() ? 0 : FALL, b = notes[name.slice(4) - 1];
		suikin.play(heard.set, name, { volume: sound.volume || 0.8, share, tired, later: wait });
		told.textContent = `${NAMES[hz]}, ${Math.round(hz)} Hz`
			+ (tired > 0.3 ? `. Many in a row: softer, now at ${Math.round(share * 100)}%` : "");
		const on = setTimeout(() => { lights.delete(on); for (const n of notes) n.classList.toggle("lit", n === b); }, wait * 1000);
		lights.add(on);
		if (calm()) return;
		falls.push({ t: -FALL, hz, share }); next.value = 0; next.goal = 1; clock.add(it);
	};
	const go = by => { const turn = turns.take(by, performance.now()); if (turn) land(turn); };
	const acts = { down: () => go(-1), up: () => go(1), mute: () => sound.turn() }, [mutes, off] = muter();
	box.addEventListener("pointerdown", e => { if (!e.button) go(-1); });
	box.addEventListener("keydown", e => answer(LIST, e, acts));
	fill(el, box, make("div", { class: "row notes" }, ...notes, mutes), told, foot(LIST, acts)); show();
	sound.tell_();
	return () => { off(); for (const on of lights) clearTimeout(on); clock.all.delete(it); };
};

/** When each is heard. One that is new in the score stands there with its own name until it has words here. */
const HEARD = {
	press: "A button", release: "Let go", choose: "Chosen", open: "A panel opens", close: "It closes", overview: "Overview",
	on: "Switch on", off: "Switch off", next: "Next workspace", previous: "Previous workspace", burst: "A bubble bursts",
	splash: "A new accent", take: "Screenshot", done: "Last to-do done", notice: "A notification", no: "Refused"
};
pieces.sounds = el => {
	const canvas = make("canvas", { class: "trace", "aria-hidden": "true" }),
		told = make("p", { class: "told", role: "status" }, "Nothing has been computed yet."), waits = new Set();
	let bars = [], made = null;
	const draw = () => {
		const dots = Math.min(2, devicePixelRatio || 1), w = canvas.width = Math.round(canvas.clientWidth * dots),
			h = canvas.height = Math.round(canvas.clientHeight * dots), on = canvas.getContext("2d"), step = 6 * dots,
			many = Math.floor(w / step);
		if (!many) return false;
		if (made && bars.length !== many) {
			bars = Array.from({ length: many }, (_, i) => {
				let m = 0;
				const from = Math.floor(i / many * made.samples.length), to = Math.floor((i + 1) / many * made.samples.length);
				for (let k = from; k < to; k++) m = Math.max(m, Math.abs(made.samples[k]));
				return m;
			});
			const most = Math.max(...bars);
			bars = bars.map(b => b / most);
		}
		const at = made ? (made.now() - made.starts) / (made.samples.length / made.rate) : 0, lead = token("lead"), rest = token("rest");
		for (let i = 0; i < many; i++) {
			const tall = Math.max(step / 2, (bars[i] ?? 0) * h * 0.9); on.fillStyle = made && i / many <= at ? lead : rest;
			on.beginPath(); on.roundRect(i * step + step / 4, (h - tall) / 2, step / 2, tall, step / 4); on.fill();
		}
		return made && at < 1;
	};
	const it = { advance: () => draw() };
	const ring = (kind, name, from) => {
		const bell = kind === SUIKIN.BELL;
		made = suikin.play(bell ? "" : heard.set, kind, { volume: (bell ? 0.2 : 1) * (sound.volume || 0.8), side: sideOf(from) });
		bars = [];
		told.textContent = `${name}: ${(made.samples.length / made.rate).toFixed(2)} s, ${made.samples.length.toLocaleString("en")} samples, computed in ${made.took < 1 ? "less than 1" : Math.round(made.took)} ms.`;
		if (calm()) {
			draw();
			const on = setTimeout(() => { waits.delete(on); draw(); }, 1000 * made.samples.length / made.rate + 80);
			waits.add(on);
		} else clock.add(it);
	};
	const one = (kind, name) => { const b = button(name, () => ring(kind, name, b)); return b; };
	const down = button("Down a list", () => {
		suikin.names.filter(n => suikin.step(n)).reverse().forEach((n, i) => {
			const on = setTimeout(() => { waits.delete(on); ring(n, "A step", down); }, i * 134);
			waits.add(on);
		});
	});
	const range = make(
		"input", { type: "range", min: 0, max: 100, step: 5, value: sound.volume * 100, "aria-label": "Volume", oninput: () => loud() }
	),
		many = make("span", { class: "num" });
	const loud = () => {
		many.textContent = `Volume ${range.value}%`;
		range.setAttribute("aria-valuetext", range.value + "%");
		range.style.setProperty("--at", range.value + "%");
	};
	const [mutes, quiet] = muter();
	// Who pulls it up wants to hear it.
	range.addEventListener("input", () => { sound.loud(range.value / 100); if (sound.volume && !sound.on) sound.turn(true); });
	range.addEventListener("change", () => ring("on", "Switch on", range));
	fill(
		el,
		choices("Set", Object.keys(SUIKIN.SETS).map(s => [s, s]), heard.set, v => { heard.set = v; ring("press", "A button", canvas); }),
		canvas, told,
		make("div", { class: "row" }, down, ...Object.keys(SUIKIN.SOUNDS).map(k => one(k, HEARD[k] ?? k)), one(SUIKIN.BELL, "A timer")),
		make("div", { class: "volume" }, mutes, make("label", {}, many, range)));
	loud(); draw(); sound.tell_();
	const off = hear("look", draw), sized = resized(() => { bars = []; draw(); }); sized.observe(canvas);
	return () => { waits.forEach(clearTimeout); off(); quiet(); sized.disconnect(); clock.all.delete(it); };
};
return pieces;
};
