import QtQuick
import qs
import qs.parts
import qs.seseragi

// Which desktop this is, where there is more than one. Along the top its name. The bar on the left is too narrow
// for a name, and one turned on its side is hard to read: there its first letter stands upright, and the rest of
// the name comes out of it to the right, over the windows, when one has just arrived and under the pointer.
// Not in the display face: its round letters close up at this size. A click opens the desktops.
Item {
	id: root
	property bool upright: false
	// It has just been arrived at: in the accent, so that it is seen, and then as quiet as the rest.
	property bool fresh: false
	// Whole pixels, or all that stands after it would lie between two.
	readonly property real wants: upright ? 28 : Math.ceil(name.implicitWidth)
	readonly property bool told: upright && (fresh || area.containsMouse)
	width: upright ? 34 : wants; height: upright ? 28 : 34
	Spring { id: lit; to: root.fresh ? 1 : 0; feel: Water.calm; epsilon: 0.004 }
	// Under the pointer its ground answers, as that of its neighbours does, and more so when pressed.
	Spring { id: near; to: !area.containsMouse ? 0 : area.pressed ? 1 : 0.8; feel: Water.still; epsilon: 0.01 }
	Spring { id: out; to: root.told ? 1 : 0; feel: root.told ? Water.flow : Water.snap; epsilon: 0.002 }
	// How much of the name is read, from its first letter alone to all of it.
	readonly property real read: upright ? shows : 1
	readonly property real shows: Math.max(0, Math.min(1, out.value))
	TextMetrics { id: first; font: name.font; text: [...Desk.called][0] ?? "" }
	Rectangle {
		visible: !root.upright && near.value > 0.01
		x: -6; y: 4; width: root.width + 12; height: 26; radius: Theme.round.inner
		color: Theme.alpha(Theme.hover, near.value)
	}
	Rectangle {
		visible: root.upright && out.value > 0.002
		x: 2; y: -1; height: 30; width: 30 + (name.x + name.implicitWidth + 12 - 32) * Math.max(0, out.value)
		radius: 12
		readonly property color ground: Theme.mix(Theme.base, Theme.hover, near.value)
		color: Theme.alpha(ground, 0.96 * Math.min(1, root.shows * 5))
		border { width: 1; color: Theme.alpha(Theme.mix(ground, Theme.text, Theme.lightTheme ? 0.19 : 0.16), Math.min(1, root.shows * 5)) }
	}
	Item {
		// Closed it ends right behind the first letter, which keeps its place.
		x: name.x; height: parent.height; clip: root.upright && out.value < 0.995
		readonly property real one: Math.ceil(first.advanceWidth) + 0.5
		width: root.upright ? one + (name.implicitWidth - one) * root.shows : name.implicitWidth
		// At rest it is only that letter: the edge of the next one would show as a line beside it.
		Label {
			height: parent.height
			text: root.upright && out.value < 0.01 ? first.text : name.text
			font: name.font
			color: name.color
			elide: Text.ElideNone
		}
	}
	Label {
		id: name
		visible: false
		x: root.upright ? Math.round(17 - (first.tightBoundingRect.x + first.tightBoundingRect.width / 2)) : 0
		height: parent.height; elide: Text.ElideNone
		text: Desk.called; font { pixelSize: root.upright ? 17 : Theme.type.body; weight: Font.Bold }
		color: Theme.mix(Theme.text, Theme.mark, lit.value)
	}
	MouseArea {
		id: area
		anchors { fill: parent; topMargin: root.upright ? 0 : -8; leftMargin: root.upright ? -8 : -6; rightMargin: root.upright ? 0 : -6 }
		enabled: root.opacity > 0.5
		hoverEnabled: true; cursorShape: Qt.PointingHandCursor
		onClicked: Desk.open("desktops")
	}
}
