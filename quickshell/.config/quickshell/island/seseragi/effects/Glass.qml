import QtQuick
import ".."
import "effects.mjs" as Sums

// The edge of a panel as thick glass: a bright rim that faces the light, and in a band
// along it the wallpaper, bent and pressed together. The middle stays as it is, so what is
// written there is as readable as before. Put it on a Pool, with the same boxes.
//
//     Glass {
//         anchors.fill: pool; box: pool.a; radius: pool.radiusA
//         picture: soft; seen: Qt.rect(-x, -y, screen.width, screen.height)
//         velocity: Qt.point(0, shown.velocity * height); clarity: shown.value
//     }
//
// `picture` is a small, blurred copy of the wallpaper, and `seen` where the whole
// wallpaper lies in this item's coordinates. Without a picture there is only the rim.
ShaderEffect {
	id: root
	property rect box: Qt.rect(0, 0, width, height)
	property real radius: 16
	// A second box that runs together with the first, as in Pool.
	property rect other: Qt.rect(0, 0, 0, 0)
	property real otherRadius: 0
	property real reach: 18
	property Item picture: null
	property rect seen: Qt.rect(0, 0, width, height)
	property color body: "#11111b"
	property color rim: "#80ffffff"
	property bool night: true
	// How wide the ground edge is, how far it bends the picture, and how clear it is (0 to 1).
	property real band: 16
	property real bend: 30
	property real clarity: 0.8
	// Where the light comes from, and the panel's velocity in pixels a second.
	property point from: Qt.point(-0.5, -0.85)
	property point velocity: Qt.point(0, 0)

	visible: opacity > 0 && box.width > 1 && box.height > 1
	readonly property var gleam: Sums.gleam([from.x, from.y], Water.reduced ? 0 : velocity.x, Water.reduced ? 0 : velocity.y)
	readonly property size area: Qt.size(width, height)
	readonly property point light: Qt.point(gleam.x, gleam.y)
	readonly property real lively: gleam.lively
	readonly property real hasPicture: picture ? 1 : 0
	readonly property rect box1: box
	readonly property rect box2: other
	ShaderEffectSource { id: nothing; width: 1; height: 1; visible: false; sourceItem: Item { width: 1; height: 1 } }
	readonly property var tex: picture ?? nothing
	vertexShader: Qt.resolvedUrl("../shaders/plain.vert.qsb")
	fragmentShader: Qt.resolvedUrl("shaders/glass.frag.qsb")
}
