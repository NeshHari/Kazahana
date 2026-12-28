import QtQuick
import qs
import qs.seseragi

// Where there is nothing to show: a symbol in a soft light, what is missing, and what to do about
// it. With `there` it gives way to the first thing that comes, and returns when the last has gone.
// `absent` is for what the machine does not have: grey instead of the accent, with a crossed-out
// symbol, as there is nothing to do about it. The words for that are in names.mjs.
//   Nothing { there: !list.count; symbol: "event"; title: "Nothing on today"; text: "Press A to add something." }
Column {
	id: root
	property bool there: true
	visible: come.value > 0
	opacity: Math.max(0, Math.min(1, come.value * 2 - 1))
	transform: Translate { y: (1 - come.value) * 14 }
	Spring { id: come; to: root.there ? 1 : 0; feel: Water.calm; epsilon: 0.004 }
	property string symbol: ""
	property string title: ""
	property string text: ""
	property bool absent: false
	property color tone: absent ? Theme.soft : Theme.accent
	property real room: 400
	// The widget it is in, if Enaga may sit in place of the symbol. Not for errors or what is missing.
	property Item enaga: null
	property alias greets: perch.greets
	spacing: 6
	Item {
		anchors.horizontalCenter: parent.horizontalCenter
		visible: root.symbol !== ""
		// Enaga is to be seen, and not only to be found.
		readonly property real big: perch.used ? 1.75 : 1
		width: 72 * big; height: width
		Rectangle {
			anchors.centerIn: parent; width: 64 * parent.big; height: width; radius: width / 2
			color: Theme.alpha(root.tone, 0.07)
		}
		Rectangle { anchors.centerIn: parent; width: 46 * parent.big; height: width; radius: width / 2; color: Theme.alpha(root.tone, 0.1) }
		Perch {
			id: perch; x: 63; y: 100
			size: 0.56
			widget: root.enaga
			free: root.there
			twig: [-61, 7, -24, 0, 21, -2, 70, -5]
			thick: 5
		}
		Symbol { visible: !perch.used; anchors.centerIn: parent; size: 26; text: root.symbol; color: Theme.readable(root.tone, 4.5) }
	}
	Title {
		anchors.horizontalCenter: parent.horizontalCenter; visible: root.title !== ""
		text: root.title
		width: Math.min(implicitWidth, root.room)
	}
	Label {
		anchors.horizontalCenter: parent.horizontalCenter; width: Math.min(implicitWidth, root.room)
		horizontalAlignment: Text.AlignHCenter
		wrapMode: Text.Wrap
		text: root.text
		color: Theme.soft
	}
}
