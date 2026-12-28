// What everything else stands on: finding things, remembering, and one clock for all that moves.
const $ = (what, from = document) => from.querySelector(what);
const $$ = (what, from = document) => [...from.querySelectorAll(what)];
const clamp = (x, a, b) => Math.max(a, Math.min(b, x));
const root = document.documentElement;

/** An element: make("button", { class: "round", onclick }, "text", child). */
function make(tag, has = {}, ...inside) {
	const it = document.createElement(tag);
	for (const [k, v] of Object.entries(has)) {
		if (k.startsWith("on")) it.addEventListener(k.slice(2), v);
		else if (v === true) it.setAttribute(k, "");
		else if (v !== false && v != null) it.setAttribute(k, v);
	}
	it.append(...inside.filter(x => x != null));
	return it;
}

// A browser may forbid storing anything. Then the choices last as long as the page.
const memory = {
	get(k) { try { return localStorage.getItem("kazahana-" + k); } catch { return null; } },
	set(k, v) {
		try {
			v == null ? localStorage.removeItem("kazahana-" + k) : localStorage.setItem("kazahana-" + k, v);
		} catch { /* nothing to do */ }
	},
};

const less = matchMedia("(prefers-reduced-motion: reduce)");
/** Whether to do without movement: as the system asks, or as chosen in the island. */
const calm = () => less.matches || root.hasAttribute("data-calm");

/** Whether the site may be heard, and how loud. It is remembered, and one place says it to all that ring. */
const sound = {
	on: memory.get("sound") !== "off", volume: clamp(Number(memory.get("volume") ?? 0.8) || 0, 0, 1),
	turn(on = !this.on) {
		this.on = on;
		memory.set("sound", on ? null : "off");
		this.ready();
		this.tell_();
		$("#said").textContent = on ? "Sound on" : "Muted";
	},
	loud(volume) { this.volume = volume; memory.set("volume", volume); this.tell_(); },
	/** The engine comes once a page stands. heard.js says when what is heard. */
	ready() { if (this.on) load("sounds.js").then(() => { this.now ??= HEARS({ sound, heard, island, sign, memory }); }, () => {}); },
	/** A kind of the desktop's, from where `it` is. way: up or down, for a step in a list. */
	play(kind, it, way) { this.now?.(kind, it, way); },
	tell_() { globalThis.suikin?.mute(!this.on || !this.volume); tell("sound"); },
};

// One clock. It only runs while something moves, and its steps are the desktop's own (pace() in
// seseragi/water.mjs): they add up to the real time on every screen, whether 60, 120 or 144 Hz.
const clock = {
	all: new Set(), last: 0, on: false, pacer: Water.pacer(),
	add(it) {
		this.all.add(it);
		if (this.on) return;
		this.on = true; this.last = 0; Water.rested(this.pacer);
		requestAnimationFrame(t => this.beat(t));
	},
	beat(t) {
		const took = this.last ? (t - this.last) / 1000 : 0, dt = Water.pace(this.pacer, took);
		this.last = t;
		power.frame(took);
		for (const it of [...this.all]) if (!it.advance(dt)) this.all.delete(it);
		if (this.all.size) { requestAnimationFrame(t => this.beat(t)); return; }
		this.on = false; power.rest();
	},
	/** Some empty frames at the beginning, from which it learns how often the screen shows one. */
	begin(n = 6) { this.add({ advance: () => --n > 0 }); },
};

/** A value on one of the desktop's springs (seseragi/water.mjs). */
class Spring {
	constructor(value = 0, feel = "flow", epsilon = 0.002) {
		this.value = this.goal = value;
		this.speed = 0;
		this.feel = feel;
		this.epsilon = epsilon;
	}
	get moving() { return !Water.still(this.value, this.speed, this.goal, this.epsilon); }
	advance(dt) {
		if (!this.moving) { this.value = this.goal; this.speed = 0; return false; }
		const feel = typeof this.feel === "string" ? Water.FEELS[this.feel] : this.feel;
		const next = Water.step(this.value, this.speed, this.goal, feel[0], feel[1], dt);
		this.value = next[0]; this.speed = next[1];
		return true;
	}
	jump(to = this.goal) { this.value = this.goal = to; this.speed = 0; }
}

/** Some springs and how to draw them. Call wake() after giving them new goals. */
class Motion {
	constructor(springs, draw) { this.springs = springs; this.draw = draw; }
	wake() {
		if (calm()) { for (const s of this.springs) s.jump(); this.draw(false); return; }
		clock.add(this);
	}
	advance(dt) {
		let on = false;
		for (const s of this.springs) on = s.advance(dt) || on;
		this.draw(on);
		return on;
	}
}

/** "#cba6f7" or "rgb(…)" as [r, g, b, a], 0 to 1. */
const colours = make("canvas", { width: 1, height: 1 }).getContext("2d", { willReadFrequently: true });
function rgba(text, a = 1) {
	colours.clearRect(0, 0, 1, 1); colours.fillStyle = text; colours.fillRect(0, 0, 1, 1);
	const [r, g, b] = colours.getImageData(0, 0, 1, 1).data;
	return [r / 255, g / 255, b / 255, a];
}
/** Qt hands its colours to a shader multiplied by their opacity, so we do too. */
const thick = ([r, g, b, a]) => [r * a, g * a, b * a, a];
const token = name => getComputedStyle(root).getPropertyValue("--" + name).trim();

/** What the page tells its pieces: "look" (other colours) and "go" (another page). */
const news = new EventTarget();
const tell = (what, detail) => news.dispatchEvent(new CustomEvent(what, { detail }));

// Pieces of a page that are alive: <div data-piece="strand">. Each gets its element and may
// return a function that ends it. They start when they come near the window, not before.
const pieces = {};
let running = [];
/** all: at once, for a page that opens farther down: a piece above may not grow afterwards. */
function start(from, all) {
	const wake = it => {
		eye.unobserve(it);
		const stop = pieces[it.dataset.piece]?.(it);
		if (stop) running.push(stop);
		it.dataset.alive = "";
	};
	const eye = new IntersectionObserver(seen => { for (const s of seen) if (s.isIntersecting) wake(s.target); }, { rootMargin: "300px" });
	for (const it of $$("[data-piece]", from)) all ? wake(it) : eye.observe(it);
	running.push(() => eye.disconnect());
}
function stopAll() { for (const f of running) f(); running = []; }
/** Tells when an element has another size, in the next frame: what it changes may change sizes too. */
const resized = f => new ResizeObserver(() => requestAnimationFrame(f));
/** Listens to the news for as long as the page is there. */
function hear(what, f) { news.addEventListener(what, f); return () => news.removeEventListener(what, f); }
