import Quickshell.Io
import QtQuick

// ISLAND_LETTERS=1: goes through everything the bar's window shows and tells which words cannot be
// read whole: shortened although there is room, cut off at an edge, lying on other words, or covered.
// tests/check/w-letters opens every panel and asks. Nothing here runs until it is called.
//   qs ipc -c island call letters faults; … said
IpcHandler {
	id: root
	target: "letters"

	// Everything drawn, back to front: { kind, item, box, ink, held, rolls, edge }. `box` is the whole item and `ink` what is
	// written in it, both on the screen; `held` is what clips it, and `edge` the ground it lies on.
	function drawn(): var {
		const out = [], whole = window.contentItem;
		const cross = (a, b) => {
			const x = Math.max(a.x, b.x), y = Math.max(a.y, b.y);
			return Qt.rect(
				x, y, Math.max(0, Math.min(a.x + a.width, b.x + b.width) - x), Math.max(0, Math.min(a.y + a.height, b.y + b.height) - y)
			);
		};
		const walk = (it, held, rolls, seen, edge) => {
			if (!it.visible || (seen *= it.opacity) < 0.05) return;
			// The hands of a clock pass over its numbers.
			const zero = it.mapToItem(whole, 0, 0), along = it.mapToItem(whole, 100, 0),
				turned = Math.min(Math.abs(along.x - zero.x), Math.abs(along.y - zero.y)) > 0.5;
			const box = it.mapToItem(whole, 0, 0, it.width, it.height),
				writes = it.contentWidth !== undefined && it.font !== undefined && it.text !== undefined;
			const solid = it.border?.width !== undefined && it.radius !== undefined && it.color !== undefined,
				picture = it.sourceSize !== undefined || it.fragmentShader !== undefined;
			const below = [...it.children].map((c, i) => ({ c, i })).sort((a, b) => a.c.z - b.c.z || a.i - b.i).map(e => e.c);
			const inner = it.clip ? cross(held, box) : held, roll = rolls || it.contentY !== undefined && it.contentHeight > it.height + 1;
			const ground = solid && it.width > 40 && it.height > 16 && (it.color.a > 0.02 || it.border.color.a > 0.02) || it === panel ? box
				: edge;
			for (const c of below) if (c.z < 0) walk(c, inner, roll, seen, ground);
			if (writes && String(it.text).trim()) {
				const w = it.contentWidth, h = it.contentHeight, across = it.horizontalAlignment, down = it.verticalAlignment;
				const x = across === Text.AlignHCenter ? (it.width - w) / 2 : across === Text.AlignRight ? it.width - w
					: it.leftPadding ?? 0;
				const y = down === Text.AlignVCenter ? (it.height - h) / 2 : down === Text.AlignBottom ? it.height - h : it.topPadding ?? 0;
				out.push({
					kind: it.truncated === undefined ? "field" : /symbol/i.test(it.font.family) ? "symbol" : "words", item: it, box,
					ink: it.mapToItem(whole, x, y, w, h), held, rolls, edge, seen
				});
			} else if ((solid && !it.gradient && (it.color.a * seen > 0.12 || it.border.width && it.border.color.a * seen > 0.12)
				|| picture)
				&& box.width > 4 && box.height > 4) out.push({
				kind: solid && !turned && it.color.a * seen > 0.85 ? "lid" : "shape", item: it, box, ink: box, held, rolls, edge, seen
			});
			for (const c of below) if (c.z >= 0) walk(c, inner, roll, seen, ground);
		};
		walk(whole, Qt.rect(0, 0, whole.width, whole.height), false, 1, Qt.rect(0, 0, whole.width, whole.height));
		return out.filter(d => { const s = cross(d.ink, d.held); return s.width > 1 && s.height > 1; });
	}
	function inside(a: Item, b: Item): bool { for (let x = a; x; x = x.parent) if (x === b) return true; return false; }

	function faults(): string {
		const all = drawn(), out = [];
		const round = r => [r.x, r.y, r.width, r.height].map(Math.round);
		const tell = (fault, d, more) => out.push({ fault, text: String(d.item.text).slice(0, 80), more, at: round(d.box) });
		// How far two lie on each other, across and down; of a line of words only the height of its small letters counts.
		const slim = d => d.kind === "words" || d.kind === "field"
			? {
				x: d.ink.x, y: d.ink.y + d.ink.height * 0.25 / (d.item.lineCount ?? 1), width: d.ink.width,
				height: d.ink.height * (1 - 0.5 / (d.item.lineCount ?? 1))
			}
			: d.ink;
		const over = (a, b) => [
			Math.min(a.x + a.width, b.x + b.width) - Math.max(a.x, b.x), Math.min(a.y + a.height, b.y + b.height) - Math.max(a.y, b.y)
		];
		// The panel, less its rim.
		const face = ground.mapToItem(window.contentItem, 0, 0, ground.width, ground.height),
			plate = Qt.rect(face.x + 3, face.y + 3, face.width - 6, face.height - 6);
		all.forEach((d, i) => {
			if (d.kind !== "words" && d.kind !== "field") return;
			const k = d.box.width / Math.max(1, d.item.width), me = slim(d);
			if (d.item.truncated && d.item.lineCount <= 1 && d.item.elide !== Text.ElideNone) {
				// The nearest thing in the same line, on either side, or the edge of what it lies on.
				let right = Math.min(d.edge.x + d.edge.width, d.held.x + d.held.width) - 10 * k,
					left = Math.max(d.edge.x, d.held.x) + 10 * k;
				for (const o of all) {
					if (o === d || inside(d.item, o.item) || inside(o.item, d.item) || over(me, slim(o))[1] < 2) continue;
					if (o.box.x <= d.box.x + 1 && o.box.x + o.box.width >= d.box.x + d.box.width - 1) continue;
					// What is centred keeps its whole place, as in a grid.
					const its = o.item.horizontalAlignment === Text.AlignHCenter ? o.box : o.ink;
					if (its.x >= d.box.x + d.box.width - 1) right = Math.min(right, its.x - 8 * k);
					else if (its.x + its.width <= d.box.x + 1) left = Math.max(left, its.x + its.width + 8 * k);
				}
				const free = Math.max(
					right - d.box.x - d.box.width, d.item.horizontalAlignment === Text.AlignLeft ? 0 : d.box.x - left
				) / k;
				if (free > 24) tell("shortened", d, Math.round(free) + " px beside it are free");
			}
			if (
				d.item.truncated && d.item.wrapMode !== Text.NoWrap && d.item.lineCount < d.item.maximumLineCount
				&& d.item.maximumLineCount < 100
			) tell("shortened", d, "it may have " + d.item.maximumLineCount + " lines and has " + d.item.lineCount);
			const s = over(d.ink, d.held), aside = d.ink.width - s[0], tall = d.ink.height - s[1];
			if (d.kind === "words" && aside > 1.5) tell("cut off at the side", d, Math.round(aside / k) + " px");
			if (!d.rolls && tall > d.ink.height / d.item.lineCount * 0.2) tell("cut off above or below", d, Math.round(tall / k) + " px");
			if (d.rolls && tall > d.ink.height * 0.5) return;
			// Nothing holds the words of a panel back at its edge: they would stand on its rim, or beyond it.
			if (open && inside(d.item, panel)) {
				const into = over(d.ink, plate), out = Math.max(d.ink.width - into[0], d.ink.height - into[1]);
				if (!d.rolls && out > 1.5) tell("reaches over the edge of the panel", d, Math.round(out / k) + " px");
			}
			// What lies wholly under something else was put away on purpose, as a title is under a field; so is the bar under an
			// open panel, and a word under the same word in another colour.
			const hides = o => o.kind === "lid" && !inside(o.item, d.item) && o.box.x <= d.ink.x + 1
				&& o.box.y <= d.ink.y + d.ink.height * 0.25 && o.box.x + o.box.width >= d.ink.x + d.ink.width - 1
				&& o.box.y + o.box.height >= d.ink.y + d.ink.height * 0.75;
			if (
				all.some(
					(o, n) => n > i
					&& (
						hides(o)
						|| o.kind === "words" && o.item.text === d.item.text
							&& Math.abs(o.box.x - d.box.x) + Math.abs(o.box.y - d.box.y) < 2
					)
				)
			) return;
			all.forEach((o, n) => {
				if (n <= i || o.kind === "shape" || open && inside(d.item, panel) !== inside(o.item, panel)) return;
				if (o.kind === "lid" && (inside(o.item, d.item) || Math.min(o.box.width, o.box.height) < 8)) return;
				const on = over(me, slim(o));
				if (on[0] > 2 * k && on[1] > 2 * k)
					tell(
						o.kind === "lid" ? "covered" : "lies on other words", d,
						o.kind === "lid" ? round(o.box).join(" ") : String(o.item.text).slice(0, 80)
					);
			});
		});
		return JSON.stringify(out);
	}
	// Every word on the screen, one string to a line, and which of them are shortened.
	function said(): string {
		return drawn().filter(d => d.kind === "words").map(
			d => (d.item.truncated ? "… " : "  ") + String(d.item.text).replace(/\n/g, " / ")
		).join("\n");
	}

	required property var window
	// The island, and whether a panel is open in it.
	required property Item panel
	// The ground of the open panel, as large as it is seen.
	required property Item ground
	required property bool open
}
