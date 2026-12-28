import QtQuick
import Quickshell
import Quickshell.Wayland
import qs.seseragi

// A thin red line round the part that is being recorded, just outside it, so that it is not in
// the film. It closes in from outside, stands still, and leaves the same way. It takes no clicks.
PanelWindow {
	id: root
	property var area
	property bool on: false
	signal over()
	readonly property int out: 14
	anchors { top: true; left: true }
	margins { left: (root.area?.x ?? 0) - root.screen.x - root.out; top: (root.area?.y ?? 0) - root.screen.y - root.out }
	implicitWidth: (area?.w ?? 1) + 2 * out; implicitHeight: (area?.h ?? 1) + 2 * out
	exclusionMode: ExclusionMode.Ignore
	WlrLayershell.layer: WlrLayer.Overlay
	WlrLayershell.namespace: "island-record-edge"
	WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
	color: "transparent"
	mask: Region { }
	Spring {
		id: near
		to: root.on ? 1 : 0
		feel: Water.calm
		epsilon: 0.003
		Component.onCompleted: from(0)
		onSettled: if (!root.on) Qt.callLater(root.over)
	}
	Rectangle {
		// Never nearer than one unit: anything inside would be in the film.
		anchors { fill: parent; margins: Math.min(1, near.value) * (root.out - 3) }
		color: "transparent"; radius: 4 + 8 * Math.max(0, 1 - near.value)
		border { width: 2; color: Theme.red }
		opacity: Math.max(0, Math.min(1, near.value))
	}
}
