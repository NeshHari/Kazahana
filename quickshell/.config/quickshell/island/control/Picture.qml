import QtQuick
import qs
import qs.parts
import "../shelf.mjs" as Said

// A theme as a small picture: its wallpaper, with the bar and a window in its
// colours, and a check on the one in use. Those are there at once; the wallpaper loads under them.
//   Picture { theme: Theme.all[0]; width: 160; height: 86 }
Spot {
	id: root
	property var theme: ({})
	readonly property bool taken: Theme.name === theme.name
	aloud: (theme.title ?? theme.name ?? "") + (taken ? ", in use" : "")
	readonly property color ground: theme.ground ?? Theme.base
	readonly property color ink: theme.accent ?? Theme.accent
	// Six of its accents, from all along the row.
	readonly property var six: { const all = theme.accents ?? []; return all.filter((_, i) => i % Math.max(1, Math.floor(all.length / 6)) === 0); }
	ringed: true
	radius: Theme.round.inner + 3
	Cover {
		anchors { fill: parent; margins: 4 }
		radius: Theme.round.inner; symbol: ""
		color: Theme.mix(root.ground, root.ink, 0.3)
		source: root.theme.name ? Said.uri(Desk.home + "/wallpapers/" + root.theme.walls + "/" + root.theme.wallpaper) : ""
		Rectangle {
			anchors.horizontalCenter: parent.horizontalCenter; y: 5; width: 38; height: 8; radius: 4; color: root.ground
			Rectangle { x: 4; y: 2.5; width: 10; height: 3; radius: 1.5; color: root.ink }
			Rectangle { x: 17; y: 2.5; width: 3; height: 3; radius: 1.5; color: root.theme.line ?? Theme.line }
			Rectangle { x: 23; y: 2.5; width: 3; height: 3; radius: 1.5; color: root.theme.line ?? Theme.line }
		}
		// A window with a few lines in the palette's colours: by these, themes on one wallpaper are told apart.
		Rectangle {
			x: 6; y: parent.height - height - 6; width: 46; height: 32; radius: 6; color: root.ground
			component Line: Row {
				property var parts: []
				x: 6; spacing: 3
				Repeater {
					model: parent.parts
					Rectangle { required property var modelData; width: modelData[0]; height: 4; radius: 2; color: modelData[1] ?? "transparent" }
				}
			}
			Line { y: 6; parts: [[16, root.ink], [12, root.theme.text]] }
			Line { y: 14; parts: [[8, root.six[0]], [12, root.six[1]], [8, root.six[2]]] }
			Line { y: 22; parts: [[12, root.six[3]], [6, root.six[4]], [8, root.six[5]]] }
		}
		Rectangle {
			visible: root.taken
			x: parent.width - width - 6; y: parent.height - height - 6; width: 18; height: 18; radius: 9; color: root.ink
			Symbol { anchors.centerIn: parent; text: "check"; size: 14
				// By day Rosé Pine's paper is too pale to be seen on its rose. The check is on the theme that is worn, so its text is dark then.
				color: Theme.contrast(root.ground, root.ink) < 3 ? Theme.text : root.ground
			}
		}
	}
}
