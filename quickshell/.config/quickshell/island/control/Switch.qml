import QtQuick
import qs
import qs.parts
import qs.seseragi

// A switch with its state in words. The disc has the accent while it is on. A "grand" one
// has the state in large letters and its name small above it.
//   Switch { name: "quiet"; symbol: "notifications"; called: "Do not disturb"; said: "Off"; used: false }
Spot {
	id: root
	property string symbol: ""
	property string called: ""
	property string said: ""
	property bool used: false
	aloud: called + (said ? ", " + said : "")
	Accessible.role: Accessible.CheckBox
	Accessible.checkable: true
	Accessible.checked: used
	onUsedChanged: if (host) Sounds.turned(used)
	// Turning on or off: the disc is dimmed.
	property bool busy: false
	property bool grand: false
	// False where the machine does not have it: it cannot be chosen.
	property bool able: true
	enabled: able
	// Room kept free at the end.
	property real spare: 0
	default property alias content: more.data
	readonly property real wide: grand ? 40 : 32
	Rectangle {
		x: 8; anchors.verticalCenter: parent.verticalCenter
		width: root.wide; height: width; radius: width / 2
		color: ground.value; opacity: wait.value
		Spring { id: wait; to: root.busy ? 0.45 : 1; feel: Water.still; epsilon: 0.004 }
		Tint { id: ground; to: root.used ? Theme.lively : Theme.alpha(Theme.text, Theme.lightTheme ? 0.07 : 0.085) }
		Symbol {
			anchors.centerIn: parent; visible: root.symbol !== ""
			text: root.symbol
			size: root.grand ? 22 : 18
			filled: root.used
			color: ink.value
		}
		Tint { id: ink; to: root.used ? Theme.overLively : Theme.soft }
		Item { id: more; anchors.fill: parent }
	}
	Item {
		x: 8 + root.wide + (root.grand ? 12 : 10); width: parent.width - x - 6 - root.spare; height: parent.height
		Label {
			visible: root.grand; y: parent.height / 2 - 19; height: 16; width: parent.width
			text: root.called
			color: root.able ? Theme.soft : Theme.faint
			font.pixelSize: Theme.type.small
		}
		Title {
			visible: root.grand; y: parent.height / 2 - 3; height: 22; width: parent.width
			text: root.said
			color: root.able ? Theme.text : Theme.faint
		}
		Label {
			visible: !root.grand; y: parent.height / 2 - 18; height: 18; width: parent.width
			text: root.called
			font.weight: Font.Medium
			color: root.able ? Theme.text : Theme.faint
		}
		Label {
			visible: !root.grand; y: parent.height / 2; height: 16; width: parent.width
			text: root.said
			color: root.able ? Theme.soft : Theme.faint
			font.pixelSize: Theme.type.small
		}
	}
}
