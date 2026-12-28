import QtQuick
import "water.mjs" as Motion

// Items in a row that appear one after another, from one of them outward, each on its own
// spring from 0 to 1. Reversed halfway, the wave runs back from where it is: the last to
// appear are the first to go.
//
//     Wave { id: wave; count: 8; on: open; from: chosen }
//     Rectangle { opacity: wave.values[index] ?? 0; y: 12 * (1 - opacity) }
QtObject {
	id: root
	property int count: 0
	property bool on: false
	// The index it starts at. 1.5 is between two.
	property real from: 0
	// Seconds from one to the next.
	property real gap: 0.025
	// The last one starts no later than this, in seconds: a long row gets shorter gaps.
	// 0 is no limit.
	property real within: 0
	property var feel: Water.flow
	property real epsilon: 0.002
	property bool enabled: true
	readonly property var values: wave.values
	readonly property bool moving: active
	signal settled()

	// Go to the end at once.
	function jump() {
		const w = Motion.wave(count);
		if (on) { w.values.fill(1); w.front = Math.max(from, count - 1 - from, 0) + 0.5; }
		wave = w;
	}
	// Start from the beginning.
	function again() { wave = Motion.wave(count); wake(); }

	// Private.
	property var wave: Motion.wave(0)
	property bool active: false
	property bool ready: false

	function finish() { jump(); active = false; settled(); }
	function wake() {
		if (!ready || active) return;
		if (Motion.calmed(wave, on, from, epsilon)) return;
		if (!enabled) { jump(); return; }
		if (Water.reduced || !Water.sound("Wave", feel)) { finish(); return; }
		active = true;
		if (advance(Water.first())) Water.add(root);
	}
	function advance(dt: real): bool {
		if (Water.reduced) { finish(); return false; }
		if (!enabled) { jump(); active = false; return false; }
		const next = Motion.waved(wave, on, from, Motion.spaced(count, from, gap, within), feel[0], feel[1], dt);
		if (Motion.calmed(next, on, from, epsilon)) { finish(); return false; }
		wave = next;
		return true;
	}
	onOnChanged: wake()
	// At rest this only sets where the next wave starts. A running wave uses it from its next step.
	onFromChanged: if (ready && !active) jump()
	onCountChanged: if (ready) { Water.forget(root); active = false; jump(); }
	Component.onCompleted: { if (on && enabled) { wave = Motion.wave(count); ready = true; wake(); } else { jump(); ready = true; } }
	Component.onDestruction: Water.forget(root)
}
