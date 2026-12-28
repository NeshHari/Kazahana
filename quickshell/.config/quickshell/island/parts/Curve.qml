import QtQuick
import QtQuick.Shapes
import qs

// Readings as one smooth line, with its colour fading out below it. It goes
// through every reading and never past one (monotone cubic), so it does not show
// what was not measured.
//   Curve { values: [12, 14, 13]; low: 10; high: 20; colour: Theme.hue("peach") }
Item {
	id: root
	property var values: []
	property real low: 0
	property real high: 1
	property color colour: Theme.accent
	property real thick: 2
	property bool filled: true
	function px(i: int): real { return values.length > 1 ? width * i / (values.length - 1) : 0; }
	function py(v: real): real { return height - thick - (height - 2 * thick) * (v - low) / Math.max(1e-9, high - low); }
	readonly property var parts: {
		const n = values.length, out = [];
		if (n < 2 || width <= 0) return out;
		const y = values.map(v => py(v)), step = width / (n - 1), d = [], m = [];
		for (let i = 0; i < n - 1; i++) d.push(y[i + 1] - y[i]);
		for (let i = 0; i < n; i++)
			m.push(i === 0 ? d[0] : i === n - 1 ? d[n - 2] : d[i - 1] * d[i] <= 0 ? 0 : 2 * d[i - 1] * d[i] / (d[i - 1] + d[i]));
		for (let i = 0; i < n - 1; i++)
			out.push([step * i + step / 3, y[i] + m[i] / 3, step * (i + 1) - step / 3, y[i + 1] - m[i + 1] / 3, step * (i + 1), y[i + 1]]);
		return out;
	}
	readonly property string path: {
		if (!parts.length) return "";
		return "M 0 " + py(values[0]).toFixed(2) + parts.map(p => " C " + p.map(v => v.toFixed(2)).join(" ")).join("");
	}
	Shape {
		anchors.fill: parent
		visible: root.path !== ""
		preferredRendererType: Shape.CurveRenderer
		ShapePath {
			strokeColor: "transparent"
			fillGradient: LinearGradient {
				x1: 0; y1: 0; x2: 0; y2: root.height
				GradientStop { position: 0; color: Theme.alpha(root.colour, root.filled ? 0.32 : 0) }
				GradientStop { position: 1; color: Theme.alpha(root.colour, 0) }
			}
			PathSvg { path: root.path ? root.path + " L " + root.width + " " + root.height + " L 0 " + root.height + " Z" : "" }
		}
		ShapePath {
			strokeColor: root.colour
			strokeWidth: root.thick
			fillColor: "transparent"
			capStyle: ShapePath.RoundCap
			joinStyle: ShapePath.RoundJoin
			PathSvg { path: root.path }
		}
	}
}
