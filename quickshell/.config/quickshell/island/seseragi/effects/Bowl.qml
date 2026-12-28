import QtQuick
import ".."
import "bowl.mjs" as Sums

// A round glass with a liquid in it: as much of its wall is wet as something has come, 0 to 1, and
// between the walls the water is pale, so that a number can stand there. What it measures decides
// how it behaves:
//
//     clock   a timer: it runs out and swings with the seconds; with `last` it gets restless, what is
//             added is poured in, and at the end the last drop falls
//     tide    a stretch of work: it comes in, or with `ebbs` goes out, and only its waves are seen
//     pool    things done: each falls in as a drop and makes it rise
//
//     Bowl { anchors.fill: parent; kind: "clock"; value: left / total; on: running; color: "#cba6f7" }
//
// What happens to it runs on Water's clock. What goes on for as long as it is `on` and `seen` does
// not, as others would wait for it, and is drawn `rate` times a second.
Item {
	id: root
	property string kind: "clock"
	property real value: 0
	property bool on: false
	property bool last: false
	property bool ebbs: false
	// It is in sight and large enough for what goes on in it all the time. The last seconds are always shown.
	property bool seen: false
	property bool still: false
	property int rate: 20
	property real thick: 6
	property real reach: width / 2 - thick / 2
	property real gap: 0
	property color color: "#cba6f7"
	property color deep: Qt.darker(color, 1.2)
	property color shine: Qt.lighter(color, 1.2)
	property color film: "#22808080"
	// How much is seen of the water between the walls, and of its surface from above.
	property real clear: 0.16
	property real lens: 0
	property real gloss: 0
	property real glow: 0
	// The slow waves, the ring of a drop, and the drop itself, in pixels.
	property real swell: Math.min(1.6, reach * 0.018)
	property real ripple: Math.min(5, reach * 0.09)
	property real bead: Math.max(1.3, reach * 0.055)
	property real dots: 1
	readonly property bool moving: active
	readonly property real at: it.at

	// For a check.
	function said(): var {
		return {
			at: it.at, aim: it.next ?? it.aim, lean: it.lean, swell: it.swell, ripple: it.ripple, drop: it.drop ? it.drop.y : null,
			stream: it.stream, moving: active, goes: goes.running, shown: shows
		};
	}
	property int shows: 0

	// Private.
	readonly property bool lies: still || Water.reduced
	// Full to the brim nothing can swing.
	readonly property bool runs: on && !lies && !(kind === "clock" && value >= 1) && (seen && kind !== "pool" || last && kind === "clock")
	property var it: Sums.bowl()
	property bool active: false
	property bool ready: false
	onValueChanged: go()
	onLiesChanged: go()
	onRunsChanged: if (!runs) wake()
	// Its first value is simply there: a widget that is opened is no news.
	function go() {
		if (!ready) return;
		if (lies) { Sums.place(it, value, kind, true); show(); return; }
		const had = it.at;
		if (Sums.place(it, value, kind)) { if (Sums.flows(it)) wake(); }
		else { it.at = it.aim; if (had !== it.at) show(); }
	}
	function wake() { if (!ready || active || lies || !Sums.moves(it)) return; active = true; Water.add(root); }
	function advance(dt: real): bool {
		if (lies) { active = false; return false; }
		const more = Sums.step(it, dt, kind, runs, last, ebbs ? -1 : 1);
		show();
		if (runs ? Sums.flows(it) : more) return true;
		if (!runs) it.at = it.aim;
		active = false;
		return false;
	}
	Timer {
		id: goes
		property double had: 0
		interval: Math.round(1000 / root.rate); repeat: true; running: root.runs && root.visible && !root.active
		onRunningChanged: had = Date.now()
		onTriggered: { const now = Date.now(); root.pass(Math.min(0.25, (now - had) / 1000) * Water.speed); had = now; }
	}
	function pass(dt: real) { Sums.step(it, dt, kind, runs, last, ebbs ? -1 : 1); show(); }
	function show() {
		shows++;
		const r = reach, d = it.drop;
		glass.level = Sums.height(it.at, thick / r) * r;
		glass.lean = it.lean; glass.swell = it.swell * swell; glass.phase = it.phase;
		glass.ripple = it.ripple * ripple; glass.beat = it.beat; glass.stream = it.stream * bead * 0.62;
		// The last one leaves from under the wall, and is all that was in it.
		glass.drop = !d ? Qt.vector4d(0, 0, 0, 0)
			: d.out ? Qt.vector4d(d.x * r, d.y * r - thick * 0.2, Math.max(bead, thick * 0.32), d.left)
			: Qt.vector4d(0, d.y * (r - thick / 2), bead, 1);
	}
	onReachChanged: if (ready) show()
	onThickChanged: if (ready) show()
	ShaderEffect {
		id: glass
		// Below it there is room for the last drop.
		width: root.width; height: root.width + (root.it && root.kind === "clock" ? Math.ceil(root.reach * 0.62 + 2) : 0)
		readonly property real dots: root.dots
		readonly property real reach: root.reach
		readonly property real thick: root.thick
		readonly property real gap: root.gap
		property real level: 0
		property real lean: 0
		property real swell: 0
		property real phase: 0
		property real ripple: 0
		property real beat: 0
		readonly property real clear: root.clear
		readonly property real lens: root.lens
		readonly property real gloss: root.gloss
		readonly property real glow: root.glow
		property real stream: 0
		readonly property size area: Qt.size(width, height)
		property vector4d drop: Qt.vector4d(0, 0, 0, 0)
		readonly property color color: root.color
		readonly property color deep: root.deep
		readonly property color shine: root.shine
		readonly property color film: root.film
		vertexShader: Qt.resolvedUrl("../shaders/plain.vert.qsb")
		fragmentShader: Qt.resolvedUrl("shaders/bowl.frag.qsb")
	}
	Component.onCompleted: { Sums.flat(it, Math.max(0, Math.min(1, value))); ready = true; show(); }
	Component.onDestruction: Water.forget(root)
}
