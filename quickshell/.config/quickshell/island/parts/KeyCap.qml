import QtQuick
import qs

// A key of the keyboard, drawn as one, so that "3" beside a word is never taken for a count.
//   KeyCap { text: "Space"; ink: … }
// It takes the colour of the words beside it, and its rim is a little stronger below. It has no
// fill: where it lies on the accent, that would cost the letter contrast.
Item {
	id: root
	property string text: ""
	property color ink: Theme.text
	implicitWidth: Math.max(17, letter.implicitWidth + 8)
	implicitHeight: 17
	Rectangle {
		width: parent.width; height: parent.height; radius: 5
		color: "transparent"
		border { width: 1; color: Theme.alpha(root.ink, 0.2) }
	}
	Rectangle {
		width: parent.width; height: parent.height - 1; radius: 5
		color: "transparent"
		border { width: 1; color: Theme.alpha(root.ink, 0.35) }
	}
	Label {
		id: letter; anchors.centerIn: parent; anchors.verticalCenterOffset: -0.5
		text: root.text
		color: root.ink
		font.pixelSize: Theme.type.note
	}
}
