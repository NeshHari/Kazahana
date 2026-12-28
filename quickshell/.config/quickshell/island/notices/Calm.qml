import QtQuick
import qs
import qs.parts
import qs.seseragi

// No notices: still water with the sun over it, or the moon while "do not disturb" is on.
// "up" is how far it has risen, 0 to 1; as the last notice goes, a ring runs out over the water.
//   Calm { width: 490; height: 420; up: rise.value; moon: Notices.quiet; text: "…" }
Clip {
	id: root
	property real up: 1
	property bool moon: false
	property string text: ""
	// The widget this is in, while Enaga may sit by the water.
	property Item enaga: null
	readonly property real shore: Math.round(height * 0.55)
	readonly property color sun: Theme.mix(Theme.hue(moon ? "lavender" : "peach"), Theme.accent, moon ? 0.12 : 0.25)
	readonly property real part: Math.max(0, Math.min(1, up))
	radius: Theme.round.card
	color: Theme.raised
	function ring() { wave.from(0); }

	// The sky, warmer towards the water.
	Rectangle {
		width: parent.width; height: root.shore
		gradient: Gradient {
			GradientStop { position: 0; color: Theme.raised }
			GradientStop { position: 1; color: Theme.mix(Theme.raised, root.sun, (Theme.lightTheme ? 0.34 : 0.24) * root.part) }
		}
		clip: true
		Spring { id: turn; to: root.moon ? 1 : 0; feel: Water.calm; epsilon: 0.002 }
		// A few stars, with the moon only.
		Repeater {
			model: [
				[62, 52, 2], [118, 128, 1.5], [166, 38, 1.5], [322, 58, 2], [388, 112, 1.5], [430, 44, 2], [90, 178, 1.5], [448, 168, 1.5],
				[258, 26, 1.5]
			]
			Rectangle {
				required property var modelData
				x: modelData[0]; y: modelData[1]; width: 2 * modelData[2]; height: width
				radius: width / 2
				color: Theme.text
				opacity: 0.55 * turn.value * root.part; visible: opacity > 0
			}
		}
		Item {
			x: parent.width / 2; y: root.shore - 34 * root.part + 90 * (1 - root.part)
			Repeater {
				model: [[340, 0.05], [250, 0.07], [176, 0.1]]
				Rectangle {
					required property var modelData
					anchors.centerIn: parent; width: modelData[0]; height: width; radius: width / 2
					color: Theme.alpha(root.sun, modelData[1] * (Theme.lightTheme ? 1.5 : 1))
				}
			}
			Rectangle {
				anchors.centerIn: parent; width: 116; height: 116; radius: 58
				gradient: Gradient {
					GradientStop { position: 0; color: Theme.mix(root.sun, Theme.lightTheme ? Theme.base : Theme.text, 0.2) }
					GradientStop { position: 1; color: root.sun }
				}
			}
		}
	}
	// The water, and the light on it.
	Rectangle {
		y: root.shore; width: parent.width; height: parent.height - y
		gradient: Gradient {
			GradientStop { position: 0; color: Theme.mix(Theme.raised, root.sun, (Theme.lightTheme ? 0.22 : 0.13) * root.part) }
			GradientStop { position: 0.7; color: Theme.raised }
		}
		clip: true
		Hairline { width: parent.width; color: Theme.alpha(root.sun, 0.5 * root.part) }
		Repeater {
			model: [[112, 0, 0.75], [84, 7, 0.6], [98, -5, 0.45], [58, 11, 0.36], [70, -9, 0.26], [34, 4, 0.18]]
			Rectangle {
				required property var modelData
				required property int index
				readonly property real wide: modelData[0] * root.part
				x: parent.width / 2 - wide / 2 + modelData[1]; y: 9 + index * 9; width: wide; height: 3; radius: 1.5
				color: Theme.alpha(root.sun, modelData[2])
			}
		}
		Spring { id: wave; to: 1; value: 1; feel: [1.5, 0]; epsilon: 0.004 }
		Repeater {
			model: 3
			Rectangle {
				required property int index
				readonly property real w: Math.max(0, wave.value * 620 - index * 90)
				visible: wave.moving && w > 0
				anchors.horizontalCenter: parent.horizontalCenter
				y: 20 - height / 2; width: w; height: w * 0.2; radius: height / 2
				color: "transparent"; border { width: 1.5; color: Theme.alpha(root.sun, Math.max(0, 0.7 * (1 - wave.value))) }
			}
		}
	}
	Perch {
		x: root.width / 2 + 122; y: root.shore - 1
		size: 0.68
		widget: root.enaga
		asleep: root.moon
		twig: [-62, 9, -16, 0, 66, 1, 134, -14]
		thick: 6.5
		sun: Qt.point(-0.9, -0.43)
		glow: root.sun
		strength: 0.4
	}
	Column {
		y: root.shore + 74; width: parent.width; spacing: 5
		opacity: Math.max(0, root.part * 2 - 1)
		Title {
			width: parent.width
			horizontalAlignment: Text.AlignHCenter
			size: Theme.type.title
			text: root.moon ? "Do not disturb" : "All caught up"
		}
		Label {
			x: 40; width: parent.width - 80
			horizontalAlignment: Text.AlignHCenter
			wrapMode: Text.Wrap
			maximumLineCount: 2
			text: root.text
			color: Theme.soft
		}
	}
	Rectangle {
		anchors.fill: parent; radius: root.radius
		color: "transparent"
		border { width: 1; color: Theme.alpha(Theme.text, Theme.lightTheme ? 0.06 : 0.045) }
	}
}
