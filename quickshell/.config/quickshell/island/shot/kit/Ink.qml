import QtQuick
import Quickshell
import qs
import qs.parts
import qs.shot
import "../marks.mjs" as Marks
import "../../shelf.mjs" as Said

// Picks a colour from the picture, under a loupe that shows every pixel. It is copied as #rrggbb
// and becomes the seventh colour to draw with.
Item {
	id: root
	required property Draw draw
	// In screen pixels.
	property point at: Qt.point(
		Math.round((draw.part.x + draw.part.width / 2) * draw.dense), Math.round((draw.part.y + draw.part.height / 2) * draw.dense)
	)
	readonly property int many: 13
	property string hex: ""
	onAtChanged: dots.look()
	function hover(p: point) { place(p.x * draw.dense, p.y * draw.dense); }
	function place(x: real, y: real) {
		at = Qt.point(
			Math.max(0, Math.min(draw.dots.width - 1, Math.floor(x))), Math.max(0, Math.min(draw.dots.height - 1, Math.floor(y)))
		);
	}
	function press(p: point) { hover(p); }
	function move(p: point) { hover(p); }
	function release(p: point) { hover(p); take(); }
	function key(e: var): bool {
		const way = ({ [Qt.Key_Left]: [-1, 0], [Qt.Key_Right]: [1, 0], [Qt.Key_Up]: [0, -1], [Qt.Key_Down]: [0, 1] })[e.key],
			step = e.modifiers & Qt.ControlModifier ? 1 : 10 * draw.dense;
		if (way) place(at.x + way[0] * step, at.y + way[1] * step);
		else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) take();
		else return false;
		return true;
	}
	function take() {
		dots.read();
		if (!hex) return;
		Quickshell.execDetached(["wl-copy", "--", hex]);
		draw.mine = hex;
		draw.leave();
		draw.pick(6);
		draw.say(hex + " is copied. It is colour 7 now.");
	}
	// Reads the pixels from the picture, only those under the loupe.
	Canvas {
		id: dots
		readonly property string file: Said.uri(root.draw.file)
		width: root.many; height: root.many; canvasSize: Qt.size(root.many, root.many); renderStrategy: Canvas.Immediate; visible: false
		Component.onCompleted: loadImage(file)
		onImageLoaded: look()
		function look() { if (isImageLoaded(file) && available) read(); }
		onAvailableChanged: look()
		function read() {
			if (!isImageLoaded(file) || !available) return;
			const c = getContext("2d"), n = root.many, half = (n - 1) / 2;
			c.clearRect(0, 0, n, n);
			const l = Math.max(0, half - root.at.x), t = Math.max(0, half - root.at.y),
				r = Math.min(n, half + root.draw.dots.width - root.at.x), b = Math.min(n, half + root.draw.dots.height - root.at.y);
			c.drawImage(file, root.at.x - half + l, root.at.y - half + t, r - l, b - t, l, t, r - l, b - t);
			const d = c.getImageData(half, half, 1, 1).data;
			root.hex = Marks.hex(d[0], d[1], d[2]);
		}
	}
	Item {
		readonly property real px: root.at.x / root.draw.dense
		readonly property real py: root.at.y / root.draw.dense
		width: 146; height: 182
		// Beside the pointer, on the side that has room.
		x: px + 24 + width < root.width ? px + 24 : px - 24 - width
		y: Math.max(8, Math.min(root.height - height - 8, py - height / 2))
		Rectangle { anchors { fill: parent; margins: -1 } radius: Theme.round.card + 1; color: Theme.alpha(Theme.text, 0.14) }
		Rectangle { anchors.fill: parent; radius: Theme.round.card; color: Theme.base }
		Clip {
			x: 8; y: 8; width: 130; height: 130; radius: Theme.round.inner; color: Theme.surface
			// Taken from the sheet, not the photo, so that hidden parts stay hidden here too.
			ShaderEffectSource {
				anchors.fill: parent; smooth: false
				sourceItem: root.draw.sheet.base
				sourceRect: Qt.rect(
					(root.at.x - (root.many - 1) / 2) / root.draw.dense, (root.at.y - (root.many - 1) / 2) / root.draw.dense,
					root.many / root.draw.dense, root.many / root.draw.dense
				)
				textureSize: Qt.size(root.many, root.many)
			}
			Rectangle {
				anchors.centerIn: parent; width: 14; height: 14; radius: 3
				color: "transparent"
				border { width: 2; color: Theme.base }
			}
			Rectangle {
				anchors.centerIn: parent; width: 16; height: 16; radius: 4
				color: "transparent"
				border { width: 1.5; color: Theme.text }
			}
		}
		Rectangle {
			x: 10; y: 149; width: 22; height: 22; radius: 11
			color: root.hex || "transparent"
			border { width: 1; color: Theme.alpha(Theme.text, 0.2) }
		}
		Label { x: 42; y: 144; height: 32; text: root.hex; font { family: Theme.mono; pixelSize: Theme.type.lead } }
	}
}
