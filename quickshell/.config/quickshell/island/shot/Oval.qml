import QtQuick
import QtQuick.Shapes

// The outline of an oval that fills this item, with a thin dark rim on both sides.
Shape {
	id: root
	property real thick: 4
	property color colour
	property color under
	preferredRendererType: Shape.CurveRenderer
	component Round: ShapePath {
		fillColor: "transparent"
		PathAngleArc {
			centerX: root.width / 2
			centerY: root.height / 2
			radiusX: Math.max(0.5, (root.width - root.thick) / 2)
			radiusY: Math.max(0.5, (root.height - root.thick) / 2)
			startAngle: 0
			sweepAngle: 360
		}
	}
	Round { strokeWidth: root.thick + 2; strokeColor: root.under }
	Round { strokeWidth: root.thick; strokeColor: root.colour }
}
