import QtQuick

// The logo's branch, along a curve [x, y, ...] of four points in the parent's pixels, round at both ends.
ShaderEffect {
	property var curve: [0, 0, 1, 0, 2, 0, 3, 0]
	property real thick: 11
	property color bark
	readonly property real dpr: Screen.devicePixelRatio || 1
	readonly property vector2d a: Qt.vector2d(curve[0], curve[1])
	readonly property vector2d b: Qt.vector2d(curve[2], curve[3])
	readonly property vector2d c: Qt.vector2d(curve[4], curve[5])
	readonly property vector2d d: Qt.vector2d(curve[6], curve[7])
	anchors.fill: parent
	mesh: GridMesh { resolution: Qt.size(48, 1) }
	vertexShader: Qt.resolvedUrl("shaders/limb.vert.qsb")
	fragmentShader: Qt.resolvedUrl("shaders/limb.frag.qsb")
}
