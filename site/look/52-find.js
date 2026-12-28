// Find: the search inside the island. What it searches is find.js, made by site/build.
Object.assign(island, {
	show_find() {
		this.field = make(
			"input",
			{
				type: "text", id: "query", placeholder: "Search pages and keys", autocomplete: "off", spellcheck: "false",
				role: "combobox", "aria-expanded": "true", "aria-controls": "found", "aria-label": "Search", oninput: () => this.search(),
				onkeydown: e => this.choose(e)
			}
		);
		this.list = make("ul", { id: "found", role: "listbox", "aria-label": "Results" });
		this.count = make("p", { class: "told", role: "status" });
		load("find.js").then(() => this.search());
		return make("div", { class: "find" }, make("div", { class: "field" }, sign("search"), this.field), this.list, this.count);
	},
	search() {
		if (!globalThis.FIND || !this.list) return;
		const { found, words } = finder.find(this.field.value);
		this.found = found;
		this.at = 0;
		this.list.replaceChildren(...this.found.map((x, i) => make(
			"li", { role: "option", id: "found-" + i, onmousemove: () => this.at !== i && this.mark_(i) },
			make("a", { href: x.u, tabindex: "-1" }, x.k ? make("span", { class: "keys" }, ...x.k.map(k => make("kbd", {}, k))) : null,
				make("b", {}, ...shown(x.t, words)), make("i", {}, x.p),
				make("span", { class: "say" }, ...shown(cut(x.s, words), words))))));
		this.count.textContent = words.length && !this.found.length ? "No results." : "";
		this.mark_(0); this.fit();
	},
	mark_(i) {
		this.at = i;
		for (const [n, li] of [...this.list.children].entries()) li.setAttribute("aria-selected", n === i);
		this.field.setAttribute("aria-activedescendant", this.found.length ? "found-" + i : "");
		if (i) this.list.children[i].scrollIntoView({ block: "nearest" }); else this.sheet.scrollTop = 0;
	},
	choose(e) {
		const n = this.found.length;
		if (!n) return;
		if (e.key === "ArrowDown") { e.preventDefault(); this.mark_((this.at + 1) % n); }
		else if (e.key === "ArrowUp") { e.preventDefault(); this.mark_((this.at + n - 1) % n); }
		else if (e.key === "Enter") { e.preventDefault(); $("a", this.list.children[this.at]).click(); }
	},
});
// ---------------------------------------------------------------- How it finds
/** As one writes it without thinking: small letters, Wi-Fi as wifi, and any other sign as a gap. */
const simple = text => text.toLowerCase().replace(/(?<=\p{L})-(?=\p{L})/gu, "").replace(/[^\p{L}\p{N}+]+/gu, " ");
const finder = {
	// Words of a question that say nothing about what is looked for.
	idle: new Set(
		"a an the i my me you your it its is are be am do does can could will to of in on at for with and or how what where when which why there this that get have want need please another some kazahana".split(" ")
	),
	/** Every entry once in simple letters, with a space before each word: made when first needed. */
	begin() {
		if (this.all) return;
		this.all = FIND.map(x => {
			const keys = (x.k ?? []).map(k => k.toLowerCase());
			return {
				x, title: " " + simple(x.t).trim() + " ", about: " " + simple(x.w ?? ""), page: " " + simple(x.p), text: " " + simple(x.s),
				keys: keys.length ? " " + keys.join(" ") + " " : ""
			};
		});
	},
	/** What fits best, at most nine, and the words by which it was found. */
	find(asked) {
		this.begin();
		const all = simple(asked).split(" ").filter(Boolean), said = all.filter(w => !this.idle.has(w)), whole = all.join(" ");
		if (!all.length) return { found: FIND.filter(x => x.first), words: [] };
		let words = (said.length ? said : all).map(stem), got = this.rank(words, whole);
		// Nothing has them all: perhaps one is written wrongly, perhaps one is too many.
		if (!got.length) { words = words.map(w => this.right(w)); got = this.rank(words, whole); }
		for (let least = words.length - 1; !got.length && least > 0; least--) got = this.rank(words, whole, least);
		return { found: got.map(r => r[1]), words };
	},
	/** The nine best that have at least so many of the words. */
	rank(words, whole, least = words.length) {
		const best = [];
		for (const e of this.all) {
			const n = points(e, words, whole, least);
			if (!n || (best.length === 9 && n <= best[8][0])) continue;
			let i = best.length;
			while (i && best[i - 1][0] < n) i--;
			best.splice(i, 0, [n, e.x]);
			if (best.length > 9) best.pop();
		}
		return best;
	},
	/** The word of this site that differs least from one that no entry has, if it is only a slip. */
	right(word) {
		if (word.length < 4 || this.all.some(e => has(e, word))) return word;
		this.known ??= new Set(this.all.flatMap(e => (e.title + e.about).split(" ")).filter(w => w.length > 3));
		const may = word.length > 7 ? 2 : 1;
		let best = word, least = may + 1;
		for (const w of this.known) {
			// Also against its beginning, as the word may not be finished.
			for (const k of w.length > word.length + 1 ? [w.slice(0, word.length), w.slice(0, word.length + 1)] : [w]) {
				if (Math.abs(k.length - word.length) > may) continue;
				const n = slips(word, k, least);
				if (n < least) { least = n; best = w; }
			}
		}
		return best;
	},
};
/** "wallpapers" finds a wallpaper, and "changing" a change. */
function stem(w) {
	if (w.length > 5 && w.endsWith("ing")) return w.slice(0, -3);
	if (w.length > 4 && w.endsWith("ies")) return w.slice(0, -3);
	return w.length > 3 && w.endsWith("s") && !/[su]s$/.test(w) ? w.slice(0, -1) : w;
}
const has = (e, w) => e.title.includes(w) || e.about.includes(w) || e.text.includes(w) || e.keys.includes(" " + w + " ");
function points(e, words, whole, least) {
	let sum = 0, met = 0, left = words.length;
	for (const w of words) {
		const at = " " + w;
		const n = e.title.includes(at + " ") ? 28 : e.title.includes(at) ? 24 : e.keys.includes(at + " ") ? 14
			: e.about.includes(at) ? 12 : w.length > 2 && e.title.includes(w) ? 10 : e.page.includes(at) ? 6 : e.text.includes(at) ? 4
			: w.length > 3 && e.text.includes(w) ? 2 : 0;
		left--;
		if (n) { sum += n; met++; } else if (met + left < least) return 0;
	}
	// A title that says little else is what was meant, and so are exactly these keys.
	if (words.some(w => e.title.includes(" " + w))) sum += 16 * Math.min(1, words.reduce((a, w) => a + w.length + 1, 0) / e.title.length);
	if (words.length > 1 && (e.title.includes(" " + whole) || e.text.includes(" " + whole))) sum += 12;
	if (e.title === " " + whole + " ") sum += 60;
	if (e.keys && e.x.k.length === words.length && words.every(w => e.keys.includes(" " + w + " "))) sum += 80;
	return sum + (e.x.top ? 5 : 0);
}
/** How many letters are wrong, missing, too many or the wrong way round; `most` ends it early. */
function slips(a, b, most) {
	let two = [], one = Array.from({ length: b.length + 1 }, (_, i) => i);
	for (let i = 1; i <= a.length; i++) {
		const now = [i]; let low = i;
		for (let k = 1; k <= b.length; k++) {
			const same = a[i - 1] === b[k - 1];
			now[k] = Math.min(one[k] + 1, now[k - 1] + 1, one[k - 1] + (same ? 0 : 1));
			if (!same && i > 1 && k > 1 && a[i - 1] === b[k - 2] && a[i - 2] === b[k - 1]) now[k] = Math.min(now[k], two[k - 2] + 1);
			low = Math.min(low, now[k]);
		}
		if (low >= most) return most;
		two = one; one = now;
	}
	return one[b.length];
}
const loose = words => new RegExp(
	`(${words.map(w => [...w].map(c => c.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join("-?")).join("|")})`, "i"
);
/** The part of a text where the first of the words is. */
function cut(text, words) {
	const at = words.length ? text.search(loose(words)) : -1;
	if (at < 60) return text.slice(0, 130);
	return "… " + text.slice(text.indexOf(" ", at - 40) + 1, at + 100);
}
function shown(text, words) {
	if (!words.length) return [text];
	return text.split(loose(words)).map((x, i) => i % 2 ? make("mark", {}, x) : x);
}
