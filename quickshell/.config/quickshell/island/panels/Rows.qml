import QtQuick
import qs
import qs.parts
import qs.seseragi

// A page of the settings with one row for each thing (PartList.qml, VersionList.qml). A row is one of
//   { head }                                    the title of a group
//   { name, title, line, symbol, on }           with a switch; `turned` says that it is to be the other way
//   { name, title, line, symbol, fixed }        no switch, but a few words why
//   { name, title, line, symbol, does }         a button with these words; `pressed` says that it was used
// `pale` is for one that is left out.
Item {
	id: root
	property var rows: []
	// The pointer of the panel it is in, which knows whether it really moved.
	required property Resting rests
	// Rows are only made for a page that is open.
	property bool awake: true
	signal turned(string name, bool on)
	signal pressed(string name)
	readonly property Item chosen: list.currentItem
	readonly property var row: rows[list.currentIndex] ?? null
	readonly property bool turns: row?.on !== undefined

	function go(by: int) {
		const n = rows.length;
		if (!n) return;
		if (Math.abs(by) > 1) by = Math.max(-list.currentIndex, Math.min(n - 1 - list.currentIndex, by));
		let to = (list.currentIndex + by + n) % n;
		if (rows[to].head) to = to === 0 && by === -1 ? n - 1 : to + (by < 0 && to > 0 ? -1 : 1);
		list.currentIndex = to;
	}
	function set(on: bool) {
		if (!turns) { Sounds.play("no"); return; }
		if (row.on === on) return;
		turned(row.name, on);
		Sounds.turned(on);
	}
	function enter() { if (turns) set(!row.on); else if (row?.does) pressed(row.name); else Sounds.play("no"); }
	function begin() { list.currentIndex = 1; list.positionViewAtBeginning(); }

	ListView {
		id: list
		anchors.fill: parent
		clip: true; boundsBehavior: Flickable.StopAtBounds
		currentIndex: 1
		// By place: a row stays itself when what it shows changes, and its switch can move.
		model: root.awake ? root.rows.length : 0
		Honey { z: -1; under: list.currentItem; colour: Theme.picked; radius: Theme.round.card }
		onCountChanged: if (currentIndex < 1 && count > 1) root.begin()
		// The head of its group comes along with the first of them.
		onCurrentIndexChanged: positionViewAtIndex(root.rows[currentIndex - 1]?.head ? currentIndex - 1 : currentIndex, ListView.Contain)
		delegate: MouseArea {
			// Not `item`: in a Loader that is what it loads.
			id: line
			required property int index
			readonly property var row: root.rows[index] ?? ({})
			readonly property bool head: !!row.head
			width: list.width; height: head ? (index ? 44 : 32) : 50
			hoverEnabled: true
			onPositionChanged: e => { if (!head && root.rests.moved(line, e)) list.currentIndex = index; }
			onPressed: if (!head) list.currentIndex = index
			Label {
				visible: line.head; x: 12; y: parent.height - height - 4; height: 24
				width: parent.width - 24
				text: line.row.head ?? ""
				color: Theme.soft
				font { pixelSize: Theme.type.small; weight: Font.Medium }
			}
			Item {
				visible: !line.head
				anchors.fill: parent
				Item {
					anchors.fill: parent
					opacity: there.value
					Spring { id: there; to: line.row.pale ? 0.62 : 1; feel: Water.still; epsilon: 0.004 }
					Symbol {
						x: 12; height: parent.height
						size: 19
						text: line.row.symbol ?? ""
						color: root.chosen === line ? Theme.mark : Theme.soft
					}
					Label {
						x: 42; y: 6; height: 20; width: parent.width - x - 12 - end.width
						text: line.row.title ?? ""
						font { pixelSize: Theme.type.lead; weight: Font.Medium }
					}
				}
				Label {
					x: 42; y: 26; height: 17; width: parent.width - x - 12 - end.width
					color: Theme.soft
					font.pixelSize: Theme.type.small
					text: line.row.line ?? ""
				}
				Item {
					id: end
					anchors { right: parent.right; rightMargin: 12 }
					width: turns.visible ? turns.width : does.visible ? does.width : why.implicitWidth; height: parent.height
					Label {
						id: why; visible: !turns.visible && !does.visible; height: parent.height
						text: line.row.fixed ?? ""
						color: Theme.soft
					}
					Loader {
						id: does
						active: !!line.row.does; visible: active
						anchors.verticalCenter: parent.verticalCenter
						sourceComponent: Button {
							implicitHeight: 32
							text: line.row.does ?? ""
							onPressed: { list.currentIndex = line.index; root.enter(); }
							area.onDoubleClicked: { }
						}
					}
					Loader {
						id: turns
						active: line.row.on !== undefined; visible: active
						anchors.verticalCenter: parent.verticalCenter
						sourceComponent: Toggle {
							objectName: "part " + (line.row.name ?? "")
							aloud: line.row.title ?? ""
							calm: root.chosen !== line; on: line.row.on ?? false
							onPressed: { list.currentIndex = line.index; if (!Click.again(objectName)) root.enter(); }
							area.onDoubleClicked: { }
						}
					}
				}
			}
		}
	}
	More { of: list }
}
