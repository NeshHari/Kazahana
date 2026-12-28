import QtQuick
import "water.mjs" as Motion

// The layout and motion of a strand of bubbles: any number of them on a gentle arc, the
// selected one large in the middle. They come out of `home` and go back into it, move as one
// body, and can be dragged and thrown. The physics is in water.mjs, FOAM. Soap draws one bubble.
//
//     Foam { id: strand; count: all.length; place: chosen; area: Qt.size(width, height); home: pill; out: open }
//     Soap { foam: strand; index: 3; picture: photo; fit: cover(photo.implicitWidth, photo.implicitHeight) }
QtObject {
	id: root
	property int count: 0
	// The selected one, which goes to the middle.
	property real place: 0
	// The space they hang in, in pixels.
	property size area: Qt.size(0, 0)
	// The radius of the one in the middle, and of those farthest out.
	property real large: Math.min(0.25 * area.height, 0.28 * area.width)
	property real small: 0.27 * large
	// How far down the area the large one hangs, as a share of its height.
	property real middle: Motion.FOAM.middle
	// The box they come out of and go back into, and whether they are out.
	property rect home: Qt.rect(area.width / 2 - 60, 0, 120, 30)
	property bool out: false
	// The bubble that is in its place from the start instead of coming out of `home`; -1 is none.
	property int stands: -1
	// The first and the last visible bubble, seven at most. With none, `till` is less than `from`.
	readonly property int from: first
	readonly property int till: last
	readonly property bool moving: active
	readonly property bool held: taken
	// Counts up whenever something moved: the signal to call at() again.
	readonly property int steps: beats
	// They have come to rest; they are all back in `home`.
	signal settled()
	signal gone()

	// Bubble i: its middle x and y, its radius r, stretched by `squash` along the angle
	// `lean`, near (1 in the middle, 0 far away), there (0 in `home`, 1 out), empty, and
	// tear, the seconds since its skin tore, or -1. The same object each time: read it, do not keep it.
	function at(i: int): var { return beats < 0 ? null : Motion.foamAt(state, i) ?? nowhere; }
	// Drag the strand. letGo returns the whole number it will come to rest at: set `place` to that.
	function take(x: real, y: real) {
		trace = Motion.hand();
		Motion.touched(trace, x, Date.now() / 1000);
		Motion.foamHold(state, x, y);
		taken = true;
		wake();
	}
	function drag(x: real, y: real) {
		if (!taken) return;
		const now = Date.now() / 1000;
		Motion.touched(trace, x, now);
		Motion.foamDrag(state, x, y, Motion.handSpeed(trace, now));
		wake();
	}
	function letGo(): int {
		if (!taken) return Math.round(state.goal);
		if (Math.abs(Motion.handSpeed(trace, Date.now() / 1000)) < 1) state.v = 0;
		taken = false;
		const to = Motion.foamLetGo(state);
		wake();
		return to;
	}
	// The pointer is at (x, y) on bubble i. A strength from 0 to 1 dents it, below 0 (to -1) it
	// leans towards the pointer, and 0 ends it.
	function poke(i: int, x: real, y: real, strength: real) { Motion.foamPoke(state, i, x, y, strength); wake(); }
	// Tear the skin of bubble i at (x, y), or where it was poked last. It closes again small and clear.
	function burst(i: int, x: var, y: var) {
		const b = Motion.foamAt(state, i);
		if (!b) return;
		Motion.foamBurst(state, i, x === undefined ? b.dx : (x - b.x) / b.r, y === undefined ? b.dy : (y - b.y) / b.r);
		wake();
	}
	// Bring its picture back.
	function refill(i: int) { Motion.foamRefill(state, i); wake(); }
	// Finish all movement at once.
	function jump() { setUp(); state.goal = place; Motion.foamThere(state); show(); }

	// Private.
	property bool active: false
	property bool ready: false
	property bool taken: false
	property int beats: 0
	property int first: 0
	property int last: -1
	property var trace: Motion.hand()
	readonly property var state: Motion.foam()
	readonly property var nowhere: ({ x: 0, y: 0, r: 0, squash: 0, lean: 0, near: 0, there: 0, empty: 0, tear: -1 })

	function setUp() {
		state.count = count; state.out = out; state.stands = stands; state.middle = middle;
		Motion.foamIn(
			state, Math.max(1, area.width), Math.max(1, area.height), Math.max(2, large), Math.max(1, small), home.x, home.y, home.width,
			home.height
		);
	}
	function show() { first = state.from; last = state.till; beats++; }
	function wake() {
		if (!ready) return;
		if (!Number.isFinite(place)) { Water.complain("Foam", "`place` is " + place + ", not a number"); return; }
		setUp();
		if (active) return;
		if (Water.reduced && !taken) { finish(); return; }
		active = true;
		if (advance(Water.first())) Water.add(root);
	}
	function finish() { active = false; Motion.foamThere(state); show(); settled(); if (!out) gone(); }
	function advance(dt: real): bool {
		if (Water.reduced && !taken) { finish(); return false; }
		Motion.foamStep(state, dt);
		if (Motion.foamStill(state)) { finish(); return false; }
		show();
		return true;
	}
	onPlaceChanged: { state.goal = place; wake(); }
	onCountChanged: wake()
	onAreaChanged: wake()
	onLargeChanged: wake()
	onSmallChanged: wake()
	onMiddleChanged: wake()
	onHomeChanged: wake()
	onOutChanged: wake()
	Component.onCompleted: {
		setUp();
		state.goal = place;
		const o = state.out;
		state.out = false;
		Motion.foamThere(state);
		state.out = o;
		ready = true;
		show();
		if (o) wake();
	}
	Component.onDestruction: Water.forget(root)
}
