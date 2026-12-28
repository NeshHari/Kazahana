// From page to page in one movement, like going to the next workspace. The next page is fetched and
// put in the place of this one, so the wallpaper and the island stay. Where that cannot be done
// (a page opened as a file, no script) the links are ordinary links.
const travel = {
	kept: new Map(), number: 0, path: location.pathname,
	begin() {
		if (!location.protocol.startsWith("http")) return;
		history.scrollRestoration = "manual";
		history.replaceState({ n: 0, y: scrollY }, "");
		document.addEventListener("click", e => {
			const a = e.target.closest?.("a[href]");
			if (
				!a || e.defaultPrevented || e.button || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || a.target
				|| a.hasAttribute("download")
			) return;
			const to = new URL(a.href);
			if (
				to.origin !== location.origin || !/(\/|\.html)$/.test(to.pathname)
				|| to.pathname.replace(/[^/]*$/, "") !== location.pathname.replace(/[^/]*$/, "")
			) return;
			e.preventDefault();
			this.go(to, true);
		});
		// What the hand is over is probably next.
		document.addEventListener("pointerover", e => {
			const a = e.target.closest?.("a[href$='.html'], a[href*='.html#']");
			if (a && new URL(a.href).origin === location.origin) this.fetch(new URL(a.href));
		}, { passive: true });
		addEventListener("popstate", e => this.go(new URL(location.href), false, e.state));
		let t;
		addEventListener("scroll", () => {
			clearTimeout(t);
			t = setTimeout(() => history.replaceState({ ...history.state, y: scrollY }, ""), 120);
		}, { passive: true });
	},
	fetch(url) {
		const key = url.pathname;
		if (!this.kept.has(key)) this.kept.set(key, fetch(key).then(r => { if (!r.ok) throw new Error(r.status); return r.text(); }).catch(e => {
			this.kept.delete(key);
			throw e;
		}));
		const it = this.kept.get(key); it.catch(() => {});
		return it;
	},
	async go(url, push, state) {
		const same = url.pathname.replace(/index\.html$/, "") === this.path.replace(/index\.html$/, "");
		island.close(false);
		if (same) {
			if (push) history.pushState({ n: ++this.number, y: 0 }, "", url);
			this.land(url, state, true); return;
		}
		const mine = this.turn = (this.turn ?? 0) + 1;
		let page;
		try {
			page = new DOMParser().parseFromString(await this.fetch(url), "text/html");
			if (!$("#desk", page)) throw new Error("not a page of this site");
			await Promise.all($$("script.own", page).map(s => load(s.getAttribute("src"))));
		}
		catch { location.href = url; return; }
		if (mine !== this.turn) return;
		const from = $("#desk"), to = $("#desk", page), way = Math.sign(to.dataset.order - from.dataset.order) || 1;
		if (push) history.pushState({ n: ++this.number, y: 0 }, "", url);
		this.path = url.pathname;
		const swap = () => {
			stopAll();
			from.replaceWith(document.adoptNode(to));
			document.title = page.title;
			$("#island .where").replaceWith(document.adoptNode($("#island .where", page)));
			island.follow();
			$("#foot").replaceWith(document.adoptNode($("#foot", page)));
			settle(to, !!(state?.y || url.hash));
			this.land(url, state, false);
		};
		wall.react("workspace", way); sound.play("space", null, way);
		if (calm() || !document.startViewTransition || look.busy) { swap(); }
		else {
			// The old picture stays where it was, however far the page had been scrolled.
			const was = from.getBoundingClientRect().top;
			root.style.setProperty("--way", way);
			root.classList.add("goes");
			const done = document.startViewTransition(() => {
				swap();
				root.style.setProperty("--from", was - to.getBoundingClientRect().top + "px");
			});
			done.finished.catch(() => {}).finally(() => { if (mine === this.turn) root.classList.remove("goes"); });
			done.ready.catch(() => {});
		}
		$("#said").textContent = $("h1", to).textContent;
	},
	/** To the place in the page: a heading, where one was before, or the top. */
	land(url, state, same) {
		const at = url.hash && document.getElementById(decodeURIComponent(url.hash.slice(1)));
		if (state?.y != null) scrollTo({ top: state.y, behavior: "instant" });
		else if (at) {
			acts.place(at).scrollIntoView({ behavior: same && !calm() ? "smooth" : "instant" });
			at.setAttribute("tabindex", "-1");
			at.focus({ preventScroll: true });
			this.lit(at);
		}
		else { scrollTo({ top: 0, behavior: same && !calm() ? "smooth" : "instant" }); if (!same) $("h1").focus({ preventScroll: true }); }
	},
	lit(at) { for (const x of $$(".lit")) x.classList.remove("lit"); (at.closest("tr, .key, dt") ?? at).classList.add("lit"); },
};

/** What a page needs once it is there. */
function settle(desk, down) {
	start(desk, down);
	acts.begin(desk);
	star.begin(desk);
	for (const pre of $$("pre", desk)) if (!pre.closest(".plain")) copyable(pre);
	const links = $$(".toc a", desk);
	if (links.length) {
		const of = new Map(links.map(a => [a.hash.slice(1), a])),
			heads = [...of.keys()].map(id => document.getElementById(id)).filter(Boolean);
		const mark = () => {
			const y = innerHeight * 0.3; let at = heads[0];
			for (const h of heads) if (h.getBoundingClientRect().top < y) at = h;
			if (scrollY + innerHeight > document.body.scrollHeight - 40) at = heads.at(-1);
			for (const [id, a] of of) a.toggleAttribute("aria-current", id === at.id);
		};
		let waits = false;
		const onscroll = () => { if (!waits) { waits = true; requestAnimationFrame(() => { waits = false; mark(); }); } };
		addEventListener("scroll", onscroll, { passive: true }); running.push(() => removeEventListener("scroll", onscroll));
		mark();
	}
	const list = $(".pages > div", desk), mine = $("[aria-current]", list);
	// Its whole group is seen, from the heading on, if there is room.
	if (mine && mine.offsetTop > list.clientHeight - 80)
		list.scrollTop = Math.max(mine.closest("ul").previousElementSibling.offsetTop - 16, mine.offsetTop - list.clientHeight + 80);
}
function copyable(pre) {
	const b = make("button", { type: "button", class: "copy", "aria-label": "Copy", onclick: async () => {
		try {
			await navigator.clipboard.writeText($("code", pre).textContent.trimEnd());
		} catch {
			const r = document.createRange();
			r.selectNodeContents($("code", pre));
			getSelection().removeAllRanges();
			getSelection().addRange(r);
			$("#said").textContent = "Could not copy. The text is selected instead";
			return;
		}
		b.classList.add("done"); b.replaceChildren(sign("check")); $("#said").textContent = "Copied";
		setTimeout(() => { b.classList.remove("done"); b.replaceChildren(sign("copy")); }, 1400);
	} }, sign("copy"));
	pre.append(b);
}
