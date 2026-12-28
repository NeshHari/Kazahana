// The island, as on the desktop (Bar.qml and Panels.qml of the quickshell folder): three pills at the
// top, and a panel that slides down over the middle one. Without this file the header is a row of
// plain links.

// ---------------------------------------------------------------- Keys
// Every key of the site is one line in a group: what answers a key and what the list of keys shows
// are the same lines. on: the keys, several with spaces between them; or: others that do the same;
// act: the name of what it does; hint: the word at the foot of a panel; plain: a key alone, which
// can be switched off. None has Super or Alt: those belong to the reader's own desktop and browser.
const KEYS = [], MAC = /Mac|iPhone|iPad/.test(navigator.platform);
function keys(name, says, lines, has = {}) { KEYS.push({ name, says, lines, ...has }); return lines; }
const isLetter = k => k.length === 1 && k.toLowerCase() !== k.toUpperCase();
/** The keys that are down, as in the lines: "Shift+j". A sign like ? is itself, however it is typed. */
function pressed(e) {
	const k = e.key === " " ? "Space" : isLetter(e.key) ? e.key.toLowerCase() : e.key, isSign = k.length === 1 && !isLetter(k);
	return [
		e.metaKey && (MAC ? "Cmd" : "Super"), e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && !isSign && "Shift", k
	].filter(Boolean).join("+");
}
/** Does what a line says for this key. An act that returns false has not used it. */
function answer(lines, e, acts) {
	const k = pressed(e), line = lines.find(l => l.on.split(" ").includes(k) || l.or?.split(" ").includes(k));
	if (!line || acts[line.act](e) === false) return false;
	e.preventDefault(); e.stopPropagation();
	pills.show(k.split("+").map(cap).join(" + "));
	return true;
}
const CAPS = { ArrowLeft: "←", ArrowRight: "→", ArrowUp: "↑", ArrowDown: "↓", Escape: "Esc", Delete: "Del", Cmd: "⌘" };
const cap = k => CAPS[k] ?? (isLetter(k) ? k.toUpperCase() : k);
/** The caps of a line, each key of it as a row of them. */
const caps = line => (line.caps ?? line.on).split(" ").map(c => c.split("+").map(cap));
/** Whether keys are letters there, because somebody writes. */
const writes = it => !!it.matches?.("input:not([type=range], [type=checkbox]), textarea, select, [contenteditable]");
const WAYS = { ArrowLeft: [-1, 0], h: [-1, 0], ArrowRight: [1, 0], l: [1, 0], ArrowUp: [0, -1], k: [0, -1], ArrowDown: [0, 1], j: [0, 1] };

/** The nearest of all these from one of them, that way. What lies off the line counts far more. */
function nearest(from, all, [dx, dy]) {
	const a = from.getBoundingClientRect(), mid = r => [r.x + r.width / 2, r.y + r.height / 2], [ax, ay] = mid(a);
	let best = null, least = Infinity;
	for (const it of all) {
		const b = it.getBoundingClientRect(), [bx, by] = mid(b), on = (bx - ax) * dx + (by - ay) * dy;
		if (it === from || on < 2) continue;
		const gap = dx ? Math.max(0, b.y - a.bottom, a.y - b.bottom) : Math.max(0, b.x - a.right, a.x - b.right),
			off = dx ? Math.abs(by - ay) : Math.abs(bx - ax);
		if (dx && on < gap) continue;
		const cost = on + (gap && 100 + 3 * gap) + 0.2 * off;
		if (cost < least) { least = cost; best = it; }
	}
	return best;
}
/** The keys of some lines for the foot of what has them. One that needs no other key can be clicked. */
const hintsOf = (lines, acts, not) => lines.filter(l => l.hint).map(l => {
	const all = caps(l), it = hint((/^Arrow|^. .$/.test(l.on) ? all : [all[0]]).map(c => c.join(" ")).join(" "), l.hint);
	if (!l.on.includes(" ") && !not.includes(l.act)) {
		it.className = "does";
		it.addEventListener("mousedown", e => e.preventDefault());
		it.addEventListener("click", e => acts[l.act](e));
	}
	return it;
});

/** The way of an arrow or of h, j, k and l, also with Shift. */
const wayOf = e => WAYS[pressed(e).split("+").pop()];

