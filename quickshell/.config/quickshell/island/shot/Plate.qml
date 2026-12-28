import QtQuick
import qs
import qs.seseragi

// The plate that carries the hints and the tools. It comes out from under the part's lower edge
// on a neck, like a drop, and goes back in there. Where there is no room below the part, it comes
// out above it in the same way, and where there is none there either, up from the bottom of the
// screen. Its size follows its content with a spring.
//     Plate { anchors.fill: parent; edge: choose.foot; brow: choose.brow; middle: …; shown: …; wide: tools.width; Tools { … } }
Item {
	id: root
	// The lower and the upper side of the part, and its middle and width.
	property real edge: 0
	property real brow: 0
	// Kept free above the part, for its size.
	property real spare: 0
	property real middle: width / 2
	property real part: width
	property bool shown: false
	property real wide: 200
	property real tall: 52
	default property alias inside: holds.data
	readonly property bool moving: out.moving || seat.moving || span.moving || high.moving || mid.moving
	readonly property alias box: plate

	// It stays at the bottom of the screen, whatever room there is beside the part.
	property bool low: false
	readonly property bool under: !low && edge + 16 + tall + 20 <= height
	readonly property bool over: !low && !under && brow - 16 - spare - tall >= 12
	Spring { id: out; to: root.shown ? 1 : 0; feel: root.shown ? [0.5, 0.045] : Water.snap; epsilon: 0.003 }
	Spring { id: seat; to: root.under ? root.edge + 16 : root.over ? root.brow - 16 - root.spare - root.tall : root.height - root.tall - 20; feel: Water.snap }
	Spring { id: span; to: root.wide + 24; feel: Water.flow }
	Spring { id: high; to: root.tall; feel: Water.flow }
	Spring { id: mid; to: Math.max(root.wide / 2 + 32, Math.min(root.width - root.wide / 2 - 32, root.middle)); feel: Water.flow }

	// While it is out of sight, jump to the right place instead of travelling there.
	onShownChanged: if (shown && out.value < 0.002) Qt.callLater(() => { for (const s of [seat, span, high, mid]) s.from(s.to); });

	Item {
		id: gap
		// Clipped until it has come out from behind the part.
		readonly property bool behind: out.value < 0.995
		readonly property real above: root.under && behind ? Math.min(root.height, root.edge + 2) : 0
		readonly property real below: root.over && behind ? Math.max(0, root.brow - 2) : root.height
		clip: above > 0 || below < root.height
		y: above; width: root.width; height: below - above
		visible: out.value > 0.002
		Pool {
			anchors.fill: parent
			reach: 24
			a: gap.clip ? Qt.rect(plate.x + plate.width * 0.3, root.over ? gap.height + 2 : -22, plate.width * 0.4, 20) : Qt.rect(0, 0, 0, 0)
			radiusA: 8
			b: Qt.rect(plate.x, plate.y, plate.width, plate.height); radiusB: 16
			color: Theme.base; edge: Theme.alpha(Theme.text, 0.12)
			shade: Qt.rgba(0, 0, 0, 0.4); shadeSize: 20; shadeDrop: 6
		}
		Item {
			id: plate
			readonly property real hidden: root.under ? root.edge - high.value - 6 : root.over ? root.brow + 6 : root.height + 6
			// Narrow while it is still inside, never wider than the part.
			readonly property real least: Math.min(span.value, Math.max(60, root.part * 0.7))
			width: span.value + (least - span.value) * Math.max(0, Math.min(1, 1 - out.value))
			height: high.value
			x: mid.value - width / 2; y: hidden + (seat.value - hidden) * out.value - gap.above
			clip: span.moving || high.moving || out.moving
			MouseArea { anchors.fill: parent }
			Item { id: holds; width: parent.width; height: parent.height; opacity: Math.max(0, Math.min(1, out.value * 2 - 0.9)) }
		}
	}
}
