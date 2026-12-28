import QtQuick
import qs
import qs.parts
import qs.seseragi

// A small picture of a desktop: how it arranges windows, on the current wallpaper. When it is
// chosen, the windows move once, the way they do on that desktop.
//   DesktopFace { name: "niri"; tone: Theme.hue("peach"); on: true; width: 206; height: 122 }
Cover {
	id: root
	property string name: "xmonad"
	property color tone: Theme.accent
	property bool on: false
	radius: Theme.round.inner
	symbol: ""
	source: Living.small(Wallpaper.current)
	Spring { id: turn; to: root.on ? 1 : 0; feel: Water.flow; epsilon: 0.002 }
	Rectangle { anchors.fill: parent; color: Theme.base; opacity: 0.34 - 0.24 * turn.value }

	// Each window as [x, y, width, height] in shares of the picture, before it is chosen and after.
	// The first is the one in use.
	readonly property var windows: ({
		xmonad: [
			[[0, 0, 0.5, 1], [0, 0, 0.62, 1]], [[0.5, 0, 0.5, 0.5], [0.62, 0, 0.38, 0.5]], [[0.5, 0.5, 0.5, 0.5], [0.62, 0.5, 0.38, 0.5]]
		],
		niri: [
			[[0.58, 0, 0.46, 1], [0.27, 0, 0.46, 1]], [[0.12, 0, 0.46, 1], [-0.19, 0, 0.46, 1]], [[-0.34, 0, 0.46, 1], [-0.65, 0, 0.46, 1]],
			[[1.04, 0, 0.46, 1], [0.73, 0, 0.46, 1]]
		],
		hyprland: [
			[[0, 0, 0.5, 1], [0, 0, 0.56, 1]], [[0.5, 0, 0.5, 0.5], [0.56, 0, 0.44, 0.56]],
			[[0.5, 0.5, 0.25, 0.5], [0.56, 0.56, 0.25, 0.44]], [[0.75, 0.5, 0.25, 0.5], [0.81, 0.56, 0.19, 0.44]]
		]
	})
	readonly property bool round: name === "hyprland"
	readonly property real gap: round ? 6 : 4
	Item {
		id: field
		x: 5; y: 14; width: root.width - 10; height: root.height - 19
		Repeater {
			model: root.windows[root.name] ?? []
			Rectangle {
				id: pane
				required property var modelData
				required property int index
				function at(i: int): real { return modelData[0][i] + (modelData[1][i] - modelData[0][i]) * turn.value; }
				x: at(0) * field.width + root.gap / 2; y: at(1) * field.height + root.gap / 2
				width: Math.max(1, at(2) * field.width - root.gap); height: Math.max(1, at(3) * field.height - root.gap)
				radius: root.round ? 8 : root.name === "niri" ? 6 : 3
				color: Theme.alpha(index ? Theme.base : Theme.mix(Theme.base, root.tone, 0.22), root.round ? 0.78 : 0.92)
				border { width: index ? 1 : 1.5; color: index ? Theme.alpha(Theme.text, 0.14) : root.tone }
				// Strokes that stand for text.
				Column {
					x: 8; y: 9; spacing: 5; visible: pane.width > 34
					Repeater {
						model: pane.index ? [0.4, 0.62] : [0.34, 0.7, 0.56]
						Rectangle {
							required property real modelData
							required property int index
							width: (pane.width - 16) * modelData; height: 3; radius: 1.5
							color: Theme.alpha(Theme.text, index ? 0.18 : 0.4)
						}
					}
				}
			}
		}
	}
	Rectangle { anchors.fill: parent; radius: root.radius; color: "transparent"; border { width: 1; color: Theme.alpha(Theme.text, 0.12) } }
	// The bar, the same on every desktop.
	Rectangle { anchors.horizontalCenter: parent.horizontalCenter; y: 5; width: 44; height: 7; radius: 3.5; color: Theme.base
		Rectangle { x: 3; y: 2; width: 10; height: 3; radius: 1.5; color: root.tone } }
}
