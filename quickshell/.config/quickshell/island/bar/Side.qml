import QtQuick
import qs
import qs.parts
import qs.seseragi

// A drop that leaves one end of the island with an activity in it, and is taken in again. Its far
// side leaves first and comes back last, so it is drawn out on the way; both ends are springs, so
// it can turn round anywhere. Its content changes only while it is inside.
Item {
	id: root
	// The activity it should hold, "" for none.
	property string want: ""
	// Everything is taken into the island: a panel opens.
	property bool joined: false
	property bool upright: false
	// After the island (right, below) or before it, and where that end of it is.
	property bool after: true
	property real edge: 0
	// Where the island lies across: its y in the top bar, its x in the left one.
	property real across: 0
	property real room: 9999
	// The room it takes from its neighbours.
	readonly property real takes: want ? activity.length + 2 * gap : 0
	readonly property int gap: 7
	// The room the ends of the bar have to leave it. A timer in its last minute is looked at: its digits come before
	// what else could stand there. Otherwise it makes do with what is left.
	readonly property real keeps: want === "timer" && kind === "timer" && Activities.last ? Math.ceil(activity.least) + 2 * gap + 4 : 0
	readonly property bool small: out && activity.small

	property string kind: ""
	readonly property bool out: want !== "" && want === kind && !joined
	onWantChanged: turn()
	Component.onCompleted: turn()
	function turn() {
		if (kind !== want && front.value < 0.02 && !front.moving && !back.moving) { kind = want; if (want) long.from(activity.length); }
	}
	// turn() is called later: with less motion the springs settle in the moment `out` changes.
	Spring {
		id: front
		to: root.out ? 1 : 0
		feel: root.out ? [0.44, 0.05] : [0.34, 0]
		epsilon: 0.002
		onSettled: Qt.callLater(root.turn)
	}
	Spring { id: back; to: root.out ? 1 : 0; feel: root.out ? [0.6, 0.03] : [0.24, 0]; epsilon: 0.002; onSettled: Qt.callLater(root.turn) }
	Spring { id: long; to: activity.length; feel: Water.flow }
	// Not on its way in: a click that opens a panel takes the drop from under the pointer.
	readonly property bool pointed: out && over.containsMouse
	Spring { id: lit; to: pointed ? 1 : 0; feel: Water.still; epsilon: 0.01 }
	Spring { id: push; to: root.pointed && over.pressed ? 1 : 0; feel: Water.snap; epsilon: 0.01 }
	// Under the pointer it swells a little to all sides, as the island beside it does.
	Spring { id: swell; to: root.pointed && !over.pressed ? 1.5 : 0; feel: Water.drop; epsilon: 0.05 }
	readonly property bool moving: front.moving || back.moving
	// How much of the clock is seen: a panel that opens covers it, and the text here.
	property real clear: 1
	// How much of its text is seen.
	readonly property real told: Math.max(0, Math.min(1, (front.value - 0.4) / 0.5))
	readonly property real seen: told * clear
	// How far from the island's end each of its own ends is.
	readonly property real near: -27 + (gap + 27) * back.value
	readonly property real far: Math.max(near + 20, -4 + (gap + long.value + 4) * front.value)
	readonly property real thick: 22 + 12 * Math.max(0, Math.min(1, front.value * 1.6))
	readonly property real start: after ? edge + near : edge - far
	readonly property real size: far - near

	x: (upright ? across + (34 - thick) / 2 : start) - swell.value
	y: (upright ? start : across + (34 - thick) / 2) - swell.value
	width: (upright ? thick : size) + 2 * swell.value
	height: (upright ? size : thick) + 2 * swell.value
	visible: front.value > 0.002 || back.value > 0.002
	readonly property rect box: visible ? Qt.rect(x, y, width, height) : Qt.rect(0, 0, 0, 0)
	// It clings to the island only on the way. Inside it must not, or the island's edge would bulge.
	readonly property real reach: 30 * Math.max(0, Math.min(1, front.value * 5)) * Math.max(0, Math.min(1, (1 - back.value) * 4))
	Tint { id: ground; enabled: root.out; to: activity.tinted(Theme.base) }
	// Lit as the signs and workspaces beside it are, and with its own tint kept.
	Tint { id: bright; enabled: root.out; to: activity.tinted(Theme.hover) }
	readonly property color tone: Theme.mix(ground.value, bright.value, 0.8 * lit.value + 0.2 * push.value)

	// The bar is not to be seen: something has the whole screen.
	property bool away: false
	clip: true
	// How far the song is, and how it sounds. In the left bar, and where there is only room for the
	// cover, it stands in the drop and rises; else it lies below the title.
	Loader {
		active: root.kind === "music"
		anchors.fill: parent; anchors.margins: 1
		opacity: root.told * (0.5 + 0.5 * activity.awake)
		sourceComponent: SongWater {
			objectName: "bar"
			tone: Music.tint
			value: Activities.part
			pace: Activities.pace
			upright: root.upright || activity.small
			live: root.out && !root.away
		}
	}
	Activity {
		id: activity
		readonly property real along: (root.after ? root.edge + root.near : root.edge - root.near - long.value) - root.start + swell.value
		x: root.upright ? (root.width - 34) / 2 : along
		y: root.upright ? along : (root.height - 34) / 2
		kind: root.kind; upright: root.upright; room: root.room - 2 * root.gap - 4; hover: root.pointed; seen: root.out
		opacity: root.seen
		transformOrigin: Item.Center
		scale: 1 - 0.05 * push.value
	}
	MouseArea {
		id: over
		// Outside the drop, which cuts off what goes past it: this goes as far as the edge of the screen (Sign.qml).
		parent: root.parent
		anchors { fill: root; topMargin: root.upright ? 0 : -8; leftMargin: root.upright ? -8 : 0 }
		enabled: root.out
		hoverEnabled: true; cursorShape: Qt.PointingHandCursor
		onContainsMouseChanged: if (root.kind === "timer") Activities.hold(containsMouse)
		acceptedButtons: Qt.LeftButton | Qt.RightButton
		onClicked: e => e.button === Qt.RightButton ? Activities.quick(root.kind) : Activities.press(root.kind)
		property double then: 0
		Notches { id: songs }
		onWheel: e => {
			const by = songs.up(e);
			if (root.kind !== "music" || !by || Date.now() - then < 400) return;
			then = Date.now();
			if (by < 0) Music.next(); else Music.previous();
		}
	}
}
