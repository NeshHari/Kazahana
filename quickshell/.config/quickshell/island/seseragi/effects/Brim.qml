import QtQuick
import ".."
import "brim.mjs" as Sums

// A thick liquid that lies in a pill as far as something has come, a song for one, and whose
// surface is the sound that is heard: it comes in at the front and runs back from there. Fed with
// the lines of `watari hear`. To a place further off it flows, and pour() lets it run out and come
// in anew.
//
//     Brim { anchors.fill: parent; radius: height / 2; value: 0.4; color: "#cba6f7"; line: "#33cdd6f4" }
//
// While it is fed it steps with the lines, not with Water's clock: a song that goes on for an hour
// is no movement others have to wait for. Only what flows, and the calm after the last sound, is on
// that clock. With `still`, or less motion, it lies flat at its place.
ShaderEffect {
	id: root
	// How far, 0 to 1, and how much of that is added in a second as it goes on by itself.
	property real value: 0
	property real pace: 0
	// Nobody knows how far: then all of it is full, and the sound comes in at its middle.
	property bool endless: false
	// It stands in a glass and rises, for a pill that is higher than it is wide.
	property bool upright: false
	property bool still: false
	property real radius: Math.min(width, height) / 2
	property color color: "#cba6f7"
	property color deep: Qt.darker(color, 1.25)
	property color shine: Qt.lighter(color, 1.15)
	property color film: "#22808080"
	// How deep it lies, how far a loud sound lifts it, and above which height it is thin.
	property real depth: 7
	readonly property real rest: depth * full
	property real lift: 6
	readonly property real swing: lift * Math.min(1, full)
	property real clear: 9
	property real thin: 0.3
	// How far it is from one of the 32 loudnesses to the next, and how far a wave gets.
	property real spot: upright ? 2.6 : 4.2
	property real reach: upright ? 26 : 110
	property real dots: 1
	// Every how many lines it is drawn: 2 is 30 times a second.
	property int every: 2
	readonly property bool moving: active || fed
	readonly property real at: it.at

	function hear(line: string) {
		if (lies) return;
		const more = Sums.hear(it, line);
		if (!more) { hush(); return; }
		fed = true;
		if (active) return;
		Sums.step(it, 1 / 60, pace);
		if (++lines >= every) { lines = 0; show(); }
	}
	// Nothing more will be heard.
	function hush() { if (!fed) return; fed = false; Sums.hush(it); wake(); }
	function pour() { if (lies) return; Sums.pour(it); wake(); }

	// For a check: how far it has come, how high its surface stands and how often it was drawn.
	function said(): var {
		return {
			at: it.at, aim: it.aim, full: it.high, now: it.now, waves: Math.max(...it.past.map(Math.abs)), moving: moving, shown: shows
		};
	}
	property int shows: 0

	// Private.
	readonly property bool lies: still || Water.reduced
	property var it: Sums.brim()
	property bool fed: false
	property bool active: false
	property bool ready: false
	property int lines: 0
	onValueChanged: go()
	onLiesChanged: { fed = false; go(); }
	function go() {
		if (!ready) return;
		if (lies) { Sums.place(it, value, true); Sums.flat(it); show(); return; }
		if (Sums.place(it, value)) wake(); else if (!fed && !active) { it.at = it.aim; show(); }
	}
	function wake() { if (!ready || active || lies) return; active = true; Water.add(root); }
	function advance(dt: real): bool {
		if (lies) { active = false; return false; }
		Sums.step(it, dt, fed ? pace : 0);
		show();
		// The lines take over again.
		if (fed ? Sums.flows(it) : Sums.moves(it)) return true;
		if (!fed) it.at = it.aim;
		active = false;
		return false;
	}
	function show() {
		shows++;
		const n = [it.now, ...it.past],
			mat = f => Qt.matrix4x4(
				n[f], n[f + 4], n[f + 8], n[f + 12], n[f + 1], n[f + 5], n[f + 9], n[f + 13], n[f + 2], n[f + 6], n[f + 10], n[f + 14],
				n[f + 3], n[f + 7], n[f + 11], n[f + 15]
			);
		pastA = mat(0); pastB = mat(16); phase = it.phase;
		part = it.at; full = it.high; lean = Math.max(-2.5, Math.min(6, it.speed * 5)) * Math.min(1, full);
	}
	property real part: 0
	property real full: 0
	property real phase: 0
	property real lean: 0
	property matrix4x4 pastA
	property matrix4x4 pastB
	readonly property real glass: upright ? 1 : 0
	// Small numbers first lie in the round of the pill, where little of it is to be seen.
	readonly property real begin: upright ? 2 : radius * 0.45
	readonly property real front: upright ? (endless ? height * 0.42 : begin + (height - begin - 1) * part) * full
		: endless ? width + 20 : begin + (width - 4 - begin) * part
	readonly property real source: endless || upright ? width / 2 : front
	readonly property real both: endless || upright ? 1 : 0
	readonly property size area: Qt.size(width, height)
	vertexShader: Qt.resolvedUrl("../shaders/plain.vert.qsb")
	fragmentShader: Qt.resolvedUrl("shaders/brim.frag.qsb")
	Component.onCompleted: { ready = true; go(); if (lies) return; wake(); }
	Component.onDestruction: Water.forget(root)
}
