import QtQuick
import qs

// The light of the place on the digits of the lock's time. Door.qml loads this on its own, as it
// does the world: without it the same digits are flat.
Item {
	id: root
	// The item with the digits, and their pixel size.
	property Item figures
	property real size: 100
	property color ink: Theme.text
	// The light of the place (door/places/Place.qml).
	property var light
	property color shadow: "transparent"
	readonly property bool there: body.status !== ShaderEffect.Error && !!light && figures !== null

	// On whole pixels, or every digit would be slightly blurred.
	readonly property real pad: Math.round(size * 0.12)
	readonly property rect part: figures
		? Qt.rect(figures.x - pad, figures.y - pad, Math.ceil(figures.width) + 2 * pad, Math.ceil(figures.height) + 2 * pad)
		: Qt.rect(0, 0, 1, 1)

	// Renders the texture again after the window's scale has changed.
	function renew() { flat.textureSize = Qt.size(1, 1); flat.textureSize = Qt.size(0, 0); }
	ShaderEffectSource {
		id: flat
		sourceItem: root.figures
		sourceRect: Qt.rect(-root.pad, -root.pad, root.part.width, root.part.height)
		hideSource: root.there
		visible: false
	}
	ShaderEffect {
		id: body
		visible: root.there
		x: root.part.x; y: root.part.y; width: root.part.width; height: root.part.height
		readonly property var figures: flat
		readonly property real size: root.size
		readonly property real strength: root.light?.strength ?? 0
		readonly property vector2d area: Qt.vector2d(width, height)
		readonly property vector2d from: Qt.vector2d(root.light?.from.x ?? 0, root.light?.from.y ?? -1)
		readonly property color ink: root.ink
		readonly property color keyLight: root.light?.key ?? root.ink
		readonly property color fillLight: root.light?.fill ?? root.ink
		readonly property color rimLight: root.light?.rim ?? root.ink
		readonly property color shadow: root.shadow
		vertexShader: Qt.resolvedUrl("../seseragi/shaders/plain.vert.qsb")
		fragmentShader: Qt.resolvedUrl("shaders/figures.frag.qsb")
	}
}
