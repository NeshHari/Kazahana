import QtQuick
import qs
import qs.seseragi

// The large glass of a focus session, or of a timer: its wall is wet as far as `value`, and between
// the walls the water is pale, so that the time can stand in it.
//
// A session is the tide (`kind: "tide"`): it comes in so slowly that nobody sees it, until it closes
// the ring, and goes out in the break (`ebbs`). A timer is a water clock ("clock") and runs out.
//   FocusRing { width: 208; kind: "tide"; value: 1 - Session.left / Session.total; on: true; live: root.live }
Item {
	id: root
	property string kind: "clock"
	property real value: 1
	property bool ebbs: false
	property bool last: false
	property color colour: Theme.accent
	// Whether it runs. At rest the water lies flat and is faint.
	property bool on: false
	// Somebody sees it.
	property bool live: visible
	// The hero of its view (Hero.qml): while it runs it goes from the accent to its companion.
	property bool hero: false
	property real thick: 11
	height: width
	Spring { id: lit; to: root.on ? 1 : 0; feel: Water.calm; epsilon: 0.004 }
	Spring { id: led; to: root.hero ? 1 : 0; feel: Water.calm; epsilon: 0.004 }
	readonly property color own: Theme.mix(Theme.raised, colour, 0.5 + 0.5 * lit.value)
	TimeWater {
		anchors.fill: parent
		kind: root.kind; value: root.value; on: root.on; last: root.last; ebbs: root.ebbs; live: root.live
		tone: root.own; under: Theme.mix(root.own, Theme.companion, led.value * lit.value); ground: Theme.raised
		thick: root.thick; reach: root.width / 2 - root.thick / 2 - 4; gap: root.thick > 9 ? 3 : 2
		clear: (Theme.lightTheme ? 0.13 : 0.11) + 0.05 * lit.value; lens: width * 0.016; gloss: 0.8; glow: 0.14 * lit.value
	}
}
