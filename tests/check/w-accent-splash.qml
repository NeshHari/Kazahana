// A window that says what it was given: keys and clicks (tests/check/w-accent-splash).
//   qs ipc -p tests/check/w-accent-splash.qml call given state
import Quickshell
import Quickshell.Io
import QtQuick

ShellRoot {
	FloatingWindow {
		id: window
		property int clicks: 0
		property string typed: ""
		title: "given"
		color: Quickshell.env("WINDOW_COLOUR") || "#1e1e2e"
		implicitWidth: 400; implicitHeight: 300
		Repeater {
			model: Math.ceil(window.height / 26)
			Text {
				required property int index
				x: 24; y: 18 + index * 26
				font.pixelSize: 15
				color: Quickshell.env("WINDOW_INK") || "#cdd6f4"
				text: "what is written here can be read, also while the wave goes over it, line " + (index + 1)
			}
		}
		Item { anchors.fill: parent; focus: true; Keys.onPressed: e => window.typed += e.text }
		MouseArea { anchors.fill: parent; onPressed: window.clicks++ }
		IpcHandler { target: "given"; function state(): string { return window.clicks + " " + window.typed; } }
	}
}
