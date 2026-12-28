import QtQuick
import Quickshell
import Quickshell.Wayland
import qs.shot
import "../shelf.mjs" as Said

// Plays the flight into the island for a picture that is already saved: the end of a recording,
// or a screenshot of every screen. It takes no keys or clicks and closes when it is over.
PanelWindow {
	id: root
	property string file
	// The part of this screen it leaves from, and the area the picture covers, in the desktop's units.
	property rect part
	property rect whole
	signal over()
	anchors { top: true; bottom: true; left: true; right: true }
	exclusionMode: ExclusionMode.Ignore
	WlrLayershell.layer: WlrLayer.Overlay
	WlrLayershell.namespace: "island-shot"
	WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
	mask: Region { }
	color: "transparent"
	Item {
		id: sheet
		anchors.fill: parent; opacity: 0
		Image {
			id: photo; x: root.whole.x - root.screen.x; y: root.whole.y - root.screen.y
			width: root.whole.width; height: root.whole.height
			source: root.file ? Said.uri(root.file) : ""
			asynchronous: true
			cache: false
		}
	}
	readonly property bool ready: photo.status === Image.Ready && width === screen.width && height === screen.height
	onReadyChanged: if (ready) leave.go(sheet, part, devicePixelRatio)
	Leave { id: leave; anchors.fill: parent; property bool gone: false; onLanded: { gone = true; look(); } onMovingChanged: look() }
	function look() { if (leave.gone && !leave.moving) over(); }
	// Close as well when the picture cannot be read.
	Connections { target: photo; function onStatusChanged() { if (photo.status === Image.Error) root.over(); } }
}
