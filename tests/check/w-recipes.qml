// A window for w-recipes. Its title is its name, then "*" while the pointer is in it, then what was typed into it.
import Quickshell
import QtQuick

ShellRoot {
	FloatingWindow {
		id: win
		property string heard: ""
		title: Quickshell.env("NAME") + (inside.containsMouse ? "*" : "") + (heard ? ":" + heard : "")
		color: Quickshell.env("COLOUR") || "#89b4fa"
		implicitWidth: 500
		implicitHeight: 300
		Item {
			anchors.fill: parent
			focus: true
			Keys.onPressed: e => { win.heard += e.text; }
			MouseArea { id: inside; anchors.fill: parent; hoverEnabled: true; onClicked: win.heard += "!" }
		}
		Text { anchors.centerIn: parent; text: Quickshell.env("NAME"); font.pixelSize: 40; color: "#11111b" }
	}
}
