import QtQuick
import qs
import qs.seseragi

// A small switch at the end of a row, where the row says what it is for.
//   Toggle { aloud: "Wi-Fi"; on: Radio.wifiOn; onPressed: Radio.toggleWifi() }
// `calm` is for a list with many of them: only the one that is chosen has the accent.
Press {
	id: root
	property bool on: false
	property bool calm: false
	Accessible.role: Accessible.CheckBox
	Accessible.checkable: true
	Accessible.checked: on
	readonly property color ground: calm ? Theme.line : Theme.lively
	width: 46; height: 26; rest: on ? ground : Theme.surface; lit: on ? Theme.mix(ground, Theme.text, 0.1) : Theme.hover
	border { width: on ? 0 : 1; color: Theme.alpha(Theme.text, 0.2) }
	Rectangle {
		x: 4 + 20 * way.value; y: 4; width: 18; height: 18; radius: 9
		color: !root.on ? Theme.soft : root.calm ? Theme.text : Theme.overLively
		Spring { id: way; to: root.on ? 1 : 0; feel: Water.drop; epsilon: 0.005 }
	}
}
