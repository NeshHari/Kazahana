import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import QtQuick
import qs.parts
import qs.seseragi
import qs.seseragi.effects
import "panels/keylist.mjs" as Keys_

// Hints. While Hyper is held alone, on every desktop: its letters. The rest is for xmonad.
// After the first key of a chord (Custom/MyChords.hs) and a short
// wait: the keys that can follow. While a window is dragged to an edge of the screen
// (Custom/MyMouse.hs): where it would land. It never takes the keyboard or the
// pointer, and is only there while needed.
PanelWindow {
	id: root
	readonly property bool here: Desk.isHere(screen)
	property var group: null
	property bool waited: false
	property var place: null
	property bool dragging: false
	readonly property bool told: here && group !== null && waited

	anchors { top: true; bottom: true; left: true; right: true }
	exclusionMode: ExclusionMode.Ignore
	WlrLayershell.layer: WlrLayer.Overlay
	WlrLayershell.namespace: "island-moves"
	WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
	color: "transparent"
	mask: Region { }
	// Showing a window can cost a few frames (see veil in Bar.qml), so this one is
	// shown empty at the key or the grab, before there is anything to see.
	visible: here && (group !== null || dragging) || rise.value > 0.002 || seen.value > 0.002

	// Whoever holds it has waited already.
	property var all: []
	property var own: []
	Connections {
		target: Desk
		function onHyperChanged() {
			if (!Desk.hyper) { root.group = null; root.waited = false; return; }
			const its = Keys_.replaced(root.all, root.own, Desk.kind).filter(Without.works).filter(k => k.keys[0] === "Hyper");
			root.shown = root.group = {
				title: "Hyper",
				keys: its.map(k => [k.keys[1], k.does.split(/[,;:] /)[0].replace(/^Go to the (.)/, (_, c) => c.toUpperCase())])
			};
			root.waited = true;
		}
	}
	Watched {
		path: Quickshell.shellDir + "/keys.json"
		onLoaded: { try { root.all = JSON.parse(text()).keys; } catch (e) { root.all = []; } }
	}
	Watched {
		path: Desk.home + "/.config/keys/island.json"
		onLoaded: { try { root.own = JSON.parse(text()).keys; } catch (e) { root.own = []; } }
		onLoadFailed: root.own = []
	}

	Watched {
		path: Desk.kind === "xmonad" ? Desk.runtime + "/xmonad/_CHORDS" : ""
		onLoaded: {
			let next = {};
			try { next = JSON.parse(text()); } catch (e) { return; }
			// A chord older than 3 s, from before this island started, is over.
			if (!next.keys || Date.now() - next.at > 3000 && !root.group) { root.group = null; wait.stop(); root.waited = false; return; }
			root.group = next;
			root.shown = next;
			root.waited = false;
			wait.restart();
		}
	}
	// Whoever knows the keys never sees the list.
	Timer { id: wait; interval: 280; onTriggered: root.waited = true }
	// The last group, so that the card keeps its text while it fades out.
	property var shown: null

	Watched {
		path: Desk.kind === "xmonad" ? Desk.runtime + "/xmonad/_SNAP" : ""
		onLoaded: {
			let next = {};
			try { next = JSON.parse(text()); } catch (e) { return; }
			root.dragging = next.drag === true;
			const on = next.w > 0 && next.x >= root.screen.x && next.x < root.screen.x + root.screen.width && next.y >= root.screen.y
				&& next.y < root.screen.y + root.screen.height;
			if (on) {
				const r = Qt.rect(next.x - root.screen.x, next.y - root.screen.y, next.w, next.h);
				// The first place grows from its own middle; the next ones flow over from the last.
				if (seen.value < 0.05) {
					fromX.jump(r.x + r.width * 0.04);
					fromY.jump(r.y + r.height * 0.04);
					toX.jump(r.x + r.width * 0.96);
					toY.jump(r.y + r.height * 0.96);
				}
				fromX.to = r.x; fromY.to = r.y; toX.to = r.x + r.width; toY.to = r.y + r.height;
			}
			root.place = on ? next : null;
		}
	}

	// Where the window would land.
	Spring { id: fromX; feel: Water.flow }
	Spring { id: toX; feel: Water.flow }
	Spring { id: fromY; feel: Water.flow }
	Spring { id: toY; feel: Water.flow }
	Spring { id: seen; to: root.place ? 1 : 0; feel: Water.still; epsilon: 0.002 }
	Rectangle {
		x: fromX.value; y: fromY.value
		width: Math.max(1, toX.value - fromX.value); height: Math.max(1, toY.value - fromY.value)
		visible: seen.value > 0.002
		opacity: seen.value
		radius: 12
		color: Theme.alpha(Theme.accent, 0.18)
		border { width: 2; color: Theme.alpha(Theme.accent, 0.85) }
	}

	// The keys that can follow.
	Spring { id: rise; to: root.told ? 1 : 0; epsilon: 0.001; feel: root.told ? Water.drop : [0.2, 0] }
	Rectangle {
		id: card
		readonly property var keys: (root.shown?.keys ?? []).filter(k => k[1] !== "")
		readonly property int columns: Math.max(1, Math.min(3, Math.ceil(keys.length / 4)))
		readonly property int lines: Math.ceil(keys.length / columns)
		readonly property real column: 272
		readonly property real size: Dots.panel(root.height, root.width)
		visible: rise.value > 0.002
		anchors.horizontalCenter: parent.horizontalCenter
		transformOrigin: Item.Bottom
		scale: size
		readonly property real drawnAt: size
		y: parent.height - height - 24 + (1 - rise.value) * 40
		opacity: Math.min(1, rise.value * 1.4)
		width: Math.max(320, columns * column + 24)
		height: 52 + lines * 34 + (root.shown?.stay ? 32 : 0) + 14
		radius: Theme.round.panel
		// Solid: nothing blurs what is behind it, so a window's text would show between the letters. The edge and the
		// shadow are the island's (Bar.qml).
		color: Theme.base
		border { width: 2; color: Theme.mix(Theme.base, Theme.text, Theme.lightTheme ? 0.19 : 0.16) }
		Depth {
			of: card; z: -1; radius: card.radius
			visible: Yutori.level < 2
			lift: rise.value
			strength: Theme.lightTheme ? 0.5 : 1
			color: Theme.mix(Theme.text, Qt.rgba(0, 0, 0, 1), Theme.lightTheme ? 0.3 : 1)
		}
		Title { x: 17; y: 14; height: 26; text: root.shown?.title ?? "" }
		Repeater {
			model: card.keys
			Item {
				id: one
				required property var modelData
				required property int index
				x: 16 + Math.floor(index / card.lines) * card.column
				y: 50 + (index % card.lines) * 34
				width: card.column - 8; height: 34
				Rectangle {
					id: cap
					anchors.verticalCenter: parent.verticalCenter
					width: Math.max(26, key.implicitWidth + 14); height: 26; radius: 7
					color: Theme.surface
					border { width: 1; color: Theme.alpha(Theme.text, 0.1) }
					Label {
						id: key; anchors.centerIn: parent
						text: one.modelData[0]
						font { pixelSize: Theme.type.body; weight: Font.Medium }
						color: Theme.mark
					}
				}
				Label {
					x: cap.width + 10; width: parent.width - x; height: parent.height
					text: one.modelData[1]
					font.pixelSize: Theme.type.body
				}
			}
		}
		Hints {
			visible: root.shown?.stay ?? false
			anchors.horizontalCenter: parent.horizontalCenter
			y: card.height - height - 14
			keys: [["Esc", "Done"]]
		}
	}
}
