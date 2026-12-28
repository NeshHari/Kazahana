import Quickshell
import QtQuick
import qs
import qs.parts
import qs.seseragi
import qs.shelf
import "../shelf.mjs" as Said

// The newest screenshots, recordings and downloads, standing on a shelf in their own
// shapes. The chosen one stands large; moving along, it shrinks as the next one grows.
// All of that follows one number, "at", the position in the row. The files come from
// Kept.qml, their words and positions from shelf.mjs.
Widget {
	id: root
	insideWidth: 744; insideHeight: 408
	readonly property bool asking: Recorder.asking
	onAskingChanged: if (asking) { large = false; armed = false; }
	readonly property var kinds: [["", "All"], ["shot", "Screenshots"], ["recording", "Recordings"], ["download", "Downloads"]]
	property int filter: 0
	readonly property var items: filter ? Kept.items.filter(i => i.kind === kinds[filter][0]) : Kept.items
	readonly property var sums: Said.sums(items)
	property int row: 0
	readonly property var item: items[row] ?? null
	// Chosen together with Ctrl or Shift; every action applies to all of them.
	property var picked: ({})
	// The confirmation asked for was only for the previous choice.
	onPickedChanged: armed = false
	readonly property var them: { const some = items.filter(i => picked[i.path]); return some.length > 1 ? some : item ? [item] : []; }
	readonly property bool many: them.length > 1
	readonly property bool can: them.length > 0 && !them.some(i => i.coming)
	function pick(i: int) {
		const p = items[i]?.path;
		if (!p) return;
		const now = many ? Object.assign({}, picked) : item ? { [item.path]: true } : {};
		if (now[p] && many) delete now[p]; else now[p] = true;
		picked = now; armed = false;
		// The large one is always among them.
		if (now[p]) { reach(i); anchor_ = i; } else if (many) reach(items.findIndex(x => now[x.path]));
	}
	property int anchor_: 0
	function span(i: int) {
		if (!items.length) return;
		const from = many ? Math.min(anchor_, items.length - 1) : row, to = Math.max(0, Math.min(items.length - 1, i)), now = {};
		for (let n = Math.min(from, to); n <= Math.max(from, to); n++) now[items[n].path] = true;
		reach(to); anchor_ = from; picked = now;
	}
	// Moves there and keeps the selection, which look() clears.
	function reach(i: int) { const had = picked; look(i); picked = had; }
	function everything() { const now = {}; for (const i of items) now[i.path] = true; anchor_ = row; picked = now; }
	property double tapped: 0
	function tap(i: int, how: int) {
		const now = Date.now(), again = now - tapped < 350;
		tapped = now;
		if (how & Qt.ControlModifier) pick(i);
		else if (how & Qt.ShiftModifier) span(i);
		// The row may have moved between the two clicks: open what the first one chose.
		else if (again) Kept.open(item);
		else if (i === row && !many) large = true;
		else { look(i); picked = {}; anchor_ = i; }
	}
	function tapSheet() { if (Date.now() - tapped < 350) Kept.open(item); else { tapped = Date.now(); large = false; } }
	// Its title, cut in the middle: the end says what kind of file it is.
	FontMetrics { id: letters; font: name.font }
	function named(room: real): string { letters.font; return Said.middle(Said.title(item), t => letters.advanceWidth(t) <= room - 4); }
	// What C copies: a picture as an image, to paste into a document, and anything else as a file.
	readonly property string copies: many ? "Copy files" : item?.type === "image" && item.ext !== "gif" ? "Copy picture" : "Copy file"
	function pin() { if (!can) return; moved = true; Kept.pin(them); moved = false; }
	property bool moved: false
	property bool large: false
	property bool armed: false
	keys: asking ? [["← →", "Choose"], ["1 – 3", "Which"], ["S", "Sound"], ["Enter", "Record"], ["Esc", "Back"]]
		: large ? [
			["← →", "Previous, next"], ...(can ? [["Enter", "Open"], ["C", copies], ["D", "Bin"]] : []), ["Space", "Smaller"],
			["Esc", "Back"]
		]
		: [
			["1 – 4", "Kind"], ...(items.length ? [["← →", "Choose"]] : []),
			...(can && copies === "Copy picture" ? [["Shift C", "Copy file"]] : []),
			...(armed ? [["Esc", "Back"]] : many ? [["Esc", "Only one"]] : items.length > 1 ? [["Shift ← →", "Several"]] : [])
		]

	property double now: Date.now()
	SystemClock { id: clock; precision: SystemClock.Minutes; enabled: root.live }
	readonly property int minute: clock.minutes
	onMinuteChanged: now = Date.now()
	Timer { interval: 1000; repeat: true; running: root.live && Kept.coming; onTriggered: Kept.look() }
	Timer { interval: 1000; repeat: true; running: root.live && Recorder.on; triggeredOnStart: true; onTriggered: root.now = Date.now() }

	// --- The chosen file. It stays chosen when others come or go.
	property string held: ""
	property bool settled: false
	function hold() { held = items[row]?.path ?? ""; }
	function look(i: int) {
		const to = Math.max(0, Math.min(items.length - 1, i));
		if (to === row) return;
		row = to; armed = false; picked = {}; hold();
	}
	onItemsChanged: {
		const had = held ? items.findIndex(i => i.path === held) : -1;
		// A new file came in while the newest was chosen: choose the new one.
		if (settled && had > 0 && row === 0 && !large && !moved && !Kept.pinned(items[0])) {
			armed = false;
			row = 0;
			if (live) at.from(Math.min(had, 1));
		}
		else if (had >= 0) { const by = had - row; row = had; if (by) at.from(at.value + by); }
		else {
			// It is gone. The next one grows in its place.
			armed = false;
			row = Math.max(0, Math.min(items.length - 1, row));
			if (settled && live && items.length) { at.from(row); swell.from(0); } else at.from(row);
			if (!items.length) large = false;
		}
		hold(); settled = Kept.ready;
		// Later: it may change the filter, and with it the list being handled here.
		if (Kept.wanted) Qt.callLater(want);
	}
	function want() {
		if (!Kept.wanted) return;
		const i = Kept.items.findIndex(x => x.path === Kept.wanted);
		if (i < 0) return;
		Kept.wanted = "";
		if (filter) go(0);
		row = i; at.from(i); hold();
	}
	Connections {
		target: Kept
		function onWantedChanged() { root.want(); }
		function onReturned(path) { Kept.wanted = path; }
		function onCopied() { leave.restart(); }
	}
	function go(n: int) {
		if (n === filter) return;
		filter = n; row = 0; at.from(0); held = ""; picked = {}; hold(); armed = false; large = false;
		come.again();
	}
	Spring { id: at; to: root.row; feel: [0.42, 0.012]; epsilon: 0.0015 }
	Spring { id: swell; to: 1; feel: Water.drop; epsilon: 0.003 }
	Wave { id: come; count: 13; on: true; gap: 0.03; feel: Water.drop }

	onLiveChanged: { if (live) { now = Date.now(); if (Kept.coming) Kept.look(); } else { large = false; armed = false; picked = {}; } }
	onFreshens: now = Date.now()
	Component.onCompleted: { Kept.view = root; hold(); settled = Kept.ready; want(); }
	Component.onDestruction: if (Kept.view === root) Kept.view = null
	function spot(what: Item, x: var, y: var): var {
		const p = what.mapToItem(null, x ?? what.width / 2, y ?? what.height / 2);
		return [Math.round(p.x), Math.round(p.y)];
	}
	function said(): var { return {
		filter: kinds[filter][0], row: row, chosen: item?.name ?? "", large: large, armed: armed, shown: items.length, many: them.length,
		given: over.containsDrag,
		cards: Array.from({ length: slots.count }, (_, n) => slots.itemAt(n)).filter(p => p.visible).map(
			p => ({ i: p.i, at: (q => [Math.round(q.x), Math.round(q.y)])(p.mapToItem(null, p.width / 2, p.height / 2)) })
		).sort((a, b) => a.i - b.i),
		// The text of the kind buttons, exactly.
		kinds: Array.from({ length: sorts.count }, (_, n) => sorts.itemAt(n)).map(b => b.text + b.key),
		spots: {
			all: spot(sorts.itemAt(0)), recordings: spot(sorts.itemAt(2)), downloads: spot(sorts.itemAt(3)), first: spot(first),
			open: spot(opens), bin: spot(bins), pin: spot(pins), back: spot(puts), next: spot(nexts), small: spot(smaller),
			sheet: spot(big, big.width / 2, big.height / 2)
		},
		light: kindLit.under ? kindLit.under.index + 1 : "", still: !kindLit.moving, wide: Math.round(big.width), sharp: near.sharp,
		// The middle of the large one on the screen, for a test's pointer.
		at: (p => [p.x, p.y])(shelf.mapToItem(null, big.fromX + big.fromW / 2, 42 + 220 - Said.LARGE / 2)) }; }

	Timer { id: disarm; interval: 3000; onTriggered: root.armed = false }
	function bin() {
		if (!can) return;
		if (!armed) { armed = true; asks = Date.now(); disarm.restart(); return; }
		armed = false; Kept.bin(them); picked = {};
	}
	property double asks: 0
	// By the pointer: a double click asks, but does not confirm itself.
	function binned() { if (!armed || Date.now() - asks > 350) bin(); }
	// After copying, the island closes, once there was time to read that it worked.
	Timer { id: leave; interval: 500; onTriggered: if (root.live && Desk.panel === "shelf") Desk.close() }
	function copy(asFile: bool) { if (can) Kept.copy(them, asFile); }
	readonly property bool drawable: can && !many && item?.type === "image" && /^(png|jpe?g|webp|bmp)$/.test(item.ext)
	function edit() { if (drawable) Shots.edit(item.path, QsWindow.window?.devicePixelRatio ?? 1); }
	function record() { if (Recorder.on) Recorder.stop(); else Recorder.start(); }

	Keys.onPressed: e => {
		if (e.modifiers === Qt.ControlModifier && e.key === Qt.Key_A && !asking && !large) { everything(); e.accepted = true; return; }
		if (e.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier)) return;
		e.accepted = true;
		leave.stop();
		const n = e.key - Qt.Key_1, again = e.isAutoRepeat, enter = e.key === Qt.Key_Return || e.key === Qt.Key_Enter;
		const side = e.key === Qt.Key_Left || e.key === Qt.Key_H ? -1 : e.key === Qt.Key_Right || e.key === Qt.Key_L ? 1 : 0;
		if (asking) {
			if (side) question.step(side);
			else if (n >= 0 && n < 3) Recorder.choose(Recorder.kinds[n]);
			else if (e.key === Qt.Key_S) question.sound(1);
			else if (e.key === Qt.Key_Up || e.key === Qt.Key_Down) question.sound(e.key === Qt.Key_Up ? -1 : 1);
			else if (enter && !again) Recorder.begin();
			else if (e.key === Qt.Key_Escape) Recorder.asking = false;
			else e.accepted = false;
			return;
		}
		if (side && (e.modifiers & Qt.ShiftModifier) && !large) { span(row + side); return; }
		if (side) { look(row + side); return; }
		if (n >= 0 && n < 4) { go(n); return; }
		if (enter) { if (!again) Kept.open(them); return; }
		switch (e.key) {
		case Qt.Key_Home: look(0); break;
		case Qt.Key_End: look(items.length - 1); break;
		case Qt.Key_PageUp: case Qt.Key_Up: case Qt.Key_K: look(row - 4); break;
		case Qt.Key_PageDown: case Qt.Key_Down: case Qt.Key_J: look(row + 4); break;
		case Qt.Key_Space: if (!again && item) { picked = {}; large = !large; } break;
		case Qt.Key_P: if (!again) pin(); break;
		case Qt.Key_C: if (!again) copy((e.modifiers & Qt.ShiftModifier) !== 0); break;
		case Qt.Key_E: if (!again) edit(); break;
		case Qt.Key_O: if (!again) Kept.openFolder(item); break;
		case Qt.Key_D: case Qt.Key_Delete: if (!again) bin(); break;
		case Qt.Key_U: if (!again) Kept.back(); break;
		case Qt.Key_R: if (!again) record(); break;
		case Qt.Key_Escape: if (armed) armed = false;
		else if (large) large = false;
		else if (many) picked = {};
		else e.accepted = false;
		break;
		default: e.accepted = false;
		}
	}

	// The question of what to record comes up from below as the shelf sinks away.
	Spring { id: turn; to: root.asking ? 1 : 0; feel: Water.calm; epsilon: 0.002 }
	Spring { id: grow; to: root.large && root.item ? 1 : 0; feel: Water.flow; epsilon: 0.001 }

	Item {
		id: shelf
		width: parent.width; height: parent.height; y: 18 * turn.value
		opacity: Math.max(0, 1 - turn.value * 1.6) * Math.max(0, 1 - grow.value * 1.5)
		visible: opacity > 0; enabled: !root.asking && !root.large

		Honey { id: kindNear; anchors.fill: parent }
		Honey { id: kindLit; anchors.fill: parent }
		Row {
			spacing: 6
			Repeater {
				id: sorts
				model: root.kinds
				Button {
					required property var modelData
					required property int index
					readonly property int many: index ? Kept.items.filter(i => i.kind === modelData[0]).length : Kept.items.length
					// The number is how many there are. The keys 1 to 4 are only in the hints, so that nobody confuses the two.
					text: modelData[1] + "  " + many
					honey: kindNear
					choice: kindLit
					chosen: root.filter === index
					onPressed: root.go(index)
				}
			}
		}
		Button {
			id: puts
			anchors { right: records.left; rightMargin: 6 }
			visible: Kept.binned !== null; symbol: "undo"; text: "Undo"; key: "U"; onPressed: Kept.back()
		}
		Button {
			id: records
			anchors.right: parent.right
			text: Recorder.on ? "Stop  " + Said.length((root.now - Recorder.since) / 1000) : "Record the screen"
			symbol: Recorder.on ? "stop" : "fiber_manual_record"
			key: "R"
			runs: Recorder.on; onPressed: root.record()
		}

		// The board, with light on its edge.
		Rectangle {
			visible: root.items.length > 0
			y: 262; width: parent.width; height: 7; radius: 3.5
			gradient: Gradient {
				GradientStop { position: 0; color: Theme.mix(Theme.hover, Theme.accent, 0.35) }
				GradientStop { position: 0.35; color: Theme.hover }
				GradientStop { position: 1; color: Theme.surface }
			}
		}
		Item {
			id: river
			y: 42; width: parent.width; height: 246; clip: true
			readonly property int base: Math.floor(at.value) - 9
			readonly property real by: Said.shift(root.sums, at.value, swell.value, width)
			Repeater {
				id: slots
				model: 19
				Item {
					id: place
					required property int index
					// The 19 delegates are reused: one that leaves the view at one end shows
					// the next file at the other.
					readonly property int i: river.base + ((index - river.base) % 19 + 19) % 19
					readonly property var item: root.items[i] ?? null
					readonly property real up: Said.near(i, at.value) * swell.value
					readonly property real came: come.values[Math.max(0, Math.min(12, i))] ?? 1
					readonly property real high: Said.SMALL + (Said.LARGE - Said.SMALL) * up
					visible: item !== null && x < river.width && x + width > 0
					width: high * Said.ratio(item); height: high
					x: item ? Said.start(root.sums, i, at.value, swell.value) + river.by : 0
					// The chosen one is lifted, so that its outline does not cut into the board.
					y: 220 - high - 6 * up + 16 * (1 - came)
					opacity: Math.max(0, Math.min(1, came))
					z: up
					Piece { id: piece; anchors.fill: parent; item: place.item; up: place.up }
					Rectangle {
						visible: root.many && !!root.picked[place.item?.path]
						anchors { fill: parent; margins: -3 }
						radius: Theme.round.inner + 3; color: Theme.alpha(Theme.accent, 0.18); border { width: 2; color: Theme.accent }
						Rectangle {
							x: 9; y: 9; width: 20; height: 20; radius: 10; color: Theme.accent
							Symbol { anchors.centerIn: parent; text: "check"; size: 14; color: Theme.overAccent }
						}
					}
					Rectangle {
						visible: Kept.pinned(place.item)
						anchors { right: parent.right; top: parent.top; margins: 6 }
						width: 20; height: 20; radius: 10; color: Theme.alpha(Theme.base, 0.86)
						Symbol { anchors.centerIn: parent; text: "keep"; size: 13; color: Theme.soft }
					}
					Label {
						anchors.horizontalCenter: parent.horizontalCenter
						// On one line with the others, although the chosen one is lifted.
						y: parent.height + 9 + 6 * place.up; height: 16; width: Math.min(implicitWidth, parent.width)
						text: place.item?.coming ? Said.size(place.item.size) : place.item ? Said.age(place.item.when, root.now) : ""
						color: Theme.soft; font.pixelSize: Theme.type.note
					}
					MouseArea {
						id: grip
						anchors.fill: parent
						cursorShape: Qt.PointingHandCursor; acceptedButtons: Qt.LeftButton | Qt.RightButton
						preventStealing: true
						property point from
						property bool pulled: false
						onPressed: e => { from = Qt.point(e.x, e.y); pulled = false; }
						onPositionChanged: e => {
							if (
								pulled || !(e.buttons & Qt.LeftButton) || !place.item || place.item.coming
								|| Math.hypot(e.x - from.x, e.y - from.y) < 8
							) return;
							pulled = true;
							const it = root.many && root.picked[place.item.path] ? root.them : place.item,
								s = Math.min(1, 150 / piece.width);
							piece.face.grabToImage(r => {
								if (grip.pressed) Kept.drag(it, r.url);
							}, Qt.size(Math.round(piece.width * s), Math.round(piece.height * s)));
						}
						// The right button only chooses it: the actions are below.
						onClicked: e => {
							if (pulled) return;
							if (e.button === Qt.RightButton) {
								if (!root.picked[place.item?.path] || !root.many) root.look(place.i);
							} else root.tap(place.i, e.modifiers);
						}
						onDoubleClicked: e => {
							if (!pulled && e.button === Qt.LeftButton && !e.modifiers) Kept.open(place.item);
							else if (e.button === Qt.LeftButton && e.modifiers) root.tap(place.i, e.modifiers);
						}
					}
				}
			}
			Steps { onStep: by => root.reach(root.row + by) }
			// A fade at an edge with more files beyond it.
			component Mist: Rectangle {
				property bool far: false
				x: far ? river.width - width : 0; z: 2; width: 40; height: river.height
				gradient: Gradient {
					orientation: Gradient.Horizontal
					GradientStop { position: far ? 1 : 0; color: Theme.base }
					GradientStop { position: far ? 0 : 1; color: Theme.alpha(Theme.base, 0) }
				}
			}
			readonly property real ends: root.items.length ? Said.start(root.sums, root.items.length, at.value, swell.value) + by : 0
			Mist { opacity: Math.min(1, -river.by / 40); visible: river.by < -1 }
			Mist { far: true; opacity: Math.min(1, (river.ends - river.width) / 40); visible: river.ends > river.width + 15 }
		}

		Nothing {
			id: none
			there: root.items.length === 0 && Kept.ready; enaga: root; greets: "look"
			anchors.horizontalCenter: parent.horizontalCenter; y: 128
			symbol: ["inventory_2", "screenshot_region", "screen_record", "download"][root.filter]
			title: ["The shelf is empty", "No screenshots yet", "No recordings yet", "No downloads yet"][root.filter]
			text: [
				"Print takes a screenshot, R records the screen,\nand your downloads show up here by themselves.",
				"Print takes one of a window or a part of the screen,\nand it lands here.",
				"Record the screen, a window or a part,\nand it lands here.",
				"Your downloads show up here by themselves,\nand so do files you drop here."
			][root.filter]
		}
		Button {
			id: first
			visible: root.filter === 2 && none.there && !Recorder.on; opacity: none.opacity
			anchors.horizontalCenter: parent.horizontalCenter
			// Below the words, which stand lower where Enaga sits above them.
			y: none.y + none.height + 14
			text: "Record the screen"; symbol: "fiber_manual_record"; key: "R"; primary: true; onPressed: root.record()
		}

		Card {
			visible: root.item !== null
			y: 300; width: parent.width; height: 108; pad: 14; tone: root.item ? Theme.hue(Said.hue(root.item)) : "transparent"
			Honey { id: does; anchors.fill: parent }
			Title {
				id: name; height: 24
				text: root.many ? root.them.length + " chosen" : root.named(parent.width - about.width - 12)
				size: Theme.type.head
			}
			// What was just done takes the place of the file's details.
			Label {
				y: 24; height: 20; width: parent.width
				text: Kept.said || (root.many ? "Every action applies to all of them" : Said.facts(root.item, root.now).join("   ·   "))
				color: Kept.said ? Kept.wrong ? Theme.red : Theme.text : Theme.soft
			}
			Row {
				id: about
				anchors.right: parent.right; spacing: 6
				Label {
					height: 28
					rightPadding: 6
					text: root.row + 1 + " of " + root.items.length
					color: Theme.soft
					font { pixelSize: Theme.type.small; features: ({ tnum: 1 }) }
				}
				Button {
					honey: does
					text: "Folder"
					symbol: "folder_open"
					key: "O"
					implicitHeight: 28
					onPressed: Kept.openFolder(root.item)
				}
				// A pinned file stays in front of newer ones.
				Button {
					id: pins
					honey: does; implicitHeight: 28; enabled: root.can
					chosen: root.them.length > 0 && root.them.every(Kept.pinned)
					symbol: chosen ? "keep_off" : "keep"; text: chosen ? "Unpin" : "Pin"; key: "P"; onPressed: root.pin()
				}
			}
			Row {
				y: 48; spacing: 7
				Button {
					id: opens
					honey: does
					text: "Open"
					symbol: "open_in_new"
					key: "Enter"
					primary: true
					enabled: root.can
					onPressed: Kept.open(root.them)
				}
				Button {
					honey: does
					text: "Look"
					symbol: "zoom_out_map"
					key: "Space"
					enabled: root.item !== null
					onPressed: { root.picked = {}; root.large = true; }
				}
				Button { honey: does; text: root.copies; symbol: "content_copy"; key: "C"; enabled: root.can; onPressed: root.copy(false) }
				Button {
					honey: does
					visible: root.drawable && !root.armed
					text: "Edit"
					symbol: "draw"
					key: "E"
					onPressed: root.edit()
				}
				Button {
					id: bins
					honey: does
					text: root.armed ? "Again to put " + (root.many ? "all " + root.them.length : "it") + " in the bin" : "Bin"
					symbol: "delete"
					key: root.armed ? "" : "D"
					armed: root.armed
					enabled: root.can
					onPressed: root.binned()
				}
			}
		}
	}

	// --- Large: it grows out of the shelf to fill the widget.
	// A click beside the large one makes it small. A double click still opens it, although it shrinks away after the first click.
	MouseArea { anchors.fill: parent; enabled: root.large; onClicked: root.tapSheet() }
	Item {
		id: big
		readonly property var item: root.item
		readonly property real part: Math.max(0, grow.value)
		readonly property int roomH: root.insideHeight - 54
		readonly property bool reads: item !== null && Said.readable(item) && !item.coming
		readonly property var full: reads ? { w: root.insideWidth, h: roomH }
			: item?.w > 0 ? Said.fitted(Math.max(item.w, 320), Math.max(item.h, 320 * item.h / item.w), root.insideWidth, roomH)
			: { w: Math.round(roomH * Said.ratio(item)), h: roomH }
		readonly property real fromW: Said.LARGE * Said.ratio(item)
		readonly property real fromX: item
			? Said.start(root.sums, root.row, root.row, 1) + Said.shift(root.sums, root.row, 1, root.insideWidth)
			: 0
		// Its shape also flows from one file to the next.
		Spring { id: fw; to: big.full.w; enabled: grow.value > 0; feel: Water.flow }
		Spring { id: fh; to: big.full.h; enabled: grow.value > 0; feel: Water.flow }
		visible: part > 0.001
		x: fromX + ((root.insideWidth - fw.value) / 2 - fromX) * part
		y: 42 + 220 - Said.LARGE + ((roomH - fh.value) / 2 - (42 + 220 - Said.LARGE)) * part
		width: fromW + (fw.value - fromW) * part; height: Said.LARGE + (fh.value - Said.LARGE) * part
		Piece {
			id: near
			anchors.fill: parent; item: big.item; radius: Theme.round.card; visible: !big.reads || grow.value < 0.98
			// For a video or a document the preview Watari made; for a picture, the picture itself.
			whole: root.large && !big.reads && item?.picture && !item.coming ? Said.uri(item.type === "image" ? item.path : item.picture)
				: ""
			wide: Qt.size(big.full.w, big.full.h)
		}
		Loader {
			anchors.fill: parent
			active: root.large && big.reads
			opacity: Math.max(0, grow.value * 2 - 1)
			sourceComponent: FilePreview { file: big.item }
		}
		MouseArea {
			anchors.fill: parent; enabled: root.large
			onClicked: root.tapSheet()
			Steps { enabled: root.large; onStep: by => root.look(root.row + by) }
		}
	}
	Item {
		y: root.insideHeight - 44; width: root.insideWidth; height: 44
		opacity: Math.max(0, grow.value * 2 - 1); visible: opacity > 0
		enabled: root.large
		component Way: Press {
			property string symbol
			property color ink: Theme.soft
			width: 34; height: 34; y: 5
			Symbol { anchors.centerIn: parent; text: parent.symbol; size: 19; color: parent.ink }
		}
		Row {
			Way { symbol: "chevron_left"; aloud: "The one before"; opacity: root.row > 0 ? 1 : 0.35; onPressed: root.look(root.row - 1) }
			Way {
				id: nexts
				symbol: "chevron_right"
				aloud: "The next one"
				opacity: root.row < root.items.length - 1 ? 1 : 0.35
				onPressed: root.look(root.row + 1)
			}
		}
		Row {
			anchors.right: parent.right
			Way { symbol: "open_in_new"; aloud: "Open it"; enabled: root.can; onPressed: Kept.open(root.item) }
			Way { symbol: "content_copy"; aloud: "Copy it"; enabled: root.can; onPressed: root.copy(false) }
			Way {
				symbol: "delete"
				enabled: root.can
				lit: root.armed ? Theme.red : Theme.hover
				full: root.armed
				warns: root.armed
				aloud: root.armed ? "Again to delete it" : "Delete it"
				ink: root.armed ? Theme.base : Theme.soft
				onPressed: root.binned()
			}
			Way { id: smaller; symbol: "close_fullscreen"; aloud: "Smaller"; onPressed: root.large = false }
		}
		Title {
			height: 24; width: parent.width - 290
			horizontalAlignment: Text.AlignHCenter
			x: 145
			text: root.named(width)
		}
		Label {
			y: 24; height: 20; width: parent.width
			horizontalAlignment: Text.AlignHCenter
			text: root.armed ? "Again to put it in the bin" : Kept.said || Said.facts(root.item, root.now).join("   ·   ")
			color: root.armed ? Theme.red : Kept.said ? Kept.wrong ? Theme.red : Theme.text : Theme.soft
		}
	}

	// A file dropped here is copied to the downloads.
	DropArea {
		id: over
		anchors.fill: parent; enabled: !root.asking && !Kept.dragging; keys: ["text/uri-list"]
		// Accepted as a copy on every move: otherwise the drop never arrives.
		onEntered: d => d.accept(Qt.CopyAction)
		onPositionChanged: d => d.accept(Qt.CopyAction)
		onDropped: d => { Kept.take(d.getDataAsString("text/uri-list").split(/[\r\n]+/)); d.accept(Qt.CopyAction); }
		Rectangle {
			anchors { fill: parent; margins: 2 }
			visible: over.containsDrag; radius: Theme.round.card
			color: Theme.mix(Theme.base, Theme.accent, 0.14)
			opacity: 0.96
			border { width: 2; color: Theme.accent }
			Nothing { anchors.centerIn: parent; symbol: "download"; title: "Let go of it here"; text: "It is copied to your downloads." }
		}
	}

	Question {
		id: question
		width: parent.width; height: parent.height
		y: 26 * (1 - turn.value)
		opacity: Math.max(0, turn.value * 2 - 1); visible: opacity > 0; enabled: root.asking
	}
}
