import QtQuick

// One brush stroke along a curve [x, y, ...] of four points in the parent's pixels: a flat branch
// without bark, as in a woodblock print. Move the points and it bends, like Limb.
ShaderEffect {
	id: root
	property var curve: [0, 0, 1, 0, 2, 0, 3, 0]
	property vector2d thick: Qt.vector2d(20, 5)
	// How far its root and its tip are moved from the curve.
	property vector2d base: Qt.vector2d(0, 0)
	property vector2d bend: Qt.vector2d(0, 0)
	property real seed: 1
	property real rough: 0
	// How much of it is there, from its root: 0 before the brush touches the paper.
	property real drawn: 1
	// How many pixels one unit of the logo is.
	property real unit: 1
	property color ink
	// The same ink with more water in it.
	property color wash: ink
	// The light on its edge: colour, direction and strength.
	property color glow
	property vector2d sun: Qt.vector2d(-0.6, -0.8)
	property real lit: 0
	readonly property real dpr: Screen.devicePixelRatio || 1
	readonly property vector2d a: Qt.vector2d(curve[0], curve[1])
	readonly property vector2d b: Qt.vector2d(curve[2], curve[3])
	readonly property vector2d c: Qt.vector2d(curve[4], curve[5])
	readonly property vector2d d: Qt.vector2d(curve[6], curve[7])
	anchors.fill: parent
	visible: drawn > 0
	mesh: GridMesh { resolution: Qt.size(64, 1) }
	vertexShader: Qt.resolvedUrl("shaders/brush.vert.qsb")
	fragmentShader: Qt.resolvedUrl("shaders/brush.frag.qsb")
}
