import QtQuick

// A box with a spring on each side. The leading side is faster, so the box stretches on the
// way and contracts on arrival.
//
//     Drop { id: blob; x: 10 + at * 18; y: 0; width: 30; height: 11 }
//     Rectangle { x: blob.left; y: blob.top; width: blob.wide; height: blob.high }
QtObject {
	id: root
	// The target box.
	property real x: 0
	property real y: 0
	property real width: 0
	property real height: 0
	property var feel: Water.flow
	// How much sooner the front arrives. 0 keeps the box rigid.
	property real stretch: 0.3
	// The largest overshoot of a side, in pixels. A share of a long distance would be a lurch.
	property real most: 12
	property bool enabled: true

	// The current box.
	readonly property real left: l.value
	readonly property real right: r.value
	readonly property real top: t.value
	readonly property real bottom: b.value
	readonly property real wide: Math.max(0, r.value - l.value)
	readonly property real high: Math.max(0, b.value - t.value)
	readonly property bool moving: l.moving || r.moving || t.moving || b.moving

	// Go to the target at once.
	function jump() { aim(); for (const s of [l, r, t, b]) s.jump(s.to); }

	// Private.
	property bool rightward: true
	property bool downward: true
	property real middleX: 0
	property real middleY: 0
	readonly property var quick: [feel[0] * (1 - stretch * 0.5), feel[1]]
	readonly property var slow: [feel[0] * (1 + stretch * 0.5), feel[1] * 0.6]

	function aim() {
		const cx = x + width / 2, cy = y + height / 2;
		if (Math.abs(cx - middleX) > 0.5) rightward = cx > middleX;
		if (Math.abs(cy - middleY) > 0.5) downward = cy > middleY;
		middleX = cx; middleY = cy;
		l.to = x; r.to = x + width; t.to = y; b.to = y + height;
	}
	// Later in the same tick, so that a new x and a new width are one movement.
	property bool due: false
	function soon() { if (!due) { due = true; Qt.callLater(now); } }
	// Still called when the Drop was destroyed in the same tick; its functions are gone then.
	function now() { if (!aim) return; due = false; aim(); }
	onXChanged: soon()
	onYChanged: soon()
	onWidthChanged: soon()
	onHeightChanged: soon()
	Component.onCompleted: jump()

	readonly property Spring l: Spring { enabled: root.enabled; most: root.most; feel: root.rightward ? root.slow : root.quick }
	readonly property Spring r: Spring { enabled: root.enabled; most: root.most; feel: root.rightward ? root.quick : root.slow }
	readonly property Spring t: Spring { enabled: root.enabled; most: root.most; feel: root.downward ? root.slow : root.quick }
	readonly property Spring b: Spring { enabled: root.enabled; most: root.most; feel: root.downward ? root.quick : root.slow }
}
