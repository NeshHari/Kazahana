import QtQuick

// Up to eleven rounded boxes of one liquid, six by name and five more in a list. Boxes near
// each other merge; as they separate, a neck forms, thins and tears. Fill, outline and
// shadow are one draw call.
//
//     Pool {
//         anchors.fill: parent
//         a: Qt.rect(10, 10, 200, 40); radiusA: 20
//         b: Qt.rect(60, 54, 100, 30); radiusB: 15
//     }
//
// A box without a width is absent. Put the main one first: each box connects to the nearest
// one before it.
ShaderEffect {
	id: root
	property rect a
	property rect b
	property rect c
	property rect d
	property rect e
	property rect f
	property real radiusA: 0
	property real radiusB: 0
	property real radiusC: 0
	property real radiusD: 0
	property real radiusE: 0
	property real radiusF: 0
	// The distance at which boxes attract each other, in pixels. The neck tears at a third of it.
	// A box inside another attracts nothing.
	property real reach: 18
	property real reachB: reach
	property real reachC: reach
	property real reachD: reach
	property real reachE: reach
	property real reachF: reach
	// Up to five more, in the colour of `a`. Give the largest number you need from the start and
	// leave the unused ones without a width: a Pool with an empty list uses another shader.
	property var more: []
	property real moreRadius: 0
	property real moreReach: reach
	// How much of a neck's volume is taken from its boxes, 0 to 1.
	property real volume: 1
	property color color: "black"
	// A separate colour for a box, which blends into the others where they touch.
	property color toneB: color
	property color toneC: color
	property color toneD: color
	property color toneE: color
	property color toneF: color
	property color edge: "transparent"
	property color shade: "transparent"
	property real shadeSize: 24
	property real shadeDrop: 8

	// Private. The shaders compute the necks.
	readonly property size area: Qt.size(width, height)
	readonly property real toned: [toneB, toneC, toneD, toneE, toneF].some(t => !Qt.colorEqual(t, color)) ? 1 : 0
	readonly property bool many: more.length > 0
	vertexShader: Qt.resolvedUrl(many ? "shaders/pool-more.vert.qsb" : "shaders/pool.vert.qsb")
	fragmentShader: Qt.resolvedUrl(many ? "shaders/pool-more.frag.qsb" : "shaders/pool.frag.qsb")
	readonly property matrix4x4 four: many ? columns(more) : Qt.matrix4x4()
	readonly property rect last: more[4] ?? Qt.rect(0, 0, 0, 0)
	function columns(l: var): matrix4x4 {
		const none = Qt.rect(0, 0, 0, 0), g = l[0] ?? none, h = l[1] ?? none, i = l[2] ?? none, j = l[3] ?? none;
		return Qt.matrix4x4(
			g.x, h.x, i.x, j.x, g.y, h.y, i.y, j.y, g.width, h.width, i.width, j.width, g.height, h.height, i.height, j.height
		);
	}
}
