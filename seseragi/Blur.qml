import QtQuick

// A blurred copy of a picture, to give to a Ripple as `soft` or a Glass as `picture`; by
// itself it is invisible. Give it a small picture: it is blurred in two passes, and drawn
// again only when the picture, its size or the radius changes.
//
//     Blur { id: soft; sourceImage: small; radiusPixels: 7 }
ShaderEffect {
	id: root
	required property Item sourceImage
	required property real radiusPixels
	anchors.fill: sourceImage
	visible: false
	layer { enabled: true; smooth: true }
	property var picture: horizontal
	readonly property point strideUV: Qt.point(0, radiusPixels / (12 * Math.max(1, height)))
	vertexShader: Qt.resolvedUrl("shaders/plain.vert.qsb")
	fragmentShader: Qt.resolvedUrl("shaders/blur.frag.qsb")

	ShaderEffect {
		id: horizontal
		anchors.fill: parent
		visible: false
		layer { enabled: true; smooth: true }
		property var picture: root.sourceImage
		readonly property point strideUV: Qt.point(root.radiusPixels / (12 * Math.max(1, width)), 0)
		vertexShader: root.vertexShader
		fragmentShader: root.fragmentShader
	}
}
