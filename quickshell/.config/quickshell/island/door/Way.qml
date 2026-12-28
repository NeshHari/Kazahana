import QtQuick

// A round opening in `source`, from the moon or the sun of the wallpaper outwards: at 0 it is `source`
// unchanged, at 1 fully open. The windows appear through it when the lock opens, and leave through it before.
ShaderEffect {
	id: root
	property var source
	property real way: 0
	// The disc it starts from, in pixels of this item, and the colour of its edge.
	property point sun: Qt.point(width / 2, height / 2)
	property real disc: 100
	property color glow: "#fab387"
	readonly property real far: Math.hypot(Math.max(sun.x, width - sun.x), Math.max(sun.y, height - sun.y))
	readonly property vector2d area: Qt.vector2d(width, height)
	vertexShader: Qt.resolvedUrl("../seseragi/shaders/plain.vert.qsb")
	fragmentShader: Qt.resolvedUrl("shaders/way.frag.qsb")
}
