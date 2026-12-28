import QtQuick

// Draws a Pour in one draw call: the box, its thread, and a glow if it has one. Put it into
// the item whose coordinates the Pour uses.
//
//     Pour { id: light; Component.onCompleted: go(20, 10, 120, 34, 9) }
//     Poured { pour: light; color: "#89b4fa"; glow: 0.4 }
ShaderEffect {
	id: root
	required property var pour
	property color color: "white"
	// The previous colour, and how far it has changed to `color`, 0 to 1.
	property color was: color
	property real dye: 1
	// For a gradient: the colour of the far side, now and before. trail: the colour its rear
	// takes on the way.
	property color end: color
	property color wasEnd: end
	property color trail: color
	// The strength of its glow, 0 for none, and its width in pixels.
	property real glow: 0
	property real glowSize: 7
	// Private.
	readonly property real headX: pour.headX
	readonly property real headY: pour.headY
	readonly property real headW: pour.headW
	readonly property real headH: pour.headH
	readonly property real headR: pour.headR
	readonly property real tailX: pour.tailX
	readonly property real tailY: pour.tailY
	readonly property real tailW: pour.tailW
	readonly property real tailH: pour.tailH
	readonly property real tailR: pour.tailR
	readonly property real thread: pour.thread
	readonly property real reach: pour.reach
	readonly property real wideX: pour.wideX
	readonly property real wideY: pour.wideY
	readonly property real room: 2 + (glow > 0 ? Math.ceil(glowSize * 2.8) + 3 : 0)
	readonly property real originX: Math.floor(Math.min(headX - headW, tailX - tailW) - room)
	readonly property real originY: Math.floor(Math.min(headY - headH, tailY - tailH) - room)
	readonly property real wide: Math.ceil(Math.max(headX + headW, tailX + tailW) + room) - originX
	readonly property real high: Math.ceil(Math.max(headY + headH, tailY + tailH) + room) - originY
	x: originX; y: originY; width: wide; height: high
	opacity: pour.solid
	visible: pour.shown
	vertexShader: Qt.resolvedUrl("shaders/plain.vert.qsb")
	fragmentShader: Qt.resolvedUrl("shaders/poured.frag.qsb")
}