const ANYWHERE = keys("Everywhere", "On every page", [
	{ on: "/", does: "Find", act: "find", plain: true },
	{ on: MAC ? "Cmd+k" : "Ctrl+k", does: "Find, even while typing", act: "find" },
	{ on: "?", does: "Show the keys", act: "keys", plain: true },
	{ on: "Escape", does: "Back", near: "Cancels a drag, leaves a demo or a text field, or closes the island", act: "back" },
], { sign: "keys" });
const INSIDE = keys("The island", "While it is open", [
	{ on: "Tab", does: "Next panel", act: "next", hint: "Next" },
	{ on: "Shift+Tab", does: "Previous panel", act: "before" },
	{ on: "Escape", does: "Close", act: "back", hint: "Close" },
], { sign: "island" });
const OF = {
	find: keys("Find", "In the island", [
		{ on: "ArrowUp ArrowDown", does: "Choose", act: "none", hint: "Choose" },
		{ on: "Enter", does: "Open", act: "none", hint: "Open" },
	], { sign: "search" }),
	pages: keys("Pages", "In the island", [
		{ on: "ArrowLeft ArrowUp ArrowDown ArrowRight", or: "h k j l", does: "Choose", act: "walk", hint: "Choose" },
		{ on: "1 2 3 4 5 6 7 8 9", caps: "1–" + GROUPS.length, does: "Jump to a group", act: "group", hint: "Group" },
		{ on: "Enter Space", does: "Open", act: "use", hint: "Open" },
	], { sign: "pages" }),
	looks: keys("Options", "In the island", [
		{ on: "ArrowLeft ArrowUp ArrowDown ArrowRight", or: "h k j l", does: "Choose", act: "walk", hint: "Choose" },
		{ on: "Enter Space", does: "Apply", act: "use", hint: "Apply" },
		{ on: "t", does: "Dark or light", act: "pair", hint: "Dark, light" },
		{ on: "c", does: "Next accent", act: "accent", hint: "Accent" },
		{ on: "Shift+c", does: "Previous accent", act: "accentBefore" },
		{ on: "p", does: "Next wallpaper", act: "scene", hint: "Wallpaper" },
		{ on: "m", does: "Mute, unmute", act: "mute", hint: "Mute" },
		{ on: "r", does: "Toggle reduced motion", act: "motionToo", hint: "Motion" },
	], { sign: "options" }),
	keys: [
		{ on: "ArrowUp ArrowDown", does: "Choose a group", act: "groupOfKeys", hint: "Group" },
		{ on: "Enter", does: "All bindings of the desktop", act: "theirs", hint: "The desktop's keys" },
	],
};
// ---------------------------------------------------------------- The highlight
/** What lies under the chosen one. Its front runs ahead and its end follows, like something thick. */
class Honey {
	constructor(box, pad = 0) {
		this.box = box; this.pad = pad; this.at = null;
		this.el = make("span", { class: "honey", "aria-hidden": "true" }); box.prepend(this.el);
		const s = () => new Spring(0, "honey", 0.2);
		this.s = { left: s(), right: s(), top: s(), bottom: s(), on: new Spring(0, "still") };
		this.motion = new Motion(Object.values(this.s), () => this.draw());
	}
	to(it) {
		const s = this.s, was = this.at;
		this.at = it; s.on.goal = it ? 1 : 0;
		if (it) {
			// Where it is laid out, not where a movement has it just now.
			let x = -this.pad, y = -this.pad;
			for (let n = it; n && n !== this.box; n = n.offsetParent) { x += n.offsetLeft; y += n.offsetTop; }
			const right = x > s.left.goal, down = y > s.top.goal, FRONT = [0.2, 0], END = [0.42, 0];
			s.left.feel = right ? END : FRONT;
			s.right.feel = right ? FRONT : END;
			s.top.feel = down ? END : FRONT;
			s.bottom.feel = down ? FRONT : END;
			s.left.goal = x;
			s.right.goal = x + it.offsetWidth + 2 * this.pad;
			s.top.goal = y;
			s.bottom.goal = y + it.offsetHeight + 2 * this.pad;
			if (!was && s.on.value < 0.05) for (const k of ["left", "right", "top", "bottom"]) s[k].jump();
		}
		this.motion.wake();
	}
	draw() {
		const { left, right, top, bottom, on } = this.s, e = this.el.style;
		e.transform = `translate(${left.value}px, ${top.value}px)`;
		e.width = Math.max(0, right.value - left.value) + "px";
		e.height = Math.max(0, bottom.value - top.value) + "px";
		e.opacity = clamp(on.value, 0, 1);
	}
}

