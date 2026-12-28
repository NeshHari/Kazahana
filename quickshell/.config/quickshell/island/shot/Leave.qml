import QtQuick
import qs
import qs.seseragi
import qs.seseragi.effects

// A picture flows into the island: its near end runs ahead and thins, the rest follows slowly,
// and the island's edge swells for a moment where it goes in.
//     Leave { id: leave; anchors.fill: parent; onLanded: … }
//     leave.go(item, Qt.rect(…), dots)      the item, which part of it, and the screen pixels per unit
//     leave.go(item, Qt.rect(…), dots, of)  for an item that lies elsewhere: `of` is the part in its own units
Item {
	id: root
	property Item from: null
	property rect part
	property rect of
	// Hide the item itself while it is shown here.
	property bool taken: false
	property real dots: 1
	property bool on: false
	signal landed()

	// The island as Bar.qml reports it. Without one, the picture goes over the edge of the screen.
	readonly property bool sideways: Desk.rail
	property rect pill
	function go(item: Item, what: rect, dense: real, own) {
		const p = Activities.bar?.said().island;
		pill = p && p[1] + p[3] > 0 && p[0] + p[2] > 0 ? Qt.rect(p[0], p[1], p[2], p[3])
			: sideways ? Qt.rect(-20, height / 2 - 60, 20, 120) : Qt.rect(width / 2 - 60, -20, 120, 20);
		from = item; part = what; of = own ?? what; taken = own !== undefined; dots = dense; on = true;
		if (Water.reduced) { Qt.callLater(end); return; }
		lead.to = 1; lead.from(0); body.from(0);
	}
	// Let go of the picture first, while its effect still listens: a window that closes with one of
	// its items still in use crashes the whole island.
	function end() { if (!on) return; from = null; on = false; Qt.callLater(landed); }
	Spring { id: lead; to: 0; feel: [0.46, 0]; epsilon: 0.001 }
	// The rest follows the front.
	Spring { id: body; to: lead.value; feel: [0.36, 0]; epsilon: 0.001;
		onValueChanged: if (root.on && value > 0.975) { root.swell(); root.end(); } }
	function swell() {
		into.land(into.width / 2, 700, 0.35);
	}

	Loader {
		anchors.fill: parent
		active: root.on && !Water.reduced
		sourceComponent: ShaderEffect {
			readonly property real a: lead.value
			readonly property real b: body.value
			function way(from: real, to: real, t: real): real { return from + (to - from) * t; }
			function soft(t: real): real { return t * t * (3 - 2 * t); }
			// Along the way and across it.
			readonly property rect p: root.sideways ? Qt.rect(root.part.y, root.part.x, root.part.height, root.part.width) : root.part
			readonly property rect g: root.sideways ? Qt.rect(root.pill.y, root.pill.x, root.pill.height, root.pill.width) : root.pill
			readonly property real mouth: Math.min(26, g.width / 3)
			readonly property real front: way(p.y, g.y + g.height - 5, a)
			readonly property real rear: Math.max(front + 1, way(p.y + p.height, g.y + g.height - 4, b))
			readonly property real frontMid: way(p.x + p.width / 2, g.x + g.width / 2, soft(Math.min(1, a)))
			readonly property real rearMid: way(p.x + p.width / 2, g.x + g.width / 2, b)
			readonly property real frontHalf: way(p.width, mouth, Math.sqrt(Math.max(0, a))) / 2
			readonly property real rearHalf: way(p.width, mouth, soft(Math.min(1, b))) / 2
			readonly property real corner: 3 + 60 * Math.min(1, a)
			readonly property real sideways: root.sideways ? 1 : 0
			readonly property real ink: b * b
			readonly property color color: Theme.base
			readonly property size area: Qt.size(width, height)
			readonly property var picture: still
			ShaderEffectSource {
				id: still
				visible: false; width: 1; height: 1
				sourceItem: root.from; sourceRect: root.of; hideSource: root.taken; live: false; mipmap: true; smooth: true
				textureSize: Qt.size(Math.round(root.part.width * root.dots), Math.round(root.part.height * root.dots))
			}
			vertexShader: Qt.resolvedUrl("../seseragi/shaders/plain.vert.qsb")
			fragmentShader: Qt.resolvedUrl("shaders/leave.frag.qsb")
		}
	}
	// The island's own edge, where it went in.
	Arrival {
		id: into
		width: Math.max(40, (root.sideways ? root.pill.height : root.pill.width) - 24)
		color: Theme.alpha(Theme.base, 0.92); edge: Theme.alpha(Theme.text, 0.16)
		transformOrigin: Item.TopLeft; rotation: root.sideways ? -90 : 0
		x: root.sideways ? root.pill.x + root.pill.width - 1.5 : root.pill.x + 12
		y: root.sideways ? root.pill.y + root.pill.height - 12 : root.pill.y + root.pill.height - 1.5
	}
	readonly property bool moving: on || into.moving
}
