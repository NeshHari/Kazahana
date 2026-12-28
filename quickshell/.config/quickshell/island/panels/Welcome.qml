import QtQuick
import qs
import qs.parts
import qs.seseragi

// What somebody has to know on the very first login: how to open anything, and where all the keys are
// (Welcome.qml says when). It goes by a key, a click, a window that opens, or by itself.
Item {
	id: root
	readonly property Item wants: root
	readonly property Item chosen: null
	function keys() { Panels.grow(all, "keys"); }
	Timer { running: Desk.panel === "welcome" && !rests.hovered; interval: 30000; onTriggered: Desk.close() }
	HoverHandler { id: rests }
	// A program that opens wants the keyboard.
	Connections { target: Desk; function onActiveChanged() { if (Desk.active && Desk.panel === "welcome") Desk.close(); } }
	Keys.onPressed: e => {
		e.accepted = true;
		if (e.key === Qt.Key_Escape) Desk.close();
		else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) { if (!e.isAutoRepeat) keys(); }
		else e.accepted = false;
	}

	readonly property real side: Theme.room.edge + 6
	implicitWidth: 520
	implicitHeight: 268
	component Chord: Row {
		id: chord
		property var caps: []
		spacing: 5
		Repeater {
			model: chord.caps
			Rectangle {
				required property string modelData
				required property int index
				readonly property bool last: index === chord.caps.length - 1
				width: Math.max(30, cap.implicitWidth + 18); height: 30; radius: Theme.round.inner
				color: last ? Theme.alpha(Theme.text, 0.12) : Theme.raised
				border { width: 1; color: Theme.alpha(Theme.text, last ? 0.16 : 0.08) }
				Label {
					id: cap; anchors.centerIn: parent
					text: parent.modelData
					font { pixelSize: Theme.type.lead; weight: parent.last ? Font.Medium : Font.Normal }
					color: parent.last ? Theme.text : Theme.soft
				}
			}
		}
	}
	component Says: Item {
		id: says
		property alias caps: chord.caps
		property string does: ""
		property string more: ""
		x: root.side; width: root.width - 2 * root.side; height: 44
		Chord { id: chord; anchors.verticalCenter: parent.verticalCenter }
		Column {
			x: 176; width: parent.width - x; anchors.verticalCenter: parent.verticalCenter
			Title { width: parent.width; text: says.does }
			Label { width: parent.width; text: says.more; color: Theme.soft }
		}
	}
	Title { x: root.side; y: 18; height: 28; size: Theme.type.title; text: "Where to begin" }
	Says { y: 62; caps: ["Super", "P"]; does: "Opens anything"; more: "A program, a file, a word" }
	Says { y: 116; caps: ["Super", "Shift", "/"]; does: "Shows all the keys"; more: "Type what you want to do" }
	Label {
		x: root.side; y: 174; width: root.width - 2 * root.side
		text: "Super is the Windows key, or Cmd on a Mac’s keyboard. Hold it down and tap P."
		color: Theme.soft; font.pixelSize: Theme.type.small
	}
	Row {
		anchors { right: parent.right; rightMargin: root.side; bottom: parent.bottom; bottomMargin: 20 }
		spacing: Theme.room.gap
		Button { objectName: "welcome close"; text: "Close"; key: "Esc"; onPressed: Desk.close() }
		Button { id: all; objectName: "welcome keys"; text: "All the keys"; key: "Enter"; primary: true; onPressed: root.keys() }
	}
}
