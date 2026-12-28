import QtQuick

// The logo's flower: (px, py) is its middle.
ShaderEffect {
	property real size: 1.4
	property real leaf: 0
	property bool light: false
	property color petal: light ? "#ea76cb" : "#f5c2e7"
	property color heart: light ? "#df8e1d" : "#f9e2af"
	property color green: light ? "#40a02b" : "#a6e3a1"
	readonly property real unit: size * (Screen.devicePixelRatio || 1)
	readonly property vector4d span: Qt.vector4d(-18, -18, 36, leaf > 0.01 ? 52 : 36)
	property real px: 0
	property real py: 0
	x: px + span.x * size; y: py + span.y * size
	width: span.z * size; height: span.w * size
	vertexShader: Qt.resolvedUrl("../seseragi/shaders/plain.vert.qsb")
	fragmentShader: Qt.resolvedUrl("shaders/sprig.frag.qsb")
}
