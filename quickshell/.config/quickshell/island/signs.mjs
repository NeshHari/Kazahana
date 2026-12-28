import { uri } from "./shelf.mjs";

// What stands in the bar, and where (Signs.qml, bar/Status.qml). An item is shown, tucked away behind the arrow, or
// off. The order is that of the row, from its inner end to its outer one. Programs in the tray are "tray:" and a name.

/** The status signs in the order they have without any choice, and the two at the other end, which keep theirs. */
export const ITEMS = ["bell", "keyboard", "quiet", "awake", "mic", "bluetooth", "weather", "link", "sound", "battery", "layout"];
export const ENDS = ["desk", "title"];
export const PLACES = ["shown", "tucked", "off"];
/** This many programs of the tray are shown; those after them tuck away by themselves. */
export const TRAYS = 3;
const MOST = 80;
// What goes first where there is no room for all; the tray goes before any of these.
const LEAST = ["awake", "keyboard", "bluetooth", "weather", "sound", "mic", "quiet", "link", "bell", "battery", "layout"];

export const isTray = id => typeof id === "string" && id.startsWith("tray:") && id.length > 5 && id.length < 200;
const orders = id => ITEMS.includes(id) || isTray(id);

/** The saved choice, with everything left out that makes no sense: it may have been edited by hand. */
export function read(saved) {
	const it = saved && typeof saved === "object" && !Array.isArray(saved) ? saved : {},
		own = x => x && typeof x === "object" && !Array.isArray(x) ? Object.entries(x) : [];
	const order = [...new Set((Array.isArray(it.order) ? it.order : []).filter(orders))].slice(0, MOST);
	const places = {}, names = {};
	for (const [id, p] of own(it.places).slice(0, 2 * MOST)) if ((orders(id) || ENDS.includes(id)) && PLACES.includes(p)) places[id] = p;
	for (const [id, n] of own(it.names).slice(0, 2 * MOST)) if (isTray(id) && typeof n === "string" && n) names[id] = n.slice(0, 80);
	return { order, places, names };
}

/** The whole row: the order that was chosen, and what is not in it where it would stand without a choice. `trays`: those that run. */
export function row(said, trays = []) {
	const all = [...said.order];
	for (const [i, id] of ITEMS.entries()) {
		if (all.includes(id)) continue;
		const before = ITEMS.slice(0, i).reverse().find(x => all.includes(x));
		const after = ITEMS.slice(i + 1).find(x => all.includes(x));
		all.splice(before ? all.indexOf(before) + 1 : after ? all.indexOf(after) : all.length, 0, id);
	}
	for (const id of [...trays, ...Object.keys(said.places)])
		if (isTray(id) && !all.includes(id)) all.splice(all.map(isTray).lastIndexOf(true) + 1, 0, id);
	return all;
}

/** Where it belongs. `trays`: the programs in the tray that run, in the order of the row. */
export function place(said, id, trays = []) {
	const chosen = said.places[id];
	if (chosen || !isTray(id)) return chosen ?? "shown";
	const free = Math.max(0, TRAYS - trays.filter(t => said.places[t] === "shown").length),
		at = trays.filter(t => !said.places[t]).indexOf(id);
	return at >= free ? "tucked" : "shown";
}

/** The choice with this item there, right before `next` in the row ("" is the end of it). Without `next` it keeps its spot. */
export function put(said, id, where, next, trays = []) {
	const places = Object.assign({}, said.places);
	if (PLACES.includes(where)) places[id] = where;
	if (next === undefined || !orders(id) || next === id) return { order: said.order, places, names: said.names };
	const order = row(said, trays).filter(x => x !== id), at = order.indexOf(next);
	order.splice(at < 0 ? order.length : at, 0, id);
	return { order, places, names: said.names };
}

const sum = (list, of) => list.reduce((all, x) => all + of(x), 0);

/**
 * What is seen of the row. `list`: { id, says, urgent, loose, tight } in the order of the row, the lengths with words
 * and without; `room`: how long the row may be; `open`: the length it may have opened, 0 while it is closed; `arrow`:
 * the length of the arrow; `beyond`: something is tucked away at the other end of the bar.
 * Returns { shown, hidden, arrow, brief, dense, below }: ids, whether the arrow is there, whether the shown go without words and
 * the hidden, and whether these hang in a row of their own.
 */
