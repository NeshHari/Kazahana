import Quickshell
import QtQuick
import qs
import qs.parts
import qs.seseragi
import "keylist.mjs" as Keys_

// Every key this desktop has, from the same list the desktops are written from
// (keys/keys.toml): one group at a time in calm columns, the groups at the side. Typing
// finds a key in all of them; Escape clears that, and then closes. What the island itself
// does lights up under the pointer, and a click does it.
Item {
	id: root
	property real room: 1920
	property var all: []
	property var own: []
	readonly property Item wants: field.input
	// The group the keys stand on; what was found has none.
	readonly property Item chosen: !typed && tabs.count > at ? tabs.itemAt(at) : null
	readonly property string title: Desk.called
	readonly property var here: Keys_.replaced(all, own, Desk.kind).filter(Without.works).map(
		k => Object.assign({}, k, { near: Keys_.near(k.near, Desk.kind) })
	)
	readonly property string typed: field.text.trim()
	readonly property var hits: typed ? Keys_.find(here, typed) : here
	readonly property int most: 40

	// A symbol and a word for each group there is today; one that is new does without.
	readonly property var known: ({
		"Programs": ["apps", "Start one, or take a picture of the screen"],
		"Island": ["water_drop", "What opens up here, and what it does"],
		"Hyper": ["keyboard_capslock_badge", "Hold Caps Lock, then one letter"],
		"Windows": ["select_window", "Go to one, move it, close it"], "Layouts": ["dashboard", "How the windows share the screen"],
		"Tabs": ["tab", "Several windows in one place"], "BSP": ["splitscreen_right", "Where the splits are"],
		"Workspaces": ["grid_view", "Go to one, or send a window there"], "Desktops": ["flip_to_front", Desk.alone ? "Start this one again" : "From one desktop to another"],
		"Sound and light": ["volume_up", "The keys on top of the keyboard"], "xmonad": ["terminal", "What only xmonad can do"],
		"Your own": ["person", "From ~/.config/keys/own.toml"],
		"Moves": ["open_with", "Windows by hand, scratchpads and projects"]
	})
	readonly property var groups: {
		const order = [];
		for (const k of here) if (!order.includes(k.group)) order.push(k.group);
		return order;
	}
	property int at: 0
	readonly property string group: groups[at] ?? ""
	function go(i: int) {
		if (field.text) field.text = "";
		if (i === at || i < 0 || i >= groups.length) return;
		const down = i > at;
		at = i; toStart();
		turn.way = down ? 1 : -1; turn.from(0);
	}
	// A scroll that is still on its way would take it down again.
	function toStart() { slide.stop(); list.contentY = 0; }
	onGroupsChanged: if (at >= groups.length) at = 0
	// What needs the screen to itself, or moves the island, does it once this has gone.
	readonly property var apart: ["shot", "record", "hide", "side"]
	function act(said: string) {
		const words = said.split(" "), name = words[0];
		if (Stream.has(Stream.named(name)) || Panels.has(name)) { Desk.open(name); return; }
		if (apart.includes(name)) Desk.close();
		Desk.key(words);
	}
	function step(by: int) { if (typed) slide.by(by * 90); else go((at + by + groups.length) % groups.length); }

	// What is shown: the rows of one group, or what was found, under the groups' names.
	readonly property var rows: {
		if (!typed) return Keys_.fold(here.filter(k => k.group === group)).map(Keys_.halves);
		const out = [], some = hits.slice(0, most);
		for (const g of groups) {
			const mine = some.filter(k => k.group === g);
			if (mine.length) out.push({ head: g }, ...mine.map(Keys_.halves));
		}
		return out;
	}
	readonly property real drawn: parent?.scale ?? 1
	readonly property real insideWidth: Math.min(1180, room / drawn - 100)
	readonly property real aside: 208
	readonly property int across: insideWidth < 900 ? 1 : 2
	readonly property real columnGap: 36
	readonly property real column: (insideWidth - aside - 30 - (across - 1) * columnGap) / across
	readonly property var stacks: Keys_.columns(rows, across, (column - 150) / 7.4)
	implicitWidth: insideWidth + 2 * Theme.room.edge
	implicitHeight: Math.min(720, Dots.tallest(root))

	Watched {
		path: Quickshell.shellDir + "/keys.json"
		// There from the first frame.
		blockLoading: true
		onLoaded: { try { root.all = JSON.parse(text()).keys; } catch (e) { root.all = []; } }
	}
	// What keys/build --own wrote, if there is any.
	Watched {
		path: Desk.home + "/.config/keys/island.json"
		blockLoading: true
		onLoaded: { try { root.own = JSON.parse(text()).keys; } catch (e) { root.own = []; } }
		onLoadFailed: root.own = []
	}

	Title { id: name; x: Theme.room.edge + 6; y: 16; height: 40; size: Theme.type.title; text: "Keys on " + root.title }
	Field {
		id: field
		x: Theme.room.edge + root.aside + 30; y: 16; width: root.implicitWidth - x - Theme.room.edge
		symbol: "search"; hint: "What do you want to do? Or a key: super shift w"
		onTextChanged: root.toStart()
		onLeave: if (text) text = ""; else Desk.close()
		Label {
			anchors { right: parent.right; rightMargin: 14 }
			height: parent.height
			color: Theme.soft
			font { pixelSize: Theme.type.small; features: ({ tnum: 1 }) }
			text: root.hits.length + (root.hits.length === 1 ? " key" : " keys")
		}
	}
	Keys.onDownPressed: step(1)
	Keys.onUpPressed: step(-1)
	Keys.onTabPressed: step(1)
	Keys.onBacktabPressed: step(-1)
	Keys.onPressed: e => {
		if (e.key === Qt.Key_PageDown) slide.by(list.height * 0.8);
		else if (e.key === Qt.Key_PageUp) slide.by(-list.height * 0.8);
		else return;
		e.accepted = true;
	}

	// --- The groups.
	readonly property real each: 40
	readonly property real under: 72
	Honey { under: !root.typed && tabs.count > root.at ? tabs.itemAt(root.at) : null; colour: Theme.picked }
	Honey { id: near }
	Repeater {
		id: tabs
		model: root.groups.length
		MouseArea {
			id: tab
			required property int index
			readonly property string called: root.groups[index] ?? ""
			readonly property bool on: root.at === index && !root.typed
			readonly property int many: root.hits.filter(k => k.group === called).length
			readonly property bool pointed: containsMouse && !on
			onPointedChanged: if (pointed) near.over(tab, Theme.hover); else near.off(tab)
			x: Theme.room.edge; y: root.under + index * root.each; width: root.aside; height: root.each - 2
			hoverEnabled: true; cursorShape: Qt.PointingHandCursor
			onClicked: root.go(index)
			// One that has nothing of what is typed gives way, and comes back, without a flicker from key to key.
			Tint { id: sign; to: tab.on ? Theme.mark : tab.many ? Theme.soft : Theme.faint }
			Tint { id: word; to: tab.on ? Theme.mark : tab.many ? Theme.text : Theme.faint }
			Symbol { x: 12; height: parent.height; size: 19; text: root.known[tab.called]?.[0] ?? "keyboard"; color: sign.value }
			Label {
				x: 42; height: parent.height; width: parent.width - 76
				text: tab.called
				font { pixelSize: Theme.type.lead; weight: Font.Medium }
				color: word.value
			}
			Label {
				anchors { right: parent.right; rightMargin: 12 }
				height: parent.height
				text: tab.many || ""
				font { pixelSize: Theme.type.small; features: ({ tnum: 1 }) }
				color: Theme.soft
			}
		}
	}

	// --- Its keys.
	component Line: Item {
		id: line
		property var key: ({ keys: [], does: "", near: "" })
		width: root.column; height: Math.max(38, does.implicitHeight + 18 + (note.visible ? note.implicitHeight + 2 : 0))
		// This list is open already.
		readonly property string asks: key.island && key.island !== "keys" ? key.island : ""
		Loader {
			active: line.asks !== ""
			anchors { fill: parent; leftMargin: -10; rightMargin: -10; topMargin: 1; bottomMargin: 2 }
			sourceComponent: Press {
				aloud: line.key.does; radius: Theme.round.inner
				onPressed: e => { if (e.button === Qt.LeftButton) root.act(line.asks); }
			}
		}
		Label {
			id: does
			y: 9; width: parent.width - caps.width - 18
			verticalAlignment: Text.AlignTop; wrapMode: Text.WordWrap; elide: Text.ElideNone
			font.pixelSize: Theme.type.lead; text: line.key.does
		}
		Label {
			id: note
			visible: text !== ""
			y: does.y + does.implicitHeight + 2; width: does.width
			verticalAlignment: Text.AlignTop; wrapMode: Text.WordWrap; elide: Text.ElideNone
			color: Theme.soft; text: [line.key.more, line.key.near].filter(t => t).join(". ")
		}
		Row {
			id: caps
			anchors.right: parent.right
			y: 7; spacing: 4
			Repeater {
				model: line.key.keys
				// The last one is the key itself; those before it are held.
				Rectangle {
					required property string modelData
					required property int index
					readonly property bool last: index === line.key.keys.length - 1
					height: 24; radius: 7; width: Math.max(26, cap.implicitWidth + 14)
					// Laid over the ground, so that it stays a key on a line that is lit in Theme.hover.
					color: last ? Theme.alpha(Theme.text, 0.12) : Theme.raised
					border { width: 1; color: Theme.alpha(Theme.text, last ? 0.16 : 0.08) }
					Label {
						id: cap; anchors.centerIn: parent
						text: parent.modelData
						font { pixelSize: Theme.type.body; weight: parent.last ? Font.Medium : Font.Normal }
						color: parent.last ? Theme.text : Theme.soft
					}
				}
			}
		}
		Hairline { anchors.bottom: parent.bottom; width: parent.width; color: Theme.alpha(Theme.text, 0.05) }
	}
	Item {
		x: field.x; y: root.under; width: field.width; height: root.implicitHeight - y - 50
		Row {
			height: 34; spacing: 12
			Title {
				height: 34
				size: Theme.type.title
				text: !root.typed ? root.group : root.hits.length > root.most ? "The first " + root.most : root.hits.length ? "Found" : ""
				color: Theme.text
			}
			Label {
				height: 36
				text: root.typed ? (root.hits.length > root.most ? "Write more of it to have fewer" : "")
					: root.known[root.group]?.[1] ?? ""
				color: Theme.soft
			}
		}
		Flickable {
			id: list
			// A little past its words, so that the light round a line is whole, also while it swells.
			x: -16; y: 42; width: parent.width + 32; height: parent.height - y
			clip: true
			contentHeight: flow.height
			boundsBehavior: Flickable.DragAndOvershootBounds
			// The keys scroll by a spring; a hand takes over at any moment.
			onMovementStarted: slide.stop()
			Spring {
				id: slide
				property bool on: false
				feel: Water.flow; epsilon: 0.5
				function by(d: real) {
					const end = Math.max(0, list.contentHeight - list.height),
						next = Math.max(0, Math.min(end, (on ? to : list.contentY) + d));
					if (!on) { jump(list.contentY); on = true; }
					to = next;
				}
				function stop() { on = false; }
				onValueChanged: if (on) list.contentY = value
				onSettled: on = false
			}
			Spring { id: turn; property int way: 1; to: 1; feel: Water.flow; epsilon: 0.003 }
			Row {
				id: flow
				x: 16
				spacing: root.columnGap
				opacity: Math.min(1, Math.max(0, turn.value * 1.3)); y: 22 * turn.way * (1 - turn.value)
				Repeater {
					model: root.stacks
					Column {
						id: stack
						required property var modelData
						width: root.column
						Repeater {
							model: stack.modelData
							Loader {
								id: row
								required property var modelData
								required property int index
								sourceComponent: modelData.head ? heading : keyed
								Component {
									id: heading
									Title {
										height: row.index ? 46 : 32
										verticalAlignment: Text.AlignBottom
										bottomPadding: 6
										text: row.modelData.head
										color: Theme.text
									}
								}
								Component { id: keyed; Line { key: row.modelData } }
							}
						}
					}
				}
			}
		}
		// Where it goes on.
		Rectangle {
			// No wider than the words: past them the light of the panel's edge begins, and it would lie on that.
			anchors.bottom: parent.bottom; width: parent.width; height: 34
			visible: opacity > 0; opacity: Math.max(0, Math.min(1, (list.contentHeight - list.height - list.contentY) / 40))
			gradient: Gradient {
				GradientStop { position: 0; color: Theme.alpha(Theme.base, 0) }
				GradientStop { position: 1; color: Theme.base }
			}
		}
		Nothing {
			// It comes softly, and is gone at once for the first that fits.
			there: root.hits.length === 0; visible: there
			anchors.horizontalCenter: parent.horizontalCenter; y: 130
			symbol: root.all.length ? "search_off" : "keyboard"
			title: root.all.length ? "No key does that here" : "The list of keys is missing"
			text: root.all.length ? "Another word may find it. Super+P has everything else by name."
				: "Run python3 keys/build in your Kazahana folder."
		}
	}
	Hints {
		anchors.horizontalCenter: parent.horizontalCenter
		y: root.implicitHeight - 20 - Theme.room.edge
		keys: [
			["Type", "Find a key"], ["↑ ↓", root.typed ? "Scroll" : "Group"],
			...(list.contentHeight > list.height + 4 ? [["PgDn", "More", () => slide.by(list.height * 0.8), true]] : []),
			...(root.rows.some(r => r.island && r.island !== "keys") ? [["Click", "Do what lights up"]] : []),
			["Esc", root.typed ? "All of them" : "Close", () => {
				if (field.text) field.text = "";
				else Desk.close();
			}]
		]
	}
}
