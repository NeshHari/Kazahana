import QtQuick
import qs.seseragi

// The thumbnail, and the title of the film: the bird looks at you over the rim of a bubble, and
// the words stand on it. The picture is taller than a screen, so that all of the bubble is in it: a desktop cuts it to
// its middle, 1440 of its 3120 rows, and what is said here of up and down is counted from there.
Item {
	id: root
	// Clear glass before the night, or a world where the sun comes up.
	property bool glass: true
	readonly property real cx: 1280
	readonly property real cy: 1492
	readonly property real r: 790
	Night { anchors.fill: parent; cx: root.cx; cy: stage.y + 560; row: stage.y }
	Item {
		id: stage
		y: (root.height - 1440) / 2; width: 2560; height: 1440
		Enaga {
			x: 1272; y: 1042
			high: 932
			eyes: Qt.point(0, 0.10)
			straight: true
			capitals: true
			keyLight: "#fffaf2"
			fillLight: "#bcc6f0"
			rimLight: root.glass ? "#8fe0ff" : "#ffa05e"
			sun: Qt.point(-0.62, -0.25)
		}
		Rectangle {
			visible: root.glass; x: root.cx - root.r; y: root.cy - root.r; width: 2 * root.r
			height: width; radius: root.r
			color: "#0d1530"
			opacity: 0.8
		}
		Globe {
			cx: root.cx
			cy: root.cy
			r: root.r
			scene: "susuki"
			light: true
			empty: root.glass ? 1 : 0
			film: 0
			close: 1.35
			heart: Qt.point(0.29, 0.585)
			glow: root.glass ? "white" : "#ffd9b0"
		}
		// It is evening under the words.
		Rectangle {
			y: 700; width: parent.width; height: root.height
			gradient: Gradient {
				GradientStop { position: 0; color: "#0014101f" }
				GradientStop { position: 0.10; color: "#4014101f" }
				GradientStop { position: 0.20; color: "#a814101f" }
				GradientStop { position: 0.30; color: "#dc14101f" }
				GradientStop { position: 1; color: "#e814101f" }
			}
		}
		Words { ground: "#14101f" }
	}
}
