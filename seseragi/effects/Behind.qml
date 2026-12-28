import QtQuick

// Makes what is behind an open panel step back: a veil that is thin round the panel and
// thickens towards the edges of the screen. An even one would only grey everything.
//
//     Behind { anchors.fill: parent; part: open.value; middle: Qt.point(panel.x + panel.width / 2, panel.y + panel.height / 2) }
ShaderEffect {
	// How much of it there is, 0 to 1.
	property real part: 0
	// How well it covers, round the middle and at the edges.
	property real near: 0.16
	property real far: 0.46
	property color color: "black"
	// The middle of what is in front.
	property point middle: Qt.point(width / 2, height * 0.25)
	readonly property size area: Qt.size(width, height)
	visible: part > 0
	vertexShader: Qt.resolvedUrl("../shaders/plain.vert.qsb")
	fragmentShader: Qt.resolvedUrl("shaders/behind.frag.qsb")
}
