// Another look, as the desktop changes it. For an accent a drop falls out of the island and bursts,
// and the new colour runs out behind its ring (seseragi/effects/Plunge.qml); a theme or a wallpaper
// opens as a circle. The browser holds the picture of the page as it was, and shows the new one
// inside.
const look = {
	busy: false, goal: null, own: !memory.get("accent"),
	now() { return { look: root.dataset.look, accent: root.dataset.accent, scene: root.dataset.scene }; },
	/** What it is, or will be when the change that runs is done. */
	want() { return this.goal ?? this.now(); },
	/** Fills in what was not said: the theme's own colour, and its wallpaper of the same kind. */
	whole(next) {
		const was = this.want(), of = LOOKS[next.look ?? was.look], n = { ...was, ...next };
		if (next.accent) this.own = next.accent === "own";
		else if (LOOKS[was.look].family !== of.family) this.own = true;
		if (next.look && next.look !== was.look && !next.scene) n.scene = of.scenes[Math.max(0, LOOKS[was.look].scenes.indexOf(was.scene))];
		if (!of.scenes.includes(n.scene)) n.scene = of.scenes[0];
		if (this.own || !of.accents[n.accent]) n.accent = of.accent;
		return n;
	},
	put(n) {
		// Another theme has other letters. What is read stays where it is.
		const at = acts.now, was = at?.getBoundingClientRect().top;
		for (const k of ["look", "accent", "scene"]) root.dataset[k] = n[k];
		if (at) scrollBy({ top: at.getBoundingClientRect().top - was, behavior: "instant" });
		const of = LOOKS[n.look];
		for (const m of $$('meta[name="theme-color"]')) { m.removeAttribute("media"); m.content = of.ground; }
		tell("look");
	},
	/** Until something was chosen, the site is dark or light as the system is. */
	get follows() { return !memory.get("chosen"); },
	system: () => matchMedia("(prefers-color-scheme: light)").matches ? "light" : "dark",
	/** For as long as something is in sight. It is not remembered. */
	visit(next, at) { return this.change(next, at, false); },
	follow(on = true) {
		if (on) this.change({ look: this.system() });
		memory.set("look", on ? null : this.want().look); memory.set("chosen", on ? null : 1);
		tell("look");
	},
	/** next: {look, accent, scene}; the accent "own" is the theme's. at: where on the window a new
	 *  wallpaper opens, or the drop of a new accent lands. Asked again while it runs, it goes on to what was asked last. */
	async change(next, at = null, kept = true) {
		const was = this.want(), n = this.goal = this.whole(next), other = () => Object.keys(n).some(k => this.goal[k] !== this.now()[k]);
		this.at = at;
		if (kept) {
			memory.set("look", n.look);
			memory.set("scene", n.scene);
			memory.set("accent", this.own ? null : n.accent);
			memory.set("chosen", 1);
		}
		if (kept && Object.keys(n).some(k => n[k] !== was[k]))
			sound.play(n.look === was.look && n.scene === was.scene ? "splash" : "choose");
		if (this.busy) { this.swap?.skipTransition(); return; }
		this.busy = true;
		if (!other()) tell("look");
		while (other()) {
			if (calm() || !document.startViewTransition || !drops.ready()) this.put(this.goal);
			else await this.go();
		}
		this.goal = null; this.busy = false;
	},
	async go() {
		const was = this.now(), pill = $("#island .now").getBoundingClientRect(), home = [pill.x + pill.width / 2, pill.bottom - 10],
			drop = this.goal.look === was.look && this.goal.scene === was.scene, middle = this.at ?? [innerWidth / 2, innerHeight / 2];
		wall.prepare(this.goal.scene);
		if (drop) await drops.fall(home, middle, () => LOOKS[this.goal.look].accents[this.goal.accent].fill, LOOKS[was.look].light);
		const n = this.goal, from = drop ? middle : this.at ?? home;
		root.classList.add("splash"); root.classList.toggle("opens", !drop);
		const swap = this.swap = document.startViewTransition(() => this.put(n));
		try {
			await swap.ready;
			const { frames, time } = drop ? drops.land(LOOKS[n.look].light) : opening(from);
			root.animate(frames, { duration: time * 1000, easing: "linear", pseudoElement: "::view-transition-new(root)" });
			wall.react("open", 1, from[0] / innerWidth, from[1] / innerHeight);
			await swap.finished;
		} catch (e) {
			// Skipped for the next one, or because the page is out of sight: the new look is there all the same.
			await swap.updateCallbackDone;
			if (e.name !== "AbortError" && e.name !== "InvalidStateError") console.warn(e);
		}
		this.swap = null; drops.end(); root.classList.remove("splash", "opens");
	},
};
/** The circle in which a new theme opens, for the browser's own clock: on the spring of the
 *  desktop's backdrop, and so wide at last that its soft edge is outside the window. */
