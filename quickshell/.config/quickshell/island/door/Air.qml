import QtQuick

// Snow, rain or fog in front of everything. It only moves when `fall` does.
ShaderEffect {
	property real measure: 1080
	readonly property real unit: measure * dpr
	property real snow: 0
	property real rain: 0
	property real fog: 0
	property real fall: 0
	property real wind: 0
	// Where small text is, up to three places: only small flakes there.
	property var writing: []
	// Where the time is: flakes may cover its large digits, but no fog.
	property var figures: null
	function calm(i: int): var { return apart(writing[i]); }
	function apart(r: var): var {
		return r ? Qt.vector4d(r.x / measure, r.y / measure, r.width / measure, r.height / measure) : Qt.vector4d(0, 0, 0, 0);
	}
	readonly property vector4d calm1: calm(0)
	readonly property vector4d calm2: calm(1)
	readonly property vector4d calm3: calm(2)
	readonly property vector4d calm4: apart(figures)
	property color flake: "white"
	property color drop: "white"
	property color mist: "white"
	readonly property vector2d area: Qt.vector2d(width * dpr, height * dpr)
	readonly property real dpr: Screen.devicePixelRatio || 1
	visible: snow > 0.01 || rain > 0.01 || fog > 0.01
	vertexShader: Qt.resolvedUrl("../seseragi/shaders/plain.vert.qsb")
	fragmentShader: Qt.resolvedUrl("shaders/air.frag.qsb")
}
