import QtQuick
import ".."
import "kasa.mjs" as Sums

// How much there is of something, as a liquid in a bar (水嵩, mizukasa: how high the water stands).
// At rest it is the plain bar with a line of light on its edge. What it is made of says what is
// measured: "water" swings past its mark and rocks, "light" lights up as it runs, "heavy" gives a
// little, "stream" is pushed on from behind, "choppy" is stirred, "thick" creeps, "plain" only goes.
//
//     Kasa { anchors.fill: parent; radius: height / 2; value: 0.4; stuff: "water"; color: "#585b70"; shine: "#a6adc8" }
//
// It moves on Water's clock when `value` changes, drop() or stir() is called, and lies still after.
ShaderEffect {
	id: root
	// How full, 0 to 1. Of any length above nothing at least `least` pixels are seen.
	property real value: 0
	property real least: 0
	property string stuff: "water"
	// It stands, and rises from the bottom.
	property bool upright: false
	// Under a finger: it is where `value` is at once, and only its surface follows.
	property bool held: false
	// It still goes to its place, but without waves.
	property bool still: false
	property real radius: Math.min(width, height) / 2
	property color color: "#585b70"
	// Up to its front it may run to another colour.
	property color to: color
	// The line of light on its edge, and what it lights up in, as far as that is opaque.
	property color shine: Qt.lighter(color, 1.5)
	property color gleam: Qt.rgba(shine.r, shine.g, shine.b, 0.75)
	// From this place on, in pixels, it has another colour. Below 0 there is none.
	property real mark: -1
	property color beyond: to
	// How far waves and a lean reach, in pixels.
	property real depth: Math.min(5, 1 + thick * 0.13)
	property real dots: 1
	readonly property bool moving: active
	// Where its front is, in pixels, without its lean.
	readonly property real reach: value > 0 || at > 0 ? Math.max(least, Math.min(long, at * long)) : least

	function drop() { if (!ready || calm) return; Sums.drop(it); wake(); }
	function stir(much: real, way: real) { if (!ready || calm) return; Sums.stir(it, much, way); wake(); }
	// For a check: where it is, how rough, and how often it was drawn.
	function said(): var { return { at: it.at, aim: it.aim, lean: it.lean, loose: loose, moving: active, shown: shows, stuff: stuff }; }
	property int shows: 0

	// Private.
	readonly property bool calm: still || Water.reduced
	readonly property var of: Sums.STUFF[calm ? "plain" : stuff] ?? Sums.STUFF.plain
	readonly property real long: upright ? height : width
	readonly property real thick: upright ? width : height
	property var it: Sums.kasa()
	property bool active: false
	property bool ready: false
	property real at: 0
	onValueChanged: go()
	onHeldChanged: go()
	onLongChanged: if (ready && !active) show()
	onCalmChanged: if (ready && calm) { Sums.flat(it); show(); }
	function go() {
		if (!ready) return;
		if (Water.reduced) { Sums.place(it, value, long); Sums.flat(it); show(); }
		else if (Sums.place(it, value, long, of, held)) { if (held) show(); wake(); }
		else if (!active) show();
	}
	function wake() { if (active) return; active = true; if (advance(Water.first())) Water.add(root); }
	function advance(dt: real): bool {
		if (Water.reduced) { Sums.flat(it); active = false; } else active = Sums.step(it, dt, long, of);
		show();
		return active;
	}
	function show() {
		shows++;
		const w = i => Sums.high(it, i);
		at = it.at; loose = Sums.loose(it); lit = it.lit;
		wash = of.wash * w(15); lean = it.lean; bow = it.bow; drip = it.drop;
		if (of.waves || loose > 0)
			waves = Qt.matrix4x4(w(0), w(4), w(8), w(12), w(1), w(5), w(9), w(13), w(2), w(6), w(10), w(14), w(3), w(7), w(11), w(15));
	}
	property real loose: 0
	property real wash: 0
	property real lean: 0
	property real bow: 0
	property real lit: 0
	property real drip: 0
	property matrix4x4 waves
	readonly property real front: reach + Math.min(1, reach / 20) * wash
	readonly property real glass: upright ? 1 : 0
	readonly property size area: Qt.size(width, height)
	visible: front > 0
	vertexShader: Qt.resolvedUrl("../shaders/plain.vert.qsb")
	fragmentShader: Qt.resolvedUrl("shaders/kasa.frag.qsb")
	Component.onCompleted: { ready = true; Sums.place(it, value, long); Sums.flat(it); show(); }
	Component.onDestruction: Water.forget(root)
}
