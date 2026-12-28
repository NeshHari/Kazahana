import QtQuick
import qs
import "marks.mjs" as Marks

// The base of every mark on a screenshot: where it lies, its grips, and how it answers the
// pointer. A tool in kit/ draws on top of this and overrides only what differs. Points are in
// the sheet's units, except `p` in hits(), which counts from the mark's own corner.
Item {
	id: root
	// The value it shows (marks.mjs), and the sheet it lies on.
	property var mark: ({ x: 0, y: 0, w: 0, h: 0, size: 4, ink: 0, turn: 0, style: "", text: "" })
	property Sheet sheet: null
	// This is the chosen mark.
	property bool active: false

	readonly property color colour: typeof mark.ink === "number" ? Theme.alpha(sheet?.inks[mark.ink] ?? Theme.accent, 1) : mark.ink
	readonly property color written: Theme.contrast(colour, Theme.base) >= Theme.contrast(colour, Theme.text) ? Theme.base : Theme.text
	readonly property real thick: mark.size
	// The dark rim of every line, so that it stands out on any picture.
	readonly property color under: Qt.rgba(0, 0, 0, 0.35)

	// Its area before it is turned.
	property rect box: { const b = Marks.box(mark); return Qt.rect(b.x, b.y, b.w, b.h); }
	x: box.x; y: box.y; width: box.width; height: box.height
	rotation: turns ? mark.turn ?? 0 : 0
	// Where the drag began and ended, from the mark's corner.
	readonly property point tail: Qt.point(mark.x - box.x, mark.y - box.y)
	readonly property point tip: Qt.point(tail.x + mark.w, tail.y + mark.h)

	// Whether it can be turned, and whether it snaps to edges.
	property bool turns: false
	property bool snaps: true
	// The grips: [{ name, x, y }] from its corner. A box has four corners and four sides; a short side only
	// has room for its corners.
	property var grips: Object.keys(Marks.SIDES).filter(n => n.length === 2 || (Marks.SIDES[n][0] === 0.5 ? width : height) >= 40).map(
		name => ({ name: name, x: Marks.SIDES[name][0] * width, y: Marks.SIDES[name][1] * height })
	)
	// The change when a grip is pulled to `to`.
	function pull(name: string, to: point, even: bool): var {
		return Marks.stretched({ x: box.x, y: box.y, w: box.width, h: box.height }, name, to, mark.turn, even);
	}
	// The change when it is first drawn, from one point to another.
	function drawn(from: point, to: point, even: bool): var {
		return Object.assign(
			{ x: from.x, y: from.y }, even ? Marks.squared(to.x - from.x, to.y - from.y) : { w: to.x - from.x, h: to.y - from.y }
		);
	}
	function moved(by: point): var { return { x: mark.x + by.x, y: mark.y + by.y }; }
	// What is at a point: "line" can be dragged at once; "inside" needs a click first, so that you
	// can still draw inside a box; "" is a miss.
	function hits(p: point): string { return Marks.onBox(p, { x: 0, y: 0, w: width, h: height }, thick / 2 + 6, false); }
	// Too small to have been meant.
	property bool nothing: Math.abs(mark.w) < 3 && Math.abs(mark.h) < 3
}
