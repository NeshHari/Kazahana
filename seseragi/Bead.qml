import QtQuick

// Draws a Drop that lies on its side: a big head in front, a tapering tail and a neck,
// lit from above.
//
//     Drop { id: mark; x: chosen * 18; width: 30; height: 11; stretch: 0.55 }
//     Bead { drop: mark; ink: "#89b4fa" }
ShaderEffect {
	id: root
	required property var drop
	property color ink
	// The round end at the back. Give it to a Trail as `of`: a bead that is drawn out leaves
	// a trail only as wide as its tail.
	readonly property rect tail: {
		const R = drop.height / 2, e = strain * strain * (3 - 2 * strain), r = R * (1 - e * (0.23 + 0.21 * Math.abs(lead)));
		return Qt.rect(drop.rightward ? drop.left : x + width - 1 - 2 * r, y + 1 + R - r, 2 * r, 2 * r);
	}
	// Private.
	x: drop.left - 1
	width: Math.max(drop.height, drop.wide) + 2
	height: drop.height + 2
	readonly property size area: Qt.size(width, height)
	readonly property real strain: Math.max(0, Math.min(1, (width - 2 - drop.width) / (drop.width * 1.25)))
	// Which end is the head, from -1 to 1. On a spring, or turning round would swap the ends at once.
	readonly property Spring bias: Spring {
		to: root.drop.rightward ? 1 : -1
		feel: Water.snap
		epsilon: 0.003
	}
	readonly property real lead: bias.value
	vertexShader: Qt.resolvedUrl("shaders/plain.vert.qsb")
	fragmentShader: Qt.resolvedUrl("shaders/bead.frag.qsb")
}
