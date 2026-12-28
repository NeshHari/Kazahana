// A plain window for the test desktop, with a colour and a title.
//   WINDOW_COLOUR=#89b4fa WINDOW_TITLE=one qs -p tests/check/window.qml
// WINDOW_INK=#cdd6f4 fills it with text in that colour, to show how a lens over it
// refracts; WINDOW_INK=none leaves only the colour.
// WINDOW_ENDS=1 closes it at Escape, which shows that the key reached it. WINDOW_HEARS=1 appends
// what is typed into it to its title.
import Quickshell
import QtQuick

ShellRoot {
	FloatingWindow {
		id: window
		readonly property string ink: Quickshell.env("WINDOW_INK") || ""
		property string heard: ""
		title: (Quickshell.env("WINDOW_TITLE") || "test") + heard
		color: Quickshell.env("WINDOW_COLOUR") || "#89b4fa"
		implicitWidth: 400
		implicitHeight: 300
		Item {
			focus: true
			Keys.onEscapePressed: if (Quickshell.env("WINDOW_ENDS") === "1") Qt.quit()
			Keys.onPressed: e => { if (Quickshell.env("WINDOW_HEARS") === "1") window.heard += e.text; }
		}
		Text { visible: !window.ink; anchors.centerIn: parent; text: window.title; font.pixelSize: 40; color: "#11111b" }
		Repeater {
			model: window.ink && window.ink !== "none" ? Math.ceil(window.height / 26) : 0
			Text {
				required property int index
				x: 24; y: 18 + index * 26; width: window.width - 48; clip: true
				font.pixelSize: 15; color: window.ink; opacity: index % 5 ? 0.75 : 1
				text: index % 5
					? "the tide comes in over the sand and goes out again, and what it carried lies where it left it  ".repeat(3).slice(
						index * 7, index * 7 + 60 + index * 37 % 90
					)
					: window.title + ", part " + (index / 5 + 1)
			}
		}
	}
}
