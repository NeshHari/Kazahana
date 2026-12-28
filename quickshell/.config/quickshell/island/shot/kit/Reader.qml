import QtQuick
import Quickshell.Io
import qs
import qs.shot
import "../marks.mjs" as Marks

// Reads the text in the picture with tesseract, on this machine, and copies it. It starts with
// the whole part; drag, or move and size the frame with the arrow keys, to read less.
Item {
	id: root
	required property Draw draw
	property rect part: draw.part
	property point from
	function hover(p: point) {}
	function press(p: point) { from = p; }
	function move(p: point) {
		const b = Marks.box({ x: from.x, y: from.y, w: p.x - from.x, h: p.y - from.y });
		if (b.w > 5 || b.h > 5) part = within(b.x, b.y, b.w, b.h);
	}
	function release(p: point) { if (Math.hypot(p.x - from.x, p.y - from.y) > 5) read(); }
	function within(x: real, y: real, w: real, h: real): rect {
		const l = Math.max(0, Math.min(width - 8, x)), t = Math.max(0, Math.min(height - 8, y));
		return Qt.rect(
			draw.dot(l), draw.dot(t), draw.dot(Math.max(8, Math.min(width - l, w))), draw.dot(Math.max(8, Math.min(height - t, h)))
		);
	}
	function key(e: var): bool {
		const way = ({ [Qt.Key_Left]: [-1, 0], [Qt.Key_Right]: [1, 0], [Qt.Key_Up]: [0, -1], [Qt.Key_Down]: [0, 1] })[e.key],
			step = e.modifiers & Qt.ControlModifier ? 1 / draw.dense : 10;
		if (way && e.modifiers & Qt.ShiftModifier) part = within(part.x, part.y, part.width + way[0] * step, part.height + way[1] * step);
		else if (way)
			part = within(
				Math.min(part.x + way[0] * step, width - part.width), Math.min(part.y + way[1] * step, height - part.height), part.width,
				part.height
			);
		else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) read();
		else return false;
		return true;
	}
	function read() {
		if (reader.running) return;
		const d = draw.dense, x = Math.round(part.x * d), y = Math.round(part.y * d);
		reader.command = [
			"watari", "picture", "words", draw.file,
			[
				x, y, Math.min(draw.dots.width - x, Math.round(part.width * d)), Math.min(draw.dots.height - y, Math.round(part.height * d))
			].join(",")
		];
		reader.running = true;
	}
	Process {
		id: reader
		stdout: StdioCollector { id: said; waitForEnd: true }
		stderr: StdioCollector { id: wrong; waitForEnd: true }
		onExited: code => {
			if (code) { root.draw.say(wrong.text.trim().replace(/^watari: /, "") + ".", true); return; }
			const words = said.text.trim(), n = words.split(/\s+/).length;
			root.draw.say(
				(n === 1 ? "One word is copied: " : n + " words are copied: ") + words.replace(/\s+/g, " ").slice(0, 60)
				+ (words.length > 60 ? "…" : "")
			);
			root.draw.leave();
		}
	}
	Rectangle {
		x: root.part.x - 2; y: root.part.y - 2; width: root.part.width + 4; height: root.part.height + 4
		color: Theme.alpha(Theme.accent, reader.running ? 0.2 : 0.1); radius: 6
		border { width: 2; color: Theme.accent }
	}
}
