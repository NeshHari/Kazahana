import QtQuick

// Text with a Pour running under it: one colour over the Pour and another beside it, split
// exactly at its edge, so that it is readable in every frame.
//
//     Dipped { pour: light; of: words; at: Qt.point(12, 0); beside: "white"; over: "black" }
//
// While this is visible, it draws `of` in its place.
ShaderEffect {
	id: root
	required property var pour
	required property Item of
	// The position of `of` in the Pour's coordinates, and the scale at which it is shown there.
	property point at: Qt.point(0, 0)
	property real shown: 1
	property color beside: "white"
	property color over: "black"
	// Device pixels to one logical pixel.
	property real dots: 1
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
	readonly property real solid: pour.solid
	readonly property real originX: at.x + of.width * (1 - shown) / 2
	readonly property real originY: at.y + of.height * (1 - shown) / 2
	readonly property real wide: width * shown
	readonly property real high: height * shown
	// Whole device pixels, or the text would be blurred.
	width: Math.ceil(of.width * dots) / dots; height: Math.ceil(of.height * dots) / dots
	readonly property var source: drawn
	ShaderEffectSource {
		id: drawn
		sourceItem: root.of; hideSource: root.visible; live: root.visible; visible: false
		sourceRect: Qt.rect(0, 0, root.width, root.height)
		textureSize: Qt.size(Math.round(root.width * root.dots), Math.round(root.height * root.dots))
	}
	vertexShader: Qt.resolvedUrl("shaders/plain.vert.qsb")
	fragmentShader: Qt.resolvedUrl("shaders/dipped.frag.qsb")
}
