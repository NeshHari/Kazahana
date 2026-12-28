import QtQuick
import qs
import qs.parts
import qs.shot
import "../marks.mjs" as Marks

// Measures a distance in screen pixels, as in the saved picture.
Mark {
	id: root
	readonly property real far: Math.hypot(mark.w, mark.h)
	readonly property int dots: Math.round(far * (sheet?.dense ?? 1))
	Item {
		x: root.tail.x; y: root.tail.y; width: root.far; transformOrigin: Item.TopLeft
		rotation: Math.atan2(root.mark.h, root.mark.w) * 180 / Math.PI
		component Bar: Rectangle {
			property real w; property real h
			width: w; height: h; color: root.colour; antialiasing: true; radius: Math.min(w, h) / 2
			Rectangle { z: -1; anchors { fill: parent; margins: -1 } color: root.under; radius: parent.radius + 1; antialiasing: true }
		}
		Bar { w: root.far; h: Math.max(1.5, root.thick / 2); y: -h / 2 }
		Bar { w: Math.max(1.5, root.thick / 2); h: root.thick * 4; x: 0; y: -h / 2 }
		Bar { w: Math.max(1.5, root.thick / 2); h: root.thick * 4; x: root.far - w; y: -h / 2 }
	}
	// The label is always upright, and beside the line where the line is too short for it.
	Rectangle {
		readonly property bool upright: Math.abs(root.mark.h) > Math.abs(root.mark.w)
		readonly property bool room: root.far > (upright ? height : width) + 24
		x: root.width / 2 - width / 2 + (!room && upright ? width / 2 + root.thick * 2 + 8 : 0)
		y: root.height / 2 - height / 2 + (!room && !upright ? height / 2 + root.thick * 2 + 8 : 0)
		width: said.implicitWidth + 16; height: said.implicitHeight + 6; radius: height / 2
		color: root.colour
		border { width: 1; color: root.under }
		Label {
			id: said; anchors.centerIn: parent
			text: root.dots + " px"
			color: root.written
			font { pixelSize: Theme.type.body + (root.thick - 4); weight: Font.Medium; features: ({ tnum: 1 }) }
		}
	}
	grips: [{ name: "tail", x: tail.x, y: tail.y }, { name: "tip", x: tip.x, y: tip.y }]
	// Nearly level or upright snaps to it: mostly you measure straight across or down.
	function level(w: real, h: real, even: bool): var {
		return even || Math.abs(w) > 8 * Math.abs(h) || Math.abs(h) > 8 * Math.abs(w) ? Marks.straight(w, h) : { w: w, h: h };
	}
	function pull(name: string, to: point, even: bool): var {
		const end = name === "tip" ? { x: mark.x, y: mark.y } : { x: mark.x + mark.w, y: mark.y + mark.h },
			by = level(to.x - end.x, to.y - end.y, even);
		return name === "tip" ? by : { x: end.x + by.w, y: end.y + by.h, w: -by.w, h: -by.h };
	}
	function drawn(from: point, to: point, even: bool): var {
		return Object.assign({ x: from.x, y: from.y }, level(to.x - from.x, to.y - from.y, even));
	}
	function hits(p: point): string { return Marks.gap(p, tail, tip) <= thick + 6 ? "line" : ""; }
}
