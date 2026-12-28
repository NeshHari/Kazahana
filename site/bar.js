// The bar, for Onogoro's page: the clock with its leaf of a calendar, and signs that can be carried, tucked away and brought
// out. Where each goes is worked out by the desktop's own signs.mjs, which site/build puts where module() stands. What it needs
// of the page comes from the piece in look/70-pieces.js.
globalThis.BAR = (el, { Water, Spring, BAR_KEYS, clock, make, fill, foot, button, choices, answer, wayOf, resized, tells, clamp, calm }) => {
module("Shelf", "quickshell/.config/quickshell/island/shelf.mjs");
module("Signs", "quickshell/.config/quickshell/island/signs.mjs");
const GAP = 8, EDGE = 6, ARROW = 26, svg = d => {
	const s = document.createElementNS("http://www.w3.org/2000/svg", "svg");
	s.setAttribute("class", "icon");
	s.setAttribute("viewBox", "0 0 24 24");
	s.setAttribute("aria-hidden", "true");
	s.innerHTML = d;
	return s;
};
const ALL = {
	"tray:mail": ["Mail", '<rect x="3.500" y="5.500" width="17" height="13" rx="3"/><path d="m4.500 8 7.500 5.500L19.500 8"/>'],
	"tray:chat": [
		"Chat",
		'<path d="M12 4.500c4.700 0 8.500 3 8.500 7s-3.800 7-8.500 7c-1.200 0-2.300-.2-3.300-.5L4.500 19.500l1-3.200a6.500 6.500 0 0 1-2-4.800c0-4 3.800-7 8.500-7z"/>'
	],
	"tray:vpn": ["VPN", '<path d="M12 3.500 19 6v5.500c0 4.500-3 7.500-7 9-4-1.500-7-4.500-7-9V6z"/><path d="m9 12 2.200 2.200L15 10"/>'],
	"tray:sync": [
		"Sync", '<path d="M5 10.500A7.200 7.200 0 0 1 18 8M19 13.500A7.200 7.200 0 0 1 6 16M18.500 4v4.200h-4.200M5.500 20v-4.200h4.200"/>'
	],
	"tray:notes": ["Notes", '<rect x="5" y="3.500" width="14" height="17" rx="3"/><path d="M8.500 8.500h7M8.500 12h7M8.500 15.500h4"/>'],
	weather: [
		"Weather",
		'<path d="M7.500 18.500a4 4 0 0 1-.4-8 5.300 5.300 0 0 1 10.200 1.300 3.400 3.400 0 0 1-.6 6.700z"/><path d="M15 5.500a3.500 3.500 0 0 1 4.500 4.300"/>',
		"12°"
	],
	link: ["Network", '<path d="M3.500 9.500a12.500 12.500 0 0 1 17 0M6.500 13a8 8 0 0 1 11 0M9.500 16.300a3.700 3.700 0 0 1 5 0"/>'],
	sound: ["Volume", '<path d="M4 9.500v5h3.500L12 19V5L7.500 9.500zM15.500 9a4.200 4.200 0 0 1 0 6M18 6.500a7.700 7.700 0 0 1 0 11"/>'],
	battery: [
		"Battery",
		'<rect x="2.500" y="7.500" width="16" height="9" rx="2.800"/><path d="M21.500 10.500v3"/><path class="full" d="M6 12h6"/>', "64%"
	],
	layout: [
		"Layout",
		'<rect x="3.500" y="5" width="8" height="14" rx="2.200"/><rect x="14" y="5" width="6.500" height="6" rx="2"/><rect x="14" y="13" width="6.500" height="6" rx="2"/>'
	],
};
const trays = Object.keys(ALL).filter(Signs.isTray), rest = Object.keys(ALL).filter(id => !Signs.isTray(id));
let said = Signs.read({ order: [...trays, ...rest] }), open = false, upright = false, narrow = false, low = false, held = null, at = "",
	W = 1, H = 1, T = 34, plan = null;

// ---- The clock
const field = make("div", { class: "screen live" }), hours = make("span"), minutes = make("span"),
	was = make("span", { class: "leaf", "aria-hidden": "true" }), now = make("span", { class: "leaf" });
const moment = make(
	"div", { class: "moment" }, make("b", {}, hours, make("i", { "aria-hidden": "true" }, ":"), minutes),
	make("span", { class: "dates" }, now, was)
),
	turn = new Spring(1, "calm", 0.004);
let ahead = 0;
const day = n => {
	const d = new Date();
	d.setDate(d.getDate() + n);
	const f = o => d.toLocaleDateString("en-GB", o);
	return [f({ weekday: "short" }), f({ day: "numeric" }), f({ month: "short" })];
};
const leaf = (it, n) => {
	const [a, b, c] = day(n);
	it.replaceChildren(make("span", {}, a), " ", make("strong", {}, b), " ", make("span", {}, c));
};
const tick = () => {
	const d = new Date(), two = n => String(n).padStart(2, "0");
	hours.textContent = two(d.getHours());
	minutes.textContent = two(d.getMinutes());
	leaf(now, ahead);
};
// Held at its upper edge until it is out of the way, as in Moment.qml.
const turned = () => {
	const p = clamp(turn.value, 0, 1);
	was.style.visibility = p < 1 ? "" : "hidden";
	was.style.opacity = Math.min(1, (1 - p) * 3);
	was.style.transform = `perspective(20rem) rotateX(${-p * 100}deg)`;
};

// ---- The signs
const pill = make("div", { class: "ends" }), second = make("div", { class: "ends" }),
	arrow = make("button", { type: "button", class: "sign_ arrow", "aria-expanded": "false" }, svg('<path d="m14 7-5 5 5 5"/>'));
const signs = Object.entries(ALL).map(([id, [name, d, words]]) => {
	const text = words ? make("span", {}, words) : null,
		b = make("button", { type: "button", class: "sign_", "aria-label": name, "data-id": id }, svg(d), ...(text ? [text] : []));
	return {
		id, name, b, text, along: new Spring(0, "flow", 0.2), across: new Spring(0, "flow", 0.2), there: new Spring(1, "flow", 0.01),
		loose: 28, tight: 27
	};
});
const more = {
	id: "more", b: arrow, along: new Spring(0, "flow", 0.2), across: new Spring(0, "flow", 0.2), there: new Spring(0, "flow", 0.01)
};
const long = new Spring(0, "flow", 0.2), under = new Spring(0, "flow", 0.2), of = id => signs.find(s => s.id === id),
	told = make("p", { class: "told", role: "status" });
// With its words, which one that stands there briefly does not show.
const measure = () => {
	for (const s of signs) {
		s.b.classList.remove("brief");
		s.tight = 27;
		s.loose = s.text ? (upright ? 27 + 14 : 27 + s.text.offsetWidth + 6) : 28;
	}
};
/** Where each has to go. All is counted from the outer end of the bar: right, or below. */
const place = jump => {
	const whole = upright ? H : W, middle = upright ? moment.offsetHeight : moment.offsetWidth, room = (whole - middle) / 2 - GAP - 10,
		list = Signs.row(said, trays).map(of).filter(Boolean).map(
			s => ({ id: s.id, says: true, loose: s.loose, tight: s.tight, urgent: s.id === "battery" && low })
		);
	plan = Signs.plan(said, list, { room, open: open ? room : 0, arrow: ARROW, edge: 2 * EDGE });
	if (!plan.arrow) open = false;
	const size = (s, tight) => tight ? s.tight : s.loose, put = (s, along, across, there) => {
		s.along.goal = along;
		s.across.goal = across;
		s.there.goal = there;
		s.b.inert = !there;
		s.b.tabIndex = there ? 0 : -1;
	};
	let end = GAP + EDGE;
	for (const id of [...plan.shown].reverse()) {
		const s = of(id);
		put(s, end, 0, 1);
		end += size(s, plan.brief);
		s.b.classList.toggle("brief", plan.brief);
	}
	put(more, end, 0, plan.arrow ? 1 : 0); if (plan.arrow) end += ARROW;
	const hang = plan.below; let last = hang ? GAP + EDGE : end;
	for (const id of [...plan.hidden].reverse()) {
		const s = of(id);
		put(s, open ? last : more.along.goal, open && hang ? T + 6 : 0, open ? 1 : 0);
		if (open) last += size(s, hang || plan.dense);
		s.b.classList.toggle("brief", hang || plan.dense);
	}
	if (open && !hang) end = last;
	long.goal = end - GAP + EDGE; under.goal = open && hang ? last - GAP + EDGE : 0;
	arrow.setAttribute("aria-expanded", open);
	arrow.setAttribute("aria-label", open ? "Tuck them away" : `Bring out what is tucked away: ${plan.hidden.length}`);
	if (jump || calm()) {
		for (const s of [...signs, more]) for (const x of [s.along, s.across, s.there]) x.jump();
		long.jump();
		under.jump();
		show();
	} else clock.add(run);
};
const show = () => {
	const set = (b, along, across, there) => {
		b.style.transform = upright ? `translate(${across}px, ${H - along - b.offsetHeight}px)`
			: `translate(${W - along - b.offsetWidth}px, ${across}px)`;
		b.style.opacity = clamp(there * 1.6 - 0.6, 0, 1);
		b.style.visibility = there < 0.02 ? "hidden" : "";
	};
	for (const s of [...signs, more]) if (s !== held?.s) set(s.b, s.along.value, GAP + s.across.value, s.there.value);
	for (const [box, l, across] of [[pill, long.value, 0], [second, under.value, T + 6]]) {
		box.style[upright ? "height" : "width"] = l + "px";
		box.style[upright ? "width" : "height"] = "";
		box.style.opacity = l > 20 ? 1 : 0;
		box.style.transform = upright ? `translate(${GAP + across}px, ${H - GAP - l}px)` : `translate(${W - GAP - l}px, ${GAP + across}px)`;
	}
	arrow.firstChild.style.rotate = (upright ? 90 : 0) + (open ? 180 : 0) + "deg";
	turned();
};
const run = { advance(dt) {
	let on = turn.advance(dt);
	for (const s of [...signs, more]) for (const x of [s.along, s.across, s.there]) on = x.advance(dt) || on;
	on = long.advance(dt) || on;
	on = under.advance(dt) || on;
	show();
	return on;
} };
const says = text => { told.textContent = text; };
const toggle = (to = !open) => {
	if (to && !plan.arrow) return false;
	open = to;
	place();
	says(open ? "Drag one out of there and it stays in the bar" : "");
};

// ---- Carried by the pointer
const seen = () => {
	const ids = [...(open ? plan.hidden : []), ...(plan.arrow ? ["more"] : []), ...plan.shown];
	return ids.filter(id => id !== held.s.id);
};
const carry = e => {
	const r = field.getBoundingClientRect(), x = e.clientX - r.x - held.dx, y = e.clientY - r.y - held.dy, b = held.s.b;
	b.style.transform = `translate(${x}px, ${y}px)`;
	const size = upright ? b.offsetHeight : b.offsetWidth, near = (upright ? H - y : W - x) - size - GAP - EDGE,
		over = (upright ? x : y) - GAP > T / 2 + 3 && open && plan.below;
	const ids = over ? plan.hidden.filter(id => id !== held.s.id) : seen().filter(id => !plan.below || !open || !plan.hidden.includes(id)),
		lengths = [...ids].reverse().map(id => id === "more" ? ARROW : plan.brief || over ? of(id).tight : of(id).loose);
	const n = ids.length - Signs.slot(lengths, near), row = Signs.row(held.was, trays);
	const aim = over ? { where: "tucked", next: ids[n] ?? "" } : Signs.aim(ids, n, row, held.s.id);
	// Onto the arrow itself: tucked away, wherever in the row that is.
	said = Signs.put(held.was, held.s.id, aim.where, aim.next, trays); held.where = aim.where;
	arrow.classList.toggle("lit", aim.where === "tucked" && !open); place();
};
const drop = keep => {
	const { s, was: before, where } = held; if (!keep) said = before;
	const r = field.getBoundingClientRect(), b = s.b.getBoundingClientRect();
	s.along.value = upright ? r.bottom - b.bottom : r.right - b.right;
	s.across.value = (upright ? b.x - r.x : b.y - r.y) - GAP;
	s.b.classList.remove("held");
	arrow.classList.remove("lit");
	held = null;
	place();
	if (keep) says(where === "tucked" ? `${s.name} waits behind the arrow` : `${s.name} stands there from now on`);
};
let press = null;
field.addEventListener("pointerdown", e => {
	const s = of(e.target.closest(".sign_")?.dataset.id);
	if (!s || e.button) return;
	const b = s.b.getBoundingClientRect();
	press = { s, x: e.clientX, y: e.clientY, dx: e.clientX - b.x, dy: e.clientY - b.y };
	s.b.setPointerCapture(e.pointerId);
});
field.addEventListener("pointermove", e => {
	if (press && !held && Math.hypot(e.clientX - press.x, e.clientY - press.y) > 7) {
		held = { ...press, was: said, where: "" };
		held.s.b.classList.add("held");
	}
	if (held) carry(e);
});
for (const end of ["pointerup", "pointercancel"]) field.addEventListener(end, () => {
	press = null;
	if (held) { drop(end === "pointerup"); skip = true; setTimeout(() => { skip = false; }); }
});
let skip = false;
field.addEventListener("click", e => {
	if (skip) return;
	const b = e.target.closest(".sign_"); if (b === arrow) { toggle(); return; }
	const s = of(b?.dataset.id);
	if (s) says(Signs.isTray(s.id) ? `${s.name}: a click goes to the program` : `${s.name}: a click opens its widget`);
});
const acts = {
	step: e => {
		const on = [...field.querySelectorAll(".sign_:not([inert])")].sort((a, b) => {
			const p = a.getBoundingClientRect(), q = b.getBoundingClientRect();
			return upright ? p.y - q.y : p.x - q.x;
		}), k = on.indexOf(document.activeElement), [x, y] = wayOf(e);
		on[clamp(k + (x || y), 0, on.length - 1)]?.focus();
	},
	move: e => {
		const s = of(document.activeElement?.dataset?.id), [x, y] = wayOf(e); if (!s) return false;
		const ids = [...(open ? plan.hidden : []), "more", ...plan.shown], k = ids.indexOf(s.id) + (x || y);
		if (k < 0 || k >= ids.length) return;
		const others = ids.filter(id => id !== s.id), aim = Signs.aim(others, k, Signs.row(said, trays), s.id);
		said = Signs.put(said, s.id, aim.where, aim.next, trays);
		if (aim.where === "tucked" && !open) open = true;
		place();
		s.b.focus();
		tells(aim.where === "tucked" ? `${s.name}, tucked away` : `${s.name}, in the bar`);
	},
	back: () => { if (held) { press = null; drop(false); return; } if (!open) return false; toggle(false); arrow.focus(); },
};
field.addEventListener("keydown", e => answer(BAR_KEYS, e, acts));

const edge = choices("Edge of the screen", [["top", "Top"], ["left", "Left"]], "top", v => { left = v === "left"; stand(); });
let left = false;
const stand = () => {
	narrow = el.clientWidth < 620; edge.hidden = narrow;
	const now_ = narrow || left, other = now_ !== upright; upright = now_; field.classList.toggle("left", upright);
	W = field.clientWidth;
	H = field.clientHeight;
	T = pill.offsetWidth && upright ? pill.offsetWidth : 34;
	measure();
	place(other || !plan);
};
const battery = button("Run the battery down", () => {
	low = !low;
	const s = of("battery");
	s.text.textContent = low ? "9%" : "64%";
	s.b.classList.toggle("low", low);
	battery.textContent = low ? "Charge it" : "Run the battery down";
	measure();
	place();
	says(low ? "A low battery comes out by itself, wherever you put it" : "");
});
field.append(pill, second, moment, ...signs.map(s => s.b), arrow);
fill(el, edge, field, make("div", { class: "row" }, button("Midnight", () => {
	leaf(was, ahead++); leaf(now, ahead); turn.value = turn.speed = 0; if (calm()) turn.jump(1); turned(); clock.add(run);
}), battery, button("As at first", () => {
	said = Signs.read({ order: [...trays, ...rest] });
	open = false;
	ahead = 0;
	tick();
	place();
	says("");
})), foot(BAR_KEYS, acts), told);
tick(); turned();
const sized = resized(stand); sized.observe(el); const ticks = setInterval(tick, 5000); document.fonts?.ready.then(stand);
says("Drag a sign to another place, or onto the arrow");
return () => { sized.disconnect(); clearInterval(ticks); clock.all.delete(run); };
};
