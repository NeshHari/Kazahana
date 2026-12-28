import QtQuick
import ".."

// A press on water: it gives under the finger, and a ring runs out from there and comes
// back from the sides. Up to three at once. Put it over what is pressed and under what is
// written on it. While it is calm, nothing is loaded or drawn.
//
//     Touch { id: touch; anchors.fill: parent; radius: parent.radius; color: "#cdd6f4" }
//     MouseArea { anchors.fill: parent; onPressed: e => touch.press(e.x, e.y); onReleased: touch.release(); onCanceled: touch.release() }
Item {
	id: root
	property real radius: 10
	property color color: "white"
	property bool night: true
	property real strength: 1
	// A wide surface lets it run further.
	readonly property real speed: 240 + Math.min(500, width) * 0.9
	readonly property real life: 0.62
	property point spot: Qt.point(0, 0)
	property var rings: []
	property bool active: false
	readonly property bool moving: active || finger.moving

	function press(x: real, y: real) {
		if (Water.reduced) return;
		spot = Qt.point(x, y);
		finger.to = 1;
		rings = [Qt.vector4d(x, y, 0, strength), ...rings.slice(0, 2)];
		if (!active) { active = true; Water.add(root); }
	}
	function release() { finger.to = 0; }
	function advance(dt: real): bool {
		rings = Water.reduced ? [] : rings.map(r => Qt.vector4d(r.x, r.y, r.z + dt, r.w)).filter(r => r.z < life);
		active = rings.length > 0;
		return active;
	}
	readonly property Spring finger: Spring { to: 0; feel: to ? Water.snap : Water.calm; epsilon: 0.004 }
	Component.onDestruction: Water.forget(root)

	Loader {
		anchors.fill: parent
		active: root.active || root.finger.value > 0
		sourceComponent: ShaderEffect {
			readonly property real radius: root.radius
			readonly property real held: root.finger.value * root.strength
			readonly property real speed: root.speed
			readonly property real life: root.life
			readonly property real night: root.night ? 1 : 0
			readonly property size area: Qt.size(width, height)
			readonly property point spot: root.spot
			readonly property vector4d none: Qt.vector4d(0, 0, -1, 0)
			readonly property vector4d one: root.rings[0] ?? none
			readonly property vector4d two: root.rings[1] ?? none
			readonly property vector4d three: root.rings[2] ?? none
			readonly property color color: root.color
			vertexShader: Qt.resolvedUrl("../shaders/plain.vert.qsb")
			fragmentShader: Qt.resolvedUrl("shaders/touch.frag.qsb")
		}
	}
}
