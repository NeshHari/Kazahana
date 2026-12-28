import QtQuick
import qs
import qs.seseragi

// A share of something, 0 to 1, as a bar.
//   Meter { width: 200; value: Machine.disk; colour: Theme.hue("teal") }
// With `stuff` it is a liquid (Fill.qml), for what changes while you look at it.
Rectangle {
	id: root
	property real value: 0
	property color colour: Theme.accent
	property string stuff: ""
	implicitHeight: 5
	height: implicitHeight
	radius: height / 2
	color: Theme.alpha(Theme.text, 0.09)
	Rectangle {
		visible: root.stuff === ""
		width: Math.max(root.value > 0 ? parent.height : 0, parent.width * Math.max(0, Math.min(1, level.value)))
		height: parent.height; radius: parent.radius; color: root.colour
		Spring { id: level; to: root.value; feel: Water.flow; epsilon: 0.002 }
	}
	Loader {
		active: root.stuff !== ""; anchors.fill: parent
		sourceComponent: Fill {
			radius: root.radius
			least: root.value > 0 ? root.height : 0
			value: root.value
			stuff: root.stuff
			tone: root.colour
			ground: Theme.raised
		}
	}
}
