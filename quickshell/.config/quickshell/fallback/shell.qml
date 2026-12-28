import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import QtQuick

// Shown by scripts/shell.sh when the island keeps ending as soon as it starts,
// so that a broken edit never leaves the screen with nothing on it. It needs
// nothing of the island: only Quickshell itself. Once the island stays up it
// is closed again.
ShellRoot {
	id: root
	readonly property string run: Quickshell.env("XDG_RUNTIME_DIR") + "/island"
	readonly property string log: (Quickshell.env("XDG_STATE_HOME") || Quickshell.env("HOME") + "/.local/state") + "/island.log"
	FileView {
		id: theme
		path: (Quickshell.env("XDG_STATE_HOME") || Quickshell.env("HOME") + "/.local/state") + "/xw/theme"
		printErrors: false
	}
	readonly property bool light: theme.text().trim().endsWith("light")
	readonly property color ground: light ? "#eff1f5" : "#11111b"
	readonly property color ink: light ? "#4c4f69" : "#cdd6f4"
	readonly property color soft: light ? "#6c6f85" : "#a6adc8"
	readonly property color warn: light ? "#df8e1d" : "#f9e2af"
	FileView { id: retry; path: root.run + "/retry"; printErrors: false }
	SystemClock { id: clock; precision: SystemClock.Minutes }

	Variants {
		model: Quickshell.screens
		PanelWindow {
			required property var modelData
			screen: modelData
			anchors { top: true; left: true; right: true }
			implicitHeight: 34
			exclusiveZone: 34
			WlrLayershell.namespace: "island-fallback"
			color: root.ground
			Row {
				anchors { left: parent.left; leftMargin: 14; verticalCenter: parent.verticalCenter }
				spacing: 10
				Rectangle { width: 9; height: 9; radius: 4.5; color: root.warn; anchors.verticalCenter: parent.verticalCenter }
				Text {
					text: "The island keeps stopping as it starts. Its log is " + root.log.replace(Quickshell.env("HOME"), "~")
					color: root.ink; font.pixelSize: 13
				}
			}
			Row {
				anchors { right: parent.right; rightMargin: 14; verticalCenter: parent.verticalCenter }
				spacing: 16
				Text {
					id: again
					text: "Try again"
					color: area.containsMouse ? root.warn : root.soft; font { pixelSize: 13; underline: area.containsMouse }
					MouseArea {
						id: area; anchors.fill: parent
						hoverEnabled: true
						cursorShape: Qt.PointingHandCursor
						onClicked: retry.setText("now\n")
					}
				}
				Text { text: Qt.formatDateTime(clock.date, "ddd d MMM  HH:mm"); color: root.ink; font.pixelSize: 13 }
			}
		}
	}
}
