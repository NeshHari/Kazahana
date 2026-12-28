import Quickshell
import QtQuick
import qs
import qs.parts
import qs.seseragi

// Everything that can stand in the bar, in its order there (Signs.qml): shown, tucked away behind the arrow, or off. The
// bar follows each change at once. A row can be carried to another place, as a sign can in the bar itself.
Item {
	id: root
	readonly property Item wants: keys
	readonly property var ids: Signs.list
	property string at: ids[0] ?? ""
	readonly property int place: ids.indexOf(at)
	// The two at the other end of the bar have no order.
	readonly property bool orders: at !== "desk" && at !== "title"
	readonly property var places: [["shown", "Shown"], ["tucked", "Tucked away"], ["off", "Off"]]
	readonly property int each: 38
	// Half a row more says that it goes on. In the left bar a tall panel would leave no room to see the bar.
	readonly property real most: Math.min(
		Desk.rail ? 8.5 : 12.5, Math.floor((Dots.tallest(root) - 104 - hints.height) / each - 0.5) + 0.5
	)
	readonly property int edge: Theme.room.edge
	implicitWidth: 560
	implicitHeight: 76 + Math.min(most, ids.length) * each + 12 + hints.height + 16

	function set(id: string, where: string) {
		if (Signs.place(id) === where) return;
		Signs.put(id, where, undefined);
		Sounds.turned(where !== "off");
	}
	function step(by: int) {
		const i = places.findIndex(p => p[0] === Signs.place(at)) + by;
		if (i < 0 || i > 2) Sounds.play("no"); else set(at, places[i][0]);
	}
	function go(by: int) { at = ids[(place + by + ids.length) % ids.length]; show(); }
	function show() {
		const y = place * each;
		if (y < list.contentY) list.contentY = y;
		else if (y + each > list.contentY + list.height) list.contentY = y + each - list.height;
	}
	// To place `n` among those that have an order.
	function bring(id: string, n: int) {
		const others = ids.filter(x => x !== id && x !== "desk" && x !== "title");
		if (n < 0 || n > others.length) { Sounds.play("no"); return; }
		// Moved, a program in the tray keeps the place it has, or another would take it.
		Signs.put(id, id.startsWith("tray:") ? Signs.place(id) : undefined, others[n] ?? "");
	}
	property bool armed: false
	Timer { id: disarm; interval: 3000; onTriggered: root.armed = false }
	function reset() {
		if (!Signs.chosen) { Sounds.play("no"); return; }
		if (!armed) { armed = true; disarm.restart(); return; }
		armed = false;
		Signs.reset();
	}
	function leave() { if (armed) armed = false; else if (Signs.back) Desk.panel = Signs.back; else Desk.close(); }

	Item {
		id: keys
		focus: true
		Keys.onPressed: e => {
			const shift = e.modifiers & Qt.ShiftModifier;
			e.accepted = true;
			if (e.key !== Qt.Key_R && e.key !== Qt.Key_Escape && e.key !== Qt.Key_Shift) root.armed = false;
			if ([Qt.Key_Up, Qt.Key_K, Qt.Key_Backtab].includes(e.key) || [Qt.Key_Down, Qt.Key_J, Qt.Key_Tab].includes(e.key)) {
				const by = [Qt.Key_Up, Qt.Key_K, Qt.Key_Backtab].includes(e.key) ? -1 : 1;
				if (!shift || e.key === Qt.Key_Backtab) root.go(by);
				else if (root.orders) { root.bring(root.at, root.place + by); root.show(); }
				else Sounds.play("no");
			}
			else if (e.key === Qt.Key_Left || e.key === Qt.Key_H) root.step(-1);
			else if (e.key === Qt.Key_Right || e.key === Qt.Key_L) root.step(1);
			else if (e.key === Qt.Key_Home) root.go(-root.place);
		else if (e.key === Qt.Key_End) root.go(root.ids.length - 1 - root.place);
		else if (e.key === Qt.Key_R) { if (!e.isAutoRepeat) root.reset(); }
			else if (e.key === Qt.Key_Escape) root.leave();
			else e.accepted = false;
		}
	}

	Title { x: root.edge + 6; y: 14; height: 26; size: Theme.type.title; text: "What stands in the bar" }
	Label {
		x: root.edge + 6; y: 42; height: 20; width: root.implicitWidth - 2 * x
		color: Theme.soft
		text: "From the clock outwards. What is tucked away waits behind the arrow."
	}
	Button {
		x: root.implicitWidth - width - root.edge; y: 14
		visible: Signs.chosen || root.armed
		text: root.armed ? "Again: as at first" : "As at first"; key: root.armed ? "" : "R"; armed: root.armed
		onPressed: root.reset(); area.onDoubleClicked: { }
	}
	Resting { id: pointer }
	Flickable {
		id: list
		x: root.edge - 8; y: 76; width: root.implicitWidth - 2 * x; height: Math.min(root.most, root.ids.length) * root.each
		contentHeight: root.ids.length * root.each; clip: true; boundsBehavior: Flickable.StopAtBounds
		interactive: contentHeight > height && !rows.held
		Honey { under: rows.on; colour: Theme.picked; radius: Theme.round.card }
		Item {
			id: rows
			width: list.width; height: list.contentHeight
			// The row that is chosen, and the one that is carried.
			property Item on: null
			property Item held: null
			Repeater {
				// By name, so that a row stays itself and glides as the order changes.
				model: ScriptModel { values: root.ids.slice().sort() }
				MouseArea {
					id: line
					required property string modelData
					readonly property int nth: root.ids.indexOf(modelData)
					readonly property var it: Signs.tells(modelData)
					readonly property string where: Signs.place(modelData)
					readonly property bool on: root.at === modelData
					readonly property bool moves: modelData !== "desk" && modelData !== "title"
					readonly property bool held: rows.held === line
					onOnChanged: take()
					function take() { if (on) rows.on = line; }
					Component.onCompleted: take()
					Spring { id: lies; to: line.nth * root.each; feel: Water.flow; Component.onCompleted: jump(line.nth * root.each) }
					onNthChanged: if (!held && nth >= 0) lies.to = nth * root.each
					width: rows.width; height: root.each; y: held ? free : lies.value; z: held ? 1 : 0
					// Where the hand has it.
					property real free: 0
					property real grip: 0
					property bool moved: false
					hoverEnabled: true; preventStealing: true
					cursorShape: held ? Qt.ClosedHandCursor : Qt.ArrowCursor
					onPressed: e => { root.at = modelData; grip = e.y; moved = false; }
					onPositionChanged: e => {
						if (!pressed) { if (pointer.moved(line, e)) root.at = modelData; return; }
						if (!moves) return;
						if (!moved && Math.abs(e.y - grip) < 7) return;
						const y = mapToItem(rows, 0, e.y).y - grip;
						moved = true; free = Math.max(0, Math.min((root.ids.length - 3) * root.each, y)); rows.held = line;
						const n = Math.round(free / root.each);
						if (n !== nth) root.bring(modelData, n);
					}
					function land() { if (!held) return; lies.jump(free); rows.held = null; lies.to = nth * root.each; }
					onReleased: land()
					onCanceled: land()
					Item {
						anchors.fill: parent
						opacity: there.value
						Spring { id: there; to: line.where === "off" ? 0.55 : 1; feel: Water.still; epsilon: 0.004 }
						Loader {
							active: line.it.icon !== ""
							sourceComponent: TrayIcon {
								x: 13; y: (root.each - 18) / 2; width: 18; height: 18
								icon: line.it.icon; ink: line.on ? Theme.mark : Theme.soft
							}
						}
						Symbol {
							visible: line.it.icon === ""; x: 12; width: 20; height: parent.height
							size: 19
							text: line.it.symbol
							color: line.on ? Theme.mark : Theme.soft
						}
						Label {
							id: name; x: 44; height: parent.height
							width: Math.min(implicitWidth, 200)
							text: line.it.name
							font.weight: Font.Medium
						}
						Label {
							x: name.x + name.width + 10; height: parent.height
							width: Math.max(0, line.width - x - 14 - (line.on ? choice.width : now.implicitWidth))
							text: line.on ? "" : line.it.line
							color: Theme.soft
							font.pixelSize: Theme.type.small
						}
					}
					Label {
						id: now; visible: !line.on
						anchors { right: parent.right; rightMargin: 20 }
						height: parent.height
						text: root.places.find(p => p[0] === line.where)[1]
						color: line.where === "shown" ? Theme.soft : Theme.faint
					}
					// The three places, on the chosen row alone: a list of them would be hard to read. Made when it is first chosen.
					Loader {
						id: choice
						property bool made: false
						active: line.on || made
						onLoaded: made = true
						visible: line.on
						anchors { right: parent.right; rightMargin: 6 }
						height: parent.height
						sourceComponent: Item {
							implicitWidth: three.width
							// The groove they lie in, as in the settings.
							Rectangle { anchors { fill: three; margins: -2 } radius: Theme.round.inner; color: Theme.surface }
							Honey { id: near; anchors.fill: three }
							Honey { id: picked; anchors.fill: three }
							Row {
								id: three
								y: 5; spacing: 2
								Repeater {
									model: root.places
									Button {
										required property var modelData
										objectName: "place " + line.modelData + " " + modelData[0]
										implicitHeight: 28; radius: Theme.round.inner - 2; rest: "transparent"; honey: near; choice: picked
										text: modelData[1]; chosen: line.where === modelData[0]
										onPressed: root.set(line.modelData, modelData[0])
									}
								}
							}
						}
					}
				}
			}
		}
	}
	More { of: list; chosen: rows.on }
	Hints {
		id: hints
		anchors.horizontalCenter: parent.horizontalCenter
		y: 76 + list.height + 12; room: root.implicitWidth - 2 * root.edge
		keys: [
			["↑ ↓", "Choose"], ["← →", "Shown, tucked away, off"], ...(root.orders ? [["Shift ↑ ↓", "Move"]] : []),
			["Esc", root.armed || Signs.back ? "Back" : "Close", root.leave]
		]
	}
}
