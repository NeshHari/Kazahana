// A window for w-moves, with TITLE and COLOUR; QS_APP_ID is its app id. SIZE=300x200
// gives it a fixed size, DIALOG=1 opens a dialog that belongs to it.
import Quickshell
import QtQuick

ShellRoot {
	id: root
	readonly property var fixed: (Quickshell.env("SIZE") || "").split("x").map(Number)
	component Plain: FloatingWindow {
		id: plain
		color: Quickshell.env("COLOUR") || "#89b4fa"
		Text { anchors.centerIn: parent; text: plain.title; font.pixelSize: 26; color: "#11111b" }
	}
	Plain {
		id: main
		title: Quickshell.env("TITLE") || "test"
		implicitWidth: root.fixed[1] ? root.fixed[0] : 400
		implicitHeight: root.fixed[1] ? root.fixed[1] : 300
		minimumSize: root.fixed[1] ? Qt.size(root.fixed[0], root.fixed[1]) : Qt.size(0, 0)
		maximumSize: root.fixed[1] ? Qt.size(root.fixed[0], root.fixed[1]) : Qt.size(0, 0)
	}
	LazyLoader {
		active: later.done
		Plain { title: main.title + "'s dialog"; parentWindow: main; color: "#f5c2e7"; implicitWidth: 300; implicitHeight: 180 }
	}
	Timer { id: later; property bool done: false; running: Quickshell.env("DIALOG") === "1"; interval: 900; onTriggered: done = true }
}
