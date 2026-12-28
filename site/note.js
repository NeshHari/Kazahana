// Utakata's page: a note whose numbers can be held and whose answers can be set, and notes that are found and linked. The
// sums are in sums.mjs, which site/build puts where module() stands. What it needs of the page comes from look/70-pieces.js.
globalThis.NOTE = ({ SETS, make, fill, foot, button, answer, wayOf, resized, clamp, calm, tells, $, $$ }) => {
module("Sums", "site/sums.mjs");
const pieces = {}, near = b => b.replace(/\u202f/g, " ");

pieces.sums = el => {
	const LINES = [
		"math", "rent: 900 EUR", "power: 65 EUR", "total / 3", "rent * 12", "132 EUR between 5 people",
		...(el.clientWidth < 620 ? [] : ["loan 200000 EUR at 4% over 30 years"])
	];
	const text = make(
		"textarea",
		{ rows: 8, spellcheck: "false", "aria-label": "A note that works out its lines", autocapitalize: "off", autocomplete: "off" }
	);
	text.value = LINES.join("\n");
	const under = make("div", { class: "under", "aria-hidden": "true" }), sheet = make("div", { class: "sheet_" }, under, text),
		side = make("div", { class: "answers" }), ends = make("p", { class: "sumline" }),
		told = make("p", { class: "told", role: "status" });
	let now = null, held = null, sets = null, was = [], marks = [];

	/** The digits of an answer. One that changes rolls: up when the answer grows. */
	const roll = (b, said, v) => {
		const before = b.dataset.said ?? "", up = v >= Number(b.dataset.v ?? v); b.dataset.said = said; b.dataset.v = v;
		if (before === said) return;
		const cells = [...said].map(c => make("i", {}, c)); $("span", b).replaceChildren(...cells);
		if (!before || calm()) return;
		// Counted from the end, so that one more digit in front moves none of the others.
		cells.forEach((c, i) => {
			if (before[before.length - said.length + i] !== said[i] && /\d/.test(said[i]))
				c.animate(
					[{ transform: `translateY(${up ? 0.7 : -0.7}em)`, opacity: 0 }, { transform: "none", opacity: 1 }],
					{ duration: 190, easing: "cubic-bezier(.2,.8,.3,1)" }
				);
		});
	};
	const work = () => {
		now = Sums.read(text.value);
		const lines = text.value.split("\n");
		while (side.children.length < lines.length) {
			const b = make("button", { type: "button", class: "answer" }, make("span"));
			b.addEventListener("click", () => set([...side.children].indexOf(b)));
			side.append(b);
		}
		while (side.children.length > lines.length) side.lastChild.remove();
		now.lines.forEach((l, i) => {
			const b = side.children[i], said = l?.shown ? Sums.said(l) : ""; b.disabled = !said; roll(b, said, l?.v ?? 0);
			if (said) b.setAttribute("aria-label", `${lines[i]}: ${near(said)}. Set another answer`); else b.removeAttribute("aria-label");
		});
		ends.textContent = now.foot ? "Sum " + Sums.said(now.foot) : ""; ends.hidden = !now.foot;
		// The numbers that can be held, drawn under the text.
		marks = [];
		under.replaceChildren(...lines.map((l, i) => {
			const row = make("div"); let at = 0;
			for (const [a, b] of now.lines[i] ? Sums.grips(l) : []) {
				const n = make("u", {}, l.slice(a, b));
				marks.push({ n, line: i, at: [a, b] });
				row.append(l.slice(at, a), n);
				at = b;
			}
			row.append(l.slice(at) || "\u200b"); return row;
		}));
		text.rows = Math.max(7, lines.length);
	};
	const follow = () => { under.style.transform = `translateX(${-text.scrollLeft}px)`; };
	const change = (value, keep) => { if (keep) was.push(keep); text.value = value; work(); follow(); };
	text.addEventListener("input", () => { was = []; work(); }); text.addEventListener("scroll", follow);

	// ---- A number that is held
	const PACE = 6, over = e => marks.find(({ n }) => {
		const r = n.getBoundingClientRect();
		return e.clientX > r.x - 5 && e.clientX < r.right + 5 && e.clientY > r.y && e.clientY < r.bottom;
	});
	const steps = far => Math.round((Math.abs(far) / PACE + (Math.abs(far) / 110) ** 3) * Math.sign(far));
	const drags = (it, begins, moves) => {
		let from = null;
		it.addEventListener("pointerdown", e => {
			if (e.button) return;
			const what = begins(e);
			if (what) from = { x: e.clientX, what, on: false };
		});
		it.addEventListener("pointermove", e => {
			if (!from) { if (it === text) text.style.cursor = over(e) ? "ew-resize" : ""; return; }
			const far = e.clientX - from.x;
			if (!from.on && Math.abs(far) > 4) { from.on = true; it.setPointerCapture(e.pointerId); }
			if (from.on) moves(from.what, steps(far));
		});
		const end = () => {
			if (from?.on) {
				held = null;
				$$(".held", el).forEach(x => x.classList.remove("held"));
				skip = true;
				setTimeout(() => { skip = false; });
				told.replaceChildren("Let go. ", make("kbd", {}, "Ctrl Z"), " brings the old number back");
			} from = null;
		};
		it.addEventListener("pointerup", end); it.addEventListener("pointercancel", end);
	};
	let skip = false;
	const hold = (before, line, at, number) => {
		change(Sums.put(before, line, at, number));
		if (!held) { held = true; was.push(before); }
		marks.find(m => m.line === line && m.at[0] === at[0])?.n.classList.add("held");
	};
	drags(text, e => {
		const m = over(e);
		return m && { m, text: text.value, number: m.n.textContent };
	}, ({ m, text: before, number }, n) => hold(before, m.line, m.at, Sums.moved(number, n)));
	// Otherwise the browser selects text while the number is dragged. A press alone puts the caret there, as always.
	text.addEventListener("mousemove", e => {
		if (held) { e.preventDefault(); getSelection()?.removeAllRanges(); text.selectionEnd = text.selectionStart; }
	});
	// An answer is dragged the same way, and the likeliest number behind it goes along.
	drags(side, e => {
		const line = [...side.children].indexOf(e.target.closest(".answer")), l = now.lines[line]; if (!l?.shown) return null;
		const by = Sums.step(l.v.toFixed(l.unit && l.v < 100 ? 1 : 0)), way = Sums.seek(text.value, line, l.v + by * 10)[0];
		return way && { line, v: l.v, by, way, text: text.value };
	}, ({ line, v, by, way, text: before }, n) => {
		const to = n ? Sums.seek(before, line, Math.max(0, v + by * n), by * 0.6, way)[0]?.to : way.from;
		if (to) { hold(before, way.line, way.at, to); side.children[line].classList.add("held"); }
	});

	// ---- An answer that is set
	const set = line => {
		if (skip || !now.lines[line]?.shown) return;
		sets?.leave();
		const b = side.children[line], unit = now.lines[line].unit,
			field = make(
				"input",
				{
					type: "text", inputmode: "decimal", class: "goal", "aria-label": "What the answer should be",
					value: near(Sums.said(now.lines[line]))
				}
			),
			list = make("div", { class: "choice", role: "listbox", "aria-label": "Which number changes" });
		let ways = [], at = 0;
		const wants = () => parseFloat(field.value.replace(/[^\d.,-]/g, "").replace(/,(?=\d{3})/g, "").replace(",", ".")),
			box = make(
				"div", { class: "sets" }, field, list,
				foot(SETS, { which: e => acts.which(e), take: () => acts.take(), leave: () => acts.leave() })
			);
		const show = () => {
			ways = field.value === field.defaultValue || Number.isNaN(wants()) ? [] : Sums.seek(text.value, line, wants()).slice(0, 3);
			at = clamp(at, 0, Math.max(0, ways.length - 1));
			list.replaceChildren(...ways.map((w, i) => make("button", { type: "button", role: "option", tabindex: "-1", "aria-selected": String(i === at), onclick: () => {
				at = i;
				acts.take();
			} }, make("span", {}, w.name || text.value.split("\n")[w.line]), " ", w.from, " → ", make("b", {}, w.to))));
			if (!ways.length)
				list.append(make("p", {}, field.value === field.defaultValue ? "Type what it should be" : "No single number leads there"));
		};
		const acts = {
			which: e => { at = clamp(at + wayOf(e)[1], 0, ways.length - 1); show(); },
			take: () => {
				const w = ways[at];
				if (!w) return;
				const before = text.value;
				acts.leave();
				change(Sums.put(before, w.line, w.at, w.to), before);
				marks.find(m => m.line === w.line && m.at[0] === w.at[0])?.n.classList.add("new");
				told.textContent = `${w.name || "The number"} is ${w.to}${unit ? " " + unit : ""} now, and every line follows`;
			},
			leave: () => { box.remove(); b.classList.remove("held"); sets = null; b.focus({ preventScroll: true }); },
		};
		sets = acts; b.classList.add("held"); box.style.top = b.offsetTop + b.offsetHeight + "px"; note.append(box);
		field.addEventListener("input", () => { at = 0; show(); }); field.addEventListener("keydown", e => answer(SETS, e, acts));
		box.addEventListener("focusout", e => { if (sets === acts && !box.contains(e.relatedTarget) && e.relatedTarget) acts.leave(); });
		show(); field.focus({ preventScroll: true }); field.select();
	};
	// Utakata's own keys. They are not on the list of the site's keys, as some desktops take them.
	text.addEventListener("keydown", e => {
		const line = text.value.slice(0, text.selectionStart).split("\n").length - 1,
			at = text.selectionStart - text.value.split("\n").slice(0, line).join("\n").length - (line ? 1 : 0);
		if (e.ctrlKey && e.altKey && e.key === "Enter") { e.preventDefault(); set(line); }
		else if (e.ctrlKey && e.altKey && /^Arrow(Up|Down)$/.test(e.key)) {
			const all = marks.filter(m => m.line === line), m = all.find(m => at >= m.at[0] && at <= m.at[1]) ?? all[0]; if (!m) return;
			e.preventDefault();
			const caret = text.selectionStart;
			change(
				Sums.put(text.value, m.line, m.at, Sums.moved(m.n.textContent, (e.key === "ArrowUp" ? 1 : -1) * (e.shiftKey ? 10 : 1))),
				text.value
			);
			text.selectionStart = text.selectionEnd = caret;
		} else if ((e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "z" && was.length) { e.preventDefault(); change(was.pop()); told.textContent = "As it was"; }
	});
	const note = make("div", { class: "scrap live" }, make("div", { class: "lines" }, sheet, side), ends);
	fill(el, note, told);
	work();
	const sized = resized(follow); sized.observe(note);
	return () => sized.disconnect();
};

pieces.notes = el => {
	const day = 864e5, today = Date.now(), monday = new Date(today).setHours(12, 0, 0, 0) - (new Date(today).getDay() + 6) % 7 * day,
		year = new Date(today).getFullYear(), month = new Date(today).getMonth();
	// "since March" goes back to the last one, so the photos are from a month after that.
	const NOTES = [
		{
			title: "Ferry to Naoshima", text: "9:12 from Uno, 300 JPY each\nBack at 17:00\nThe boat belongs to the [[Boat club]]",
			at: monday - 3 * day
		},
		{ title: "Boat club", text: "Fridays at 18:00\nAna has the key\nNext trip: [[Ferry to Naoshima]]", at: monday - 30 * day },
		{
			title: "Weekend", text: "- [x] buy film\n- [ ] book the ferry\n- [ ] give Ana the key back, see [[Boat club]]", at: today - 36e5
		},
		{
			title: "Harbour", text: "![](harbour.png)\nThe light was best at six", at: new Date(month > 3 ? year : year - 1, 3, 9).getTime()
		},
		{ title: "Rent", text: "math\nrent: 850 EUR\nrent * 12", at: new Date(2025, 5, 2).getTime() },
		{ title: "Tea", text: "timer 4 sencha\ntimer 3 hojicha", at: monday - 60 * day },
	];
	const field = make(
		"input",
		{
			type: "search", placeholder: "Search in all notes", "aria-label": "Search in all notes", spellcheck: "false",
			autocomplete: "off"
		}
	),
		list = make("div", { class: "found" }), page = make("div", { class: "leaf_" }), peek = make("div", { class: "peek", hidden: "" }),
		told = make("p", { class: "unseen", role: "status" });
	let open = NOTES[0], came = [];
	const when = at => {
		const d = Math.round((new Date(today).setHours(0, 0, 0, 0) - new Date(at).setHours(0, 0, 0, 0)) / day);
		return d <= 0 ? "Today" : d === 1 ? "Yesterday"
			: new Date(at).toLocaleDateString(
				"en-GB", { day: "numeric", month: "short", ...(new Date(at).getFullYear() === year ? {} : { year: "numeric" }) }
			);
	};
	const go = (n, back) => { if (!back && n !== open) came.push(open); open = n; peek.hidden = true; show(); tells(`Open: ${n.title}`); };
	/** A line of a note. Its links lead to the others, and show them while the pointer rests there. */
	const line = (l, live) => {
		const box = /^- \[(.)\] /.exec(l), p = make("p", box ? { class: box[1] === "x" ? "ticked" : "box" } : {}); if (box) l = l.slice(6);
		if (l.startsWith("![")) return make("p", { class: "photo" }, "a photo of the harbour");
		l.split(/(\[\[[^\]]+\]\])/).forEach(part => {
			const to = /^\[\[(.+)\]\]$/.exec(part), n = to && NOTES.find(x => x.title === to[1]);
			if (!n) { p.append(part); return; }
			if (!live) { p.append(n.title); return; }
			const b = make("button", { type: "button", class: "leads" }, n.title); b.onclick = () => go(n);
			const look = () => {
				peek.replaceChildren(make("b", {}, n.title), ...n.text.split("\n").map(x => line(x)));
				peek.hidden = false;
				const r = b.getBoundingClientRect(), q = page.getBoundingClientRect();
				peek.style.left = clamp(r.x - q.x, 8, Math.max(8, q.width - peek.offsetWidth - 8)) + "px";
				peek.style.top = r.bottom - q.y + 6 + "px";
			};
			b.onpointerenter = e => { if (e.pointerType !== "touch") look(); };
			b.onfocus = () => { if (b.matches(":focus-visible")) look(); };
			b.onpointerleave = b.onblur = () => { peek.hidden = true; };
			p.append(b);
		});
		return p;
	};
	const show = () => {
		const hits = Sums.find(NOTES, field.value);
		list.replaceChildren(
			...hits.map(
				n => make(
					"button", { type: "button", "aria-pressed": String(n === open), onclick: () => go(n) }, make("b", {}, n.title),
					make("small", {}, when(n.at))
				)
			)
		);
		if (!hits.length) list.append(make("p", {}, "No note has all of that"));
		const links = NOTES.filter(n => n !== open && n.text.includes(`[[${open.title}]]`));
		page.replaceChildren(
			make("h4", {}, open.title), ...open.text.split("\n").map(l => line(l, true)),
			make(
				"div", { class: "row" }, ...(links.length ? [make("small", {}, "Linked from " + links.map(n => n.title).join(", "))] : []),
				...(came.length ? [button("Back", () => go(came.pop(), true), { "aria-label": `Back to ${came.at(-1).title}` })] : [])
			),
			peek
		);
	};
	const ask = q => {
		field.value = q;
		const hits = Sums.find(NOTES, q);
		if (hits[0]) { open = hits[0]; came = []; }
		show();
		told.textContent = `${hits.length} of ${NOTES.length} notes`;
	};
	field.addEventListener("input", () => { show(); told.textContent = `${list.querySelectorAll("button").length} notes`; });
	field.addEventListener("keydown", e => {
		if (e.key === "Enter") { e.preventDefault(); const n = Sums.find(NOTES, field.value)[0]; if (n) go(n); }
	});
	fill(
		el,
		make(
			"div", { class: "row tries" },
			...["ferry last week", "last week fery", "todo", "photos since March", "rent 2025"].map(q => button(q, () => ask(q))),
			button("All", () => ask(""))
		),
		make("div", { class: "notes_ live" }, make("div", { class: "seeks" }, field, list), page), told
	);
	show();
};
return pieces;
};
