import QtQuick
import qs.shot
import "../marks.mjs" as Marks

// A box, an oval, or a filled box.
Mark {
	id: root
	turns: true
	readonly property bool oval: mark.style === "oval"
	readonly property real round: oval ? Math.min(width, height) / 2 : 5
	Rectangle {
		visible: !root.oval
		anchors { fill: parent; margins: -1 }
		color: "transparent"; radius: 5; antialiasing: true
		border { width: root.mark.style === "full" ? 1 : root.thick + 2; color: root.under }
		Rectangle {
			anchors { fill: parent; margins: 1 }
			color: root.mark.style === "full" ? root.colour : "transparent"; radius: 4; antialiasing: true
			border { width: root.thick; color: root.colour }
		}
	}
	Loader { active: root.oval; anchors.fill: parent; sourceComponent: Oval { thick: root.thick; colour: root.colour; under: root.under } }
	function hits(p: point): string {
		const at = Marks.onBox(p, { x: 0, y: 0, w: width, h: height }, thick / 2 + 6, oval);
		return at && mark.style === "full" ? "line" : at;
	}
}
