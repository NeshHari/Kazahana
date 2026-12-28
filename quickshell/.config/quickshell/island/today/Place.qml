import QtQuick
import qs
import qs.parts
import qs.seseragi

// A card of Today. `slot` is its place from layout.mjs, or null while it has nothing
// to show. The card flows from one place to the next. Without a place it fades out where
// it was, and it fades in again straight at its new one.
Card {
	id: root
	property var slot: null
	property var at: ({ x: 0, y: 220, w: 224, h: 100, tall: false, column: 0 })
	readonly property bool tall: at.tall
	readonly property bool wide: at.w > 500
	// No animation while the widget is being made.
	property bool ready: false
	// Nor while the widget is out of sight: a first notice makes room for its card, and that would be worked out at each step.
	readonly property bool moves: ready && (parent?.visible ?? false)
	property bool had: false
	// The arrows have chosen the whole card.
	property bool marked: false
	signal go()
	// The right button: the same as Space.
	signal quick()
	// The width that buttons in the upper corner need, kept clear of the note.
	property real spare: 0
	// The name and symbol in the header, and a note on its right. Without a name, no header.
	property string name: ""
	property string sign: ""
	property string note: ""
	pad: 0
	wave: at.column
	onSlotChanged: place()
	Component.onCompleted: { place(); Qt.callLater(() => root.ready = true); }
	function place() {
		if (slot) {
			const turned = slot.tall !== at.tall;
			at = slot;
			if (!had || !moves) { left_.from(at.x); top_.from(at.y); wide_.from(at.w); high.from(at.h); }
			else if (turned) fresh.from(0);
		}
		had = !!slot;
	}
	x: left_.value; y: top_.value; width: wide_.value; height: high.value
	Spring { id: left_; to: root.at.x; feel: Water.flow; enabled: root.moves }
	Spring { id: top_; to: root.at.y; feel: Water.flow; enabled: root.moves }
	Spring { id: wide_; to: root.at.w; feel: Water.flow; enabled: root.moves }
	Spring { id: high; to: root.at.h; feel: Water.flow; enabled: root.moves }
	Spring { id: here; to: root.slot ? 1 : 0; feel: Water.flow; epsilon: 0.004; enabled: root.moves }
	Spring { id: fresh; to: 1; value: 1; feel: Water.still; epsilon: 0.004 }
	opacity: Math.max(0, Math.min(1, here.value)); visible: opacity > 0
	scale: 0.94 + 0.06 * here.value
	enabled: slot !== null
	body.opacity: fresh.value
	body.clip: wide_.moving || high.moving
	Edge { parent: root; z: 5; on: root.marked }
	Row {
		x: 12; y: 9; height: 22; spacing: 7; visible: root.name !== ""
		Symbol { height: 22; text: root.sign; size: 17; color: root.tone.a > 0 ? Theme.readable(root.tone, 4.5) : Theme.soft }
		// HabitsCard shows the name of a habit here, which may be long.
		Title { height: 22; text: root.name; width: Math.max(0, Math.min(implicitWidth, root.width - 62 - root.spare - noted.width)) }
	}
	Label {
		id: noted; x: root.width - width - 14 - root.spare; y: 9; height: 22
		visible: root.name !== ""
		text: root.note
		color: Theme.soft
		font.pixelSize: Theme.type.small
	}
	MouseArea {
		x: -root.body.x; y: -root.body.y; width: root.width; height: root.height
		cursorShape: Qt.PointingHandCursor
		acceptedButtons: Qt.LeftButton | Qt.RightButton
		onClicked: e => { if (e.button === Qt.RightButton) root.quick(); else root.go(); }
	}
}
