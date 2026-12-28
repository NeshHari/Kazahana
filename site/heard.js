// What is heard on the site, and when: the desktop's rules (island/Sounds.qml), with its own order of what
// counts (sounds.mjs). Nothing is heard unless somebody has just pressed something or used a key.
globalThis.HEARS = ({ sound, heard, island, sign, memory }) => {
	const PRESSED = "button, a[href], [role=button], input[type=checkbox]", TURNED = "[role=switch], input[type=checkbox]";
	// Suikin's own page rings by itself, and the lock is silent.
	const SILENT = "[data-piece=jar], [data-piece=sounds], [data-piece=bird]", USES = ["Enter", " "],
		WAY = { ArrowUp: 1, ArrowRight: 1, ArrowDown: -1, ArrowLeft: -1 };
	const turns = new suikin.Turns(), now = () => performance.now(), at = e => {
		const it = e.target.closest?.(PRESSED);
		return it && !it.closest(SILENT) ? it : null;
	};
	let kind = "", from = null, by = 1, hand = -Infinity, held = null, last = "", was = { at: -Infinity, kind: "" };
	const says = () => {
		const is = kind, it = from; kind = ""; from = null;
		// A weaker one right after another is left out.
		if (!sound.on || !sound.volume || !held && now() - hand > 1000 || now() - was.at < 50 && Moments.stronger(was.kind, is) !== is)
			return;
		const step = is === "move" ? turns.take(by, now()) : is === "splash" || is === "burst" ? turns.row(is, now())
			: { name: is !== "space" ? is : by > 0 ? "next" : "previous" };
		if (!step) return;
		const r = it?.getBoundingClientRect();
		was = { at: now(), kind: is };
		// Three quarters of the volume on Suikin's page: as on the desktop, for a quiet room.
		suikin.play(
			heard.set, step.name,
			{
				volume: 0.75 * sound.volume, share: step.share, tired: step.tired,
				side: r?.width ? Moments.side(r.x + r.width / 2, innerWidth) : 0
			}
		);
		tell();
	};
	/** What happens in the same moment makes one sound, at the end of it. */
	const play = (it, where, way) => {
		if (!kind) setTimeout(says);
		kind = Moments.stronger(kind, it);
		from = where ?? from;
		by = way ?? by;
	};
	/** The first time ever, the island says how to turn it off. */
	const tell = () => {
		if (memory.get("heard")) return;
		memory.set("heard", 1);
		const flash = () => {
			if (island.view || island.s.tells.goal) setTimeout(flash, 1500);
			else island.flash(matchMedia("(hover: hover)").matches ? "Sound on, M mutes" : "Sound on, see Options", sign("sound"), 0, 0);
		};
		setTimeout(flash, 900);
	};
	const on = (name, does) => document.addEventListener(name, does, { capture: true, passive: true });
	on("pointerdown", e => { if (e.button) return; hand = now(); held = e.target; if (at(e)) play("press", at(e)); });
	on("pointerup", e => { hand = now(); if (at(e)?.contains(held)) play("release", at(e)); held = null; });
	on("pointercancel", () => { held = null; });
	// Where the keys are: a step through a list is heard if it led somewhere.
	const place = () => {
		const it = document.activeElement;
		return [it, it.getAttribute("aria-valuenow"), document.querySelector("#island [role=option][aria-selected=true]")];
	};
	on("keydown", ({ key, target }) => {
		hand = now(); last = key;
		const way = WAY[key], had = way && place();
		if (way && !target.closest(SILENT)) setTimeout(() => {
			const is = place();
			if (is.some((x, i) => x !== had[i])) play("move", is[0], way);
		});
	});
	on("click", e => {
		const it = at(e), turned = it?.closest(TURNED);
		if (it && !e.detail && USES.includes(last) && now() - hand < 300) play("press", it);
		// A box has turned already when its click is heard, a switch has not.
		if (turned)
			play(
				turned.hasAttribute("aria-disabled") ? "no" : (turned.checked ?? turned.getAttribute("aria-checked") !== "true") ? "on"
					: "off",
				turned
			);
	});
	return play;
};
