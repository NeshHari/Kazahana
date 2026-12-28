import QtQuick
import QtQuick.Shapes

// A deep night with a soft light behind the bubble at (cx, cy), and a few sparks.
Item {
	id: root
	property real cx: 1280
	property real cy: 633.6
	// Where the middle of what a screen shows of it begins: from there the sparks are counted.
	property real row: 0
	property color deep: "#0a0b14"
	clip: true
	Rectangle { anchors.fill: parent; color: root.deep }
	component Glow: Shape {
		id: glow
		property real far
		property color tone
		property real much
		x: root.cx - far; y: root.cy - far; width: 2 * far; height: 2 * far
		function at(part: real): color { return Qt.rgba(tone.r, tone.g, tone.b, much * part); }
		ShapePath {
			strokeWidth: -1
			fillGradient: RadialGradient {
				centerX: glow.far; centerY: glow.far; centerRadius: glow.far; focalX: centerX; focalY: centerY
				GradientStop { position: 0; color: glow.at(1) }
				GradientStop { position: 0.25; color: glow.at(0.78) }
				GradientStop { position: 0.45; color: glow.at(0.46) }
				GradientStop { position: 0.65; color: glow.at(0.19) }
				GradientStop { position: 0.85; color: glow.at(0.04) }
				GradientStop { position: 1; color: glow.at(0) }
			}
			startX: 0; startY: 0
			PathLine { x: 2 * glow.far; y: 0 } PathLine { x: 2 * glow.far; y: 2 * glow.far } PathLine { x: 0; y: 2 * glow.far }
		}
	}
	Glow { far: 1500; tone: "#3b3f8f"; much: 0.55 }
	Glow { far: 820; tone: "#4f9fd8"; much: 0.46 }
	// Where they are, in the picture, and how large.
	Repeater {
		model: [
			[452, 372, 5], [640, 196, 3.4], [330, 760, 3.2], [1985, 300, 4.6], [2176, 560, 3.2], [1838, 168, 3], [2290, 246, 2.6],
			[246, 214, 2.6]
		]
		Item {
			required property var modelData
			x: modelData[0]; y: root.row + modelData[1]
			Repeater {
				model: 5
				Rectangle {
					required property int index
					readonly property real r: modelData[2] * [6, 4.2, 2.8, 1.7, 1][index]
					x: -r; y: -r; width: 2 * r; height: 2 * r; radius: r
					color: index === 4 ? "#ffe9c9" : "#ffb873"
					opacity: [0.035, 0.05, 0.09, 0.2, 0.95][index]
				}
			}
		}
	}
	// A breath of grain, or so soft a light has steps in it.
	Image { anchors.fill: parent; fillMode: Image.Tile; source: Qt.resolvedUrl("../grain.png"); opacity: 0.07 }
}