// ---------------------------------------------------------------- The island
// Its panels: name, sign and width in rem.
const VIEWS = {
	find: ["Find", "search", 45], pages: ["Pages", "pages", 56], looks: ["Options", "options", 47], keys: ["Keys", "keys", 58]
};
const island = {
	view: null, views: {}, found: [], at: 0,
	begin() {
		const el = this.el = $("#island"), bar = this.bar = $(".bar", el);
		$("svg.unseen").insertAdjacentHTML(
			"beforeend", Object.entries(SIGNS).map(([k, v]) => `<symbol id="i-${k}" viewBox="0 0 24 24">${v}</symbol>`).join("")
		);
		this.spaces = make(
			"span", { class: "spaces", role: "group", "aria-label": "Groups of pages" },
			...GROUPS.map(g => make("a", { href: g.pages[0].u, title: g.pages.map(p => p.name).join(", ") }, g.name))
		);
		this.left = make("div", { class: "pill left" }, $(".home", bar), this.spaces, $(".where", bar));
		this.time = make("b");
		this.day = make("span", { class: "day" });
		this.tells = make("span", { class: "flash", "aria-hidden": "true" });
		this.clock = make("span", { class: "clock" }, make("span", { class: "unseen" }, "Find, "), this.time, this.day);
		this.pill = make("button", { type: "button", class: "pill now", "aria-haspopup": "dialog", title: "Find" }, this.clock, this.tells);
		this.right = make(
			"div", { class: "pill right" }, ...$$(".tab", bar),
			make(
				"button", { type: "button", class: "tab", "data-view": "keys", "aria-label": "Keys" }, sign("keys"),
				make("span", {}, "Keys")
			)
		);
		bar.replaceChildren(this.left, this.pill, this.right);

		this.ways = make(
			"div", { class: "ways", role: "tablist", "aria-label": "Panels" },
			...Object.entries(VIEWS).map(
				([k, [name, icon]]) => make(
					"button",
					{
						type: "button", role: "tab", tabindex: "-1", "data-way": k, "aria-label": name,
						onclick: () => this.view === k ? this.close() : this.open(k)
					},
					sign(icon), make("span", {}, name)
				)
			)
		);
		this.sheet = make("div", { class: "sheet", role: "tabpanel", tabindex: "-1" });
		this.foot = make("p", { class: "hints", "aria-hidden": "true" });
		this.inside = make(
			"div", { class: "inside" },
			make(
				"div", { class: "top" }, this.ways,
				make(
					"button", { type: "button", class: "shut", "aria-label": "Close", tabindex: "-1", onclick: () => this.close() },
					sign("close")
				)
			),
			this.sheet, this.foot
		);
		this.panel = make(
			"div", { class: "panel", role: "dialog", "aria-modal": "true", inert: true }, make("i", { class: "glass" }),
			make("i", { class: "base" }), this.inside
		);
		el.append(this.panel);
		this.shade = make("div", { id: "shade", onclick: () => this.close() }); el.before(this.shade);

		this.tabs = $$("[data-view]", bar);
		for (const t of this.tabs) {
			t.setAttribute("role", "button"); t.setAttribute("aria-expanded", "false"); t.setAttribute("aria-haspopup", "dialog");
			t.addEventListener("click", e => {
				e.preventDefault();
				this.view === t.dataset.view ? this.close() : this.open(t.dataset.view);
			});
			t.addEventListener("keydown", e => { if (e.key === " " && t.localName === "a") { e.preventDefault(); t.click(); } });
		}
		this.over = new Honey(this.right);
		this.right.addEventListener("pointerover", e => { const t = e.target.closest(".tab"); if (t) this.over.to(t); });
		this.right.addEventListener("pointerleave", () => this.over.to(null));
		this.bead = new Honey(this.spaces); this.bead.el.classList.add("drop");
		// The arrows go through a pill, and a digit to its group, as Super and a digit do there.
		for (const row of [this.spaces, this.right]) row.addEventListener("keydown", e => {
			const k = pressed(e), way = k.startsWith("Arrow") && WAYS[k], all = $$("a, button", row).filter(x => x.offsetWidth);
			if (way) { e.preventDefault(); all[(all.indexOf(e.target) + way[0] + way[1] + all.length) % all.length].focus(); }
			else if (row === this.spaces && all[k - 1]) { e.preventDefault(); all[k - 1].click(); }
		});
		this.pull();

		const px = (v, feel) => new Spring(v, feel, 0.2);
		const s = this.s = {
			shown: new Spring(0, [0.32, 0.004], 0.0005), w: px(0, [0.34, 0.004]), h: px(0, [0.34, 0.004]), veil: new Spring(0, "still"),
			left: px(0, "flow"), now: px(0, "flow"), pulled: px(0, "drop"), tells: new Spring(0, "still"),
			fallLeft: px(0, [0.56, 0.025]), fallNow: px(0, [0.59, 0.04]), fallRight: px(0, [0.67, 0.025]) };
		this.motion = new Motion(Object.values(s), () => this.draw());
		const again = () => { this.follow(true); this.fit(); };
		// Styles and letters may both come after the script.
		addEventListener("resize", again); addEventListener("load", again); document.fonts.addEventListener("loadingdone", again);
		hear("look", () => { again(); this.redo(); });
		addEventListener("keydown", e => this.key(e));
		const tick = () => {
			const d = new Date(), of = (names, i) => names.split(" ")[i];
			this.time.textContent = [d.getHours(), d.getMinutes()].map(x => String(x).padStart(2, "0")).join(":");
			this.day.textContent = `${of("Sun Mon Tue Wed Thu Fri Sat", d.getDay())} ${d.getDate()} ${of("Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec", d.getMonth())}`;
			this.follow(); setTimeout(tick, 60020 - d % 60000);
		};
		el.classList.add("there"); tick(); this.follow(true);
		// On the first page of a visit the pills fall in, as after signing in.
		let first = false; try { first = !sessionStorage.getItem("kazahana-here"); } catch { /* they are simply there */ }
		if (first && !calm()) {
			const falls = [s.fallLeft, s.fallNow, s.fallRight];
			for (const f of falls) f.jump(-60);
			setTimeout(() => { for (const f of falls) f.goal = 0; this.motion.wake(); }, 260);
		}
		this.draw();
	},
	/** The pills take the width of what is in them. atOnce: not on springs. */
	follow(atOnce) {
		const s = this.s, page = $("#desk").dataset.page + ".html", part = GROUPS.findIndex(g => g.pages.some(p => p.u === page));
		this.left.style.width = "";
		s.left.goal = Math.ceil(this.left.getBoundingClientRect().width);
		this.left.style.width = s.left.value + "px";
		s.now.goal = Math.ceil(
			(s.tells.goal ? this.tells : this.clock).offsetWidth + 2 * parseFloat(getComputedStyle(this.pill).paddingLeft)
		)
			+ 1;
		$$("a", this.spaces).forEach((a, i) => i === part ? a.setAttribute("aria-current", "true") : a.removeAttribute("aria-current"));
		const parts = $(".to-parts", this.right);
		page === "kazahana.html" ? parts.setAttribute("aria-current", "page") : parts.removeAttribute("aria-current");
		this.bead.to(this.spaces.offsetWidth ? $$("a", this.spaces)[part] ?? null : null);
		if (atOnce === true) {
			s.left.jump();
			s.now.jump();
			for (const x of Object.values(this.bead.s)) x.jump();
			this.bead.draw();
			this.draw();
		}
		else this.motion.wake();
	},
	draw() {
		const s = this.s, k = s.shown.value, rem = this.rem(), h = s.h.value, y = -(1 - k) * (h + 2.75 * rem), p = this.panel.style,
			there = this.view || k > 0.001;
		this.left.style.width = s.left.value + "px"; this.pill.style.width = s.now.value + "px";
		this.left.style.translate = `0 ${s.fallLeft.value}px`;
		this.pill.style.translate = `0 ${s.fallNow.value + s.pulled.value}px`;
		this.right.style.translate = `0 ${s.fallRight.value}px`;
		p.width = s.w.value + "px";
		p.height = h + "px";
		p.transform = `translate(-50%, ${y}px)`;
		p.visibility = there ? "visible" : "hidden";
		this.inside.style.opacity = clamp((k - 0.1) * 3.4, 0, 1);
		this.shade.style.opacity = clamp(s.veil.value, 0, 1); this.shade.style.pointerEvents = this.view ? "auto" : "none";
		// Where the lower edge of the panel is over the pill, its words are gone.
		const free = there ? clamp((3.4 - (0.5 + (y + h) / rem)) / 2.9, 0, 1) : 1, told = clamp(s.tells.value, 0, 1);
		this.clock.style.opacity = free * (1 - told); this.tells.style.opacity = free * told;
		for (const [name, v] of Object.entries(this.views)) {
			v.el.style.opacity = clamp(v.on.value, 0, 1); v.el.style.transform = `translateX(${v.x.value}rem)`;
			if (this.view && name !== this.view && v.on.value < 0.004) v.el.remove();
		}
		if (!there && this.sheet.firstChild) {
			this.sheet.replaceChildren();
			this.views = {};
			this.eye.disconnect();
			this.motion.springs = Object.values(s);
		}
	},
	rem: () => parseFloat(getComputedStyle(root).fontSize),

	open(view, way = null) {
		const from = this.view, order = Object.keys(VIEWS), s = this.s;
		if (from === view) { this.focus(); return; }
		sound.play(from ? "move" : "open");
		way ??= from ? Math.sign(order.indexOf(view) - order.indexOf(from)) : 0;
		if (!from) {
			this.back_ = document.activeElement; wall.react("open", 1, 0.5, 0.06);
			for (const it of [$("#desk"), $("#foot")]) it.inert = true;
			this.panel.inert = false; this.panel.classList.add("fresh"); setTimeout(() => this.panel.classList.remove("fresh"), 900);
			s.shown.feel = [0.32, 0.004]; s.shown.goal = 1; s.veil.goal = 1;
		}
		const old = this.views[from], now = this.views[view] ??= { on: new Spring(0, [0.3, 0]), x: new Spring(0, [0.44, 0.012], 0.01) };
		this.view = view; this.panel.setAttribute("aria-label", VIEWS[view][0]);
		if (old) {
			old.on.feel = [0.15, 0];
			old.on.goal = 0;
			old.x.goal = -2.25 * way;
			old.el.inert = true;
			old.el.style.width = old.el.offsetWidth + "px";
			old.el.classList.add("leaves");
		}
		if (!now.el) {
			now.el = this["show_" + view](); now.el.classList.add("view"); this.eye.observe(now.el);
			if (view === "find") {
				this.under = new Honey(now.el);
				marked.observe(this.list, { subtree: true, childList: true, attributeFilter: ["aria-selected"] });
			}
		}
		if (!now.el.isConnected) { now.on.jump(from ? 0 : 1); now.x.jump(2.25 * way); this.sheet.append(now.el); }
		for (const v of Object.values(this.views)) if (v !== now && v !== old) v.on.goal = 0;
		now.el.inert = false;
		now.el.classList.remove("leaves");
		now.el.style.width = "";
		now.on.feel = [0.3, 0];
		now.on.goal = 1;
		now.x.goal = 0;
		this.motion.springs = [...Object.values(s), ...Object.values(this.views).flatMap(v => [v.on, v.x])];
		for (const t of this.tabs) t.setAttribute("aria-expanded", t.dataset.view === view);
		for (const t of this.ways.children) t.setAttribute("aria-selected", t.dataset.way === view);
		this.foot.replaceChildren(...hintsOf([...OF[view], ...INSIDE], this, ["none"]));
		this.sheet.scrollTop = 0;
		this.fit(!from && s.shown.value < 0.02); this.draw(); this.focus();
	},
	/** The panel takes the size of what is in it, also when that changes later. */
	eye: resized(() => island.fit()),
	fit(atOnce) {
		const now = this.views[this.view], s = this.s, rem = this.rem();
		if (!now) return;
		const w = Math.min(innerWidth - 1.25 * rem, VIEWS[this.view][2] * rem);
		this.inside.style.width = w + "px";
		s.w.goal = w;
		s.h.goal = Math.min(innerHeight - rem, $(".top", this.inside).offsetHeight + now.el.offsetHeight + this.foot.offsetHeight);
		if (atOnce === true) { s.w.jump(); s.h.jump(); }
		this.motion.wake();
	},
	focus() {
		const v = this.views[this.view].el,
			it = { find: this.field, keys: this.asks }[this.view] ?? $("[data-first]", v) ?? $("[data-spot]", v);
		it.focus({ preventScroll: true });
		if (writes(it)) it.select(); else it.scrollIntoView({ block: "nearest" });
	},
	close(focus = true) {
		if (!this.view) return;
		this.view = null; sound.play("close");
		for (const t of this.tabs) t.setAttribute("aria-expanded", "false");
		for (const it of [$("#desk"), $("#foot")]) it.inert = false;
		this.panel.inert = true;
		const s = this.s; s.shown.feel = [0.23, 0]; s.shown.goal = 0; s.veil.goal = 0; this.motion.wake();
		if (focus) (this.back_?.isConnected && this.back_ !== document.body ? this.back_ : this.pill).focus({ preventScroll: true });
	},
	/** The pill can be pulled down, and opens if it was pulled or thrown far enough. */
	pull() {
		const p = this.pill, now = () => performance.now() / 1000; let from = null, far = 0, trace;
		p.addEventListener("pointerdown", e => {
			if (e.button) return;
			from = e.clientY;
			far = 0;
			trace = Water.hand();
			Water.touched(trace, from, now());
			p.setPointerCapture(e.pointerId);
		});
		p.addEventListener("pointermove", e => {
			if (from === null) return;
			const d = Math.max(0, e.clientY - from); far = Math.max(far, d); Water.touched(trace, e.clientY, now());
			if (far > 4) { this.s.pulled.jump(Water.rubber(d, 170) / 3); this.draw(); }
		});
		const end = e => {
			if (from === null) return;
			const goes = e.type === "pointerup" && far > 4
				&& Water.rubber(Math.max(0, e.clientY - from), 170) + Water.glide(Water.handSpeed(trace, now())) > 110;
			from = null; this.s.pulled.goal = 0; this.motion.wake();
			if (goes) this.open("find");
		};
		for (const k of ["pointerup", "pointercancel"]) p.addEventListener(k, end);
		p.addEventListener("click", () => { if (far < 5) this.open("find"); far = 0; });
	},
	/** The middle pill says something for a moment: what a layout is called, and which of how many it is. */
	flash(name, shape, at, n) {
		const s = this.s;
		this.tells.replaceChildren(
			...[
				shape, make("b", {}, name),
				n > 1 ? make("span", { class: "dots" }, ...Array.from({ length: n }, (_, i) => make("i", { class: i === at ? "on" : "" })))
					: null
			].filter(Boolean)
		);
		s.tells.goal = 1; this.follow();
		clearTimeout(this.quiet); this.quiet = setTimeout(() => { s.tells.goal = 0; this.follow(); }, 1300);
	},

	// ------------------------------------------------------------ What the keys do
	key(e) {
		if (e.defaultPrevented || e.isComposing) return;
		const text = writes(e.target), k = pressed(e),
			letter = text && (/^(Shift\+)?.$|^Space$/.test(k) || /^Arrow(Left|Right)$/.test(k)), plain = memory.get("plain") !== "off";
		if (this.view && (answer(INSIDE, e, this) || !letter && answer(OF[this.view], e, this))) return;
		answer(ANYWHERE.filter(l => !l.plain || plain && !text), e, this);
	},
	none: () => false,
	find() { this.open("find"); }, pages() { this.open("pages"); }, looks() { this.open("looks"); },
	keys() { this.view === "keys" ? this.close() : this.open("keys"); },
	step(way) { const all = Object.keys(VIEWS); this.open(all[(all.indexOf(this.view) + way + all.length) % all.length], way); },
	next() { this.step(1); }, before() { this.step(-1); },
	back(e) {
		if (this.view === "keys" && this.asks.value) { this.asks.value = ""; this.asks.dispatchEvent(new Event("input")); return; }
		if (this.view) { this.close(); return; }
		// A demo has the arrows and the space bar only for as long as somebody is in it.
		if (e.target.matches(".live, .live *")) { document.activeElement.blur(); return; }
		// A search field empties itself first.
		if (!writes(e.target) || e.target.type === "search" && e.target.value) return false;
		e.target.blur();
	},
	walk(e) {
		const all = $$("[data-spot]", this.views[this.view].el).filter(x => x.offsetWidth), from = document.activeElement;
		(all.includes(from) ? nearest(from, all, wayOf(e)) : all[0])?.focus();
	},
	use(e) { const it = document.activeElement; if (e.key !== " " || it.localName !== "a") return false; it.click(); },
	group(e) {
		const g = $$(".all section", this.views.pages.el)[Number(e.key) - 1];
		if (!g) return false;
		($("[aria-current]", g) ?? $("a", g)).focus();
	},
	pair() {
		const now = look.want(), of = LOOKS[now.look];
		look.change({ look: Object.keys(LOOKS).find(k => LOOKS[k].family === of.family && LOOKS[k].light !== of.light) });
	},
	accent(e, way = 1) {
		const now = look.want(), all = Object.keys(LOOKS[now.look].accents);
		look.change({ accent: all[(all.indexOf(now.accent) + way + all.length) % all.length] });
	},
	accentBefore(e) { this.accent(e, -1); },
	scene() {
		const now = look.want(), all = LOOKS[now.look].scenes;
		look.change({ scene: all[(all.indexOf(now.scene) + 1) % all.length] });
	},
	mute() { sound.turn(); },
	motionToo() { if (less.matches) return; memory.set("calm", root.toggleAttribute("data-calm") ? 1 : null); this.redo(); },

	// ------------------------------------------------------------ Pages
	show_pages() {
		const now = $("#desk").dataset.page + ".html";
		const body = make("nav", { class: "all", "aria-label": "All pages" }, ...GROUPS.map((g, i) => make(
			"section", {}, make("h2", {}, make("span", { class: "nth", "aria-hidden": "true" }, String(i + 1)), g.name),
			make("ul", {}, ...g.pages.map(
				p =>
				make("li", {}, make("a", {
					href: p.u, "data-spot": true, "data-first": now === p.u, "aria-current": now === p.u ? "page" : null
				}, p.name, p.is ? make("span", { class: "is" }, p.is) : null)))))));
		this.led(body, new Honey(body));
		return body;
	},
	/** The highlight goes with the focus, and with the hand. */
	led(body, honey) {
		const on = e => { const it = e.target.closest("[data-spot]"); if (it) honey.to(it); };
		body.addEventListener("focusin", on); body.addEventListener("pointerover", on);
		body.addEventListener(
			"pointerleave", () => honey.to(body.contains(document.activeElement) ? document.activeElement.closest("[data-spot]") : null)
		);
	},

	// ------------------------------------------------------------ Look
	show_looks() {
		const body = make("div", { class: "looks" });
		body.append(...this.choices());
		this.led(body, new Honey(body, 4));
		return body;
	},
	choices() {
		const now = look.now(), of = LOOKS[now.look],
			group = (name, label, ...inside) => make("div", { class: name, role: "radiogroup", "aria-label": label }, ...inside);
		const choice = (key, has, on, next, ...inside) => make("button", {
			...has, type: "button", role: "radio", "data-spot": key, "data-first": on && !!next.look, "aria-checked": String(on),
			onclick: e => {
				const r = e.currentTarget.getBoundingClientRect();
				look.change(next, next.scene ? [r.x + r.width / 2, r.y + r.height / 2] : null);
			}
		}, ...inside);
		const card = (key, k, scene, on, next, name) => choice(
			key,
			{
				class: "card",
				style: `--of:url(walls/${LOOKS[k].walls}-${scene}-512.webp);--paper:${LOOKS[k].ground};--word:${LOOKS[k].ink};--dot:${LOOKS[k].accents[k === now.look ? now.accent : LOOKS[k].accent].fill}`
			},
			on, next, make("i", { class: "mini" }), make("span", {}, on ? sign("check") : null, name)
		);
		const head = (name, says) => make("div", { class: "head" }, make("h2", {}, name), make("span", {}, says));
		const flip = (key, icon, name, on, says, does, fixed) => make(
			"button",
			{
				type: "button", role: "switch", class: "switch", "data-spot": key, "aria-checked": String(on),
				"aria-disabled": fixed ? "true" : null, onclick: does
			},
			make("span", { class: "disc" }, sign(icon)), make("span", {}, make("b", {}, name), make("i", {}, says))
		);
		const plain = memory.get("plain") !== "off";
		return [
			make("section", {}, head("Theme", of.label),
				group("themes", "Theme", ...Object.entries(LOOKS).map(([k, l]) => card("look-" + k, k, l.scenes[Math.max(0, of.scenes.indexOf(now.scene))], k === now.look, { look: k }, l.label)))),
			make("section", {}, head("Wallpaper", SCENES[now.scene]),
				group(
					"themes", "Wallpaper", ...of.scenes.map(s => card("scene-" + s, now.look, s, s === now.scene, { scene: s }, SCENES[s]))
				),
				head("Accent", look.own ? `The theme's own, ${of.accents[now.accent].name}` : of.accents[now.accent].name),
				group(
					"accents", "Accent",
					choice(
						"own", { class: "dot own", title: "The theme's own", "aria-label": "The theme's own" }, look.own, { accent: "own" },
						sign("own")
					),
					...Object.entries(of.accents).map(([k, a]) => choice(
						"accent-" + k, { class: "dot", title: a.name, "aria-label": a.name, style: "--dot:" + a.fill }, !look.own && k === now.accent,
						{ accent: k })))),
			make("section", { class: "switches" },
					flip("system", "day", "Follow the system", look.follows, look.follows ? "On" : "Off", () => look.follow(!look.follows)),
					flip(
						"sound", sound.on ? "sound" : "mute", "Sound", sound.on, sound.on ? "On, only when you click" : "Muted",
						() => sound.turn()
					),
					flip(
						"calm", "motion", "Reduced motion", calm(), less.matches ? "On, as set in your system" : calm() ? "On" : "Off",
						() => this.motionToo(), less.matches
					),
					flip("plain", "keys", "Shortcuts", plain, plain ? "On: / finds, ? lists all" : `Off, ${MAC ? "⌘" : "Ctrl"} K still finds`, () => { memory.set("plain", plain ? "off" : null); this.redo(); })),
		];
	},
	/** The same panel with what is chosen now. The page Themes has its first two parts as well. */
	redo(v = this.views.looks?.el, many) {
		if (!v) return;
		const had = v.contains(document.activeElement) ? document.activeElement.dataset.spot : null;
		v.replaceChildren($(".honey", v), ...this.choices().slice(0, many));
		if (had) $(`[data-spot="${had}"]`, v)?.focus({ preventScroll: true });
	},

	// ------------------------------------------------------------ Keys
	show_keys() {
		this.asks = make(
			"input",
			{
				type: "text", placeholder: "Search by action or key", autocomplete: "off", spellcheck: "false",
				"aria-label": "Search the shortcuts of this site", oninput: () => list()
			}
		);
		const count = make("span", { class: "count", role: "status" }), title = make("div", { class: "head" }),
			lines = make("ul", { class: "keylist" }), total = KEYS.reduce((n, g) => n + g.lines.length, 0);
		let at = 0;
		const groups = make("div", { class: "groups", role: "group", "aria-label": "Groups" }, ...KEYS.map((g, i) => make("button", { type: "button", tabindex: "-1", onclick: () => {
			this.asks.value = "";
			at = i;
			list();
			this.asks.focus();
		} }, sign(g.sign), make("span", {}, g.name), make("i", {}, String(g.lines.length)))));
		const all = $$("button", groups), honey = new Honey(groups);
		const row = l => make(
			"li", {},
			make("span", {}, l.does, l.near || l.or ? make("i", {}, l.near ?? "Also " + l.or.split(" ").map(cap).join(" ")) : null),
			make("span", { class: "caps" }, ...caps(l).map(c => make("span", { class: "chord" }, ...c.map(k => make("kbd", {}, k))))));
		const list = () => {
			const words = this.asks.value.trim().toLowerCase().split(/\s+/).filter(Boolean), g = KEYS[at], has = (g, l) => {
				const text = `${l.does} ${l.near ?? ""} ${g.name} ${caps(l).flat().join(" ")}`.toLowerCase();
				return words.every(w => text.includes(w));
			};
			const found = words.length ? KEYS.flatMap(g => g.lines.filter(l => has(g, l))) : g.lines;
			all.forEach((b, i) => !words.length && i === at ? b.setAttribute("aria-current", "true") : b.removeAttribute("aria-current"));
			title.replaceChildren(make("h2", {}, words.length ? "Found" : g.name), make("span", {}, words.length ? "" : g.says));
			lines.replaceChildren(...found.length ? found.map(row) : [make("li", {}, "No shortcut matches.")]);
			count.textContent = words.length ? `${found.length} of ${total}` : `${total} keys`;
			requestAnimationFrame(() => {
				honey.to(words.length ? null : all[at]);
				all[at].scrollIntoView({ block: "nearest", inline: "nearest" });
			});
		};
		this.groupOfKeys = e => { this.asks.value = ""; at = (at + wayOf(e)[1] + KEYS.length) % KEYS.length; list(); };
		list();
		return make(
			"div", { class: "keys_" }, make("h2", {}, "Shortcuts on this site"),
			make("div", { class: "field" }, sign("search"), this.asks, count), groups,
			make(
				"div", {}, title, lines,
				make("p", { class: "more" }, make("a", { href: "keys.html", tabindex: "-1" }, "All key bindings of the desktop"))
			)
		);
	},
	theirs() { $(".more a", this.views.keys.el).click(); },
};
// The row that Find has chosen is marked in its own file; the highlight follows the mark.
const marked = new MutationObserver(() => island.under.to($("[aria-selected=true]", island.list)));

