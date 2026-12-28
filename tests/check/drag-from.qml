// A window from which the file DRAG_FILE can be dragged.
import Quickshell
import QtQuick

ShellRoot {
	FloatingWindow {
		title: "drag it from here"
		color: "#a6da95"
		implicitWidth: 400; implicitHeight: 300
		Item {
			id: carried
			Drag.dragType: Drag.Automatic
			Drag.supportedActions: Qt.CopyAction
			Drag.mimeData: ({ "text/uri-list": "file://" + encodeURI(Quickshell.env("DRAG_FILE")) + "\r\n" })
		}
		MouseArea { anchors.fill: parent; onPositionChanged: if (pressed) carried.Drag.active = true }
	}
}
