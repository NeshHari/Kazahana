import QtQuick
import "water.mjs" as Motion

// Animates a number towards a target.
//
//     Spring { id: wide; to: open ? 600 : 200 }
//     Rectangle { width: wide.value }
//
// Change `to` at any moment, also halfway: it keeps its speed.
QtObject {
	id: root
	property real to: 0
	property real value: 0
	// In units a second.
	property real velocity: 0
	// One of Water's characters, or [seconds to settle, overshoot as a share of the distance].
	property var feel: Water.flow
	// The largest invisible change: 0.2 for pixels, 0.002 for opacity.
	property real epsilon: 0.2
	// The largest overshoot, in units, for any distance. 0 is no limit.
	property real most: 0
	// For a `to` that moves continuously, as under a finger: moves with it instead of lagging.
	property bool follow: false
	property bool enabled: true
	readonly property bool moving: active
	// Held by a Hand: it stays where it is put.
	property bool held: false
	signal settled()

	// Go to `x` at once. This sets `to` and so ends a binding on it: where
	// `to` is bound, use from() instead.
	function jump(x: real) { velocity = 0; value = x; to = x; had = x; }
	// Start at `x` and move to `to`, keeping its binding.
	function from(x: real) { velocity = 0; value = x; placed = true; had = to; wake(); }
	// Add `d` to the value and keep the speed, for when the item itself has jumped.
	function shift(d: real) { value += d; placed = true; wake(); }
	// A push, in units per second.
	function push(v: real) { velocity += v; wake(); }
	// Take it off the clock, place it, and let it go. It moves on to `to` with the speed
	// last given to put().
	function hold() { Water.forget(root); active = false; held = true; }
	function put(x: real, v: real) { value = x; velocity = v; placed = true; }
	function release() { if (!held) return; held = false; had = to; wake(); }

	// Private.
	property bool active: false
	property bool ready: false
	property bool placed: false
	property real had: 0
	property real swing: 0
	readonly property var next: [0, 0]

	function wake() {
		if (!ready || held) return;
		if (most > 0) swing = Motion.capped(feel?.[1] ?? 0, to - value, most);
		if (active) return;
		// A target that is not a number is never reached, and the clock would never stop.
		if (!Number.isFinite(to)) { Water.complain("Spring", "`to` is " + to + ", not a number, so it stays at " + value); return; }
		// Already there, as after jump(): settled() is only for a movement.
		if (!enabled || (value === to && velocity === 0)) { velocity = 0; value = to; return; }
		if (Water.reduced || !Water.sound("Spring", feel)) { finish(); return; }
		if (Motion.still(value, velocity, to, epsilon)) { value = to; return; }
		active = true;
		// The first step at once: the next frame shows it already, instead of
		// the one after.
		if (advance(Water.first())) Water.add(root);
	}
	function finish() {
		velocity = 0;
		value = to;
		had = to;
		active = false;
		settled();
	}
	function advance(dt: real): bool {
		if (Water.reduced) { finish(); return false; }
		if (!enabled) { velocity = 0; value = to; active = false; return false; }
		if (!Number.isFinite(to)) { velocity = 0; active = false; wake(); return false; }
		const past = most > 0 ? swing : feel[1];
		follow ? Motion.follow(value, velocity, had, to, feel[0], past, dt, next)
			: Motion.step(value, velocity, to, feel[0], past, dt, next);
		had = to;
		velocity = next[1];
		if (Motion.still(next[0], next[1], to, epsilon)) {
			finish();
			return false;
		}
		value = next[0];
		return true;
	}
	// A target can still change while the spring is being destroyed, as when a screen goes; wake is gone then.
	onToChanged: wake?.()
	onFeelChanged: if (active && !Water.sound("Spring", feel)) { Water.forget(root); finish(); } else if (active && most > 0) wake?.()
	onFollowChanged: had = to
	// Also called when it is destroyed while it is being made.
	Component.onCompleted: { if (!placed) value = to; had = to; ready = true; wake?.(); }
	Component.onDestruction: Water.forget(root)
}
