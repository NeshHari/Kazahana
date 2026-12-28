import QtQuick
import qs.seseragi
import QtQuick.Shapes
import qs

// A share of something, as a ring: 0 to 1, with a symbol and a word in it.
//   Ring { value: Machine.cpu; symbol: "memory"; label: "12%" }
// Time, and what is done of a day, are water in a round glass: `water` is "clock", "tide" or "pool"
// (TimeWater.qml), and `on` whether it runs.
Item {
	id: root
	property real value: 0
	property string symbol: ""
	property string label: ""
	property color colour: Theme.accent
	// The hero of its view (Hero.qml), for water: it runs from the accent to its companion.
	property bool hero: false
	property string water: ""
	property bool on: false
	property bool last: false
	property bool ebbs: false
	readonly property real shown: arcLevel.value
	Spring { id: arcLevel; to: root.value; feel: Water.flow; epsilon: 0.002; enabled: root.water === "" }
	implicitWidth: 64
	implicitHeight: 64

	Loader {
		active: root.water !== ""; anchors.fill: parent
		sourceComponent: TimeWater {
			kind: root.water; value: root.value; on: root.on; last: root.last; ebbs: root.ebbs; live: visible
			tone: root.colour; under: root.hero ? Theme.companion : root.colour; ground: Theme.raised
			thick: 6; reach: root.width / 2 - 4; gap: 1.5; clear: Theme.lightTheme ? 0.16 : 0.15; lens: width * 0.018; gloss: 0.7
		}
	}
	Shape {
		visible: root.water === ""
		anchors.fill: parent
		preferredRendererType: Shape.CurveRenderer
		component Arc: ShapePath {
			property alias sweep: arc.sweepAngle
			fillColor: "transparent"
			strokeWidth: 6
			capStyle: ShapePath.RoundCap
			PathAngleArc {
				id: arc
				centerX: root.width / 2
				centerY: root.height / 2
				radiusX: root.width / 2 - 4
				radiusY: radiusX
				startAngle: -90
			}
		}
		Arc { strokeColor: Theme.alpha(Theme.text, Theme.lightTheme ? 0.1 : 0.09); sweep: 360 }
		// At 0 there is not even a dot.
		Arc { strokeColor: root.shown < 0.002 ? "transparent" : root.colour; sweep: Math.max(1, 360 * Math.min(1, root.shown)) }
	}
	Column {
		anchors.centerIn: parent
		Symbol {
			text: root.symbol
			size: 16
			// On the water's own light tint, also in a chosen row: by day blue on pale blue was hardly seen.
			// 3.5 and not 3: the panel lets a little through, so its ground is not quite the one reckoned with.
			color: root.hero ? Theme.mark : seen
			readonly property color seen: Theme.readable(
				root.colour, 3.5, [0, Theme.wash].map(p => Theme.mix(Theme.mix(Theme.raised, Theme.accent, p), root.colour, 0.16))
			)
			anchors.horizontalCenter: parent.horizontalCenter
		}
		Label { text: root.label; font.pixelSize: Theme.type.note; color: Theme.soft; anchors.horizontalCenter: parent.horizontalCenter }
	}
}
