import QtQuick
import ".."
import "effects.mjs" as Sums

// The motion blur of something fast: its box, smeared over the way it came in the last
// thirtieth of a second. Put it under the thing itself, which stays sharp. What is slow
// has none, so the trail is gone before the thing arrives.
//
//     Trail { of: card; radius: 14; color: "#cba6f7"; velocity: Qt.point(vx, vy) }
ShaderEffect {
	id: root
	// Its x, y, width and height are read: an Item, or anything that has them.
	required property var of
	property real radius: Math.min(of.width, of.height) / 2
	property color color: "white"
	property real strength: 0.7
	property point velocity: Qt.point(0, 0)
	// 1 leaves out what lies under the thing itself, for one that is translucent: the two would
	// add up there, and it would flash as it sets out and as it arrives.
	property real hollow: 0
	readonly property var gone: Water.reduced ? [0, 0] : Sums.smear(velocity.x, velocity.y)
	readonly property size way: Qt.size(gone[0], gone[1])
	x: of.x + Math.min(0, -way.width) - 1; y: of.y + Math.min(0, -way.height) - 1
	width: of.width + Math.abs(way.width) + 2; height: of.height + Math.abs(way.height) + 2
	opacity: strength
	visible: way.width !== 0 || way.height !== 0
	readonly property size area: Qt.size(width, height)
	readonly property rect body: Qt.rect(of.x - x, of.y - y, of.width, of.height)
	vertexShader: Qt.resolvedUrl("../shaders/plain.vert.qsb")
	fragmentShader: Qt.resolvedUrl("shaders/trail.frag.qsb")
}
