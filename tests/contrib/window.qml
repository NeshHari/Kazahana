// A window for the trials: a colour, a title that changes later if WINDOW_LATER
// is set, and a field that shows what was typed and writes it to WINDOW_TYPED.
import Quickshell
import Quickshell.Io
import QtQuick

ShellRoot {
	FloatingWindow {
		id: window
		title: Quickshell.env("WINDOW_TITLE") || "test"
		color: Quickshell.env("WINDOW_COLOUR") || "#89b4fa"
		implicitWidth: 400; implicitHeight: 300
		TextInput {
			id: field; anchors.centerIn: parent
			focus: true
			font.pixelSize: 40
			color: "#11111b"
			onTextChanged: if (typed.path) typed.setText(text)
		}
		FileView { id: typed; path: Quickshell.env("WINDOW_TYPED") || ""; printErrors: false }
		Timer { interval: 400; running: Quickshell.env("WINDOW_ASKS"); onTriggered: window[Quickshell.env("WINDOW_ASKS")] = true }
		Timer { interval: 700; running: Quickshell.env("WINDOW_LATER"); onTriggered: window.title = Quickshell.env("WINDOW_LATER") }
	}
}
