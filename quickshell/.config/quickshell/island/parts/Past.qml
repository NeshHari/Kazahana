import QtQuick
import QtQuick.Shapes
import qs
import "../machine.mjs" as Words

// The last seconds of something, one value to a second and null where nothing
// was read, as one smooth line that flows to the left as the next one comes.
//   Past { values: […]; high: 1; colour: Theme.accent; beat: Machine.beat }
// "down" hangs it from its upper edge, for two that mirror each other.
Item {
	id: root
	property var values: []
	property real high: 1
	property bool down: false
	property color colour: Theme.accent
	property real beat: 1
	readonly property real step: width / Math.max(1, values.length - 1)
	clip: true
	Shape {
		x: root.step * (1 - root.beat); width: root.width; height: root.height
		preferredRendererType: Shape.CurveRenderer
		ShapePath {
			strokeColor: "transparent"
			fillGradient: LinearGradient {
				x1: 0; x2: 0; y1: root.down ? root.height : 0; y2: root.down ? 0 : root.height
				GradientStop { position: 0; color: Theme.alpha(root.colour, Theme.lightTheme ? 0.5 : 0.42) }
				GradientStop { position: 1; color: Theme.alpha(root.colour, 0.06) }
			}
			PathSvg { path: Words.line(root.values, root.width, root.height, root.high, root.down, true) }
		}
		ShapePath {
			strokeColor: root.colour; strokeWidth: 2; fillColor: "transparent"; capStyle: ShapePath.RoundCap; joinStyle: ShapePath.RoundJoin
			PathSvg { path: Words.line(root.values, root.width, root.height, root.high, root.down, false) }
		}
	}
}
