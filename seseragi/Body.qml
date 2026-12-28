import QtQuick
import "water.mjs" as Motion

// Positions in a row, coupled to each other: push one and its neighbours follow, and all come
// to rest together.
//
//     Body { id: dots; to: model.map((_, i) => i * 18 + (i > at ? 19 : 0)) }
//     Rectangle { x: dots.values[index] ?? 0 }
//
// Change `to` at any time, also halfway: each keeps its speed.
QtObject {
	id: root
	// The targets, a list of numbers.
	property var to: []
	// The current positions, and the speeds in units a second.
	property var values: []
	property var velocities: []
	property var feel: Water.flow
	// How strongly neighbours are coupled. 0 makes them independent.
	property real link: Motion.LINK
	property real epsilon: 0.2
	property bool enabled: true
	readonly property bool moving: active
	signal settled()

	// Go to the target at once.
	function jump() { values = to.slice(); velocities = to.map(() => 0); }

	// Private.
	property bool active: false
	property bool ready: false

	function wake() {
		if (!ready) return;
		if (!Array.isArray(to)) { Water.complain("Body", "`to` is a list of numbers, one for each thing in the row, not " + to); return; }
		// An added item starts at its target.
		if (values.length !== to.length) {
			const v = to.map((x, i) => i < values.length ? values[i] : x), u = to.map((_, i) => velocities[i] ?? 0);
			values = v; velocities = u;
		}
		if (active) return;
		if (to.some(x => !Number.isFinite(x))) {
			Water.complain("Body", "`to` has something in it that is not a number: " + JSON.stringify(to));
			return;
		}
		if (enabled && (Water.reduced || !Water.sound("Body", feel))) { finish(); return; }
		if (!enabled || Motion.stillAll(values, velocities, to, epsilon)) { jump(); return; }
		active = true;
		if (advance(Water.first())) Water.add(root);
	}
	function finish() { jump(); active = false; settled(); }
	function advance(dt: real): bool {
		if (Water.reduced) { finish(); return false; }
		if (!enabled) { jump(); active = false; return false; }
		if (to.some(x => !Number.isFinite(x))) { active = false; wake(); return false; }
		const next = Motion.together(values, velocities, to, feel[0], feel[1], link, dt);
		if (Motion.stillAll(next[0], next[1], to, epsilon)) {
			finish();
			return false;
		}
		values = next[0];
		velocities = next[1];
		return true;
	}
	onToChanged: wake?.() // gone while it is being destroyed
	Component.onCompleted: { jump(); ready = true; }
	Component.onDestruction: Water.forget(root)
}
