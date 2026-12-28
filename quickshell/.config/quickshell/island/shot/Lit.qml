import QtQuick
import qs.seseragi

// The chosen part clear and everything round it dark, in one draw over the whole screen.
// `pour` says where the part is (seseragi/Pour.qml), so the outline can flow between windows.
ShaderEffect {
	id: root
	required property Pour pour
	required property color color
	// How dark it is outside the part, and inside it.
	property real dim: 0
	property real within: 0
	// 1: the part lies above the rest, with a shadow under it.
	property real lift: 0
	property real ring: 1
	property real glow: 0
	// Read by the shader.
	readonly property size area: Qt.size(width, height)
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
	// Pour's reach suits a button. A window is larger and needs a wider bend.
	readonly property real reach: pour.reach * Math.max(1, Math.min(9, Math.min(headW, headH) / 30))
	readonly property real wideX: pour.wideX
	readonly property real wideY: pour.wideY
	visible: dim > 0 || within > 0 || ring > 0
	vertexShader: Qt.resolvedUrl("../seseragi/shaders/plain.vert.qsb")
	fragmentShader: Qt.resolvedUrl("shaders/light.frag.qsb")
}
