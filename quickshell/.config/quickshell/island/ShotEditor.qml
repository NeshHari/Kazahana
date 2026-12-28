import QtQuick
import Quickshell
import Quickshell.Wayland
import qs.parts
import qs.seseragi
import qs.shot
import "shot/choose.mjs" as Sums

// The screenshot editor, over the whole screen. First you choose the part to keep
// (shot/Choose.qml), then you draw on it (shot/Draw.qml), and the copied or saved picture flies
// into the island. All steps share the same few springs, so each can be reversed halfway. Escape
// goes back one step, and asks before it throws marks away.
//
// Shots makes this window ahead of time, hidden and without a picture.
PanelWindow {
	id: root
	property string file
	// "edit"; "save" saves the part as soon as it is chosen; "last" saves the same part as last time.
	property string way: "edit"
	// Where a picture from the shelf lies on the screen. It is the chosen part from the start.
	property var laid: null

	anchors { top: true; bottom: true; left: true; right: true }
	exclusionMode: ExclusionMode.Ignore
	WlrLayershell.layer: WlrLayer.Overlay
	WlrLayershell.namespace: "island-shot"
	readonly property bool mine: begun && !gone
	// Not before the picture is taken: a window that loses the keyboard looks different, and that
	// would be in the screenshot. Then at once, so that fast typing is not lost.
	WlrLayershell.keyboardFocus: file && !gone ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
	mask: Region { item: root.mine ? keys : null }
	color: "transparent"

	// The picture has loaded, and the window has the size of its screen.
	readonly property bool ready: draw.ready && width === screen.width && height === screen.height
		&& Math.abs(draw.dots.width / dense - width) < 2
	// Screen pixels per unit here; everything stays on whole pixels.
	readonly property real dense: devicePixelRatio

	// --- Its steps.
	property bool choosing: true
	// Closing without a picture. `gone` is that, or closing with one.
	property bool sinks: false
	readonly property bool gone: sinks || draw.leaving !== ""
	// Writing the picture blocks drawing for a moment, so the closing animation only starts after it.
	readonly property bool goes: sinks || draw.written
	readonly property var part: choose.part
	// The part before cropping again, for Escape.
	property var before: null
	readonly property var offers: {
		const here = Desk.on(screen), all = Desk.ws[here?.ws]?.wins ?? [];
		const list = all.filter(w => w.w).sort((a, b) => (b.focus ?? false) - (a.focus ?? false))
			.map(
				w => Sums.within({ x: w.x - screen.x, y: w.y - screen.y, width: w.w, height: w.h }, width, height, dense)
			).filter(r => r.width > 8 && r.height > 8);
		return [...list, { x: 0, y: 0, width: width, height: height }];
	}
	function chosen() {
		if (way === "save") { draw.finish("save"); return; }
		if (!before) Sounds.play("press");
		choosing = false; before = null;
	}
	function back() {
		if (choosing && before) { choose.run(before); choosing = false; before = null; }
		else if (choosing) sink();
		else if (!draw.back()) { choosing = true; before = null; choose.loose = false; }
	}
	// Fades back into the screen. Asked for again before it has gone, it comes back.
	function sink() { sinks = true; if (Water.reduced) Shots.close(); }
	function rise(): bool { if (!sinks) return false; sinks = false; choosing = true; return true; }

	// Keys pressed before the picture was ready, played back when it is.
	property var early: []
	function press(e: var) {
		// Ignore key repeat here: holding Enter a little long would take the part and copy it in one go.
		if (e.isAutoRepeat && [Qt.Key_Return, Qt.Key_Enter, Qt.Key_Escape].includes(e.key)) return;
		if (e.key === Qt.Key_Escape) back();
		else e.accepted = choosing ? choose.key(e) : draw.key(e);
	}
	// The keyboard focus has arrived here at least once.
	property bool heard: false
	readonly property bool hears: keys.Window.active
	onHearsChanged: if (hears) heard = true

	// For the check, put into words only when it asks: with a long line in it that is a lot.
	function says(): string { return !begun || !heard ? "" : JSON.stringify({
		choosing: choosing, part: [part.x, part.y, part.width, part.height], tool: draw.tool, asking: draw.asking,
		active: draw.active, marks: draw.marks.map(m => [m.kind, m.x, m.y, m.w, m.h, m.size, m.text]), sinks: sinks, leaving: draw.leaving,
		choose: choose.says, plate: plate.shown,
		more: draw.marks, ground: draw.ground, grip: draw.grip, said: draw.said, lines: draw.lines, edges: draw.edges, style: draw.style,
		mine: draw.mine, waits: draw.waits }); }

	Item {
		id: keys
		anchors.fill: parent
		focus: true
		Component.onCompleted: forceActiveFocus()
		Keys.onPressed: e => {
			e.accepted = true;
			// The picture may never be ready, and this has the whole keyboard.
			if (!root.begun && e.key === Qt.Key_Escape) Shots.close();
			else if (!root.begun)
				root.early.push({ key: e.key, modifiers: e.modifiers, text: e.text, isAutoRepeat: e.isAutoRepeat, accepted: true });
			else if (root.mine) root.press(e);
		}
		Keys.onReleased: e => choose.released(e)
	}

	// Fades into the live screen, which may have changed meanwhile.
	Item {
		anchors.fill: parent
		opacity: !root.begun ? 0 : root.goes ? Math.min(1, dim.value / 0.3) : 1
		Draw {
			id: draw
			anchors.fill: parent
			file: root.file; dense: root.dense; drawing: root.begun && !root.sinks && !root.choosing
			part: Qt.rect(root.part.x, root.part.y, root.part.width, root.part.height)
			onCrop: { root.before = root.part; root.choosing = true; choose.loose = false; }
			onDone: root.sink()
			onLeavingChanged: if (leaving) { Sounds.play("take"); Shots.keep(root.screen, root.part); }
			onWrittenChanged: root.leave()
		}
	}

	Spring {
		id: dim
		to: !root.begun || root.goes ? 0 : root.choosing ? 0.5 : 0.62
		feel: Water.still
		epsilon: 0.002
		onSettled: if (root.sinks && value === 0) Shots.close()
	}
	// 1: the part is lifted out of the picture to be drawn on.
	Spring { id: lifted; to: root.begun && !root.goes && !root.choosing ? 1 : 0; feel: Water.calm; epsilon: 0.003 }
	Spring { id: ring; to: root.begun && !root.goes ? root.choosing ? 1 : 0.45 : 0; feel: Water.still; epsilon: 0.003 }
	Choose {
		id: choose
		anchors.fill: parent
		on: root.mine && root.choosing; away: root.sinks
		dense: root.dense; offers: root.offers; picture: draw; last: Shots.last(root.screen); found: Shots.found(root.dense)
		dim: dim.value; lift: lifted.value; ring: ring.value
		visible: root.begun && (!root.goes || dim.value > 0)
		onTaken: root.chosen()
	}

	// A picture on a ground must stay visible while it flies: a hidden item does not draw its layers.
	Over {
		draw: draw; anchors.fill: parent
		visible: draw.drawing && (!draw.leaving || draw.laid !== null)
		opacity: root.goes ? Math.min(1, dim.value / 0.6) : 1
	}

	// The hints while choosing, the tools while drawing.
	Plate {
		id: plate
		// Above the picture that flies out, not behind it.
		z: 1
		anchors.fill: parent
		// On its background the picture is shown in the middle of the screen, above the plate.
		low: !root.choosing && draw.tool === "ground"
		edge: choose.foot; brow: choose.brow; spare: root.choosing ? 30 : 0; middle: low ? width / 2 : choose.light.headX; part: choose.light.headW * 2
		shown: root.begun && !root.goes && !choose.pressed && !draw.busy
		// All tools stay within reach on a screen on its side: they are drawn smaller there. The plate keeps 32 on either side.
		readonly property real fits: Math.min(1, (width - 64) / Math.max(1, tools.width))
		wide: root.choosing ? line.width : tools.width * fits
		tall: root.choosing ? 52 : tools.height * fits
		// One fades out, the other in, while the plate changes size.
		Spring { id: turn; to: root.choosing ? 0 : 1; feel: Water.snap; epsilon: 0.004; Component.onCompleted: from(root.choosing ? 0 : 1) }
		Row {
			id: line
			enabled: root.choosing; opacity: Math.max(0, 1 - 2 * turn.value); visible: opacity > 0
			anchors.horizontalCenter: parent.horizontalCenter
			height: 52; spacing: 16
			Item { width: 0; height: 1 }
			Hints {
				anchors.verticalCenter: parent.verticalCenter
				room: Math.max(300, root.width - 280)
				keys: [
					["Drag", "Draw it"], ["Tab", "Next window"], ["← ↑ ↓ →", "Move"], ["Shift", "Size"], ["Alt", "To the next edge"],
					...(choose.last ? [["R", "As last time"]] : []), ["Esc", root.before ? "As it was" : "Not now", root.back]
				]
			}
			Button {
				anchors.verticalCenter: parent.verticalCenter; height: 38
				rest: "transparent"
				symbol: "check"
				text: root.way === "save" ? "Save" : "Take this"
				key: "Enter"
				onPressed: root.chosen()
			}
		}
		Tools {
			id: tools
			draw: draw
			enabled: !root.choosing; opacity: Math.max(0, 2 * turn.value - 1); visible: opacity > 0
			anchors.horizontalCenter: parent.horizontalCenter
			// Without `drawnAt`: the width of the symbols would change with it, and the scale with that, for ever.
			transformOrigin: Item.Top; scale: plate.fits
		}
	}

	// --- Closing.
	// With its ground, if it has one.
	function leave() {
		if (draw.laid) flight.go(draw.laid, draw.laidAt, dense, Qt.rect(0, 0, draw.laid.width, draw.laid.height));
		else flight.go(draw, Qt.rect(part.x, part.y, part.width, part.height), dense);
	}
	Leave { id: flight; anchors.fill: parent; onLanded: root.flown = true }
	// The window closes once the picture is written and has arrived.
	property bool kept: false
	property bool flown: false
	readonly property bool over: kept && flown && (!flight.moving || Shots.next !== "")
	onOverChanged: if (over) Qt.callLater(Shots.close)

	// Starts with the window in use, once the size of the screen is known.
	property bool begun: false
	onReadyChanged: if (ready) Qt.callLater(begin)
	function begin() {
		if (begun || !ready) return;
		if (laid) choosing = false;
		const last = way === "last" ? Shots.last(screen) : null;
		choose.begin(laid ? choose.fits(laid) : last ? choose.fits(last) : offers[0]);
		begun = true;
		if (last) draw.finish("save");
		else {
			if (way === "last") way = "save";
			for (const e of early) if (mine) press(e);
		}
	}
}
