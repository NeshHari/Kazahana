import QtQuick
import qs
import qs.shot

// Text, plain or on a ground in its colour. Its box follows from the text and the letter size.
Mark {
	id: root
	turns: true
	readonly property bool ground: mark.style === "ground"
	readonly property real pad: ground ? thick * 1.6 : 0
	box: Qt.rect(mark.x, mark.y, Math.max(2, writing.implicitWidth) + 2 * pad, writing.implicitHeight + pad)
	Rectangle {
		visible: root.ground
		anchors.fill: parent; radius: Math.min(height / 2, root.thick * 2); antialiasing: true
		color: root.colour
	}
	Text {
		id: writing
		x: root.pad; y: root.pad / 2
		text: root.mark.text
		color: root.ground ? root.written : root.colour
		font { family: Theme.font; pixelSize: root.thick * 7; weight: Font.Medium }
		textFormat: Text.PlainText
		style: root.ground ? Text.Normal : Text.Outline; styleColor: root.under
	}
	// The cursor. It does not blink: at rest the editor draws no frames.
	Rectangle {
		visible: root.active && root.sheet.writing
		readonly property var line: root.mark.text.split("\n")
		x: root.pad + end.advanceWidth + 1
		y: root.pad / 2 + (writing.implicitHeight / Math.max(1, writing.lineCount)) * (line.length - 1) + 2
		width: 2; height: writing.implicitHeight / Math.max(1, writing.lineCount) - 4; radius: 1
		color: root.ground ? root.written : Theme.accent
		TextMetrics { id: end; font: writing.font; text: root.mark.text.split("\n").pop() }
	}
	// One grip, for the letter size. It lies on the frame, clear of the last letter.
	grips: [{ name: "se", x: width + 7, y: height + 7 }]
	function pull(name: string, to: point, even: bool): var {
		const c = Qt.point(box.x + box.width / 2, box.y + box.height / 2),
			far = Math.hypot(to.x - c.x, to.y - c.y) / Math.max(1, Math.hypot(box.width + 14, box.height + 14) / 2);
		return { size: Math.max(2, Math.min(16, Math.round(mark.size * far))) };
	}
	function hits(p: point): string { return p.x > -6 && p.y > -4 && p.x < width + 6 && p.y < height + 4 ? "line" : ""; }
	nothing: !mark.text.trim()
}
