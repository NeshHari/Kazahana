import QtQuick
import "effects.mjs" as Sums

// The shadow of a surface, by how high it is and how fast it goes: lying down it is short
// and near, lifted it is wide, soft and further below, and at speed it lags a little. Put
// it under the surface; it takes its place and size from that.
//
//     Depth { of: panel; radius: 16; lift: shown.value; velocity: Qt.point(0, v) }
ShaderEffect {
	id: root
	required property Item of
	property real radius: 16
	// 0 lies on what is under it, 1 is an open panel.
	property real lift: 1
	property point velocity: Qt.point(0, 0)
	property real strength: 1
	property color color: "black"
	// 1 leaves out what lies under the surface itself, for one that is translucent.
	property real hollow: 1
	readonly property var cast: Sums.shadows(lift, velocity.x, velocity.y)
	readonly property real room: Math.ceil(12 + cast.far[2] * 2.6)
	// It may also be a child of the surface, with z: -1.
	x: (of === parent ? 0 : of.x) - room; y: (of === parent ? 0 : of.y) - room
	width: of.width + 2 * room; height: of.height + 2 * room + 14
	visible: opacity > 0 && strength > 0
	readonly property size area: Qt.size(width, height)
	readonly property rect body: Qt.rect(room, room, of.width, of.height)
	readonly property vector4d far: Qt.vector4d(cast.far[0], cast.far[1], cast.far[2], cast.far[3] * strength)
	readonly property vector4d near: Qt.vector4d(cast.near[0], cast.near[1], cast.near[2], cast.near[3] * strength)
	vertexShader: Qt.resolvedUrl("../shaders/plain.vert.qsb")
	fragmentShader: Qt.resolvedUrl("shaders/depth.frag.qsb")
}
