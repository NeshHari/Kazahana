import QtQuick
import qs
import qs.seseragi

// A small drawing of a layout, with as many windows as there are (up to four), so that it is known
// without reading. An empty workspace shows two, faintly. When the layout changes, the tiles flow
// to their new places, as the windows do.
Item {
	id: root
	property string layout: "Tall"
	property int windows: 1
	property color color: Theme.soft
	property real gap: Math.max(1, Math.round(width / 16))
	implicitWidth: 18
	implicitHeight: 14

	// Where each tile goes, in shares of the whole: [x, y, w, h].
	readonly property var tiles: place(layout.split(" ")[0], Math.max(1, Math.min(4, windows || 2)))
	function place(name: string, n: int): var {
		const all = [[0, 0, 1, 1]];
		switch (name) {
		case "Tall":
			if (n === 1) return all;
			return [[0, 0, 0.5, 1], ...Array.from({ length: n - 1 }, (_, i) => [0.5, i / (n - 1), 0.5, 1 / (n - 1)])];
		case "BSP": {
			// Each new window halves the last one, the other way each time.
			let out = [], r = [0, 0, 1, 1];
			for (let i = 0; i < n - 1; i++) {
				const across = i % 2 === 0, a = across ? [r[0], r[1], r[2] / 2, r[3]] : [r[0], r[1], r[2], r[3] / 2];
				out.push(a);
				r = across ? [r[0] + r[2] / 2, r[1], r[2] / 2, r[3]] : [r[0], r[1] + r[3] / 2, r[2], r[3] / 2];
			}
			return [...out, r];
		}
		case "Middle":
			// The main window between two stacks.
			if (n === 1) return all;
			if (n === 2) return [[0, 0, 0.66, 1], [0.66, 0, 0.34, 1]];
			return [[0.25, 0, 0.5, 1], [0.75, 0, 0.25, n === 4 ? 0.5 : 1], ...(n === 4 ? [[0.75, 0.5, 0.25, 0.5]] : []), [0, 0, 0.25, 1]];
		case "Grid":
			if (n < 3) return Array.from({ length: n }, (_, i) => [i / n, 0, 1 / n, 1]);
			return n === 3 ? [[0, 0, 0.5, 1], [0.5, 0, 0.5, 0.5], [0.5, 0.5, 0.5, 0.5]]
				: [[0, 0, 0.5, 0.5], [0, 0.5, 0.5, 0.5], [0.5, 0, 0.5, 0.5], [0.5, 0.5, 0.5, 0.5]];
		case "Pair":
			// The others wait behind the second, and show as an edge of it.
			if (n < 3) return Array.from({ length: n }, (_, i) => [i / n, 0, 1 / n, 1]);
			return [[0, 0, 0.5, 1], [0.5, 0, 0.36, 1], [0.86, 0.14, 0.14, 0.72]];
		case "Strip":
			// It runs on past the right side.
			if (n < 3) return Array.from({ length: n }, (_, i) => [i / n, 0, 1 / n, 1]);
			return [[0, 0, 0.42, 1], [0.42, 0, 0.42, 1], [0.84, 0.14, 0.16, 0.72]];
		case "Column":
			return Array.from({ length: n }, (_, i) => [0, i / n, 1, 1 / n]);
		case "Accordion": {
			if (n === 1) return all;
			const thin = 0.16, big = 1 - thin * (n - 1);
			return Array.from({ length: n }, (_, i) => i === 0 ? [0, 0, 1, big] : [0, big + thin * (i - 1), 1, thin]);
		}
		case "Tabs":
			// A strip of tabs over the one window that shows.
			return [[0, 0.3, 1, 0.7], ...Array.from({ length: n }, (_, i) => [i / n, 0, 1 / n, 0.22])];
		case "Max":
		case "Full":
			return all;
		case "Focus": {
			// "Focus 80": one window in the middle, at its size.
			const s = Math.max(0.4, Math.min(1, Number(layout.split(" ")[1] ?? 80) / 100)), m = (1 - s) / 2;
			return [[m, m, s, s]];
		}
		default:
			// niri's columns, side by side.
			return Array.from({ length: n }, (_, i) => [i / n, 0, 1 / n, 1]);
		}
	}

	Repeater {
		model: 5
		Rectangle {
			id: tile
			required property int index
			readonly property var t: root.tiles[index] ?? null
			readonly property var aim: t ?? root.tiles[root.tiles.length - 1]
			Spring { id: tx; to: tile.aim[0]; feel: Water.flow; epsilon: 0.002 }
			Spring { id: ty; to: tile.aim[1]; feel: Water.flow; epsilon: 0.002 }
			Spring { id: tw; to: tile.aim[2]; feel: Water.flow; epsilon: 0.002 }
			Spring { id: th; to: tile.aim[3]; feel: Water.flow; epsilon: 0.002 }
			Spring { id: on; to: !tile.t ? 0 : root.windows ? 1 : 0.5; feel: Water.flow; epsilon: 0.004 }
			x: tx.value * root.width + root.gap / 2
			y: ty.value * root.height + root.gap / 2
			width: Math.max(0, tw.value * root.width - root.gap)
			height: Math.max(0, th.value * root.height - root.gap)
			radius: Math.min(width, height) > 6 ? 2 : 1
			color: root.color
			opacity: on.value * (root.layout === "Full" ? 1 : 0.92)
			visible: opacity > 0.01
		}
	}
}
