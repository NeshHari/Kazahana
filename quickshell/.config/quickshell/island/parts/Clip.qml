import QtQuick
import qs

// Cuts its content to round corners, with an even edge at every scale and pixel for pixel on the
// screen. Quickshell's ClippingRectangle draws a mask, whose edge has steps where a panel is not
// shown at its own size.
//   Clip { width: 52; height: 52; radius: Theme.round.inner; Photo { anchors.fill: parent; source: … } }
Item {
	id: root
	property real radius: 0
	property color color: "transparent"
	// How far its sides lean to the right at the top, as a share of its height. The content does not.
	property real lean: 0
	readonly property real dots: Dots.of(root)
	Rectangle { anchors.fill: parent; z: -1; color: root.color }
	layer.enabled: true
	layer.smooth: true
	layer.textureSize: Qt.size(Math.ceil(width * dots), Math.ceil(height * dots))
	layer.effect: ShaderEffect {
		readonly property real radius: Math.min(root.radius, root.width / 2, root.height / 2)
		readonly property size box: Qt.size(root.width, root.height)
		readonly property real dots: root.dots
		readonly property real lean: root.lean
		vertexShader: Qt.resolvedUrl("../seseragi/shaders/plain.vert.qsb")
		fragmentShader: Qt.resolvedUrl("shaders/clip.frag.qsb")
	}
}
