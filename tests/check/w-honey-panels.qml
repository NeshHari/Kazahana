//@ pragma UseQApplication
import Quickshell
import Quickshell.Wayland
import QtQuick
import qs
import qs.panels
import qs.seseragi

// The panels and the launcher in an ordinary window, for tests/check/w-honey-panels, which
// puts this beside the island's files. DO says what it does: "marks" walks, types and scrolls in
// each, waits for rest and checks that every highlight is on what is chosen; "words" checks that
// the questions before the second press are not cut off; "typing" types in the launcher and
// logs how long each letter took.
PanelWindow {
	id: win
	WlrLayershell.layer: WlrLayer.Overlay
	WlrLayershell.namespace: "table"
	implicitWidth: 1000; implicitHeight: 760
	readonly property string job: Quickshell.env("DO")
	property int bad: 0
	property int good: 0
	property int drawn: 0
	color: Theme.base

	Loader { id: stage; width: 1000; height: 760; focus: true }

	// Every highlight there is in it, whether seen or not.
	function lights(of: Item): var {
		const all = [];
		const look = i => {
			if (i.plates !== undefined && i.under !== undefined && typeof i.place === "function") all.push(i);
			for (const c of i.children) look(c);
		};
		if (of) look(of);
		return all;
	}
	function find(of: Item, good: var): Item {
		if (good(of)) return of;
		for (const c of of.children) { const got = find(c, good); if (got) return got; }
		return null;
	}
	function say(ok: bool, what: string) { if (ok) good++; else { bad++; console.log("WRONG " + what); } }

	// Steps, one after the other: a number waits that long, "rest" waits until nothing moves.
	property var steps: []
	property int at: 0
	property int waited: 0
	Timer {
		id: clock
		interval: 1; repeat: true; running: win.steps.length > 0
		onTriggered: {
			interval = 1;
			const step = win.steps[win.at];
			if (step === undefined) { console.log((win.bad ? "SOME WRONG " : "ALL OK ") + win.good); Qt.exit(win.bad ? 1 : 0); return; }
			if (typeof step === "number") interval = step;
			else if (step === "rest") {
				if ((Water.moving || win.waited < 2) && ++win.waited < 200) { interval = 25; return; }
				if (Water.moving) win.say(false, "it does not come to rest");
				win.waited = 0;
			}
			else { try { step(); } catch (e) { win.say(false, "step " + win.at + ": " + e); } }
			win.at++;
		}
	}
	function put(file: string, given: var) {
		stage.setSource("");
		stage.setSource(Qt.resolvedUrl("panels/" + file + ".qml"), given ?? {});
		if (!stage.item) say(false, file + " was not made");
	}
	readonly property var panel: stage.item

	// The question before the second press must not be cut off: in every theme, for each way to leave, in
	// the row on Super+Escape and at the foot of the control centre. Each text is a single line inside its
	// tile and overlaps no other there; the same goes for the names beside it.
	function texts(of: Item): var {
		const all = [];
		const look = i => {
			if (!i.visible || i.opacity < 0.5) return;
			if (i.truncated !== undefined && i.text) all.push(i);
			for (const c of i.children) look(c);
		};
		look(of);
		return all;
	}
	function whole(tile: Item, what: string) {
		const boxes = texts(tile).map(t => {
			const p = t.mapToItem(tile, 0, 0), w = t.contentWidth, h = t.contentHeight;
			const x = p.x + (t.horizontalAlignment === Text.AlignHCenter ? (t.width - w) / 2 : 0),
				y = p.y + (t.verticalAlignment === Text.AlignVCenter ? (t.height - h) / 2 : 0);
			say(
				!t.truncated && t.lineCount === 1,
				what + ": \"" + t.text.replace("\n", " ") + "\" is cut, or takes " + t.lineCount + " lines"
			);
			say(
				x > 1 && x + w < tile.width - 1,
				what + ": \"" + t.text.replace("\n", " ") + "\" is " + Math.round(w) + " wide from " + Math.round(x) + ", its tile "
					+ Math.round(tile.width)
			);
			return { x, y, w, h, text: t.text };
		});
		boxes.forEach(
			(a, i) => boxes.slice(i + 1).forEach(
				b => say(
					a.x + a.w <= b.x + 0.5 || b.x + b.w <= a.x + 0.5 || a.y + a.h <= b.y + 0.5 || b.y + b.h <= a.y + 0.5,
					what + ": \"" + a.text + "\" lies over \"" + b.text + "\""
				)
			)
		);
	}
	function words(): var {
		const out = [], each = (what, sure) => {
			for (let i = 0; i < 5; i++) {
				if (!Leaving.ways[i].twice) continue;
				out.push(() => sure(i), "rest", () => {
					const tiles = [];
					const look = x => {
						if (x.asks !== undefined && x.modelData?.called) tiles.push(x);
						else for (const c of x.children) look(c);
					};
					look(panel);
					say(tiles.length === 5 && tiles[i].asks, what + ": " + Leaving.ways[i].called + " does not ask");
					const said = tiles[i] ? texts(tiles[i]).map(t => t.text.replace("\n", " ")).join(" ") : "";
					say(said.includes(Leaving.ways[i].twice) && said.includes(Leaving.cost), what + ": it says only \"" + said + "\"");
					tiles.forEach(
						(t, n) => whole(
							t,
							Theme.name + ", " + what + ", " + Leaving.ways[i].called
								+ (n === i ? "" : " asks, and beside it " + Leaving.ways[n].called)
						)
					);
				});
			}
		};
		for (const theme of ["dark", "light", "ukiyo", "ukiyo-light"]) {
			out.push(() => { Theme.name = theme; put("Power"); }, 500, "rest");
			each("the row", i => { panel.at = i; panel.sure = i; });
			out.push(() => put("../stream/Control"), 500, "rest");
			each("the control centre", i => { panel.at = Leaving.ways[i].name; panel.armed = Leaving.ways[i].name; });
		}
		return out;
	}

	// Counts the frames that are drawn.
	Connections { target: stage.Window.window; function onFrameSwapped() { win.drawn++; win.shown(); win.look(); } }
	property double began: 0
	property double worked: 0
	property var times: []
	function shown() { if (began) { times.push([worked - began, Date.now() - began]); began = 0; } }

	Component.onCompleted: {
		Desk.ws = [{ name: "one", wins: [] }, { name: "two", wins: [] }, { name: "three", wins: [] }];
		steps = job === "typing" ? timing() : job === "words" ? words() : marks();
	}

	function timing(): var {
		const out = [400, () => put("Picker", { kind: "launcher", shown: true }), 800, "rest"];
		const field = () => find(panel, i => i.maximumLength === 400 && i.cursorDelegate !== undefined);
		const type = text => () => { began = Date.now(); field().text = text; worked = Date.now(); };
		for (let round = 0; round < 7; round++)
			for (const word of ["w", "wa", "wal", "wall", "wal", "wa", "t", "th", "the", "them", "theme", ""]) out.push(type(word), 45);
		out.push(() => {
			for (const [k, name] of [[0, "work"], [1, "picture"]]) {
				const all = times.map(t => t[k]).sort((a, b) => a - b);
				console.log(
					"TIME " + name + " middle " + all[all.length >> 1] + " mean " + (all.reduce((a, b) => a + b, 0) / all.length).toFixed(2)
					+ " worst " + all[all.length - 1] + " of " + all.length
				);
			}
		});
		return out;
	}
	// --- Where the highlights are.
	// In each frame a list with rows has its highlight under one of them; `without` counts the frames where it has not.
	property Item watched: null
	property int without: 0
	function look() { if (watched?.count && watched.currentItem && !lights(watched).some(l => l.under)) without++; }
	// At rest exactly one of the highlights in `of` lies under `want`, within 0.6 pixels.
	function judge(what: string, of: Item, want: Item) {
		const on = lights(of).filter(l => l.under && !l.visible === false);
		if (!want) { say(on.length === 0, what + ": a highlight where nothing is chosen"); return; }
		const one = on.filter(l => l.under === want);
		say(one.length === 1, what + ": " + one.length + " highlights under the chosen one, " + on.length + " in all");
		if (!one.length) return;
		const l = one[0], here = l.place(want), there = l.mapFromItem(want, 0, 0);
		say(!l.moving, what + ": the highlight still moves");
		say(
			Math.abs(here.x - there.x) < 0.6 && Math.abs(here.y - there.y) < 0.6,
			what + ": the highlight is at " + here + ", and the chosen one at " + there
		);
	}
	// The chosen row of a list is there, in sight, and has the highlight.
	function row(what: string, list: var) {
		const item = list.itemAtIndex(list.currentIndex);
		say(item !== null && item === list.currentItem, what + ": row " + list.currentIndex + " is not there");
		if (!item) return;
		say(
			item.y >= list.contentY - 1 && item.y + item.height <= list.contentY + list.height + 1,
			what + ": row " + list.currentIndex + " is out of sight"
		);
		judge(what, list, item);
	}
	property int before: 0
	// No frame is drawn for a while at rest.
	function still(what: string): var {
		return [
			"rest", 120, () => win.before = win.drawn, 350,
			() => say(win.drawn === win.before, what + ": " + (win.drawn - win.before) + " frames at rest")
		];
	}
	function repeated(n: int, gap: int, act: var): var {
		const all = [];
		for (let i = 0; i < n; i++) all.push(() => act(i), gap);
		return all;
	}

	function marks(): var {
		const listOf = () => find(panel, i => i.currentIndex !== undefined && i.positionViewAtIndex !== undefined);
		const fieldOf = () => find(panel, i => i.cursorDelegate !== undefined);
		const walk = () => { win.watched = listOf(); };
		const rested = what => ["rest", () => row(what, listOf())];
		const typed = (words, gap) => repeated(words.length, gap, i => fieldOf().text = words[i]);
		const names = ["harbour", "crane", "tide", "ferry", "quay", "rope", "sail"];
		const out = [300];
		// A list with many rows: walked through, paged, scrolled, typed in, with nothing found and all of it again.
		out.push(
			() => {
				put("Choose");
				panel.asked = {
					id: 1, title: "Which", symbol: "list", hint: "", free: false, fresh: "", help: [],
					rows: Array.from({ length: 200 }, (_, i) => ({ name: names[i % 7] + " " + i, about: "", symbol: "" }))
				};
			},
			100, walk,
			...rested("a question, opened"), ...repeated(57, 4, () => listOf().move(1)), ...rested("57 down in a hurry"),
			...repeated(12, 12, () => listOf().move(7)), ...rested("twelve pages down"), ...repeated(5, 4, () => listOf().move(-7)),
			...repeated(3, 4, () => listOf().move(-1)), ...rested("and back up"),
			() => listOf().contentY = 0, 30, () => listOf().move(1), ...rested("one on after it was scrolled away"),
			...typed(["c", "cr", "cra", "cran", "crane", "crane 1"], 20), ...rested("typed"), ...repeated(4, 20, () => listOf().move(1)),
			...typed(["crane 15", "crane 1", "crane", ""], 20), ...rested("taken back"),
			...typed(["zzz"], 60), "rest", () => judge("nothing found", listOf(), null), ...typed([""], 60), ...rested("found again"),
			() => say(without === 0, "a question: the highlight was away for " + without + " frames while there were rows"),
			...still("a question"), () => win.watched = null);
		// The launcher: its first view, its list, a script's menu, the emoji.
		out.push(() => put("Picker", { kind: "launcher", shown: true }), 300, "rest");
		const first = () => find(panel, i => i.firstWidget !== undefined);
		for (const at of [0, 3, 5])
			out.push(
				() => first().at = at, "rest",
				() => say(
					lights(first()).filter(l => l.under).length === (first().spots.length ? 1 : 0),
					"the first view at " + at + ": " + lights(first()).filter(l => l.under).length + " highlights"
				)
			);
		out.push(() => first().at = first().spots.length - 1, "rest", () => {
			const on = lights(first()).filter(l => l.under), s = first().spot, p = on[0]?.under.mapToItem(first(), 0, 0);
			say(
				on.length === 1 && Math.abs(p.x - s.x) < 1 && Math.abs(p.y - s.y) < 1 && Math.abs(on[0].under.width - s.w) < 1,
				"the last widget has " + on.length + " highlights, at " + p
			);
		}, walk, ...still("the launcher"));
		out.push(
			...typed(["w", "wa", "wal", "wall", "wal", "wa", "w", "wi"], 15), ...rested("typed in the launcher"),
			...repeated(3, 10, () => listOf().move(1)), ...typed(["win", "wi", "th", "the", "them"], 15),
			...rested("typed after going down"),
			...repeated(30, 4, () => listOf().move(1)), ...rested("round the end of its rows"), () => win.watched = null,
			...still("what was found"));
		out.push(
			() => {
				put("Picker", { kind: "menu", shown: true });
				Desk.menu = { lines: Array.from({ length: 90 }, (_, i) => names[i % 7] + " " + i), prompt: "", reply: "" };
			},
			200, walk, ...rested("a script's lines"), ...repeated(44, 3, () => listOf().move(1)), ...rested("44 down"),
			() => Desk.menu = { lines: ["a", "b", "c"], prompt: "", reply: "" }, ...rested("other lines"), () => {
				win.watched = null;
				panel.visible = false;
			}, "rest", () => say(!lights(listOf()).some(l => l.under), "a highlight in a launcher nobody sees"),
			() => { listOf().currentIndex = 2; say(!lights(listOf()).some(l => l.under || l.moving), "a highlight moves in a launcher nobody sees"); });
		const sheet = () => find(panel, i => i.sheet !== undefined && i.group !== undefined);
		const cell = what => () => {
			const s = sheet(), one = find(s, i => i.one !== undefined && i.one === s.row && i.visible);
			judge(what, s, one);
			if (one) {
				const view = find(s, i => i.contentY !== undefined), y = one.mapToItem(view, 0, 0).y;
				say(y > -1 && y + one.height < view.height + 1, what + ": it is out of sight, at " + y);
			}
		};
		out.push(
			() => {
				put("Picker", { kind: "emoji", shown: true });
				panel.emoji = Array.from(
					{ length: 900 },
					(_, i) => ({
						char: String.fromCodePoint(0x1F300 + i), name: names[i % 7] + " " + i, group: "Group " + Math.floor(i / 47)
					})
				);
			},
			300, "rest", cell("the emoji"),
			...repeated(33, 5, () => sheet().down(1)), "rest", cell("33 rows down"), ...repeated(21, 5, () => sheet().down(-1)), "rest",
			cell("21 up"), ...repeated(5, 30, () => sheet().group(1)), "rest", cell("five groups on"),
			() => sheet().step(-1), "rest", cell("one back, over the end of a group"), ...typed(["c", "cr", "cra", "crane"], 20), "rest",
			cell("typed among the emoji"), ...typed([""], 20), "rest", cell("all of them again"), ...still("the emoji"));
		// Panels with their choices side by side: each one in turn, then in a hurry.
		const each = (file, given, n, go, item, ready) => {
			out.push(() => put(file, given), 100, () => ready?.(), "rest");
			for (let i = 0; i < n; i++) out.push(() => go(i), "rest", () => judge(file + " " + i, panel, item(i)));
			out.push(
				...repeated(3 * n, 12, i => go((i * 2) % n)), () => go(1), "rest", () => judge(file + " after a hurry", panel, item(1)),
				...still(file)
			);
		};
		const nth = test => i => find(panel, x => x.index === i && test(x));
		each("Power", {}, 5, i => panel.at = i, nth(x => x.asks !== undefined));
		each("Desktops", {}, 3, i => panel.at = i, nth(x => x.missing !== undefined));
		each(
			"Layouts", {}, 8, i => panel.go(i), nth(x => x.tiles !== undefined),
			() => panel.said = { now: "Tall", over: "", space: [16, 9], layouts: [] }
		);
		each("KeyList", { room: 1200 }, 6, i => panel.go(i), nth(x => x.many !== undefined));
		each("Overview", { room: 1200 }, 3, i => panel.at = i, i => nth(x => x.rim !== undefined)(i)?.rim);
		each("Adjust", {}, 3, i => panel.selected = i, i => nth(x => x.seat !== undefined)(i)?.seat);
		// Leaving: only the tile that asks is red, and a second press right after the first does not count.
		const way = nth(x => x.asks !== undefined), red = i => way(i).warned && way(i).shine === 1 && Qt.colorEqual(way(i).worn, Theme.red);
		out.push(
			() => { put("Power"); }, "rest",
			() => { panel.go(2); panel.go(2); say(panel.sure === 2, "the second press at once was taken"); }, "rest",
			() => {
				say(red(2), "what asks is not on its red ground, but on " + way(2).worn);
				say(lights(panel).every(l => !Qt.colorEqual(l.colour, Theme.red)), "the highlight itself is red");
				say(panel.told, "it is not ready for the second press");
				panel.at = 3;
			},
			"rest",
			() => {
				judge("one on from what asks", panel, way(3));
				say(way(3).shine === 0 && way(2).shine === 0, "red stays behind, or went along");
			});
		return out;
	}
}
