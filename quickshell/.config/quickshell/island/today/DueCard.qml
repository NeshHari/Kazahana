import Quickshell
import QtQuick
import qs
import qs.parts
import qs.seseragi
import "layout.mjs" as Layout
import "../words.mjs" as Words
import "../tasks.mjs" as Todo

// The to-dos of today, which can be ticked off right here. One that is done stays where
// it is for a moment (`resting` in Today) and then moves to the end.
Place {
	id: root
	// The ids to show, and the last ones shown, kept while the card fades out.
	property var ids: []
	property var shown: []
	onIdsChanged: if (ids.length) shown = ids
	property double time: 0
	// Whether there is something to undo.
	property bool backs: false
	// The id the arrows are on.
	property var chosen: null
	readonly property alias lit: lit
	// The circle the pointer is on.
	property var over: null
	signal tick(var id)
	signal write()
	// Open it in Tasks, undo the last change, start a focus session.
	signal show(var id)
	signal undo()
	signal focus_()
	spare: tools.width + 4
	name: "To-dos"; sign: "checklist"
	note: Day.due.length ? Day.due.length + " left" : "All done"
	Honey { id: near; anchors.fill: parent }
	Honey { id: lit; anchors.fill: parent }
	Honey { id: light; anchors.fill: parent }
	// The buttons in the corner. A near miss does nothing, instead of opening the card.
	MouseArea { x: tools.x - 5; width: root.width - x; height: 36 }
	Row {
		id: tools
		x: root.width - width - 8; y: 8
		component Tool: Press {
			property string symbol: ""
			honey: light
			width: 26; height: 24
			area.anchors.topMargin: -3
			area.anchors.bottomMargin: -3
			Symbol { anchors.centerIn: parent; text: parent.symbol; size: 17; color: Theme.soft }
		}
		Tool { visible: root.backs; symbol: "undo"; aloud: "Undo"; onPressed: root.undo() }
		Tool { visible: !Session.on; symbol: "self_improvement"; aloud: "Focus"; onPressed: root.focus_(); area.onDoubleClicked: { } }
		Tool { visible: room.to === 0; symbol: "add"; aloud: "New to-do"; onPressed: root.write() }
	}
	// A row that goes fades out where it was, while the others close up.
	Stays { id: stays; items: root.shown; key: i => i; live: root.ready }
	Repeater {
		model: ScriptModel { values: stays.all.map(s => s.item) }
		Item {
			id: row
			required property var modelData
			readonly property var now: Day.todo(modelData)
			property var t: ({ name: "", done: false })
			onNowChanged: if (now) t = now
			readonly property var stay: stays.all.find(s => s.item === modelData) ?? null
			readonly property int number: stay?.at ?? -1
			enabled: number >= 0
			// Kept while a row fades out.
			property int lane: 0
			onNumberChanged: if (number >= 0) lane = number
			readonly property var at: Layout.row(root.at, lane)
			readonly property bool late: !t.done && (t.day < Day.today || t.time !== undefined && Todo.due(t) < root.time)
			Component.onCompleted: { if (now) t = now; lane = Math.max(0, number); down.from(at.y); }
			x: at.x; y: down.value; width: at.w; height: at.h; opacity: stay?.seen ?? 0
			Spring { id: down; to: row.at.y; feel: Water.flow; enabled: root.ready }
			Spring { id: fill; to: row.t.done ? 1 : 0; feel: Water.drop; epsilon: 0.004 }
			Lies {
				of: near
				on: (words.containsMouse || circle.containsMouse) && root.chosen !== row.modelData
				colour: Theme.alpha(Theme.text, 0.05)
			}
			Lies { of: lit; on: root.chosen === row.modelData; name: "due " + row.modelData }
			MouseArea {
				id: words; x: 30; y: -1; width: parent.width - x; height: parent.height + 2
				hoverEnabled: true
				cursorShape: Qt.PointingHandCursor
				onClicked: root.show(row.modelData)
			}
			readonly property color ring: t.important && !t.done ? Theme.peach : Theme.faint
			Rectangle {
				x: 7; anchors.verticalCenter: parent.verticalCenter; width: 18; height: 18
				radius: 9
				color: circle.containsMouse ? Theme.alpha(Theme.green, 0.25) : "transparent"
				border { width: 1.7; color: row.ring }
				Symbol {
					anchors.centerIn: parent; visible: !!row.t.important && !row.t.done
					text: "priority_high"
					size: Theme.type.small
					color: Theme.peach
				}
			}
			Rectangle {
				x: 7; anchors.verticalCenter: parent.verticalCenter; width: 18; height: 18; radius: 9; color: Theme.green
				scale: Math.max(0, fill.value); visible: scale > 0.01
				Symbol { anchors.centerIn: parent; text: "check"; size: 14; color: Theme.base }
			}
			Label {
				id: called
				x: 34; height: parent.height; width: Math.min(implicitWidth, parent.width - x - (when.visible ? when.width + 16 : 9))
				text: row.t.name; color: Theme.mix(Theme.text, Theme.soft, Math.max(0, Math.min(1, fill.value)))
				Rectangle {
					y: parent.height / 2 + 1; height: 1.3
					width: parent.width * Math.max(0, Math.min(1, fill.value)); visible: width > 0.5
					color: Theme.soft
				}
			}
			Label {
				id: when
				x: parent.width - width - 9; height: parent.height; visible: text !== "" && !row.t.done
				text: {
					const s = row.t.time !== undefined && row.t.day === Day.today ? Words.clock(row.t.time)
						: row.late ? Todo.dayWord(row.t.day, Day.today) : "";
					return s ? row.late ? tight ? "Late" : "Late · " + s : s : "";
				}
				// A long name matters more than since when.
				readonly property bool tight: called.implicitWidth > parent.width - 34 - 100
				color: row.late ? Theme.peach : Theme.soft; font { pixelSize: Theme.type.small; features: ({ tnum: 1 }) }
			}
			// The circle, reaching to the edge of the card. The second click of a double click does nothing.
			MouseArea {
				id: circle
				Accessible.role: Accessible.CheckBox; Accessible.name: row.t.name; Accessible.checkable: true; Accessible.checked: row.t.done
				Accessible.onPressAction: root.tick(row.modelData)
				x: -12; y: -1; width: 42; height: parent.height + 2; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
				onContainsMouseChanged: if (containsMouse) root.over = row.modelData; else if (root.over === row.modelData) root.over = null
				onClicked: root.tick(row.modelData)
				onDoubleClicked: { }
			}
		}
	}
	// Where there is room: a row for adding another.
	Item {
		id: more
		readonly property var spot: Layout.row(root.at, root.shown.length)
		visible: opacity > 0; opacity: room.value
		Spring { id: room; to: root.tall && root.shown.length < 5 ? 1 : 0; feel: Water.still; epsilon: 0.004; enabled: root.ready }
		Spring { id: lower; to: more.spot.y; feel: Water.flow; enabled: root.ready }
		x: spot.x; y: lower.value; width: spot.w; height: spot.h
		Symbol { x: 7; width: 18; height: parent.height; text: "add"; size: 18; color: Theme.faint }
		Label { x: 34; height: parent.height; text: "New to-do"; color: Theme.faint }
		KeyCap { x: parent.width - width - 9; anchors.verticalCenter: parent.verticalCenter; text: "A"; ink: Theme.soft }
		MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: root.write() }
	}
}
