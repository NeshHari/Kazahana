import Quickshell
import QtQuick
import qs.seseragi
import qs.thumb

// Draws each of PICTURES at SIZE and saves it in OUT. See make.sh.
FloatingWindow {
	id: win
	implicitWidth: 640; implicitHeight: 360
	readonly property var size_: Quickshell.env("SIZE").split("x").map(Number)
	readonly property var names: Quickshell.env("PICTURES").split(" ").filter(n => n)
	property int n: 0
	property bool set: false
	Component.onCompleted: Water.reduced = true
	Item {
		id: stage
		width: win.size_[0]; height: win.size_[1]
		Loader {
			id: it; anchors.fill: parent
			source: win.names[win.n] ? Qt.resolvedUrl("thumb/" + win.names[win.n] + ".qml") : ""
			onStatusChanged: if (status === Loader.Error) { console.warn("error in", win.names[win.n]); Qt.quit(); }
		}
	}
	Timer {
		id: turn
		interval: 1600; running: true; repeat: true
		onTriggered: { stop(); stage.grabToImage(g => {
			console.log("saved", win.names[win.n], g.saveToFile(Quickshell.env("OUT") + "/" + win.names[win.n] + ".png"));
			if (++win.n >= win.names.length) Qt.callLater(Qt.quit); else start(); }); }
	}
}
