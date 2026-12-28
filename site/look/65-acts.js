// The first page as one take, like the film of the desktop: a scene fills the window, the living
// wallpaper is all there is behind it, and on the way from one to the next the world changes. The
// keys that do on the desktop what a scene shows stand at the lower left, as in the film.

const pills = {
	box: null, all: [],
	/** What was pressed: the same again counts up. A hint only stays longer. */
	show(text, stay = 1500, hint = false) {
		this.box ??= document.body.appendChild(make("div", { id: "pills", "aria-hidden": "true" }));
		let it = this.all.at(-1);
		if (hint) it = this.all.find(o => o.text === text);
		if (it?.text === text) { if (!hint) it.el.textContent = `${text} ×${++it.n}`; clearTimeout(it.wait); }
		else {
			it = { text, n: 1, el: make("span", {}, text) }; this.all.push(it); this.box.append(it.el);
			while (this.all.length > 3) this.drop(this.all[0]);
		}
		it.wait = setTimeout(() => this.drop(it), stay);
	},
	drop(it) {
		const i = this.all.indexOf(it);
		if (i < 0) return;
		clearTimeout(it.wait);
		this.all.splice(i, 1);
		it.el.classList.add("off");
		setTimeout(() => it.el.remove(), calm() ? 0 : 420);
	},
};

const acts = {
	now: null, away: false, played: new WeakSet(),
	begin(desk) {
		const all = $$(".act", desk);
		this.now = null;
		if (!all.length) { this.home(); return; }
		const stops = [$(".hero", desk), ...all];
		let waits = false, wait, y = scrollY, soon = null;
		const look_ = () => {
			waits = false;
			const d = scrollY - y; y = scrollY;
			// The wallpaper is drawn along by the hand, as it is by a change of workspace.
			if (d && !calm() && wall.glass) {
				const s = wall.springs;
				s.shift.speed += clamp(d / innerHeight, -0.5, 0.5) * 0.9;
				s.flow.goal += Math.min(0.06, Math.abs(d) / innerHeight * 0.22);
				clock.add(wall);
			}
			let at = stops[0];
			for (const a of all) if (a.getBoundingClientRect().top < innerHeight * 0.52) at = a;
			if (at === soon) return;
			soon = at; clearTimeout(wait);
			// Not for one that only flies past.
			wait = setTimeout(() => this.enter(at, stops, d), 130);
		};
		const roll = () => { if (!waits) { waits = true; requestAnimationFrame(look_); } };
		addEventListener("scroll", roll, { passive: true });
		// What a scene has comes in once, when a quarter of it is in sight.
		const eye = new IntersectionObserver(seen => {
			for (const s of seen) if (s.isIntersecting) { s.target.classList.add("in"); eye.unobserve(s.target); }
		}, { rootMargin: "0px 0px -22% 0px" });
		for (const a of all) eye.observe(a);
		desk.classList.add("plays");
		running.push(() => { clearTimeout(wait); eye.disconnect(); removeEventListener("scroll", roll); this.now = null; });
		look_();
	},
	enter(at, stops, d) {
		const first = !this.now; this.now = at;
		for (const it of [...pills.all]) pills.drop(it);
		// The keys are pressed, and what is shown does it: once, and only until somebody takes it over.
		const keys = at.dataset.pressed ? at.dataset.pressed.split(" ") : [],
			piece = this.played.has(at) || calm() ? null : $("[data-piece]", at);
		this.played.add(at);
		keys.forEach((k, i) => setTimeout(() => {
			if (this.now !== at) return;
			pills.show(k.replaceAll("+", " + "), 2600, true);
			piece?.dispatchEvent(new CustomEvent("play", { detail: k.split("+").at(-1) }));
		}, 700 + 1100 * i));
		const { look: name, scene } = at.dataset, next = stops[stops.indexOf(at) + 1];
		if (next?.dataset.scene) shader(next.dataset.scene).then(() => wall.prepare(next.dataset.scene)).catch(() => {});
		if (!look.follows || calm()) return;
		if (name) { this.away = true; look.visit({ look: name, scene }, [innerWidth / 2, d < 0 ? 0 : innerHeight]); }
		else if (!first) this.home([innerWidth / 2, 0]);
	},
	/** Where a link into the page leads: a scene is seen whole. */
	place(at) { const act = at.closest(".act"); return act && at === $("h2", act) ? act : at; },
	/** Back to the look the visitor came with. */
	home(from) {
		if (this.away) {
			this.away = false;
			if (look.follows)
				setTimeout(() => look.visit({ look: look.system(), scene: LOOKS[look.system()].scenes[0] }, from), from ? 0 : 520);
		}
	},
};
