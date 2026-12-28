// The small living pieces that explain a part better than a picture could. Each takes its height
// from --stage-high and its ground from --behind where they are set round it, so that a page can
// also show one straight on the wallpaper. What a piece answers to is a group of KEYS, like the
// island's own.

const button = (text, does, has = {}) => make("button", { type: "button", onclick: does, ...has }, text);
/** Buttons of which one is on; what marks it flows from one to the next. */
function choices(label, all, on, does) {
	const box = make("div", { class: "choices", role: "radiogroup", "aria-label": label }), honey = new Honey(box);
	const list = all.map(([v, name]) => button(name, () => { set(v); does(v); }, { role: "radio", "data-v": v }));
	const set = v => {
		for (const b of list) {
			const is = b.dataset.v === v;
			b.setAttribute("aria-checked", is);
			b.tabIndex = is ? 0 : -1;
			if (is && b.offsetWidth) honey.to(b);
		}
	};
	box.append(...list); set(on);
	resized(() => {
		honey.to(list.find(b => b.tabIndex === 0));
		for (const s of Object.values(honey.s)) s.jump();
		honey.draw();
	}).observe(box);
	box.addEventListener("focusin", e => { if (e.target.matches("[role=radio][aria-checked=false]:focus-visible")) e.target.click(); });
	return Object.assign(box, { set });
}
const fill = (el, ...inside) => { const box = make("div", { class: "alive" }, ...inside); el.append(box); return box; };
/** The keys of a piece at its foot, as under a panel. */
const foot = (lines, acts) => make("p", { class: "hints", "aria-hidden": "true" }, ...hintsOf(lines, acts, []));
/** Once, when it comes into sight. */
const sighted = (el, does, threshold = 0.6) => {
	const eye = new IntersectionObserver(([s]) => { if (s.isIntersecting) { eye.disconnect(); does(); } }, { threshold });
	eye.observe(el);
	return eye;
};
/** Runs only while it is in sight, and begins by itself unless less motion is asked for. */
const inSight = (el, run, plays, begins) => {
	let first = !calm();
	const eye = new IntersectionObserver(([s]) => {
		if (!s.isIntersecting) clock.all.delete(run);
		else if (plays()) clock.add(run);
		else if (first) { first = false; begins(); }
	}, { threshold: 0.3 });
	eye.observe(el);
	return eye;
};
/** Says something to a screen reader that everybody else can see. */
const tells = text => { $("#said").textContent = text; };

// ---------------------------------------------------------------- Windows and layouts
/** Where n windows are, in shares of the screen. at: the one in use; share: the width of the main
 *  area, and many: how many windows it holds, as in MyTiles.hs. */
