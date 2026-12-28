import QtQuick
import qs
import qs.parts

// The time in the bar, as water in a small round glass: a timer runs out, and a focus session
// (`tide`) comes in, and goes out again in its break (`ebbs`). As small as it is, it moves only
// when something happens to it, and in a timer's last seconds (`last`).
Item {
	id: root
	property real value: 0
	property color colour: Theme.accent
	property real thick: 2.5
	property bool tide: false
	property bool ebbs: false
	property bool on: false
	property bool last: false
	implicitWidth: 26; implicitHeight: 26
	TimeWater {
		anchors.fill: parent
		kind: root.tide ? "tide" : "clock"; value: root.value; on: root.on; last: root.last; ebbs: root.ebbs
		tone: root.colour; ground: Theme.base; thick: root.thick; clear: Theme.lightTheme ? 0.2 : 0.22; gap: 1; ripple: 1.6
	}
}
