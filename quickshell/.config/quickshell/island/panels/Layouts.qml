import Quickshell
import Quickshell.Io
import QtQuick
import qs
import qs.parts
import qs.seseragi

// Every layout, drawn with the current windows where they would be. The desktop follows the
// selection at once; Enter keeps it, Escape goes back. Which layouts there are is up to xmonad:
// ours come first, each in its place, then those somebody added, by the names they give themselves.
Item {
	id: root
	readonly property Item wants: keys
	// The selected card.
	readonly property Item chosen: names && each.count > at ? each.itemAt(at) : null
	// What xmonad wrote: { now, over, space: [w, h], layouts: [{ name, tiles: [[id, x, y, w, h]] }] }
	property var said: null
	// After xmonad's first answer the windows move, come and go; the first ones are simply there.
	property bool heard: false
	onSaidChanged: if (said) Qt.callLater(root.hears)
	function hears() { heard = true; }
	property string before: ""
	property double moved: 0
	property int at: 0
	readonly property var about: ({
		Tall: ["Tall", "Main and a stack"], BSP: ["BSP", "Splits the window in use"], Tabs: ["Tabs", "One at a time"],
		Middle: ["Middle", "Main between two stacks"],
		Grid: ["Grid", "All the same size"], Pair: ["Pair", "Main and one more"], Strip: ["Strip", "A row that moves along"],
		Max: ["Maximised", "Only this one"]
	})
	readonly property var ours: Object.keys(about)
	// Those that can be chosen on this workspace: until xmonad has answered, ours.
	property var names: ours
	function learn(all: var) {
		const next = all.length ? [...ours.filter(n => all.includes(n)), ...new Set(all.filter(n => !ours.includes(n)))] : ours;
		if (next.length === names.length && next.every((n, i) => n === names[i])) return;
		const was = names[at];
		names = next; at = Math.max(0, next.indexOf(was));
	}
	// A name comes from somebody's config: it is one line of text, in a card and in what is sent.
	function plain(name: string): string { return name.replace(/[\s\x00-\x1f\x7f]+/g, " ").trim(); }
	function called(name: string): string { return ours.includes(name) ? about[name][0] : plain(name); }
	// "Tall Max" without what lies over the layout.
	function beneath(state: string): string { return names.includes(state) ? state : state.replace(/ (Max|Full|Focus)$/, ""); }
	readonly property var apps: Desk.windows.reduce((all, w) => Object.assign(all, { [w.id]: w.app }), ({}))
	readonly property string inUse: String(Desk.active?.id ?? "")
	readonly property int count: Desk.ws[Desk.here?.ws ?? 0]?.wins.length ?? 0
	readonly property int across: 4
	readonly property real cellWidth: 172
	readonly property real cellHeight: 162
	implicitWidth: 2 * Theme.room.edge + across * cellWidth + (across - 1) * Theme.room.gap
	readonly property real step: cellHeight + Theme.room.gap
	readonly property real whole: Math.ceil(names.length / across) * step - Theme.room.gap
	// More rows while the screen has room, also for the shadow below, then they scroll.
	implicitHeight: Math.min(whole + 2 * Theme.room.edge + 34, Dots.tallest(root) - 24)

	function go(i: int) {
		if (i < 0 || i >= names.length || i === at) return;
		at = i; moved = Date.now();
		Desk.send("_ISLAND_LAYOUT go " + (names[i] === "Max" ? plain(beneath(before)) + " Max" : plain(names[i])));
	}
	// A row up or down, in the same column. The last row may be shorter.
	function row(by: int) {
		const rows = Math.ceil(names.length / across), to = (Math.floor(at / across) + by + rows) % rows;
		go(Math.min(names.length - 1, to * across + at % across));
	}
	function back() {
		if (moved && before) Desk.send("_ISLAND_LAYOUT go " + plain(before));
		Desk.close();
	}
	Component.onCompleted: Desk.send("_ISLAND_LAYOUT ask")
	// Opened again while it is still closing: Escape goes back to the layout of now, not to that of the first time.
	Connections {
		target: Desk
		function onPanelChanged() { if (Desk.panel === "layouts") { root.moved = 0; Desk.send("_ISLAND_LAYOUT ask"); } }
	}
	// A window came or went while this is open, or a key changed the layout.
	onCountChanged: if (said) Desk.send("_ISLAND_LAYOUT ask")
	Connections {
		target: Desk
		function onLayoutChanged() {
			// The desktop knows a layout by the last word of its name.
			const word = Desk.layout.split(" ")[0], is = n => root.plain(n).split(" ").pop() === word, i = root.names.findIndex(is);
			if (i >= 0 && !is(root.names[root.at]) && Date.now() - root.moved > 700) root.at = i;
		}
	}
	Watched {
		path: Desk.runtime + "/xmonad/_LAYOUTS"
		onLoaded: {
			let d;
			try { d = JSON.parse(text()); } catch (e) { return; }
			root.said = d;
			root.learn(d.layouts.map(l => l.name));
			if (root.moved) return;
			root.before = (d.now + " " + d.over).trim();
			root.at = Math.max(0, root.names.indexOf(d.over === "Max" ? "Max" : d.now));
		}
	}

	Item {
		id: keys
		focus: true
		Keys.onPressed: e => {
			e.accepted = true;
			const n = root.names.length;
			if (e.key === Qt.Key_Left || e.key === Qt.Key_H || e.key === Qt.Key_Backtab) root.go((root.at + n - 1) % n);
			else if (e.key === Qt.Key_Right || e.key === Qt.Key_L || e.key === Qt.Key_Tab || e.key === Qt.Key_Space)
				root.go((root.at + 1) % n);
			else if ([Qt.Key_Up, Qt.Key_K, Qt.Key_Down, Qt.Key_J].includes(e.key)) root.row(e.key === Qt.Key_Up || e.key === Qt.Key_K ? -1 : 1);
			else if (e.key >= Qt.Key_1 && e.key < Qt.Key_1 + Math.min(n, 9)) root.go(e.key - Qt.Key_1);
			else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) Desk.close();
			else if (e.key === Qt.Key_Escape) root.back();
			else e.accepted = false;
		}
	}

	onAtChanged: slide.follow()
	onNamesChanged: Qt.callLater(slide.follow)
	Flickable {
		id: list
		readonly property bool scrolls: contentHeight > height + 1
		// Inside the panel's border, which rows that scroll must not cover.
		readonly property real rim: 5
		readonly property real air: Theme.room.edge - rim
		x: rim; y: rim; width: root.implicitWidth - 2 * rim; height: root.implicitHeight - Theme.room.edge - 34 - rim
		contentHeight: air + root.whole
		clip: scrolls; interactive: scrolls
		boundsBehavior: Flickable.DragAndOvershootBounds
		// The keys scroll by a spring; a hand takes over at any moment.
		onMovementStarted: slide.on = false
		Spring {
			id: slide
			property bool on: false
			feel: Water.flow; epsilon: 0.5
			// The whole card is seen, and a little of the row beyond it.
			function follow() {
				const top = Math.floor(root.at / root.across) * root.step, now = on ? to : list.contentY,
					low = top + root.cellHeight + 2 * list.air - list.height,
					next = Math.max(0, Math.min(list.contentHeight - list.height, Math.max(low, Math.min(top, now))));
				if (next === now) return;
				if (!root.heard) { on = false; list.contentY = next; return; }
				if (!on) { jump(list.contentY); on = true; }
				to = next;
			}
			onValueChanged: if (on) list.contentY = value
			onSettled: on = false
		}

		// Appears under the layout in use once xmonad has said which that is.
		Honey { under: root.said && each.count > root.at ? each.itemAt(root.at) : null; colour: Theme.picked; radius: Theme.round.card }
		Honey { id: near; radius: Theme.round.card }
		Repeater {
			id: each
			model: ScriptModel { values: root.names }
			MouseArea {
				id: card
				required property string modelData
				required property int index
				readonly property bool on: root.at === index
				readonly property var tiles: root.said?.layouts.find(l => l.name === modelData)?.tiles ?? []
				readonly property bool tabs: modelData === "Tabs" && tiles.length > 1
				Spring { id: lit; to: card.on ? 1 : 0; feel: Water.still; epsilon: 0.004 }
				// The window in use has the accent only in the selected layout.
				readonly property color lead: Theme.mix(Theme.mix(Theme.surface, Theme.text, 0.62), Theme.accent, lit.value)
				x: list.air + (index % root.across) * (width + Theme.room.gap)
				y: list.air + Math.floor(index / root.across) * (height + Theme.room.gap)
				width: root.cellWidth; height: root.cellHeight
				hoverEnabled: true
				cursorShape: Qt.PointingHandCursor
				readonly property bool pointed: containsMouse && !on
				onPointedChanged: if (pointed) near.over(card, Theme.alpha(Theme.text, 0.05)); else near.off(card)
				onClicked: if (on) Desk.close(); else root.go(index)

				// The screen, as large as it fits.
				Rectangle {
					id: screen
					readonly property var space: root.said?.space ?? [16, 9]
					readonly property real size: Math.min((parent.width - 24) / space[0], 92 / space[1])
					anchors.horizontalCenter: parent.horizontalCenter
					y: 12 + (92 - height) / 2
					width: space[0] * size; height: space[1] * size
					radius: Theme.round.inner
					color: Theme.alpha(Theme.text, card.on || card.containsMouse ? 0.09 : 0.055)
					clip: true
					// Each window keeps its tile, which moves to its next place.
					Stays { id: panes; items: card.tiles; key: t => t[0]; live: root.heard }
					Repeater {
						model: ScriptModel { values: panes.all }
						Rectangle {
							id: tile
							required property var modelData
							readonly property var t: modelData?.item ?? [0, 0, 0, 0, 0]
							readonly property bool there: modelData?.there ?? false
							readonly property bool mine: root.count > 0 && String(t[0]) === root.inUse
							readonly property real under: card.tabs ? 9 : 0
							// Drawn a little narrower, so that the next window shows at the side.
							readonly property real part: card.modelData === "Strip" && screen.space[0] >= screen.space[1] ? 0.84 : 1
							Body {
								id: lies
								link: 0; enabled: root.heard
								to: [
									(tile.t[1] * tile.part + screen.space[0] * (1 - tile.part) / 2) * screen.size + 1.5,
									tile.t[2] * screen.size + 1.5 + tile.under,
									Math.max(2, tile.t[3] * tile.part * screen.size - 3), Math.max(2, tile.t[4] * screen.size - 3 - tile.under)]
							}
							x: lies.values[0] ?? 0; y: lies.values[1] ?? 0
							width: Math.max(2, lies.values[2] ?? 0)
							height: Math.max(2, lies.values[3] ?? 0)
							// In Tabs they all share one place, and only the one in use shows.
							readonly property bool shows: card.modelData !== "Tabs" || mine || (root.count === 0 && modelData?.at === 0)
							Spring { id: used; to: tile.mine ? 1 : 0; feel: Water.still; epsilon: 0.004 }
							Spring { id: shown; to: tile.shows ? 1 : 0; feel: Water.still; epsilon: 0.004 }
							// Fades in early, so that no hole shows where a window opens, or between two in one place.
							opacity: Math.max(0, Math.min(1, 2.5 * (modelData?.part ?? 0))) * Math.max(0, Math.min(1, 2.5 * shown.value))
							visible: opacity > 0
							scale: 0.7 + 0.3 * (modelData?.part ?? 0)
							z: there ? mine ? 1 : 0 : -1
							radius: Math.min(5, width / 4, height / 4)
							color: Theme.mix(
								Theme.mix(Theme.surface, Theme.text, 0.2 + 0.1 * lit.value),
								Theme.mix(Theme.surface, card.lead, 0.42 + 0.14 * (1 - lit.value)), used.value
							)
							border { width: 1.5 * used.value; color: card.lead }
							AppIcon {
								readonly property real big: Math.min(24, Math.min(tile.width, tile.height) * 0.62)
								// A closed window keeps its icon until its tile has gone.
								readonly property string now: root.apps[tile.t[0]] ?? ""
								property string last: ""
								onNowChanged: if (now) last = now
								Component.onCompleted: last = now
								visible: big >= 11 && (root.count > 0 || last !== "")
								anchors.centerIn: parent
								width: big; height: big
								app: last
							}
						}
					}
					// The tabs, over the window that shows. A tab that opens or closes takes its share of the width.
					Stays { id: flaps; items: card.modelData === "Tabs" ? card.tiles.slice(0, 8) : []; key: t => t[0]; live: root.heard }
					Row {
						id: line
						readonly property real parts: Math.max(1, flaps.all.reduce((sum, s) => sum + s.part, 0))
						Spring { id: high; to: card.tabs ? 1 : 0; enabled: root.heard; epsilon: 0.004 }
						opacity: Math.max(0, Math.min(1, high.value)); visible: opacity > 0
						x: 1.5; y: 1.5
						Repeater {
							model: ScriptModel { values: flaps.all }
							Item {
								id: flap
								required property var modelData
								readonly property bool mine: root.count > 0 ? String(modelData?.item[0]) === root.inUse : modelData?.at === 0
								Spring { id: up; to: flap.mine ? 1 : 0; feel: Water.still; epsilon: 0.004 }
								// Includes the gap after it.
								width: (screen.width - 1) / line.parts * (modelData?.part ?? 0); height: 7 * high.value
								opacity: modelData?.seen ?? 0
								Rectangle {
									width: Math.max(0, parent.width - 2); height: parent.height; radius: 2.5
									color: Theme.mix(Theme.mix(Theme.surface, Theme.text, 0.2 + 0.1 * lit.value), card.lead, up.value)
								}
							}
						}
					}
				}
				Title {
					anchors.horizontalCenter: parent.horizontalCenter; y: 109; height: 22
					// Clear of the number at the left, where there is one.
					width: Math.min(implicitWidth, parent.width - (card.index < 9 ? 52 : 20))
					text: root.called(card.modelData)
					color: Theme.text
				}
				Label {
					anchors.horizontalCenter: parent.horizontalCenter; y: 133
					width: Math.min(implicitWidth, parent.width - 12)
					text: root.ours.includes(card.modelData) ? root.about[card.modelData][1] : " "
					font.pixelSize: Theme.type.small
					color: Theme.soft
				}
				Label { x: 10; y: 112; text: card.index < 9 ? card.index + 1 : " "; font.pixelSize: Theme.type.note; color: Theme.faint }
			}
		}
	}
	More { of: list; chosen: root.chosen }
	Hints {
		anchors.horizontalCenter: parent.horizontalCenter
		y: parent.height - 38
		keys: [
			["← ↑ ↓ →", "Try"], ["Enter", "Keep", () => Desk.close()],
			["Esc", root.moved && root.before ? "Back to " + root.called(root.beneath(root.before)).slice(0, 24) : "Close", root.back]
		]
	}
}
