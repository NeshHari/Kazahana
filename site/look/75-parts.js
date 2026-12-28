// The parts: the picture of all of them, Onogoro's opening, and the crossing between their pages.

// ---------------------------------------------------------------- The picture
// What the hand is over moves, and its name says so. When the picture comes into sight, all move once, from sky to sea.
pieces.parts = el => {
	let timer;
	const of = e => e.target.closest?.(".p")?.dataset.p;
	const at = name => { if (name) el.dataset.at = name; else el.removeAttribute("data-at"); };
	el.addEventListener("pointerover", e => { if (of(e)) at(of(e)); else if (e.target.closest("li")) at(); });
	el.addEventListener("pointerleave", () => at());
	el.addEventListener("click", e => { if (of(e)) $(`a[data-p=${of(e)}]`, el).click(); });
	const seen = sighted(el, () => {
		if (calm()) return;
		const high = a => a.getBoundingClientRect().top;
		const all = $$(".labels a", el).sort((a, b) => high(a) - high(b)).map(a => a.dataset.p);
		const next = () => {
			const name = all.shift();
			if (!name) { el.removeAttribute("data-wakes"); return; }
			el.dataset.wakes = name; timer = setTimeout(next, 210);
		};
		timer = setTimeout(next, 350);
	}, 0.35);
	return () => { clearTimeout(timer); seen.disconnect(); };
};

// On a phone the row of signs is longer than the screen: the one of this page is in its middle.
pieces.family = el => {
	const row = $("ul", el), now = $("[aria-current]", el);
	row.scrollLeft = now.offsetLeft + now.offsetWidth / 2 - row.clientWidth / 2;
};

// ---------------------------------------------------------------- Onogoro: the pill, and the drops that fall from it
pieces.drops = el => {
	const canvas = make("canvas", { "aria-hidden": "true" }), sea = make("div", { class: "drops" }, canvas);
	const time = make("b"), day = make("span"), month = make("span", { class: "month", "aria-hidden": "true" });
	const pill = make(
		"button",
		{ type: "button", class: "hangs", "aria-expanded": "false", "aria-label": "The island: a clock that expands into a calendar" },
		make("span", { class: "hour" }, make("i"), time, day), month
	);
	const wide = new Spring(0, "flow"), dip = new Spring(0, "drop", 0.01);
	const says = has => new Date().toLocaleDateString("en-GB", has);
	const tick = () => {
		time.textContent = new Date().toTimeString().slice(0, 5);
		day.textContent = says({ weekday: "short", day: "numeric", month: "short" });
	};
	const days = () => {
		const d = new Date(), first = (new Date(d.getFullYear(), d.getMonth(), 1).getDay() + 6) % 7,
			many = new Date(d.getFullYear(), d.getMonth() + 1, 0).getDate();
		month.replaceChildren(
			make("strong", {}, says({ month: "long", year: "numeric" })), ...[..."MTWTFSS"].map(x => make("small", {}, x)),
			...Array.from({ length: first }, () => make("span")),
			...Array.from({ length: many }, (_, i) => make("span", i + 1 === d.getDate() ? { class: "now" } : {}, String(i + 1))));
	};
	const motion = new Motion([wide, dip], () => {
		pill.style.setProperty("--open", wide.value);
		pill.style.setProperty("--dip", dip.value + "px");
	});
	const open = is => {
		sound.play(is ? "open" : "close", pill);
		if (is) days();
		pill.setAttribute("aria-expanded", is);
		wide.goal = is ? 1 : 0;
		motion.wake();
	};
	let falls = Plunge.calm(), at = [1, 0.8], home = [1, 0.2], timer;
	const it = { advance(dt) {
		const w = canvas.clientWidth / canvas.clientHeight, end = Math.hypot(Math.max(at[0], w - at[0]), Math.max(at[1], 1 - at[1])),
			light = LOOKS[root.dataset.look].light;
		falls = Plunge.step(falls, dt, end, Math.hypot(at[0] - home[0], at[1] - home[1]));
		paint(canvas, (draw, W, H) => {
			for (const l of [...falls.landings].reverse())
				splash(draw, { at, home, ratio: w, colour: l.colour, day: light, turn: l.turn }, null, Plunge.landed(l.t, end, l.size), H);
			if (falls.drop)
				splash(
					draw, { at, home, ratio: w, colour: Plunge.shade(falls.drop), day: light, turn: falls.drop.turn },
					Plunge.falling(falls.drop.t / falls.drop.fall, home, at, falls.drop.size), null, H
				);
		});
		return !Plunge.over(falls);
	} };
	/** It hangs from the pill, and lands where the hand was. */
	const drop = x => {
		if (calm()) return;
		const r = canvas.getBoundingClientRect(), p = pill.getBoundingClientRect(), mid = r.width / r.height / 2;
		home = [mid, (p.bottom - r.y - 6) / r.height]; at = [x ?? mid, 0.84];
		dip.speed = 220; motion.wake();
		falls = Plunge.press(falls, rgba(LOOKS[root.dataset.look].accents[root.dataset.accent].fill)); clock.add(it);
	};
	sea.addEventListener("pointerdown", e => {
		if (pill.contains(e.target)) return;
		const r = canvas.getBoundingClientRect();
		if (wide.goal) { open(false); return; }
		sound.play("splash", sea); drop((e.clientX - r.x) / r.height);
	});
	pill.addEventListener("click", () => open(!wide.goal));
	pill.addEventListener("keydown", e => {
		if (e.key === "Escape" && wide.goal) { e.preventDefault(); e.stopPropagation(); open(false); }
	});
	sea.append(pill); fill(el, sea); tick();
	const clocks = setInterval(tick, 5000);
	const seen = sighted(sea, () => { timer = setTimeout(drop, 500); });
	return () => { clearInterval(clocks); clearTimeout(timer); seen.disconnect(); clock.all.delete(it); clock.all.delete(motion); };
};

// ---------------------------------------------------------------- From part to part
// The sign that was pressed goes ahead and becomes the sign at the top of the next page (75-parts.css).
document.addEventListener("click", e => {
	const a = e.target.closest?.("#desk a[href]"), mark = a && (a.lang === "ja" ? a : $("[lang=ja]", a));
	if (!mark || a.pathname === location.pathname || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
	for (const x of $$(".crosses")) x.classList.remove("crosses");
	mark.classList.add("crosses"); root.classList.add("leaves");
	running.push(() => root.classList.remove("leaves"));
}, true);
