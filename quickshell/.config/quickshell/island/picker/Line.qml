import QtQuick
import qs
import qs.parts
import qs.seseragi

// One row of a list that is filtered by typing. The best match comes first and large, a sum
// as a big number; the rows below it are small.
MouseArea {
	id: root
	required property var modelData
	required property int index
	// "launcher", "clipboard" or "menu".
	property string kind: "launcher"
	property bool large: false
	// How far it has come in, 0 to 1.
	property real came: 1
	// Enter was pressed once on something dangerous; it takes a second press.
	property bool asking: false
	// Ctrl D was pressed once; a second press forgets this copy.
	property bool leaving: false
	property var row: modelData
	// Something stands in it.
	property bool there: true
	// The list keeps it for later. It is not drawn then, but would still count as being in sight, for a reader of the screen too.
	property bool kept: false
	ListView.onPooled: kept = true
	ListView.onReused: kept = false
	readonly property bool on: ListView.isCurrentItem
	readonly property bool sum: !!row.sum
	readonly property bool clip: kind === "clipboard"
	readonly property bool plain: kind === "menu"
	// The pointer is over it, at this point of the screen.
	signal looked(at: point)
	signal chosen()

	width: ListView.view?.width ?? 0
	visible: there && !kept
	height: !there ? 0 : large ? 94 : clip ? 56 + (gap.item?.room ?? 0) : plain ? 42 : 46
	cursorShape: Qt.PointingHandCursor
	hoverEnabled: true
	// Also fires when the list scrolls under a resting pointer; the receiver tells them apart.
	onPositionChanged: e => looked(mapToItem(null, e.x, e.y))
	onClicked: chosen()
	opacity: came
	// It gives a little when pressed, and its highlight with it.
	scale: give.value
	Spring { id: give; to: root.pressed && root.containsMouse ? 0.985 : 1; epsilon: 0.0005; feel: to < 1 ? Water.snap : Water.honey }
	transform: Translate { y: (1 - root.came) * 14 }

	readonly property bool warns: asking || leaving
	readonly property color ink: warns ? Theme.base : Theme.text
	Danger {
		anchors.fill: seat; radius: Theme.round.card; opacity: red.value; visible: opacity > 0
		Spring { id: red; to: root.warns ? 1 : 0; feel: Water.snap; epsilon: 0.005 }
	}

	Token {
		id: token
		visible: !root.plain && !root.clip && !(root.sum && root.large) && !root.warns
		readonly property real side: root.large ? 54 : 30
		x: root.large ? 20 : 12; anchors.verticalCenter: parent.verticalCenter
		width: side; height: side; row: root.row
		scale: lift.value
		readonly property real drawnAt: lift.to
		Spring { id: lift; to: root.on ? 1 : 0.92; feel: Water.drop; epsilon: 0.004 }
	}
	Symbol {
		visible: root.asking && !root.plain; x: token.x; width: token.width; height: root.height
		text: "warning"
		size: root.large ? 32 : 20
		color: root.ink
	}
	readonly property real textX: root.plain ? 14 : token.x + token.width + (root.large ? 18 : 13)

	// Small: the name, and what it is at the end of the row.
	Label {
		visible: !root.large && !root.clip
		x: root.textX; height: parent.height
		width: parent.width - x - 16 - (about.text ? about.width + 14 : 0)
		text: root.row.name; color: root.ink
		font.pixelSize: Theme.type.lead
	}
	Label {
		id: about
		visible: !root.large && !root.clip
		anchors { right: parent.right; rightMargin: 16 }
		height: parent.height; width: Math.min(implicitWidth, 250)
		text: root.asking ? "Enter again to " + root.row.danger : root.row.about ?? ""
		color: root.asking ? Theme.base : root.on ? Theme.soft : Theme.faint
		font {
			pixelSize: Theme.type.small
			weight: root.asking ? Font.Medium : Font.Normal
			features: Object.assign({}, Theme.features, { tnum: 1 })
		}
	}

	// In the clipboard.
	Loader {
		id: copy
		active: root.clip
		y: root.height - height; width: parent.width; height: 56
		sourceComponent: Clipping { row: root.row; on: root.on; leaving: root.leaving }
	}
	// The rows above it that were just forgotten, closing up.
	property var parted: []
	Loader {
		id: gap
		active: root.parted.length > 0
		width: parent.width
		sourceComponent: Parted { of: root.parted }
	}
	// What the highlight lies under: the row without the closing ones above it.
	readonly property Item seat: clip ? copy : root

	// Large: the best match.
	Loader {
		active: root.large
		anchors.fill: parent
		sourceComponent: Item {
			readonly property real wide: verb.visible ? verb.x - 16 : width - 16
			Item {
				visible: !root.sum
				x: root.textX; width: parent.wide - x; height: parent.height
				Title {
					y: root.row.about || root.asking ? 21 : 33; height: 28; width: parent.width
					text: root.row.name
					size: Theme.type.title
					color: root.ink
				}
				Label {
					y: 51; height: 20; width: parent.width
					text: root.asking ? "Enter again to " + root.row.danger : root.row.about ?? ""
					color: root.asking ? Theme.base : Theme.soft; font.weight: root.asking ? Font.Medium : Font.Normal
				}
			}
			Item {
				id: worked
				visible: root.sum
				readonly property var got: root.row.sum ?? {}
				x: 22; width: parent.wide - x; height: parent.height
				Figure {
					id: figure; y: 8; height: 52
					text: worked.got.shown ?? ""
					size: text.length > 20 ? Theme.type.title : text.length > 13 ? Theme.type.figure : Theme.type.large
				}
				Title {
					anchors { baseline: figure.baseline; left: figure.right; leftMargin: 10 }
					text: worked.got.unit ?? ""
					size: Theme.type.title
					color: Theme.mark
					width: Math.min(implicitWidth, parent.width - figure.width - 10)
				}
				Label { y: 62; height: 18; width: parent.width; text: worked.got.note || root.row.line || ""; color: Theme.soft }
			}
			Row {
				id: verb
				visible: !!root.row.verb
				anchors { right: parent.right; rightMargin: 18 }
				height: parent.height; spacing: 8
				opacity: root.on ? 1 : 0.45
				Label {
					height: parent.height
					text: root.asking ? "" : root.row.verb ?? ""
					color: Theme.soft
					font.pixelSize: Theme.type.small
				}
				Hero {
					on: root.on && !root.asking; rest: Theme.surface
					anchors.verticalCenter: parent.verticalCenter
					width: cap.implicitWidth + 16; height: 24; radius: Theme.round.inner
					Label {
						id: cap; anchors.centerIn: parent
						text: "Enter"
						color: root.on && !root.asking ? Theme.overAccent : Theme.soft
						font { pixelSize: Theme.type.small; weight: Font.DemiBold }
					}
				}
			}
		}
	}
}
