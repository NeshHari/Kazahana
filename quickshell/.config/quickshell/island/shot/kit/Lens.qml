import QtQuick
import qs
import qs.parts
import qs.shot
import "../marks.mjs" as Marks

// Shows a small part of the picture enlarged beside it, a whole number of times, so that it stays sharp.
// Both can be moved: the small frame, and the enlarged copy.
Mark {
	id: root
	readonly property real times: Number(mark.style) || 2
	readonly property var at: mark.at ?? { x: 0, y: 0 }
	// The enlarged copy, from the corner of the small frame.
	readonly property rect large: Qt.rect(
		whole(box.x + width / 2 + at.x - width * times / 2) - box.x, whole(box.y + height / 2 + at.y - height * times / 2) - box.y,
		width * times, height * times
	)
	function whole(v: real): real { const d = sheet?.dense ?? 1; return Math.round(v * d) / d; }
	// The line between the two.
	Rectangle {
		readonly property real far: Math.hypot(root.at.x, root.at.y)
		x: root.width / 2; y: root.height / 2 - height / 2; width: far; height: 2; antialiasing: true
		transformOrigin: Item.Left; rotation: Math.atan2(root.at.y, root.at.x) * 180 / Math.PI
		color: root.colour
	}
	// The small part again, so that the line does not cover it.
	ShaderEffectSource {
		anchors.fill: parent
		sourceItem: root.sheet?.base ?? null
		sourceRect: root.box
		smooth: false
		textureSize: Qt.size(Math.max(1, Math.round(width * root.sheet.dense)), Math.max(1, Math.round(height * root.sheet.dense)))
	}
	Rectangle { anchors { fill: parent; margins: -2 } color: "transparent"; radius: 4; border { width: 2; color: root.colour } }
	Item {
		x: root.large.x; y: root.large.y; width: root.large.width; height: root.large.height
		Clip {
			anchors.fill: parent; radius: 12
			ShaderEffectSource {
				anchors.fill: parent
				sourceItem: root.sheet?.base ?? null
				sourceRect: root.box
				smooth: false
				textureSize: Qt.size(
					Math.max(1, Math.round(root.width * root.sheet.dense)), Math.max(1, Math.round(root.height * root.sheet.dense))
				)
			}
		}
		Rectangle {
			anchors { fill: parent; margins: -root.thick / 2 - 1 }
			color: "transparent"
			radius: 12 + root.thick / 2
			border { width: root.thick / 2 + 2; color: root.under }
		}
		Rectangle {
			anchors { fill: parent; margins: -root.thick / 2 }
			color: "transparent"
			radius: 12 + root.thick / 2
			border { width: Math.max(2, root.thick / 2 + 1); color: root.colour }
		}
	}
	grips: [
		...Object.keys(Marks.SIDES).filter(n => n.length === 2).map(
			n => ({ name: n, x: Marks.SIDES[n][0] * width, y: Marks.SIDES[n][1] * height })
		),
		{ name: "large", x: large.x + large.width / 2, y: large.y + large.height / 2 }]
	function pull(name: string, to: point, even: bool): var {
		if (name === "large") return { at: { x: to.x - box.x - width / 2, y: to.y - box.y - height / 2 } };
		return Marks.stretched({ x: box.x, y: box.y, w: width, h: height }, name, to, 0, even);
	}
	function drawn(from: point, to: point, even: bool): var {
		const by = even ? Marks.squared(to.x - from.x, to.y - from.y) : { w: to.x - from.x, h: to.y - from.y },
			m = { x: from.x, y: from.y, w: by.w, h: by.h };
		return Object.assign(m, { at: Marks.beside(Marks.box(m), times, sheet.part) });
	}
	function hits(p: point): string {
		if (Marks.inside(p, { x: large.x, y: large.y, w: large.width, h: large.height }, 4)) return "large";
		return Marks.onBox(p, { x: 0, y: 0, w: width, h: height }, 6, false) ? "inside" : "";
	}
}
