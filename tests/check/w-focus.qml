import Quickshell
import Quickshell.Io
import QtQuick

// A program with a dialog, for w-focus: a window, and a smaller one of the same program.
//   qs -p w-focus.qml, then qs ipc -p w-focus.qml call ask open
ShellRoot {
	FloatingWindow {
		title: "six"
		color: "#aa6622"
		implicitWidth: 600; implicitHeight: 400
	}
	FloatingWindow {
		id: ask
		title: "ask"
		color: "#cc2222"
		visible: false
		implicitWidth: 240; implicitHeight: 160
		minimumSize: Qt.size(240, 160); maximumSize: Qt.size(240, 160)
	}
	IpcHandler {
		target: "ask"
		function open() { ask.visible = true; }
		function close() { ask.visible = false; }
	}
}
