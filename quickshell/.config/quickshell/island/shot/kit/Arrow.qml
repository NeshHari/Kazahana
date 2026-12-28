import QtQuick
import QtQuick.Shapes
import qs.shot
import "../marks.mjs" as Marks

// An arrow, an arrow with two heads, or a plain line. Pulling its middle aside bends it.
Mark {
	id: root
	readonly property var bend: mark.bend ?? { x: 0, y: 0 }
	readonly property real cx: tail.x + mark.w / 2 + 2 * bend.x
	readonly property real cy: tail.y + mark.h / 2 + 2 * bend.y
	readonly property real barb: mark.style === "line" ? 0 : Math.min(thick * 5, Math.hypot(mark.w, mark.h) * 0.6)
	// The two strokes of a head at `at`, for a line that comes from `from`.
	function head(at: point, from: point): string {
		const a = Math.atan2(at.y - from.y, at.x - from.x), l = barb;
		return `M${at.x - l * Math.cos(a - 0.5)},${at.y - l * Math.sin(a - 0.5)}L${at.x},${at.y}L${at.x - l * Math.cos(a + 0.5)},${at.y - l * Math.sin(a + 0.5)}`;
	}
	readonly property string line: `M${tail.x},${tail.y}Q${cx},${cy} ${tip.x},${tip.y}`
		+ (barb ? head(tip, Qt.point(cx, cy)) + (mark.style === "both" ? head(tail, Qt.point(cx, cy)) : "") : "")
	component Line: ShapePath {
		fillColor: "transparent"; capStyle: ShapePath.RoundCap; joinStyle: ShapePath.RoundJoin
		PathSvg { path: root.line }
	}
	Shape {
		preferredRendererType: Shape.CurveRenderer
		Line { strokeWidth: root.thick + 2; strokeColor: root.under }
		Line { strokeWidth: root.thick; strokeColor: root.colour }
	}
	grips: [
		{ name: "tail", x: tail.x, y: tail.y }, { name: "tip", x: tip.x, y: tip.y },
		{ name: "bend", x: tail.x + mark.w / 2 + bend.x, y: tail.y + mark.h / 2 + bend.y }
	]
	function pull(name: string, to: point, even: bool): var {
		if (name === "bend") {
			const by = { x: to.x - mark.x - mark.w / 2, y: to.y - mark.y - mark.h / 2 };
			// Nearly straight is straight.
			return { bend: Marks.gap(to, mark, { x: mark.x + mark.w, y: mark.y + mark.h }) < 4 ? null : by };
		}
		const end = name === "tip" ? { x: mark.x, y: mark.y } : { x: mark.x + mark.w, y: mark.y + mark.h };
		const by = even ? Marks.straight(to.x - end.x, to.y - end.y) : { w: to.x - end.x, h: to.y - end.y };
		return name === "tip" ? by : { x: end.x + by.w, y: end.y + by.h, w: -by.w, h: -by.h };
	}
	function drawn(from: point, to: point, even: bool): var {
		return Object.assign(
			{ x: from.x, y: from.y }, even ? Marks.straight(to.x - from.x, to.y - from.y) : { w: to.x - from.x, h: to.y - from.y }
		);
	}
	snaps: false
	function hits(p: point): string { return Marks.onBent(p, tail, tip, bend) <= thick / 2 + 7 ? "line" : ""; }
}
