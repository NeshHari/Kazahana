import QtQuick

// The logo's disc.
ShaderEffect {
	property color one
	property color two
	property color three
	readonly property real unit: width * (Screen.devicePixelRatio || 1)
	height: width
	vertexShader: Qt.resolvedUrl("../seseragi/shaders/plain.vert.qsb")
	fragmentShader: Qt.resolvedUrl("shaders/sun.frag.qsb")
}
