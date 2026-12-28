import QtQuick
import ".."

// Light that passes over a surface once, as it opens. Closing halfway ends it, and nothing
// is drawn before or after.
//
//     Sheen { anchors.fill: panel; radius: 16; on: panel.open }
ShaderEffect {
	id: root
	property bool on: false
	property real radius: 16
	property color color: "white"
	property real strength: 0.1
	// How wide the light is, in pixels.
	property real wide: Math.max(60, width * 0.2)
	readonly property Spring way: Spring { feel: [0.95, 0]; epsilon: 0.004 }
	onOnChanged: if (on && !Water.reduced) { way.from(0); way.to = 1; } else way.jump(0)
	readonly property bool moving: way.moving
	readonly property real part: way.value
	readonly property size area: Qt.size(width, height)
	visible: way.moving && !Water.reduced
	vertexShader: Qt.resolvedUrl("../shaders/plain.vert.qsb")
	fragmentShader: Qt.resolvedUrl("shaders/sheen.frag.qsb")
}
