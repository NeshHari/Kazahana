// The star on GitHub. Enaga asks for it once, and never again whatever the answer was. It comes at a
// good moment: somebody has just played with something on the page and rests, or is at the end of the
// page. It never comes in the first seconds, while a hand is busy, or into the film on the first page.
// In the foot of every page there is a quiet link for all others.
const star = {
	/** When this visit began. It is kept in the browser until the tab is closed, and goes nowhere. */
	since() {
		const now = Date.now();
		try { return Number(sessionStorage.kazahanaSince ??= now); } catch { return this.first ??= now; }
	},
	/** Shown, it may come a second time if it was hardly seen; then no more. */
	came(seen) { this.had = seen || this.had ? "asked" : "once"; memory.set("star", this.had); },
	begin(desk) {
		const since = this.since();
		this.had ??= memory.get("star");
		if (this.had === "asked") return;
		let timer, leave, over = false, played = null, ends = false, y = 0;
		// Its card must not lie over what was played with: then it waits until that is out of the way.
		const free = () => {
			const r = played.getBoundingClientRect();
			return r.right < innerWidth - 310 || r.bottom < innerHeight * 0.45;
		};
		const good = () => Date.now() - since > 20000 && (ends || played && free()) && !island.view && !document.hidden
			&& !document.activeElement?.matches("input, textarea");
		const comes = () => {
			if (leave || over || !good()) return;
			load("star.js").then(() => {
				if (leave || over || !good()) return;
				y = scrollY; this.came();
				leave = STAR({
					Enaga, Spring, clock, make, sign, calm, hear, resized, tells, address: ADDRESS, asked: () => this.came(true)
				});
			}, () => {});
		};
		const rests = ms => {
			clearTimeout(timer);
			if (!leave && (ends || played)) timer = setTimeout(comes, Math.max(ms, 20100 - (Date.now() - since)));
		};
		const plays = e => {
			const piece = e.target.closest?.("[data-piece]");
			if (piece && desk.dataset.page !== "index") played = piece;
			rests(2200);
		};
		// Who reads on is left alone.
		const rolls = () => { if (leave) { if (Math.abs(scrollY - y) > innerHeight * 0.6) leave(); } else rests(ends ? 900 : 2200); };
		const eye = new IntersectionObserver(([s]) => { ends = s.isIntersecting; rests(900); });
		eye.observe($("#foot"));
		const on = ["pointerdown", "pointerup", "keydown"];
		for (const e of on) desk.addEventListener(e, plays);
		addEventListener("scroll", rolls, { passive: true });
		running.push(() => { over = true; clearTimeout(timer); eye.disconnect(); removeEventListener("scroll", rolls); leave?.(); });
	},
};