export function plan(said, list, { room = 9999, open = 0, arrow = 24, beyond = false, edge = 12 } = {}) {
	const there = list.filter(x => x.says && said.places[x.id] !== "off"), trays = there.map(x => x.id).filter(isTray);
	let shown = there.filter(x => x.urgent || place(said, x.id, trays) === "shown");
	const behind = () => shown.length < there.length || beyond ? arrow : 0;
	const brief = edge + behind() + sum(shown, x => x.loose) > room;
	// What was asked for by hand stays longest, but for what is urgent.
	const worth = x => (x.urgent ? 1000 : 0) + (said.places[x.id] === "shown" ? 100 : 0)
		+ (isTray(x.id) ? -1 - trays.indexOf(x.id) : LEAST.indexOf(x.id));
	while (brief && shown.length && edge + behind() + sum(shown, x => x.tight) > room) {
		const least = shown.reduce((a, b) => worth(b) < worth(a) ? b : a);
		shown = shown.filter(x => x !== least);
	}
	const hidden = there.filter(x => !shown.includes(x)), long = edge + behind() + sum(shown, x => brief ? x.tight : x.loose);
	const dense = open > 0 && long + sum(hidden, x => x.loose) > open;
	const below = dense && long + sum(hidden, x => x.tight) > open;
	return { shown: shown.map(x => x.id), hidden: hidden.map(x => x.id), arrow: behind() > 0, brief, dense: dense && !below, below };
}

/**
 * Which place in a row something is carried over. `lengths`: those of the others, from the end that stands still;
 * `near`: how far the nearer edge of what is carried is from that end. It has a place once it is half over the one there.
 */
export function slot(lengths, near) {
	let sum = 0, k = 0;
	for (const l of lengths) { if (near <= sum + l / 2) break; sum += l; k++; }
	return k;
}

/**
 * What it means to put `id` before number `n` of what is seen: `ids`, from the inner end to the outer, with "more" for the
 * arrow. Returns { where, next } for put().
 */
export function aim(ids, n, row, id) {
	const next = ids[n];
	if (next === undefined) return { where: "shown", next: "" };
	if (next !== "more") return { where: n < ids.indexOf("more") ? "tucked" : "shown", next };
	// Right before the arrow: after the last one that waits there. With the row closed none is seen, and it keeps its spot.
	const rest = row.filter(x => x !== id), last = ids[n - 1];
	return { where: "tucked", next: last === undefined ? undefined : rest[rest.indexOf(last) + 1] ?? "" };
}

/** What a program in the tray is known by. Many give themselves the same id, made up by their toolkit: then its title. */
export function key(id, title = "", tip = "") {
	const plain = s => String(s ?? "").replace(/\(.*?\)|\[.*?\]/g, " ").replace(/\s+/g, " ").trim(), known = plain(id);
	if (known && !/^(chrome_status_icon|tray|status.?icon|systray|electron|\W*\d+$)/i.test(known)) return "tray:" + known.slice(0, 80);
	return "tray:" + ((plain(title) || plain(tip).split(/ [-–—|:] /)[0]).replace(/\d+/g, "").trim() || known || "program").slice(0, 80);
}
/** The same for all that run: a second one of a program gets a number. */
export function keys(items) {
	const seen = {};
	return items.map(i => { const k = key(i.id, i.title, i.tip), n = seen[k] = (seen[k] ?? 0) + 1; return n > 1 ? k + " #" + n : k; });
}
/**
 * Where the icon of a program in the tray may be, best first, from what Quickshell gives: "image://icon/NAME", with
 * "?path=FOLDER" for one that brings its own. `known(NAME)`: the icon theme has it. Quickshell draws a loud square for
 * a name it does not find, so such a name is not asked for.
 */
export function icons(given, known) {
	const said = /^image:\/\/icon\/([^?]*)(?:\?path=([^]*))?/.exec(given ?? "");
	if (!said) return given ? [given] : [];
	const [, name, folder] = said, files = p => [p + ".svg", p + ".png", p].map(uri);
	if (name.startsWith("/")) return [uri(name)];
	return [...(known(name) ? ["image://icon/" + name] : []), ...(name && folder?.startsWith("/") ? files(folder + "/" + name) : [])];
}
/** How it is called in the list. */
export function called(key, title = "") {
	const words = (title || key.slice(5)).replace(/([-_ ](client|indicator|applet|tray|icon|status))+$/i, "").replace(/[-_\s]+/g, " ").trim()
		|| key.slice(5);
	return words.charAt(0).toUpperCase() + words.slice(1);
}