// A group of choices on a page is one stop for the Tab key; the arrows go through it.
document.addEventListener("keydown", e => {
	const group = e.target.closest?.("#desk [role=radiogroup]"),
		way = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[pressed(e)];
	if (!group || !way) return;
	e.preventDefault();
	const all = $$("[role=radio]", group);
	all[(all.indexOf(e.target) + way + all.length) % all.length].focus();
});

const SIGNS = {
	star: '<path d="m12 3.800 2.500 5.200 5.700.8-4.100 4 1 5.700-5.100-2.700-5.100 2.700 1-5.700-4.100-4 5.700-.8Z"/>',
	keys: '<rect x="3" y="6" width="18" height="12" rx="3"/><path d="M7 10h.01M11 10h.01M15 10h.01M8.500 14h7"/>',
	island: '<rect x="3" y="5" width="18" height="6" rx="3"/><path d="M8 15h8M10 19h4"/>',
	close: '<path d="m7 7 10 10M17 7 7 17"/>',
	own: '<path d="M12 3.500c3.600 4 5.500 6.900 5.500 9.600a5.500 5.500 0 0 1-11 0c0-2.700 1.900-5.600 5.500-9.600Z"/>',
	day: '<circle cx="12" cy="12" r="3.600"/><path d="M12 4.200v1M12 18.800v1M4.200 12h1M18.800 12h1M6.500 6.500l.7.7M16.800 16.800l.7.7M17.500 6.500l-.7.7M7.200 16.800l-.7.7"/>',
	sound: '<path d="M4 10v4h3.500l4.500 4V6L7.500 10ZM15.500 9.500a3.600 3.600 0 0 1 0 5M18 7a7 7 0 0 1 0 10"/>',
	mute: '<path d="M4 10v4h3.500l4.500 4V6L7.500 10ZM16 10l4.500 4.500M20.500 10 16 14.500"/>',
	motion: '<path d="M4 9.500c2.700-3 5.300-3 8 0s5.300 3 8 0M4 15.500c2.700-3 5.300-3 8 0s5.300 3 8 0"/>',
	windows: '<rect x="3.500" y="5" width="8" height="14" rx="2.500"/><rect x="14.500" y="5" width="6" height="6" rx="2"/><rect x="14.500" y="13.500" width="6" height="5.500" rx="2"/>',
	bubble: '<circle cx="11" cy="13" r="7.500"/><circle cx="19.500" cy="5" r="1.800"/><path d="M7.500 11.500a4 4 0 0 1 2.700-2.700"/>',
};
const hint = (key, does) => make("span", {}, make("kbd", {}, key), does);
const sign = name => {
	const s = document.createElementNS("http://www.w3.org/2000/svg", "svg");
	s.setAttribute("class", "icon");
	s.setAttribute("aria-hidden", "true");
	s.innerHTML = `<use href="#i-${name}"/>`;
	return s;
};
const waiting = {};
/** A script of the site, once, when it is needed. (fetch() does not work on a page opened as a file.) */
function load(file) {
	return waiting[file] ??= $(`script[src="${file}"]`) ? Promise.resolve()
		: new Promise((yes, no) => document.head.append(make("script", { src: file, onload: yes, onerror: no })));
}
