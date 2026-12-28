import QtQuick
import qs.shot
import "../marks.mjs" as Marks

// A highlighter. Over text it follows the lines, one band for each, like a selection. The letters
// keep their colour: the shader tints only what is behind them.
Mark {
	id: root
	// The bands, from the mark's corner.
	readonly property var rows: mark.rows ?? [[0, 0, width, height]]
	readonly property real sx: mark.was ? width / Math.max(1, mark.was[0]) : 1
	readonly property real sy: mark.was ? height / Math.max(1, mark.was[1]) : 1
	Repeater {
		model: root.rows.length
		ShaderEffect {
			required property int index
			readonly property var row: root.rows[index] ?? [0, 0, 0, 0]
			x: row[0] * root.sx; y: row[1] * root.sy; width: row[2] * root.sx; height: row[3] * root.sy
			readonly property var source: root.sheet?.seen ?? null
			readonly property color ink: root.colour
			readonly property size box: Qt.size(width, height)
			readonly property rect part: Qt.rect(
				(root.x + x) / root.sheet.width, (root.y + y) / root.sheet.height, width / root.sheet.width, height / root.sheet.height
			)
			readonly property size sheet: Qt.size(root.sheet.width, root.sheet.height)
			readonly property real radius: Math.min(4, height / 2)
			vertexShader: Qt.resolvedUrl("../../seseragi/shaders/plain.vert.qsb")
			fragmentShader: Qt.resolvedUrl("../shaders/marker.frag.qsb")
		}
	}
	function drawn(from: point, to: point, even: bool): var {
		const rows = Marks.bands(sheet.lines, from, to, thick * 5), b = Marks.round(rows);
		return { x: b.x, y: b.y, w: b.w, h: b.h, was: [b.w, b.h], rows: rows.map(r => [r[0] - b.x, r[1] - b.y, r[2], r[3]]) };
	}
	function hits(p: point): string {
		return rows.some(r => Marks.inside(p, { x: r[0] * sx, y: r[1] * sy, w: r[2] * sx, h: r[3] * sy }, 3)) ? "inside" : "";
	}
}
