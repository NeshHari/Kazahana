import QtQuick
import qs
import qs.parts
import qs.seseragi

// What the island shows at rest: the time, and the date beside it (parts/Moment.qml). For a moment after the layout
// or the pointer changes, that stands in the place of the date, and when the lock gave up that does, until it
// works. The time never moves: what is longer than the date gets as much room on the other side. `width` is the
// goal at once, and the island gets there on a spring.
Item {
	id: root
	property bool upright: false
	property bool here: true
	property string layout: ""
	property int windows: 1
	property real screenWidth: 1920
	readonly property bool tells: !!Desk.flash && here && !upright
	property string flash: ""
	property bool points: false
	readonly property string says: Desk.flash
	onSaysChanged: hear()
	Component.onCompleted: hear()
	function hear() { if (says) { points = Desk.flashOf === "pointer"; flash = says; } }
	// How long it is along the bar with only the time and the date.
	readonly property real whole: upright ? moment.implicitHeight : 2 * Math.ceil(moment.implicitWidth / 2)
	// Where the middle of the time is, for the check.
	readonly property real middle: upright ? moment.middle : moment.x + moment.clockWidth / 2
	readonly property real beside: tells ? told.width : Guard.lockFailed ? cry.width : 0
	width: upright ? 34 : whole + 2 * Math.ceil(Math.max(0, beside - moment.page.width))
	height: upright ? whole : 34
	// The same spring as the island's own `wide` in Bar.qml, so that they move together.
	Spring { id: wide; to: root.width; feel: Water.calm }
	Spring { id: turn; to: root.tells ? 1 : 0; feel: Water.snap; epsilon: 0.01 }
	Spring { id: lost; to: Guard.lockFailed ? 1 : 0; feel: Water.snap; epsilon: 0.01 }
	// The old is gone before the new can be read.
	readonly property real dated: Math.max(0, 1 - 2 * Math.max(turn.value, lost.value))
	readonly property real place: moment.x + moment.page.x

	Moment {
		id: moment
		x: (root.width - width) / 2
		width: root.upright ? 34 : root.whole
		shape: root.upright ? "standing" : "lying"
		time: Activities.time
		dated: root.dated
	}

	// The lock gave up: a page like the date's, in red.
	Rectangle {
		id: cry
		opacity: Math.max(0, 2 * lost.value - 1) * Math.max(0, 1 - 2 * turn.value); visible: opacity > 0.01
		x: root.place; y: moment.page.y
		width: root.upright ? moment.page.width : words.x + words.width + 8; height: moment.page.height
		radius: moment.round; color: Theme.mix(Theme.raised, Theme.red, Theme.dim)
		Symbol {
			x: root.upright ? (cry.width - width) / 2 : 5
			y: root.upright ? 2 : (cry.height - height) / 2
			text: "lock_open"
			size: 16
			color: Theme.red
		}
		Label {
			id: words
			x: root.upright ? (cry.width - width) / 2 : 25; y: root.upright ? 18 : (cry.height - height) / 2
			text: root.upright ? "Can’t\nlock" : "Can’t lock"; horizontalAlignment: Text.AlignHCenter; lineHeight: root.upright ? 0.85 : 1
			color: Theme.red; font.weight: Font.Bold; elide: Text.ElideNone
			font.pixelSize: root.upright ? Theme.type.note : Theme.type.body
		}
	}

	Row {
		id: told
		x: root.place
		// Seen only where there is island below it already.
		opacity: Math.max(0, turn.value * 2 - 1) * Math.max(0, Math.min(1, (root.width / 2 + wide.value / 2 - x - width + 12) / 10))
		visible: opacity > 0.01
		height: 34; spacing: 8
		// The layouts Super+Space goes through, and which of them this is.
		readonly property var round: ["Column", "Accordion"].includes(root.flash) || root.flash === "Tabs" && root.screenWidth <= 1080
			? ["Column", "Accordion", "Tabs"]
			: ["Tall", "BSP", "Tabs"]
		Shape {
			visible: !root.points; anchors.verticalCenter: parent.verticalCenter; width: 22
			height: 16
			layout: root.layout || root.flash
			windows: root.windows
			color: Theme.mark
		}
		// The pointers as they look, and the one that is on.
		Row {
			visible: root.points
			height: parent.height; spacing: 2
			Repeater {
				model: root.points ? Pointers.styles : []
				Item {
					id: tip
					required property var modelData
					width: 28; height: parent.height
					Spring { id: taken; to: Pointers.choice === tip.modelData[0] ? 1 : 0; feel: Water.drop; epsilon: 0.005 }
					Photo {
						anchors.centerIn: parent; width: 26; height: 26
						scale: 0.72 + 0.28 * taken.value
						opacity: 0.4 + 0.6 * Math.max(0, Math.min(1, taken.value))
						source: Pointers.picture(tip.modelData[0])
					}
					Rectangle {
						anchors.horizontalCenter: parent.horizontalCenter; y: parent.height - 3
						width: 14 * taken.value; height: 2; radius: 1
						color: Theme.mark
						opacity: Math.max(0, Math.min(1, taken.value))
					}
				}
			}
		}
		Label { text: root.flash; width: Math.min(implicitWidth, 200); height: parent.height; color: Theme.mark; font.weight: Font.Medium }
		Row {
			anchors.verticalCenter: parent.verticalCenter
			visible: !root.points && told.round.includes(root.flash)
			spacing: 4
			Repeater {
				model: told.round
				Rectangle {
					required property string modelData
					readonly property bool on: modelData === root.flash
					Spring { id: dot; to: parent.on ? 14 : 5; feel: Water.flow }
					width: dot.value; height: 5; radius: 2.5
					color: on ? Theme.accent : Theme.faint
				}
			}
		}
	}
}
