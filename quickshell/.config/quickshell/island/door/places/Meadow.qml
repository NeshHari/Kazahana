import QtQuick

// The nearest blades of the meadow drawn once more (seseragi/shaders/meadow.frag), in front of the
// bird: the same blades in the same wind. `part` is the area, in pixels of this screen.
ShaderEffect {
	id: root
	required property Item wall
	property rect part: Qt.rect(0, 0, 1, 1)
	readonly property Item scene: wall?.live ?? null
	// The size of the whole picture: a living one is as large as the screen, a still one is cropped to it.
	readonly property bool drawn: wall?.drawn ?? true
	readonly property real tall: drawn ? wall?.height ?? 1 : wall.tallness
	readonly property real wide: drawn ? wall?.width ?? 1 : tall * wall.aspect
	readonly property real dots: Screen.devicePixelRatio || 1
	x: part.x; y: part.y; width: part.width; height: part.height

	readonly property real light: wall?.light ? 1 : 0
	readonly property real quality: 1
	readonly property real mistFlow: scene?.mistFlow ?? 0
	readonly property real parallax: scene?.parallax ?? 0
	readonly property real partAmt: scene?.partAmt ?? 0
	readonly property real wakeAmt: scene?.wakeAmt ?? 0
	readonly property real sunShift: scene?.sunShift ?? 0
	readonly property real windBias: scene?.windBias ?? 0
	readonly property real dress: wall?.scene?.dress ?? 0
	readonly property size area: Qt.size(wide * dots, tall * dots)
	readonly property point origin: scene?.origin ?? Qt.point(0.5, 0.5)
	readonly property vector4d room: Qt.vector4d(
		(part.x - ((wall?.width ?? 1) - wide) / 2) / wide, (part.y - ((wall?.height ?? 1) - tall) / 2) / tall, part.width / wide,
		part.height / tall
	)
	// A few extra blades: the x their tips are near, and how much of them shows.
	property real about: 0
	property real more: 1
	readonly property vector4d tuft: Qt.vector4d((about - ((wall?.width ?? 1) - wide) / 2) / tall - 0.185, 0.095, more, 0)
	mesh: GridMesh { resolution: Qt.size(32, 20) }
	vertexShader: Qt.resolvedUrl("../../seseragi/shaders/meadow.vert.qsb")
	fragmentShader: Qt.resolvedUrl("../../seseragi/shaders/meadow.frag.qsb")
}