function opening([x, y]) {
	const far = 1.3 * Math.hypot(Math.max(x, innerWidth - x), Math.max(y, innerHeight - y)), [settle, swing] = [0.7, 0],
		time = settle * 1.45, frames = [];
	for (let i = 0; i <= 30; i++) {
		const r = i === 30 ? far : far * Water.step(0, 0, 1, settle, swing, time * i / 30)[0];
		frames.push({ maskSize: `${2 * r}px ${2 * r}px`, maskPosition: `${x - r}px ${y - r}px` });
	}
	return { frames, time };
}

// The drop itself, on a canvas of its own above the page.
const drops = {
	glass: null, canvas: null, tried: false,
	ready() {
		if (!this.tried) {
			this.tried = true;
			this.canvas = $("#drop");
			try { this.glass = new Glass(this.canvas, { alpha: true }); this.glass.prepare("plunge"); } catch { this.glass = null; }
		}
		return !!this.glass && !this.glass.lost;
	},
	set(home, at) {
		const high = innerHeight, w = innerWidth / high, k = p => [p[0] / high, p[1] / high];
		Object.assign(this, { ratio: w, home: k(home), at: k(at), t: 0 });
		this.end_ = Math.hypot(Math.max(this.at[0], w - this.at[0]), Math.max(this.at[1], 1 - this.at[1]));
	},
	/** dye: tells the colour, which may still change on the way. */
	fall(home, at, dye, day) {
		this.set(home, at);
		this.day = day; this.canvas.classList.add("on"); this.turn = Math.random() * 15;
		return new Promise(done => {
			this.advance = dt => {
				this.t += dt; this.colour = rgba(dye());
				const u = this.t / Plunge.PLUNGE.fall;
				this.paint(u < 1 ? Plunge.falling(u, this.home, this.at) : Plunge.falling(1, this.home, this.at), null);
				if (u < 1) return true;
				done(); return false;
			};
			clock.add(this);
		});
	},
	/** From here on the ring runs. Returns how the new picture opens behind it, for the browser's own clock. */
	land(day) {
		const { run } = Plunge.PLUNGE, x = this.at[0] * innerHeight, y = this.at[1] * innerHeight, frames = [];
		for (let i = 0; i <= 30; i++) {
			const l = Plunge.landed(run * i / 30, this.end_);
			frames.push({ clipPath: `circle(${Math.max(0, l.front - 0.012) * innerHeight}px at ${x}px ${y}px)` });
		}
		this.day = day; this.t = 0;
		const began = performance.now();
		this.advance = () => {
			this.t = (performance.now() - began) / 1000;
			this.paint(null, Plunge.landed(Math.min(this.t, run), this.end_));
			return this.t < run;
		};
		this.paint(null, Plunge.landed(0, this.end_));
		clock.add(this);
		return { frames, time: run };
	},
	end() { this.canvas.classList.remove("on"); this.glass?.clear(); },
	paint(d, l) {
		this.glass.size(innerWidth * this.dots(), innerHeight * this.dots());
		this.glass.clear();
		splash((...a) => this.glass.draw(...a), this, d, l, innerHeight * this.dots());
	},
	dots() { return Math.min(1.25, devicePixelRatio || 1); },
};
/** One drop (d) or one ring (l), in an area `ratio` wide and 1 high. */
function splash(draw, { at, home, ratio, colour, day, turn }, d, l, high) {
	const box = Plunge.reach(at, l, d, ratio);
	if (!(box[2] > 0 && box[3] > 0)) return;
	const tone = (c, k) => { const t = Plunge.tone(c, day); return [t[0], t[1], t[2], t[3] * k]; };
	const wet = tone(colour, l ? l.thick : 1), shade = day ? [wet[0] * 0.45, wet[1] * 0.45, wet[2] * 0.45, 0.45] : [0, 0, 0, 0.9];
	const far = Math.max(0.001, Math.hypot(at[0] - home[0], at[1] - home[1]));
	draw("plunge", [box[0] / ratio, box[1], box[2] / ratio, box[3]], {
		part: box, pixel: 1 / high, count: Plunge.PLUNGE.count, turn, at,
		front: l?.front, hollow: l?.hollow, tall: l?.tall ?? 1, film: l?.film, far: l?.far, bead: l?.bead, drawn: l?.drawn, bulge: l?.bulge,
		falling: d ? 1 : 0, lift: d?.lift, head: d?.head, tail: d?.tail, lean: [(at[0] - home[0]) / far, (at[1] - home[1]) / far],
		color: thick(l ? wet : [0, 0, 0, 0]), next: thick(d ? wet : [0, 0, 0, 0]), shine: thick([1, 1, 1, 0.92]), shade: thick(shade),
		under: thick(shade),
	});
}
