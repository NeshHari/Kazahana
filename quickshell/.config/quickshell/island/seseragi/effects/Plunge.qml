import QtQuick
import ".."
import "plunge.mjs" as Sums

// A large drop of a colour falls out of `home`, lands at `at` and bursts: fingers that
// tear into droplets, a hollow that opens in it, and a thick ring that runs out past
// every corner. It lies over what is there and only colours it. It is over in a second.
//
//     Plunge {
//         id: plunge; anchors.fill: parent; home: Qt.point(640, 24); at: Qt.point(640, 400)
//         onReached: colour => accent = colour
//     }
//     plunge.press(colour)   let one go. Pressed again while it falls, it takes the new
//                            colour and grows; after that the next one falls into the hollow
//     plunge.land(colour)    the same without the fall: the ring begins at once
//     reached(colour)        its front has passed `home`: the moment to change the colour there
//     done()                 nothing is left of it
//
// `bare` shows only the ring, without the drop and the droplets, for the other screens. With
// Water.reduced nothing is drawn, and `reached` and `done` come at once.
Item {
	id: root
	property point home: Qt.point(width / 2, 24)
	property point at: Qt.point(width / 2, height / 2)
	property bool bare: false
	// For a light theme: clearer, and with a shadow that is a wash of its colour, not black.
	property bool day: false
	// If set, the drop has this colour all the way, also when the colour changes on the way.
	property var dye: null
	// The tint of the light on its edges: the colour it brings, and no other.
	property color rim: "white"
	signal reached(color colour)
	signal done()
	readonly property bool moving: active
	property bool active: false

	property var now: Sums.calm()
	readonly property real unit: Math.max(1, height)
	readonly property real ratio: width / unit
	readonly property var place: [at.x / unit, at.y / unit]
	readonly property var from: [home.x / unit, home.y / unit]
	readonly property real end: Math.hypot(Math.max(place[0], ratio - place[0]), Math.max(place[1], 1 - place[1]))
	readonly property real there: Math.hypot(place[0] - from[0], place[1] - from[1])

	function press(colour: color) { start(colour); }
	function land(colour: color) { start(colour, 0); }
	function start(colour: color, fall: var) {
		if (Water.reduced) { reached(colour); done(); return; }
		now = Sums.press(now, [colour.r, colour.g, colour.b, 1], fall);
		if (!active) { active = true; Water.add(root); }
	}
	function stop() { active = false; now = Sums.calm(); Water.forget(root); }
	function advance(dt: real): bool {
		if (!active) return false;
		const next = Sums.step(now, dt, end, there), c = next.reached;
		now = next;
		if (c) reached(Qt.rgba(c[0], c[1], c[2], 1));
		// A handler of reached() may have stopped it.
		if (!active) return false;
		if (!Sums.over(now)) return true;
		active = false;
		done();
		return false;
	}
	Component.onDestruction: Water.forget(root)

	// The older ring below, and above it the younger one with the drop that is still falling.
	Loader { active: root.now.landings.length > 1; sourceComponent: Fluid { landing: root.now.landings[1] ?? null } }
	Loader { active: root.active; sourceComponent: Fluid { landing: root.now.landings[0] ?? null; drop: root.bare ? null : root.now.drop } }

	component Fluid: ShaderEffect {
		property var landing: null
		property var drop: null
		readonly property var l: landing ? Sums.landed(landing.t, root.end, landing.size) : null
		readonly property var d: drop ? Sums.falling(drop.t / drop.fall, root.from, root.place, drop.size) : null
		readonly property var box: Sums.reach(root.place, l, d, root.ratio)
		function look(c: var, thick: real): color { const t = Sums.tone(c, root.day); return Qt.rgba(t[0], t[1], t[2], t[3] * thick); }
		// Whole pixels, and only the part with something on it.
		x: Math.floor(box[0] * root.unit); y: Math.floor(box[1] * root.unit)
		width: Math.ceil(box[2] * root.unit) + 1; height: Math.ceil(box[3] * root.unit) + 1
		visible: l !== null || d !== null
		readonly property rect part: Qt.rect(x / root.unit, y / root.unit, width / root.unit, height / root.unit)
		readonly property real pixel: 1 / (root.unit * Math.max(1, Screen.devicePixelRatio))
		readonly property real front: l?.front ?? 0
		readonly property real hollow: l?.hollow ?? 0
		readonly property real tall: l?.tall ?? 1
		readonly property real film: l?.film ?? 0
		readonly property real count: Sums.PLUNGE.count
		readonly property real far: root.bare ? 0 : l?.far ?? 0
		readonly property real bead: root.bare ? 0 : l?.bead ?? 0
		readonly property real drawn: l?.drawn ?? 0
		readonly property real bulge: l?.bulge ?? 0
		readonly property real turn: landing?.turn ?? 0
		readonly property real falling: d ? 1 : 0
		readonly property real lift: d?.lift ?? 0
		readonly property point at: Qt.point(root.place[0], root.place[1])
		readonly property point lean: {
			const w = Math.max(root.there, 0.001);
			return Qt.point((root.place[0] - root.from[0]) / w, (root.place[1] - root.from[1]) / w);
		}
		readonly property vector3d head: d ? Qt.vector3d(d.head[0], d.head[1], d.head[2]) : Qt.vector3d(0, 0, 0)
		readonly property vector3d tail: d ? Qt.vector3d(d.tail[0], d.tail[1], d.tail[2]) : Qt.vector3d(0, 0, 0)
		readonly property color color: landing ? look(root.dye ? [root.dye.r, root.dye.g, root.dye.b, 1] : landing.colour, l.thick)
			: "transparent"
		readonly property color next: drop ? look(Sums.shade(drop), 1) : "transparent"
		readonly property color shine: Qt.rgba(1 + (root.rim.r - 1) * 0.6, 1 + (root.rim.g - 1) * 0.6, 1 + (root.rim.b - 1) * 0.6, 0.92)
		readonly property color shade: root.day ? Qt.rgba(color.r * 0.45, color.g * 0.45, color.b * 0.45, 0.45) : Qt.rgba(0, 0, 0, 0.9)
		readonly property color under: root.day ? Qt.rgba(next.r * 0.45, next.g * 0.45, next.b * 0.45, 0.45) : Qt.rgba(0, 0, 0, 0.9)
		vertexShader: Qt.resolvedUrl("../shaders/plain.vert.qsb")
		fragmentShader: Qt.resolvedUrl("shaders/plunge.frag.qsb")
	}
}
