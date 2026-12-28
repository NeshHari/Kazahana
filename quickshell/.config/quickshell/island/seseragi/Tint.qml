import QtQuick
import "water.mjs" as Motion

// Animates a colour in OKLab, evenly to the eye. Like any spring it can be reversed halfway.
//
//     Tint { id: ink; to: chosen ? "#89b4fa" : "#585b70" }
//     Rectangle { color: ink.value }
QtObject {
	id: root
	property color to: "transparent"
	property color value: "transparent"
	property var feel: Water.still
	property bool enabled: true
	readonly property bool moving: active
	signal settled()

	// Private. Four numbers each: lightness, two axes of colour, and opacity.
	property var at: [0, 0, 0, 0]
	property var speeds: [0, 0, 0, 0]
	property var goal: [0, 0, 0, 0]
	property bool active: false
	property bool ready: false

	function lab(c: color): var { return [...Motion.toLab(c.r, c.g, c.b), c.a]; }
	function finish() { value = to; at = goal; speeds = [0, 0, 0, 0]; active = false; settled(); }
	function wake() {
		if (!ready) return;
		goal = lab(to);
		// A transparent colour has no hue: it takes that of the other end.
		if (goal[3] === 0) goal = [at[0], at[1], at[2], 0];
		if (at[3] === 0) at = [goal[0], goal[1], goal[2], 0];
		if (active) return;
		if (!enabled) { value = to; at = goal; return; }
		if (goal.every((g, i) => g === at[i])) { value = to; return; }
		if (Water.reduced || !Water.sound("Tint", feel)) { finish(); return; }
		active = true;
		if (advance(Water.first())) Water.add(root);
	}
	function advance(dt: real): bool {
		if (Water.reduced) { finish(); return false; }
		if (!enabled) { value = to; at = goal; speeds = [0, 0, 0, 0]; active = false; return false; }
		const x = [], v = [];
		let rest = true;
		for (let i = 0; i < 4; i++) {
			const next = Motion.step(at[i], speeds[i], goal[i], feel[0], feel[1], dt);
			x.push(next[0]); v.push(next[1]);
			// Less than one step of 255.
			if (!Motion.still(next[0], next[1], goal[i], 0.002)) rest = false;
		}
		if (rest) { finish(); return false; }
		at = x; speeds = v;
		const c = Motion.fromLab(x[0], x[1], x[2]);
		value = Qt.rgba(c[0], c[1], c[2], Math.min(1, Math.max(0, x[3])));
		return true;
	}
	onToChanged: wake?.() // gone while it is being destroyed
	Component.onCompleted: { value = to; at = goal = lab(to); ready = true; }
	Component.onDestruction: Water.forget(root)
}
