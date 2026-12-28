// The page Modules: a field that looks while one types, and two rows of choices. The list itself is in the page, so that it
// is there without this file too; here its rows are only hidden, or lifted out into the order in which they fit.
globalThis.MODULES = ({ MODS_, choices, fill, foot, answer, wayOf, writes, memory, tells, make, $, $$ }) => {
module("Sift", "site/sift.mjs");
return el => {
	const desk = el.closest("#desk"), lists = $$("ul.mods", desk), rows = lists.flatMap(l => $$("li", l)), home = new Map(rows.map(r => [r, r.parentNode]));
	const all = Sift.ready(rows.map(r => ({ name: r.id, about: $("span:not(a span, b span)", r).textContent, note: $("p", r)?.textContent })));
	const sections = $$("section[data-of]", desk), of = r => home.get(r).closest("section").dataset.of, stateOf = r => /^(part|config|text)$/.test(r.dataset.s) ? "other" : r.dataset.s;
	const wants = { of: "", s: "" }, hits = make("ul", { class: "mods hits", hidden: "" });
	const field = make("input", {
		type: "search", "aria-label": "Search the modules", placeholder: "Tabbed, scratchpad, or the imports of your config",
		autocomplete: "off", spellcheck: "false", autocapitalize: "off", enterkeyhint: "search"
	});
	const told = make("p", { class: "told", role: "status" });
	const seen = () => rows.filter(r => r.offsetParent && !r.hidden), stop = r => $("a, b", r);
	let lifted = [];

	const show = () => {
		const got = Sift.find(all, field.value), fits = r => (!wants.of || of(r) === wants.of) && (!wants.s || stateOf(r) === wants.s);
		// Back to where they were, before others are taken out.
		for (const l of new Set(lifted.map(r => home.get(r)))) l.append(...rows.filter(r => home.get(r) === l));
		lifted = got ? got.found.map(i => rows[i]) : [];
		for (const r of rows) r.hidden = !fits(r);
		hits.hidden = !got; hits.append(...lifted);
		for (const s of sections) s.hidden = !!got || !$("li:not([hidden])", s);
		if (!got) for (const l of lists) {
			const none = !$("li:not([hidden])", l);
			l.hidden = none;
			if (l.previousElementSibling?.localName === "h3") l.previousElementSibling.hidden = none;
		}
		const n = (got ? lifted : rows).filter(r => !r.hidden).length;
		told.textContent = got?.gone.length ? `${n} found. Not in the list: ${got.gone.join(", ")}`
			: got?.imports ? `${n} of your imports, and what to expect of each`
			: got && !n && lifted.length ? `Nothing here, but ${lifted.length} without the choices above`
			: n ? `${n} ${n === 1 ? "module" : "modules"}` : "No module has that.";
		const first = seen()[0];
		for (const r of rows) stop(r).tabIndex = r === first ? 0 : -1;
	};
	const to = r => {
		if (!r) return;
		for (const x of rows) stop(x).tabIndex = x === r ? 0 : -1;
		stop(r).focus({ preventScroll: true }); r.scrollIntoView({ block: "nearest" });
	};
	const step = (e, by) => { const now = seen(), i = now.indexOf(e.target.closest("li")); to(now[Math.max(0, Math.min(now.length - 1, i + by))]); };
	const acts = {
		ask() { field.focus({ preventScroll: true }); el.scrollIntoView({ block: "nearest" }); field.select(); },
		walk(e) {
			if (e.target === field) { if (wayOf(e)[1] < 0) return false; to(seen()[0]); return; }
			if (wayOf(e)[1] < 0 && e.target.closest("li") === seen()[0]) { acts.ask(); return; }
			step(e, wayOf(e)[1]);
		},
		leap: e => e.target === field ? false : step(e, e.key === "PageDown" ? 10 : -10),
		// In the field it goes to the first one found. There it opens what has the focus, which may be the link to a recipe.
		open(e) {
			if (e.target === field) { if (!seen().length) return false; to(seen()[0]); return; }
			const a = e.target.closest("a[href]") ?? $("a[href]", e.target.closest("li"));
			if (!a) return false;
			a.click();
		},
		clear(e) {
			if (e.target !== field) { acts.ask(); return; }
			if (!field.value && !wants.of && !wants.s) return false;
			reset(); tells("All modules");
		},
	};
	const pick = (name, what, given) => choices(name, given, "", v => { wants[what] = v; show(); });
	const packages = pick("Package", "of", [["", "All"], ...sections.map(s => [s.dataset.of, s.dataset.of === "core" ? "xmonad" : s.dataset.of])]);
	const has = new Set(rows.map(stateOf));
	const states = pick("State", "s", [["", "Any state"], ["works", "Works"], ["differs", "Differs"], ["nothing", "Does nothing"], ["not-built", "Not built"], ["other", "Others"]].filter(([v]) => !v || has.has(v)));
	const reset = () => { field.value = ""; wants.of = wants.s = ""; packages.set(""); states.set(""); show(); };

	field.addEventListener("input", show);
	// An input makes one word of two lines.
	field.addEventListener("paste", e => {
		const text = e.clipboardData?.getData("text") ?? "";
		if (!text.includes("\n")) return;
		e.preventDefault(); field.setRangeText(text.replace(/\s+/g, " "), field.selectionStart, field.selectionEnd, "end"); show();
	});
	const ASK = MODS_.filter(l => l.act === "ask"), LIST = MODS_.filter(l => l.act !== "ask");
	// In the field a letter is a letter.
	const inList = e => { if (e.target === field ? !/^.$/.test(e.key) : e.target.closest?.(".mods")) answer(LIST, e, acts); };
	// A link to a module that is hidden at the moment brings all of them back first.
	const bring = at => { if (at && desk.contains(at) && !at.offsetParent) reset(); };
	const lead = e => {
		const a = e.target.closest?.("a[href^='#']");
		if (a) bring(document.getElementById(decodeURIComponent(a.hash.slice(1))));
	};
	const anywhere = e => { if (!e.defaultPrevented && !writes(e.target) && memory.get("plain") !== "off") answer(ASK, e, acts); };
	desk.addEventListener("keydown", inList); desk.addEventListener("click", lead, true); document.addEventListener("keydown", anywhere);
	sections[0].before(hits);
	fill(el, field, make("div", { class: "sifts" }, packages, states), told); el.after(foot(MODS_, acts));
	show();
	// So does an address, whether it was typed or is the way back.
	const back = () => bring(document.getElementById(decodeURIComponent(location.hash.slice(1))));
	addEventListener("popstate", back, true);
	return () => { document.removeEventListener("keydown", anywhere); removeEventListener("popstate", back, true); };
};
};
