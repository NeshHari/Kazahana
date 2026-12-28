import QtQuick

// One firefly by night or one petal by day, drawn like those in the meadow wallpaper (susuki.frag), but
// the petal a little larger. (px, py) is its middle; `lit` is how visible it is.
ShaderEffect {
	id: root
	property real px: 0
	property real py: 0
	// The height of the wallpaper, in pixels.
	property real unit: 1000
	property real big: 0.5
	property real turn: 0
	property real lit: 1
	property real light: 0
	// The meadow's two sets of colours, 0 or 1 (LivingScene.dress).
	property int dress: 0
	property color tone: light > 0.5 ? ["#e8a6ba", "#d56b42"][dress] : ["#ecd386", "#c6cf6b"][dress]
	property color core: light > 0.5 ? ["#f5d7e0", "#edab66"][dress] : ["#f9e2af", "#f5eebc"][dress]
	readonly property real mr: light > 0.5 ? 0.0066 + 0.0052 * big : 0.0023 + 0.0036 * big
	readonly property real reach: mr * unit * (light > 0.5 ? 2.3 : 10.2)
	// The width of a pixel, in the shader's units.
	readonly property real aa: 1.35 / (mr * unit * (Screen.devicePixelRatio || 1))
	visible: lit > 0.002
	x: px - reach; y: py - reach; width: 2 * reach; height: 2 * reach
	vertexShader: Qt.resolvedUrl("../seseragi/shaders/plain.vert.qsb")
	fragmentShader: Qt.resolvedUrl("shaders/mote.frag.qsb")
}
