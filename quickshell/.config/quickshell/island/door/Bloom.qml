import QtQuick

// A flat plum blossom, as in a woodblock print: from a round bud (`open` 0) to five petals (1).
// (px, py) is its middle, `size` how far its petals reach, in pixels.
ShaderEffect {
	id: root
	property real px: 0
	property real py: 0
	property real size: 12
	property real open: 1
	property real turn: 0
	property real seed: 0
	property color petal
	property color deep
	property color heart
	property color bark
	// The width of a pixel, as a share of `size`.
	readonly property real aa: 1 / Math.max(0.5, size * (Screen.devicePixelRatio || 1))
	x: px - 1.25 * size; y: py - 1.25 * size; width: 2.5 * size; height: 2.5 * size
	vertexShader: Qt.resolvedUrl("../seseragi/shaders/plain.vert.qsb")
	fragmentShader: Qt.resolvedUrl("shaders/bloom.frag.qsb")
}
