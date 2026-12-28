import QtQuick
import ".."

// Coloured light under what is chosen, as if it shone through the surface. It comes and
// goes on a spring, and stands still while it is there.
//
//     Glow { of: button; radius: 9; color: "#cba6f7"; on: button.checked }
ShaderEffect {
	id: root
	required property Item of
	property bool on: true
	property real radius: 9
	property color color: "#cba6f7"
	property real strength: 0.42
	// How far it reaches, in pixels.
	property real size: 9
	readonly property Spring there: Spring { to: root.on ? 1 : 0; feel: root.on ? Water.calm : Water.still; epsilon: 0.004 }
	readonly property bool moving: there.moving
	readonly property real room: Math.ceil(size * 2.8)
	// It may also be a child of the surface, with z: -1.
	x: (of === parent ? 0 : of.x) - room; y: (of === parent ? 0 : of.y) - room
	width: of.width + 2 * room; height: of.height + 2 * room + 3
	visible: there.value > 0
	readonly property real hollow: 0
	readonly property size area: Qt.size(width, height)
	readonly property rect body: Qt.rect(room, room, of.width, of.height)
	readonly property vector4d far: Qt.vector4d(0, 3, size, strength * there.value)
	readonly property vector4d near: Qt.vector4d(0, 0, 1, 0)
	vertexShader: Qt.resolvedUrl("../shaders/plain.vert.qsb")
	fragmentShader: Qt.resolvedUrl("shaders/depth.frag.qsb")
}
