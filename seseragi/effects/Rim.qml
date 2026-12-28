import QtQuick

// An outline that goes from one colour in the upper left to another in the lower right, for
// what is chosen or a field that has the focus.
//
//     Rim { anchors.fill: field; radius: 9; thick: 1.5; color: "#cba6f7"; end: "#f5c2e7" }
ShaderEffect {
	property real radius: 9
	property real thick: 1.5
	property color color: "#cba6f7"
	property color end: color
	readonly property size area: Qt.size(width, height)
	vertexShader: Qt.resolvedUrl("../shaders/plain.vert.qsb")
	fragmentShader: Qt.resolvedUrl("shaders/rim.frag.qsb")
}
