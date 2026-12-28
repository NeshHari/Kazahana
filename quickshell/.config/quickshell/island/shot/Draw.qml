import QtQuick
import Quickshell.Io
import qs
import qs.parts
import "marks.mjs" as Marks

// Drawing on a screenshot: the marks, the pointer and the keys, undo, and writing the finished
// picture. `part` is given from outside; crop() asks for another part, done() to close.
//
// The marks are values (marks.mjs), shown by Sheet.qml; the tools are listed in Kit.qml. The
// grips and snap lines are in Over.qml, the row of tools in Tools.qml.
Item {
	id: root
	property string file
	// Screen pixels per unit here.
	property real dense: 1
	property rect part
	// The part has been chosen, and the pointer and the keys come here.
	property bool drawing: false
	readonly property bool ready: sheet.ready
	readonly property size dots: sheet.dots
	// A drag is under way.
	readonly property bool busy: hand.pressed && hand.does !== ""
	// Choose another part; the marks stay.
	signal crop()
	// Close, and throw the marks away.
	signal done()
	function dot(v: real): real { return Math.round(v * dense) / dense; }

	// --- The marks.
	property var marks: []
	// What the finished picture is laid on: { style, room }.
	property var ground: ({ style: "none", room: 48 })
	// The id of the chosen mark, 0 for none, and of the one chosen last.
	property int chosen: 0
	property int last: 0
	readonly property int active: marks.findIndex(m => m.id === chosen)
	readonly property var current: marks[active] ?? null
	// The item that draws it.
	property Mark item: null
	// The grip that the arrow keys move, "" for all of it.
	property string grip: ""
	// Just made: until it is put down, everything done to it is one undo step.
	property bool fresh: false
	readonly property bool writing: current?.kind === "text"
	readonly property var numbers: Marks.numbers(marks)
	// Escape was pressed once; a second press throws the marks away.
	property bool asking: false
	onMarksChanged: { asking = false; item = sheet.item(chosen); }
	onChosenChanged: { asking = false; grip = ""; if (chosen) last = chosen; item = sheet.item(chosen); }

	// --- The tool, as it was last time.
	readonly property var kept: Memory.data.shot ?? ({})
	property string tool: Kit.of(kept.tool ?? "arrow").by === "hand" ? "arrow" : Kit.of(kept.tool ?? "arrow").kind
	// The tool to go back to from one that makes no marks.
	property string before: "arrow"
	property var styles: kept.styles ?? ({})
	property int ink: Math.max(0, Math.min(5, kept.ink ?? 0))
	property int size: Marks.sized(kept.size ?? 4, 0)
	// A colour picked from the picture. It is the seventh.
	property string mine: ""
	function keep() {
		Memory.put(
			"shot",
			{
				tool: Kit.of(tool).by === "hand" ? before : tool, styles: styles, ink: Math.min(5, ink), size: size,
				ground: { style: ground.style === "none" ? kept.ground?.style ?? "theme" : ground.style, room: ground.room }
			}
		);
	}
	readonly property var about: Kit.of(current?.kind ?? tool)
	function styleOf(kind: string): string {
		const all = Kit.of(kind).styles;
		return all ? (all.some(s => s[0] === styles[kind]) ? styles[kind] : all[0][0]) : "";
	}
	readonly property string style: about.kind === "ground" ? ground.style : current?.style ?? styleOf(tool)
	// The accent, then red, yellow, green, blue and the text colour. If one of them is the accent, mauve takes its place.
	readonly property var inks: [
		Theme.goal, ...["red", "yellow", "green", "blue", "mauve"].map(n => Theme.hue(n)).filter(c => !Qt.colorEqual(c, Theme.goal)).slice(0, 4), Theme.text
	]
	readonly property var pots: mine ? [...inks, mine] : inks
	readonly property int inked: current ? (typeof current.ink === "number" ? current.ink : current.ink === mine ? 6 : -1)
		: mine && ink === 6 ? 6 : Math.min(5, ink)

	// A message in the bottom line, for three seconds.
	property string said: ""
	property bool wrong: false
	function say(what: string, bad: bool) { said = what; wrong = bad ?? false; if (bad) Sounds.play("no"); hush.restart(); }
	Timer { id: hush; interval: 3000; onTriggered: root.said = "" }

	// --- Undo and redo.
	property var past: []
	property var undone: []
	property string tag: ""
	function remember(what: string) {
		const steps = Marks.step(past, { marks: marks, ground: ground }, what, tag);
		if (steps !== past) { past = steps; undone = []; }
		tag = what;
	}
	function be(to: var) { past = to.past; undone = to.undone; ground = to.now.ground; marks = to.now.marks; }
	function go(way: var) {
		const had = fresh ? 0 : chosen;
		settle();
		const to = way({ marks: marks, ground: ground }, past, undone);
		if (!to) { say(way === Marks.back ? "Nothing to undo." : "Nothing to redo.", true); return; }
		be(to);
		if (marks.some(m => m.id === had)) chosen = had;
	}
	function undo() { go(Marks.back); }
	function redo() { go(Marks.forth); }

	// --- Changing a mark.
	function change(what: var, why: string) {
		if (!current || !what) return;
		// Only choosing another colour, style or size does not count as using it.
		if (!["style", "ink", "size"].includes(why)) offered = false;
		remember(fresh ? "new " + chosen : why ? why + " " + chosen : "");
		marks = Marks.changed(marks, chosen, what);
	}
	// The shader has room for eight spotlights.
	function full(kind: string): bool {
		if (kind !== "light" || marks.filter(m => m.kind === kind).length < 8) return false;
		say("Eight spotlights are the most.", true);
		return true;
	}
	function add(kind: string, at: var): bool {
		settle();
		if (full(kind)) return false;
		const id = Marks.fresh(marks);
		remember("new " + id);
		marks = [
			...marks,
			Object.assign(
				{
					id: id, kind: kind, style: styleOf(kind), x: 0, y: 0, w: 0, h: 0, turn: 0, ink: ink === 6 ? mine : Math.min(5, ink),
					size: size, text: ""
				},
				at
			)
		];
		chosen = id; fresh = true;
		return true;
	}
	// The pointer has moved over the picture since the arrow keys were last used.
	property bool pointed: false
	// A tool was chosen by key while the pointer was in use, and nothing was made with it yet.
	property bool waits: false
	// A tool chosen by key puts a mark in the middle of the part, to be moved by key. If it is never
	// touched, it goes again as soon as something is drawn or another tool is chosen. With the pointer
	// in use the mark would only flash up before the drag, so there it waits for the first arrow key.
	property bool offered: false
	function unoffer() { if (offered) drop(); offered = false; }
	function start(kind: string) {
		unoffer();
		tool = kind; keep();
		const by = Kit.of(kind).by;
		if (by === "path") { settle(); return; }
		const m = Marks.middle(part, by === "point" && kind !== "text" ? "point" : "box");
		if (kind === "marker") m.y += m.h / 2;
		if (!add(kind, { x: dot(m.x), y: dot(m.y) })) return;
		if (by !== "point") change(whole(item.drawn(Qt.point(m.x, m.y), Qt.point(m.x + m.w, m.y + (kind === "marker" ? 0 : m.h)), false)));
		offered = true;
	}
	// Rounded to whole pixels.
	function whole(what: var): var {
		const out = Object.assign({}, what);
		for (const k of ["x", "y", "w", "h"]) if (out[k] !== undefined) out[k] = dot(out[k]);
		return out;
	}
	// Puts the mark down. An empty text or a drag too short to be meant is dropped.
	function settle() {
		if (current && item?.nothing) { if (fresh) drop(); else { remember(""); marks = Marks.without(marks, chosen); } }
		chosen = 0; fresh = false; tag = ""; offered = waits = false;
	}
	function drop() {
		offered = false;
		if (!current) return;
		if (fresh) {
			const to = Marks.back({ marks: marks, ground: ground }, past, undone);
			chosen = 0;
			fresh = false;
			tag = "";
			be({ now: to.now, past: to.past, undone: undone });
			return;
		}
		remember("");
		const id = chosen; chosen = 0;
		marks = Marks.without(marks, id);
	}
	function choose(id: int) { settle(); chosen = id; }
	function another() {
		if (!current || full(current.kind)) return;
		const m = current;
		settle();
		const id = Marks.fresh(marks);
		remember("");
		marks = [...marks, Object.assign({}, m, { id: id, x: m.x + 14, y: m.y + 14 })];
		chosen = id;
	}
	function lift(by: int) {
		if (!current) return;
		const to = Marks.lifted(marks, chosen, by, Kit.layer);
		if (to === marks) { say(by > 0 ? "Already in front of all others." : "Already behind all others.", true); return; }
		remember(fresh ? "new " + chosen : ""); marks = to;
	}
	function turn(by: real) {
		if (!current) return;
		if (item.turns) { change({ turn: ((current.turn ?? 0) + by + 540) % 360 - 180 }, "turn"); return; }
		if (current.kind !== "arrow" && current.kind !== "ruler") { say("This one cannot be turned.", true); return; }
		const c = { x: current.x + current.w / 2, y: current.y + current.h / 2 }, a = Marks.turned(current, c, by),
			b = current.bend ? Marks.turned(current.bend, { x: 0, y: 0 }, by) : null;
		change({ x: a.x, y: a.y, w: 2 * (c.x - a.x), h: 2 * (c.y - a.y), bend: b }, "turn");
	}
	function pick(i: int) {
		if (i >= pots.length) return;
		ink = i; keep();
		change({ ink: i === 6 ? mine : i }, "ink");
	}
	function grow(by: int) {
		if (tool === "ground") { lay({ room: Math.max(16, Math.min(160, ground.room + by * 8)) }); return; }
		size = Marks.sized(current?.size ?? size, by); keep();
		change({ size: size }, "size");
	}
	function restyle(style: string) {
		if (about.kind === "ground") { lay({ style: style }); return; }
		const kind = about.kind;
		styles = Object.assign({}, styles, { [kind]: style }); keep();
		if (current) {
			change({ style: style }, "style");
			if (kind === "lens") change({ at: Marks.beside(Marks.box(current), Number(style), part) }, "style");
		}
	}
	function nextStyle() {
		const all = about.styles;
		if (all) restyle(all[(all.findIndex(s => s[0] === style) + 1) % all.length][0]);
	}
	function lay(what: var) { remember("ground"); ground = Object.assign({}, ground, what); keep(); }
	function take(kind: string) {
		unoffer(); settle();
		if (kind === tool) return;
		if (Kit.of(kind).by === "hand") {
			if (Kit.of(tool).by !== "hand") before = tool;
			tool = kind;
			// Show a ground at once, the one used last.
			if (kind === "ground" && ground.style === "none") lay({ style: kept.ground?.style ?? "theme", room: kept.ground?.room ?? 48 });
		} else { tool = kind; keep(); }
	}
	// Leaves a tool that makes no marks.
	function leave() { if (Kit.of(tool).by === "hand") { tool = before; tag = ""; } }
	function recrop() { settle(); leave(); crop(); }
	// Escape. False when there is nothing here to step back from.
	function back(): bool {
		if (current) { if (fresh) drop(); else if (grip) grip = ""; else settle(); }
		else if (Kit.of(tool).by === "hand") leave();
		else if (!marks.length) return false;
		else if (asking) done();
		else asking = true;
		return true;
	}

	// --- Where things are.
	// From the sheet's coordinates to the mark's own, and back.
	function into(m: Mark, p: point): point {
		const q = Marks.turned(p, { x: m.x + m.width / 2, y: m.y + m.height / 2 }, -m.rotation);
		return Qt.point(q.x - m.x, q.y - m.y);
	}
	function outOf(m: Mark, x: real, y: real): point {
		const q = Marks.turned({ x: m.x + x, y: m.y + y }, { x: m.x + m.width / 2, y: m.y + m.height / 2 }, m.rotation);
		return Qt.point(q.x, q.y);
	}
	// The grip that turns the mark.
	readonly property var knob: item?.turns ? { name: "turn", x: item.width / 2, y: -30 } : null
	readonly property var grips: item ? [...item.grips, ...(knob ? [knob] : [])] : []
	function gripAt(p: point): string {
		if (!item) return "";
		let best = "", least = 13;
		for (const g of grips) {
			const q = outOf(item, g.x, g.y), far = Math.hypot(q.x - p.x, q.y - p.y);
			if (far < least) { least = far; best = g.name; }
		}
		return best;
	}
	// The topmost mark at a point, and which part of it.
	function at(p: point): var {
		let best = null;
		for (let i = 0; i < marks.length; i++) {
			const m = sheet.item(marks[i].id), how = m ? m.hits(into(m, p)) : "", high = Kit.layer(marks[i]) * 1000 + i;
			if (how && (!best || high > best.high)) best = { id: marks[i].id, how: how, high: high };
		}
		return best;
	}
	function pull(name: string, to: point, even: bool): var {
		if (name !== "turn") return whole(item.pull(name, to, even));
		return { turn: Marks.angle({ x: item.x + item.width / 2, y: item.y + item.height / 2 }, to, even) };
	}

	// --- What a mark snaps to: edges Watari found in the picture, the other marks, the part.
	property var edges: ({})
	property var lines: []
	// The snap lines to show: { x } or { y }.
	property var guides: []
	// Hidden parts are left out of the search as well. The marker stops where a line of text ends,
	// so it could give away how long a hidden word is. Until Watari has searched again, everything
	// near a hidden part is ignored.
	readonly property string hidden: marks.filter(m => m.kind === "hide" && m.id !== chosen).map(m => {
		const b = Marks.box(m);
		return [
			Math.floor((b.x - 2) * dense), Math.floor((b.y - 2) * dense), Math.ceil((b.w + 4) * dense) + 1, Math.ceil((b.h + 4) * dense) + 1
		].join(",");
	}).join(";")
	onHiddenChanged: {
		const now = Marks.beyond(
			{ lines: lines, across: edges.across ?? [], down: edges.down ?? [] },
			hidden.split(";").filter(h => h).map(h => h.split(",").map(v => v / dense))
		);
		lines = now.lines; edges = { across: now.across, down: now.down };
		looker.running = false;
		Qt.callLater(look);
	}
	readonly property bool looks: drawing && ready && file !== ""
	onLooksChanged: look()
	function look() {
		if (!looks || looker.running) return;
		looker.of = hidden;
		looker.command = ["nice", "watari", "picture", "see", file, dense, ...(hidden ? [hidden] : [])];
		looker.running = true;
	}
	Process {
		id: looker
		property string of
		stdout: StdioCollector {
			onStreamFinished: {
				let s;
				if (looker.of !== root.hidden) return;
				try { s = JSON.parse(text); } catch (e) { return; }
				const u = l => l.map(v => v / root.dense);
				root.lines = s.lines.map(u);
				root.edges = { across: s.across.map(u), down: s.down.map(u) };
			}
		}
		onExited: if (of !== root.hidden) Qt.callLater(root.look)
	}
	function targets(b: var, but: int): var {
		return Marks.targets(b, edges, marks.filter(m => m.id !== but && m.kind !== "pen" && m.kind !== "marker").map(m => {
			const i = sheet.item(m.id);
			return { x: i.box.x, y: i.box.y, w: i.box.width, h: i.box.height };
		}), part);
	}
	function snapped(p: point, free: bool): point {
		guides = [];
		if (free) return p;
		const t = targets({ x: p.x, y: p.y, w: 0, h: 0 }, chosen), x = Marks.nearest([p.x], t.xs, 6), y = Marks.nearest([p.y], t.ys, 6);
		guides = [...(x ? [{ x: x.at }] : []), ...(y ? [{ y: y.at }] : [])];
		return Qt.point(p.x + (x?.by ?? 0), p.y + (y?.by ?? 0));
	}
	function slid(b: rect, by: point, free: bool): point {
		guides = [];
		if (free) return by;
		const x0 = b.x + by.x, y0 = b.y + by.y, t = targets({ x: x0, y: y0, w: b.width, h: b.height }, chosen);
		const x = Marks.nearest([x0, x0 + b.width / 2, x0 + b.width], t.xs, 5),
			y = Marks.nearest([y0, y0 + b.height / 2, y0 + b.height], t.ys, 5);
		guides = [...(x ? [{ x: x.at }] : []), ...(y ? [{ y: y.at }] : [])];
		return Qt.point(by.x + (x?.by ?? 0), by.y + (y?.by ?? 0));
	}

	// --- The keys.
	// False for a key that does nothing here.
	function key(e: var): bool {
		const ctrl = e.modifiers & Qt.ControlModifier, shift = e.modifiers & Qt.ShiftModifier, alt = e.modifiers & Qt.AltModifier;
		const way = ({ [Qt.Key_Left]: [-1, 0], [Qt.Key_Right]: [1, 0], [Qt.Key_Up]: [0, -1], [Qt.Key_Down]: [0, 1] })[e.key];
		const enter = e.key === Qt.Key_Return || e.key === Qt.Key_Enter, step = ctrl ? 1 / dense : 10;
		const mark = current, digit = e.key - Qt.Key_1;
		if (way) pointed = false;
		if (ctrl && e.key === Qt.Key_C) finish("copy");
		else if (ctrl && e.key === Qt.Key_S) finish("save");
		else if (ctrl && e.key === Qt.Key_Z) { if (shift) redo(); else undo(); }
		else if (ctrl && e.key === Qt.Key_Y) redo();
		else if (ctrl && e.key === Qt.Key_V && writing) paste.running = true;
		else if (ctrl && e.key === Qt.Key_D) another();
		else if (ctrl && digit >= 0 && digit < 7) pick(digit);
		else if (Kit.of(tool).by === "hand" && !mark && over && over.key(e)) return true;
		else if (way && mark) {
			const by = [way[0] * step, way[1] * step];
			if (alt) { if (way[0]) turn(way[0] * (ctrl ? 1 : 15)); else lift(-way[1]); }
			else if (grip) {
				const g = grips.find(g => g.name === grip), p = g ? outOf(item, g.x, g.y) : null;
				if (p)
					change(
						grip === "turn" ? { turn: (mark.turn ?? 0) + (way[0] - way[1]) * (ctrl ? 1 : 15) }
							: pull(grip, Qt.point(p.x + by[0], p.y + by[1]), false),
						"pull " + grip
					);
			}
			else if (shift && mark.kind === "text") grow(way[0] - way[1]);
			else if (shift) change({ w: dot(mark.w + by[0]), h: dot(mark.h + by[1]) }, "pull");
			else change(whole(item.moved(Qt.point(by[0], by[1]))), "move");
		}
		else if (way && waits) start(tool);
		else if (enter && shift && writing) change({ text: mark.text + "\n" }, "write");
		else if (enter) { if (mark) settle(); else finish("copy"); }
		else if (e.key === Qt.Key_Tab || e.key === Qt.Key_Backtab) {
			const id = Marks.next(marks, chosen, last, e.key === Qt.Key_Tab ? 1 : -1);
			choose(marks.some(m => m.id === id) ? id : 0);
		}
		else if (e.key === Qt.Key_Delete) drop();
		// While text is being typed, every letter belongs to it.
		else if (writing && !ctrl) {
			if (e.key === Qt.Key_Backspace) change({ text: [...mark.text].slice(0, -1).join("") }, "write");
			else if (e.text >= " ") change({ text: mark.text + e.text }, "write");
		}
		else if (writing && e.key === Qt.Key_Backspace) change({ text: mark.text.replace(/\s*\S*$/, "") }, "write");
		else if (e.key === Qt.Key_Backspace) drop();
		else if (ctrl || alt) return false;
		else if (digit >= 0 && digit < 7) pick(digit);
		else if (e.key === Qt.Key_Plus || e.key === Qt.Key_Equal) grow(1);
		else if (e.key === Qt.Key_Minus) grow(-1);
		else if (e.key === Qt.Key_C) recrop();
		else if (e.key === Qt.Key_D) another();
		else if (e.key === Qt.Key_Space && mark) {
			const names = ["", ...grips.map(g => g.name)];
			grip = names[(names.indexOf(grip) + (shift ? names.length - 1 : 1)) % names.length];
		}
		else {
			const t = Kit.byKey(e.key);
			if (!t) return false;
			if (mark ? mark.kind === t.kind : tool === t.kind && (waits || t.by === "hand")) nextStyle();
			else if (t.by === "hand") take(t.kind);
			// A text is written at once, so it always gets its place.
			else if (pointed && t.kind !== "text") { leave(); take(t.kind); waits = true; }
			else { leave(); start(t.kind); }
		}
		return true;
	}
	Process {
		id: paste
		command: ["wl-paste", "-n", "-t", "text/plain"]
		stdout: StdioCollector {
			onStreamFinished: if (root.writing && text) root.change(
				{ text: root.current.text + text.slice(0, 2000).replace(/\r/g, "") }, "write"
			)
		}
	}

	Sheet {
		id: sheet
		anchors.fill: parent
		file: root.file; dense: root.dense; part: root.part; marks: root.marks; chosen: root.chosen; writing: root.writing
		inks: root.inks; numbers: root.numbers; lines: root.lines
	}
	readonly property alias sheet: sheet

	// --- The pointer.
	// The tool that takes the pointer and leaves no marks, if one is chosen. Set by Over.qml.
	property Item over: null
	MouseArea {
		id: hand
		anchors.fill: parent
		visible: root.drawing
		hoverEnabled: true
		// What the drag does: "draw", "move" a mark, "pull" a grip, or "hand": the tool above decides.
		property string does: ""
		property point from
		property bool drawn: false
		property var hit: null
		property string held: ""
		property var had: null
		property rect boxed
		cursorShape: does === "move" ? Qt.ClosedHandCursor : over === "grip" ? Qt.PointingHandCursor
			: over === "line" ? Qt.OpenHandCursor : root.tool === "text" ? Qt.IBeamCursor : Qt.CrossCursor
		property string over: ""
		// Where the pointer was at first. It is in use only once it has moved from there.
		property var first: null
		onVisibleChanged: { first = null; root.pointed = false; }
		function here(e: var): point { return Qt.point(root.dot(e.x), root.dot(e.y)); }
		// With Ctrl, nothing under the pointer is picked up and nothing snaps.
		function free(e: var): bool { return (e.modifiers & Qt.ControlModifier) !== 0; }
		function even(e: var): bool { return (e.modifiers & Qt.ShiftModifier) !== 0; }
		onExited: over = ""
		onPressed: e => {
			from = here(e); drawn = false; hit = null; held = "";
			root.asking = false; root.pointed = true;
			if (Kit.of(root.tool).by === "hand") { does = "hand"; root.over?.press(from); return; }
			held = root.gripAt(from);
			if (!free(e)) hit = root.at(from);
			if (!held && hit?.id !== root.chosen) root.unoffer();
			does = held ? "pull" : hit && (hit.how !== "inside" || hit.id === root.chosen) ? "move" : "draw";
			if (does === "draw" && Kit.of(root.tool).by === "path") begin(e);
		}
		function begin(e: var) {
			drawn = true; root.tag = "";
			if (does === "draw") {
				if (Kit.of(root.tool).by !== "path" && Kit.of(root.tool).kind !== "marker" && root.sheet && snaps())
					from = root.snapped(from, free(e));
				if (!root.add(root.tool, { x: from.x, y: from.y })) { does = ""; return; }
			} else if (does === "move") {
				if (hit.id !== root.chosen) root.choose(hit.id);
				had = root.current; boxed = root.item.box;
			}
		}
		function snaps(): bool { return ["box", "hide", "light", "lens", "ruler"].includes(root.current?.kind ?? root.tool); }
		onPositionChanged: e => {
			const p = here(e);
			if (!pressed) {
				if (!first) first = p;
				if (Math.hypot(p.x - first.x, p.y - first.y) >= 4) { root.pointed = true; first = p; }
				if (Kit.of(root.tool).by === "hand") { over = ""; root.over?.hover(p); return; }
				const h = free(e) ? null : root.at(p);
				over = root.gripAt(p) ? "grip" : h && (h.how !== "inside" || h.id === root.chosen) ? "line" : "";
				return;
			}
			if (does === "hand") { root.over?.move(p); return; }
			if (!does || !drawn && Math.hypot(p.x - from.x, p.y - from.y) < 5) return;
			if (!drawn) begin(e);
			if (!root.item) return;
			if (does === "draw") {
				const kind = root.current.kind;
				if (kind === "text") return;
				if (kind === "pen") { root.change(root.item.along(Qt.point(e.x, e.y))); return; }
				const to = snaps() ? root.snapped(p, free(e) || even(e)) : p;
				root.change(root.whole(root.item.drawn(from, to, even(e))));
			} else if (does === "pull") root.change(root.pull(held, held !== "turn" && root.item.snaps && !root.item.rotation ? root.snapped(p, free(e) || even(e)) : p, even(e)), "drag");
			else {
				let by = Qt.point(p.x - from.x, p.y - from.y);
				// Shift keeps it on one axis.
				if (even(e)) by = Math.abs(by.x) > Math.abs(by.y) ? Qt.point(by.x, 0) : Qt.point(0, by.y);
				if (hit.how === "large") { root.change({ at: { x: had.at.x + by.x, y: had.at.y + by.y } }, "drag"); return; }
				by = root.slid(boxed, by, free(e) || even(e));
				root.change({ x: root.dot(had.x + by.x), y: root.dot(had.y + by.y) }, "drag");
			}
		}
		onReleased: e => {
			const did = does; does = ""; root.guides = [];
			if (did === "hand") { root.over?.release(here(e)); return; }
			if (!root.fresh) root.tag = "";
			if (drawn) {
				if (did !== "draw") return;
				if (root.current?.kind === "pen") root.change(root.item.ended());
				if (root.current?.kind !== "text") root.settle();
				return;
			}
			if (did === "pull") return;
			const by = Kit.of(root.tool).by;
			// A click without a drag chooses the mark there, or places one that needs no drag.
			if (hit && !(by === "point" && hit.how === "inside")) root.choose(hit.id);
			else if (by === "point") {
				const text = root.tool === "text";
				root.add(root.tool, { x: from.x, y: text ? from.y - root.size * 4 : from.y });
				if (!text) root.settle();
			}
			else root.settle();
		}
		// A touchpad sends many small steps, a wheel whole ones.
		Notches { id: notches }
		onWheel: e => { const by = notches.up(e); if (by) root.grow(by); }
	}

	// --- Saving.
	// "copy" or "save", once that was asked for.
	property string leaving: ""
	// The file has been written, or has failed. From here on the picture on the screen may move.
	property bool written: false
	// The preview on its ground, while it is shown, and where it lies.
	readonly property Item laid: over?.shows ?? null
	readonly property rect laidAt: laid ? over.place : Qt.rect(0, 0, 0, 0)
	function finish(where: string) {
		if (leaving || !ready) return;
		settle();
		keep();
		leaving = where;
	}
	// The part with its marks once more, below everything. This is what is written.
	Loader {
		// Removed once written: it would show through as the picture fades.
		active: root.leaving !== "" && !root.written
		z: -1
		sourceComponent: Final {
			id: canvas
			draw: root
			// Wait a few frames, until the hidden parts and the magnifiers have been drawn.
			FrameAnimation {
				running: canvas.ready
				onTriggered: {
					if (currentFrame < 3) return;
					running = false;
					const to = Shots.done(root.file), where = root.leaving;
					const ok = canvas.grabToImage(
						r => {
							if (r.saveToFile(to)) Shots.give(to, where, canvas.dots);
							else Shots.fail("The picture could not be written.");
							root.written = true;
						},
						Qt.size(canvas.width, canvas.height));
					if (!ok) { Shots.fail("The picture could not be drawn."); root.written = true; }
				}
			}
		}
	}
}
