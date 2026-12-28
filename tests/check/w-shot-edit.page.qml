// The page that w-shot-edit draws on: lines of text and three coloured boxes. PAGE_WORD is the
// word it hides, PAGE_DARK=1 makes the page dark.
import Quickshell
import QtQuick

ShellRoot {
	FloatingWindow {
		id: window
		readonly property bool dark: Quickshell.env("PAGE_DARK") === "1"
		readonly property color ink: dark ? "#cdd6f4" : "#2a2a36"
		title: "page"
		color: dark ? "#1e1e2e" : "#f4f1ea"
		implicitWidth: 900; implicitHeight: 700
		Text { x: 60; y: 40; text: "The harbour at night"; font { family: "Inter"; pixelSize: 34 } color: window.ink }
		Column {
			x: 60; y: 110; spacing: 6
			Repeater {
				model: [
					"Boats come in with the last of the wind and tie up along the wall,",
					"one beside another, until there is no water to be seen between them.", "The key of the door is",
					"and nobody else has to know. In the morning they leave in the", "same order, the small ones first."
				]
				Text { required property string modelData; text: modelData; font { family: "Inter"; pixelSize: 17 } color: window.ink }
			}
		}
		Text { x: 240; y: 162; text: Quickshell.env("PAGE_WORD") || "swordfish"; font { family: "Inter"; pixelSize: 17 } color: window.ink }
		Row {
			x: 60; y: 280; spacing: 20
			Repeater {
				model: ["#89b4fa", "#a6e3a1", "#fab387"]
				Rectangle {
					required property string modelData
					width: 180; height: 120
					color: modelData
					Text { anchors.centerIn: parent; text: parent.modelData; font { family: "Inter"; pixelSize: 15 } color: "#11111b" }
				}
			}
		}
		Text { x: 60; y: 440; text: "Tides: high 04:12, low 10:31"; font { family: "Inter"; pixelSize: 11 } color: window.ink }
	}
}
