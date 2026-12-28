import QtQuick
import ".."
import "effects.mjs" as Sums

// Something joins a pool: the surface heaps up where it went in, swings, and lets go of a
// few droplets that fall back. The heap and the droplets together are always exactly what
// came in (effects.mjs, ARRIVAL). The pool lies above this item's top edge; rotate the item
// for a surface that faces another way. The surface is as wide as the item and fixed at
// both ends.
//
//     Arrival { id: arrival; x: pill.x; y: pill.y + pill.height; width: pill.width; color: pool.color; edge: pool.edge }
//     arrival.land(x, area, strength)   where, how much in px², how hard (0 to 1)
Item {
	id: root
	property color color: "black"
	property color edge: "transparent"
	property real middle: width / 2
	property real volume: 400
	property real strength: 0.6
	property real clock: 0
	property bool active: false
	readonly property bool moving: active
	implicitHeight: 64
	height: implicitHeight

	function land(x: real, area: real, hard: real) {
		if (Water.reduced) return;
		middle = x; volume = area; strength = hard; clock = 0;
		if (!active) { active = true; Water.add(root); }
	}
	function advance(dt: real): bool {
		clock += dt;
		if (Water.reduced || clock >= Sums.ARRIVAL.length) active = false;
		return active;
	}
	Component.onDestruction: Water.forget(root)

	Loader {
		active: root.active
		// Droplets fly past the ends of the surface.
		x: -60; y: -2
		width: root.width + 120; height: root.height + 2
		sourceComponent: ShaderEffect {
			readonly property var now: Sums.arrival(root.volume, root.strength, root.clock)
			readonly property real shore: 2
			readonly property real middle: root.middle + 60
			readonly property real heap: now.heap
			readonly property real wide: now.wide
			readonly property real swing: now.swing
			readonly property point ends: Qt.point(60, 60 + root.width)
			readonly property size area: Qt.size(width, height)
			function drop(i: int): vector4d {
				const d = now.drops[i];
				return d ? Qt.vector4d(middle + d[0], shore + d[1], d[2], 0) : Qt.vector4d(0, 0, 0, 0);
			}
			readonly property vector4d one: drop(0)
			readonly property vector4d two: drop(1)
			readonly property vector4d three: drop(2)
			readonly property vector4d four: drop(3)
			readonly property vector4d five: drop(4)
			readonly property color color: root.color
			readonly property color edge: root.edge
			vertexShader: Qt.resolvedUrl("../shaders/plain.vert.qsb")
			fragmentShader: Qt.resolvedUrl("shaders/arrival.frag.qsb")
		}
	}
}
