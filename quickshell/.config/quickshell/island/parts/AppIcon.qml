import QtQuick
import Quickshell
import qs
import "../shelf.mjs" as Said

// The icon of a program, looked up by its window's app id.
Item {
	id: root
	property string app: ""
	// Its first letter stands in where there is no icon.
	property string name: app.split(".").pop()
	property string icon: Programs.iconOf(app)
	readonly property string found: !icon ? "" : icon.startsWith("/") ? Said.uri(icon) : Quickshell.iconPath(icon, true)
	// Its largest size, if its width is animated.
	property real most: width
	implicitWidth: 20
	implicitHeight: 20
	Clip {
		anchors.fill: parent; visible: root.found !== ""
		Photo { anchors.fill: parent; shown: Qt.size(root.most, root.most); fillMode: Image.PreserveAspectFit; source: root.found }
	}
	// Round: with corners it would look like a key to press.
	Rectangle {
		anchors.fill: parent; radius: width / 2; visible: root.found === ""
		color: Theme.alpha(Theme.text, 0.08)
		border { width: 1; color: Theme.alpha(Theme.text, 0.1) }
		Label {
			anchors.centerIn: parent
			text: (root.name || "•").slice(0,1).toUpperCase()
			font.pixelSize: root.width * 0.52
			font.weight: Font.Medium
			color: Theme.soft
		}
	}
}
