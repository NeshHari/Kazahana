import QtQuick
import ".."
import "wash.mjs" as Sums

// Something new for the whole screen, that takes a while to come, as one movement of a thick
// liquid. A drop of its colour wells up where it was asked for, and goes on for as long as it
// takes. Then it lets go: it opens into a ring that runs out past every corner. All round the ring
// lies `before`, a picture of what was there; behind it is the screen itself, with what is new.
// `before` is any item with a texture: an Image, a ShaderEffectSource. Plunge is its relative.
//
//     Wash { id: wash; anchors.fill: parent; before: picture; rim: Theme.accent }
//     wash.well(Qt.point(640, 300), "#cba6f7", false)   a drop, for a dark theme. Asked again it runs to the new place
//     wash.hold()                       `before` is there, with the drop in it: it stays where it is
//     wash.flow(Qt.point(640, 0), "#cba6f7", false)     the drop lets go, or it begins there without one
//     wash.stop()                       what opens stays as far as it has come, for a new picture of it; go() lets it go on
//     wash.ebb()                        nothing comes: the drops draw back
//     done()                            nothing of the old is left
//
// `opens` is true from flow() to done(). `before` is drawn by it only then; until then show it yourself,
// below this. With Water.reduced nothing is drawn, and done() comes at once.
Item {
	id: root
	property Item before: null
	// The tint of the light on its edges.
	property color rim: "white"
	signal done()
	readonly property bool opens: now.ring !== null
	readonly property bool wells: now.drops.length > 0
	readonly property bool moving: active
	property bool stopped: false
	property bool active: false
	property var now: Sums.calm()

	readonly property real unit: Math.max(1, height)
	readonly property real ratio: width / unit
	function point(p: point): var { return [p.x / unit, p.y / unit]; }
	function rgb(c: color): var { return [c.r, c.g, c.b, 1]; }
	function end(p: var): real { return Math.hypot(Math.max(p[0], ratio - p[0]), Math.max(p[1], 1 - p[1])); }

	function well(at: point, colour: color, day: bool) {
		if (Water.reduced) return;
		now = Sums.well(now, point(at), rgb(colour), day);
		wake();
	}
	function hold() { stopped = false; now = Sums.hold(now); shadow.to = 1; }
	function flow(at: point, colour: color, day: bool) {
		if (Water.reduced) { clear(); done(); return; }
		stopped = false;
		now = Sums.flow(now, point(at), rgb(colour), day);
		shadow.to = 1;
		wake();
	}
	function stop() { stopped = true; }
	function go() { stopped = false; if (opens) wake(); }
	function ebb() { now = Sums.ebb(now); }
	function clear() { active = false; stopped = false; now = Sums.calm(); shadow.jump(0); Water.forget(root); }
	// The first step at once, as Spring does: the next frame shows it.
	function wake() { if (active) return; active = true; if (advance(Water.first())) Water.add(root); }
	function advance(dt: real): bool {
		if (!active) return false;
		const opened = opens;
		now = Water.reduced ? Sums.calm() : Sums.step(now, dt, end, stopped);
		active = opens && !stopped || wells;
		if (!wells && !opens) shadow.jump(0);
		if (opened && !opens) done();
		return active;
	}
	Component.onDestruction: Water.forget(root)
	// A drop that is in no picture yet has no shadow: that would lie under its own once it is.
	Spring { id: shadow; feel: Water.still; epsilon: 0.01 }

	Loader { active: root.opens; sourceComponent: Liquid { of: root.now.ring; x: 0; y: 0; width: root.width; height: root.height } }
	Repeater {
		model: root.now.drops.length
		Liquid {
			required property int index
			readonly property var box: l ? Sums.reach(l, root.ratio) : [0, 0, 0, 0]
			of: root.now.drops[index] ?? null
			// Whole pixels, and only the part with something on it.
			x: Math.floor(box[0] * root.unit); y: Math.floor(box[1] * root.unit)
			width: Math.ceil(box[2] * root.unit) + 1; height: Math.ceil(box[3] * root.unit) + 1
		}
	}

	component Liquid: ShaderEffect {
		property var of: null
		readonly property var l: of ? Sums.look(of, root.end(of.at)) : null
		readonly property bool day: of?.day ?? false
		visible: l !== null
		readonly property Item before: root.before
		readonly property rect part: Qt.rect(x / root.unit, y / root.unit, width / root.unit, height / root.unit)
		readonly property real ratio: root.ratio
		readonly property real pixel: 1 / (root.unit * Math.max(1, Screen.devicePixelRatio))
		readonly property real front: l?.front ?? 0
		readonly property real hollow: l?.hollow ?? 0
		readonly property real sway: l?.sway ?? 0
		readonly property real turn: l?.turn ?? 0
		readonly property real clock: l?.clock ?? 0
		readonly property real thick: l?.thick ?? 1
		readonly property real film: l?.film ?? 0
		readonly property real pull: l?.pull ?? 0
		readonly property real below: l?.below ?? 0
		readonly property real old: of?.from ? 1 : 0
		readonly property real cast_: shadow.value
		readonly property point at: l ? Qt.point(l.at[0], l.at[1]) : Qt.point(0, 0)
		readonly property color color: l ? Qt.rgba(l.colour[0], l.colour[1], l.colour[2], 1) : "black"
		readonly property color shine: Qt.rgba(1 + (root.rim.r - 1) * 0.5, 1 + (root.rim.g - 1) * 0.5, 1 + (root.rim.b - 1) * 0.5, 0.92)
		readonly property color shade: day ? Qt.rgba(color.r * 0.4, color.g * 0.4, color.b * 0.4, 0.34) : Qt.rgba(0, 0, 0, 0.5)
		vertexShader: Qt.resolvedUrl("../shaders/plain.vert.qsb")
		fragmentShader: Qt.resolvedUrl("shaders/wash.frag.qsb")
	}
}
