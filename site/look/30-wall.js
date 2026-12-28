// The living wallpaper. It is drawn by the desktop's shader and moves for the same reasons
// (seseragi/LivingScene.qml): something happened. At rest it draws nothing at all.
const wall = {
	springs: {
		flow: new Spring(0, [2.8, 0]), shift: new Spring(0, [2.0, 0.04]), part: new Spring(0, [2.5, 0.02]), wake: new Spring(0, [2.6, 0]),
	},
	origin: [0.5, 0.5], fine: matchMedia("(pointer: fine)").matches ? 1 : 0.6, glass: null, scene: "", FULL: 3840 * 2160,
	MOVING: 2560 * 1600,
	begin() {
		const canvas = $("#wall canvas");
		// A computer that would have to draw it without a graphics card gets the still picture.
		try {
			this.glass = new Glass(canvas, { alpha: false, failIfMajorPerformanceCaveat: true });
		} catch {
			root.classList.add("plain");
			return;
		}
		this.glass.back = () => this.rest();
		// Where the mist and the waves had drifted to on the page before.
		try { this.springs.flow.jump(Number(sessionStorage.getItem("kazahana-flow")) || 0); } catch { /* from the start */ }
		this.scene = root.dataset.scene;
		let wait;
		addEventListener("resize", () => { clearTimeout(wait); wait = setTimeout(() => this.rest(), 80); });
		news.addEventListener("look", () => this.take());
		this.take();
	},
	/** The scene of the look that the page has now. Until it is there, its still picture is seen. */
	async take() {
		const scene = this.scene = root.dataset.scene, canvas = this.glass.canvas, there = LIVING.includes(scene);
		root.classList.toggle("plain", !there);
		if (!there || !SHADERS[scene]) canvas.classList.remove("there");
		if (!there) return;
		try { await shader(scene); } catch { root.classList.add("plain"); return; }
		if (scene !== this.scene) return;
		// A card nobody has met yet first draws a small picture, so that a weak one does not hang on a
		// large one. Twice, as the first time it is still getting ready.
		if (!power.known) {
			const few = 0.25e6;
			for (let i = 0; i < 2 && !this.moves; i++) {
				this.paint(few);
				const cost = await power.time(this.glass.gl, few);
				if (i && cost * few > 0.012) power.cost = cost;
			}
			power.known = true; power.keep();
		}
		if (scene !== this.scene) return;
		if (!this.moves) this.rest();
		requestAnimationFrame(() => canvas.classList.add("there"));
	},
	prepare(name) { if (this.glass && LIVING.includes(name)) this.glass.prepare(name); },
	get moves() { return clock.all.has(this); },
	/** Draws it with at most so many dots. */
	paint(most) {
		const { glass, springs: s } = this;
		if (!glass || glass.lost || !SHADERS[this.scene]) return;
		const k = Math.min(devicePixelRatio || 1, 2, Math.sqrt(most / (innerWidth * innerHeight))), w = innerWidth * k, h = innerHeight * k;
		power.dots += w * h;
		glass.size(w, h);
		glass.draw(this.scene, [0, 0, 1, 1], {
			light: LOOKS[root.dataset.look].light ? 1 : 0, dress: LOOKS[root.dataset.look].dress, quality: this.fine, area: [w, h], origin: this.origin,
			mistFlow: s.flow.value, parallax: s.shift.value, partAmt: s.part.value, wakeAmt: s.wake.value,
		});
	},
	rest() { this.paint(power.still(this.FULL)); },
	react(kind, way = 1, x = 0.5, y = 0.5) {
		if (calm() || !this.glass) return;
		const s = this.springs, k = this.fine > 0.8 ? 1 : 0.7, turn = (spring, by) => { spring.speed += by; };
		if (kind === "workspace") { turn(s.shift, way * 1.15 * k); s.flow.goal += way * 0.52 * k; }
		else {
			this.origin = [clamp(x, 0.05, 0.95), clamp(y, 0.05, 0.95)];
			if (kind === "close") { turn(s.part, 2.45 * k); s.flow.goal += 0.42 * k; }
			if (kind === "open") { turn(s.part, 1.1 * k); s.flow.goal += 0.22 * k; }
			if (kind === "arrive") { this.origin = [0.5, 0.5]; turn(s.wake, 7.3 * k); s.flow.goal += 0.48 * k; }
		}
		clock.add(this);
	},
	advance(dt) {
		let on = false;
		for (const s of Object.values(this.springs)) on = s.advance(dt) || on;
		// While it moves, as many dots as this computer can fill in time, and all of them at rest.
		if (on)
			this.paint(
				Math.min(this.MOVING, innerWidth * innerHeight * Math.min(1.5, devicePixelRatio || 1) ** 2) * (0.8 * power.share) ** 2
			);
		else {
			this.rest();
			try { sessionStorage.setItem("kazahana-flow", this.springs.flow.value); } catch { /* next time from the start */ }
		}
		return on;
	},
};
