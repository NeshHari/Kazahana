import QtQuick
import "water.mjs" as Motion

// Smooths a size that something else decides: a panel's, a list's. When that size jumps,
// because a row was removed or another list took its place, `value` moves smoothly to the
// new one. When it is already being animated step by step, `value` follows without lag.
//
//     Extent { id: high; to: list.contentHeight }
//     Rectangle { height: high.value; clip: high.moving }
QtObject {
	id: root
	property real to: 0
	readonly property real value: to + rest.value
	readonly property real velocity: rest.velocity
	property var feel: Water.flow
	property real epsilon: 0.2
	// A change from rest that is larger than this counts as a jump.
	property real leap: 6
	// When false, `value` is always `to`.
	property bool enabled: true
	readonly property bool moving: rest.moving
	signal settled()

	// Go to `to` at once.
	function jump() { rest.from(0); }

	// Private.
	property real had: 0
	property int last: -9
	readonly property Spring rest: Spring { to: 0; feel: root.feel; epsilon: root.epsilon; onSettled: root.settled() }
	onToChanged: {
		const by = had - to;
		const calm = Water.moving === 0 || Water.steps - last > 2;
		had = to; last = Water.steps;
		if (enabled && Motion.leapt(by, calm, leap)) rest.shift(by);
	}
	onEnabledChanged: if (!enabled) jump()
	Component.onCompleted: had = to
}
