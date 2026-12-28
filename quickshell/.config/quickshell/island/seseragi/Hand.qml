import QtQuick
import "water.mjs" as Motion

// Connects a drag to a Spring. While held, the spring is exactly where the hand puts it;
// when let go, it continues at the hand's speed.
//
//     Spring { id: page; to: 0; epsilon: 0.001 }
//     Hand { id: hand; spring: page; gain: -1 / 600; low: -1; high: 1; give: 0.2 }
//     DragHandler {
//         target: null
//         onActiveChanged: active ? hand.take(translation.x) : hand.letGo(end => page.to = Math.round(end))
//         onTranslationChanged: hand.moveTo(translation.x)
//     }
QtObject {
	id: root
	property Spring spring
	// How far the spring goes for one unit of the hand.
	property real gain: 1
	// The limits, in the spring's units. It can be pulled past them by up to `give`, with
	// growing resistance.
	property real low: -Infinity
	property real high: Infinity
	property real give: 0
	// Whether a pause before letting go counts as standing still. Set it to false for a wheel,
	// which only ends by sending nothing more.
	property bool rests: true
	readonly property bool held: spring?.held ?? false
	// The hand's speed when it last moved, in its own units a second.
	readonly property real speed: pace
	// Where it would glide to if it were let go now, in the spring's units.
	readonly property real end: (spring?.value ?? 0) + Motion.glide(pace) * gain

	// Start a drag. `at` is where the hand is, for moveTo().
	function take(at: real) {
		if (!spring) { Water.complain("Hand", "it has no `spring` to move"); return; }
		last = at || 0; way = 0; pace = 0;
		raw = spring.value;
		spring.hold();
		state = Motion.hand();
		Motion.touched(state, 0, clock());
	}
	// Move by a distance. moveTo() moves to a position.
	function move(by: real) {
		if (!held) return;
		way += by; raw += by * gain;
		const t = clock();
		Motion.touched(state, way, t);
		pace = Motion.handSpeed(state, t);
		// Past a limit the spring moves slower than the hand, and so its speed is lower too.
		const x = Motion.between(raw, low, high, give), was = Motion.between(raw - 0.01 * gain, low, high, give);
		spring.put(x, pace * (x - was) / 0.01);
	}
	function moveTo(at: real) { if (held) { const by = at - last; last = at; move(by); } }
	// End the drag. `choose` is called with the value the spring would glide to: set its `to` there.
	function letGo(choose: var) {
		if (!held) return;
		if (rests) {
			const v = Motion.handSpeed(state, clock());
			spring.put(spring.value, pace ? spring.velocity * v / pace : 0);
			pace = v;
		}
		if (choose) choose(end);
		spring.release();
	}

	// Private.
	property var state: Motion.hand()
	property real pace: 0
	property real last: 0
	property real way: 0
	property real raw: 0
	property var clock: () => Date.now() / 1000
}
