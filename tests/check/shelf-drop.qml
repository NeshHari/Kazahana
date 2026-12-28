// A window that accepts drops and writes what it was given to DROP_FILE.
import Quickshell
import Quickshell.Io
import QtQuick

ShellRoot {
	FloatingWindow {
		id: window
		title: "drop it here"
		color: over.containsDrag ? "#a6da95" : "#8aadf4"
		implicitWidth: 400; implicitHeight: 300
		FileView { id: file; path: Quickshell.env("DROP_FILE"); printErrors: false }
		DropArea { id: over; anchors.fill: parent; onDropped: d => { file.setText(d.urls.join("\n") + "\n"); d.accept(Qt.CopyAction); } }
		Text { anchors.centerIn: parent; text: window.title; font.pixelSize: 40; color: "#11111b" }
	}
}
