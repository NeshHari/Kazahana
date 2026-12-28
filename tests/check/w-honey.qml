//@ pragma UseQApplication
import Quickshell
import QtQuick
import qs
import qs.parts
import qs.seseragi

// Buttons with one highlight, for tests/check/w-honey, which puts this beside the island's files.
// The clock is stepped by hand, a sixtieth of a second at a time, and each step gives one picture
// with the letters and one without. SCENES names the scenes, OUT is the folder for the pictures,
// FAULT is what to break on purpose.
FloatingWindow {
	id: win
	implicitWidth: 640; implicitHeight: 480
	color: Theme.base
	readonly property string out: Quickshell.env("OUT")
	readonly property string fault: Quickshell.env("FAULT") || ""
	readonly property int size: Number(Quickshell.env("LARGE") || 1)
	property bool mute: false
	property bool plain: false
	property bool days: false
	property bool cut: false
	// How far the buttons have lost their words, 0 to 1, as tools do when there is no room.
	property real narrow: 0
	function placed(b, i) {
		const n = narrow, to = [120 + i * 46, b[1], 41, b[3]];
		return b.slice(0, 4).map((v, k) => v + (to[k] - v) * n);
	}
	// What a highlight can lie on: a button, the ground, or the highlight under the pointer, which fades between the two.
	readonly property var below: [Theme.surface, Theme.base, Theme.hover]
	property int at: 0
	property int point: -1
	property bool sure: false
	property real slid: 0
	property bool away: false

	component Many: Item {
		id: many
		property var boxes: []
		property bool lies: true
		property alias choice: picked
		property alias near: near
		anchors.fill: parent; anchors.margins: 30
		clip: win.cut
		Honey { id: near; anchors.fill: parent }
		Honey { id: picked; anchors.fill: parent }
		Item {
			id: moved
			y: -win.slid; width: parent.width; height: parent.height
			Repeater {
				model: win.days ? [] : many.boxes
				Button {
					required property var modelData
					required property int index
					readonly property var box: win.placed(modelData, index)
					x: box[0]; y: box[1]; width: box[2]; height: box[3]; radius: modelData[4]
					text: win.mute ? "" : win.narrow ? modelData[5][0] : modelData[5]; key: win.mute ? "" : modelData[6] ?? ""
					honey: near; choice: win.plain ? null : picked; chosen: many.lies && win.at === index
					readonly property bool aimed: win.point === index
					onAimedChanged: if (aimed) near.over(this, lit); else near.off(this)
				}
			}
			// Words that are no button's: in the corner of a box with the highlight behind it, as in the month view.
			Repeater {
				model: win.days ? many.boxes : []
				Item {
					id: day
					required property var modelData
					required property int index
					readonly property bool on: win.at === index
					x: modelData[0]; y: modelData[1]; width: modelData[2]; height: modelData[3]
					onOnChanged: if (on) picked.over(spot, Theme.accent)
					Component.onCompleted: if (on) picked.over(spot, Theme.accent)
					Item { id: spot; readonly property real radius: day.modelData[4]; anchors.fill: parent; anchors.margins: 2 }
					Inked {
						id: words
						x: 9; y: 6; width: parent.width - 18; height: 20
						of: spot; light: picked
						Label { anchors.fill: parent; text: win.mute ? "" : day.modelData[5]; color: words.ink }
					}
				}
			}
		}
	}
	readonly property var kinds: ({
		row: [
			[0, 20, 41, 32, 9, "15"], [46, 20, 41, 32, 9, "25"], [92, 20, 41, 32, 9, "50"], [138, 20, 41, 32, 9, "90"],
			[184, 20, 96, 32, 9, "Deep", "D"]
		],
		column: [0, 1, 2, 3, 4].map(i => [0, i * 33, 220, 30, 9, "The row number " + (i + 1)]),
		grid: [
			[0, 0, 90, 34, 9, "Morning"], [98, 0, 140, 34, 17, "In the afternoon"], [246, 0, 60, 60, 12, "Day"],
			[0, 42, 90, 60, 20, "Evening"], [98, 42, 140, 60, 9, "Late at night"], [246, 68, 60, 34, 9, "Off"]
		],
		wide: [0, 1, 2, 3].map(
			i => [0, i * 44, 540, 40, 9, ["Pictures", "Documents and everything else", "Music", "What was opened last"][i]]
		),
		tools: ["Arrow", "Frame", "Write", "Blur", "Cut"].map((t, i) => [i * 104, 20, 98, 32, 9, t]),
		days: Array.from(
			{ length: 8 },
			(_, i) => [
				i % 4 * 92, Math.floor(i / 4) * 62, 90, 60, 9,
				["Mon 14", "Tue 15", "Wed 16", "Thu 17", "Mon 21", "Tue 22", "Wed 23", "Thu 24"][i]
			]
		),
		long: Array.from({ length: 11 }, (_, i) => [i * 50, 20, 44, 32, 9, String(i + 1)]),
	})
	Item {
		id: stage
		width: 620; height: Math.max(94, ...(scene.item?.boxes ?? []).map(b => b[1] + b[3] + 60))
		Rectangle { anchors.fill: parent; color: Theme.base }
		Loader { id: scene; anchors.fill: parent; sourceComponent: Many { } }
		Button {
			id: lone; visible: !scene.item?.boxes.length; x: 30; y: 30; width: 200
			text: win.mute ? "" : win.sure ? "Really delete it?" : "Delete it"
			armed: win.sure
		}
	}

	// Keeps the real pointer from lighting the buttons.
	MouseArea { anchors.fill: parent; hoverEnabled: true }

	// The steps, one after the other: a function, or ["film", name, frames, when]; `when` maps a frame's number to what happens in it.
	property var jobs: []
	property int step: 0
	function next() {
		if (!jobs.length) { console.log("honey END"); Qt.exit(0); return; }
		const job = jobs.shift();
		if (typeof job === "function") { job(); Qt.callLater(() => later.start()); return; }
		step = 0; frame(job[1], job[2], job[3] ?? ({}));
	}
	Timer { id: later; interval: 60; onTriggered: win.next() }
	function tick(n) { Water.speed = 1; for (let i = 0; i < n; i++) Water.tick(1 / 60); Water.speed = 0; }
	function shot(name, done) {
		if (!stage.grabToImage(r => { r.saveToFile(name); done(); }, Qt.size(stage.width * size, stage.height * size))) {
			console.log("honey no picture");
			Qt.exit(1);
		}
	}
	// One frame: what happens in it, the two pictures, then the clock goes on.
	function frame(name, frames, when) {
		if (step >= frames) { next(); return; }
		if (when[step]) when[step]();
		const it = scene.item, p = it.choice.pour, n = String(step).padStart(3, "0"), hop = p.away;
		if (fault === "leap" && step === 6) p.jump();
		mute = false;
		const said = {
			name, step, high: stage.height, moving: p.moving, there: p.there, lit: it.near.moving, away: hop,
			head: [p.headX, p.headY, p.headW, p.headH], tail: [p.tailX, p.tailY, p.tailW, p.tailH],
			goal: [p.x, p.y, p.width, p.height], plates: [0, 0.25, 0.5, 0.75, 1].map(k => {
				const c = Theme.mix(Theme.accent, Theme.companion, k);
				return win.below.map(g => String(win.days ? c : Theme.mix(g, c, Theme.dim)));
			}), below: win.below.map(String), base: String(Theme.base), surface: String(Theme.surface), hover: String(Theme.hover),
			boxes: it.boxes.map(placed).map(b => [b[0] + 30, b[1] + 30 - slid, b[2], b[3]]), clock: Water.moving
		};
		console.log("honey " + JSON.stringify(said));
		shot(`${out}/${name}-${n}-a.ppm`, () => {
			mute = true;
			shot(`${out}/${name}-${n}-b.ppm`, () => { mute = false; tick(1); step++; frame(name, frames, when); });
		});
	}
	function put(kind, first) {
		Water.reduced = false;
		plain = false;
		sure = false;
		slid = 0;
		point = -1;
		days = kind === "days";
		narrow = 0;
		at = first;
		scene.item.lies = true;
		scene.item.boxes = kinds[kind] ?? [];
		tick(90);
	}
	function go(to) { return { 1: () => at = to }; }
	readonly property var all: ({
		row: [() => put("row", 1), ["film", "row", 26, go(2)], () => { point = 0; tick(60); }, ["film", "row-point", 34, { 1: () => point = 1, 4: () => point = 3 }], () => {
			point = -1;
			tick(60);
		}, ["film", "row-far", 32, go(4)], ["film", "row-back", 34, { 1: () => at = 1, 5: () => at = 4 }]],
		column: [
			() => put("column", 0), ["film", "column", 26, go(1)], ["film", "column-far", 30, go(4)],
			["film", "column-slid", 24, { 1: () => at = 2, 3: () => slid = 14, 6: () => slid = 20 }]
		],
		wide: [
			() => put("wide", 0), ["film", "wide", 26, go(1)], ["film", "wide-far", 30, go(3)],
			["film", "wide-back", 34, { 1: () => at = 0, 6: () => at = 2 }]
		],
		// The buttons lose their words as one is chosen: at once, and on the way.
		tools: [() => put("tools", 0), ["film", "tools", 28, { 1: () => {
			at = 3;
			narrow = 1;
		} }], () => put("tools", 4), ["film", "tools-late", 30, { 1: () => at = 1, 2: () => narrow = 0.2, 3: () => narrow = 0.4, 4: () => narrow = 0.6, 5: () => narrow = 0.8, 6: () => narrow = 1 }]],
		// The row it comes from has been scrolled away.
		cut: [() => put("column", 0), () => { cut = true; slid = 40; tick(1); }, ["film", "hop-cut", 34, go(3)], () => cut = false],
		grid: [
			() => put("grid", 0), ["film", "grid", 28, go(4)], ["film", "grid-back", 34, { 1: () => at = 2, 6: () => at = 3 }],
			["film", "grid-hurry", 40, { 1: () => at = 5, 4: () => at = 1, 7: () => at = 0, 10: () => at = 4 }]
		],
		days: [
			() => put("days", 1), ["film", "days-down", 26, go(5)], ["film", "days-across", 30, go(3)],
			["film", "days-back", 34, { 1: () => at = 4, 6: () => at = 2 }]
		],
		long: [() => put("long", 0), ["film", "long-hop", 34, go(10)]],
		out: [() => put("row", 1), ["film", "out", 24, { 1: () => scene.item.choice.under = null }], () => {
			scene.item.lies = false;
			tick(60);
		}, ["film", "in", 26, { 1: () => { at = 3; scene.item.lies = true; } }]],
		lone: [() => put("", 0), ["film", "lone", 24, { 1: () => sure = true }], ["film", "lone-back", 22, { 1: () => sure = false }]],
		theme: [() => put("row", 0), ["film", "theme", 40, { 1: () => at = 3, 4: () => Theme.name = Theme.lightTheme ? "dark" : "light", 5: () => Theme.chooseAccent("green") }], () => {
			Theme.chooseAccent("theme");
			Theme.name = began;
		}],
		// At rest the highlight matches the button's own box pixel for pixel; then hidden and shown again, and with less motion.
		rest: [
			() => put("row", 1), () => { at = 2; tick(90); }, ["film", "rest", 4], () => { plain = true; scene.item.choice.under = null; },
			() => tick(90), ["film", "rest-plain", 4], () => plain = false,
			() => {
				put("grid", 1);
				at = 5;
				tick(90);
			}, ["film", "rest-grid", 4], () => {
				plain = true;
				scene.item.choice.under = null;
			}, () => tick(90), ["film", "rest-grid-plain", 4],
			() => put("row", 1), () => { scene.visible = false; at = 3; }, () => { scene.visible = true; }, ["film", "shown", 2],
			() => { Water.reduced = true; at = 0; }, ["film", "calm", 2], () => Water.reduced = false],
	})
	property string began: ""
	Timer {
		interval: 700; running: true
		onTriggered: {
			win.began = Theme.name; Water.speed = 0;
			const names = (Quickshell.env("SCENES") || "row").split(" ");
			win.jobs = names.reduce((list, n) => list.concat(win.all[n]), []);
			win.next();
		}
	}
}