function tilesFor(name, n, at = 0, share = 0.5, many = 1) {
	const all = [[0, 0, 1, 1]], down = (k, x, w) => Array.from({ length: k }, (_, i) => [x, i / k, w, 1 / k]);
	if (n < 1) return [];
	switch (name) {
	case "Tall": return n <= many ? down(n, 0, 1) : [...down(many, 0, share), ...down(n - many, share, 1 - share)];
	case "BSP": {
		const out = []; let r = [0, 0, 1, 1];
		for (let i = 0; i < n - 1; i++) {
			const k = i ? 0.5 : share;
			if (i % 2) { out.push([r[0], r[1], r[2], r[3] * k]); r = [r[0], r[1] + r[3] * k, r[2], r[3] * (1 - k)]; }
			else { out.push([r[0], r[1], r[2] * k, r[3]]); r = [r[0] + r[2] * k, r[1], r[2] * (1 - k), r[3]]; }
		}
		return [...out, r];
	}
	case "Middle": {
		if (n === 1) return all;
		if (n === 2) return [[0, 0, 0.66, 1], [0.66, 0, 0.34, 1]];
		const side = (1 - share) / 2;
		return [[side, 0, share, 1], ...down(Math.ceil((n - 1) / 2), side + share, side), ...down(Math.floor((n - 1) / 2), 0, side)];
	}
	case "Grid": {
		const columns = Math.ceil(Math.sqrt(n)), out = [];
		for (let c = 0, i = 0; c < columns; c++) {
			const k = Math.round((n - i) / (columns - c));
			out.push(...down(k, c / columns, 1 / columns));
			i += k;
		}
		return out;
	}
	case "Pair": return n === 1 ? all : [[0, 0, share, 1], ...Array.from({ length: n - 1 }, () => [share, 0, 1 - share, 1])];
	// It runs on past the right side, and slides so that the window in use is in sight.
	case "Strip": {
		const wide = n === 1 ? 1 : 0.5, off = clamp(at * wide - 0.25, 0, Math.max(0, n * wide - 1));
		return Array.from({ length: n }, (_, i) => [i * wide - off, 0, wide, 1]);
	}
	case "Tabs": return Array.from({ length: n }, () => [0, 0.11, 1, 0.89]);
	}
}
/** A layout as a small drawing, as the island shows it. */
function shape(name) {
	const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg"),
		box = ([x, y, w, h]) => `<rect x="${(x * 18 + 0.6).toFixed(1)}" y="${(y * 12 + 0.6).toFixed(1)}" width="${(w * 18 - 1.2).toFixed(1)}" height="${(h * 12 - 1.2).toFixed(1)}" rx="1.3"/>`;
	svg.setAttribute("viewBox", "0 0 18 12"); svg.setAttribute("fill", "currentColor");
	svg.innerHTML = (
		name === "Tabs" ? [[0, 0, 0.33, 0.32], [0.33, 0, 0.33, 0.32], [0.66, 0, 0.34, 0.32], [0, 0.32, 1, 0.68]]
		: tilesFor(name, name === "Grid" ? 4 : 3)
	).map(box).join("");
	return svg;
}
const ROUND = ["Tall", "BSP", "Tabs"];
const DESK = keys("Window demo", "In the demo. On the desktop, add Super", [
	{ on: "Enter", does: "Open a window", act: "open", hint: "Open" },
	{ on: "c", or: "Delete", does: "Close", act: "close", hint: "Close" },
	{ on: "j k", or: "ArrowDown ArrowUp", does: "Focus the next, previous window", act: "turn", hint: "Next, before" },
	{ on: "h l", or: "ArrowLeft ArrowRight", does: "Focus the window on the left, right", act: "side" },
	{ on: "m", does: "Focus the main window", act: "toMain" },
	{ on: "Shift+Enter", does: "Swap with the main window", act: "main", hint: "Main" },
	{ on: "Shift+j Shift+k", does: "Swap with the next, previous window", act: "swapBy" },
	{ on: "Shift+h Shift+l", does: "Shrink, expand the main area", act: "wider" },
	{ on: ", .", does: "More, fewer windows in the main area", act: "more" },
	{ on: "Space", does: "Next layout: Tall, BSP, Tabs", act: "layout", hint: "Layout" },
	{ on: "Shift+Space", does: "Reset the layout", act: "reset" },
	{ on: "f", does: "Toggle maximise", act: "fill" },
	{ on: "- =", does: "Minimise, restore", act: "putAway" },
	{ on: "Escape", does: "Cancel a drag", act: "letGo" },
], { sign: "windows" });
/** What the small windows show: files of this repository, the wallpapers, a note, the song of the film. */
function inside(name) {
	const code = text => make(
		"pre", { class: "plain" },
		...text.split(/(--.*|"[^"]*"|\b(?:renamed|tiles|module|where|import)\b)/).map(
			(t, i) => i % 2 ? make("span", { class: /^-/.test(t) ? "c" : /^"/.test(t) ? "s" : "k" }, t) : t
		)
	);
	if (name === "Editor") return [code(DEMO.code)];
	if (name === "Terminal")
		return [
			make(
				"pre", { class: "plain" }, make("span", { class: "s" }, "~/kazahana"), " on ", make("span", { class: "k" }, "main"),
				"\n❯ ls seseragi\n", DEMO.ls, "\n❯ ", make("u")
			)
		];
	if (name === "Files")
		return [
			make(
				"div", { class: "thumbs" },
				...Object.entries(LOOKS).filter(([l, of]) => of.walls === l).flatMap(
					([l, of]) => of.scenes.map(
						s => make("img", { src: `walls/${l}-${s}-512.webp`, alt: "", draggable: "false", loading: "lazy" })
					)
				)
			)
		];
	if (name === "Music")
		return [
			make(
				"div", { class: "song" }, make("img", { src: "bird.svg", alt: "", draggable: "false" }),
				make("p", {}, make("strong", {}, "Slow Honey"), make("small", {}, "Kazahana")), make("s")
			)
		];
	if (name === "Notes")
		return [
			make(
				"pre", { class: "plain" }, make("span", { class: "k" }, "math"), "\nrent: 900 EUR\nrent * 12    ",
				make("span", { class: "s" }, "10 800.00 EUR"), "\n10 ft to m    ", make("span", { class: "s" }, "3.048 m")
			)
		];
	return [
		make(
			"div", { class: "site" }, make("img", { src: "bird.svg", alt: "", draggable: "false" }), make("strong", {}, "Kazahana"),
			make("span", { lang: "ja" }, "風花")
		)
	];
}
pieces.desk = el => {
	const names = ["Tall", "BSP", "Tabs", "Middle", "Grid", "Pair", "Strip"].map(n => [n, n]),
		programs = ["Terminal", "Editor", "Browser", "Files", "Music", "Notes"];
	let layout = "Tall", share = 0.5, many = 1, full = false, wins = [], focus = null, drag = null, slow = 1, top = 1, made = 0;
	const away = [], gone = new Set(), each = f => { for (const w of [...wins, ...away, ...gone]) f(w); };
	const field = make(
		"div",
		{
			class: "field live", tabindex: "0", role: "application",
			"aria-label": "Tiling demo. Enter opens a window, C closes it, J and K move the focus, Space switches the layout"
		}
	),
		strip = make("div", { class: "strip", "aria-hidden": "true" }), lands = make("div", { class: "lands", "aria-hidden": "true" });
	field.append(strip, lands);
	const say = make("p", { class: "told", role: "status" });
	const goals = () => tilesFor(layout, wins.length, wins.indexOf(focus), share, many);
	const place = () => {
		const to = goals();
		field.dataset.layout = full ? "" : layout;
		strip.replaceChildren(...wins.map(w => make("span", { class: w === focus ? "on" : "" }, w.name)));
		each(w => w.el.classList.toggle("focus", w === focus));
		wins.forEach((w, i) => {
			if (w === focus) w.el.style.zIndex = ++top;
			if (w === drag) return;
			[w.s.x.goal, w.s.y.goal, w.s.w.goal, w.s.h.goal] = full && w === focus ? [0, 0, 1, 1] : to[i]; w.s.on.goal = 1;
		});
		go();
	};
	const go = () => calm() ? each(w => { for (const s of Object.values(w.s)) s.jump(); draw(w); }) : clock.add(it);
	const draw = w => {
		const { x, y, w: wide, h, on, big } = w.s, k = clamp(on.value, 0, 1), e = w.el.style;
		e.left = x.value * 100 + "%";
		e.top = y.value * 100 + "%";
		e.width = Math.max(0, wide.value * 100) + "%";
		e.height = Math.max(0, h.value * 100) + "%";
		e.opacity = Math.min(1, k * 1.6);
		e.transform = `scale(${(0.86 + 0.14 * on.value) * big.value})`;
		e.visibility = k < 0.01 && !on.goal ? "hidden" : "";
		if (gone.has(w) && !on.moving) { w.el.remove(); gone.delete(w); }
	};
	const it = { advance(dt) {
		let on = false;
		each(w => { for (const s of Object.values(w.s)) on = s.advance(dt * slow) || on; draw(w); });
		return on;
	} };
	/** The wallpaper parts a little where a window opens or closes, as on the desktop. */
	const stir = (kind, w) => {
		const r = field.getBoundingClientRect();
		wall.react(
			kind, 1, (r.x + (w.s.x.goal + w.s.w.goal / 2) * r.width) / innerWidth,
			(r.y + (w.s.y.goal + w.s.h.goal / 2) * r.height) / innerHeight
		);
	};
	const use = w => { focus = w; place(); if (w) tells(`${w.name}, ${wins.indexOf(w) + 1} of ${wins.length}`); };
	const swap = (a, b) => {
		const i = wins.indexOf(a), j = wins.indexOf(b);
		[wins[i], wins[j]] = [wins[j], wins[i]];
		focus = a;
		place();
		tells(`${a.name} and ${b.name} have changed places`);
	};
	const set = name => {
		if (name !== layout) { layout = name; full = false; }
		pick.set(name);
		place();
		island.flash(name, shape(name), ROUND.indexOf(name), ROUND.includes(name) ? 3 : 0);
		tells(name);
	};
	const add = quiet => {
		const name = programs.find(p => ![...wins, ...away].some(w => w.name === p));
		if (!name) { say.textContent = "The demo stops at six windows."; return; }
		const w = {
			name, s: Object.fromEntries(["x", "y", "w", "h"].map(k => [k, new Spring(0, "tile", 0.0005)])),
			el: make("div", { class: "win", "data-n": made++ % 6 }, make("b", {}, name), ...inside(name))
		};
		w.s.on = new Spring(0, "open"); w.s.big = new Spring(1, "drop");
		w.el.addEventListener("pointerdown", e => take(e, w));
		// A new window becomes the main one, as in xmonad.
		wins.unshift(w); full = false; focus = w; field.append(w.el);
		const to = goals()[0]; ["x", "y", "w", "h"].forEach((k, i) => w.s[k].jump(to[i]));
		place(); say.textContent = "";
		if (quiet !== true) { stir("open", w); tells(`${name} is open, ${wins.length} windows`); }
	};
	let held = null;
	const acts = {
		open: () => add(),
		close() {
			if (!focus) return;
			const w = focus, i = wins.indexOf(w); wins.splice(i, 1); w.s.on.goal = 0; w.s.on.feel = "still"; gone.add(w); stir("close", w);
			full = false; use(wins[Math.min(i, wins.length - 1)] ?? null); say.textContent = wins.length ? "" : "No windows open.";
		},
		turn(e) { if (wins.length) use(wins[(wins.indexOf(focus) + wayOf(e)[1] + wins.length) % wins.length]); },
		side(e) {
			const [dx] = wayOf(e), mid = w => [w.s.x.goal + w.s.w.goal / 2, w.s.y.goal + w.s.h.goal / 2];
			if (!focus) return;
			const [x, y] = mid(focus), far = w => { const [a, b] = mid(w); return (a - x) * dx + Math.abs(b - y); };
			const to = wins.filter(w => (mid(w)[0] - x) * dx > 0.01).sort((a, b) => far(a) - far(b))[0];
			if (to) use(to);
		},
		toMain: () => wins.length && use(wins[0]),
		main: () => { if (focus && wins[0] !== focus) swap(focus, wins[0]); },
		swapBy(e) { if (wins.length > 1) swap(focus, wins[(wins.indexOf(focus) + wayOf(e)[1] + wins.length) % wins.length]); },
		wider(e) { share = clamp(share + 0.05 * wayOf(e)[0], 0.2, 0.8); place(); },
		more(e) { many = clamp(many + (e.key === "," ? 1 : -1), 1, Math.max(1, wins.length)); place(); tells(`${many} in the main area`); },
		layout: () => set(ROUND[(ROUND.indexOf(layout) + 1) % 3]),
		reset() { share = 0.5; many = 1; full = false; set("Tall"); },
		fill() { if (focus) { full = !full; place(); tells(full ? `${focus.name} fills the screen` : "Cancelled"); } },
		putAway(e) {
			if (e.key === "-") {
				if (!focus) return;
				const w = focus, i = wins.indexOf(w);
				wins.splice(i, 1);
				w.s.on.goal = 0;
				away.push(w);
				full = false;
				use(wins[Math.min(i, wins.length - 1)] ?? null);
				say.textContent = `${w.name} is put away.`;
			}
			else if (away.length) { const w = away.pop(); wins.splice(wins.indexOf(focus) + 1, 0, w); use(w); say.textContent = ""; }
		},
		letGo: () => held ? held(null) : false,
	};
	// Taken by the hand, a window lifts into a bubble, an outline shows where it will land, and it
	// keeps the speed of the hand when it is let go.
	const take = (e, w) => {
		if (e.button || held) return;
		focus = w; place(); field.focus({ preventScroll: true });
		const r = field.getBoundingClientRect(), from = [e.clientX, e.clientY], at = [w.s.x.value, w.s.y.value],
			hands = [Water.hand(), Water.hand()], now = () => performance.now() / 1000;
		const under = e => {
			const x = (e.clientX - r.x) / r.width, y = (e.clientY - r.y) / r.height;
			return wins.find(
				o => o !== w && x >= o.s.x.goal && x < o.s.x.goal + o.s.w.goal && y >= o.s.y.goal && y < o.s.y.goal + o.s.h.goal
			);
		};
		const outline = o => {
			const [x, y, a, b] = goals()[wins.indexOf(o)].map(v => v * 100 + "%");
			Object.assign(lands.style, { left: x, top: y, width: a, height: b });
		};
		w.el.setPointerCapture(e.pointerId);
		const move = e => {
			const dx = e.clientX - from[0], dy = e.clientY - from[1];
			if (!drag) {
				if (Math.hypot(dx, dy) < 6 || full) return;
				drag = w;
				w.el.classList.add("held");
				lands.classList.add("on");
				w.s.big.goal = 0.82;
			}
			Water.touched(hands[0], dx, now()); Water.touched(hands[1], dy, now()); outline(under(e) ?? w);
			w.s.x.jump(at[0] + dx / r.width); w.s.y.jump(at[1] + dy / r.height); go();
		};
		const end = held = e => {
			for (const [k, f] of all) w.el.removeEventListener(k, f);
			held = null;
			if (!drag) return;
			drag = null; w.el.classList.remove("held"); lands.classList.remove("on"); w.s.big.goal = 1;
			w.s.x.speed = Water.handSpeed(hands[0], now()) / r.width; w.s.y.speed = Water.handSpeed(hands[1], now()) / r.height;
			const o = e?.type === "pointerup" && under(e);
			o ? swap(w, o) : place();
		};
		const all = [["pointermove", move], ["pointerup", end], ["pointercancel", end]];
		for (const [k, f] of all) w.el.addEventListener(k, f);
	};
	// Beside the demo of the Starter Kit stand the lines of the config that it runs on. The one in use is lit, and
	// each can be clicked, for whoever has no keys.
	const lines = $(".runs", el), all = lines ? $$("[data-key]", lines) : [], runs = is => {
		const on = all.find(l => l.dataset.key === is);
		if (!on) return;
		for (const l of all) l.classList.toggle("ran", l === on);
		const box = on.closest("code");
		if (on.offsetTop < box.scrollTop || on.offsetTop + on.offsetHeight > box.scrollTop + box.clientHeight)
			box.scrollTop = on.offsetTop - box.clientHeight / 2;
	};
	const does = e => { if (answer(DESK, e, acts)) runs(pressed(e)); };
	field.addEventListener("keydown", does);
	for (const l of all) {
		l.setAttribute("role", "button"); l.tabIndex = -1;
		l.addEventListener("click", () => {
			if (getSelection().toString()) return;
			const chord = l.dataset.key, k = chord.split("+").pop();
			does({
				key: k === "Space" ? " " : k, shiftKey: chord.startsWith("Shift+"), target: field, preventDefault() {}, stopPropagation() {}
			});
		});
	}
	// The start page plays a key or two of its own (65-acts.js).
	let taken = false;
	for (const by of ["pointerdown", "keydown"]) el.addEventListener(by, () => { taken = true; }, { once: true });
	el.addEventListener("play", e => { if (!taken) acts[DESK.find(l => l.on === e.detail)?.act]?.(); });
	const pick = choices("Layout", names, layout, set);
	const bar = make(
		"div", { class: "row" }, button("Open one", () => add()), button("Close", acts.close), button("Make it the main window", acts.main)
	);
	if (el.dataset.has === "slow") bar.append(make("label", { class: "tick" }, make("input", { type: "checkbox", onchange: e => {
		slow = e.target.checked ? 0.18 : 1;
	} }), "Slow motion"));
	fill(el, pick, field, ...(lines ? [lines, say] : [bar, foot(DESK, acts), say]));
	add(true); add(true); add(true);
	return () => clock.all.delete(it);
};

// ---------------------------------------------------------------- Utakata: a note that does sums, and notes that are found
const SETS = keys("An answer that is set", "On the page Utakata", [
	{ on: "ArrowUp ArrowDown", does: "Which number changes", act: "which", hint: "Which one" },
	{ on: "Enter", does: "Change it", act: "take", hint: "Change it" },
	{ on: "Escape", does: "Leave everything as it is", act: "leave", hint: "Leave it" },
], { sign: "pages" });
// Both are in note.js, which only that page loads.
for (const name of ["sums", "notes"])
	pieces[name] = el => NOTE({ SETS, make, fill, foot, button, answer, wayOf, resized, clamp, calm, tells, $, $$ })[name](el);

// ---------------------------------------------------------------- The modules of the Starter Kit
const MODS_ = keys("The modules", "On the page Modules", [
	{ on: "m", does: "Search the modules", act: "ask", plain: true, hint: "Search" },
	{ on: "ArrowDown ArrowUp", or: "j k", does: "Next, previous module", act: "walk", hint: "Next, before" },
	{ on: "PageDown PageUp", does: "Ten further, ten back", act: "leap" },
	{ on: "Enter", does: "Open its documentation", act: "open", hint: "Documentation" },
	{ on: "Escape", does: "Back to the search, then show all", act: "clear", hint: "All" },
], { sign: "find" });
// It is in modules.js, which only that page loads.
pieces.modules = el => MODULES({ MODS_, choices, fill, foot, answer, wayOf, memory, writes, tells, make, $, $$ })(el);

// ---------------------------------------------------------------- Shabon: wallpapers in soap bubbles
const STRAND = keys("Bubbles", "In the wallpaper demo, as on the desktop", [
	{ on: "ArrowLeft ArrowRight", or: "h l", does: "Previous, next", act: "step", hint: "Choose" },
	{ on: "ArrowUp ArrowDown", or: "k j", does: "Switch the theme", act: "theme", hint: "Theme" },
	{ on: "Home End", does: "First, last", act: "ends" },
	{ on: "Space", does: "Preview, undo the preview", act: "tryOn", hint: "Preview" },
	{ on: "Enter", does: "Apply", act: "keep", hint: "Apply" },
	{ on: "Escape", does: "Cancel and restore the previous wallpaper", act: "back" },
], { sign: "bubble" });
// Where the light comes from in each picture, in shares of the screen, and its colour by night and by day.
const LAMPS = { yoake: [0.67, 0.31, "#fdf3da", "#ffd2b0"], susuki: [0.29, 0.49, "#fdf3da", "#ffd2b0"] };
pieces.strand = el => {
	const all = Object.keys(LOOKS).filter(k => LOOKS[k].walls === k).flatMap(k => LOOKS[k].scenes.map(s => ({ look: k, scene: s })));
	[all[0], all[1]] = [all[1], all[0]];
	const canvas = make("canvas", { "aria-hidden": "true" }), f = Water.foam(), hand = { on: false, last: 0 }, pictures = [];
	const box = make(
		"div",
		{
			class: "hang live", role: "slider", tabindex: "0", "aria-label": "Wallpapers in bubbles", "aria-valuemin": 1,
			"aria-valuemax": all.length
		},
		canvas
	);
	const name = make("b"), about = make("span"), label = make("p", { class: "called" }, name, about);
	/** The look that puts a picture on: a theme that shares it stays, by day or by night as the picture is. */
	const puts = a => {
		const own = LOOKS[root.dataset.look].family;
		return { look: Object.keys(LOOKS).find(k => LOOKS[k].family === own && LOOKS[k].walls === a.look) ?? a.look, scene: a.scene };
	};
	const wears = a => a.look === LOOKS[root.dataset.look].walls && a.scene === root.dataset.scene, stand = () => Math.max(0, all.findIndex(wears));
	const lampNow = () => {
		const [x, y, night, day] = LAMPS[root.dataset.scene] ?? [0.34, -0.5, "#ffffff", "#ffffff"];
		return [x, y, ...rgba(LOOKS[root.dataset.look].light ? day : night).slice(0, 3)];
	};
	const lamp = lampNow().map(v => new Spring(v, "calm"));
	let trace, W = 1, H = 1, ready = false, dead = false, before = null, turned = 0, shown = null, soon;
	const setUp = () => {
		W = box.clientWidth; H = box.clientHeight;
		const large = Math.min(0.31 * H, 0.28 * W);
		f.count = all.length; f.stands = -1; f.middle = Water.FOAM.middle;
		Water.foamIn(f, W, H, large, 0.28 * large, W / 2 - 40, -10, 80, 8);
	};
	const it = { advance(dt) {
		if (dead) return false;
		let on = false;
		for (const s of lamp) on = s.advance(dt) || on;
		if (calm() && !f.held) { Water.foamThere(f); show(); return false; }
		Water.foamStep(f, dt); show();
		return on || !Water.foamStill(f);
	} };
	const wake = () => { if (ready) clock.add(it); }, side = new Array(8).fill(0);
	const light = b => { const l = Water.foamLight(f, b, lamp[0].value, lamp[1].value, side); return [l[0], l[1], l[2]]; };
	const show = () => paint(canvas, (draw, w, h, dots) => {
		if (!ready) return;
		const day = LOOKS[root.dataset.look].light, base = rgba(LOOKS[root.dataset.look].ground),
			view = [0.5, 0.5, Math.min(0.5, 0.5 * 10 / 16), 0.5];
		const list = [];
		for (let i = f.from; i <= f.till; i++) { const b = Water.foamAt(f, i); if (b && b.r > 0 && b.there > 0.004) list.push(i); }
		for (const i of list) {
			const b = Water.foamAt(f, i);
			b.dim = (1 - Math.max(0, b.near)) * (day ? 0.16 : 0.34);
			b.skin = 1;
			b.clear = b.empty ?? 0;
		}
		// The one in the middle is drawn last, over the others.
		for (const i of list.sort((a, b) => Water.foamAt(f, a).near - Water.foamAt(f, b).near)) {
			const b = Water.foamAt(f, i), only = [i === f.from ? 1 : 0, i === f.till ? 1 : 0], p = Water.foamAt(f, i - 1),
				n = Water.foamAt(f, i + 1), part = clamp((b.there - 0.2) / 0.5, 0, 1);
			let far = b.r * 1.32 + 3;
			Water.foamSide(f, b, -1, side);
			far = Math.max(far, Water.foamReach(side, only[0]) + 4);
			const back = side.slice(0, 4), backTo = side.slice(4);
			Water.foamSide(f, b, 1, side);
			far = Math.max(far, Water.foamReach(side, only[1]) + 4);
			const fore = side.slice(0, 4), foreTo = side.slice(4);
			const P = p && !only[0] ? p : b, N = n && !only[1] ? n : b, tear = b.tear;
			draw("soap", [(b.x - far) / W, (b.y - far) / H, 2 * far / W, 2 * far / H], {
				room: far, radius: b.r, skin: 1, skinBefore: 1, skinAfter: 1, dim: b.dim, dimBefore: P.dim, dimAfter: N.dim,
				dark: day ? 0 : 1, clear: b.clear, clearBefore: P.clear, clearAfter: N.clear,
				raw: 1 - part * part * (3 - 2 * part), way: Water.foamSwirl(b), wayBefore: Water.foamSwirl(P), wayAfter: Water.foamSwirl(N),
				beam: light(b), beamBefore: light(p ?? b), beamAfter: light(n ?? b),
				view, viewBefore: view, viewAfter: view, only, shape: [b.lx * b.free, b.ly * b.free, b.px * b.free, b.py * b.free],
				dent: [b.dx, b.dy, b.dent, 0], back, backTo, fore, foreTo,
				place: [b.x / W, b.y / H, 1 / W, 1 / H],
				hole: tear >= 0 && tear < Water.FOAM.tear ? 0.001 + 2.1 * tear / Water.FOAM.tear : 0, holeAt: [b.tearX, b.tearY],
				glow: [...lamp.slice(2).map(s => s.value), 1], ink: base, drop: base, source: pictures[i],
				sourceBefore: pictures[i - 1] ?? pictures[i], sourceAfter: pictures[i + 1] ?? pictures[i], wall: pictures[stand()],
			});
			if (tear >= 0) for (let k = 0; k < Water.FOAM.drops / 4; k++) {
				const four = [0, 1, 2, 3].map(m => Water.foamDrop(4 * k + m, tear, b.tearX, b.tearY, [0, 0, 0, 0, 0])),
					span = Water.foamSpray(four), R = b.torn0 ?? b.r;
				if (!(span[2] > span[0])) continue;
				draw("spray", [(b.x + span[0] * R) / W, (b.y + span[1] * R) / H, (span[2] - span[0]) * R / W, (span[3] - span[1]) * R / H], {
					box: span, four: four.flatMap(d => d.slice(0, 4)), size: four.map(d => d[4]), pixel: 1 / R, has: 1, view,
					source: pictures[i] });
			}
		}
	});
	const chosen = () => clamp(Math.round(f.goal), 0, all.length - 1);
	const named = () => {
		const i = chosen(), a = all[i], of = LOOKS[a.look];
		if (shown !== null && i !== shown) sound.play("move", null, i > shown ? 1 : -1);
		shown = i;
		name.textContent = SCENES[a.scene];
		about.replaceChildren(
			make("em", {}, of.label), ` ${LIVING.includes(a.scene) ? "Living" : "A picture"} · ${i + 1} of ${all.length}`
		);
		box.setAttribute("aria-valuenow", i + 1);
		box.setAttribute("aria-valuetext", `${SCENES[a.scene]}, ${of.label}${wears(a) ? ", in use" : ""}`);
	};
	const to = i => { f.goal = clamp(i, 0, all.length - 1); named(); wake(); };
	/** With the buttons: the one where it stays for a moment is put on. */
	const nears = way => { to(chosen() + way); clearTimeout(soon); soon = setTimeout(acts.keep, 600); };
	/** The chosen bubble bursts where it is, and its picture opens from there. */
	const burst = next => {
		const i = chosen(), b = Water.foamAt(f, i), r = box.getBoundingClientRect();
		if (b && !calm()) {
			b.torn0 = b.r;
			Water.foamBurst(f, i, 0.2, -0.3);
			wake();
			setTimeout(() => { Water.foamRefill(f, i); wake(); }, 1500);
		}
		look.change(next, b ? [r.x + b.x, r.y + b.y] : null); sound.play("burst", box);
	};
	const acts = {
		step: e => to(chosen() + wayOf(e)[0]),
		theme(e) {
			const now = all[chosen()], looks = [...new Set(all.map(a => a.look))],
				next = looks[clamp(looks.indexOf(now.look) + wayOf(e)[1], 0, looks.length - 1)];
			if (next !== now.look)
				to(
					all.findIndex(a => a.look === next && LOOKS[next].scenes.indexOf(a.scene) === LOOKS[now.look].scenes.indexOf(now.scene))
				);
		},
		ends: e => to(e.key === "Home" ? 0 : all.length - 1),
		tryOn() {
			const a = all[chosen()];
			if (before && wears(a)) { acts.back(); return; }
			before ??= { ...look.now(), accent: look.own ? "own" : root.dataset.accent };
			burst(puts(a)); tells(`${SCENES[a.scene]} is on. Space takes it off, Enter keeps it.`);
		},
		keep() {
			const a = all[chosen()];
			const on = puts(a);
			before = null;
			if (!wears(a)) burst(on);
			tells(`${SCENES[a.scene]}, ${LOOKS[on.look].label}, is kept`);
		},
		back() {
			if (hand.on) { hand.on = false; Water.foamLetGo(f); to(hand.was); return; }
			if (!before) return false;
			look.change(before); before = null; tells("Previous wallpaper restored");
		},
	};
	const at = e => { const r = box.getBoundingClientRect(); return [e.clientX - r.x, e.clientY - r.y]; };
	const under = (x, y) => {
		for (let i = f.till; i >= f.from; i--) { const b = Water.foamAt(f, i); if (b && Math.hypot(x - b.x, y - b.y) < b.r) return i; }
		return -1;
	};
	/** How the bubbles give: the one under the hand leans towards it, and draws in when pressed. */
	const poke = (x, y, on, strength) => {
		for (let i = f.from; i <= f.till; i++) {
			const b = Water.foamAt(f, i);
			if (b && (i === on || b.dentTo)) { Water.foamPoke(f, i, x, y, i === on ? strength : 0); wake(); }
		}
	};
	box.addEventListener("pointerdown", e => {
		// The second press of a double click is no second wish.
		if (e.button || !ready || performance.now() - hand.last < 400) return;
		const [x, y] = at(e), t = performance.now() / 1000;
		trace = Water.hand();
		Object.assign(hand, { on: true, from: [e.clientX, e.clientY], far: 0, was: chosen() });
		Water.touched(trace, x, t); Water.foamHold(f, x, y); poke(x, y, under(x, y), 0.6); box.setPointerCapture(e.pointerId); wake();
	});
	box.addEventListener("pointermove", e => {
		const [x, y] = at(e);
		if (!hand.on) { if (e.pointerType === "mouse") poke(x, y, under(x, y), -0.4); return; }
		hand.far = Math.max(hand.far, Math.hypot(e.clientX - hand.from[0], e.clientY - hand.from[1]));
		const t = performance.now() / 1000; Water.touched(trace, x, t);
		if (hand.far > 8) { poke(x, y, -1, 0); Water.foamDrag(f, x, y, Water.handSpeed(trace, t)); f.goal = f.at; named(); wake(); }
	});
	const end = e => {
		if (!hand.on) return;
		const [x, y] = at(e); hand.on = false; Water.foamLetGo(f); poke(x, y, -1, 0);
		if (hand.far <= 8) {
			f.goal = hand.was; hand.last = performance.now();
			const hit = e.type === "pointerup" ? under(x, y) : -1;
			if (hit >= 0) { f.goal = hit; acts.keep(); }
		}
		named(); wake();
	};
	box.addEventListener("pointerup", end); box.addEventListener("pointercancel", end);
	box.addEventListener("pointerleave", () => { if (!hand.on) poke(0, 0, -1, 0); });
	// Two fingers sideways go from one to the next; up and down stays the page's.
	box.addEventListener("wheel", e => {
		if (Math.abs(e.deltaX) <= Math.abs(e.deltaY)) return;
		e.preventDefault(); turned += e.deltaX;
		if (Math.abs(turned) >= 100) { to(chosen() + Math.sign(turned)); turned = 0; }
	}, { passive: false });
	box.addEventListener("keydown", e => answer(STRAND, e, acts));
	fill(
		el, box,
		make(
			"div", { class: "row" }, button("‹", () => nears(-1), { "aria-label": "Previous", class: "round" }), label,
			button("›", () => nears(1), { "aria-label": "Next", class: "round" })
		),
		foot(STRAND, acts)
	);
	const sized = resized(() => { setUp(); wake(); }); sized.observe(box);
	setUp(); f.at = f.goal = stand(); named();
	load("bubbles.js").then(() => Promise.all(all.map(a => new Promise(done => { const i = new Image(); i.onload = () => done(i); i.src = BUBBLES[`${a.look}-${a.scene}`]; })))).then(images => {
		if (dead || !workbench()) return;
		images.forEach((x, i) => { pictures[i] = workbench().picture(x); });
		ready = true; f.out = false; Water.foamThere(f); f.out = true; wake();
	});
	const off = hear("look", () => { lampNow().forEach((v, i) => { lamp[i].goal = v; if (calm()) lamp[i].jump(); }); named(); wake(); });
	return () => {
		dead = true;
		clearTimeout(soon);
		off();
		sized.disconnect();
		clock.all.delete(it);
		for (const p of pictures) bench?.gl.deleteTexture(p);
	};
};

// ---------------------------------------------------------------- Themes: what the island has in Options, on the page
pieces.looks = el => {
	const box = make("div", { class: "looks" }), show = () => island.redo(box, 2);
	el.append(box); island.led(box, new Honey(box, 4)); show(); shader("plunge").catch(() => {});
	box.addEventListener("keydown", e => {
		if (!WAYS[e.key]) return;
		e.preventDefault();
		nearest(e.target, $$("[data-spot]", box), wayOf(e))?.focus();
	});
	return hear("look", show);
};
/** The colours of a theme: each puts on that theme with it. */
pieces.swatches = el => {
	const of = el.dataset.of, all = [...el.children].map(li => {
		const k = li.dataset.accent, b = button(li.textContent, () => look.change({ look: of, accent: k }));
		li.replaceChildren(b);
		return [k, b];
	});
	const show = () => { for (const [k, b] of all) b.setAttribute("aria-pressed", root.dataset.look === of && root.dataset.accent === k); };
	show(); return hear("look", show);
};

// ---------------------------------------------------------------- Shibuki: a splash in a box
pieces.splash = el => {
	const canvas = make("canvas", { "aria-hidden": "true" }), box = make("div", { class: "pool live" }, canvas);
	let now = Plunge.calm(), at = [1, 0.62], home = [1, -0.1];
	const accents = () => LOOKS[root.dataset.look].accents, chosen = () => look.want().accent, open = el.closest(".hero");
	/** In an opening the ring runs out over all of it, as over the desktop. */
	const reach = () => {
		if (open) {
			const o = open.getBoundingClientRect(), b = box.getBoundingClientRect();
			Object.assign(
				canvas.style, { left: -b.x + "px", top: o.y - b.y + "px", width: root.clientWidth + "px", height: o.height + "px" }
			);
		}
		return canvas.getBoundingClientRect();
	};
	const it = { advance(dt) {
		const w = canvas.clientWidth / canvas.clientHeight, end = Math.hypot(Math.max(at[0], w - at[0]), Math.max(at[1], 1 - at[1]));
		now = Plunge.step(now, dt, end, Math.hypot(at[0] - home[0], at[1] - home[1]));
		const day = LOOKS[root.dataset.look].light;
		paint(canvas, (draw, W, H) => {
			for (const l of [...now.landings].reverse())
				splash(draw, { at, home, ratio: w, colour: l.colour, day, turn: l.turn }, null, Plunge.landed(l.t, end, l.size), H);
			if (now.drop)
				splash(
					draw, { at, home, ratio: w, colour: Plunge.shade(now.drop), day, turn: now.drop.turn },
					Plunge.falling(now.drop.t / now.drop.fall, home, at, now.drop.size), null, H
				);
		}, open ? 1.5 : 2);
		for (const l of now.landings)
			box.style.setProperty("--had", `rgb(${l.colour.slice(0, 3).map(x => Math.round(x * 255)).join(" ")})`);
		return !Plunge.over(now);
	} };
	const drop = x => {
		const dye = accents()[chosen()].fill, c = reach(), r = box.getBoundingClientRect(),
			to = (x, y) => [(r.x - c.x + x * r.width) / c.height, (r.y - c.y + y * r.height) / c.height];
		at = to(x ?? 0.5, 0.6); home = to(0.5, -0.15);
		if (calm()) { box.style.setProperty("--had", dye); return; }
		now = Plunge.press(now, rgba(dye)); clock.add(it);
	};
	const row = make("div", { class: "accents", role: "radiogroup", "aria-label": "Accent colour" });
	/** The drop falls into the pool, and its ring runs over the whole site. The same colour again is only a drop. */
	const pick = k => {
		if (k === chosen()) { sound.play("splash", box); drop(); return; }
		const r = box.getBoundingClientRect();
		look.change({ accent: k }, [r.x + r.width / 2, clamp(r.y + 0.6 * r.height, 0, innerHeight)]);
		mark();
	};
	const mark = () => {
		for (const b of row.children) { const on = b.dataset.accent === chosen(); b.setAttribute("aria-checked", on); b.tabIndex = on ? 0 : -1; }
	};
	row.addEventListener("focusin", e => { if (e.target.matches("[aria-checked=false]:focus-visible")) pick(e.target.dataset.accent); });
	box.addEventListener("pointerdown", e => {
		const r = box.getBoundingClientRect();
		sound.play("splash", box);
		drop((e.clientX - r.x) / r.width);
	});
	fill(el, box, row);
	const redo = () => {
		const all = accents();
		box.style.setProperty("--had", all[root.dataset.accent].fill);
		if ([...row.children].map(b => b.dataset.accent + b.title).join() !== Object.entries(all).map(([k, a]) => k + a.name).join())
			row.replaceChildren(
				...Object.entries(all).map(([k, a]) => button(
					"", () => pick(k), { class: "dot", role: "radio", "aria-label": a.name, title: a.name, "data-accent": k }
				))
			);
		for (const b of row.children) b.style.setProperty("--dot", all[b.dataset.accent].fill);
		mark();
	};
	redo();
	const off = hear("look", redo);
	// The first one falls by itself once the pool can be seen.
	const seen = sighted(box, () => drop(), 0.7);
	return () => { off(); seen.disconnect(); clock.all.delete(it); };
};

// ---------------------------------------------------------------- Uneri: a ring that hears
/** A line as `watari hear` writes it, of a made-up tune: a drum, a bass and some high notes. Nothing is heard and nothing is played. */
function tuneAt(t) {
	const at = t * 1.9, b = at % 1, drum = Math.exp(-b * 7), hat = Math.exp(-((at * 2 + 1) % 1) * 9),
		tune_ = [9, 12, 16, 14, 19, 12, 21, 16][Math.floor(at) % 8], bands = [];
	for (let i = 0; i < Uneri.BANDS; i++) {
		const low = i < 7 ? drum * Math.exp(-i / 3.2) * 0.95 : 0,
			note = 0.75 * Math.exp(-((i - tune_) ** 2) / 5) * (0.35 + 0.65 * Math.exp(-b * 2.4)),
			high = i > 22 ? hat * 0.36 * (0.6 + 0.4 * Math.sin(i * 2.1 + at)) : 0;
		bands.push(Math.round(999 * clamp(low + note + high + 0.05, 0, 1)));
	}
	return JSON.stringify([Math.round(999 * (0.35 + 0.4 * drum)), Math.round(999 * drum), Math.round(999 * (b < 0.12 ? 1 : 0)), ...bands]);
}
const COVER = keys("The covers", "On the page Uneri", [
	{ on: "ArrowLeft ArrowRight", or: "h l", does: "Another cover", act: "which", hint: "Another cover" },
	{ on: "Space", does: "The beat, or quiet", act: "play", hint: "Beat, quiet" },
], { sign: "motion" });
// It is in ring.js, which only that page loads.
pieces.ring = el => RING({
	Water, Uneri, tuneAt, Spring, COVER, clock, make, fill, foot, button, answer, wayOf, resized, hear, inSight, paint, rgba, token, clamp,
	calm, root, LOOKS
})(el);

// ---------------------------------------------------------------- Seseragi: drops to pull apart
const DROPS = keys("The drops", "On the page Seseragi", [
	{ on: "ArrowLeft ArrowUp ArrowDown ArrowRight", or: "h k j l", does: "Move the drop", act: "go", hint: "Move" },
	{ on: "Space", does: "Next drop", act: "next", hint: "Next drop" },
	{ on: "Enter", does: "Run together, pull apart", act: "both", hint: "Together, apart" },
], { sign: "motion" });
// The drops themselves are in fluid.js, which only that page loads.
pieces.fluid = el => FLUID(
	el, { Water, Spring, DROPS, clock, make, fill, foot, button, answer, wayOf, tells, resized, hear, token, calm, clamp }
);

// ---------------------------------------------------------------- Suikin: the jar, and every sound
const LIST = keys("A list", "On the page Suikin", [
	{ on: "ArrowDown", or: "j", does: "Down: the next note is lower", act: "down", hint: "Down" },
	{ on: "ArrowUp", or: "k", does: "Up: the next note is higher", act: "up", hint: "Up" },
	{ on: "m", does: "Mute, unmute", act: "mute", hint: "Mute" },
], { sign: "motion" });
/** Which set is heard on the whole site. */
const heard = { set: "dew" };
// Both are in jar.js, which only that page loads.
for (const name of ["jar", "sounds"])
	pieces[name] = el => JAR({
		Spring, LIST, clock, make, sign, fill, foot, button, choices, answer, resized, hear, token, calm, clamp, sound, heard, $
	})[name](el);

// ---------------------------------------------------------------- Seseragi: its presets, on a ball
const TRACK = keys("The ball", "Try a preset on a ball", [
	{ on: "ArrowLeft ArrowRight", or: "h l", does: "Move to the left, right end", act: "end", hint: "Move" },
	{ on: "Space", or: "Enter", does: "Reverse, even while it is moving", act: "across", hint: "Reverse" },
	{ on: "Escape", does: "Let go", act: "letGo" },
], { sign: "motion" });
pieces.springs = el => {
	const NAMES = {
		still: "text, colours", calm: "large elements", flow: "the default", drop: "items that land with a bounce", snap: "dragging",
		honey: "thick liquid", tile: "windows", open: "opening windows", notice: "notifications"
	};
	let feel = "flow", held = null;
	const ball = make("span", { class: "ball" }),
		track = make(
			"div",
			{
				class: "track live", role: "slider", tabindex: "0", "aria-label": "A ball that moves with this preset", "aria-valuemin": 0,
				"aria-valuemax": 1
			},
			ball
		),
		at = new Spring(0, "flow", 0.0006);
	const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
	svg.setAttribute("viewBox", "0 0 640 220");
	svg.setAttribute("class", "curve");
	svg.setAttribute("aria-hidden", "true");
	const told = make("p", { class: "told", role: "status" });
	const curve = () => {
		const [settle, swing] = Water.FEELS[feel], span = 0.8; let d = "";
		for (let i = 0; i <= 160; i++) {
			const t = i / 160 * span, v = Water.step(0, 0, 1, settle, swing, t)[0];
			d += `${i ? "L" : "M"}${(20 + 600 * i / 160).toFixed(1)} ${(180 - 140 * v).toFixed(1)}`;
		}
		const x = 20 + 600 * settle / span;
		svg.innerHTML = `<path class="grid" d="M20 180H620M20 40H620"/><path class="line" d="${d}"/><path class="mark" d="M${x} 28V188"/><text x="${x + 8}" y="205">settled after ${settle} s</text>`;
		told.textContent = `${feel}: ${NAMES[feel]}. It settles in ${settle} seconds`
			+ (swing ? ` and overshoots by ${+(swing * 100).toFixed(2)}%.` : " without overshoot.");
	};
	const room = () => track.clientWidth - 2 * ball.offsetLeft - ball.offsetWidth;
	const draw = () => {
		const s = clamp(Math.abs(at.speed) * 0.02, 0, 0.35);
		ball.style.transform = `translateX(${at.value * room()}px) scale(${1 + s},${1 - s * 0.6})`;
	};
	const motion = new Motion([at], draw);
	const send = to => {
		at.feel = feel;
		at.goal = to;
		track.setAttribute("aria-valuenow", to);
		track.setAttribute("aria-valuetext", to ? "right" : "left");
		motion.wake();
	};
	const acts = {
		end: e => send(wayOf(e)[0] > 0 ? 1 : 0),
		across: () => send(at.goal > 0.5 ? 0 : 1),
		letGo: () => held ? held() : false,
	};
	const pick = choices("Preset", Object.keys(NAMES).map(n => [n, n]), feel, v => { feel = v; curve(); acts.across(); });
	track.addEventListener("keydown", e => answer(TRACK, e, acts));
	track.addEventListener("pointerdown", e => {
		if (e.button) return;
		const r = track.getBoundingClientRect(), x = e => {
			at.goal = clamp((e.clientX - r.x - ball.offsetLeft - ball.offsetWidth / 2) / room(), 0, 1);
			motion.wake();
		};
		track.setPointerCapture(e.pointerId); at.feel = "snap"; x(e);
		track.addEventListener("pointermove", x);
		const end = held = () => {
			held = null;
			track.removeEventListener("pointermove", x);
			for (const k of ["pointerup", "pointercancel"]) track.removeEventListener(k, end);
			send(at.value > 0.5 ? 1 : 0);
		};
		for (const k of ["pointerup", "pointercancel"]) track.addEventListener(k, end);
	});
	fill(el, pick, track, svg, told, make("div", { class: "row" }, button("Again", acts.across)), foot(TRACK, acts));
	const sized = resized(draw); sized.observe(track);
	curve(); send(0);
	const seen = sighted(track, () => { if (!calm() && !at.goal) acts.across(); });
	return () => { seen.disconnect(); sized.disconnect(); clock.all.delete(motion); };
};

// ---------------------------------------------------------------- Watari: what goes along
pieces.crossing = el => {
	// Where the two windows are on each: half and half, columns with air between them, and tiles again.
	const PLACES = {
		xmonad: [[0, 0, 0.42, 1], [0.42, 0, 0.58, 1]], niri: [[0.03, 0, 0.47, 1], [0.5, 0, 0.47, 1]],
		Hyprland: [[0, 0, 0.5, 1], [0.5, 0, 0.5, 1]]
	},
		names = Object.keys(PLACES);
	let on = "xmonad", n = 0, busy = false, next = null;
	const log = make("code"), web = make("span", { class: "page" }), title = make("b"), ring = make("span", { class: "ring" });
	const wins = [["Terminal", log], ["Browser", web]].map(
		([name, inside], i) => ({
			el: make("div", { class: i ? "win" : "win focus" }, make("b", {}, name), inside),
			s: PLACES.xmonad[i].map(v => new Spring(v, "calm", 0.0005)), real: new Spring(1, "still")
		})
	);
	const stage = make("div", { class: "field live", "aria-hidden": "true" }, ring, title, ...wins.map(w => w.el)),
		wave = new Spring(0, [0.9, 0]);
	const lines = [], told = make("p", { class: "told", role: "status" });
	const tick = () => { n++; lines.push(`build: step ${n}`); log.textContent = lines.slice(-5).join("\n"); };
	const draw = () => {
		for (const { el, s, real } of wins) {
			["left", "top", "width", "height"].forEach((k, i) => { el.style[k] = s[i].value * 100 + "%"; });
			el.style.setProperty("--real", clamp(real.value, 0, 1));
		}
		ring.style.transform = `translate(-50%, -50%) scale(${wave.value})`;
		ring.style.opacity = wave.goal ? clamp(1.6 * (1 - wave.value), 0, 1) : 0;
	};
	const motion = new Motion([wave, ...wins.flatMap(w => [...w.s, w.real])], draw),
		wait = ms => new Promise(r => setTimeout(r, calm() ? 0 : ms));
	const move = async v => {
		next = v;
		if (busy) return;
		busy = true;
		while (next !== on) {
			told.textContent = "Closing all windows. Watari shows a screenshot …";
			for (const w of wins) w.real.goal = 0;
			motion.wake(); await wait(420);
			on = next; title.textContent = on; web.textContent = `opened again on ${on}`;
			told.textContent = "… and the windows are reopened on the other side.";
			wave.jump(0); wave.goal = 1;
			wins.forEach((w, i) => w.s.forEach((s, k) => { s.goal = PLACES[on][i][k]; }));
			motion.wake(); await wait(460);
			for (const w of wins) w.real.goal = 1;
			motion.wake(); await wait(380); wave.jump(0); draw();
		}
		busy = false;
		told.textContent = `On ${on}. The build kept running and is at step ${n}. The browser was restarted and restored its tabs.`;
	};
	title.textContent = on; web.textContent = `opened on ${on}`;
	const pick = choices("Desktop", names.map(x => [x, x]), on, move);
	fill(el, pick, stage, told); tick(); draw();
	// The first crossing it makes by itself.
	let first;
	const seen = sighted(stage, () => {
		first = setTimeout(() => { if (!next && !calm()) { pick.set(names[1]); move(names[1]); } }, 1100);
	});
	const each = setInterval(() => {
		if (document.hidden || calm() || n >= 240) return;
		const r = stage.getBoundingClientRect();
		if (r.bottom > 0 && r.top < innerHeight) tick();
	}, 900);
	return () => { clearInterval(each); clearTimeout(first); seen.disconnect(); clock.all.delete(motion); };
};

// ---------------------------------------------------------------- Enaga
pieces.bird = el => {
	const canvas = make("canvas", { "aria-hidden": "true" }),
		bird = new Enaga(canvas, { size: 1.35, feet: [0.5, 0.93], mood: "asleep" }),
		field = make(
			"input", { type: "text", class: "secret", autocomplete: "off", "aria-label": "Type anything", placeholder: "Type anything" }
		),
		told = make("p", { class: "told", role: "status" });
	field.style.webkitTextSecurity = "disc";
	let timer;
	const rest = () => {
		clearTimeout(timer);
		timer = setTimeout(() => { bird.wrongs = 0; bird.is("asleep"); told.textContent = "Asleep again."; }, 14000);
	};
	field.addEventListener("input", () => {
		if (bird.mood !== "looking") bird.is("looking");
		bird.eyes = [clamp(field.value.length / 14 - 0.6, -0.6, 0.9), 0.6];
		bird.go();
		told.textContent = "";
		rest();
	});
	field.addEventListener("focus", () => { if (bird.mood === "asleep") bird.is("awake"); rest(); });
	field.addEventListener("keydown", e => {
		bird.capitals = !!e.getModifierState?.("CapsLock");
		bird.go();
		if (e.key === "Enter" && field.value) { e.preventDefault(); wrong(); }
	});
	const wrong = () => {
		field.value = "";
		bird.is("no");
		told.textContent = [
			"", "Wrong password, first attempt.", "Second attempt.", "Third attempt. It stays like this from here on."
		][Math.min(3, bird.wrongs)];
		rest();
		setTimeout(() => { if (bird.mood === "no") { bird.mood = "awake"; bird.go(); } }, 2600);
	};
	const right = () => {
		field.value = "";
		bird.wrongs = 0;
		bird.is("open");
		told.textContent = "Correct. The desktop would unlock now.";
		rest();
		setTimeout(() => { if (bird.mood === "open") bird.is("awake"); }, 1800);
	};
	const see = e => { if (bird.mood === "awake") bird.look(e.clientX, e.clientY); };
	addEventListener("pointermove", see, { passive: true });
	const box = make("div", { class: "door live" }, canvas, field), fits = () => { bird.size = canvas.clientHeight / 200; bird.show(); };
	fill(el, box, make("div", { class: "row" }, button("Wrong password", wrong), button("Right password", right), button("Let it sleep", () => {
		bird.wrongs = 0;
		bird.is("asleep");
		told.textContent = "";
	})), told);
	fits();
	const off = hear("look", () => bird.show()), sized = resized(fits); sized.observe(canvas);
	return () => {
		clearTimeout(timer);
		off();
		sized.disconnect();
		removeEventListener("pointermove", see);
		clock.all.delete(bird.motion);
	};
};
// On the first page it sleeps on the edge of a window, and wakes when somebody comes near.
pieces.perch = el => {
	const canvas = make("canvas", { "aria-hidden": "true" }); el.append(canvas);
	const bird = new Enaga(canvas, { size: 0.72 * el.clientWidth / 190, feet: [0.5, 0.86], mood: "asleep", bed: [40, 8, 0, 4] });
	let last = 0, timer;
	const see = e => {
		const r = canvas.getBoundingClientRect(), d = Math.hypot(e.clientX - r.x - r.width / 2, e.clientY - r.y - r.height / 2);
		if (d < 220 && bird.mood === "asleep") bird.is("awake");
		if (bird.mood === "awake" && performance.now() - last > 60) { last = performance.now(); bird.look(e.clientX, e.clientY); }
		clearTimeout(timer); timer = setTimeout(() => bird.mood === "awake" && bird.is("asleep"), 20000);
	};
	addEventListener("pointermove", see, { passive: true });
	canvas.addEventListener("click", () => { if (bird.mood === "asleep") bird.is("awake"); else bird.nod(); });
	const off = hear("look", () => bird.show()), sized = resized(() => bird.show()); sized.observe(canvas);
	return () => {
		clearTimeout(timer);
		off();
		sized.disconnect();
		removeEventListener("pointermove", see);
		clock.all.delete(bird.motion);
	};
};

// ---------------------------------------------------------------- Kazahana: snow from a clear sky
// It hangs in the air, and falls on a little when something happens, as on the lock screen.
pieces.snow = el => {
	const canvas = make("canvas", { "aria-hidden": "true" }), fall = new Spring(0, [3.2, 0]), wind = new Spring(0, [2.6, 0]);
	el.append(canvas);
	const show = () => paint(
		canvas,
		(draw, w, h) => draw(
			"air", [0, 0, 1, 1],
			{
				unit: h, snow: 0.55, fall: fall.value, wind: wind.value, area: [w, h],
				flake: thick(rgba(LOOKS[root.dataset.look].light ? "#ffffff" : "#e6ecff", 0.95))
			}
		),
		1.5
	);
	const motion = new Motion([fall, wind], show), more = by => { if (calm()) return; fall.goal += by; motion.wake(); };
	show(); more(0.35);
	let y = scrollY;
	const roll = () => {
		const d = scrollY - y;
		if (Math.abs(d) > 60) { y = scrollY; if (canvas.getBoundingClientRect().bottom > 0) more(Math.min(0.12, Math.abs(d) / 2500)); }
	};
	addEventListener("scroll", roll, { passive: true });
	const off = hear("look", show), sized = resized(show); sized.observe(canvas);
	return () => { off(); sized.disconnect(); removeEventListener("scroll", roll); clock.all.delete(motion); };
};

// ---------------------------------------------------------------- Brim: the song in the bar
const SONG = keys("The song", "On the page Seseragi", [
	{ on: "ArrowLeft ArrowRight", or: "h l", does: "Ten seconds back, on", act: "seek", hint: "Seek" },
	{ on: "Space", or: "Enter", does: "Play, pause", act: "play", hint: "Play" },
], { sign: "motion" });
pieces.brim = el => {
	// The one of the card in Today (SongCard.qml), which is 18 high there.
	const HIGH = 18, LONG = 204, it = Brim.brim(), canvas = make("canvas", { "aria-hidden": "true" }), name = make("b"),
		over = make("div", { class: "over" }), time = make("span", { class: "num" }), told = make("p", { class: "told", role: "status" });
	const box = make(
		"div",
		{
			class: "song live", role: "slider", tabindex: "0", "aria-label": "Position in the song", "aria-valuemin": 0,
			"aria-valuemax": LONG
		},
		canvas
	);
	over.append(name, time);
	let plays = false, radio = false, at = 71, t = 0, heardAt = 0, shows = -1;
	const says = s => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;
	const tell_ = () => {
		name.textContent = radio ? "A radio station" : "Slow Honey";
		time.textContent = radio ? "live" : `${says(at)} / ${says(LONG)}`;
		box.setAttribute("aria-valuenow", Math.round(radio ? 0 : at));
		box.setAttribute("aria-valuetext", radio ? "No length" : says(at));
	};
	const show = () => paint(canvas, (draw, W, H) => {
		const k = H / HIGH, w = W / k, full = it.high, begin = HIGH / 2 * 0.45, of = LOOKS[root.dataset.look],
			own = of.accents[root.dataset.accent].fill, mix = (a, b, x) => rgba(`color-mix(in srgb, ${a}, ${b} ${x}%)`);
		draw("brim", [0, 0, 1, 1], {
			dots: k, radius: HIGH / 2, area: [w, HIGH], front: radio ? w + 20 : begin + (w - 4 - begin) * it.at,
			source: radio ? w / 2 : begin + (w - 4 - begin) * it.at, both: radio ? 1 : 0, glass: 0,
			rest: 6 * full, swing: 8 * Math.min(1, full), phase: it.phase, spot: 4.2, reach: 110,
			lean: clamp(it.speed * 5, -2.5, 6) * Math.min(1, full), clear: 99, thin: 0.3, pastA: [it.now, ...it.past.slice(0, 15)],
			pastB: it.past.slice(15),
			color: rgba(own), deep: mix(own, of.light ? of.ink : of.ground, of.light ? 16 : 28),
			shine: mix(own, of.light ? of.ground : of.ink, of.light ? 34 : 50), film: thick(rgba(of.ink, 0.12)) });
	});
	const run = { advance(dt) {
		if (plays) {
			t += dt; at = Math.min(LONG, at + dt);
			// Sixty lines a second, as Watari writes them, and more than this it does not know.
			for (; heardAt < t; heardAt += 1 / 60) if (!calm()) Brim.hear(it, tuneAt(heardAt));
			if (Math.floor(at) !== shows) { shows = Math.floor(at); tell_(); }
			if (at >= LONG) another();
		}
		if (calm()) { Brim.place(it, at / LONG, true); Brim.flat(it); show(); return plays; }
		const on = Brim.step(it, dt, plays && !radio ? 1 / LONG : 0); show(); return on || plays;
	} };
	const wake = () => clock.add(run), toggle = button("Play", () => acts.play());
	const to = s => { if (radio) return; at = clamp(s, 0, LONG - 1); Brim.place(it, at / LONG); tell_(); wake(); };
	const another = () => { at = 0; Brim.place(it, 0); Brim.pour(it); tell_(); wake(); };
	const acts = {
		// It begins a little after a beat, where the tune is about as loud as it usually is: the first line sets the measure.
		play: () => {
			plays = !plays;
			if (plays) t = heardAt = (Math.ceil(t * 1.9) + 0.25) / 1.9;
			else Brim.hush(it);
			toggle.textContent = plays ? "Pause" : "Play";
			told.textContent = plays ? "The loudness is generated. There is no sound." : "Paused, it lies flat and nothing is drawn.";
			wake();
		},
		seek: e => to(at + 10 * wayOf(e)[0]),
	};
	box.addEventListener("keydown", e => answer(SONG, e, acts));
	box.addEventListener("pointerdown", e => {
		if (e.button) return;
		const r = box.getBoundingClientRect();
		to((e.clientX - r.x) / r.width * LONG);
	});
	fill(el, choices("Source", [["song", "A song"], ["radio", "No length"]], "song", v => {
		radio = v === "radio";
		Brim.pour(it);
		tell_();
		wake();
	}), over, box, make("div", { class: "row" }, toggle, button("Next song", another)), told, foot(SONG, acts));
	Brim.place(it, at / LONG, true); Brim.flat(it); tell_(); show();
	const off = hear("look", show), sized = resized(show); sized.observe(canvas);
	const seen = inSight(canvas, run, () => plays, acts.play);
	return () => { plays = false; off(); sized.disconnect(); seen.disconnect(); clock.all.delete(run); };
};

// ---------------------------------------------------------------- Onogoro: the bar
const BAR_KEYS = keys("The bar", "On the page Onogoro. On the desktop once its row is open", [
	{ on: "ArrowLeft ArrowRight", or: "ArrowUp ArrowDown", does: "Choose a sign", act: "step", hint: "Choose" },
	{ on: "Shift+ArrowLeft Shift+ArrowRight", or: "Shift+ArrowUp Shift+ArrowDown", does: "Move it", act: "move", hint: "Move" },
	{ on: "Escape", does: "Put them away, or drop what you carry where it was", act: "back" },
], { sign: "motion" });
pieces.bar = el => BAR(
	el, { Water, Spring, BAR_KEYS, clock, make, fill, foot, button, choices, answer, wayOf, resized, tells, clamp, calm }
);

// ---------------------------------------------------------------- Seseragi: what fills up
const LEVEL = keys("The bars", "On the page Seseragi", [
	{ on: "ArrowLeft ArrowRight", or: "h l", does: "Less, more", act: "step", hint: "Less, more" },
	{ on: "Home End", does: "Nothing, all of it", act: "ends" },
], { sign: "motion" });
// Both are in liquid.js, which only that page loads.
for (const name of ["kasa", "bowl"])
	pieces[name] = el => LIQUID({
		Water, LEVEL, clock, make, fill, button, answer, wayOf, resized, hear, inSight, paint, rgba, thick, clamp, calm, root, LOOKS
	})[name](el);

// ---------------------------------------------------------------- What one can do without
// The rows are those of the table, which the build makes from parts.toml.
pieces.without = el => {
	const rows = $$("tr[data-part]", el), out = new Set(), hides = make("code"), takes = make("code"),
		told = make("p", { class: "told", role: "status" });
	const desks = rows.filter(r => r.dataset.kind === "desktop").map(r => r.dataset.part);
	const show = () => {
		const names = rows.map(r => r.dataset.part).filter(n => out.has(n)),
			has = (n, what) => rows.find(r => r.dataset.part === n).hasAttribute(what), disk = names.filter(n => has(n, "data-disk")),
			now = names.filter(n => !has(n, "data-later")), left = desks.filter(d => !out.has(d));
		for (const r of rows) {
			const b = $("[role=switch]", r), is = !out.has(r.dataset.part),
				must = r.dataset.must ?? (left.length === 1 && left[0] === r.dataset.part ? "One desktop has to stay" : null);
			b.setAttribute("aria-checked", is); r.classList.toggle("out", !is);
			if (must) {
				b.setAttribute("aria-disabled", "true");
				b.title = must;
			} else {
				b.removeAttribute("aria-disabled");
				b.title = "";
			}
		}
		hides.textContent = now.length ? "watari without " + now.join(" ") : names.length ? "# Only setup.sh can take this away"
			: "# Turn something off";
		takes.textContent = disk.length ? "./setup.sh without " + disk.join(" ") : names.length ? "# Widgets take no room worth naming"
			: "# Turn something off";
	};
	for (const r of rows) {
		const name = r.dataset.part,
		b = make("button", { type: "button", role: "switch", class: "flip", "aria-label": r.dataset.title, onclick: () => {
			if (b.hasAttribute("aria-disabled")) { told.textContent = `${r.dataset.title} stays. ${b.title}.`; return; }
			out.has(name) ? out.delete(name) : out.add(name);
			told.textContent = out.has(name) && r.dataset.keeps ? r.dataset.keeps + " (it stays)" : "";
			show();
		} });
		r.cells[0].prepend(b);
	}
	const line = (says, code) => make(
		"div", {}, make("p", {}, says), make("pre", { tabindex: "0", role: "region", "aria-label": "Commands" }, code)
	);
	el.append(
		make(
			"div", { class: "alive leaves" }, told, line("Hide it at once. It stays on the disk:", hides),
			line("Take it off the disk as well:", takes)
		)
	);
	show();
};

// ---------------------------------------------------------------- The panels of the island, one after the other
pieces.panels = el => {
	const figures = $$("figure", el);
	const names = figures.map((f, i) => [String(i), f.dataset.name]);
	const pick = choices("Panels", names, "0", v => show(Number(v)));
	const show = i => figures.forEach((f, n) => {
		f.classList.toggle("on", n === i);
		if (n === i || n === i + 1) f.classList.add("seen");
		f.style.setProperty("--way", Math.sign(n - i));
		f.inert = n !== i;
	});
	el.prepend(pick); show(0);
	// Only then do they move: the first one is simply there.
	requestAnimationFrame(() => requestAnimationFrame(() => el.classList.add("moves")));
};

// ---------------------------------------------------------------- All keys, to press and to search
const BOARD = keys("The keyboard", "On the page Keys. Your physical keyboard works too", [
	{ on: "ArrowLeft ArrowUp ArrowDown ArrowRight", does: "Move between keys", act: "walk", hint: "Choose" },
	{ on: "Enter Space", does: "Press it; Super, Shift, Ctrl and Alt stay down", act: "press", hint: "Press it" },
	{ on: "Escape", does: "Release held keys", act: "letGo", hint: "Let go" },
], { sign: "keys" });
pieces.keyboard = el => {
	const rows = $$("tr[data-keys]"),
		field = make(
			"input",
			{
				type: "search", placeholder: "Search by action or key", "aria-label": "Search the keys", autocomplete: "off",
				spellcheck: "false"
			}
		),
		told = make("p", { class: "told", role: "status" });
	const LAYOUT = [
		"` 1 2 3 4 5 6 7 8 9 0 - = ⌫", "Tab q w e r t y u i o p [ ]", "Esc a s d f g h j k l ; ' Enter", "Shift z x c v b n m , . / ↑ _",
		"Ctrl Super Alt Space ← ↓ →"
	],
		MODS = ["Super", "Ctrl", "Alt", "Shift"], REAL = { Meta: "Super", Control: "Ctrl", Alt: "Alt", Shift: "Shift", Backspace: "⌫" };
	// held: pressed here, and they stay down; down: held on the real keyboard.
	const held = new Set(["Super"]), down = new Set(),
		board = make(
			"div",
			{
				class: "board live", role: "group",
				"aria-label": "Keyboard demo. Hold Super, Shift, Ctrl or Alt to see the bindings on the other keys"
			}
		);
	for (const r of LAYOUT)
		board.append(
			make(
				"div", {},
				...r.split(" ").map(
					k => k === "_" ? make("span")
					: button(
						k, () => press(k),
						{
							"data-key": k, tabindex: "-1",
							class: (k.length > 1 ? "word " : "") + (MODS.includes(k) ? "mod" : k === "Space" ? "space" : ""),
							"aria-pressed": MODS.includes(k) ? "false" : null
						}
					)
				)
			)
		);
	const all = $$("button", board), at = k => all.find(b => b.dataset.key === k);
	const of = new Map(
		rows.flatMap(
			r => r.dataset.keys.endsWith("1 to 5") ? [1, 2, 3, 4, 5].map(n => [r.dataset.keys.replace("1 to 5", n), r])
			: [[r.dataset.keys, r]]
		)
	);
	const chord = k => [...MODS.filter(m => held.has(m) || down.has(m)), k].join("+");
	const show = () => {
		for (const b of all) {
			const k = b.dataset.key, r = of.get(chord(k));
			if (MODS.includes(k)) b.setAttribute("aria-pressed", held.has(k) || down.has(k));
			else { b.classList.toggle("has", !!r); b.title = r?.dataset.does ?? ""; }
		}
	};
	const search = () => {
		const words = field.value.trim().toLowerCase().split(/\s+/).filter(Boolean); let n = 0;
		for (const r of rows) {
			const text = `${r.dataset.does} ${r.dataset.keys.replaceAll("+", " ")} ${r.dataset.group}`.toLowerCase(),
				on = words.every(w => text.includes(w));
			r.hidden = !on;
			n += on;
		}
		for (const t of $$("[data-keys-of]")) t.hidden = !$("tr[data-keys]:not([hidden])", t);
		told.textContent = words.length ? `${n} ${n === 1 ? "key" : "keys"}` : "";
	};
	const press = k => {
		if (MODS.includes(k)) {
			held.has(k) ? held.delete(k) : held.add(k);
			show();
			told.textContent = held.size ? `${[...held].join(" ")} ${held.size > 1 ? "are" : "is"} down. Now a key that is lit.` : "";
			return;
		}
		const r = of.get(chord(k));
		told.replaceChildren(
			...(
				r ? [...chord(k).split("+").map(x => make("kbd", {}, x)), " " + r.dataset.does]
				: [`Nothing is on ${chord(k).replaceAll("+", " ")}.`]
			)
		);
		if (r) wall.react("open", 1, 0.5, 0.5);
	};
	// One stop for the Tab key.
	const stop = b => { for (const x of all) x.tabIndex = x === b ? 0 : -1; };
	stop(at("w")); board.addEventListener("focusin", e => stop(e.target));
	const acts = {
		walk: e => nearest(e.target, all, wayOf(e))?.focus(),
		press: e => press(e.target.dataset.key),
		letGo() { if (!held.size) return false; held.clear(); show(); told.textContent = ""; },
	};
	// A desktop that takes a chord for itself may also keep the end of it: then Super would stay down here.
	const sync = e => {
		for (const [real, k] of Object.entries(REAL)) if (MODS.includes(k) && down.has(k) && !e.getModifierState(real) && e.key !== real) {
			down.delete(k);
			show();
		}
	};
	board.addEventListener("pointermove", sync);
	const free = () => {
		if (!down.size && !$(".down", board)) return;
		down.clear();
		for (const b of $$(".down", board)) b.classList.remove("down");
		show();
	};
	board.addEventListener("keydown", e => {
		const k = REAL[e.key] ?? e.key.toLowerCase(), b = at(k);
		sync(e);
		if (MODS.includes(k)) { down.add(k); show(); return; }
		if (answer(BOARD, e, acts) || !b || e.ctrlKey || e.metaKey || e.altKey) return;
		e.preventDefault(); e.stopPropagation(); b.classList.add("down"); if (!e.repeat) press(k);
	});
	board.addEventListener("keyup", e => {
		const k = REAL[e.key] ?? e.key.toLowerCase();
		if (down.delete(k)) show();
		at(k)?.classList.remove("down");
	});
	board.addEventListener("focusout", e => { if (!board.contains(e.relatedTarget)) free(); }); addEventListener("blur", free);
	field.addEventListener("input", search);
	fill(el, board, told, foot(BOARD, acts), field); show();
	return () => removeEventListener("blur", free);
};
