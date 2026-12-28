import QtQuick
import QtQuick.Shapes as Draw
import Quickshell
import Quickshell.Wayland
import qs.parts
import qs.seseragi
import qs.shot
import "shot/choose.mjs" as Sums

// Over the screen before a recording. If only a part is wanted it is chosen first, as for a
// screenshot (shot/Choose.qml). Then three, two, one, in the middle of what will be recorded.
// Recording starts only after this window has faded out.
PanelWindow {
	id: root
	anchors { top: true; bottom: true; left: true; right: true }
	exclusionMode: ExclusionMode.Ignore
	WlrLayershell.layer: WlrLayer.Overlay
	WlrLayershell.namespace: "island-record"
	WlrLayershell.keyboardFocus: goes ? WlrKeyboardFocus.None : WlrKeyboardFocus.Exclusive
	mask: Region { item: root.goes ? null : keys }
	color: "transparent"

	readonly property bool choosing: Recorder.step === "choose"
	readonly property bool counting: Recorder.step === "count"
	// Closing, to begin or because it was cancelled.
	readonly property bool goes: !choosing && !counting
	readonly property bool ready: width === screen.width && height === screen.height
	onReadyChanged: if (ready) {
		const a = Recorder.area;
		choose.begin(
			a ? Sums.within({ x: a.x - screen.x, y: a.y - screen.y, width: a.w, height: a.h }, width, height, 1)
			: { x: 0, y: 0, width: width, height: height }
		);
		// Keep the offered part, whatever window the pointer is over. Tab begins with the window in use.
		choose.loose = false; choose.offer = -1;
	}
	readonly property var offers: {
		const mine = Desk.on(screen);
		return [
			...(Desk.ws[mine?.ws]?.wins ?? []).filter(w => w.w).sort((a, b) => (b.focus ?? false) - (a.focus ?? false)).map(
				w => Sums.within({ x: w.x - screen.x, y: w.y - screen.y, width: w.w, height: w.h }, width, height, 1)
			).filter(r => r.width >= 32 && r.height >= 32),
			{ x: 0, y: 0, width: width, height: height }];
	}

	// --- The count.
	property int beats: 3
	readonly property int beat: 700
	Timer {
		running: root.ready && root.counting
		interval: root.beat; repeat: true
		onTriggered: { if (root.beats > 1) { root.beats--; pop.from(1.35); } else Recorder.go(); }
	}

	Item {
		id: keys
		anchors.fill: parent
		focus: true
		Component.onCompleted: forceActiveFocus()
		Keys.onPressed: e => {
			e.accepted = true;
			if (root.goes) return;
			const enter = e.key === Qt.Key_Return || e.key === Qt.Key_Enter;
			if (enter && e.isAutoRepeat) return;
			if (e.key === Qt.Key_Escape) Recorder.cancel();
			else if (root.choosing) choose.key(e);
			else if (enter) Recorder.go();
		}
		Keys.onReleased: e => choose.released(e)
	}

	// --- Everything but the part is dimmed, and its outline turns red for the countdown.
	readonly property var leaving: [0.2, 0]
	Spring {
		id: dim
		to: !root.ready || root.goes ? 0 : root.choosing ? 0.5 : Recorder.whole ? 0.22 : 0.42
		feel: root.goes ? root.leaving : Water.still
		epsilon: 0.002
	}
	Spring {
		id: ring
		to: !root.ready || root.goes || Recorder.whole ? 0 : 1
		feel: root.goes ? root.leaving : Water.still
		epsilon: 0.003
	}
	Spring { id: red; to: root.choosing ? 0 : 1; feel: Water.calm; epsilon: 0.004; Component.onCompleted: from(root.choosing ? 0 : 1) }
	Choose {
		id: choose
		anchors.fill: parent
		on: root.ready && root.choosing; away: root.goes && Recorder.step === ""
		offers: root.offers; quick: false
		color: Theme.mix(Theme.accent, Theme.red, red.value)
		// The whole screen has nothing round it to dim, so it is dimmed itself.
		dim: dim.value; within: Recorder.whole ? dim.value : 0; ring: ring.value
		onPartChanged: if (begun && root.choosing) Recorder.take(Sums.within(part, root.width, root.height, 1, 32))
		onTaken: Recorder.count()
	}
	Plate {
		anchors.fill: parent
		edge: choose.foot; brow: choose.brow; spare: 30; middle: choose.light.headX; part: choose.light.headW * 2
		shown: root.ready && root.choosing && !choose.pressed
		wide: help.width + 24
		Hints {
			id: help
			anchors.centerIn: parent
			room: root.width - 80
			keys: [
				["Drag", "Draw it"], ["Tab", "Next window"], ["← ↑ ↓ →", "Move"], ["Shift", "Size"], ["Alt", "To the next edge"],
				["Enter", "Record this"], ["Esc", "Not now"]
			]
		}
	}

	// Three, two, one.
	Item {
		id: dial
		readonly property real side: 148
		visible: opacity > 0
		x: Math.max(12, Math.min(root.width - side - 12, choose.light.headX - side / 2))
		y: Math.max(12, Math.min(root.height - side - 48, choose.light.headY - side / 2))
		width: side; height: side
		opacity: Math.max(0, Math.min(1, there.value)); scale: 0.8 + 0.2 * there.value
		Spring { id: there; to: root.ready && root.counting ? 1 : 0; feel: root.goes ? root.leaving : Water.drop; epsilon: 0.004 }
		Rectangle { anchors.fill: parent; radius: width / 2; color: Theme.base; border { width: 1; color: Theme.alpha(Theme.text, 0.1) } }
		Spring {
			id: arc
			to: root.choosing ? 1 : (root.beats - 1) / 3
			feel: [root.beat / 1000, 0]
			epsilon: 0.002
			Component.onCompleted: from(1)
		}
		Draw.Shape {
			anchors.fill: parent
			preferredRendererType: Draw.Shape.CurveRenderer
			Draw.ShapePath {
				fillColor: "transparent"; strokeColor: Theme.red; strokeWidth: 5; capStyle: Draw.ShapePath.RoundCap
				PathAngleArc {
					centerX: dial.side / 2
					centerY: dial.side / 2
					radiusX: dial.side / 2 - 9
					radiusY: radiusX
					startAngle: -90
					sweepAngle: 360 * Math.max(0, Math.min(1, arc.value))
				}
			}
		}
		Figure {
			anchors.centerIn: parent
			text: root.beats
			size: Theme.type.hero
			still: true
			scale: pop.value
			Spring { id: pop; to: 1; feel: Water.drop; epsilon: 0.003 }
		}
		Rectangle {
			anchors { horizontalCenter: parent.horizontalCenter; top: parent.bottom; topMargin: 10 }
			width: off.width + 24; height: off.height + 12; radius: height / 2; color: Theme.base
			Hints { id: off; x: 12; y: 6; keys: [["Enter", "Now"], ["Esc", "Not now"]] }
		}
	}

	// Nothing of it is left on the screen.
	readonly property bool clear: goes && dim.value === 0 && ring.value === 0 && there.value === 0
	onClearChanged: if (clear) Qt.callLater(Recorder.away)
}
