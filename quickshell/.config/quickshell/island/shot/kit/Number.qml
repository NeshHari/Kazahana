import QtQuick
import QtQuick.Shapes as Lines
import qs
import qs.parts
import qs.shot

// A numbered step: a disc that counts by itself. Dragged out, it becomes a drop that points at
// something.
Mark {
	id: root
	readonly property real round: thick * 2.4 + 8
	readonly property bool points: Math.hypot(mark.w, mark.h) > round
	box: Qt.rect(mark.x - round, mark.y - round, 2 * round, 2 * round)
	snaps: false
	// The drop: its sides start from the disc on either side of the point.
	readonly property string drop: {
		if (!points) return "";
		const r = round, far = Math.hypot(mark.w, mark.h), a = Math.atan2(mark.h, mark.w), open = Math.acos(Math.min(1, r / far)) * 0.8;
		const at = t => (r + r * Math.cos(t)) + "," + (r + r * Math.sin(t)), tip = (r + mark.w) + "," + (r + mark.h),
			near = (r + mark.w * 0.55) + "," + (r + mark.h * 0.55);
		return `M${at(a - open)}Q${near} ${tip}Q${near} ${at(a + open)}Z`;
	}
	Loader {
		active: root.points
		sourceComponent: Lines.Shape {
			preferredRendererType: Lines.Shape.CurveRenderer
			Lines.ShapePath {
				fillColor: root.under
				strokeColor: root.under
				strokeWidth: 2
				joinStyle: Lines.ShapePath.RoundJoin
				PathSvg { path: root.drop }
			}
			Lines.ShapePath {
				fillColor: root.colour
				strokeColor: root.colour
				strokeWidth: 0.5
				joinStyle: Lines.ShapePath.RoundJoin
				PathSvg { path: root.drop }
			}
		}
	}
	Rectangle { anchors { fill: parent; margins: -1 } radius: width / 2; color: root.under; visible: !root.points; antialiasing: true }
	Rectangle { anchors.fill: parent; radius: width / 2; color: root.colour; antialiasing: true }
	Label {
		anchors.centerIn: parent
		text: root.sheet?.numbers[root.mark.id] ?? ""
		color: root.written; font { pixelSize: root.round * (text.length > 2 ? 0.8 : 1.15); weight: Font.Medium; features: ({ tnum: 1 }) }
	}
	grips: [{ name: "tip", x: round + mark.w, y: round + mark.h }]
	function pull(name: string, to: point, even: bool): var { return drawn(Qt.point(mark.x, mark.y), to, even); }
	function hits(p: point): string { return Math.hypot(p.x - round, p.y - round) <= round + 3 ? "line" : ""; }
	nothing: false
}
