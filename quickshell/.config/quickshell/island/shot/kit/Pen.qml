import QtQuick
import QtQuick.Shapes
import qs.shot
import "../marks.mjs" as Marks

// A freehand line, smoothed. `points` count from the mark's corner; `was` is its first width and
// height, from which it is stretched.
Mark {
	id: root
	turns: true; snaps: false
	readonly property var points: mark.points ?? []
	readonly property real sx: mark.was ? width / Math.max(1, mark.was[0]) : 1
	readonly property real sy: mark.was ? height / Math.max(1, mark.was[1]) : 1
	readonly property string line: Marks.path(points, sx, sy)
	readonly property bool growing: mark.raw !== undefined && mark.raw !== null
	component Line: Shape {
		property string line
		property real thick
		property color ink
		preferredRendererType: Shape.CurveRenderer
		ShapePath {
			fillColor: "transparent"
			capStyle: ShapePath.RoundCap
			joinStyle: ShapePath.RoundJoin
			strokeWidth: thick
			strokeColor: ink
			PathSvg { path: line }
		}
	}
	Line { visible: !root.growing; line: root.growing ? "" : root.line; thick: root.thick + 2; ink: root.under }
	Line { visible: !root.growing; line: root.growing ? "" : root.line; thick: root.thick; ink: root.colour }
	// While being drawn, the line is split into pieces and only the last is rebuilt, so a long line
	// costs no more than a short one.
	readonly property int long: 32
	ListModel { id: stretches }
	Repeater { model: stretches; Line { required property string d; line: d; thick: root.thick + 2; ink: root.under } }
	Repeater { model: stretches; Line { required property string d; line: d; thick: root.thick; ink: root.colour } }
	onMarkChanged: feed()
	function feed() {
		// Not `growing`: its binding may not have updated yet.
		if (!mark.raw) { stretches.clear(); return; }
		const n = mark.raw.length;
		if (!n) return;
		for (let i = Math.max(0, stretches.count - 1); i * long < n; i++) {
			const d = Marks.stretch(mark.raw, i * long, (i + 1) * long);
			if (i < stretches.count) stretches.setProperty(i, "d", d); else stretches.append({ d: d });
		}
	}
	// Adds a point while drawing; ended() then keeps only the points the shape needs.
	function along(to: point): var {
		const raw = mark.raw ?? [];
		return Marks.inked(raw, Qt.point(to.x - mark.x, to.y - mark.y)) ? { raw: raw } : null;
	}
	function ended(): var {
		const all = Marks.thinned(mark.raw ?? []), b = Marks.round(all.map(([x, y]) => [x, y, 0, 0]));
		return {
			x: mark.x + b.x, y: mark.y + b.y, w: b.w, h: b.h, was: [b.w, b.h], points: all.map(([x, y]) => [x - b.x, y - b.y]), raw: null
		};
	}
	function hits(p: point): string {
		for (let i = 0; i < points.length; i++) {
			const a = points[Math.max(0, i - 1)], b = points[i];
			if (Marks.gap(p, { x: a[0] * sx, y: a[1] * sy }, { x: b[0] * sx, y: b[1] * sy }) <= thick / 2 + 7) return "line";
		}
		return "";
	}
	nothing: (mark.raw ?? points).length < 2
}
